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
import uniffi.isla_core.ThemeMode

class MainActivity : ComponentActivity() {
    private lateinit var systemEventsReceiver: SystemEventsReceiver
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        systemEventsReceiver = SystemEventsReceiver.register(this)
        window.statusBarColor = android.graphics.Color.TRANSPARENT
        val initial = ConfigStore.load(this)
        setContent {
            var config by remember { mutableStateOf(initial) }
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
                    val portrait = config.android.portrait
                    CalibrationControl("Desplazamiento X", portrait.offsetXDp, -100f..100f) { config = config.copy(android = config.android.copy(portrait = portrait.copy(offsetXDp = it))) }
                    CalibrationControl("Desplazamiento Y", portrait.offsetYDp, -50f..120f) { config = config.copy(android = config.android.copy(portrait = portrait.copy(offsetYDp = it))) }
                    CalibrationControl("Ancho", portrait.widthDp, 40f..300f) { config = config.copy(android = config.android.copy(portrait = portrait.copy(widthDp = it))) }
                    CalibrationControl("Alto", portrait.heightDp, 16f..100f) { config = config.copy(android = config.android.copy(portrait = portrait.copy(heightDp = it))) }
                    Text("Calibración horizontal", style = MaterialTheme.typography.titleMedium)
                    val landscape = config.android.landscape
                    CalibrationControl("Desplazamiento X", landscape.offsetXDp, -200f..200f) { config = config.copy(android = config.android.copy(landscape = landscape.copy(offsetXDp = it))) }
                    CalibrationControl("Desplazamiento Y", landscape.offsetYDp, -50f..120f) { config = config.copy(android = config.android.copy(landscape = landscape.copy(offsetYDp = it))) }
                    CalibrationControl("Ancho", landscape.widthDp, 40f..300f) { config = config.copy(android = config.android.copy(landscape = landscape.copy(widthDp = it))) }
                    CalibrationControl("Alto", landscape.heightDp, 16f..100f) { config = config.copy(android = config.android.copy(landscape = landscape.copy(heightDp = it))) }
                    Text("Vista previa", style = MaterialTheme.typography.titleMedium)
                    Card(Modifier.fillMaxWidth()) {
                        IslandShape(config.android.style, uniffi.isla_core.IslandMode.EXPANDED, config.theme.motion,
                            Modifier.padding(12.dp).size(config.android.portrait.widthDp.dp, config.android.portrait.heightDp.dp))
                    }
                    Button(onClick = { ConfigStore.save(this@MainActivity, config) }, Modifier.fillMaxWidth()) { Text("Guardar configuración") }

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
