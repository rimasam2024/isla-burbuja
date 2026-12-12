package com.islaburbuja.android

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter

data class QrRecord(
    val id: Long,
    val text: String,
    val format: String,
    val timestampMs: Long,
)

object QrHistoryStore {
    private const val PREFERENCES_NAME = "qr_history"
    private const val RECORDS_KEY = "records"
    private const val MAX_RECORDS = 100

    @Synchronized
    fun load(context: Context): List<QrRecord> {
        val json = context.getSharedPreferences(PREFERENCES_NAME, Context.MODE_PRIVATE)
            .getString(RECORDS_KEY, null) ?: return emptyList()
        return runCatching {
            val array = JSONArray(json)
            (0 until array.length()).map { index ->
                val item = array.getJSONObject(index)
                QrRecord(
                    id = item.getLong("id"),
                    text = item.getString("text"),
                    format = item.getString("format"),
                    timestampMs = item.getLong("timestampMs"),
                )
            }.sortedByDescending { it.timestampMs }
        }.getOrElse { emptyList() }
    }

    @Synchronized
    fun add(context: Context, text: String, format: String, timestampMs: Long): List<QrRecord> {
        val records = load(context).toMutableList()
        val duplicateIndex = records.indexOfFirst { it.text == text }
        val record = if (duplicateIndex >= 0) {
            records.removeAt(duplicateIndex).copy(format = format, timestampMs = timestampMs)
        } else {
            QrRecord(
                id = (records.maxOfOrNull { it.id } ?: 0L) + 1L,
                text = text,
                format = format,
                timestampMs = timestampMs,
            )
        }
        records.add(0, record)
        val result = records.take(MAX_RECORDS)
        save(context, result)
        return result
    }

    @Synchronized
    fun remove(context: Context, id: Long): List<QrRecord> {
        val result = load(context).filterNot { it.id == id }
        save(context, result)
        return result
    }

    @Synchronized
    fun clear(context: Context): List<QrRecord> {
        save(context, emptyList())
        return emptyList()
    }

    private fun save(context: Context, records: List<QrRecord>) {
        val array = JSONArray()
        records.forEach { record ->
            array.put(
                JSONObject()
                    .put("id", record.id)
                    .put("text", record.text)
                    .put("format", record.format)
                    .put("timestampMs", record.timestampMs),
            )
        }
        context.getSharedPreferences(PREFERENCES_NAME, Context.MODE_PRIVATE)
            .edit()
            .putString(RECORDS_KEY, array.toString())
            .apply()
    }
}

object QrActions {
    fun isUrl(text: String): Boolean = runCatching {
        val uri = Uri.parse(text.trim())
        (uri.scheme.equals("http", ignoreCase = true) ||
            uri.scheme.equals("https", ignoreCase = true)) && !uri.host.isNullOrBlank()
    }.getOrDefault(false)

    fun open(context: Context, text: String): Boolean {
        if (!isUrl(text)) return false
        return runCatching {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(text.trim()))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
            true
        }.getOrDefault(false)
    }

    fun copy(context: Context, text: String) {
        runCatching {
            val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            clipboard.setPrimaryClip(ClipData.newPlainText("QR", text))
        }.onFailure { Log.w("QrActions", "No se pudo copiar el código", it) }
    }

    fun generate(text: String, sizePx: Int = 512): Bitmap? {
        if (text.isEmpty() || sizePx <= 0) return null
        return runCatching {
            val matrix = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, sizePx, sizePx)
            val pixels = IntArray(sizePx * sizePx) { index ->
                val x = index % sizePx
                val y = index / sizePx
                if (matrix.get(x, y)) Color.BLACK else Color.WHITE
            }
            Bitmap.createBitmap(pixels, sizePx, sizePx, Bitmap.Config.ARGB_8888)
        }.getOrNull()
    }
}
