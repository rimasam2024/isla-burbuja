package com.islaburbuja.android

import android.app.Notification
import android.app.Notification.CATEGORY_CALL
import android.app.RemoteInput
import android.content.Intent
import android.app.PendingIntent
import android.media.MediaMetadata
import android.media.session.MediaController
import android.media.session.PlaybackState
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import uniffi.isla_core.CallState
import uniffi.isla_core.IslandEvent
import uniffi.isla_core.SystemKind

/** Escucha fuentes del sistema y pasa los eventos al motor del overlay. */
class IslandNotificationListener : NotificationListenerService() {
    private val controllers = mutableMapOf<String, MediaController>()
    private val sessionsListener = android.media.session.MediaSessionManager.OnActiveSessionsChangedListener { list -> trackSessions(list.orEmpty()) }
    private val callbacks = mutableMapOf<String, MediaController.Callback>()

    /** Un callback por sesión: comparar objetos de estado por identidad perdía actualizaciones. */
    private fun callbackFor(controller: MediaController) = object : MediaController.Callback() {
        override fun onPlaybackStateChanged(state: PlaybackState?) = emitMedia(controller)
        override fun onMetadataChanged(metadata: MediaMetadata?) = emitMedia(controller)
        override fun onSessionDestroyed() = emit("dismiss", "id" to "media:${controller.packageName}")
    }
    /** IDs de las copias de Live Update publicadas por este listener. */
    private val liveIds = mutableSetOf<Int>()
    private val replyActions = mutableMapOf<String, Pair<PendingIntent, RemoteInput>>()
    companion object {
        const val ACTION_EVENT = "com.islaburbuja.android.ISLAND_EVENT"
        private const val EXTRA_TYPE = "event_type"

        @Volatile private var instance: IslandNotificationListener? = null

        /** Controla la sesión multimedia de `app` (`previous`, `play_pause`, `next`). */
        fun mediaControl(app: String, action: String): Boolean {
            val listener = instance ?: return false
            return listener.runControl(app, action)
        }

        /** Responde a una notificación con `RemoteInput`; `false` si no admite respuesta. */
        fun replyTo(notificationId: String, text: String): Boolean = instance?.reply(notificationId, text) ?: false

        fun eventFromIntent(intent: Intent): IslandEvent? = when (intent.getStringExtra(EXTRA_TYPE)) {
            "media" -> IslandEvent.Media(intent.getStringExtra("app").orEmpty(), intent.getStringExtra("title").orEmpty(), intent.getStringExtra("artist"), intent.getBooleanExtra("playing", false), intent.getLongExtra("position", 0).coerceAtLeast(0).toULong(), intent.getLongExtra("duration", 0).coerceAtLeast(0).toULong())
            "notification" -> IslandEvent.Notification(intent.getStringExtra("id").orEmpty(), intent.getStringExtra("app").orEmpty(), intent.getStringExtra("title").orEmpty(), intent.getStringExtra("body").orEmpty(), intent.getBooleanExtra("reply", false))
            "progress" -> IslandEvent.Progress(intent.getStringExtra("id").orEmpty(), intent.getStringExtra("title").orEmpty(), intent.getFloatExtra("fraction", 0f).coerceIn(0f, 1f), intent.getBooleanExtra("done", false))
            "call" -> IslandEvent.Call(intent.getStringExtra("id").orEmpty(), intent.getStringExtra("title").orEmpty(), CallState.valueOf(intent.getStringExtra("state") ?: "RINGING"))
            "dismiss" -> IslandEvent.Dismiss(intent.getStringExtra("id").orEmpty())
            "system" -> IslandEvent.System(SystemKind.valueOf(intent.getStringExtra("kind") ?: "BATTERY"), intent.getBooleanExtra("on", false), if (intent.hasExtra("value")) intent.getFloatExtra("value", 0f) else null, intent.getStringExtra("label"))
            else -> null
        }
    }

    override fun onListenerConnected() {
        super.onListenerConnected()
        instance = this
        val component = android.content.ComponentName(this, javaClass)
        val manager = getSystemService(android.media.session.MediaSessionManager::class.java)
        runCatching { manager.addOnActiveSessionsChangedListener(sessionsListener, component) }
        trackSessions(runCatching { manager.getActiveSessions(component) }.getOrDefault(emptyList()))
    }

