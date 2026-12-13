package com.islaburbuja.android

import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.view.View
import androidx.core.content.ContextCompat
import uniffi.isla_core.VisibilityConfig
import uniffi.isla_core.islandVisible

/**
 * Oculta la isla según las reglas de visibilidad: teléfono bloqueado (si no se permite en la
 * pantalla de bloqueo) y aplicaciones ocultas. Basado en eventos: bloqueo y cambios de ventana.
 */
class LockScreenGuard(private val context: Context, private val target: View, private val rules: () -> VisibilityConfig) {
    private val keyguard = context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
    private var foreground: String? = null
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            // USER_PRESENT llega antes de que isKeyguardLocked cambie: se toma como desbloqueo.
            when (intent.action) {
                Intent.ACTION_USER_PRESENT -> unlocked = true
                Intent.ACTION_SCREEN_OFF -> unlocked = false
            }
            apply()
            // Respaldo: el estado del bloqueo puede tardar unos ms en actualizarse.
            target.postDelayed({ apply() }, 400)
        }
    }
    private var unlocked = false

    fun start() {
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_USER_PRESENT)
        }
        ContextCompat.registerReceiver(context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        apply()
    }

    fun stop() {
        runCatching { context.unregisterReceiver(receiver) }
    }

    /** Aplicación en primer plano según el servicio de accesibilidad; ignora el sistema y la propia isla. */
    fun onForeground(packageName: String?) {
        if (packageName == null || packageName == context.packageName || packageName in IGNORED) return
        if (packageName != foreground) { foreground = packageName; apply() }
    }

    /** Vuelve a evaluar las reglas (p. ej. tras cambiar la configuración). */
    fun apply() {
        target.visibility = if (islandVisible(rules(), foreground, keyguard.isKeyguardLocked && !unlocked)) View.VISIBLE else View.GONE
    }

    private companion object {
        val IGNORED = setOf("com.android.systemui", "android")
    }
}
