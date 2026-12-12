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
    private val timer = Runnable { updateSnapshot(engine.tick(System.currentTimeMillis().toULong())) }
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == ConfigStore.ACTION_CONFIG_CHANGED) {
                config = ConfigStore.load(this@IslandOverlayService)
                updateSnapshot(engine.setBehavior(config.behavior, System.currentTimeMillis().toULong()))
                render()
                placeWindow()
            } else if (intent.action == ACTION_DEMO) {
                val now = System.currentTimeMillis().toULong()
                val demo = intent.getStringExtra("event")
                if (demo == "dismiss") {
                    updateSnapshot(engine.input(UserInput.DISMISS, now))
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
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        savedStateController.performAttach()
        savedStateController.performRestore(null)
        lifecycleRegistry.currentState = Lifecycle.State.CREATED
        config = ConfigStore.load(this)
        engine = IslandEngine(config.behavior)
        snapshot = engine.snapshot(System.currentTimeMillis().toULong())
        windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
        composeView = ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@IslandOverlayService)
            setViewTreeSavedStateRegistryOwner(this@IslandOverlayService)
            setContent {
                IslandTheme(config) {
                    val placement = currentPlacement()
                    IslandShape(
                        style = config.android.style,
                        mode = snapshot?.mode ?: IslandMode.IDLE,
                        motion = config.theme.motion,
                        modifier = ModifierIslandSize(placement.widthDp, placement.heightDp),
                        title = snapshot?.current?.let { displayTitle(it.event) } ?: "Isla Burbuja",
                        onInput = { updateSnapshot(engine.input(it, System.currentTimeMillis().toULong())) },
                    )
                }
            }
        }
        layout = WindowManager.LayoutParams(
            1, 1, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL }
        ContextCompat.registerReceiver(this, receiver, IntentFilter().apply {
            addAction(ConfigStore.ACTION_CONFIG_CHANGED)
            addAction(ACTION_DEMO)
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
        render()
    }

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

    override fun onAccessibilityEvent(event: android.view.accessibility.AccessibilityEvent?) = Unit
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

    private fun currentPlacement() = if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) config.android.landscape else config.android.portrait

    private fun placeWindow() {
        if (!::layout.isInitialized || !shown) return
        val p = currentPlacement()
        val density = resources.displayMetrics.density
        layout.width = (p.widthDp * density).toInt().coerceAtLeast(1)
        layout.height = (p.heightDp * density).toInt().coerceAtLeast(1)
        layout.x = (cutoutCenterX - resources.displayMetrics.widthPixels / 2 + p.offsetXDp * density).toInt()
        layout.y = (cutoutCenterY - layout.height / 2 + p.offsetYDp * density).toInt()
        runCatching { windowManager.updateViewLayout(composeView, layout) }
    }

    private fun render() {
        if (::composeView.isInitialized) {
            placeWindow()
        }
    }

    private fun updateSnapshot(value: uniffi.isla_core.IslandSnapshot) {
        snapshot = value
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
    else -> "Isla Burbuja"
}
