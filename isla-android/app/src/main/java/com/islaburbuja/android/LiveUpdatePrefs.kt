package com.islaburbuja.android

import android.content.Context

/** Interruptor de Live Updates. Es una opción solo de Android, por eso no vive en el esquema de `isla-core`. */
object LiveUpdatePrefs {
    private const val PREFS = "live_updates"
    private const val KEY_ENABLED = "enabled"

    fun isEnabled(context: Context): Boolean =
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_ENABLED, true)

    fun setEnabled(context: Context, enabled: Boolean) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_ENABLED, enabled).apply()
    }
}
