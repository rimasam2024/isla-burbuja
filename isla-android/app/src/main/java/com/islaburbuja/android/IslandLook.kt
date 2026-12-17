package com.islaburbuja.android

import androidx.compose.foundation.border
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import uniffi.isla_core.AnimationConfig
import uniffi.isla_core.AppearanceConfig
import uniffi.isla_core.ColorSource
import uniffi.isla_core.DayNightColor
import uniffi.isla_core.SurfaceMode
import uniffi.isla_core.TouchEffect

/** Apariencia y animación efectivas (ya resueltas por perfil) más el modo día o noche. */
data class IslandLook(val appearance: AppearanceConfig, val animation: AnimationConfig, val dark: Boolean)

val LocalIslandLook = staticCompositionLocalOf<IslandLook?> { null }

private fun UInt.argbColor() = Color(toInt())

/** Color propio de día o de noche, o `fallback` (el del tema) si el origen es «Sistema». */
fun DayNightColor.resolve(dark: Boolean, fallback: Color): Color =
    if (source == ColorSource.SYSTEM) fallback else (if (dark) nightArgb else dayArgb).argbColor()

/** Color del fondo según el modo de superficie: opaco, semitransparente o sin fondo. */
fun IslandLook?.surfaceColor(themeColor: Color): Color {
    if (this == null) return themeColor
    val base = appearance.background.resolve(dark, themeColor)
    return when (appearance.surface.mode) {
        SurfaceMode.SOLID -> base
        SurfaceMode.TRANSLUCENT -> base.copy(alpha = base.alpha * appearance.surface.opacityPercent.toFloat() / 100f)
        SurfaceMode.TRANSPARENT -> Color.Transparent
    }
}

fun IslandLook?.isSolid() = this == null || appearance.surface.mode == SurfaceMode.SOLID

/**
 * Sombra, luz suave (glow) y borde de la cápsula. `pressed` activa el efecto al tocar
 * «Glow»; el resto de efectos (pulso y velo) los aplica `IslandShape`.
 */
fun Modifier.islandDecor(look: IslandLook?, shape: Shape, glowFallback: Color, pressed: Boolean = false): Modifier {
    if (look == null) return this
    val a = look.appearance
    var m: Modifier = this
    val glowOn = a.glow.enabled || (pressed && a.touchEffect == TouchEffect.GLOW)
    if (glowOn) {
        val base = a.glow.color.resolve(look.dark, glowFallback)
        val intensity = a.glow.intensityPercent.toFloat() / 100f
        val color = base.copy(alpha = (base.alpha * intensity).coerceIn(0f, 1f))
        val radius = a.glow.radiusDp
        m = m.drawBehind {
            // El contorno real de la forma; el interior se recorta para que solo se vea la luz exterior.
            val outline = shape.createOutline(size, layoutDirection, this)
            val path = androidx.compose.ui.graphics.Path()
            when (outline) {
                is androidx.compose.ui.graphics.Outline.Rounded -> path.addRoundRect(outline.roundRect)
                is androidx.compose.ui.graphics.Outline.Generic -> path.addPath(outline.path)
                is androidx.compose.ui.graphics.Outline.Rectangle -> path.addRect(outline.rect)
            }
            drawIntoCanvas { canvas ->
                val paint = androidx.compose.ui.graphics.Paint()
                paint.asFrameworkPaint().apply {
                    this.color = color.toArgb()
                    setShadowLayer(radius.dp.toPx(), 0f, 0f, color.toArgb())
                }
                canvas.save()
                canvas.clipPath(path, androidx.compose.ui.graphics.ClipOp.Difference)
                canvas.drawPath(path, paint)
                canvas.restore()
            }
        }
    }
    if (a.shadow.enabled && a.shadow.elevationDp > 0f && a.surface.mode != SurfaceMode.TRANSPARENT) {
        val c = a.shadow.colorArgb.argbColor()
        m = m.shadow(a.shadow.elevationDp.dp, shape, clip = false, ambientColor = c, spotColor = c)
    }
    if (a.border.enabled && a.border.widthDp > 0f) {
        m = m.border(a.border.widthDp.dp, a.border.color.resolve(look.dark, Color.White.copy(alpha = 0.2f)), shape)
    }
    return m
}

/** Degradado oscuro en la parte alta que suaviza el recorte de la cámara. */
fun Modifier.cutoutGradient(look: IslandLook?): Modifier {
    val g = look?.appearance?.cutoutGradient ?: return this
    if (!g.enabled) return this
    val strength = g.strengthPercent.toFloat() / 100f
    return drawBehind {
        drawRect(
            androidx.compose.ui.graphics.Brush.verticalGradient(
                0f to Color.Black.copy(alpha = strength),
                0.6f to Color.Transparent,
                endY = size.height,
            ),
        )
    }
}
