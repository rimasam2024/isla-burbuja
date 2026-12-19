package com.islaburbuja.android

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.annotation.RequiresApi

/**
 * Publica una copia propia de un progreso de otra app con `Notification.ProgressStyle` para que
 * Android 16+ la promocione a Live Update. La notificación original no se toca.
 * En versiones anteriores no hace nada.
 */
object LiveUpdatePublisher {
    const val CHANNEL_ID = "live_updates"
    private const val EXTRA_REQUEST_PROMOTED_ONGOING = "android.requestPromotedOngoing"

    /** `true` si este dispositivo puede mostrar la copia: Android 16+, permiso de avisos y promoción permitida. */
    fun isAvailable(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA) return false
        return canPost(context)
    }

    fun publish(context: Context, spec: LiveUpdateSpec, contentIntent: PendingIntent?) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA || !canPost(context)) return
        post(context, spec, contentIntent)
    }

    fun cancel(context: Context, notificationId: Int) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA) return
        context.getSystemService(NotificationManager::class.java).cancel(notificationId)
    }

    /** Retira todas las copias activas (al apagar el interruptor). */
    fun cancelAll(context: Context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA) return
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.activeNotifications.filter { it.notification.channelId == CHANNEL_ID }.forEach { manager.cancel(it.id) }
    }

    @RequiresApi(Build.VERSION_CODES.BAKLAVA)
    private fun canPost(context: Context): Boolean {
        val granted = context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        return granted && context.getSystemService(NotificationManager::class.java).canPostPromotedNotifications()
    }

    @RequiresApi(Build.VERSION_CODES.BAKLAVA)
    private fun post(context: Context, spec: LiveUpdateSpec, contentIntent: PendingIntent?) {
        val manager = context.getSystemService(NotificationManager::class.java)
        // Importancia baja: sin sonido, pero por encima de IMPORTANCE_MIN, que impide la promoción.
        manager.createNotificationChannel(NotificationChannel(CHANNEL_ID, "Live Updates", NotificationManager.IMPORTANCE_LOW))
        val style = Notification.ProgressStyle()
            .setProgress(spec.progress)
            .setProgressSegments(listOf(Notification.ProgressStyle.Segment(spec.max)))
        val builder = Notification.Builder(context, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(spec.title)
            .setContentText(spec.text)
            .setCategory(Notification.CATEGORY_PROGRESS)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setStyle(style)
            // `setRequestPromotedOngoing` y su constante son de la API 36.1 y el SDK 36 no las trae:
            // se usa la clave literal del extra, que Android 16 ignora y 16 QPR2+ lee.
            .addExtras(android.os.Bundle().apply { putBoolean(EXTRA_REQUEST_PROMOTED_ONGOING, true) })
        if (contentIntent != null) builder.setContentIntent(contentIntent)
        manager.notify(spec.notificationId, builder.build())
    }
}
