package com.islaburbuja.android

import android.content.Context
import android.os.VibrationEffect
import android.os.Vibrator
import uniffi.isla_core.HapticIntensity
import uniffi.isla_core.HapticsConfig

/** Momento de la interacción que puede vibrar; cada uno depende de su propio interruptor. */
enum class HapticMoment { OPEN, CLOSE, GESTURE, IN_APP }

/** Hápticos granulares (esquema de la Fase 2b): intensidad No, Suave, Media o Fuerte e interruptores por momento. */
object Haptics {
    fun play(context: Context, config: HapticsConfig, moment: HapticMoment) {
        val enabled = when (moment) {
            HapticMoment.OPEN, HapticMoment.CLOSE -> config.openClose
            HapticMoment.GESTURE -> config.gestures
            HapticMoment.IN_APP -> config.inApp
        }
        if (!enabled) return
        val effect = when (config.intensity) {
            HapticIntensity.NONE -> return
            HapticIntensity.LIGHT -> VibrationEffect.EFFECT_TICK
            HapticIntensity.MEDIUM -> VibrationEffect.EFFECT_CLICK
            HapticIntensity.STRONG -> VibrationEffect.EFFECT_HEAVY_CLICK
        }
        // Cerrar es un toque más suave que abrir.
        val chosen = if (moment == HapticMoment.CLOSE && effect == VibrationEffect.EFFECT_HEAVY_CLICK) VibrationEffect.EFFECT_CLICK else effect
        val vibrator = context.getSystemService(Vibrator::class.java) ?: return
        if (!vibrator.hasVibrator()) return
        runCatching { vibrator.vibrate(VibrationEffect.createPredefined(chosen)) }
    }
}
