package com.islaburbuja.android

/** Datos de la copia propia de una notificación de progreso que se publica como Live Update. */
data class LiveUpdateSpec(
    val notificationId: Int,
    val title: String,
    val text: String,
    val progress: Int,
    val max: Int,
)

/**
 * Decide si una notificación de progreso de otra app merece una copia y con qué datos.
 * Devuelve `null` si es de la propia app (evita bucles), si el máximo o el progreso no son válidos
 * o si no hay título (Android exige uno para promocionarla).
 */
fun liveUpdateSpec(
    key: String,
    sourcePackage: String,
    ownPackage: String,
    title: String,
    body: String,
    progress: Int,
    max: Int,
): LiveUpdateSpec? {
    if (sourcePackage == ownPackage || max <= 0 || progress < 0 || title.isBlank()) return null
    return LiveUpdateSpec(key.hashCode(), title, body, progress.coerceAtMost(max), max)
}

enum class LiveUpdateAction { PUBLISH, CANCEL }

/**
 * Qué hacer con la copia ante un progreso. Solo se publica con el interruptor activo, la promoción disponible
 * y un avance a medias; en cualquier otro caso se retira la copia (si no, una copia `ongoing` que el usuario
 * no puede deslizar se quedaría congelada).
 */
fun liveUpdateAction(enabled: Boolean, available: Boolean, progress: Int, max: Int): LiveUpdateAction =
    if (enabled && available && max > 0 && progress in 0 until max) LiveUpdateAction.PUBLISH else LiveUpdateAction.CANCEL
