package com.islaburbuja.android

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import android.provider.Settings.Secure

/**
 * Arranca la isla al encender el móvil o tras actualizar la app.
 * Si el servicio de accesibilidad está activo, Android ya lo inicia solo;
 * si no, se usa la superposición de respaldo (si hay permiso).
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED &&
            intent.action != Intent.ACTION_MY_PACKAGE_REPLACED
        ) return
        val accessibility = Secure.getString(context.contentResolver, Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
            .split(':')
            .any { it.equals(ComponentName(context, IslandOverlayService::class.java).flattenToString(), ignoreCase = true) }
        if (accessibility) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && Settings.canDrawOverlays(context)) {
            runCatching { context.startService(Intent(context, FallbackOverlayService::class.java)) }
        }
    }
}
