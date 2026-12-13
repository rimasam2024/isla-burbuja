package com.islaburbuja.android

import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import uniffi.isla_core.EntryAnimation
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.sin

/** Dibuja la animación de entrada del evento (pestaña 4 del editor) sobre el contenido. `progress` va de 0 a 1. */
fun Modifier.entryEffect(entry: EntryAnimation, color: Color, glyph: String, progress: () -> Float): Modifier =
    if (entry == EntryAnimation.NONE) this else drawWithContent {
        drawContent()
        val p = progress()
        if (p in 0.001f..0.999f) drawEntry(entry, p, color, glyph)
    }

private fun DrawScope.drawEntry(entry: EntryAnimation, p: Float, color: Color, glyph: String) {
    val fade = 1f - p
    val center = Offset(size.width / 2, size.height / 2)
    val reach = hypot(size.width, size.height) / 2
    when (entry) {
        EntryAnimation.NONE -> Unit
        EntryAnimation.SPARKS -> repeat(14) { i ->
            val a = i * 2 * PI.toFloat() / 14
            val r = reach * 0.9f * p
            drawCircle(color.copy(alpha = fade), radius = 3f * fade + 1f, center = center + Offset(cos(a) * r, sin(a) * r * 0.6f))
        }
        EntryAnimation.RADAR -> {
            drawCircle(color.copy(alpha = fade * 0.5f), radius = reach * p, center = center, style = Stroke(2f))
            drawArc(
                brush = Brush.sweepGradient(listOf(Color.Transparent, color.copy(alpha = fade * 0.7f)), center),
                startAngle = p * 360f, sweepAngle = 70f, useCenter = true,
                topLeft = Offset(center.x - reach, center.y - reach), size = Size(reach * 2, reach * 2),
            )
        }
        EntryAnimation.RIPPLE -> repeat(3) { i ->
            val q = (p - i * 0.18f).coerceIn(0f, 1f)
            if (q > 0f) drawCircle(color.copy(alpha = (1f - q) * 0.6f), radius = reach * q, center = center, style = Stroke(3f))
        }
        EntryAnimation.HALO -> drawCircle(
            Brush.radialGradient(listOf(color.copy(alpha = fade * 0.7f), Color.Transparent), center, reach * (0.4f + p * 0.8f)),
            radius = reach, center = center,
        )
        EntryAnimation.PIXELS -> {
            val cell = 10f
            var y = 0f; var row = 0
            while (y < size.height) {
                var x = 0f; var col = 0
                while (x < size.width) {
                    val threshold = ((col * 7 + row * 13) % 10) / 10f
                    if (p < threshold + 0.3f && p > threshold - 0.3f) drawRect(color.copy(alpha = fade * 0.7f), Offset(x, y), Size(cell - 1, cell - 1))
                    x += cell; col++
                }
                y += cell; row++
            }
        }
        EntryAnimation.GLYPH -> drawIntoCanvas {
            val paint = android.graphics.Paint().apply {
                this.color = android.graphics.Color.argb((fade * 255).toInt(), (color.red * 255).toInt(), (color.green * 255).toInt(), (color.blue * 255).toInt())
                textSize = size.height * (0.8f + p * 1.4f)
                textAlign = android.graphics.Paint.Align.CENTER
            }
            it.nativeCanvas.drawText(glyph, center.x, center.y + paint.textSize / 3, paint)
        }
        EntryAnimation.VICE -> clipRect { drawRect(Brush.linearGradient(listOf(Color.Transparent, Color(0xFFFF2EA6).copy(alpha = fade * 0.6f), Color(0xFF00E5FF).copy(alpha = fade * 0.6f), Color.Transparent), Offset(size.width * (p * 2 - 1), 0f), Offset(size.width * (p * 2), size.height))) }
        EntryAnimation.GEMINI -> clipRect { drawRect(Brush.linearGradient(listOf(Color.Transparent, Color(0xFF4285F4).copy(alpha = fade * 0.6f), Color(0xFF9B72CB).copy(alpha = fade * 0.6f), Color(0xFFD96570).copy(alpha = fade * 0.6f), Color.Transparent), Offset(size.width * (p * 2 - 1), 0f), Offset(size.width * (p * 2), size.height))) }
        EntryAnimation.HALFTONE -> {
            val cell = 14f
            var y = cell / 2
            while (y < size.height) {
                var x = cell / 2
                while (x < size.width) {
                    val d = hypot(x - center.x, y - center.y) / reach
                    val r = (cell / 2) * (1f - kotlin.math.abs(d - p).coerceAtMost(0.5f) * 2f) * fade
                    if (r > 0.5f) drawCircle(color.copy(alpha = 0.8f), r, Offset(x, y))
                    x += cell
                }
                y += cell
            }
        }
        EntryAnimation.OUTLINE -> drawRoundRect(
            color.copy(alpha = fade.coerceAtLeast(0.2f)), cornerRadius = CornerRadius(size.height / 2),
            style = Stroke(width = 3f + 4f * fade),
            size = Size(size.width * (0.9f + 0.1f * p), size.height * (0.9f + 0.1f * p)),
            topLeft = Offset(size.width * 0.05f * (1f - p), size.height * 0.05f * (1f - p)),
        )
    }
}
