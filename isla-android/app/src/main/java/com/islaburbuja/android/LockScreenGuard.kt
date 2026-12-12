package com.islaburbuja.android

import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.view.View
import androidx.core.content.ContextCompat

/** Oculta la isla mientras el teléfono está bloqueado; se muestra al desbloquear. Basado en eventos. */
class LockScreenGuard(private val context: Context, private val target: View) {
    private val keyguard = context.getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = apply()
    }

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

    private fun apply() {
        target.visibility = if (keyguard.isKeyguardLocked) View.GONE else View.VISIBLE
    }
}
