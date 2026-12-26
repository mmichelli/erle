package no.michelli.erle

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/** What the list says about documents: when, and where. Nothing here knows about Android. */
object Drawer {
    private fun said(day: LocalDate, how: String) = day.format(DateTimeFormatter.ofPattern(how, Locale.ENGLISH))
    fun day(at: Long, zone: ZoneId = ZoneId.systemDefault()): LocalDate = Instant.ofEpochMilli(at).atZone(zone).toLocalDate()

    /** When, as somebody would say it: the longer ago, the less exactly. */
    fun whenever(day: LocalDate, today: LocalDate): String {
        val ago = ChronoUnit.DAYS.between(day, today)
        return when {
            ago <= 0 -> "Today"
            ago == 1L -> "Yesterday"
            ago < 7 -> said(day, "EEEE")
            ago < 31 -> said(day, "d MMM")
            ago < 365 -> said(day, "MMMM")
            else -> said(day, "yyyy")
        }
    }

    /** The month and the year, for whoever is going far. */
    fun month(day: LocalDate) = said(day, "MMMM yyyy")

    /** The documents in a folder, and in the folders in it. */
    fun inside(all: List<Shelf.Entry>, folder: String) = if (folder.isEmpty()) all else all.filter { it.name.startsWith("$folder/") }

    /** The folders right in this one. [all] is newest first, and so are they: by the newest in each. */
    fun folders(all: List<Shelf.Entry>, folder: String): List<String> {
        val from = if (folder.isEmpty()) 0 else folder.length + 1
        return inside(all, folder).asSequence().mapNotNull { doc -> doc.name.indexOf('/', from).takeIf { it > 0 }?.let { doc.name.substring(from, it) } }.distinct().toList()
    }

    /** Where a document is, as seen from [folder]. */
    fun where(name: String, folder: String) = Sheet.within(name).removePrefix(folder).trim('/').replace("/", " · ")

    /** What was typed, as a new document's name. It goes where the writer is, or to the top after a stroke. */
    fun placed(typed: String, folder: String): String {
        val name = Sheet.named(typed)
        return if (name.isEmpty() || folder.isEmpty() || typed.trim().startsWith("/")) name else "$folder/$name"
    }
}
