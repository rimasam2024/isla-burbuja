package com.islaburbuja.android

import android.content.Intent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import uniffi.isla_core.IslandConfig

private data class InstalledApp(val label: String, val packageName: String)

private const val VISIBLE_ROWS = 30

/** Dónde se ve la isla: pantalla de bloqueo y aplicaciones en las que se oculta. */
@Composable
fun VisibilitySettings(config: IslandConfig, onChange: (IslandConfig) -> Unit) {
    val context = LocalContext.current
    val v = config.visibility
    var filter by remember { mutableStateOf("") }
    val apps = remember {
        val pm = context.packageManager
        val launcher = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        pm.queryIntentActivities(launcher, 0)
            .map { InstalledApp(it.loadLabel(pm).toString(), it.activityInfo.packageName) }
            .filter { it.packageName != context.packageName }
            .distinctBy { it.packageName }
            .sortedBy { it.label.lowercase() }
    }
    fun update(next: uniffi.isla_core.VisibilityConfig) = onChange(config.copy(visibility = next))

    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Visibilidad", style = MaterialTheme.typography.titleMedium)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text("Mostrar tarjetas en la pantalla de bloqueo", Modifier.weight(1f))
            Switch(checked = v.lockScreen, onCheckedChange = { update(v.copy(lockScreen = it)) })
        }
        Text("Ocultar la isla en estas aplicaciones (${v.hiddenApps.size})")
        OutlinedTextField(value = filter, onValueChange = { filter = it }, label = { Text("Buscar aplicación") }, singleLine = true, modifier = Modifier.fillMaxWidth())
        val shown = apps.filter { filter.isBlank() || it.label.contains(filter, true) || it.packageName.contains(filter, true) }
        // Las ya ocultas primero, para poder revisarlas y quitarlas.
        (shown.filter { it.packageName in v.hiddenApps } + shown.filter { it.packageName !in v.hiddenApps }).take(VISIBLE_ROWS).forEach { app ->
            val hidden = app.packageName in v.hiddenApps
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(app.label)
                    Text(app.packageName, style = MaterialTheme.typography.labelSmall)
                }
                OutlinedButton(
                    onClick = { update(v.copy(hiddenApps = if (hidden) v.hiddenApps - app.packageName else v.hiddenApps + app.packageName)) },
                    modifier = Modifier.padding(start = 8.dp),
                ) { Text(if (hidden) "Oculta" else "Visible") }
            }
        }
        if (shown.size > VISIBLE_ROWS) Text("Hay ${shown.size - VISIBLE_ROWS} más: usa el buscador.", style = MaterialTheme.typography.labelSmall)
    }
}
