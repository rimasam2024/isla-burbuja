package com.islaburbuja.android

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.isla_core.IslandConfig
import uniffi.isla_core.IslandMode
import uniffi.isla_core.Orientation
import uniffi.isla_core.Placement
import uniffi.isla_core.PinnedConfig

/** Secciones de la pantalla de inicio de los ajustes: identificador, título y resumen. */
val SETTINGS_SECTIONS = listOf(
    Triple("look", "Aspecto", "Estilo, tema, color y animaciones"),
    Triple("position", "Posición y tamaño", "Coloca la isla sobre la cámara"),
    Triple("pinned", "Siempre visible", "Hora, fecha y accesos rápidos"),
    Triple("events", "Eventos", "Qué avisos muestra y cómo se ven"),
    Triple("gestures", "Gestos", "Qué hace cada toque y deslizamiento"),
    Triple("visibility", "Dónde se muestra", "Pantalla de bloqueo y apps donde se oculta"),
    Triple("haptics", "Vibración", "Intensidad y momentos"),
    Triple("liveupdates", "Live Updates", "Progreso de otras apps en Android 16+"),
    Triple("tools", "Herramientas y copia", "Controles, comidas, exportar e importar"),
    Triple("permissions", "Permisos", "Accesibilidad, notificaciones y superposición"),
    Triple("demo", "Probar la isla", "Lanza avisos de ejemplo"),
)

@Composable
fun SettingsHome(open: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        SETTINGS_SECTIONS.forEach { (id, title, summary) ->
            Card(Modifier.fillMaxWidth().clickable { open(id) }, colors = androidx.compose.material3.CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow), border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)) {
                Row(Modifier.padding(horizontal = 18.dp, vertical = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold)
                        Text(summary, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Text("\u203A", style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }
}

/**
 * Posición y tamaño de la isla. Cada cambio se aplica al momento sobre la isla real:
 * se elige la orientación, se mueve con las barras o con los botones − / + (1 dp) y se
 * puede volver a los valores de fábrica.
 */
@Composable
fun PositionSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    var orientation by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(Orientation.PORTRAIT) }
    val landscape = orientation == Orientation.LANDSCAPE
    val p = Profiles.placement(config, orientation)
    fun set(next: Placement) = onChange(Profiles.withPlacement(config, orientation, next))
    val factory = uniffi.isla_core.configDefault().android.let { if (landscape) it.landscape else it.portrait }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Mueve la isla hasta que quede justo sobre la cámara. Se ve el resultado al instante.", style = MaterialTheme.typography.bodyMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(orientation == Orientation.PORTRAIT, { orientation = Orientation.PORTRAIT }, { Text("Móvil vertical") })
            FilterChip(landscape, { orientation = Orientation.LANDSCAPE }, { Text("Móvil horizontal") })
        }
        Card(Modifier.fillMaxWidth()) {
            Column(Modifier.padding(12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                IslandShape(config.android.style, IslandMode.COMPACT, config.theme.motion, Modifier.size(p.widthDp.dp, p.heightDp.dp), title = "Vista previa", pinned = config.pinned)
            }
        }
        Text("Posición", style = MaterialTheme.typography.titleMedium)
        NudgeSlider("Izquierda ↔ derecha", p.offsetXDp, if (landscape) -200f..200f else -100f..100f) { set(p.copy(offsetXDp = it)) }
        NudgeSlider("Arriba ↕ abajo", p.offsetYDp, -50f..120f) { set(p.copy(offsetYDp = it)) }
        Text("Tamaño", style = MaterialTheme.typography.titleMedium)
        NudgeSlider("Ancho", p.widthDp, 40f..300f) { set(p.copy(widthDp = it)) }
        NudgeSlider("Alto", p.heightDp, 16f..100f) { set(p.copy(heightDp = it)) }
        OutlinedButton(onClick = { set(factory) }, Modifier.fillMaxWidth()) { Text("Restablecer valores de fábrica") }
    }
}

@Composable
private fun NudgeSlider(label: String, value: Float, range: ClosedFloatingPointRange<Float>, change: (Float) -> Unit) {
    Column {
        Text("$label: ${value.toInt()} dp")
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedButton(onClick = { change((value - 1f).coerceIn(range)) }, contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp), modifier = Modifier.size(40.dp)) { Text("−") }
            Slider(value = value.coerceIn(range), onValueChange = change, valueRange = range, modifier = Modifier.weight(1f).padding(horizontal = 8.dp))
            OutlinedButton(onClick = { change((value + 1f).coerceIn(range)) }, contentPadding = androidx.compose.foundation.layout.PaddingValues(0.dp), modifier = Modifier.size(40.dp)) { Text("+") }
        }
    }
}

/** Elementos que se muestran de forma continua en la isla. */
@Composable
fun PinnedSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    val pinned = config.pinned
    fun set(next: PinnedConfig) = onChange(config.copy(pinned = next))
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text("En reposo", style = MaterialTheme.typography.titleMedium)
        PinnedRow("Hora", "En la cápsula y en la tarjeta (también es una pestaña cuando hay avisos)", pinned.clock) { set(pinned.copy(clock = it)) }
        PinnedRow("Calendario del mes", "Junto a la hora en la tarjeta desplegada", pinned.calendar) { set(pinned.copy(calendar = it)) }
        Text("Accesos de la isla desplegada", style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 10.dp))
        PinnedRow("Linterna", null, pinned.torch) { set(pinned.copy(torch = it)) }
        PinnedRow("Escáner QR", null, pinned.qr) { set(pinned.copy(qr = it)) }
        PinnedRow("Controles", null, pinned.controls) { set(pinned.copy(controls = it)) }
        PinnedRow("Lanzador de apps", null, pinned.launcher) { set(pinned.copy(launcher = it)) }
    }
}

@Composable
private fun PinnedRow(title: String, summary: String?, checked: Boolean, change: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title)
            if (summary != null) Text(summary, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Switch(checked = checked, onCheckedChange = change)
    }
}
