package com.islaburbuja.android

import android.content.Context
import android.content.Intent
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import kotlin.math.roundToInt

object SystemControls {
    @Volatile
    private var torchOn = false
    @Volatile
    private var rearCameraId: String? = null
    @Volatile
    private var registeredCameraManager: CameraManager? = null

    private val torchCallback = object : CameraManager.TorchCallback() {
        override fun onTorchModeChanged(cameraId: String, enabled: Boolean) {
            if (cameraId == rearCameraId) torchOn = enabled
        }

        override fun onTorchModeUnavailable(cameraId: String) {
            if (cameraId == rearCameraId) torchOn = false
        }
    }

    fun canWriteSettings(context: Context): Boolean = Settings.System.canWrite(context)

    fun openWriteSettingsScreen(context: Context) {
        val intent = Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS).apply {
            data = Uri.parse("package:${context.packageName}")
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
    }

    fun getBrightness(context: Context): Float {
        val value = Settings.System.getInt(
            context.contentResolver,
            Settings.System.SCREEN_BRIGHTNESS,
            128
        )
        return (value.coerceIn(0, 255) / 255f)
    }

    fun setBrightness(context: Context, value: Float): Boolean {
        if (!canWriteSettings(context)) return false
        val brightness = (value.coerceIn(0f, 1f) * 255f).roundToInt().coerceIn(1, 255)
        return try {
            Settings.System.putInt(
                context.contentResolver,
                Settings.System.SCREEN_BRIGHTNESS_MODE,
                Settings.System.SCREEN_BRIGHTNESS_MODE_MANUAL
            ) && Settings.System.putInt(
                context.contentResolver,
                Settings.System.SCREEN_BRIGHTNESS,
                brightness
            )
        } catch (_: SecurityException) {
            false
        }
    }

    fun getVolume(context: Context): Float {
        val audioManager = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val maximum = audioManager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        if (maximum <= 0) return 0f
        return (audioManager.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / maximum)
            .coerceIn(0f, 1f)
    }

    fun setVolume(context: Context, value: Float) {
        val audioManager = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val maximum = audioManager.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
        val volume = (value.coerceIn(0f, 1f) * maximum).roundToInt().coerceIn(0, maximum)
        audioManager.setStreamVolume(AudioManager.STREAM_MUSIC, volume, 0)
    }

    fun torchSupported(context: Context): Boolean = findRearCamera(context) != null

    fun torchMaxLevel(context: Context): Int {
        val cameraId = findRearCamera(context) ?: return 1
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return 1
        val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
        return try {
            manager.getCameraCharacteristics(cameraId)
                .get(CameraCharacteristics.FLASH_INFO_STRENGTH_MAXIMUM_LEVEL)
                ?.coerceAtLeast(1) ?: 1
        } catch (_: CameraAccessException) {
            1
        }
    }

    fun isTorchOn(): Boolean = torchOn

    fun setTorch(context: Context, on: Boolean, level: Float = 1f): Boolean {
        val cameraId = findRearCamera(context) ?: return false
        val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
        return try {
            if (!on) {
                manager.setTorchMode(cameraId, false)
            } else {
                val maximum = torchMaxLevel(context)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && maximum > 1) {
                    val strength = (level.coerceIn(0f, 1f) * maximum)
                        .roundToInt().coerceIn(1, maximum)
                    manager.turnOnTorchWithStrengthLevel(cameraId, strength)
                } else {
                    manager.setTorchMode(cameraId, true)
                }
            }
            true
        } catch (_: CameraAccessException) {
            false
        }
    }

    @Synchronized
    private fun findRearCamera(context: Context): String? {
        val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
        if (registeredCameraManager !== manager) {
            registeredCameraManager?.unregisterTorchCallback(torchCallback)
            rearCameraId = null
            torchOn = false
            registeredCameraManager = manager
            manager.registerTorchCallback(torchCallback, Handler(Looper.getMainLooper()))
        }
        rearCameraId?.let { return it }
        return try {
            manager.cameraIdList.firstOrNull { id ->
                val characteristics = manager.getCameraCharacteristics(id)
                characteristics.get(CameraCharacteristics.LENS_FACING) ==
                    CameraCharacteristics.LENS_FACING_BACK &&
                    characteristics.get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true
            }?.also { rearCameraId = it }
        } catch (_: CameraAccessException) {
            null
        }
    }
}
