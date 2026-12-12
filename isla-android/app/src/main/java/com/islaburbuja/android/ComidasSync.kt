package com.islaburbuja.android

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.widget.Toast
import uniffi.isla_core.ComidasFfiException
import uniffi.isla_core.ComidasHub
import uniffi.isla_core.ComidasListener
import uniffi.isla_core.IslandEvent
import java.time.LocalDate
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Sincroniza Comidas y entrega sus tarjetas a la isla. Sin sesión o sin ajustes
 * no hace ninguna llamada de red. Se refresca por eventos (cambios en vivo y
 * cambio de fecha), sin sondeos.
 */
class ComidasSync(private val context: Context, private val push: (IslandEvent) -> Unit) {
    private val executor = Executors.newSingleThreadExecutor()
    private val ui = Handler(Looper.getMainLooper())
    private val pending = AtomicBoolean(false)
    private var hub: ComidasHub? = null
    private var shown = emptySet<String>()

    /** Reconstruye el cliente con los ajustes y la sesión guardados y sincroniza. */
    fun restart() = executor.execute {
        hub?.stopRealtime()
        hub = null
        val settings = ComidasStore.settings(context)
        val session = ComidasStore.session(context)
        if (settings.configured && session != null) {
            hub = runCatching { ComidasHub(settings.url, settings.key).also { it.restoreSession(session) } }.getOrNull()
        }
        sync()
    }

    /** Pide una sincronización; las ráfagas se funden en una. */
    fun requestSync() {
        if (pending.compareAndSet(false, true)) executor.execute { pending.set(false); sync() }
    }

    fun stop() {
        executor.execute { hub?.stopRealtime(); hub = null }
        executor.shutdown()
    }

    private fun dismissAll() {
        shown.forEach { push(IslandEvent.Dismiss(it)) }
        shown = emptySet()
    }

    private fun sync() {
        val current = hub
        if (current == null) { dismissAll(); return }
        try {
            val cards = current.syncCards(LocalDate.now().toEpochDay())
            current.sessionJson()?.let { ComidasStore.saveSession(context, it) }
            val ids = cards.map { it.id }.toSet()
            (shown - ids).forEach { push(IslandEvent.Dismiss(it)) }
            cards.forEach { push(IslandEvent.Provider(it)) }
            shown = ids
            current.startRealtime(object : ComidasListener { override fun changed() = requestSync() })
        } catch (e: ComidasFfiException.Auth) {
            // Sesión caducada: se olvida y se pide iniciar sesión de nuevo desde Ajustes.
            ComidasStore.saveSession(context, null)
            hub = null
            dismissAll()
            toast("Comidas: la sesión ha caducado")
        } catch (e: Exception) {
            // Sin red u otro fallo temporal: se conservan las tarjetas y se reintenta con el siguiente evento.
        }
    }

    /** Acciones de las tarjetas: `open` y `cooked:<comida|cena>`. */
    fun action(actionId: String) {
        if (actionId == "open") {
            val url = ComidasStore.settings(context).appUrl
            if (url.isBlank()) { toast("Indica la dirección de la PWA en Comidas"); return }
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            return
        }
        val slot = actionId.removePrefix("cooked:")
        executor.execute {
            val message = try {
                val now = LocalDate.now()
                "Marcado: " + (hub?.markCooked(slot, now.toEpochDay(), now.toString()) ?: error("Sin sesión"))
            } catch (e: Exception) {
                e.message ?: "No se pudo marcar"
            }
            toast(message)
        }
    }

    private fun toast(text: String) = ui.post { Toast.makeText(context, text, Toast.LENGTH_SHORT).show() }
}
