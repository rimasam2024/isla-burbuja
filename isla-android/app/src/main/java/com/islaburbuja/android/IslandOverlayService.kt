package com.islaburbuja.android

import android.accessibilityservice.AccessibilityService
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.WindowManager
import androidx.compose.ui.platform.ComposeView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.core.content.ContextCompat
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.size
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.isla_core.IslandEngine
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.IslandMode
import uniffi.isla_core.UserInput

class IslandOverlayService : AccessibilityService(), LifecycleOwner, SavedStateRegistryOwner {
    companion object {
        const val ACTION_DEMO = "com.islaburbuja.android.DEMO"
        @Volatile var connected = false
        const val CLOCK_TAB = "pinned:clock"
    }

    private val lifecycleRegistry = LifecycleRegistry(this)
    private val savedStateController = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = lifecycleRegistry
    override val savedStateRegistry: SavedStateRegistry get() = savedStateController.savedStateRegistry

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var windowManager: WindowManager
    private lateinit var composeView: ComposeView
    private lateinit var layout: WindowManager.LayoutParams
    private lateinit var engine: IslandEngine
    private var config by mutableStateOf(uniffi.isla_core.configDefault())
    private var snapshot by mutableStateOf<uniffi.isla_core.IslandSnapshot?>(null)
    private var shown = false
    /** Tarjeta de hora y fecha abierta con un toque cuando no hay ningún aviso. */
    private var idleOpen by mutableStateOf(false)
    /** Pestaña «Hora» elegida mientras hay avisos (la hora es una pestaña más). */
    private var clockTab by mutableStateOf(false)
    private fun showsClockCard() = clockTab || (snapshot?.mode == IslandMode.IDLE && idleOpen)
    private fun cardMinHeight() = if (config.pinned.calendar && showsClockCard()) CALENDAR_CARD_HEIGHT_DP else 100f
    private fun idleCardAvailable() = config.pinned.clock || config.pinned.calendar
    private fun expandedNow() = snapshot?.mode == IslandMode.EXPANDED || (snapshot?.mode == IslandMode.IDLE && idleOpen && idleCardAvailable())
    private lateinit var comidas: ComidasSync
    private val timer = Runnable { updateSnapshot(engine.tick(System.currentTimeMillis().toULong())) }
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == ConfigStore.ACTION_CONFIG_CHANGED) {
                config = ConfigStore.load(this@IslandOverlayService)
                engine.setEvents(config.events, System.currentTimeMillis().toULong())
                updateSnapshot(engine.setBehavior(config.behavior, System.currentTimeMillis().toULong()))
                lockGuard?.apply()
                render()
                placeWindow()
            } else if (intent.action == ACTION_DEMO) {
                val now = System.currentTimeMillis().toULong()
                val demo = intent.getStringExtra("event")
                // Las demos se excluyen entre sí: la llamada tiene más prioridad y taparía al resto.
                val demoIds = listOf("media:demo", "demo-notification", "demo-call", "demo-progress")
                demoIds.forEach { engine.pushEvent(IslandEvent.Dismiss(it), now) }
                if (demo == "dismiss") {
                    updateSnapshot(engine.snapshot(now))
                    return
                }
                val event = when (demo) {
                    "media" -> IslandEvent.Media("demo", "Música de ejemplo", "Artista", true, 35_000u, 180_000u)
                    "notification" -> IslandEvent.Notification("demo-notification", "Isla", "Aviso", "Notificación de prueba", false)
                    "call" -> IslandEvent.Call("demo-call", "Contacto de prueba", uniffi.isla_core.CallState.RINGING)
                    "progress" -> IslandEvent.Progress("demo-progress", "Descarga de ejemplo", 0.62f, false)
                    else -> return
                }
                updateSnapshot(engine.pushEvent(event, now))
            } else if (intent.action == ComidasStore.ACTION_CHANGED) {
                comidas.restart()
            } else if (intent.action == Intent.ACTION_DATE_CHANGED || intent.action == Intent.ACTION_TIMEZONE_CHANGED) {
                comidas.requestSync()
            } else if (intent.action == IslandNotificationListener.ACTION_EVENT) {
                val event = IslandNotificationListener.eventFromIntent(intent) ?: return
                updateSnapshot(engine.pushEvent(event, System.currentTimeMillis().toULong()))
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        savedStateController.performAttach()
        savedStateController.performRestore(null)
        lifecycleRegistry.currentState = Lifecycle.State.CREATED
        config = ConfigStore.load(this)
        engine = IslandEngine(config.behavior).also { it.setEvents(config.events, System.currentTimeMillis().toULong()) }
        snapshot = engine.snapshot(System.currentTimeMillis().toULong())
        windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
        comidas = ComidasSync(this) { event -> handler.post { updateSnapshot(engine.pushEvent(event, System.currentTimeMillis().toULong())) } }
        composeView = ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@IslandOverlayService)
            setViewTreeSavedStateRegistryOwner(this@IslandOverlayService)
            setContent {
                IslandTheme(config) {
                    val placement = currentPlacement()
                    val (sizeW, sizeH) = islandSizeDp(placement.widthDp, placement.heightDp, expandedNow(), tabItems().size, utilityItems(config.pinned).isNotEmpty(), cardMinHeight())
                    IslandShape(
                        style = config.android.style,
                        mode = if (expandedNow()) IslandMode.EXPANDED else snapshot?.mode ?: IslandMode.IDLE,
                        motion = config.theme.motion,
                        modifier = ModifierIslandSize(sizeW, sizeH),
                        title = snapshot?.current?.takeIf { !clockTab }?.let { displayTitle(it.event) } ?: "Isla Burbuja",
                        subtitle = snapshot?.current?.takeIf { !clockTab }?.let { displaySubtitle(it.event) }.orEmpty(),
                        onInput = { updateSnapshot(engine.input(it, System.currentTimeMillis().toULong())) },
                        event = snapshot?.current?.takeIf { !clockTab }?.event,
                        eventLook = snapshot?.current?.takeIf { !clockTab }?.look,
                        entryKey = snapshot?.current?.updatedMs?.toLong() ?: 0L,
                        pinned = config.pinned,
                        onMediaAction = { app, action -> IslandNotificationListener.mediaControl(app, action) },
                        onReply = { id, text -> IslandNotificationListener.replyTo(id, text) },
                        onFocusable = ::setFocusable,
                        onGesture = ::performGesture,
                        tabs = tabItems(),
                        onSelectTab = ::selectTab,
                        onUtility = ::performUtility,
                        onCardAction = comidas::action,
                        onStepTab = ::stepTab,
                    )
                }
            }
        }
        layout = WindowManager.LayoutParams(
            1, 1, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL }
        composeView.setOnTouchListener { _, event ->
            if (event.actionMasked == android.view.MotionEvent.ACTION_OUTSIDE) collapseFromOutside()
            false
        }
        ContextCompat.registerReceiver(this, receiver, IntentFilter().apply {
            addAction(ConfigStore.ACTION_CONFIG_CHANGED)
            addAction(ACTION_DEMO)
            addAction(IslandNotificationListener.ACTION_EVENT)
            addAction(ComidasStore.ACTION_CHANGED)
            addAction(Intent.ACTION_DATE_CHANGED)
            addAction(Intent.ACTION_TIMEZONE_CHANGED)
        }, ContextCompat.RECEIVER_NOT_EXPORTED)
        composeView.setOnApplyWindowInsetsListener { _, insets ->
            val rect = if (android.os.Build.VERSION.SDK_INT >= 28) insets.displayCutout?.boundingRects?.maxByOrNull { it.width() } else null
            cutoutCenterX = rect?.centerX() ?: resources.displayMetrics.widthPixels / 2
            cutoutCenterY = rect?.centerY() ?: insets.systemWindowInsetTop / 2
            placeWindow()
            insets
        }
        lifecycleRegistry.currentState = Lifecycle.State.STARTED
        lifecycleRegistry.currentState = Lifecycle.State.RESUMED
        lockGuard = LockScreenGuard(this, composeView) { config.visibility }.also { it.start() }
        render()
        comidas.restart()
    }

    private var lockGuard: LockScreenGuard? = null
    private var cutoutCenterX = 0
    private var cutoutCenterY = 0

    override fun onServiceConnected() {
        super.onServiceConnected()
        connected = true
        stopService(Intent(this, FallbackOverlayService::class.java))
        if (!::composeView.isInitialized) return
        if (!shown) {
            windowManager.addView(composeView, layout)
            shown = true
            composeView.requestApplyInsets()
        }
        placeWindow()
    }

    override fun onAccessibilityEvent(event: android.view.accessibility.AccessibilityEvent?) {
        if (event?.eventType == android.view.accessibility.AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) lockGuard?.onForeground(event.packageName?.toString())
    }
    override fun onInterrupt() = Unit

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        if (::composeView.isInitialized) {
            config = ConfigStore.load(this)
            composeView.requestApplyInsets()
            placeWindow()
            render()
        }
    }

    private fun appLabel(pkg: String): String = runCatching {
        packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString()
    }.getOrElse { pkg.substringAfterLast('.') }

    /** Pestañas de las fuentes activas, con el nombre legible de cada aplicación. */
    private fun selectTab(id: String) {
        if (id == CLOCK_TAB) { clockTab = true; render(); return }
        clockTab = false
        updateSnapshot(engine.select(id, System.currentTimeMillis().toULong()))
        render()
    }

    /** Pasa a la pestaña siguiente o anterior, contando la de la hora. */
    private fun stepTab(next: Boolean) {
        val tabs = tabItems()
        if (tabs.size < 2) return
        val at = tabs.indexOfFirst { it.selected }.coerceAtLeast(0)
        selectTab(tabs[(at + if (next) 1 else tabs.size - 1) % tabs.size].id)
    }

    private fun tabItems(): List<TabItem> = engineTabs().let { base ->
        if (base.isNotEmpty() && idleCardAvailable()) base + TabItem(CLOCK_TAB, "Hora", "\u23F0", clockTab) else base
    }

    private fun engineTabs(): List<TabItem> = snapshot?.tabs.orEmpty().map { tab ->
        val label = (if ('.' in tab.label) appLabel(tab.label) else tab.label).ifBlank { "Aviso" }
        val glyph = when {
            tab.id.startsWith("media:") -> "\u266B"
            tab.slot.name == "CALL" -> "\u260E"
            tab.slot.name == "PROGRESS" -> "\u2193"
            tab.slot.name == "SYSTEM" -> "\u26A1"
            else -> ""
        }
        TabItem(tab.id, label, glyph, tab.selected && !clockTab)
    }

    /** Ejecuta la acción que la configuración asigna al gesto (`tap`, `double_tap`, `swipe_left`…). */
    private fun performGesture(gesture: String) {
        Haptics.play(this, config.haptics, HapticMoment.GESTURE)
        // Desplegada y con varias pestañas, deslizar a los lados cambia de pestaña.
        if (snapshot?.mode == IslandMode.EXPANDED && tabItems().size > 1 && (gesture == "swipe_left" || gesture == "swipe_right")) {
            stepTab(gesture == "swipe_left")
            return
        }
        if (gesture == "tap" && snapshot?.mode == IslandMode.IDLE && idleCardAvailable()) {
            idleOpen = !idleOpen
            Haptics.play(this, config.haptics, if (idleOpen) HapticMoment.OPEN else HapticMoment.CLOSE)
            render()
            return
        }
        val g = config.android.gestures
        val action = when (gesture) {
            "tap" -> g.tap
            "double_tap" -> g.doubleTap
            "long_press" -> g.longPress
            "swipe_left" -> g.swipeLeft
            "swipe_right" -> g.swipeRight
            "swipe_down" -> g.swipeDown
            else -> "none"
        }
        val now = System.currentTimeMillis().toULong()
        val media = snapshot?.current?.event as? IslandEvent.Media
        when (action) {
            // Replegada se despliega; desplegada abre la aplicación de la que viene la tarjeta.
            "expand" -> if (snapshot?.mode == IslandMode.EXPANDED) openOrigin() else updateSnapshot(engine.input(UserInput.TAP, now))
            "dismiss" -> updateSnapshot(engine.input(UserInput.DISMISS, now))
            "media_play_pause" -> media?.let { IslandNotificationListener.mediaControl(it.app, "play_pause") }
            "media_next" -> media?.let { IslandNotificationListener.mediaControl(it.app, "next") }
            "media_previous" -> media?.let { IslandNotificationListener.mediaControl(it.app, "previous") }
            "open_controls" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_CONTROLS)
            "open_launcher" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_LAUNCHER)
            "open_qr" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_QR)
            "scroll_to_top" -> scrollToTop()
        }
    }

    /** Accesos fijos de la barra inferior de la isla. */
    private fun performUtility(id: String) {
        when (id) {
            "torch" -> if (SystemControls.torchSupported(this)) SystemControls.setTorch(this, !SystemControls.isTorchOn())
            "scan_qr" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_QR, scan = true)
            "open_controls" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_CONTROLS)
            "open_launcher" -> UtilitiesActivity.open(this, UtilitiesActivity.TAB_LAUNCHER)
        }
    }

    /** Abre la aplicación que originó la tarjeta actual (reproductor o notificación). */
    private fun openOrigin() {
        if (clockTab) return
        val pkg = when (val event = snapshot?.current?.event) {
            is IslandEvent.Media -> event.app
            is IslandEvent.Notification -> event.app
            is IslandEvent.Call -> getSystemService(android.telecom.TelecomManager::class.java)?.defaultDialerPackage
            else -> null
        } ?: return
        packageManager.getLaunchIntentForPackage(pkg)?.let { startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    /** Un toque o deslizamiento fuera de la isla desplegada la repliega. */
    private fun collapseFromOutside() {
        if (idleOpen) { idleOpen = false; render() }
        if (snapshot?.mode == IslandMode.EXPANDED) updateSnapshot(engine.input(UserInput.COLLAPSE, System.currentTimeMillis().toULong()))
    }

    /** Sube la primera lista desplazable de la ventana activa hasta el principio. */
    private fun scrollToTop() {
        val root = rootInActiveWindow ?: return
        val queue = ArrayDeque(listOf(root))
        var target: android.view.accessibility.AccessibilityNodeInfo? = null
        while (queue.isNotEmpty() && target == null) {
            val node = queue.removeFirst()
            if (node.isScrollable) target = node else for (i in 0 until node.childCount) node.getChild(i)?.let(queue::addLast)
        }
        val list = target ?: return
        var steps = 0
        val step = object : Runnable {
            override fun run() {
                val moved = list.performAction(android.view.accessibility.AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD)
                if (moved && ++steps < 60) handler.postDelayed(this, 40)
            }
        }
        step.run()
    }

    private fun currentPlacement() = Profiles.current(this, config)

    private fun placeWindow() {
        if (!::layout.isInitialized || !shown) return
        val p = currentPlacement()
        val density = resources.displayMetrics.density
        val (w, h) = islandSizeDp(p.widthDp, p.heightDp, expandedNow(), tabItems().size, utilityItems(config.pinned).isNotEmpty(), cardMinHeight())
        layout.width = (w * density).toInt().coerceAtLeast(1)
        layout.height = (h * density).toInt().coerceAtLeast(1)
        layout.x = (cutoutCenterX - resources.displayMetrics.widthPixels / 2 + p.offsetXDp * density).toInt()
        // El borde superior no se mueve al desplegar: la isla crece hacia abajo.
        layout.y = (cutoutCenterY - p.heightDp * density / 2 + p.offsetYDp * density).toInt()
        runCatching { windowManager.updateViewLayout(composeView, layout) }
    }

    /** Quita o devuelve `FLAG_NOT_FOCUSABLE` para que el campo de respuesta pueda usar el teclado. */
    private fun setFocusable(focusable: Boolean) {
        if (!::layout.isInitialized || !shown) return
        layout.flags = if (focusable) layout.flags and WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE.inv()
        else layout.flags or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
        runCatching { windowManager.updateViewLayout(composeView, layout) }
    }

    private fun render() {
        if (::composeView.isInitialized) {
            placeWindow()
        }
    }

    private fun updateSnapshot(value: uniffi.isla_core.IslandSnapshot) {
        val before = snapshot?.mode
        val sameCard = snapshot?.current?.id == value.current?.id
        snapshot = value
        if (value.mode != IslandMode.EXPANDED || !sameCard) clockTab = false
        if (value.mode != IslandMode.IDLE) idleOpen = false
        if (before != null && before != value.mode) {
            if (value.mode == IslandMode.EXPANDED) Haptics.play(this, config.haptics, HapticMoment.OPEN)
            else if (before == IslandMode.EXPANDED) Haptics.play(this, config.haptics, HapticMoment.CLOSE)
        }
        render()
        handler.removeCallbacks(timer)
        value.nextDeadlineMs?.toLong()?.let { deadline ->
            val due = SystemClock.uptimeMillis() + (deadline - System.currentTimeMillis()).coerceAtLeast(0)
            handler.postAtTime(timer, due)
        }
    }

    override fun onDestroy() {
        connected = false
        handler.removeCallbacks(timer)
        lockGuard?.stop()
        if (::comidas.isInitialized) comidas.stop()
        runCatching { unregisterReceiver(receiver) }
        if (::composeView.isInitialized && shown) windowManager.removeView(composeView)
        shown = false
        lifecycleRegistry.currentState = Lifecycle.State.DESTROYED
        super.onDestroy()
    }
}

private fun ModifierIslandSize(width: Float, height: Float): Modifier = Modifier.then(Modifier.size(width.dp, height.dp))

internal fun displayTitle(event: IslandEvent) = when (event) {
    is IslandEvent.Media -> event.title
    is IslandEvent.Notification -> event.title
    is IslandEvent.Progress -> event.label
    is IslandEvent.Call -> event.caller
    is IslandEvent.Provider -> event.card.title
    is IslandEvent.System -> systemTitle(event)
    else -> "Isla Burbuja"
}

internal fun displaySubtitle(event: IslandEvent) = when (event) {
    is IslandEvent.Media -> event.artist.orEmpty()
    is IslandEvent.Notification -> event.body.ifBlank { event.app }
    is IslandEvent.Progress -> "${(event.fraction * 100).toInt()} %"
    is IslandEvent.Call -> when (event.state) {
        uniffi.isla_core.CallState.RINGING -> "Llamada entrante"
        uniffi.isla_core.CallState.ACTIVE -> "En llamada"
        else -> "Llamada finalizada"
    }
    is IslandEvent.Provider -> event.card.subtitle.orEmpty()
    else -> ""
}
