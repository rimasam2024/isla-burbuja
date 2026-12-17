package com.islaburbuja.android

import androidx.compose.animation.core.spring
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.text.style.TextOverflow
import uniffi.isla_core.AndroidStyle
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.IslandMode
import uniffi.isla_core.MotionStyle
import uniffi.isla_core.TouchEffect
import uniffi.isla_core.UserInput
import uniffi.isla_core.animatedMotion
import uniffi.isla_core.motionTokens
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.interaction.collectIsPressedAsState

@Composable
fun IslandShape(
    style: AndroidStyle,
    mode: IslandMode,
    motion: MotionStyle,
    modifier: Modifier = Modifier,
    title: String = "Isla Burbuja",
    subtitle: String = "",
    event: IslandEvent? = null,
    onMediaAction: (String, String) -> Unit = { _, _ -> },
    onReply: (String, String) -> Unit = { _, _ -> },
    onFocusable: (Boolean) -> Unit = {},
    onGesture: ((String) -> Unit)? = null,
    tabs: List<TabItem> = emptyList(),
    onSelectTab: (String) -> Unit = {},
    onStepTab: (Boolean) -> Unit = {},
    onCardAction: (String) -> Unit = {},
    onUtility: (String) -> Unit = {},
    eventLook: uniffi.isla_core.EventConfig? = null,
    entryKey: Long = 0L,
    pinned: uniffi.isla_core.PinnedConfig = DEFAULT_PINNED,
    onInput: (UserInput) -> Unit = {},
) {
    val look = LocalIslandLook.current
    val transparent = look?.appearance?.surface?.mode == uniffi.isla_core.SurfaceMode.TRANSPARENT
    val style0 = androidx.compose.material3.LocalTextStyle.current
    androidx.compose.material3.ProvideTextStyle(if (transparent) style0.merge(androidx.compose.ui.text.TextStyle(shadow = androidx.compose.ui.graphics.Shadow(Color.Black.copy(alpha = 0.75f), androidx.compose.ui.geometry.Offset(0f, 2f), 6f))) else style0) {
        IslandShapeBody(style = style, mode = mode, motion = motion, modifier = modifier, title = title, subtitle = subtitle, event = event, onMediaAction = onMediaAction, onReply = onReply, onFocusable = onFocusable, onGesture = onGesture, tabs = tabs, onSelectTab = onSelectTab, onStepTab = onStepTab, onCardAction = onCardAction, onUtility = onUtility, eventLook = eventLook, entryKey = entryKey, pinned = pinned, onInput = onInput)
    }
}

