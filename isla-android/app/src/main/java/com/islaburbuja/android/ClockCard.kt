package com.islaburbuja.android

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.isla_core.PinnedConfig
import java.time.LocalDate
import java.time.format.TextStyle
import java.util.Locale

/** Alto mínimo de la tarjeta de hora cuando lleva el calendario del mes. */
const val CALENDAR_CARD_HEIGHT_DP = 196f

/** Hora y fecha, con el calendario del mes al lado si está activado. */
@Composable
fun ClockCard(pinned: PinnedConfig) {
    val (time, date) = rememberClock()
    Row(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.Center) {
            if (pinned.clock || !pinned.calendar) Text(time, maxLines = 1, style = MaterialTheme.typography.headlineSmall)
            Text(date, maxLines = if (pinned.calendar) 3 else 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (pinned.calendar) MonthGrid(LocalDate.now())
    }
}

/** Mes de `today` en filas de lunes a domingo; el día de hoy va resaltado. */
@Composable
fun MonthGrid(today: LocalDate) {
    val first = today.withDayOfMonth(1)
    val offset = first.dayOfWeek.value - 1
    val days = today.lengthOfMonth()
    val weeks = (offset + days + 6) / 7
    val month = first.month.getDisplayName(TextStyle.FULL, Locale.getDefault()).replaceFirstChar { it.uppercase() }
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Text("$month ${today.year}", style = MaterialTheme.typography.labelMedium, modifier = Modifier.padding(bottom = 2.dp))
        Row {
            (1..7).forEach { d ->
                val letter = java.time.DayOfWeek.of(d).getDisplayName(TextStyle.NARROW, Locale.getDefault()).uppercase()
                Cell(letter, header = true, today = false)
            }
        }
        repeat(weeks) { w ->
            Row {
                repeat(7) { c ->
                    val day = w * 7 + c - offset + 1
                    Cell(if (day in 1..days) day.toString() else "", header = false, today = day == today.dayOfMonth)
                }
            }
        }
    }
}

@Composable
private fun Cell(text: String, header: Boolean, today: Boolean) {
    Box(
        Modifier.size(width = 26.dp, height = 20.dp).padding(1.dp)
            .background(if (today) MaterialTheme.colorScheme.primary else androidx.compose.ui.graphics.Color.Transparent, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text, fontSize = 11.sp, maxLines = 1, softWrap = false, textAlign = TextAlign.Center,
            color = if (today) MaterialTheme.colorScheme.onPrimary else if (header) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.onSurface,
        )
    }
}
