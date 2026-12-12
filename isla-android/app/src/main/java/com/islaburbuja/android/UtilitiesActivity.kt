package com.islaburbuja.android

import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Tab
import androidx.compose.material3.TabRow
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions

/** Utilidades de la Fase 3: controles del sistema, lanzador con contactos rápidos y gestor de códigos QR. */
class UtilitiesActivity : ComponentActivity() {
    private var onScanned: ((String, String) -> Unit)? = null
    private val scanner = registerForActivityResult(ScanContract()) { result ->
        val text = result.contents ?: return@registerForActivityResult
        val format = result.formatName ?: "QR_CODE"
        QrHistoryStore.add(this, text, format, System.currentTimeMillis())
        onScanned?.invoke(text, format)
    }
    private val cameraPermission = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) launchScan()
    }
    private val contactsPermission = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { recreate() }

    private fun launchScan() {
        scanner.launch(
            ScanOptions()
                .setPrompt("Apunta al código")
                .setBeepEnabled(false)
                .setOrientationLocked(false)
                .setCaptureActivity(PortraitCaptureActivity::class.java),
        )
    }

    private fun startScan() {
        if (checkSelfPermission(android.Manifest.permission.CAMERA) == android.content.pm.PackageManager.PERMISSION_GRANTED) launchScan()
        else cameraPermission.launch(android.Manifest.permission.CAMERA)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val config = ConfigStore.load(this)
        val startTab = intent.getIntExtra(EXTRA_TAB, TAB_CONTROLS)
        setContent {
            IslandTheme(config) {
                Surface(Modifier.fillMaxSize().statusBarsPadding(), color = MaterialTheme.colorScheme.background, contentColor = MaterialTheme.colorScheme.onBackground) {
                    var tab by remember { mutableStateOf(startTab) }
                    Column {
                        TabRow(selectedTabIndex = tab) {
                            listOf("Controles", "Lanzador", "Códigos QR").forEachIndexed { index, label ->
                                Tab(selected = tab == index, onClick = { tab = index }, text = { Text(label) })
                            }
                        }
                        when (tab) {
                            TAB_CONTROLS -> ControlsTab()
                            TAB_LAUNCHER -> LauncherTab()
                            else -> QrTab(
                                onScan = ::startScan,
                                register = { onScanned = it },
                            )
                        }
                    }
                }
            }
        }
        if (savedInstanceState == null && intent.getBooleanExtra(EXTRA_SCAN, false)) startScan()
    }

    @Composable
    private fun ControlsTab() {
        val context = LocalContext.current
        var brightness by remember { mutableStateOf(SystemControls.getBrightness(context)) }
        var volume by remember { mutableStateOf(SystemControls.getVolume(context)) }
        var torch by remember { mutableStateOf(0.5f) }
        var torchOn by remember { mutableStateOf(SystemControls.isTorchOn()) }
        var message by remember { mutableStateOf("") }
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text("Brillo")
            if (SystemControls.canWriteSettings(context)) {
                Slider(brightness, { brightness = it; SystemControls.setBrightness(context, it) })
            } else {
                Button(onClick = { SystemControls.openWriteSettingsScreen(context) }) { Text("Permitir modificar el brillo") }
            }
            Text("Volumen multimedia")
            Slider(volume, { volume = it; SystemControls.setVolume(context, it) })
            Text("Linterna")
            if (SystemControls.torchSupported(context)) {
                if (SystemControls.torchMaxLevel(context) > 1) {
                    Slider(torch, { torch = it; if (torchOn) SystemControls.setTorch(context, true, it) })
                }
                Button(onClick = {
                    val next = !torchOn
                    if (SystemControls.setTorch(context, next, torch)) torchOn = next else message = "No se pudo cambiar la linterna"
                }) { Text(if (torchOn) "Apagar linterna" else "Encender linterna") }
            } else {
                Text("Este dispositivo no tiene linterna.")
            }
            if (message.isNotEmpty()) Text(message)
        }
    }

    @Composable
    private fun LauncherTab() {
        val context = LocalContext.current
        val apps = remember { AppLauncherData.installedApps(context) }
        val contacts = remember { AppLauncherData.starredContacts(context) }
        var query by remember { mutableStateOf("") }
        val shown = AppLauncherData.searchApps(apps, query)
        Column(Modifier.padding(horizontal = 20.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), label = { Text("Buscar aplicación") }, singleLine = true)
            if (AppLauncherData.hasContactsPermission(context)) {
                contacts.forEach { contact ->
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("★ ${contact.name}", Modifier.weight(1f))
                        contact.phone?.let { phone ->
                            OutlinedButton(onClick = { AppLauncherData.dial(context, phone) }) { Text("Llamar") }
                            OutlinedButton(onClick = { AppLauncherData.message(context, phone) }) { Text("SMS") }
                        }
                    }
                }
            } else {
                OutlinedButton(onClick = { contactsPermission.launch(android.Manifest.permission.READ_CONTACTS) }) { Text("Mostrar contactos favoritos") }
            }
            LazyColumn(Modifier.fillMaxSize()) {
                items(shown, key = { it.packageName }) { app ->
                    Text(app.label, Modifier.fillMaxWidth().clickable { AppLauncherData.launchApp(context, app.packageName) }.padding(vertical = 12.dp))
                }
            }
        }
    }

    @Composable
    private fun QrTab(onScan: () -> Unit, register: (((String, String) -> Unit)) -> Unit) {
        val context = LocalContext.current
        var history by remember { mutableStateOf(QrHistoryStore.load(context)) }
        var generated by remember { mutableStateOf("") }
        register { _, _ -> history = QrHistoryStore.load(context) }
        Column(Modifier.padding(horizontal = 20.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onScan, Modifier.fillMaxWidth()) { Text("Escanear código") }
            OutlinedTextField(generated, { generated = it }, Modifier.fillMaxWidth(), label = { Text("Texto para generar un QR") }, singleLine = true)
            QrActions.generate(generated)?.let { bitmap ->
                Image(bitmap.asImageBitmap(), "Código QR generado", Modifier.size(180.dp))
            }
            LazyColumn(Modifier.fillMaxSize()) {
                items(history, key = { it.id }) { record ->
                    Column(Modifier.fillMaxWidth().padding(vertical = 8.dp)) {
                        Text(record.text, maxLines = 2)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (QrActions.isUrl(record.text)) OutlinedButton(onClick = { QrActions.open(context, record.text) }) { Text("Abrir") }
                            OutlinedButton(onClick = { QrActions.copy(context, record.text) }) { Text("Copiar") }
                            OutlinedButton(onClick = { history = QrHistoryStore.remove(context, record.id) }) { Text("Quitar") }
                        }
                    }
                }
            }
            if (history.isNotEmpty()) OutlinedButton(onClick = { history = QrHistoryStore.clear(context) }) { Text("Vaciar historial") }
        }
    }

    companion object {
        const val TAB_CONTROLS = 0
        const val TAB_LAUNCHER = 1
        const val TAB_QR = 2
        private const val EXTRA_TAB = "tab"
        private const val EXTRA_SCAN = "scan"

        /** Abre las utilidades; con `scan` lanza el escáner de códigos nada más abrirse. */
        fun open(context: Context, tab: Int, scan: Boolean = false) {
            context.startActivity(Intent(context, UtilitiesActivity::class.java).putExtra(EXTRA_TAB, tab).putExtra(EXTRA_SCAN, scan).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }
}
