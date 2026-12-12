package com.islaburbuja.android

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.ContactsContract
import java.text.Normalizer
import java.util.Locale

data class AppEntry(val label: String, val packageName: String)

data class ContactEntry(val id: Long, val name: String, val phone: String?)

object AppLauncherData {
    fun installedApps(context: Context): List<AppEntry> {
        val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
        val ownPackage = context.packageName
        return context.packageManager.queryIntentActivities(intent, 0)
            .asSequence()
            .mapNotNull { resolveInfo ->
                val activityInfo = resolveInfo.activityInfo ?: return@mapNotNull null
                if (activityInfo.packageName == ownPackage) return@mapNotNull null
                AppEntry(resolveInfo.loadLabel(context.packageManager).toString(), activityInfo.packageName)
            }
            .distinctBy(AppEntry::packageName)
            .sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it.label })
            .toList()
    }

    fun searchApps(apps: List<AppEntry>, query: String): List<AppEntry> {
        if (query.isBlank()) return apps
        val normalizedQuery = normalize(query.trim())
        val prefix = mutableListOf<AppEntry>()
        val substring = mutableListOf<AppEntry>()
        val subsequence = mutableListOf<AppEntry>()

        for (app in apps) {
            val label = normalize(app.label)
            when {
                label.startsWith(normalizedQuery) -> prefix += app
                label.contains(normalizedQuery) -> substring += app
                isSubsequence(normalizedQuery, label) -> subsequence += app
            }
        }
        return prefix + substring + subsequence
    }

    fun launchApp(context: Context, packageName: String): Boolean {
        val intent = context.packageManager.getLaunchIntentForPackage(packageName) ?: return false
        return try {
            context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            true
        } catch (_: android.content.ActivityNotFoundException) {
            false
        }
    }

    fun hasContactsPermission(context: Context): Boolean =
        context.checkSelfPermission(Manifest.permission.READ_CONTACTS) == PackageManager.PERMISSION_GRANTED

    fun starredContacts(context: Context): List<ContactEntry> {
        if (!hasContactsPermission(context)) return emptyList()

        val contacts = mutableListOf<ContactEntry>()
        val resolver = context.contentResolver
        val projection = arrayOf(ContactsContract.Contacts._ID, ContactsContract.Contacts.DISPLAY_NAME)
        val cursor = resolver.query(
            ContactsContract.Contacts.CONTENT_URI,
            projection,
            "${ContactsContract.Contacts.STARRED} = ?",
            arrayOf("1"),
            "${ContactsContract.Contacts.DISPLAY_NAME} COLLATE NOCASE ASC",
        ) ?: return emptyList()

        cursor.use { contactCursor ->
            val idColumn = contactCursor.getColumnIndexOrThrow(ContactsContract.Contacts._ID)
            val nameColumn = contactCursor.getColumnIndexOrThrow(ContactsContract.Contacts.DISPLAY_NAME)
            while (contactCursor.moveToNext()) {
                val id = contactCursor.getLong(idColumn)
                contacts += ContactEntry(
                    id = id,
                    name = contactCursor.getString(nameColumn).orEmpty(),
                    phone = firstPhone(resolver, id),
                )
            }
        }
        return contacts
    }

    fun dial(context: Context, phone: String) {
        val intent = Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", phone, null))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }

    fun message(context: Context, phone: String) {
        val intent = Intent(Intent.ACTION_SENDTO, Uri.fromParts("sms", phone, null))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }

    private fun firstPhone(contextResolver: android.content.ContentResolver, contactId: Long): String? {
        val cursor = contextResolver.query(
            ContactsContract.CommonDataKinds.Phone.CONTENT_URI,
            arrayOf(ContactsContract.CommonDataKinds.Phone.NUMBER),
            "${ContactsContract.CommonDataKinds.Phone.CONTACT_ID} = ?",
            arrayOf(contactId.toString()),
            null,
        ) ?: return null

        return cursor.use { phoneCursor ->
            val numberColumn = phoneCursor.getColumnIndexOrThrow(ContactsContract.CommonDataKinds.Phone.NUMBER)
            if (phoneCursor.moveToFirst()) phoneCursor.getString(numberColumn) else null
        }
    }

    private fun normalize(value: String): String = Normalizer
        .normalize(value.lowercase(Locale.ROOT), Normalizer.Form.NFD)
        .replace(Regex("\\p{M}+"), "")

    private fun isSubsequence(query: String, value: String): Boolean {
        var queryIndex = 0
        for (character in value) {
            if (queryIndex < query.length && character == query[queryIndex]) queryIndex++
        }
        return queryIndex == query.length
    }
}
