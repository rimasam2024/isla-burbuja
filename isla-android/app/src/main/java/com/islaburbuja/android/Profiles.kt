package com.islaburbuja.android

import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import uniffi.isla_core.IslandConfig
import uniffi.isla_core.Orientation
import uniffi.isla_core.Placement
import uniffi.isla_core.ProfileKey
import uniffi.isla_core.ProfilePlatform
import uniffi.isla_core.profileResolve
import uniffi.isla_core.profileUpsert
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Acceso de Android a los perfiles del esquema v2: un perfil por resolución
 * y orientación. Las claves se calculan siempre con la pantalla del sistema,
 * para que la actividad y los servicios obtengan la misma clave.
 */
object Profiles {
    fun key(orientation: Orientation): ProfileKey {
        val dm = Resources.getSystem().displayMetrics
        val short = min(dm.widthPixels, dm.heightPixels)
        val long = max(dm.widthPixels, dm.heightPixels)
        val landscape = orientation == Orientation.LANDSCAPE
        return ProfileKey(
            platform = ProfilePlatform.ANDROID,
            displayId = "",
            widthPx = (if (landscape) long else short).toUInt(),
            heightPx = (if (landscape) short else long).toUInt(),
            orientation = orientation,
            scalePercent = (dm.density * 100).roundToInt().coerceIn(50, 500).toUInt(),
        )
    }

    fun orientationOf(context: Context): Orientation =
        if (context.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) Orientation.LANDSCAPE else Orientation.PORTRAIT

    /** Colocación del perfil de esa orientación (el exacto, uno derivado o el de por defecto). */
    fun placement(config: IslandConfig, orientation: Orientation): Placement =
        profileResolve(config.profiles, key(orientation)).placement

    /** Apariencia del perfil de la orientación actual o, si no la tiene, la global. */
    fun appearance(context: Context, config: IslandConfig): uniffi.isla_core.AppearanceConfig =
        profileResolve(config.profiles, key(orientationOf(context))).appearance ?: config.appearance

    fun current(context: Context, config: IslandConfig): Placement = placement(config, orientationOf(context))

    /** Guarda `placement` en el perfil de esa orientación; si no es válido, deja la configuración como estaba. */
    fun withPlacement(config: IslandConfig, orientation: Orientation, placement: Placement): IslandConfig = runCatching {
        val resolved = profileResolve(config.profiles, key(orientation))
        config.copy(profiles = profileUpsert(config.profiles, resolved.copy(placement = placement)))
    }.getOrDefault(config)
}
