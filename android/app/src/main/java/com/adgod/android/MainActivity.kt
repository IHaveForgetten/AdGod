package com.adgod.android

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.lifecycleScope
import com.adgod.android.service.AdGodVpnService
import com.adgod.android.ui.navigation.AdGodRootApp
import com.adgod.android.ui.theme.AdGodTheme
import com.adgod.android.ui.theme.AppStrings
import com.adgod.android.ui.theme.LocalAppStrings
import com.adgod.core.model.AdGodHomeImportParser
import com.adgod.core.model.AdGodHomeImportProfile
import com.adgod.core.model.ImportPayloadKind
import com.adgod.core.net.cert.MagiskCaModuleBuilder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : AppCompatActivity() {
    private val container: AppContainer
        get() = (application as AdGodApp).container

    private val pendingHomeImport = MutableStateFlow<AdGodHomeImportProfile?>(null)

    private val vpnPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK) {
            container.startProtectionService()
        }
    }

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { /* optional */ }

    private val exportConfigLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("application/json")
    ) { uri ->
        uri ?: return@registerForActivityResult
        runCatching {
            val payload = container.settingsRepository.exportSchemaV1()
            contentResolver.openOutputStream(uri)?.use { it.write(payload.toByteArray(Charsets.UTF_8)) }
            Toast.makeText(this, "Exported Schema v1 JSON", Toast.LENGTH_SHORT).show()
        }.onFailure { err ->
            Toast.makeText(this, "Export failed: ${err.message}", Toast.LENGTH_SHORT).show()
        }
    }

    private val exportMagiskModuleLauncher = registerForActivityResult(
        ActivityResultContracts.CreateDocument("application/zip")
    ) { uri ->
        uri ?: return@registerForActivityResult
        lifecycleScope.launch {
            runCatching {
                val artifact = withContext(Dispatchers.IO) {
                    container.caManager.exportMagiskModule()
                }
                withContext(Dispatchers.IO) {
                    contentResolver.openOutputStream(uri)?.use { it.write(artifact.zipBytes) }
                        ?: error("Unable to open destination file")
                }
                Toast.makeText(this@MainActivity, "Exported ${artifact.fileName} (${artifact.hashFileName})", Toast.LENGTH_SHORT).show()
            }.onFailure { err ->
                Toast.makeText(this@MainActivity, "Export failed: ${err.message}", Toast.LENGTH_SHORT).show()
            }
        }
    }

    private val importConfigLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri ->
        uri ?: return@registerForActivityResult
        runCatching {
            val text = contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                ?: error("Empty file")
            when (AdGodHomeImportParser.detectImportKind(text)) {
                ImportPayloadKind.HOME_PROFILE_JSON -> {
                    val profile = AdGodHomeImportParser.parseProfileJson(text).getOrThrow()
                    pendingHomeImport.value = profile
                }
                ImportPayloadKind.DEEP_LINK -> {
                    val profile = AdGodHomeImportParser.parseDeepLink(text).getOrThrow()
                    pendingHomeImport.value = profile
                }
                ImportPayloadKind.SCHEMA_V1_JSON -> {
                    container.settingsRepository.importSchemaV1(text)
                    container.updateSettingsAndReload { it }
                    Toast.makeText(this, "Imported Schema v1 JSON", Toast.LENGTH_SHORT).show()
                }
                ImportPayloadKind.UNKNOWN -> {
                    error("Unrecognized JSON/import format")
                }
            }
        }.onFailure { err ->
            Toast.makeText(this, "Import failed: ${err.message}", Toast.LENGTH_SHORT).show()
        }
    }

    private fun handleIncomingIntent(incoming: Intent?) {
        val data = incoming?.data ?: return
        if (incoming.action != Intent.ACTION_VIEW) return
        if (data.scheme.equals("adgod", ignoreCase = true) && data.host.equals("home", ignoreCase = true)) {
            AdGodHomeImportParser.parseDeepLink(data.toString())
                .onSuccess { profile ->
                    pendingHomeImport.value = profile
                }
                .onFailure { err ->
                    Toast.makeText(this, "Invalid AdGod Home link: ${err.message}", Toast.LENGTH_LONG).show()
                }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        runCatching { enableEdgeToEdge() }
        val initialRoute = runCatching { intent?.getStringExtra(AdGodVpnService.EXTRA_OPEN_ROUTE) }.getOrNull()
        runCatching { handleIncomingIntent(intent) }

        setContent {
            val settings by container.settingsRepository.settings.collectAsState()
            val pendingImport by pendingHomeImport.collectAsState()
            val strings = AppStrings.forLanguage(settings.general.language)

            CompositionLocalProvider(LocalAppStrings provides strings) {
                AdGodTheme(themeMode = settings.general.theme) {
                    AdGodRootApp(
                        container = container,
                        initialRoute = initialRoute,
                        pendingHomeImport = pendingImport,
                        onOpenHomeImportProfile = { pendingHomeImport.value = it },
                        onDismissHomeImport = { pendingHomeImport.value = null },
                        onRequestStartProtection = {
                            container.requestStartProtection { intent ->
                                runCatching { vpnPermissionLauncher.launch(intent) }
                                    .onFailure { err ->
                                        Toast.makeText(this, "VPN permission error: ${err.message}", Toast.LENGTH_SHORT).show()
                                    }
                            }
                        },
                        onRequestNotificationPermission = {
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                runCatching {
                                    notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                                }.onFailure { err ->
                                    Toast.makeText(this, "Permission error: ${err.message}", Toast.LENGTH_SHORT).show()
                                }
                            }
                        },
                        onChangeLanguage = { tag ->
                            container.settingsRepository.update { it.copy(general = it.general.copy(language = tag)) }
                            runCatching {
                                AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(tag))
                            }
                        },
                        onExportConfig = {
                            runCatching {
                                exportConfigLauncher.launch("adgod-config-v1.json")
                            }.onFailure {
                                Toast.makeText(this, "No document picker available", Toast.LENGTH_SHORT).show()
                            }
                        },
                        onImportConfig = {
                            runCatching {
                                importConfigLauncher.launch(arrayOf("application/json", "*/*"))
                            }.onFailure {
                                Toast.makeText(this, "No document picker available", Toast.LENGTH_SHORT).show()
                            }
                        },
                        onExportMagiskZip = {
                            runCatching {
                                exportMagiskModuleLauncher.launch(MagiskCaModuleBuilder.MODULE_ZIP_NAME)
                            }.onFailure {
                                Toast.makeText(this, "No document picker available", Toast.LENGTH_SHORT).show()
                            }
                        }
                    )
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        runCatching { handleIncomingIntent(intent) }
    }
}