@Composable
private fun IslandShapeBody(
    style: AndroidStyle,
    mode: IslandMode,
    motion: MotionStyle,
    modifier: Modifier = Modifier,
    title: String = "Isla Burbuja",
    subtitle: String = "",
    event: IslandEvent? = null,
    onMediaAction: (String, String) -> Unit = { _, _ -> },
    onReply: (String, String) -> Unit = { _, _ -> },
    onFocusable: (Boolean) -> Unit = {},
    onGesture: ((String) -> Unit)? = null,
    tabs: List<TabItem> = emptyList(),
    onSelectTab: (String) -> Unit = {},
    onStepTab: (Boolean) -> Unit = {},
    onCardAction: (String) -> Unit = {},
    onUtility: (String) -> Unit = {},
    eventLook: uniffi.isla_core.EventConfig? = null,
    entryKey: Long = 0L,
    pinned: uniffi.isla_core.PinnedConfig = DEFAULT_PINNED,
    onInput: (UserInput) -> Unit = {},
) {
    val look = LocalIslandLook.current
    val tokens = (if (look != null) animatedMotion(motion, look.animation) else motionTokens(motion)).spatialDefault
    var pressed by remember { mutableStateOf(false) }
    val touch = look?.appearance?.touchEffect
    val pulse by androidx.compose.animation.core.animateFloatAsState(
        targetValue = if (pressed && touch == TouchEffect.PULSE) 0.94f else 1f,
        animationSpec = spring(dampingRatio = tokens.dampingRatio, stiffness = tokens.stiffness),
        label = "island-pulse",
    )
    val expanded by androidx.compose.animation.core.animateFloatAsState(
        targetValue = if (mode == IslandMode.EXPANDED) 1f else if (mode == IslandMode.IDLE) 0.25f else 0.62f,
        animationSpec = spring(dampingRatio = tokens.dampingRatio, stiffness = tokens.stiffness),
        label = "island-size",
    )
    val gestures = Modifier
        .pointerInput(onInput, onGesture) {
            detectTapGestures(
                onPress = { pressed = true; tryAwaitRelease(); pressed = false },
                onTap = { onGesture?.invoke("tap") ?: onInput(UserInput.TAP) },
                onDoubleTap = onGesture?.let { gesture -> { _: androidx.compose.ui.geometry.Offset -> gesture("double_tap") } },
                onLongPress = { onGesture?.invoke("long_press") ?: onInput(UserInput.LONG_PRESS) },
            )
        }
        .pointerInput(onGesture) {
            val gesture = onGesture ?: return@pointerInput
            var distance = 0f
            detectHorizontalDragGestures(
                onHorizontalDrag = { change, drag -> distance += drag; change.consume() },
                onDragEnd = {
                    if (distance < -48.dp.toPx()) gesture("swipe_left") else if (distance > 48.dp.toPx()) gesture("swipe_right")
                    distance = 0f
                },
                onDragCancel = { distance = 0f },
            )
        }
        .pointerInput(onInput) {
            var distance = 0f
            detectVerticalDragGestures(onVerticalDrag = { change, drag ->
                distance += drag
                if (distance < -48.dp.toPx()) {
                    onInput(UserInput.DISMISS)
                    distance = 0f
                    change.consume()
                }
            }, onDragEnd = {
                if (distance > 48.dp.toPx()) onGesture?.invoke("swipe_down")
                distance = 0f
            }, onDragCancel = { distance = 0f })
        }
    val veil = pressed && touch == TouchEffect.RIPPLE
    val entry = eventLook?.entry ?: uniffi.isla_core.EntryAnimation.NONE
    val entryProgress = remember { androidx.compose.animation.core.Animatable(1f) }
    LaunchedEffect(entryKey, entry) {
        if (entry == uniffi.isla_core.EntryAnimation.NONE || look?.animation?.reduce == true) { entryProgress.snapTo(1f); return@LaunchedEffect }
        entryProgress.snapTo(0f)
        val ms = (700 * (look?.animation?.durationPercent?.toInt() ?: 100) / 100).coerceIn(200, 2100)
        entryProgress.animateTo(1f, androidx.compose.animation.core.tween(ms, easing = androidx.compose.animation.core.LinearEasing))
    }
    val entryColor = eventLook?.color?.resolve(look?.dark ?: false, MaterialTheme.colorScheme.primary) ?: MaterialTheme.colorScheme.primary
    val shapeModifier = modifier.then(gestures)
        .graphicsLayer { scaleX = pulse; scaleY = pulse }
        .drawWithContent { drawContent(); if (veil) drawRect(Color.White.copy(alpha = 0.14f)) }
        .entryEffect(entry, entryColor, eventGlyph(event)) { entryProgress.value }
    val primary = MaterialTheme.colorScheme.primary
    val secondary = MaterialTheme.colorScheme.secondary
    val glyph = eventGlyph(event)
    val fraction = eventFraction(event)

    if (mode == IslandMode.EXPANDED) {
        // Desplegada, todos los estilos muestran la misma tarjeta; cambia solo la forma en reposo.
        val expandedShape = RoundedCornerShape(28.dp)
        Surface(
            modifier = shapeModifier.islandDecor(look, expandedShape, primary, pressed),
            shape = expandedShape,
            color = look.surfaceColor(MaterialTheme.colorScheme.surface),
            contentColor = MaterialTheme.colorScheme.onSurface,
            tonalElevation = if (look.isSolid()) 4.dp else 0.dp,
        ) {
            val card = CardData(currentId(tabs, event), title, subtitle, event)
            androidx.compose.foundation.layout.Column(Modifier.fillMaxSize().cutoutGradient(look)) {
                if (tabs.size > 1) TabBar(tabs, onSelectTab, onStepTab)
                androidx.compose.animation.AnimatedContent(
                    targetState = card,
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    contentKey = { it.id },
                    transitionSpec = {
                        val dir = tabDirection(tabs, initialState.id, targetState.id)
                        (androidx.compose.animation.slideInHorizontally(spring(dampingRatio = tokens.dampingRatio, stiffness = tokens.stiffness)) { it * dir } + androidx.compose.animation.fadeIn()) togetherWith
                            (androidx.compose.animation.slideOutHorizontally(spring(dampingRatio = tokens.dampingRatio, stiffness = tokens.stiffness)) { -it * dir } + androidx.compose.animation.fadeOut())
                    },
                    label = "island-tabs",
                ) { page ->
                    if (page.event is IslandEvent.Media || (page.event is IslandEvent.Notification && page.event.canReply)) {
                        IslandControls(page.title, page.event, onMediaAction, onReply, onFocusable)
                    } else if (page.event == null && (pinned.clock || pinned.calendar)) {
                        ClockCard(pinned)
                    } else {
                        androidx.compose.foundation.layout.Column(
                            Modifier.fillMaxSize().padding(horizontal = 18.dp),
                            verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
                        ) {
                            Text(page.title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMedium)
                            if (page.subtitle.isNotBlank()) Text(page.subtitle, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            if (page.event is IslandEvent.Provider && page.event.card.actions.isNotEmpty()) {
                                Row(Modifier.padding(top = 6.dp), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(6.dp)) {
                                    page.event.card.actions.forEach { a ->
                                        androidx.compose.material3.FilledTonalButton(onClick = { onCardAction(a.id) }, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 10.dp, vertical = 0.dp)) {
                                            Text(a.label, style = MaterialTheme.typography.labelSmall, maxLines = 1)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if (utilityItems(pinned).isNotEmpty()) UtilityBar(pinned, onUtility)
            }
        }
        return
    }

    val active = mode != IslandMode.IDLE
    when (style) {
        // Cápsula: píldora del ancho calibrado; en modo compacto enseña el título.
        AndroidStyle.CAPSULE -> androidx.compose.foundation.layout.Box(shapeModifier, contentAlignment = Alignment.Center) {
            val pill = RoundedCornerShape(percent = 50)
            Surface(
                modifier = Modifier.fillMaxWidth(if (active) 1f else 0.7f).fillMaxHeight(if (active) 1f else 0.8f).islandDecor(look, pill, primary, pressed),
                shape = pill,
                color = look.surfaceColor(MaterialTheme.colorScheme.surface),
                contentColor = MaterialTheme.colorScheme.onSurface,
                tonalElevation = if (look.isSolid()) 4.dp else 0.dp,
            ) {
                androidx.compose.foundation.layout.Box(Modifier.fillMaxSize().cutoutGradient(look))
                if (active) Row(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                    EventBadge(glyph, eventLook, Modifier.padding(end = 8.dp))
                    Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.labelLarge)
                } else if (pinned.clock) androidx.compose.foundation.layout.Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(rememberClock().first, maxLines = 1, softWrap = false, style = MaterialTheme.typography.labelMedium)
                }
            }
        }
        // Mini cápsula: una pastilla pequeña que solo indica actividad, sin texto.
        AndroidStyle.MINI_CAPSULE -> androidx.compose.foundation.layout.Box(shapeModifier, contentAlignment = Alignment.Center) {
            Surface(
                modifier = Modifier.fillMaxWidth(if (active) 0.42f else 0.3f).fillMaxHeight(if (active) 0.7f else 0.5f),
                shape = RoundedCornerShape(percent = 50),
                color = if (active) primary else MaterialTheme.colorScheme.surface,
                contentColor = if (active) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                tonalElevation = if (look.isSolid()) 4.dp else 0.dp,
            ) {
                if (active) androidx.compose.foundation.layout.Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { EventBadge(glyph, eventLook) }
            }
        }
        // Círculos: uno a cada lado del recorte de la cámara.
        AndroidStyle.CIRCLES -> androidx.compose.foundation.layout.BoxWithConstraints(shapeModifier) {
            val d = if (active) maxHeight else maxHeight * 0.55f
            Row(Modifier.fillMaxSize(), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                androidx.compose.foundation.layout.Box(Modifier.size(d).background(primary, androidx.compose.foundation.shape.CircleShape), contentAlignment = Alignment.Center) {
                    if (active) Text(glyph, color = MaterialTheme.colorScheme.onPrimary)
                }
                androidx.compose.foundation.layout.Box(Modifier.size(d).background(secondary, androidx.compose.foundation.shape.CircleShape), contentAlignment = Alignment.Center) {
                    if (active && fraction != null) Text("${(fraction * 100).toInt()}", color = MaterialTheme.colorScheme.onSecondary, style = MaterialTheme.typography.labelSmall)
                }
            }
        }
        // Arcos: dos arcos a los lados; con progreso o multimedia, el de la derecha avanza.
        AndroidStyle.ARCS -> Canvas(shapeModifier) {
            val stroke = 4.dp.toPx()
            val side = size.height - stroke
            val alpha = if (active) 1f else 0.45f
            val arcSize = androidx.compose.ui.geometry.Size(side, side)
            drawArc(primary.copy(alpha = alpha), 110f, 140f, false, androidx.compose.ui.geometry.Offset(stroke / 2, stroke / 2), arcSize, style = Stroke(stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round))
            val sweep = 140f * (if (active) (fraction ?: 1f) else 1f).coerceIn(0.05f, 1f)
            drawArc(secondary.copy(alpha = alpha), 70f - sweep, sweep, false, androidx.compose.ui.geometry.Offset(size.width - side - stroke / 2, stroke / 2), arcSize, style = Stroke(stroke, cap = androidx.compose.ui.graphics.StrokeCap.Round))
        }
    }
}

private fun eventGlyph(event: IslandEvent?) = when (event) {
    is IslandEvent.Media -> "\u266B"
    is IslandEvent.Call -> "\u260E"
    is IslandEvent.Progress -> "\u25CF"
    is IslandEvent.System -> "\u26A1"
    null -> ""
    else -> "\u25CF"
}

private fun eventFraction(event: IslandEvent?): Float? = when (event) {
    is IslandEvent.Progress -> event.fraction
    is IslandEvent.Media -> if (event.durationMs > 0uL) (event.positionMs.toFloat() / event.durationMs.toFloat()).coerceIn(0f, 1f) else null
    else -> null
}

private fun Modifier.androidxComposeSize(width: Float, factor: Float) = this.then(
    Modifier.size(width.dp * factor, 36.dp * factor)
)


/** Formato `m:ss` o `h:mm:ss` cuando pasa de la hora (nunca 75:30). */
fun formatClock(ms: Long): String {
    val total = (ms / 1000).coerceAtLeast(0)
    val h = total / 3600
    val m = (total % 3600) / 60
    val sec = total % 60
    return if (h > 0) "%d:%02d:%02d".format(h, m, sec) else "%d:%02d".format(m, sec)
}

/** Barra de progreso con tiempo transcurrido y total; un toque en la barra salta a esa posición. */
@Composable
private fun MediaProgress(event: IslandEvent.Media, onMediaAction: (String, String) -> Unit) {
    val duration = event.durationMs.toLong()
    val basePosition = event.positionMs.toLong()
    val receivedAt = remember(event) { System.currentTimeMillis() }
    var position by remember(event) { mutableStateOf(basePosition) }
    androidx.compose.runtime.LaunchedEffect(event) {
        position = basePosition
        // El reloj solo corre mientras suena y la tarjeta está a la vista.
        while (event.playing) {
            position = (basePosition + (System.currentTimeMillis() - receivedAt)).let { if (duration > 0) it.coerceAtMost(duration) else it }
            kotlinx.coroutines.delay(500)
        }
    }
    val fraction = if (duration > 0) (position.toFloat() / duration).coerceIn(0f, 1f) else 0f
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(formatClock(position), style = MaterialTheme.typography.labelSmall)
        androidx.compose.foundation.layout.Box(
            Modifier.weight(1f).padding(horizontal = 8.dp).height(14.dp).clip(RoundedCornerShape(50))
                .pointerInput(duration) {
                    detectTapGestures { offset -> if (duration > 0) onMediaAction(event.app, "seek:${(offset.x / size.width * duration).toLong()}") }
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth().height(4.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(2.dp)))
            androidx.compose.foundation.layout.Box(Modifier.fillMaxWidth(fraction).height(4.dp).background(MaterialTheme.colorScheme.primary, RoundedCornerShape(2.dp)))
        }
        Text(if (duration > 0) formatClock(duration) else "--:--", style = MaterialTheme.typography.labelSmall)
    }
}

private enum class TransportIcon { PREVIOUS, PLAY, PAUSE, NEXT }

/**
 * Botón circular del transporte multimedia con el icono dibujado (sin depender de glifos de texto).
 * El principal (play/pausa) va relleno con el color primario; los demás, tonales. Cambia de forma
 * al pulsarlo (círculo → cuadrado redondeado) y el icono se anima entre play y pausa.
 */
@Composable
private fun TransportButton(icon: TransportIcon, size: androidx.compose.ui.unit.Dp, primary: Boolean, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val container = if (primary) scheme.primary else scheme.surfaceVariant
    val content = if (primary) scheme.onPrimary else scheme.onSurfaceVariant
    val interaction = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val corner by androidx.compose.animation.core.animateDpAsState(if (pressed) size / 3.2f else size / 2, label = "corner")
    val scale by androidx.compose.animation.core.animateFloatAsState(if (pressed) 0.92f else 1f, label = "scale")
    androidx.compose.foundation.layout.Box(
        Modifier.size(size).graphicsLayer { scaleX = scale; scaleY = scale }
            .clip(RoundedCornerShape(corner)).background(container)
            .clickable(interaction, androidx.compose.material3.ripple()) { onClick() },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.size(size * 0.46f)) {
            val w = this.size.width
            val h = this.size.height
            fun tri(x0: Float, x1: Float) = androidx.compose.ui.graphics.Path().apply {
                moveTo(x0, 0f); lineTo(x1, h / 2); lineTo(x0, h); close()
            }
            when (icon) {
                TransportIcon.PLAY -> drawPath(tri(w * 0.12f, w * 0.95f), content)
                TransportIcon.PAUSE -> {
                    val bar = w * 0.28f
                    val r = androidx.compose.ui.geometry.CornerRadius(bar * 0.3f)
                    drawRoundRect(content, androidx.compose.ui.geometry.Offset(w * 0.1f, 0f), androidx.compose.ui.geometry.Size(bar, h), r)
                    drawRoundRect(content, androidx.compose.ui.geometry.Offset(w * 0.9f - bar, 0f), androidx.compose.ui.geometry.Size(bar, h), r)
                }
                TransportIcon.NEXT -> {
                    drawPath(tri(0f, w * 0.78f), content)
                    drawRoundRect(content, androidx.compose.ui.geometry.Offset(w * 0.82f, 0f), androidx.compose.ui.geometry.Size(w * 0.18f, h), androidx.compose.ui.geometry.CornerRadius(w * 0.06f))
                }
                TransportIcon.PREVIOUS -> {
                    drawPath(androidx.compose.ui.graphics.Path().apply {
                        moveTo(w, 0f); lineTo(w * 0.22f, h / 2); lineTo(w, h); close()
                    }, content)
                    drawRoundRect(content, androidx.compose.ui.geometry.Offset(0f, 0f), androidx.compose.ui.geometry.Size(w * 0.18f, h), androidx.compose.ui.geometry.CornerRadius(w * 0.06f))
                }
            }
        }
    }
}

/** Controles dentro de la cápsula: transporte multimedia o campo de respuesta rápida. */
@Composable
private fun IslandControls(
    title: String,
    event: IslandEvent,
    onMediaAction: (String, String) -> Unit,
    onReply: (String, String) -> Unit,
    onFocusable: (Boolean) -> Unit,
) {
    Row(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        when (event) {
            is IslandEvent.Media -> androidx.compose.foundation.layout.Column(Modifier.fillMaxSize(), verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(title, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    val app = event.app
                    TransportButton(TransportIcon.PREVIOUS, 32.dp, primary = false) { onMediaAction(app, "previous") }
                    androidx.compose.foundation.layout.Spacer(Modifier.size(6.dp))
                    TransportButton(if (event.playing) TransportIcon.PAUSE else TransportIcon.PLAY, 44.dp, primary = true) { onMediaAction(app, "play_pause") }
                    androidx.compose.foundation.layout.Spacer(Modifier.size(6.dp))
                    TransportButton(TransportIcon.NEXT, 32.dp, primary = false) { onMediaAction(app, "next") }
                }
                MediaProgress(event, onMediaAction)
            }
            is IslandEvent.Notification -> {
                var text by remember { mutableStateOf("") }
                // El campo necesita teclado: mientras está en pantalla la ventana puede tomar el foco.
                DisposableEffect(Unit) {
                    onFocusable(true)
                    onDispose { onFocusable(false) }
                }
                BasicTextField(
                    value = text,
                    onValueChange = { text = it },
                    singleLine = true,
                    textStyle = androidx.compose.ui.text.TextStyle(color = MaterialTheme.colorScheme.onSurface),
                    modifier = Modifier.weight(1f),
                )
                androidx.compose.foundation.layout.Box(
                    Modifier.size(36.dp).clip(androidx.compose.foundation.shape.CircleShape)
                        .background(if (text.isNotBlank()) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surfaceVariant)
                        .clickable { if (text.isNotBlank()) { onReply(event.id, text); text = "" } },
                    contentAlignment = Alignment.Center,
                ) {
                    Text("\u27A4", color = if (text.isNotBlank()) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            else -> Unit
        }
    }
}

/** Tamaño de la ventana: desplegada necesita más sitio que la cápsula en reposo. */
fun islandSizeDp(width: Float, height: Float, expanded: Boolean, tabs: Int = 0, utilityBar: Boolean = true, minHeight: Float = 100f): Pair<Float, Float> =
    if (expanded) maxOf(width, 300f) to maxOf(height, minHeight) + (if (utilityBar) UTILITY_BAR_HEIGHT_DP else 0f) + (if (tabs > 1) TAB_BAR_HEIGHT_DP else 0f) else width to height

val DEFAULT_PINNED = uniffi.isla_core.PinnedConfig(clock = false, calendar = true, torch = true, qr = true, controls = true, launcher = true)

/** Accesos de la barra inferior que están activados en los ajustes. */
fun utilityItems(pinned: uniffi.isla_core.PinnedConfig): List<Pair<String, String>> = buildList {
    if (pinned.torch) add("torch" to "\uD83D\uDD26 Linterna")
    if (pinned.qr) add("scan_qr" to "\u25A3 QR")
    if (pinned.controls) add("open_controls" to "\uD83C\uDF9A Controles")
    if (pinned.launcher) add("open_launcher" to "\uD83D\uDE80 Apps")
}

/** Hora y fecha actuales; se actualizan con el aviso por minuto del sistema, sin sondeo. */
@Composable
fun rememberClock(): Pair<String, String> {
    val context = androidx.compose.ui.platform.LocalContext.current
    fun now(): Pair<String, String> {
        val date = java.util.Date()
        return android.text.format.DateFormat.getTimeFormat(context).format(date) to
            java.text.SimpleDateFormat("EEEE, d 'de' MMMM", java.util.Locale.getDefault()).format(date).replaceFirstChar { it.uppercase() }
    }
    var value by remember { mutableStateOf(now()) }
    DisposableEffect(Unit) {
        val receiver = object : android.content.BroadcastReceiver() {
            override fun onReceive(c: android.content.Context, i: android.content.Intent) { value = now() }
        }
        val filter = android.content.IntentFilter().apply {
            addAction(android.content.Intent.ACTION_TIME_TICK); addAction(android.content.Intent.ACTION_TIME_CHANGED); addAction(android.content.Intent.ACTION_TIMEZONE_CHANGED)
        }
        androidx.core.content.ContextCompat.registerReceiver(context, receiver, filter, androidx.core.content.ContextCompat.RECEIVER_NOT_EXPORTED)
        value = now()
        onDispose { context.unregisterReceiver(receiver) }
    }
    return value
}

const val TAB_BAR_HEIGHT_DP = 34f
const val UTILITY_BAR_HEIGHT_DP = 36f

/** Accesos fijos de la isla desplegada: linterna, escáner QR, controles y lanzador. */
@Composable
private fun UtilityBar(pinned: uniffi.isla_core.PinnedConfig, onUtility: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 2.dp), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
        utilityItems(pinned).forEach { (id, label) ->
            Text(
                label,
                Modifier.clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f))
                    .clickable { onUtility(id) }.padding(horizontal = 12.dp, vertical = 5.dp),
                maxLines = 1, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

/** Pestaña de una fuente activa (id del elemento, texto corto y símbolo). */
data class TabItem(val id: String, val label: String, val glyph: String, val selected: Boolean)

private data class CardData(val id: String, val title: String, val subtitle: String, val event: IslandEvent?)

private fun currentId(tabs: List<TabItem>, event: IslandEvent?): String =
    tabs.firstOrNull { it.selected }?.id ?: event?.let { eventGlyph(it) } ?: "island"

/** 1 si se avanza hacia la derecha, -1 si se retrocede. */
private fun tabDirection(tabs: List<TabItem>, from: String, to: String): Int {
    val a = tabs.indexOfFirst { it.id == from }
    val b = tabs.indexOfFirst { it.id == to }
    return if (a >= 0 && b >= 0 && b < a) -1 else 1
}

@Composable
private fun TabBar(tabs: List<TabItem>, onSelect: (String) -> Unit, onStep: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally)) {
            tabs.forEach { tab ->
                Surface(
                    modifier = Modifier.clickable { onSelect(tab.id) },
                    shape = RoundedCornerShape(percent = 50),
                    color = if (tab.selected) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceVariant,
                    contentColor = if (tab.selected) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant,
                ) {
                    Text("${tab.glyph} ${tab.label}".trim(), Modifier.padding(horizontal = 10.dp, vertical = 3.dp), maxLines = 1, style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}
