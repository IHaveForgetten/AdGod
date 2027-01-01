import AdGodCore
import SwiftUI

struct WebDavSectionView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    @State private var showResetBaselineConfirm = false
    @State private var oneTimeSyncPassword = ""

    @State private var pendingRestoreEntry: WebDavBackupEntry?
    @State private var pendingDeleteEntry: WebDavBackupEntry?
    @State private var showRestorePasswordSheet = false
    @State private var restorePasswordInput = ""
    @State private var restoreTargetFileName = ""

    var body: some View {
        let s = appState.strings

        VStack(alignment: .leading, spacing: 12) {
            SectionHeaderLabel(title: s.webdavSection)

            // Connection Configuration Card
            FlatCard {
                VStack(alignment: .leading, spacing: 10) {
                    Toggle(isOn: Binding(
                        get: { appState.settings.webdav.enabled },
                        set: { val in
                            appState.settings.webdav.enabled = val
                            appState.saveSettings(triggerDebouncedSync: false)
                        }
                    )) {
                        Text(s.webdavEnable)
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                    }
                    .tint(AdGodColors.primary)

                    inputField(
                        title: s.webdavServerUrl,
                        placeholder: "https://dav.example.com/dav",
                        text: Binding(
                            get: { appState.settings.webdav.serverUrl },
                            set: { appState.settings.webdav.serverUrl = $0 }
                        ),
                        isSecure: false
                    )

                    inputField(
                        title: s.webdavUsername,
                        placeholder: "username",
                        text: Binding(
                            get: { appState.settings.webdav.username },
                            set: { appState.settings.webdav.username = $0 }
                        ),
                        isSecure: false
                    )

                    inputField(
                        title: s.webdavPassword,
                        placeholder: "••••••••",
                        text: Binding(
                            get: { appState.settings.webdav.password },
                            set: { appState.settings.webdav.password = $0 }
                        ),
                        isSecure: true
                    )

                    inputField(
                        title: s.webdavRemoteDir,
                        placeholder: "/AdGod",
                        text: Binding(
                            get: { appState.settings.webdav.remoteDir },
                            set: { appState.settings.webdav.remoteDir = $0 }
                        ),
                        isSecure: false
                    )

                    inputField(
                        title: s.webdavEncPassword,
                        placeholder: "AES-256-GCM",
                        text: Binding(
                            get: { appState.settings.webdav.encryptionPassword },
                            set: { appState.settings.webdav.encryptionPassword = $0 }
                        ),
                        isSecure: true
                    )

                    Toggle(isOn: Binding(
                        get: { appState.settings.webdav.allowInsecureTls },
                        set: { val in
                            appState.settings.webdav.allowInsecureTls = val
                            appState.saveSettings(triggerDebouncedSync: false)
                        }
                    )) {
                        Text(s.allowSelfSignedTls)
                            .font(.subheadline)
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                    }
                    .tint(AdGodColors.primary)

                    HStack(spacing: 10) {
                        Button {
                            appState.saveSettings(triggerDebouncedSync: false)
                            appState.showToast(s.isZh ? "WebDAV 配置已保存" : "WebDAV settings saved")
                        } label: {
                            Text(s.save)
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.surface(scheme))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }

                        Button {
                            Task { await appState.webdavTestConnection() }
                        } label: {
                            HStack(spacing: 6) {
                                if appState.isWebDavBusy {
                                    ProgressView().scaleEffect(0.8)
                                }
                                Text(s.webdavTestConn)
                                    .font(.caption.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 9)
                            .background(AdGodColors.primary)
                            .foregroundColor(.white)
                            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                        .disabled(appState.isWebDavBusy)
                    }
                }
            }

            // Bidirectional Smart Sync Card (§11)
            FlatCard {
                VStack(alignment: .leading, spacing: 10) {
                    HStack {
                        Label(s.smartSyncTitle, systemImage: "arrow.triangle.2.circlepath")
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                        Spacer()
                        if appState.settings.webdav.lastSyncRevision > 0 {
                            Text("r\(appState.settings.webdav.lastSyncRevision)")
                                .font(.caption2.bold())
                                .padding(.horizontal, 8)
                                .padding(.vertical, 3)
                                .background(AdGodColors.primary.opacity(0.14))
                                .foregroundColor(AdGodColors.primary)
                                .clipShape(Capsule())
                        }
                    }

                    Toggle(isOn: Binding(
                        get: { appState.settings.webdav.syncEnabled },
                        set: { val in
                            appState.settings.webdav.syncEnabled = val
                            appState.saveSettings(triggerDebouncedSync: false)
                        }
                    )) {
                        Text(s.autoSyncToggle)
                            .font(.subheadline)
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                    }
                    .tint(AdGodColors.primary)

                    Stepper(
                        value: Binding(
                            get: { appState.settings.webdav.syncIntervalMinutes },
                            set: { val in
                                appState.settings.webdav.syncIntervalMinutes = val
                                appState.saveSettings(triggerDebouncedSync: false)
                            }
                        ),
                        in: 5...1440,
                        step: 5
                    ) {
                        Text("\(s.syncIntervalMin): \(appState.settings.webdav.syncIntervalMinutes)")
                            .font(.caption)
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                    }

                    HairlineDivider()

                    Text(s.syncScopeTitle)
                        .font(.caption.weight(.semibold))
                        .foregroundColor(AdGodColors.textSecondary(scheme))

                    VStack(spacing: 8) {
                        scopeToggle(s.scopeSubscriptions, keyPath: \.subscriptions)
                        scopeToggle(s.scopeUserRules, keyPath: \.userRules)
                        scopeToggle(s.scopeAllowlist, keyPath: \.allowlist)
                        scopeToggle(s.scopeDnsFilters, keyPath: \.dnsFilters)
                        scopeToggle(s.scopeDnsUserRules, keyPath: \.dnsUserRules)
                        scopeToggle(s.scopeDnsUpstreams, keyPath: \.dnsUpstreams)
                        scopeToggle(s.scopeStealth, keyPath: \.stealth)
                    }

                    VStack(alignment: .leading, spacing: 4) {
                        if let lastSync = appState.settings.webdav.lastSyncAt {
                            Text("\(s.isZh ? "上次同步" : "Last Sync"): \(lastSync) (\(appState.settings.webdav.lastSyncStatus ?? "-"))")
                                .font(.caption2)
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                        }
                        if let err = appState.settings.webdav.lastSyncError, !err.isEmpty {
                            Text(err)
                                .font(.caption2)
                                .foregroundColor(AdGodColors.blockedAd)
                        }
                    }

                    HStack(spacing: 10) {
                        Button {
                            Task { await appState.webdavSyncNow() }
                        } label: {
                            Label(s.syncNow, systemImage: "arrow.triangle.2.circlepath")
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.primary)
                                .foregroundColor(.white)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                        .disabled(appState.isWebDavBusy)

                        Button {
                            showResetBaselineConfirm = true
                        } label: {
                            Text(s.resetBaseline)
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.surface(scheme))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                        .disabled(appState.isWebDavBusy)
                    }
                }
            }

            // Snapshot Backups Card (§10)
            FlatCard {
                VStack(alignment: .leading, spacing: 10) {
                    Label(s.snapshotBackupTitle, systemImage: "icloud.and.arrow.up")
                        .font(.subheadline.weight(.semibold))
                        .foregroundColor(AdGodColors.textPrimary(scheme))

                    Toggle(isOn: Binding(
                        get: { appState.settings.webdav.autoBackupEnabled },
                        set: { val in
                            appState.settings.webdav.autoBackupEnabled = val
                            appState.saveSettings(triggerDebouncedSync: false)
                        }
                    )) {
                        Text(s.autoBackupToggle)
                            .font(.subheadline)
                            .foregroundColor(AdGodColors.textPrimary(scheme))
                    }
                    .tint(AdGodColors.primary)

                    Stepper(
                        value: Binding(
                            get: { appState.settings.webdav.maxRemoteBackups },
                            set: { val in
                                appState.settings.webdav.maxRemoteBackups = val
                                appState.saveSettings(triggerDebouncedSync: false)
                            }
                        ),
                        in: 0...100
                    ) {
                        Text("\(s.maxBackupsLabel): \(appState.settings.webdav.maxRemoteBackups)")
                            .font(.caption)
                            .foregroundColor(AdGodColors.textSecondary(scheme))
                    }

                    HStack(spacing: 10) {
                        Button {
                            Task { await appState.webdavBackupNow() }
                        } label: {
                            Label(s.backupNow, systemImage: "icloud.and.arrow.up")
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.primary)
                                .foregroundColor(.white)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                        .disabled(appState.isWebDavBusy)

                        Button {
                            Task { await appState.webdavRefreshBackups() }
                        } label: {
                            Label(s.refreshList, systemImage: "arrow.clockwise")
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.surface(scheme))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                        .disabled(appState.isWebDavBusy)
                    }

                    if !appState.webdavBackups.isEmpty {
                        HairlineDivider()
                        ForEach(appState.webdavBackups) { entry in
                            backupEntryRow(entry: entry, strings: s)
                            HairlineDivider()
                        }
                    }
                }
            }
        }
        // Reset Sync Baseline Confirmation
        .alert(s.resetBaseline, isPresented: $showResetBaselineConfirm) {
            Button(s.cancel, role: .cancel) {}
            Button(s.confirm, role: .destructive) {
                Task { await appState.webdavResetSyncBaseline() }
            }
        } message: {
            Text(s.resetBaselineConfirm)
        }
        // Restore Backup Confirmation (PROTOCOL §10.4)
        .alert(
            s.restoreConfirmTitle,
            isPresented: Binding(
                get: { pendingRestoreEntry != nil },
                set: { if !$0 { pendingRestoreEntry = nil } }
            ),
            presenting: pendingRestoreEntry
        ) { entry in
            Button(s.cancel, role: .cancel) { pendingRestoreEntry = nil }
            Button(s.restoreAction) {
                let hasLocalPwd = !appState.settings.webdav.encryptionPassword.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                if entry.encrypted && !hasLocalPwd {
                    restoreTargetFileName = entry.fileName
                    restorePasswordInput = ""
                    showRestorePasswordSheet = true
                } else {
                    Task { _ = await appState.webdavRestoreBackup(fileName: entry.fileName) }
                }
            }
        } message: { entry in
            Text("\(entry.fileName)\n\n\(s.restoreConfirmMsg)")
        }
        // Delete Backup Confirmation (PROTOCOL §10.4)
        .alert(
            s.deleteConfirmTitle,
            isPresented: Binding(
                get: { pendingDeleteEntry != nil },
                set: { if !$0 { pendingDeleteEntry = nil } }
            ),
            presenting: pendingDeleteEntry
        ) { entry in
            Button(s.cancel, role: .cancel) { pendingDeleteEntry = nil }
            Button(s.deleteAction, role: .destructive) {
                Task { await appState.webdavDeleteBackup(fileName: entry.fileName) }
            }
        } message: { entry in
            Text(entry.fileName)
        }
        // One-Time Password Sheet for Encrypted Smart Sync (§11.2)
        .sheet(isPresented: $appState.webdavNeedsPasswordForSync) {
            passwordPromptSheet(
                title: s.decryptionPasswordTitle,
                hint: s.decryptionPasswordHint,
                password: $oneTimeSyncPassword
            ) {
                let pwd = oneTimeSyncPassword
                oneTimeSyncPassword = ""
                appState.webdavNeedsPasswordForSync = false
                Task { await appState.webdavSyncNow(overridePassword: pwd) }
            }
        }
        // One-Time Password Sheet for Encrypted Backup Restore (§10.4)
        .sheet(isPresented: $showRestorePasswordSheet) {
            passwordPromptSheet(
                title: s.decryptionPasswordTitle,
                hint: restoreTargetFileName,
                password: $restorePasswordInput
            ) {
                let pwd = restorePasswordInput
                let target = restoreTargetFileName
                restorePasswordInput = ""
                showRestorePasswordSheet = false
                Task { _ = await appState.webdavRestoreBackup(fileName: target, overridePassword: pwd) }
            }
        }
    }

    private func scopeToggle(_ title: String, keyPath: WritableKeyPath<WebDavSyncScope, Bool>) -> some View {
        Toggle(isOn: Binding(
            get: { appState.settings.webdav.syncScope[keyPath: keyPath] },
            set: { val in
                appState.settings.webdav.syncScope[keyPath: keyPath] = val
                appState.saveSettings(triggerDebouncedSync: false)
            }
        )) {
            Text(title)
                .font(.caption)
                .foregroundColor(AdGodColors.textPrimary(scheme))
        }
        .tint(AdGodColors.primary)
    }

    private func backupEntryRow(entry: WebDavBackupEntry, strings s: AppStrings) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                if entry.encrypted {
                    Image(systemName: "lock.fill")
                        .font(.caption2)
                        .foregroundColor(AdGodColors.primary)
                }
                Text(entry.fileName)
                    .font(.caption.monospaced())
                    .foregroundColor(AdGodColors.textPrimary(scheme))
                    .lineLimit(1)
            }

            HStack {
                Text(entry.sourceApp.uppercased())
                    .font(.caption2.bold())
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(AdGodColors.surface(scheme))
                    .foregroundColor(AdGodColors.textSecondary(scheme))
                    .clipShape(Capsule())

                Text(s.formatBytes(entry.sizeBytes))
                    .font(.caption2)
                    .foregroundColor(AdGodColors.textSecondary(scheme))

                Spacer()

                Button(s.restoreAction) {
                    pendingRestoreEntry = entry
                }
                .font(.caption.weight(.semibold))
                .foregroundColor(AdGodColors.primary)

                Button(s.deleteAction) {
                    pendingDeleteEntry = entry
                }
                .font(.caption.weight(.semibold))
                .foregroundColor(AdGodColors.blockedAd)
                .padding(.leading, 8)
            }
        }
    }

    private func inputField(title: String, placeholder: String, text: Binding<String>, isSecure: Bool) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.caption)
                .foregroundColor(AdGodColors.textSecondary(scheme))
            if isSecure {
                SecureField(placeholder, text: text)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled(true)
                    .font(.subheadline)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 8)
                    .background(AdGodColors.surface(scheme))
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            } else {
                TextField(placeholder, text: text)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled(true)
                    .font(.subheadline)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 8)
                    .background(AdGodColors.surface(scheme))
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            }
        }
    }

    private func passwordPromptSheet(
        title: String,
        hint: String,
        password: Binding<String>,
        onConfirm: @escaping () -> Void
    ) -> some View {
        let s = appState.strings
        return NavigationStack {
            VStack(alignment: .leading, spacing: 14) {
                Text(hint)
                    .font(.subheadline)
                    .foregroundColor(AdGodColors.textSecondary(scheme))
                SecureField(s.webdavEncPassword, text: password)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled(true)
                    .padding(12)
                    .background(AdGodColors.surface(scheme))
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                Spacer()
            }
            .padding(16)
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(s.cancel) {
                        appState.webdavNeedsPasswordForSync = false
                        showRestorePasswordSheet = false
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(s.confirm, action: onConfirm)
                        .fontWeight(.semibold)
                        .disabled(password.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }
}
