package com.islaburbuja.android

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import uniffi.isla_core.HapticIntensity
import uniffi.isla_core.HapticsConfig
import uniffi.isla_core.IslandConfig

/** Intensidad de la vibración y en qué momentos se aplica. */
@Composable
fun HapticsSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    val context = LocalContext.current
    val h = config.haptics
    fun update(next: HapticsConfig, test: Boolean = false) {
        onChange(config.copy(haptics = next))
        if (test) Haptics.play(context, next.copy(inApp = true), HapticMoment.IN_APP)
    }
    fun on(v: Boolean) = if (v) "sí" else "no"
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Hápticos", style = MaterialTheme.typography.titleMedium)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            HapticIntensity.values().forEach { i ->
                OutlinedButton(onClick = { update(h.copy(intensity = i), test = true) }) {
                    Text((if (h.intensity == i) "● " else "") + when (i) {
                        HapticIntensity.NONE -> "No"; HapticIntensity.LIGHT -> "Suave"
                        HapticIntensity.MEDIUM -> "Media"; HapticIntensity.STRONG -> "Fuerte"
                    })
                }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { update(h.copy(openClose = !h.openClose)) }) { Text("Abrir y cerrar: ${on(h.openClose)}") }
            OutlinedButton(onClick = { update(h.copy(gestures = !h.gestures)) }) { Text("Gestos: ${on(h.gestures)}") }
            OutlinedButton(onClick = { update(h.copy(inApp = !h.inApp)) }) { Text("En la app: ${on(h.inApp)}") }
        }
    }
}
