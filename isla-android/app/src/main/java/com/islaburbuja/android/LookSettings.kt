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
import uniffi.isla_core.SurfaceMode
import uniffi.isla_core.TouchEffect
import kotlin.math.roundToInt

private val PALETTE = listOf(0xFF000000, 0xFF1D1B20, 0xFF3B2A5C, 0xFF0B3D2E, 0xFF3D1A24, 0xFFFFFFFF, 0xFFE8DEF8)

/** Apariencia de la cápsula y animaciones (esquema de la Fase 2b); cada cambio actualiza `config`. */
@Composable
fun LookSettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    val a = config.appearance
    fun look(f: (AppearanceConfig) -> AppearanceConfig) = onChange(config.copy(appearance = f(a)))
    fun anim(f: (uniffi.isla_core.AnimationConfig) -> uniffi.isla_core.AnimationConfig) = onChange(config.copy(animation = f(config.animation)))
    val day = a.background.dayArgb.toLong() or 0xFF000000L
    val night = a.background.nightArgb.toLong() or 0xFF000000L
    val colors = PALETTE.map { it.toLong().let { c -> "#%06X".format(c and 0xFFFFFF) to c } }

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        SettingsGroup("Superficie") {
            SegmentedChoice(
                listOf(SurfaceMode.SOLID to "Opaco", SurfaceMode.TRANSLUCENT to "Translúcido", SurfaceMode.TRANSPARENT to "Transparente"),
                a.surface.mode,
            ) { m -> look { it.copy(surface = it.surface.copy(mode = m)) } }
            if (a.surface.mode == SurfaceMode.TRANSLUCENT) {
                Text("Opacidad del fondo: ${a.surface.opacityPercent} %")
                Slider(value = a.surface.opacityPercent.toFloat(), onValueChange = { v -> look { it.copy(surface = it.surface.copy(opacityPercent = ((v / 5f).roundToInt() * 5).toUInt())) } }, valueRange = 20f..95f)
            }
            if (a.surface.mode == SurfaceMode.TRANSPARENT) {
                Text("Sin fondo: solo se ve el contenido, con una sombra suave en el texto para que se lea.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        SettingsGroup("Color del fondo") {
            SegmentedChoice(listOf(ColorSource.SYSTEM to "Del tema", ColorSource.CUSTOM to "Propio"), a.background.source) { src -> look { it.copy(background = it.background.copy(source = src)) } }
            if (a.background.source == ColorSource.CUSTOM) {
                Text("De día")
                SwatchRow(colors, day) { argb -> look { it.copy(background = it.background.copy(dayArgb = argb.toUInt())) } }
                Text("De noche")
                SwatchRow(colors, night) { argb -> look { it.copy(background = it.background.copy(nightArgb = argb.toUInt())) } }
            }
        }
        SettingsGroup("Contorno") {
            ToggleRow("Borde", a.border.enabled) { v -> look { it.copy(border = it.border.copy(enabled = v)) } }
            ToggleRow("Sombra", a.shadow.enabled) { v -> look { it.copy(shadow = it.shadow.copy(enabled = v)) } }
            ToggleRow("Brillo (glow)", a.glow.enabled) { v -> look { it.copy(glow = it.glow.copy(enabled = v)) } }
            if (a.glow.enabled) {
                Text("Intensidad del brillo: ${a.glow.intensityPercent} %")
                Slider(value = a.glow.intensityPercent.toFloat(), onValueChange = { v -> look { it.copy(glow = it.glow.copy(intensityPercent = v.toInt().toUInt())) } }, valueRange = 0f..100f)
            }
            ToggleRow("Degradado sobre la cámara", a.cutoutGradient.enabled) { v -> look { it.copy(cutoutGradient = it.cutoutGradient.copy(enabled = v)) } }
        }
        SettingsGroup("Al tocar") {
            SegmentedChoice(TouchEffect.values().map { it to it.label() }, a.touchEffect) { e -> look { it.copy(touchEffect = e) } }
        }
        SettingsGroup("Animaciones") {
            SegmentedChoice(listOf(ExpansionStyle.FRUIT to "Como una fruta", ExpansionStyle.ROBOT to "Como un robot"), config.animation.expansion) { s -> anim { it.copy(expansion = s) } }
            Text("Rebote")
            SegmentedChoice(BounceLevel.values().map { it to it.label() }, config.animation.bounce) { b -> anim { it.copy(bounce = b) } }
            Text("Duración: ${config.animation.durationPercent} %")
            Slider(value = config.animation.durationPercent.toFloat(), onValueChange = { v -> anim { it.copy(durationPercent = ((v / 5f).roundToInt() * 5).toUInt()) } }, valueRange = 25f..300f)
            ToggleRow("Disminuir animaciones", config.animation.reduce) { v -> anim { it.copy(reduce = v) } }
        }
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
