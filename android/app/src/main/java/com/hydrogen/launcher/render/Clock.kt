package com.hydrogen.launcher.render

import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Locale

internal class ClockReadout(val period: String, val hour: Int, val minute: Int)

internal fun readClock(now: Calendar): ClockReadout {
    val hour = now.get(Calendar.HOUR).let { if (it == 0) 12 else it }
    val period = if (now.get(Calendar.AM_PM) == Calendar.AM) "上午" else "下午"
    return ClockReadout(period, hour, now.get(Calendar.MINUTE))
}

internal fun formatClock(now: Calendar): String =
    readClock(now).let { "%s %d:%02d".format(it.period, it.hour, it.minute) }

internal fun formatDate(now: Calendar): String =
    SimpleDateFormat("M月d日 EEEE", Locale.CHINA).format(now.time)
