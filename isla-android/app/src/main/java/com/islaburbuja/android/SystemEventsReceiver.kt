package com.islaburbuja.android

import android.bluetooth.BluetoothAdapter
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.location.LocationManager
import android.net.wifi.WifiManager
import android.os.BatteryManager
import android.os.PowerManager
import androidx.core.content.ContextCompat
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.SystemKind

/** Observa cambios del sistema mediante broadcasts; no realiza sondeos. */
class SystemEventsReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val event = when (intent.action) {
            Intent.ACTION_BATTERY_CHANGED -> {
                val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
                val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
                val plugged = intent.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0
                send(context, IslandEvent.System(SystemKind.BATTERY, level >= 0, if (level >= 0) level * 100f / scale else null, null))
                IslandEvent.System(SystemKind.CHARGING, plugged, null, null)
            }
            Intent.ACTION_POWER_CONNECTED, Intent.ACTION_POWER_DISCONNECTED -> IslandEvent.System(SystemKind.CHARGING, intent.action == Intent.ACTION_POWER_CONNECTED, null, null)
            BluetoothAdapter.ACTION_STATE_CHANGED -> IslandEvent.System(SystemKind.BLUETOOTH, intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR) == BluetoothAdapter.STATE_ON, null, null)
            WifiManager.WIFI_STATE_CHANGED_ACTION -> IslandEvent.System(SystemKind.WIFI, intent.getIntExtra(WifiManager.EXTRA_WIFI_STATE, WifiManager.WIFI_STATE_DISABLED) == WifiManager.WIFI_STATE_ENABLED, null, null)
            LocationManager.MODE_CHANGED_ACTION -> IslandEvent.System(SystemKind.LOCATION, (context.getSystemService(Context.LOCATION_SERVICE) as LocationManager).isLocationEnabled, null, null)
            PowerManager.ACTION_POWER_SAVE_MODE_CHANGED -> IslandEvent.System(SystemKind.POWER_SAVER, (context.getSystemService(Context.POWER_SERVICE) as PowerManager).isPowerSaveMode, null, null)
            Intent.ACTION_USER_PRESENT -> IslandEvent.System(SystemKind.UNLOCK, true, null, null)
            else -> null
        }
        event?.let { send(context, it) }
    }

    companion object {
        fun register(context: Context): SystemEventsReceiver {
            val receiver = SystemEventsReceiver()
            val filter = IntentFilter().apply {
                addAction(Intent.ACTION_BATTERY_CHANGED); addAction(Intent.ACTION_POWER_CONNECTED); addAction(Intent.ACTION_POWER_DISCONNECTED)
                addAction(BluetoothAdapter.ACTION_STATE_CHANGED); addAction(WifiManager.WIFI_STATE_CHANGED_ACTION)
                addAction(LocationManager.MODE_CHANGED_ACTION); addAction(PowerManager.ACTION_POWER_SAVE_MODE_CHANGED); addAction(Intent.ACTION_USER_PRESENT)
            }
            ContextCompat.registerReceiver(context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
            context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))?.let { receiver.onReceive(context, it) }
            return receiver
        }

        internal fun send(context: Context, event: IslandEvent) {
            val intent = Intent(IslandNotificationListener.ACTION_EVENT).setPackage(context.packageName)
            when (event) {
                is IslandEvent.System -> intent.putExtra("event_type", "system").putExtra("kind", event.kind.name).putExtra("on", event.on).also { event.value?.let { value -> it.putExtra("value", value) } }.also { event.label?.let { label -> it.putExtra("label", label) } }
                else -> return
            }
            context.sendBroadcast(intent)
        }
    }
}
