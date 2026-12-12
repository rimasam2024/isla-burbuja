package com.islaburbuja.android

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Ajustes de Comidas y sesión; la sesión se cifra con una clave del Android Keystore. */
object ComidasStore {
    const val ACTION_CHANGED = "com.islaburbuja.android.COMIDAS_CHANGED"
    private const val PREFS = "comidas"
    private const val ALIAS = "isla_comidas_session"

    data class Settings(val url: String = "", val key: String = "", val appUrl: String = "") {
        val configured get() = url.startsWith("https://") && key.isNotBlank()
    }

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun settings(context: Context): Settings = prefs(context).let {
        Settings(it.getString("url", "").orEmpty(), it.getString("key", "").orEmpty(), it.getString("app_url", "").orEmpty())
    }

    fun saveSettings(context: Context, settings: Settings) {
        prefs(context).edit()
            .putString("url", settings.url).putString("key", settings.key).putString("app_url", settings.appUrl).apply()
    }

    private fun secretKey(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generator.generateKey()
    }

    fun session(context: Context): String? = runCatching {
        val raw = Base64.decode(prefs(context).getString("session", null) ?: return null, Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, raw.copyOfRange(0, 12)))
        cipher.doFinal(raw, 12, raw.size - 12).decodeToString()
    }.getOrNull()

    fun saveSession(context: Context, json: String?) {
        val editor = prefs(context).edit()
        if (json == null) {
            editor.remove("session")
        } else {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, secretKey())
            editor.putString("session", Base64.encodeToString(cipher.iv + cipher.doFinal(json.encodeToByteArray()), Base64.NO_WRAP))
        }
        editor.apply()
    }
}
