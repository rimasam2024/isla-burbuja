package com.islaburbuja.android

import android.app.Service
import android.content.BroadcastReceiver
import android.content.Intent
import android.content.IntentFilter
import android.content.res.Configuration
import android.graphics.PixelFormat
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.view.Gravity
import android.view.WindowManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.compose.foundation.layout.size
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.core.content.ContextCompat
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import uniffi.isla_core.IslandEngine
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.IslandMode
import uniffi.isla_core.UserInput

class FallbackOverlayService : Service(), LifecycleOwner, SavedStateRegistryOwner {
    private val lifecycleRegistry = LifecycleRegistry(this)
    private val savedController = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = lifecycleRegistry
    override val savedStateRegistry: SavedStateRegistry get() = savedController.savedStateRegistry
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var manager: WindowManager
    private lateinit var view: ComposeView
    private lateinit var params: WindowManager.LayoutParams
    private lateinit var engine: IslandEngine
    private var config by mutableStateOf(uniffi.isla_core.configDefault())
    private var snapshot by mutableStateOf<uniffi.isla_core.IslandSnapshot?>(null)
    private var centerX = 0
    private var centerY = 0
    private val timer = Runnable { update(engine.tick(System.currentTimeMillis().toULong())) }
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: android.content.Context?, intent: Intent?) {
            if (intent?.action == ConfigStore.ACTION_CONFIG_CHANGED) {
                config = ConfigStore.load(this@FallbackOverlayService)
                engine.setEvents(config.events, System.currentTimeMillis().toULong())
                update(engine.setBehavior(config.behavior, System.currentTimeMillis().toULong()))
                lockGuard?.apply()
                place()
            } else if (intent?.action == IslandOverlayService.ACTION_DEMO) {
                val now = System.currentTimeMillis().toULong()
                val name = intent.getStringExtra("event")
                // Las demos se excluyen entre sí: la llamada tiene más prioridad y taparía al resto.
                listOf("media:demo", "demo-notification", "demo-call", "demo-progress").forEach { engine.pushEvent(IslandEvent.Dismiss(it), now) }
                val event = when (name) {
                    "media" -> IslandEvent.Media("demo", "Música de ejemplo", "Artista", true, 35_000u, 180_000u)
                    "notification" -> IslandEvent.Notification("demo-notification", "Isla", "Aviso", "Notificación de prueba", false)
                    "call" -> IslandEvent.Call("demo-call", "Contacto de prueba", uniffi.isla_core.CallState.RINGING)
                    "progress" -> IslandEvent.Progress("demo-progress", "Descarga de ejemplo", 0.62f, false)
                    "dismiss" -> { update(engine.snapshot(now)); return }
                    else -> return
                }
                update(engine.pushEvent(event, now))
            }
        }
    }

    private var lockGuard: LockScreenGuard? = null

    override fun onCreate() {
        super.onCreate()
        savedController.performAttach()
        savedController.performRestore(null)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE)
        // Con el servicio de accesibilidad conectado esta isla de respaldo sobra: evita dos islas superpuestas.
        if (IslandOverlayService.connected) { stopSelf(); return }
        config = ConfigStore.load(this)
        engine = IslandEngine(config.behavior).also { it.setEvents(config.events, System.currentTimeMillis().toULong()) }
        snapshot = engine.snapshot(System.currentTimeMillis().toULong())
        manager = getSystemService(WINDOW_SERVICE) as WindowManager
        view = ComposeView(this).apply {
            setViewTreeLifecycleOwner(this@FallbackOverlayService)
            setViewTreeSavedStateRegistryOwner(this@FallbackOverlayService)
            setContent {
                IslandTheme(config) {
                    val p = placement()
                    val (sizeW, sizeH) = islandSizeDp(p.widthDp, p.heightDp, snapshot?.mode == IslandMode.EXPANDED, 0, utilityItems(config.pinned).isNotEmpty())
                    IslandShape(config.android.style, snapshot?.mode ?: IslandMode.IDLE, config.theme.motion,
                        androidx.compose.ui.Modifier.size(sizeW.dp, sizeH.dp),
                        snapshot?.current?.let { displayTitle(it.event) } ?: "Isla Burbuja",
                        snapshot?.current?.let { displaySubtitle(it.event) }.orEmpty(),
                        pinned = config.pinned) {
                        update(engine.input(it, System.currentTimeMillis().toULong()))
                    }
                }
            }
        }
        params = WindowManager.LayoutParams(
            1, 1, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL }
        ContextCompat.registerReceiver(this, receiver, IntentFilter().apply { addAction(ConfigStore.ACTION_CONFIG_CHANGED); addAction(IslandOverlayService.ACTION_DEMO) }, ContextCompat.RECEIVER_NOT_EXPORTED)
        manager.addView(view, params)
        lockGuard = LockScreenGuard(this, view) { config.visibility }.also { it.start() }
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_START)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_RESUME)
        view.setOnApplyWindowInsetsListener { _, insets ->
            val rect = if (android.os.Build.VERSION.SDK_INT >= 28) insets.displayCutout?.boundingRects?.maxByOrNull { it.width() } else null
            centerX = rect?.centerX() ?: resources.displayMetrics.widthPixels / 2
            centerY = rect?.centerY() ?: insets.systemWindowInsetTop / 2
            place()
            insets
        }
        view.requestApplyInsets()
        place()
    }

    private fun placement() = Profiles.current(this, config)

    private fun place() {
        if (!::params.isInitialized) return
        val p = placement(); val density = resources.displayMetrics.density
        val (w, h) = islandSizeDp(p.widthDp, p.heightDp, snapshot?.mode == IslandMode.EXPANDED, 0, utilityItems(config.pinned).isNotEmpty())
        params.width = (w * density).toInt().coerceAtLeast(1)
        params.height = (h * density).toInt().coerceAtLeast(1)
        params.x = (centerX - resources.displayMetrics.widthPixels / 2 + p.offsetXDp * density).toInt()
        params.y = (centerY - p.heightDp * density / 2 + p.offsetYDp * density).toInt()
        runCatching { manager.updateViewLayout(view, params) }
    }

    private fun update(value: uniffi.isla_core.IslandSnapshot) {
        snapshot = value
        place()
        handler.removeCallbacks(timer)
        value.nextDeadlineMs?.toLong()?.let { handler.postAtTime(timer, SystemClock.uptimeMillis() + (it - System.currentTimeMillis()).coerceAtLeast(0)) }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        config = ConfigStore.load(this)
        view.requestApplyInsets()
        place()
    }
    override fun onBind(intent: Intent?): IBinder? = null
    override fun onDestroy() {
        handler.removeCallbacks(timer)
        lockGuard?.stop()
        runCatching { unregisterReceiver(receiver); manager.removeView(view) }
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_PAUSE)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_STOP)
        lifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_DESTROY)
        super.onDestroy()
    }
}