    /** Sigue las sesiones activas: se suscribe a las nuevas y suelta las que desaparecen. */
    private fun trackSessions(list: List<MediaController>) {
        val active = list.associateBy { it.packageName }
        controllers.filterKeys { it !in active }.forEach { (pkg, old) ->
            callbacks.remove(pkg)?.let { runCatching { old.unregisterCallback(it) } }
            controllers.remove(pkg)
            emit("dismiss", "id" to "media:$pkg")
        }
        active.forEach { (pkg, controller) ->
            if (controllers[pkg]?.sessionToken != controller.sessionToken) {
                callbacks.remove(pkg)?.let { cb -> controllers[pkg]?.let { runCatching { it.unregisterCallback(cb) } } }
                controllers[pkg] = controller
                callbackFor(controller).also { callbacks[pkg] = it; controller.registerCallback(it) }
            }
            emitMedia(controller)
        }
    }

    private fun runControl(app: String, action: String): Boolean {
        val controller = controllers[app] ?: return false
        if (action.startsWith("seek:")) {
            action.removePrefix("seek:").toLongOrNull()?.let { seek(controller, it) }
            return true
        }
        when (action) {
            "previous" -> previous(controller)
            "play_pause" -> playPause(controller)
            "next" -> next(controller)
            else -> return false
        }
        return true
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        // Las copias de Live Updates son de Isla: sin esto aparecerían duplicadas en la isla.
        if (sbn.packageName == packageName) return
        val n = sbn.notification
        val extras = n.extras
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty()
        val body = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty()
        if (n.category == CATEGORY_CALL) {
            emit("call", "id" to sbn.key, "title" to title, "state" to if (n.flags and Notification.FLAG_ONGOING_EVENT != 0) "ACTIVE" else "RINGING")
            return
        }
        // Las notificaciones de reproductores (Spotify, YouTube…) ya llegan como sesión multimedia.
        if (extras.containsKey(Notification.EXTRA_MEDIA_SESSION) || n.category == Notification.CATEGORY_TRANSPORT) return
        val progress = extras.getInt(Notification.EXTRA_PROGRESS, -1)
        val max = extras.getInt(Notification.EXTRA_PROGRESS_MAX, 0)
        // Un progreso indeterminado (o sin máximo) no tiene porcentaje: se ignora en vez de enseñar «0 %».
        val determinate = progress >= 0 && max > 0 && !extras.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE, false)
        if (progress >= 0 && !determinate) { retireLiveUpdate(sbn); return }
        if (determinate) {
            val label = title.ifBlank { body }.ifBlank {
                runCatching { packageManager.getApplicationLabel(packageManager.getApplicationInfo(sbn.packageName, 0)).toString() }.getOrDefault(sbn.packageName)
            }
            emit("progress", "id" to sbn.key, "title" to label, "fraction" to progress.toFloat() / max, "done" to (progress >= max))
            publishLiveUpdate(sbn, label, body, progress, max)
        } else {
            retireLiveUpdate(sbn)
            val reply = n.actions.orEmpty().firstNotNullOfOrNull { action ->
                val input = action.remoteInputs.orEmpty().firstOrNull { it.allowFreeFormInput }
                if (input != null && action.actionIntent != null) action.actionIntent to input else null
            }
            if (reply != null) replyActions[sbn.key] = reply
            val canReply = reply != null
            emit("notification", "id" to sbn.key, "app" to sbn.packageName, "title" to title, "body" to body, "reply" to canReply)
        }
    }

    /** Publica la copia como Live Update (o la retira al terminar). La original no se toca. */
    private fun publishLiveUpdate(sbn: StatusBarNotification, label: String, body: String, progress: Int, max: Int) {
        val action = liveUpdateAction(LiveUpdatePrefs.isEnabled(this), LiveUpdatePublisher.isAvailable(this), progress, max)
        val spec = liveUpdateSpec(sbn.key, sbn.packageName, packageName, label, body, progress, max)
        if (action == LiveUpdateAction.PUBLISH && spec != null) {
            LiveUpdatePublisher.publish(this, spec, sbn.notification.contentIntent)
            liveIds.add(spec.notificationId)
        } else retireLiveUpdate(sbn)
    }

    /** Retira la copia de `sbn` si este listener la publicó: la original ya no es un progreso a medias. */
    private fun retireLiveUpdate(sbn: StatusBarNotification) {
        val id = sbn.key.hashCode()
        if (liveIds.remove(id)) LiveUpdatePublisher.cancel(this, id)
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        if (sbn.packageName != packageName) { liveIds.remove(sbn.key.hashCode()); LiveUpdatePublisher.cancel(this, sbn.key.hashCode()) }
        if (sbn.notification.category == CATEGORY_CALL) emit("call", "id" to sbn.key, "title" to sbn.notification.extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(), "state" to "ENDED")
        emit("dismiss", "id" to sbn.key)
        replyActions.remove(sbn.key)
    }
    override fun onListenerDisconnected() {
        super.onListenerDisconnected()
        controllers.forEach { (pkg, controller) -> callbacks[pkg]?.let { runCatching { controller.unregisterCallback(it) } } }
        callbacks.clear()
        controllers.clear()
        runCatching { getSystemService(android.media.session.MediaSessionManager::class.java).removeOnActiveSessionsChangedListener(sessionsListener) }
        if (instance === this) instance = null
        requestRebind(android.content.ComponentName(this, javaClass))
    }

    private fun emitMedia(controller: MediaController) {
        val state = controller.playbackState
        // Entre un vídeo y otro la sesión pasa por NONE/STOPPED: no se descarta, se mantiene la tarjeta y se actualiza.
        val metadata = controller.metadata ?: return
        fun text(vararg keys: String) = keys.firstNotNullOfOrNull { key -> metadata.getString(key)?.takeIf { it.isNotBlank() } }
        val title = text(MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE, MediaMetadata.METADATA_KEY_ALBUM).orEmpty()
        val artist = text(MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST, MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE, MediaMetadata.METADATA_KEY_AUTHOR)
        if (title.isEmpty()) return
        emit("media", "app" to controller.packageName, "title" to title, "artist" to artist, "playing" to (state?.state in listOf(PlaybackState.STATE_PLAYING, PlaybackState.STATE_BUFFERING, PlaybackState.STATE_CONNECTING)), "position" to (state?.position ?: 0L), "duration" to (metadata.getLong(MediaMetadata.METADATA_KEY_DURATION)))
    }

    /** Controles disponibles para enlazar desde la interfaz multimedia. */
    fun controls(controller: MediaController) = controller.transportControls
    fun previous(controller: MediaController) = controller.transportControls.skipToPrevious()
    fun playPause(controller: MediaController) {
        if (controller.playbackState?.state == PlaybackState.STATE_PLAYING) controller.transportControls.pause()
        else controller.transportControls.play()
    }
    fun next(controller: MediaController) = controller.transportControls.skipToNext()
    fun seek(controller: MediaController, positionMs: Long) = controller.transportControls.seekTo(positionMs.coerceAtLeast(0))

    fun reply(notificationId: String, text: String): Boolean {
        val (pendingIntent, input) = replyActions[notificationId] ?: return false
        val fillIn = Intent().addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        RemoteInput.addResultsToIntent(arrayOf(input), fillIn, android.os.Bundle().apply { putCharSequence(input.resultKey, text) })
        return runCatching { pendingIntent.send(this, 0, fillIn); true }.getOrDefault(false)
    }

    private fun emit(type: String, vararg fields: Pair<String, Any?>) {
        val intent = Intent(ACTION_EVENT).setPackage(packageName).putExtra(EXTRA_TYPE, type)
        fields.forEach { (key, value) -> when (value) {
            is String -> intent.putExtra(key, value); is Boolean -> intent.putExtra(key, value)
            is Int -> intent.putExtra(key, value); is Long -> intent.putExtra(key, value)
            is Float -> intent.putExtra(key, value)
        } }
        sendBroadcast(intent)
    }
}
