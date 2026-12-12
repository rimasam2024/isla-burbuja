package com.islaburbuja.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.isla_core.Envelope
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.coreHello
import uniffi.isla_core.encodeEnvelope
import uniffi.isla_core.protocolVersion

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                var json by remember { mutableStateOf("Pulsa para codificar un evento Dismiss.") }
                Column(
                    modifier = Modifier.fillMaxSize().padding(24.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    Text(coreHello("Isla"))
                    Text("Versión del protocolo: ${protocolVersion()}")
                    Button(onClick = {
                        val envelope = Envelope(
                            v = protocolVersion(),
                            device = "android",
                            tsMs = System.currentTimeMillis().toULong(),
                            event = IslandEvent.Dismiss(id = "demo"),
                        )
                        json = encodeEnvelope(envelope)
                    }) {
                        Text("Codificar Dismiss")
                    }
                    Text(json)
                }
            }
        }
    }
}
