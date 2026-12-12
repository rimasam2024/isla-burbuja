package com.islaburbuja.android

import android.content.Context
import android.content.Intent
import android.os.Bundle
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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.isla_core.ComidasHub
import uniffi.isla_core.comidasDiscover

/** Alta de Comidas en dos pasos: dirección de la PWA y, después, correo con contraseña o código. */
class ComidasActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                Surface(Modifier.fillMaxSize()) {
                    val scope = rememberCoroutineScope()
                    var settings by remember { mutableStateOf(ComidasStore.settings(this)) }
                    var signedIn by remember { mutableStateOf(ComidasStore.session(this) != null) }
                    var appUrl by remember { mutableStateOf(settings.appUrl) }
                    var email by remember { mutableStateOf("") }
                    var secret by remember { mutableStateOf("") }
                    var useCode by remember { mutableStateOf(false) }
                    var codeSent by remember { mutableStateOf(false) }
                    var busy by remember { mutableStateOf(false) }
                    var message by remember { mutableStateOf("") }

                    fun run(done: String = "", block: suspend () -> Unit) {
                        busy = true; message = ""
                        scope.launch {
                            try { withContext(Dispatchers.IO) { block() }; message = done } catch (e: Exception) { message = e.message ?: "Error" }
                            busy = false
                        }
                    }
                    fun changed() = sendBroadcast(Intent(ComidasStore.ACTION_CHANGED).setPackage(packageName))

                    Column(
                        Modifier.fillMaxSize().statusBarsPadding().verticalScroll(rememberScrollState()).padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Text("Comidas", style = MaterialTheme.typography.headlineSmall)
                        if (!settings.configured) {
                            Text("1 · Dirección de tu PWA de Comidas")
                            OutlinedTextField(appUrl, { appUrl = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text("https://…") },
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri))
                            Button(onClick = {
                                run("Conectado: ahora inicia sesión") {
                                    val c = comidasDiscover(appUrl)
                                    val s = ComidasStore.Settings(c.url, c.key, appUrl.trim())
                                    ComidasStore.saveSettings(this@ComidasActivity, s)
                                    settings = s
                                }
                            }, Modifier.fillMaxWidth(), enabled = !busy && appUrl.isNotBlank()) { Text(if (busy) "Conectando…" else "Conectar") }
                        } else if (!signedIn) {
                            Text("2 · Inicia sesión con tu cuenta de Comidas")
                            OutlinedTextField(email, { email = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text("Correo") },
                                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email))
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FilterChip(!useCode, { useCode = false }, { Text("Contraseña") })
                                FilterChip(useCode, { useCode = true }, { Text("Código por correo") })
                            }
                            if (useCode && !codeSent) {
                                Button(onClick = {
                                    run("Código enviado al correo") {
                                        ComidasHub(settings.url, settings.key).sendCode(email)
                                        codeSent = true
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy && email.isNotBlank()) { Text("Enviar código") }
                            } else {
                                OutlinedTextField(secret, { secret = it }, Modifier.fillMaxWidth(), singleLine = true,
                                    label = { Text(if (useCode) "Código del correo" else "Contraseña") },
                                    visualTransformation = if (useCode) VisualTransformation.None else PasswordVisualTransformation())
                                Button(onClick = {
                                    run("Sesión iniciada") {
                                        val hub = ComidasHub(settings.url, settings.key)
                                        val json = if (useCode) hub.verifyCode(email, secret) else hub.signInPassword(email, secret)
                                        ComidasStore.saveSession(this@ComidasActivity, json)
                                        secret = ""
                                        signedIn = true
                                        changed()
                                    }
                                }, Modifier.fillMaxWidth(), enabled = !busy && email.isNotBlank() && secret.isNotBlank()) { Text("Iniciar sesión") }
                            }
                            OutlinedButton(onClick = {
                                ComidasStore.saveSettings(this@ComidasActivity, ComidasStore.Settings(appUrl = settings.appUrl))
                                settings = ComidasStore.settings(this@ComidasActivity); appUrl = settings.appUrl
                            }) { Text("Cambiar de PWA") }
                        } else {
                            Text("✓ Conectado. Las tarjetas de Comidas aparecen en la isla.")
                            OutlinedButton(onClick = {
                                ComidasStore.saveSession(this@ComidasActivity, null); signedIn = false; changed()
                            }, Modifier.fillMaxWidth()) { Text("Cerrar sesión") }
                            OutlinedButton(onClick = {
                                ComidasStore.saveSession(this@ComidasActivity, null)
                                ComidasStore.saveSettings(this@ComidasActivity, ComidasStore.Settings(appUrl = settings.appUrl))
                                settings = ComidasStore.settings(this@ComidasActivity); appUrl = settings.appUrl
                                signedIn = false; changed()
                            }, Modifier.fillMaxWidth()) { Text("Desconectar") }
                        }
                        if (message.isNotBlank()) Text(message, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
    }

    companion object {
        fun open(context: Context) = context.startActivity(Intent(context, ComidasActivity::class.java))
    }
}
