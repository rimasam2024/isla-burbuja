package com.islaburbuja.android

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import uniffi.isla_core.EventConfig
import uniffi.isla_core.IconEffect
import uniffi.isla_core.IconShape
import uniffi.isla_core.IconStyle

private fun IconShape.shape(): Shape = when (this) {
    IconShape.SQUIRCLE -> RoundedCornerShape(35)
    IconShape.ROUNDED_SQUARE -> RoundedCornerShape(22)
    IconShape.SQUARE -> RoundedCornerShape(4.dp)
    IconShape.CIRCLE -> CircleShape
    IconShape.ORGANIC -> RoundedCornerShape(topStartPercent = 50, topEndPercent = 28, bottomEndPercent = 50, bottomStartPercent = 28)
    IconShape.OVAL -> RoundedCornerShape(percent = 50)
}

/**
 * Icono del evento con el color, estilo, forma y efecto configurados (esquema de la Fase 2b).
 * Sin aspecto configurado devuelve solo el glifo.
 */
@Composable
fun EventBadge(glyph: String, eventLook: EventConfig?, modifier: Modifier = Modifier, fallback: Color = MaterialTheme.colorScheme.primary) {
    if (eventLook == null) {
        Text(glyph, modifier)
        return
    }
    val dark = LocalIslandLook.current?.dark ?: false
    val base = eventLook.color.resolve(dark, fallback)
    val shape = eventLook.icon.shape.shape()
    val onBase = if (base.luminance() > 0.5f) Color.Black else Color.White
    val (bg, fg) = when (eventLook.icon.style) {
        IconStyle.FILLED -> base to onBase
        IconStyle.TONAL -> base.copy(alpha = 0.22f) to base
        IconStyle.SIMPLE -> Color.Transparent to base
    }
    val brush: Brush? = when (eventLook.icon.effect) {
        IconEffect.NORMAL -> null
        IconEffect.GLASS -> Brush.linearGradient(listOf(Color.White.copy(alpha = 0.45f), Color.White.copy(alpha = 0.05f)), Offset.Zero, Offset(40f, 40f))
        IconEffect.SOFT_GLASS -> Brush.linearGradient(listOf(Color.White.copy(alpha = 0.22f), Color.Transparent), Offset.Zero, Offset(40f, 40f))
        IconEffect.HUE -> Brush.linearGradient(listOf(base.copy(alpha = 0.9f), base.copy(red = base.blue, blue = base.red, alpha = 0.9f)))
        IconEffect.HOLOGRAM -> Brush.linearGradient(listOf(Color(0x8800E5FF), Color(0x88FF4DFF), Color(0x88FFEA00)))
    }
    Box(
        modifier
            .clip(shape)
            .background(bg)
            .drawBehind { brush?.let { drawRect(it) } }
            .padding(horizontal = 6.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center,
    ) { Text(glyph, color = fg) }
}
