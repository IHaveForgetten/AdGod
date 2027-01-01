package com.adgod.core.net.webdav

import com.adgod.core.model.AppSettings
import com.adgod.core.model.SyncBaselineStore
import com.adgod.core.model.SyncStateDocument
import com.adgod.core.model.WebDavPaths
import com.adgod.core.model.WebDavSettings
import com.adgod.core.model.WebDavSyncEngine
import com.adgod.core.model.WebDavSyncResult
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.Instant

data class FetchedSyncState(
    val document: SyncStateDocument?,
    val etag: String?,
    val remoteFileName: String,
    val encrypted: Boolean,
    val migratedFromPlain: Boolean = false
)

data class SyncExecutionOutcome(
    val result: WebDavSyncResult,
    val updatedSettings: AppSettings?,
    val newBaseline: SyncBaselineStore?,
    val deviceId: String,
    val newEtag: String?
)

class SyncPasswordRequiredException(message: String) : Exception(message)
class SyncPreconditionFailedException(message: String) : Exception(message)

/**
 * Bidirectional smart sync client aligned with PROTOCOL.md §11.
 * Shares WebDavClient connection/auth/TLS/MKCOL and WebDavCrypto envelope with §10 backups,
 * while operating strictly on `adgod-sync-state[.adgod.enc].json`.
 */
