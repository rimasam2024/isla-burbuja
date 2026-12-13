package com.islaburbuja.android

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.provider.Settings.Secure
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.size
import androidx.compose.ui.unit.dp
import uniffi.isla_core.AndroidStyle
import uniffi.isla_core.ColorSource
import uniffi.isla_core.Orientation
import uniffi.isla_core.Placement
import uniffi.isla_core.ThemeMode

class MainActivity : ComponentActivity() {
    @Volatile private var haptics: uniffi.isla_core.HapticsConfig? = null

    /** Vibración al soltar un toque dentro de los ajustes (interruptor «En la app»). */
    override fun dispatchTouchEvent(ev: android.view.MotionEvent): Boolean {
        if (ev.actionMasked == android.view.MotionEvent.ACTION_UP) haptics?.let { Haptics.play(this, it, HapticMoment.IN_APP) }
        return super.dispatchTouchEvent(ev)
    }
    private lateinit var systemEventsReceiver: SystemEventsReceiver
    private lateinit var systemWatchers: SystemWatchers
    private var pendingImport: ((uniffi.isla_core.IslandConfig) -> Unit)? = null
    private val exportLauncher = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) {
            val message = runCatching {
                contentResolver.openOutputStream(uri)?.use { it.write(uniffi.isla_core.configToJson(ConfigStore.load(this)).toByteArray()) }
                "Configuración exportada"
            }.getOrElse { "No se pudo exportar: ${it.message}" }
            android.widget.Toast.makeText(this, message, android.widget.Toast.LENGTH_SHORT).show()
        }
    }
    private val importLauncher = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            runCatching {
                val json = contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() } ?: error("archivo vacío")
                uniffi.isla_core.configFromJson(json)
            }.onSuccess { imported ->
                ConfigStore.save(this, imported)
                pendingImport?.invoke(imported)
                android.widget.Toast.makeText(this, "Configuración importada", android.widget.Toast.LENGTH_SHORT).show()
            }.onFailure {
                android.widget.Toast.makeText(this, "No se pudo importar: ${it.message}", android.widget.Toast.LENGTH_LONG).show()
            }
        }
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        systemEventsReceiver = SystemEventsReceiver.register(this)
        systemWatchers = SystemWatchers(this).also { it.start() }
        window.statusBarColor = android.graphics.Color.TRANSPARENT
        val initial = ConfigStore.load(this)
        setContent {
            var config by remember { mutableStateOf(initial) }
            androidx.compose.runtime.SideEffect { haptics = config.haptics }
            pendingImport = { config = it }
            IslandTheme(config) {
              // Sin Surface el texto usa el color por defecto y el fondo es el de la ventana: puede quedar ilegible.
              Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background, contentColor = MaterialTheme.colorScheme.onBackground) {
                Column(
                    Modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState()).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Text("Isla Burbuja", style = MaterialTheme.typography.headlineMedium)
                    Text("Ajustes de la isla", style = MaterialTheme.typography.titleLarge)
                    Text("Estilo")
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        AndroidStyle.values().forEach { style ->
                            OutlinedButton(onClick = { config = config.copy(android = config.android.copy(style = style)) }) {
                                Text(style.label(), maxLines = 1, softWrap = false)
                            }
                        }
                    }
                    Text("Tema", style = MaterialTheme.typography.titleMedium)
                    Text("Modo")
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        ThemeMode.values().forEach { mode ->
                            OutlinedButton(onClick = { config = config.copy(theme = config.theme.copy(mode = mode)) }) { Text(mode.label()) }
                        }
                    }
                    Text("Origen del color")
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        ColorSource.values().forEach { source ->
                            OutlinedButton(onClick = { config = config.copy(theme = config.theme.copy(colorSource = source)) }) { Text(if (source == ColorSource.SYSTEM) "Sistema" else "Propio") }
                        }
                    }
                    Text("Color propio (solo con origen «Propio»)")
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(0xFF6750A4.toInt(), 0xFF006C4C.toInt(), 0xFF984061.toInt(), 0xFF0061A4.toInt()).forEach { seed ->
                            Button(
                                onClick = { config = config.copy(theme = config.theme.copy(customSeedArgb = seed.toUInt())) },
                                colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = androidx.compose.ui.graphics.Color(seed)),
                            ) { Text("●") }
                        }
                    }

                    Text("Calibración vertical", style = MaterialTheme.typography.titleMedium)
                    val portrait = Profiles.placement(config, Orientation.PORTRAIT)
                    fun setPortrait(p: Placement) { config = Profiles.withPlacement(config, Orientation.PORTRAIT, p) }
                    CalibrationControl("Desplazamiento X", portrait.offsetXDp, -100f..100f) { setPortrait(portrait.copy(offsetXDp = it)) }
                    CalibrationControl("Desplazamiento Y", portrait.offsetYDp, -50f..120f) { setPortrait(portrait.copy(offsetYDp = it)) }
                    CalibrationControl("Ancho", portrait.widthDp, 40f..300f) { setPortrait(portrait.copy(widthDp = it)) }
                    CalibrationControl("Alto", portrait.heightDp, 16f..100f) { setPortrait(portrait.copy(heightDp = it)) }
                    Text("Calibración horizontal", style = MaterialTheme.typography.titleMedium)
                    val landscape = Profiles.placement(config, Orientation.LANDSCAPE)
                    fun setLandscape(p: Placement) { config = Profiles.withPlacement(config, Orientation.LANDSCAPE, p) }
                    CalibrationControl("Desplazamiento X", landscape.offsetXDp, -200f..200f) { setLandscape(landscape.copy(offsetXDp = it)) }
                    CalibrationControl("Desplazamiento Y", landscape.offsetYDp, -50f..120f) { setLandscape(landscape.copy(offsetYDp = it)) }
                    CalibrationControl("Ancho", landscape.widthDp, 40f..300f) { setLandscape(landscape.copy(widthDp = it)) }
                    CalibrationControl("Alto", landscape.heightDp, 16f..100f) { setLandscape(landscape.copy(heightDp = it)) }
                    LookSettings(config) { config = it }
                    VisibilitySettings(config) { config = it }
                    HapticsSettings(config) { config = it }
                    EventsSettings(config) { config = it }
                    Text("Gestos", style = MaterialTheme.typography.titleMedium)
                    val gestures = config.android.gestures
                    fun cycle(current: String) = GESTURE_ACTIONS[(GESTURE_ACTIONS.indexOfFirst { it.first == current } + 1).mod(GESTURE_ACTIONS.size)].first
                    listOf(
                        Triple("Toque", gestures.tap) { v: String -> gestures.copy(tap = v) },
                        Triple("Doble toque", gestures.doubleTap) { v: String -> gestures.copy(doubleTap = v) },
                        Triple("Pulsación larga", gestures.longPress) { v: String -> gestures.copy(longPress = v) },
                        Triple("Deslizar a la izquierda", gestures.swipeLeft) { v: String -> gestures.copy(swipeLeft = v) },
                        Triple("Deslizar a la derecha", gestures.swipeRight) { v: String -> gestures.copy(swipeRight = v) },
                        Triple("Deslizar hacia abajo", gestures.swipeDown) { v: String -> gestures.copy(swipeDown = v) },
                    ).forEach { (label, action, update) ->
                        OutlinedButton(onClick = { config = config.copy(android = config.android.copy(gestures = update(cycle(action)))) }, Modifier.fillMaxWidth()) {
                            Text("$label: ${GESTURE_ACTIONS.first { it.first == action }.second}", maxLines = 1)
                        }
                    }
                    Text("Vista previa", style = MaterialTheme.typography.titleMedium)
                    Card(Modifier.fillMaxWidth()) {
                        IslandShape(config.android.style, uniffi.isla_core.IslandMode.EXPANDED, config.theme.motion,
                            Modifier.padding(12.dp).size(portrait.widthDp.dp, portrait.heightDp.dp))
                    }
                    Button(onClick = { ConfigStore.save(this@MainActivity, config) }, Modifier.fillMaxWidth()) { Text("Guardar configuración") }

                    Text("Copia de la configuración", style = MaterialTheme.typography.titleMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { ConfigStore.save(this@MainActivity, config); exportLauncher.launch("isla-burbuja-config.json") }) { Text("Exportar") }
                        OutlinedButton(onClick = { importLauncher.launch(arrayOf("application/json", "text/plain", "*/*")) }) { Text("Importar") }
                    }
                    Text("Utilidades", style = MaterialTheme.typography.titleMedium)
                    Button(onClick = { UtilitiesActivity.open(this@MainActivity, UtilitiesActivity.TAB_CONTROLS) }, Modifier.fillMaxWidth()) { Text("Controles, lanzador y códigos QR") }
                    Text("Comidas", style = MaterialTheme.typography.titleMedium)
                    Button(onClick = { ComidasActivity.open(this@MainActivity) }, Modifier.fillMaxWidth()) { Text("Conectar con Comidas") }
                    Text("Permisos", style = MaterialTheme.typography.titleLarge)
                    Button(onClick = { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }, Modifier.fillMaxWidth()) { Text("Activar servicio de accesibilidad") }
                    Button(onClick = { startActivity(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)) }, Modifier.fillMaxWidth()) { Text("Permitir acceso a notificaciones") }
                    Button(onClick = {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName")))
                    }, Modifier.fillMaxWidth()) { Text("Permitir superposición") }
                    Text("Los ajustes restringidos de Android pueden requerir habilitar la app desde Información de la aplicación.")
                    Text("Demostración", style = MaterialTheme.typography.titleLarge)
                    DemoButton("Multimedia") { sendDemo("media") }
                    DemoButton("Notificación") { sendDemo("notification") }
                    DemoButton("Llamada entrante") { sendDemo("call") }
                    DemoButton("Progreso") { sendDemo("progress") }
                    DemoButton("Descartar") { sendDemo("dismiss") }
                }
              }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        val enabled = Secure.getString(contentResolver, Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
            .split(':').any { it.equals(ComponentName(this, IslandOverlayService::class.java).flattenToString(), ignoreCase = true) }
        if (enabled && IslandOverlayService.connected) {
            stopService(Intent(this, FallbackOverlayService::class.java))
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && Settings.canDrawOverlays(this)) {
            startService(Intent(this, FallbackOverlayService::class.java))
        }
    }

    override fun onDestroy() {
        unregisterReceiver(systemEventsReceiver)
        systemWatchers.stop()
        super.onDestroy()
    }

    private fun sendDemo(event: String) = sendBroadcast(Intent(IslandOverlayService.ACTION_DEMO).setPackage(packageName).putExtra("event", event))
}

