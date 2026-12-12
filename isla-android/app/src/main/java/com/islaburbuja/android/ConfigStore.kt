package com.islaburbuja.android

import android.content.Context
import android.content.Intent
import uniffi.isla_core.IslandConfig
import uniffi.isla_core.configDefault
import uniffi.isla_core.configFromJson
import uniffi.isla_core.configToJson
import java.io.File

object ConfigStore {
    const val ACTION_CONFIG_CHANGED = "com.islaburbuja.android.CONFIG_CHANGED"
    private const val FILE_NAME = "config.json"

    @Synchronized
    fun load(context: Context): IslandConfig = runCatching {
        configFromJson(File(context.filesDir, FILE_NAME).readText())
    }.getOrElse { configDefault() }

    @Synchronized
    fun save(context: Context, config: IslandConfig) {
        val target = File(context.filesDir, FILE_NAME)
        val temp = File(context.filesDir, "$FILE_NAME.tmp")
        temp.writeText(configToJson(config))
        if (!temp.renameTo(target)) {
            target.writeText(temp.readText())
            temp.delete()
        }
        context.sendBroadcast(Intent(ACTION_CONFIG_CHANGED).setPackage(context.packageName))
    }
}
