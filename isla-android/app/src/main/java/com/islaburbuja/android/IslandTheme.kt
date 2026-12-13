package com.islaburbuja.android

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import uniffi.isla_core.ColorSource
import uniffi.isla_core.ThemeMode
import uniffi.isla_core.colorRoles

private fun UInt.asComposeColor() = Color(toInt())

@Composable
fun IslandTheme(config: uniffi.isla_core.IslandConfig, content: @Composable () -> Unit) {
    val dark = when (config.theme.mode) {
        ThemeMode.DARK -> true
        ThemeMode.LIGHT -> false
        ThemeMode.SYSTEM -> androidx.compose.foundation.isSystemInDarkTheme()
    }
    val context = LocalContext.current
    val scheme = if (config.theme.colorSource == ColorSource.SYSTEM && android.os.Build.VERSION.SDK_INT >= 31) {
        if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else {
        val c = colorRoles(config.theme.customSeedArgb, dark, config.theme.variant, config.theme.contrast)
        val values = mapOf(
            "primary" to c.primary.asComposeColor(), "onPrimary" to c.onPrimary.asComposeColor(),
            "primaryContainer" to c.primaryContainer.asComposeColor(), "onPrimaryContainer" to c.onPrimaryContainer.asComposeColor(),
            "secondary" to c.secondary.asComposeColor(), "onSecondary" to c.onSecondary.asComposeColor(),
            "secondaryContainer" to c.secondaryContainer.asComposeColor(), "onSecondaryContainer" to c.onSecondaryContainer.asComposeColor(),
            "tertiary" to c.tertiary.asComposeColor(), "onTertiary" to c.onTertiary.asComposeColor(),
            "tertiaryContainer" to c.tertiaryContainer.asComposeColor(), "onTertiaryContainer" to c.onTertiaryContainer.asComposeColor(),
            "error" to c.error.asComposeColor(), "onError" to c.onError.asComposeColor(),
            "errorContainer" to c.errorContainer.asComposeColor(), "onErrorContainer" to c.onErrorContainer.asComposeColor(),
            "surface" to c.surface.asComposeColor(), "onSurface" to c.onSurface.asComposeColor(),
            "surfaceVariant" to c.surfaceContainerHigh.asComposeColor(), "onSurfaceVariant" to c.onSurfaceVariant.asComposeColor(),
            "outline" to c.outline.asComposeColor(), "outlineVariant" to c.outlineVariant.asComposeColor(),
            "inverseSurface" to c.inverseSurface.asComposeColor(), "inverseOnSurface" to c.inverseOnSurface.asComposeColor(),
            "inversePrimary" to c.inversePrimary.asComposeColor(), "scrim" to c.scrim.asComposeColor(),
        )
        if (dark) darkColorScheme(
            primary = values.getValue("primary"), onPrimary = values.getValue("onPrimary"),
            primaryContainer = values.getValue("primaryContainer"), onPrimaryContainer = values.getValue("onPrimaryContainer"),
            secondary = values.getValue("secondary"), onSecondary = values.getValue("onSecondary"),
            secondaryContainer = values.getValue("secondaryContainer"), onSecondaryContainer = values.getValue("onSecondaryContainer"),
            tertiary = values.getValue("tertiary"), onTertiary = values.getValue("onTertiary"),
            tertiaryContainer = values.getValue("tertiaryContainer"), onTertiaryContainer = values.getValue("onTertiaryContainer"),
            error = values.getValue("error"), onError = values.getValue("onError"),
            errorContainer = values.getValue("errorContainer"), onErrorContainer = values.getValue("onErrorContainer"),
            surface = values.getValue("surface"), onSurface = values.getValue("onSurface"),
            surfaceVariant = values.getValue("surfaceVariant"), onSurfaceVariant = values.getValue("onSurfaceVariant"),
            outline = values.getValue("outline"), outlineVariant = values.getValue("outlineVariant"),
            inverseSurface = values.getValue("inverseSurface"), inverseOnSurface = values.getValue("inverseOnSurface"),
            inversePrimary = values.getValue("inversePrimary"), scrim = values.getValue("scrim"),
        ) else lightColorScheme(
            primary = values.getValue("primary"), onPrimary = values.getValue("onPrimary"),
            primaryContainer = values.getValue("primaryContainer"), onPrimaryContainer = values.getValue("onPrimaryContainer"),
            secondary = values.getValue("secondary"), onSecondary = values.getValue("onSecondary"),
            secondaryContainer = values.getValue("secondaryContainer"), onSecondaryContainer = values.getValue("onSecondaryContainer"),
            tertiary = values.getValue("tertiary"), onTertiary = values.getValue("onTertiary"),
            tertiaryContainer = values.getValue("tertiaryContainer"), onTertiaryContainer = values.getValue("onTertiaryContainer"),
            error = values.getValue("error"), onError = values.getValue("onError"),
            errorContainer = values.getValue("errorContainer"), onErrorContainer = values.getValue("onErrorContainer"),
            surface = values.getValue("surface"), onSurface = values.getValue("onSurface"),
            surfaceVariant = values.getValue("surfaceVariant"), onSurfaceVariant = values.getValue("onSurfaceVariant"),
            outline = values.getValue("outline"), outlineVariant = values.getValue("outlineVariant"),
            inverseSurface = values.getValue("inverseSurface"), inverseOnSurface = values.getValue("inverseOnSurface"),
            inversePrimary = values.getValue("inversePrimary"), scrim = values.getValue("scrim"),
        )
    }
    val look = IslandLook(Profiles.appearance(context, config), config.animation, dark)
    androidx.compose.runtime.CompositionLocalProvider(LocalIslandLook provides look) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
