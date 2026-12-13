package com.islaburbuja.android

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import uniffi.isla_core.AppearanceConfig
import uniffi.isla_core.BounceLevel
import uniffi.isla_core.ColorSource
import uniffi.isla_core.ExpansionStyle
import uniffi.isla_core.IslandConfig
import uniffi.isla_core.TouchEffect

private val PALETTE = listOf(0xFF000000, 0xFF1D1B20, 0xFF3B2A5C, 0xFF0B3D2E, 0xFF3D1A24, 0xFFFFFFFF, 0xFFE8DEF8)

/** Apariencia de la cápsula y animaciones (esquema de la Fase 2b); cada cambio actualiza `config`. */
@Composable
fun LookSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    val a = config.appearance
    val anim = config.animation
    fun look(f: (AppearanceConfig) -> AppearanceConfig) = onChange(config.copy(appearance = f(a)))
    fun toggle(on: Boolean) = if (on) "sí" else "no"

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Apariencia de la cápsula", style = MaterialTheme.typography.titleMedium)
        Text("Fondo")
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { look { it.copy(background = it.background.copy(source = ColorSource.SYSTEM)) } }) { Text("Del tema (Monet)") }
            OutlinedButton(onClick = { look { it.copy(background = it.background.copy(source = ColorSource.CUSTOM)) } }) { Text("Propio") }
        }
        if (a.background.source == ColorSource.CUSTOM) {
            Text("Color de día")
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PALETTE.forEach { argb -> Button(onClick = { look { it.copy(background = it.background.copy(dayArgb = argb.toUInt())) } }, colors = ButtonDefaults.buttonColors(containerColor = Color(argb.toInt()))) { Text("●") } }
            }
            Text("Color de noche")
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PALETTE.forEach { argb -> Button(onClick = { look { it.copy(background = it.background.copy(nightArgb = argb.toUInt())) } }, colors = ButtonDefaults.buttonColors(containerColor = Color(argb.toInt()))) { Text("●") } }
            }
            val alpha = (a.background.dayArgb shr 24).toInt().toFloat()
            Text("Opacidad: ${(alpha / 255f * 100).toInt()} %")
            Slider(value = alpha / 255f, onValueChange = { v ->
                val al = (v * 255f).toInt().toUInt()
                look { it.copy(background = it.background.copy(dayArgb = (it.background.dayArgb and 0x00FFFFFFu) or (al shl 24), nightArgb = (it.background.nightArgb and 0x00FFFFFFu) or (al shl 24))) }
            }, valueRange = 0.3f..1f)
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { look { it.copy(border = it.border.copy(enabled = !it.border.enabled)) } }) { Text("Borde: ${toggle(a.border.enabled)}") }
            OutlinedButton(onClick = { look { it.copy(shadow = it.shadow.copy(enabled = !it.shadow.enabled)) } }) { Text("Sombra: ${toggle(a.shadow.enabled)}") }
            OutlinedButton(onClick = { look { it.copy(glow = it.glow.copy(enabled = !it.glow.enabled)) } }) { Text("Glow: ${toggle(a.glow.enabled)}") }
            OutlinedButton(onClick = { look { it.copy(cutoutGradient = it.cutoutGradient.copy(enabled = !it.cutoutGradient.enabled)) } }) { Text("Degradado: ${toggle(a.cutoutGradient.enabled)}") }
        }
        if (a.glow.enabled) {
            Text("Intensidad del glow: ${a.glow.intensityPercent} %")
            Slider(value = a.glow.intensityPercent.toFloat(), onValueChange = { v -> look { it.copy(glow = it.glow.copy(intensityPercent = v.toInt().toUInt())) } }, valueRange = 0f..100f)
        }
        Text("Efecto al tocar")
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TouchEffect.values().forEach { e ->
                OutlinedButton(onClick = { look { it.copy(touchEffect = e) } }) { Text((if (a.touchEffect == e) "● " else "") + e.label()) }
            }
        }

        Text("Animaciones", style = MaterialTheme.typography.titleMedium)
        fun anim(f: (uniffi.isla_core.AnimationConfig) -> uniffi.isla_core.AnimationConfig) = onChange(config.copy(animation = f(anim)))
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ExpansionStyle.values().forEach { s ->
                OutlinedButton(onClick = { anim { it.copy(expansion = s) } }) { Text((if (config.animation.expansion == s) "● " else "") + (if (s == ExpansionStyle.FRUIT) "Como una fruta" else "Como un robot")) }
            }
        }
        Text("Rebote")
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            BounceLevel.values().forEach { b ->
                OutlinedButton(onClick = { anim { it.copy(bounce = b) } }) { Text((if (config.animation.bounce == b) "● " else "") + b.label()) }
            }
        }
        Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            OutlinedButton(onClick = { anim { it.copy(durationPercent = (it.durationPercent.toInt() - 10).coerceAtLeast(25).toUInt()) } }) { Text("−") }
            Text("Duración ${config.animation.durationPercent} %", Modifier.weight(1f).padding(horizontal = 12.dp))
            OutlinedButton(onClick = { anim { it.copy(durationPercent = (it.durationPercent.toInt() + 10).coerceAtMost(300).toUInt()) } }) { Text("+") }
        }
        OutlinedButton(onClick = { anim { it.copy(reduce = !it.reduce) } }, Modifier.fillMaxWidth()) { Text("Disminuir animaciones: ${toggle(config.animation.reduce)}") }
    }
}

private fun TouchEffect.label() = when (this) {
    TouchEffect.NONE -> "Ninguno"
    TouchEffect.RIPPLE -> "Velo"
    TouchEffect.PULSE -> "Pulso"
    TouchEffect.GLOW -> "Luz"
}

private fun BounceLevel.label() = when (this) {
    BounceLevel.NONE -> "Ninguno"
    BounceLevel.NORMAL -> "Normal"
    BounceLevel.HIGH -> "Alto"
    BounceLevel.MAX -> "Máx."
}