@androidx.compose.runtime.Composable
private fun CalibrationControl(label: String, value: Float, range: ClosedFloatingPointRange<Float>, change: (Float) -> Unit) {
    Column {
        Text("$label: ${value.toInt()} dp")
        Slider(value = value.coerceIn(range), onValueChange = change, valueRange = range)
    }
}

@androidx.compose.runtime.Composable
private fun DemoButton(label: String, action: () -> Unit) = Button(onClick = action, Modifier.fillMaxWidth()) { Text(label) }

private fun AndroidStyle.label() = when (this) {
    AndroidStyle.CAPSULE -> "Cápsula"
    AndroidStyle.MINI_CAPSULE -> "Mini cápsula"
    AndroidStyle.CIRCLES -> "Círculos"
    AndroidStyle.ARCS -> "Arcos"
}

private fun ThemeMode.label() = when (this) {
    ThemeMode.SYSTEM -> "Sistema"
    ThemeMode.LIGHT -> "Claro"
    ThemeMode.DARK -> "Oscuro"
}

/** Acciones asignables a un gesto: identificador del núcleo y su nombre en la interfaz. */
val GESTURE_ACTIONS = listOf(
    "none" to "Nada",
    "expand" to "Desplegar / abrir la app",
    "dismiss" to "Descartar",
    "open_controls" to "Abrir controles",
    "open_launcher" to "Abrir lanzador",
    "open_qr" to "Abrir códigos QR",
    "media_play_pause" to "Reproducir/pausar",
    "media_next" to "Siguiente pista",
    "media_previous" to "Pista anterior",
    "scroll_to_top" to "Subir al inicio",
)
