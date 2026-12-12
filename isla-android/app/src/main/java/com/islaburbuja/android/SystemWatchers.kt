package com.islaburbuja.android

import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.database.ContentObserver
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import androidx.core.content.ContextCompat
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.SystemKind

/**
 * Detectores por eventos de los cambios del sistema que no cubre `SystemEventsReceiver`:
 * punto de acceso, VPN, auriculares, modo de sonido, No molestar, brillo adaptativo, tema
 * oscuro y giro automático. Sin sondeos: callbacks, observadores y broadcasts.
 */
class SystemWatchers(private val context: Context) {
    private val handler = Handler(Looper.getMainLooper())
    private val audio = context.getSystemService(AudioManager::class.java)
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)
    private val notifications = context.getSystemService(NotificationManager::class.java)

    private var started = false
    private var dark = false
    private var headphones = false
    private var autoBrightness = false
    private var autoRotate = false
    private val vpnNetworks = mutableSetOf<Network>()

    private fun emit(kind: SystemKind, on: Boolean, label: String? = null) =
        SystemEventsReceiver.send(context, IslandEvent.System(kind, on, null, label))

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(c: Context, intent: Intent) {
            when (intent.action) {
                // Difusión no documentada pero estable: wifi_state 13 = punto de acceso activado.
                AP_STATE_CHANGED -> when (intent.getIntExtra("wifi_state", -1) % 10) {
                    3 -> emit(SystemKind.HOTSPOT, true)
                    1 -> emit(SystemKind.HOTSPOT, false)
                }
                AudioManager.RINGER_MODE_CHANGED_ACTION -> emit(SystemKind.SOUND_MODE, true, ringerLabel())
                NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED -> emit(SystemKind.DND, dndOn())
                Intent.ACTION_CONFIGURATION_CHANGED -> {
                    val night = isNight()
                    if (night != dark) { dark = night; emit(SystemKind.DARK_THEME, night, if (night) "Oscuro" else "Claro") }
                }
            }
        }
    }

    private val vpnCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            val wasOff = vpnNetworks.isEmpty()
            vpnNetworks += network
            if (wasOff) emit(SystemKind.VPN, true)
        }
        override fun onLost(network: Network) {
            if (vpnNetworks.remove(network) && vpnNetworks.isEmpty()) emit(SystemKind.VPN, false)
        }
    }

    private val audioCallback = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) = refreshHeadphones()
        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) = refreshHeadphones()
    }

    private val settingsObserver = object : ContentObserver(handler) {
        override fun onChange(selfChange: Boolean) {
            val brightness = readAutoBrightness()
            if (brightness != autoBrightness) { autoBrightness = brightness; emit(SystemKind.ADAPTIVE_BRIGHTNESS, brightness) }
            val rotate = readAutoRotate()
            if (rotate != autoRotate) { autoRotate = rotate; emit(SystemKind.AUTO_ROTATE, rotate) }
        }
    }

    fun start() {
        if (started) return
        started = true
        dark = isNight()
        headphones = hasHeadphones()
        autoBrightness = readAutoBrightness()
        autoRotate = readAutoRotate()
        val filter = IntentFilter().apply {
            addAction(AP_STATE_CHANGED); addAction(AudioManager.RINGER_MODE_CHANGED_ACTION)
            addAction(NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED); addAction(Intent.ACTION_CONFIGURATION_CHANGED)
        }
        ContextCompat.registerReceiver(context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        runCatching {
            val request = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_VPN)
                .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN).build()
            connectivity.registerNetworkCallback(request, vpnCallback, handler)
        }
        audio.registerAudioDeviceCallback(audioCallback, handler)
        context.contentResolver.registerContentObserver(Settings.System.CONTENT_URI, true, settingsObserver)
    }

    fun stop() {
        if (!started) return
        started = false
        runCatching { context.unregisterReceiver(receiver) }
        runCatching { connectivity.unregisterNetworkCallback(vpnCallback) }
        audio.unregisterAudioDeviceCallback(audioCallback)
        context.contentResolver.unregisterContentObserver(settingsObserver)
        vpnNetworks.clear()
    }

    private fun refreshHeadphones() {
        val now = hasHeadphones()
        if (now != headphones) { headphones = now; emit(SystemKind.HEADPHONES, now) }
    }

    private fun hasHeadphones() = audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).any {
        it.type in HEADPHONE_TYPES
    }

    private fun isNight() = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    private fun dndOn() = notifications.currentInterruptionFilter.let { it != NotificationManager.INTERRUPTION_FILTER_ALL && it != NotificationManager.INTERRUPTION_FILTER_UNKNOWN }
    private fun readAutoBrightness() = Settings.System.getInt(context.contentResolver, Settings.System.SCREEN_BRIGHTNESS_MODE, 0) == Settings.System.SCREEN_BRIGHTNESS_MODE_AUTOMATIC
    private fun readAutoRotate() = Settings.System.getInt(context.contentResolver, Settings.System.ACCELEROMETER_ROTATION, 0) == 1
    private fun ringerLabel() = when (audio.ringerMode) {
        AudioManager.RINGER_MODE_SILENT -> "Silencio"
        AudioManager.RINGER_MODE_VIBRATE -> "Vibración"
        else -> "Sonido"
    }

    private companion object {
        const val AP_STATE_CHANGED = "android.net.wifi.WIFI_AP_STATE_CHANGED"
        val HEADPHONE_TYPES = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_USB_HEADSET,
        )
    }
}

internal fun systemTitle(event: IslandEvent.System): String {
    fun pick(on: String, off: String) = if (event.on) on else off
    return when (event.kind) {
        SystemKind.BATTERY -> event.value?.let { "Batería ${it.toInt()} %" } ?: "Batería"
        SystemKind.CHARGING -> pick("Cargando", "Sin cargador")
        SystemKind.BLUETOOTH -> pick("Bluetooth activado", "Bluetooth desactivado")
        SystemKind.USB -> pick("USB conectado", "USB desconectado")
        SystemKind.WIFI -> pick("Wi-Fi conectado", "Wi-Fi desconectado")
        SystemKind.LOCATION -> pick("Ubicación en uso", "Ubicación libre")
        SystemKind.POWER_SAVER -> pick("Ahorro de batería activado", "Ahorro de batería desactivado")
        SystemKind.UNLOCK -> "Desbloqueado"
        SystemKind.MICROPHONE -> pick("Micrófono en uso", "Micrófono libre")
        SystemKind.CAMERA -> pick("Cámara en uso", "Cámara libre")
        SystemKind.HOTSPOT -> pick("Punto de acceso activado", "Punto de acceso desactivado")
        SystemKind.VPN -> pick("VPN activada", "VPN desactivada")
        SystemKind.HEADPHONES -> pick("Auriculares conectados", "Auriculares desconectados")
        SystemKind.SOUND_MODE -> "Sonido: ${event.label.orEmpty()}"
        SystemKind.DND -> pick("No molestar activado", "No molestar desactivado")
        SystemKind.ADAPTIVE_BRIGHTNESS -> pick("Brillo adaptativo activado", "Brillo adaptativo desactivado")
        SystemKind.DARK_THEME -> pick("Tema oscuro", "Tema claro")
        SystemKind.AUTO_ROTATE -> pick("Giro automático activado", "Giro automático desactivado")
    }
}
