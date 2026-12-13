package com.islaburbuja.android

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import uniffi.isla_core.eventSample
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import uniffi.isla_core.ColorSource
import uniffi.isla_core.ContentAnimation
import uniffi.isla_core.EntryAnimation
import uniffi.isla_core.EventConfig
import uniffi.isla_core.EventKind
import uniffi.isla_core.EventSide
import uniffi.isla_core.IconEffect
import uniffi.isla_core.IconShape
import uniffi.isla_core.IconStyle
import uniffi.isla_core.IslandConfig

private val EVENT_PALETTE = listOf(0xFF6750A4, 0xFF006A6A, 0xFFB3261E, 0xFF386A20, 0xFF9A6700, 0xFF1D6FA5)
private val NIGHT_PALETTE = listOf(0xFFD0BCFF, 0xFF4DDADA, 0xFFFFB4AB, 0xFF9CD67D, 0xFFFFC857, 0xFF9ECAFF)
private const val MAX_VARIANT = 15

/** Editor por evento con cuatro pestañas: contenido, icono, color y animación de entrada. */
@Composable
fun EventsSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    var selected by remember { mutableStateOf<EventKind?>(null) }
    var tab by remember { mutableIntStateOf(0) }
    val context = LocalContext.current

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Eventos", style = MaterialTheme.typography.titleMedium)
        config.events.forEach { e ->
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                OutlinedButton(onClick = { selected = if (selected == e.kind) null else e.kind; tab = 0 }, Modifier.weight(1f)) {
                    Text((if (selected == e.kind) "▾ " else "▸ ") + e.kind.label())
                }
                Switch(
                    checked = e.enabled,
                    onCheckedChange = { on -> onChange(config.withEvent(e.copy(enabled = on))) },
                    modifier = Modifier.padding(start = 8.dp),
                )
            }
            if (selected == e.kind) EventEditor(e, tab, { tab = it }, onPreview = { sample -> ConfigStore.save(context, config); sample?.let { SystemEventsReceiver.send(context, it) } }) { onChange(config.withEvent(it)) }
        }
    }
}

private fun IslandConfig.withEvent(updated: EventConfig) =
    copy(events = events.map { if (it.kind == updated.kind) updated else it })

@Composable
private fun EventEditor(e: EventConfig, tab: Int, onTab: (Int) -> Unit, onPreview: (uniffi.isla_core.IslandEvent?) -> Unit, onChange: (EventConfig) -> Unit) {
    val titles = listOf("Contenido", "Icono", "Color", "Entrada")
    Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(start = 8.dp)) {
        Button(onClick = { onPreview(eventSample(e.kind, e.thresholdPercent)) }, enabled = e.enabled && e.kind != EventKind.PERIPHERAL_BATTERY) { Text(if (e.enabled) "Animar" else "Activa el evento para verlo") }
        TabRow(selectedTabIndex = tab) {
            titles.forEachIndexed { i, t -> Tab(selected = tab == i, onClick = { onTab(i) }, text = { Text(t) }) }
        }
        when (tab) {
            0 -> {
                Text("Lado de la cámara")
                Chips(EventSide.values().toList(), e.side, { if (it == EventSide.LEFT) "Izquierda" else "Derecha" }) { onChange(e.copy(side = it)) }
                Text("Variante ${e.content.variant}")
                Slider(
                    value = e.content.variant.toFloat(),
                    onValueChange = { v -> onChange(e.copy(content = e.content.copy(variant = v.toInt().toUInt()))) },
                    valueRange = 0f..MAX_VARIANT.toFloat(), steps = MAX_VARIANT - 1,
                )
                Text("Movimiento")
                Chips(ContentAnimation.values().toList(), e.content.animation, {
                    when (it) { ContentAnimation.FIXED -> "Fijo"; ContentAnimation.MOTION -> "Movimiento"; ContentAnimation.STRUCK -> "Percusión" }
                }) { onChange(e.copy(content = e.content.copy(animation = it))) }
                Text("Velocidad ${e.content.speedPercent} %")
                Slider(
                    value = e.content.speedPercent.toFloat(),
                    onValueChange = { v -> onChange(e.copy(content = e.content.copy(speedPercent = v.toInt().toUInt()))) },
                    valueRange = 25f..300f,
                )
                if (e.kind == EventKind.BATTERY_LOW) {
                    val t = e.thresholdPercent ?: 5u
                    Text("Aviso al llegar al $t %")
                    Slider(
                        value = t.toFloat(),
                        onValueChange = { v -> onChange(e.copy(thresholdPercent = v.toInt().coerceIn(1, 100).toUInt())) },
                        valueRange = 1f..100f,
                    )
                }
            }
            1 -> {
                Text("Estilo")
                Chips(IconStyle.values().toList(), e.icon.style, {
                    when (it) { IconStyle.FILLED -> "Relleno"; IconStyle.TONAL -> "Tonal"; IconStyle.SIMPLE -> "Simple" }
                }) { onChange(e.copy(icon = e.icon.copy(style = it))) }
                Text("Forma")
                Chips(IconShape.values().toList(), e.icon.shape, {
                    when (it) {
                        IconShape.SQUIRCLE -> "Squircle"; IconShape.ROUNDED_SQUARE -> "Cuadrado redondeado"
                        IconShape.SQUARE -> "Cuadrado"; IconShape.CIRCLE -> "Círculo"
                        IconShape.ORGANIC -> "Orgánica"; IconShape.OVAL -> "Óvalo"
                    }
                }) { onChange(e.copy(icon = e.icon.copy(shape = it))) }
                Text("Efecto")
                Chips(IconEffect.values().toList(), e.icon.effect, {
                    when (it) {
                        IconEffect.NORMAL -> "Normal"; IconEffect.GLASS -> "Cristal"; IconEffect.SOFT_GLASS -> "Cristal suave"
                        IconEffect.HUE -> "Tono"; IconEffect.HOLOGRAM -> "Holograma"
                    }
                }) { onChange(e.copy(icon = e.icon.copy(effect = it))) }
            }
            2 -> {
                Chips(ColorSource.values().toList(), e.color.source, { if (it == ColorSource.SYSTEM) "Del tema (Monet)" else "Propio" }) {
                    onChange(e.copy(color = e.color.copy(source = it)))
                }
                if (e.color.source == ColorSource.CUSTOM) {
                    Text("Color de día")
                    Swatches(EVENT_PALETTE) { argb -> onChange(e.copy(color = e.color.copy(dayArgb = argb.toUInt()))) }
                    Text("Color de noche")
                    Swatches(NIGHT_PALETTE) { argb -> onChange(e.copy(color = e.color.copy(nightArgb = argb.toUInt()))) }
                }
            }
            else -> {
                Text("Efecto al dispararse")
                Chips(EntryAnimation.values().toList(), e.entry, { it.label() }) { onChange(e.copy(entry = it)) }
            }
        }
    }
}

