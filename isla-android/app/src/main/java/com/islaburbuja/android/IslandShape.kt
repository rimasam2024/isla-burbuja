package com.islaburbuja.android

import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.size
import uniffi.isla_core.AndroidStyle
import uniffi.isla_core.IslandMode
import uniffi.isla_core.MotionStyle
import uniffi.isla_core.UserInput
import uniffi.isla_core.motionTokens

@Composable
fun IslandShape(
    style: AndroidStyle,
    mode: IslandMode,
    motion: MotionStyle,
    modifier: Modifier = Modifier,
    title: String = "Isla Burbuja",
    onInput: (UserInput) -> Unit = {},
) {
    val tokens = motionTokens(motion).spatialDefault
    val expanded by androidx.compose.animation.core.animateFloatAsState(
        targetValue = if (mode == IslandMode.EXPANDED) 1f else if (mode == IslandMode.IDLE) 0.25f else 0.62f,
        animationSpec = spring(dampingRatio = tokens.dampingRatio, stiffness = tokens.stiffness),
        label = "island-size",
    )
    val gestures = Modifier
        .pointerInput(onInput) { detectTapGestures(onTap = { onInput(UserInput.TAP) }, onLongPress = { onInput(UserInput.LONG_PRESS) }) }
        .pointerInput(onInput) {
            var distance = 0f
            detectVerticalDragGestures(onVerticalDrag = { change, drag ->
                distance += drag
                if (distance < -48.dp.toPx()) {
                    onInput(UserInput.DISMISS)
                    distance = 0f
                    change.consume()
                }
            }, onDragEnd = { distance = 0f }, onDragCancel = { distance = 0f })
        }
    val shapeModifier = modifier.then(gestures)
    val primary = MaterialTheme.colorScheme.primary
    val secondary = MaterialTheme.colorScheme.secondary
    when (style) {
        AndroidStyle.CAPSULE, AndroidStyle.MINI_CAPSULE -> Surface(
            modifier = shapeModifier,
            shape = RoundedCornerShape(percent = 50),
            color = MaterialTheme.colorScheme.surface,
            contentColor = MaterialTheme.colorScheme.onSurface,
            tonalElevation = 4.dp,
        ) {
            Text(if (mode == IslandMode.EXPANDED) title else "", modifier = Modifier.androidxComposeSize(if (style == AndroidStyle.MINI_CAPSULE) 36f else 110f, expanded))
        }
        AndroidStyle.CIRCLES -> Canvas(shapeModifier.androidxComposeSize(110f, expanded)) {
            val radius = size.minDimension * 0.23f
            drawCircle(primary, radius, center.copy(x = size.width * 0.25f))
            drawCircle(secondary, radius, center.copy(x = size.width * 0.75f))
        }
        AndroidStyle.ARCS -> Canvas(shapeModifier.androidxComposeSize(110f, expanded)) {
            drawArc(primary, 200f, 140f, false, style = Stroke(width = 5.dp.toPx()))
            drawArc(secondary, 20f, 140f, false, style = Stroke(width = 5.dp.toPx()))
        }
    }
}

private fun Modifier.androidxComposeSize(width: Float, factor: Float) = this.then(
    Modifier.size(width.dp * factor, 36.dp * factor)
)

