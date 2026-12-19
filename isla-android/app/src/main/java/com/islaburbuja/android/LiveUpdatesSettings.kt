package com.islaburbuja.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner

private const val TEST_NOTIFICATION_ID = 0x1517

/** Qué impide hoy publicar Live Updates, en palabras para el usuario (`null` si nada). */
private fun blocker(context: Context): String? = when {
    Build.VERSION.SDK_INT < Build.VERSION_CODES.BAKLAVA -> "Requiere Android 16 o superior."
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
        context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED ->
        "Falta el permiso de notificaciones."
    !LiveUpdatePublisher.isAvailable(context) -> "Android no permite a Isla Burbuja publicar Live Updates: actívalo en los ajustes de promoción."
    else -> null
}

/**
 * Abre los ajustes de promoción del sistema. Esa pantalla no existe en Android 16 «0» (llega con 16 QPR2),
 * donde se abren los ajustes de notificaciones de la app.
 */
private fun openPromotionSettings(context: Context) {
    fun open(action: String) = Intent(action).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { context.startActivity(open(Settings.ACTION_APP_NOTIFICATION_PROMOTION_SETTINGS)) }
        .recoverCatching { context.startActivity(open(Settings.ACTION_APP_NOTIFICATION_SETTINGS)) }
}

/** Interruptor de Live Updates, estado del permiso y accesos para concederlo. */
@Composable
fun LiveUpdatesSettings() {
    val context = LocalContext.current
    var enabled by remember { mutableStateOf(LiveUpdatePrefs.isEnabled(context)) }
    // Se vuelve a evaluar al regresar de los ajustes del sistema, donde se concede el permiso.
    var refresh by remember { mutableIntStateOf(0) }
    val owner = context as? LifecycleOwner
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_RESUME) refresh++ }
        owner?.lifecycle?.addObserver(observer)
        onDispose { owner?.lifecycle?.removeObserver(observer) }
    }
    val askNotifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { refresh++ }
    val problem = remember(refresh) { blocker(context) }

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            "Copia el progreso de otras apps (viajes, pedidos, descargas) como Live Update de Android, con chip en la barra de estado y en la pantalla de bloqueo. La notificación original no se toca.",
            style = MaterialTheme.typography.bodyMedium,
        )
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("Publicar Live Updates", Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            Switch(checked = enabled, onCheckedChange = { enabled = it; LiveUpdatePrefs.setEnabled(context, it); if (!it) LiveUpdatePublisher.cancelAll(context) })
        }
        Text(problem ?: "Disponible en este dispositivo.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            OutlinedButton(onClick = { askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS) }, Modifier.fillMaxWidth()) { Text("Permitir notificaciones") }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) {
            OutlinedButton(onClick = { openPromotionSettings(context) }, Modifier.fillMaxWidth()) { Text("Abrir ajustes de promoción") }
        }
        Button(onClick = {
            LiveUpdatePublisher.publish(context, LiveUpdateSpec(TEST_NOTIFICATION_ID, "Prueba de Live Update", "Progreso de ejemplo", 40, 100), null)
        }, Modifier.fillMaxWidth(), enabled = problem == null) { Text("Probar (40 %)") }
        OutlinedButton(onClick = { LiveUpdatePublisher.cancel(context, TEST_NOTIFICATION_ID) }, Modifier.fillMaxWidth()) { Text("Retirar la prueba") }
    }
}
