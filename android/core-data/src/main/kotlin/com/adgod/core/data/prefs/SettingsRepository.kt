package com.adgod.core.data.prefs

import com.adgod.core.model.AppSettings
import com.adgod.core.model.CrossPlatformConfigCodec
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.serialization.json.Json
import java.io.File

class SettingsRepository(
    private val file: File
) {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = true
        explicitNulls = false
    }

    private val lock = Any()
    private val _settings = MutableStateFlow(loadFromDisk())
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    fun current(): AppSettings = _settings.value

    fun update(transform: (AppSettings) -> AppSettings): AppSettings = synchronized(lock) {
        val updated = transform(_settings.value)
        saveToDisk(updated)
        _settings.value = updated
        updated
    }

    fun replace(newSettings: AppSettings) = synchronized(lock) {
        saveToDisk(newSettings)
        _settings.value = newSettings
    }

    fun exportSchemaV1(): String = CrossPlatformConfigCodec.exportToSchemaV1(_settings.value)

    fun importSchemaV1(jsonText: String): AppSettings = synchronized(lock) {
        val merged = CrossPlatformConfigCodec.importFromSchemaV1(jsonText, _settings.value)
        saveToDisk(merged)
        _settings.value = merged
        merged
    }

    private fun loadFromDisk(): AppSettings {
        if (!file.isFile) return AppSettings()
        return runCatching {
            json.decodeFromString(AppSettings.serializer(), file.readText())
        }.getOrElse { AppSettings() }
    }

    private fun saveToDisk(value: AppSettings) {
        file.parentFile?.mkdirs()
        val tmp = File(file.parentFile, "${file.name}.tmp")
        tmp.writeText(json.encodeToString(AppSettings.serializer(), value))
        if (!tmp.renameTo(file)) {
            file.writeText(tmp.readText())
            tmp.delete()
        }
    }
}