class WebDavSyncClient(
    private val webDavClient: WebDavClient
) {
    /**
     * Fetches remote sync state enforcing encryption anti-forking rules (PROTOCOL.md §11.2).
     */
    suspend fun fetchSyncState(
        settings: WebDavSettings,
        passwordOverride: String? = null
    ): FetchedSyncState = withContext(Dispatchers.IO) {
        val effectivePassword = passwordOverride?.takeIf { it.isNotEmpty() } ?: settings.encryptionPassword
        val hasPassword = effectivePassword.isNotEmpty()

        val encRes = webDavClient.getRawSyncFile(settings, WebDavPaths.SYNC_STATE_ENCRYPTED_FILE)
        if (encRes.code != 404) {
            if (!hasPassword) {
                throw SyncPasswordRequiredException(
                    "Remote sync state (${WebDavPaths.SYNC_STATE_ENCRYPTED_FILE}) is encrypted; encryption password is required."
                )
            }
            val plain = WebDavCrypto.decrypt(encRes.body, effectivePassword).getOrElse { err ->
                throw SyncPasswordRequiredException(
                    "Failed to decrypt remote sync state: ${err.message ?: "wrong password or corrupted envelope"}"
                )
            }
            val doc = WebDavSyncEngine.decodeDocument(plain)
            return@withContext FetchedSyncState(
                document = doc,
                etag = encRes.etag,
                remoteFileName = WebDavPaths.SYNC_STATE_ENCRYPTED_FILE,
                encrypted = true,
                migratedFromPlain = false
            )
        }

        val plainRes = webDavClient.getRawSyncFile(settings, WebDavPaths.SYNC_STATE_PLAIN_FILE)
        if (plainRes.code == 404) {
            return@withContext FetchedSyncState(
                document = null,
                etag = null,
                remoteFileName = WebDavPaths.buildSyncFileName(encrypted = hasPassword),
                encrypted = hasPassword,
                migratedFromPlain = false
            )
        }

        if (WebDavCrypto.isEncryptedEnvelope(plainRes.body)) {
            if (!hasPassword) {
                throw SyncPasswordRequiredException(
                    "Remote sync file is encrypted; encryption password is required."
                )
            }
            val decrypted = WebDavCrypto.decrypt(plainRes.body, effectivePassword).getOrElse { err ->
                throw SyncPasswordRequiredException(
                    "Failed to decrypt remote sync state: ${err.message ?: "wrong password"}"
                )
            }
            val doc = WebDavSyncEngine.decodeDocument(decrypted)
            return@withContext FetchedSyncState(
                document = doc,
                etag = plainRes.etag,
                remoteFileName = WebDavPaths.SYNC_STATE_PLAIN_FILE,
                encrypted = true,
                migratedFromPlain = hasPassword
            )
        }

        val doc = WebDavSyncEngine.decodeDocument(plainRes.body)
        FetchedSyncState(
            document = doc,
            etag = plainRes.etag,
            remoteFileName = WebDavPaths.SYNC_STATE_PLAIN_FILE,
            encrypted = false,
            migratedFromPlain = hasPassword
        )
    }

    /**
     * Uploads sync state with optimistic concurrency (`If-Match`).
     * Falls back once to unconditional PUT on HTTP 501; throws SyncPreconditionFailedException on HTTP 412.
     */
    suspend fun putSyncState(
        settings: WebDavSettings,
        document: SyncStateDocument,
        encrypted: Boolean,
        password: String,
        ifMatchEtag: String?,
        sourceApp: String = "android"
    ): String? = withContext(Dispatchers.IO) {
        webDavClient.ensureRemoteDir(settings).getOrThrow()

        val plainJson = WebDavSyncEngine.encodeDocument(document)
        val payload = if (encrypted) {
            require(password.isNotEmpty()) { "Encryption password must not be empty for encrypted sync" }
            WebDavCrypto.encrypt(
                plaintext = plainJson,
                password = password,
                sourceApp = sourceApp,
                exportedAt = document.updatedAt
            ).getOrThrow()
        } else {
            plainJson
        }
        val fileName = WebDavPaths.buildSyncFileName(encrypted)

        val first = webDavClient.putRawSyncFile(settings, fileName, payload, ifMatchEtag)
        val res = if (first.code == 501 && !ifMatchEtag.isNullOrBlank()) {
            webDavClient.putRawSyncFile(settings, fileName, payload, ifMatchEtag = null)
        } else {
            first
        }

        if (res.code == 412) {
            throw SyncPreconditionFailedException("HTTP 412 Precondition Failed while uploading $fileName")
        }
        if (res.code == 401 || res.code == 403) {
            error("HTTP ${res.code} (authentication failed)")
        }
        if (res.code !in 200..299) {
            error("PUT $fileName failed: HTTP ${res.code}")
        }
        res.etag
    }

    /**
     * Executes full bidirectional smart sync (fetch -> 3-way merge -> conditional PUT -> migrate cleanup).
     * Automatically retries once on HTTP 412 Precondition Failed.
     */
    suspend fun executeSync(
        settings: WebDavSettings,
        currentAppSettings: AppSettings,
        baselineStore: SyncBaselineStore?,
        passwordOverride: String? = null,
        now: Instant = Instant.now(),
        sourceApp: String = "android"
    ): SyncExecutionOutcome = withContext(Dispatchers.IO) {
        val nowIso = WebDavSyncEngine.formatTimestamp(now)
        val deviceId = settings.syncDeviceId.trim().ifEmpty { WebDavSyncEngine.generateDeviceId(sourceApp) }
        val effectivePassword = passwordOverride?.takeIf { it.isNotEmpty() } ?: settings.encryptionPassword
        val targetEncrypted = effectivePassword.isNotEmpty()
        val targetFileName = WebDavPaths.buildSyncFileName(targetEncrypted)

        val remoteFp = runCatching {
            WebDavPaths.remoteFingerprint(settings.serverUrl, settings.remoteDir)
        }.getOrElse { err ->
            return@withContext SyncExecutionOutcome(
                result = WebDavSyncResult(
                    ok = false,
                    encrypted = targetEncrypted,
                    syncedAt = nowIso,
                    remoteFileName = targetFileName,
                    error = err.message ?: "Invalid WebDAV server URL or remote directory"
                ),
                updatedSettings = null,
                newBaseline = null,
                deviceId = deviceId,
                newEtag = settings.lastSyncEtag
            )
        }

        val matchedBaseline = baselineStore?.takeIf { it.remoteFingerprint == remoteFp }
        val effectiveBaseline = matchedBaseline?.state
        val effectiveBaselineScope = matchedBaseline?.syncedScope

        var attempt = 0
        while (attempt < 2) {
            attempt++
            val fetched = try {
                fetchSyncState(settings, passwordOverride)
            } catch (pwdErr: SyncPasswordRequiredException) {
                return@withContext SyncExecutionOutcome(
                    result = WebDavSyncResult(
                        ok = false,
                        encrypted = true,
                        syncedAt = nowIso,
                        remoteFileName = WebDavPaths.SYNC_STATE_ENCRYPTED_FILE,
                        needsPassword = true,
                        error = pwdErr.message ?: "Encryption password required"
                    ),
                    updatedSettings = null,
                    newBaseline = null,
                    deviceId = deviceId,
                    newEtag = settings.lastSyncEtag
                )
            } catch (err: Exception) {
                return@withContext SyncExecutionOutcome(
                    result = WebDavSyncResult(
                        ok = false,
                        encrypted = targetEncrypted,
                        syncedAt = nowIso,
                        remoteFileName = targetFileName,
                        error = err.message ?: "Failed to fetch remote sync state"
                    ),
                    updatedSettings = null,
                    newBaseline = null,
                    deviceId = deviceId,
                    newEtag = settings.lastSyncEtag
                )
            }

            val merge = WebDavSyncEngine.computeSync(
                localSettings = currentAppSettings,
                baseline = effectiveBaseline,
                remote = fetched.document,
                scope = settings.syncScope,
                deviceId = deviceId,
                now = now,
                sourceApp = sourceApp,
                baselineScope = effectiveBaselineScope
            )

            val mustUpload = merge.shouldUpload || fetched.migratedFromPlain
            val docToStore = if (mustUpload && !merge.shouldUpload) {
                merge.mergedDocument.copy(
                    revision = (fetched.document?.revision ?: 0L) + 1L,
                    updatedAt = nowIso,
                    updatedBy = deviceId,
                    sourceApp = sourceApp
                )
            } else {
                merge.mergedDocument
            }

            val ifMatch = when {
                fetched.migratedFromPlain -> null
                fetched.document != null -> fetched.etag
                else -> null
            }

            var uploaded = false
            var finalEtag = fetched.etag
            if (mustUpload) {
                try {
                    finalEtag = putSyncState(
                        settings = settings,
                        document = docToStore,
                        encrypted = targetEncrypted,
                        password = effectivePassword,
                        ifMatchEtag = ifMatch,
                        sourceApp = sourceApp
                    ) ?: finalEtag
                    uploaded = true
                } catch (conflict: SyncPreconditionFailedException) {
                    if (attempt < 2) {
                        // Re-GET, re-merge, and retry PUT once on 412 Precondition Failed.
                        continue
                    }
                    return@withContext SyncExecutionOutcome(
                        result = WebDavSyncResult(
                            ok = false,
                            revision = fetched.document?.revision ?: 0L,
                            encrypted = targetEncrypted,
                            syncedAt = nowIso,
                            remoteFileName = targetFileName,
                            error = conflict.message ?: "HTTP 412 conflict retry exhausted"
                        ),
                        updatedSettings = null,
                        newBaseline = null,
                        deviceId = deviceId,
                        newEtag = fetched.etag
                    )
                } catch (err: Exception) {
                    return@withContext SyncExecutionOutcome(
                        result = WebDavSyncResult(
                            ok = false,
                            revision = fetched.document?.revision ?: 0L,
                            encrypted = targetEncrypted,
                            syncedAt = nowIso,
                            remoteFileName = targetFileName,
                            error = err.message ?: "Failed to upload sync state"
                        ),
                        updatedSettings = null,
                        newBaseline = null,
                        deviceId = deviceId,
                        newEtag = fetched.etag
                    )
                }

                // Only delete old plaintext file AFTER encrypted PUT has succeeded (anti-forking).
                if (fetched.migratedFromPlain && targetEncrypted) {
                    runCatching { webDavClient.deleteRawSyncFile(settings, WebDavPaths.SYNC_STATE_PLAIN_FILE) }
                }
            }

            val newBaseline = SyncBaselineStore(
                remoteFingerprint = remoteFp,
                state = WebDavSyncEngine.maskBaselineForScope(docToStore, settings.syncScope),
                syncedScope = settings.syncScope
            )
            return@withContext SyncExecutionOutcome(
                result = WebDavSyncResult(
                    ok = true,
                    revision = docToStore.revision,
                    encrypted = targetEncrypted,
                    uploaded = uploaded,
                    appliedLocal = merge.appliedLocal,
                    pulledChanges = merge.pulledChanges,
                    pushedChanges = merge.pushedChanges,
                    tombstonesPruned = merge.tombstonesPruned,
                    syncedAt = nowIso,
                    remoteFileName = targetFileName,
                    needsPassword = false,
                    error = null
                ),
                updatedSettings = if (merge.appliedLocal) merge.updatedSettings else null,
                newBaseline = newBaseline,
                deviceId = deviceId,
                newEtag = finalEtag
            )
        }

        // Unreachable
        SyncExecutionOutcome(
            result = WebDavSyncResult(
                ok = false,
                encrypted = targetEncrypted,
                syncedAt = nowIso,
                remoteFileName = targetFileName,
                error = "Sync retry exhausted"
            ),
            updatedSettings = null,
            newBaseline = null,
            deviceId = deviceId,
            newEtag = settings.lastSyncEtag
        )
    }
}