@Composable
private fun <T> Chips(values: List<T>, current: T, label: (T) -> String, onPick: (T) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        values.forEach { v -> OutlinedButton(onClick = { onPick(v) }) { Text((if (v == current) "● " else "") + label(v)) } }
    }
}

@Composable
private fun Swatches(colors: List<Long>, onPick: (Long) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        colors.forEach { argb ->
            Button(onClick = { onPick(argb) }, colors = ButtonDefaults.buttonColors(containerColor = Color(argb.toInt()))) { Text("●") }
        }
    }
}

private fun EntryAnimation.label() = when (this) {
    EntryAnimation.NONE -> "Ninguna"; EntryAnimation.SPARKS -> "Chispas"; EntryAnimation.RADAR -> "Radar"
    EntryAnimation.RIPPLE -> "Ondas"; EntryAnimation.HALO -> "Halo"; EntryAnimation.PIXELS -> "Píxeles"
    EntryAnimation.GLYPH -> "Glifos"; EntryAnimation.VICE -> "Vice"; EntryAnimation.GEMINI -> "Géminis"
    EntryAnimation.HALFTONE -> "Semitono"; EntryAnimation.OUTLINE -> "Contorno"
}

private fun EventKind.label() = when (this) {
    EventKind.CHARGE_STARTED -> "Carga iniciada"; EventKind.CHARGE_STOPPED -> "Carga detenida"
    EventKind.BATTERY_LOW -> "Batería baja"; EventKind.POWER_SAVER_ON -> "Ahorro de energía activado"
    EventKind.POWER_SAVER_OFF -> "Ahorro de energía desactivado"; EventKind.WIFI_CONNECTED -> "Wi-Fi conectado"
    EventKind.WIFI_DISCONNECTED -> "Wi-Fi desconectado"; EventKind.HOTSPOT_ON -> "Punto de acceso activado"
    EventKind.HOTSPOT_OFF -> "Punto de acceso desactivado"; EventKind.VPN_ON -> "VPN activada"
    EventKind.VPN_OFF -> "VPN desactivada"; EventKind.BLUETOOTH_ON -> "Bluetooth activado"
    EventKind.BLUETOOTH_OFF -> "Bluetooth desactivado"; EventKind.HEADPHONES_CONNECTED -> "Auriculares conectados"
    EventKind.HEADPHONES_DISCONNECTED -> "Auriculares desconectados"; EventKind.LOCATION_ON -> "Ubicación activada"
    EventKind.LOCATION_OFF -> "Ubicación desactivada"; EventKind.DEVICE_UNLOCKED -> "Dispositivo desbloqueado"
    EventKind.SOUND_MODE_CHANGED -> "Modo de sonido"; EventKind.DND_ON -> "No molestar activado"
    EventKind.DND_OFF -> "No molestar desactivado"; EventKind.ADAPTIVE_BRIGHTNESS_ON -> "Brillo adaptativo activado"
    EventKind.ADAPTIVE_BRIGHTNESS_OFF -> "Brillo adaptativo desactivado"; EventKind.DARK_THEME_CHANGED -> "Tema oscuro"
    EventKind.AUTO_ROTATE_ON -> "Giro automático activado"; EventKind.AUTO_ROTATE_OFF -> "Giro automático desactivado"
    EventKind.USB_CONNECTED -> "USB conectado"; EventKind.USB_DISCONNECTED -> "USB desconectado"
    EventKind.PERIPHERAL_BATTERY -> "Batería de periféricos"; EventKind.MICROPHONE_IN_USE -> "Micrófono en uso"
    EventKind.CAMERA_IN_USE -> "Cámara en uso"
}
