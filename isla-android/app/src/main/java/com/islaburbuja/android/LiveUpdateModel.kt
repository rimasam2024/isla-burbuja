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
