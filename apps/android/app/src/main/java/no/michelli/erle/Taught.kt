package no.michelli.erle

import android.content.Context
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * What the writer taught the editor, which outlives the page and the app: their own words, what
 * they chose to leave alone ("Keep"), and what was changed in each note, so that each can be taken
 * back tomorrow (`spec/desk-lines.txt`: `words`, `left`, `changes`, `changed`). And which language
 * they said a note is in (`text-language:<name>`).
 *
 * All of it is in the app's own files, under `taught`: no other app reads them, and they are in no
 * backup. None of it is a setting, none of it is sent anywhere, and none of it is written to a log:
 * what was left alone and what was changed are words of a note.
 */
object Taught {
    private fun dir(c: Context) = File(c.filesDir, "taught")

    /**
     * A list the writer made, one entry a line, in the order it was made. An entry has at most
     * [letters] letters on one line, a [word] has no space in it, and the newest [most] are kept.
     */
    class Kept internal constructor(private val file: File, private val letters: Int, private val word: Boolean, private val most: Int) {
        fun all(): List<String> = synchronized(Taught) {
            try { file.readLines().filter { it.isNotEmpty() } } catch (e: Exception) { emptyList() }
        }

        private fun fits(entry: String) = entry.codePointCount(0, entry.length) in 1..letters && entry.trim() == entry &&
            entry.none { it.isISOControl() || it == '\u2028' || it == '\u2029' || (word && it.isWhitespace()) }

        private fun write(all: List<String>): Boolean = try {
            if (all.isEmpty()) file.delete() else { file.parentFile?.mkdirs(); Shelf.put(file, (all.joinToString("\n") + "\n").toByteArray()) }
            true
        } catch (e: Exception) { false }

        /** One more, unless it is there. The list as it is then, or null if it is no entry or could not be written. */
        fun add(entry: String): List<String>? = synchronized(Taught) {
            if (!fits(entry)) return null
            val all = all()
            if (entry in all) return all
            (all + entry).takeLast(most).takeIf(::write)
        }

        /** One less, if it is there. */
        fun drop(entry: String): List<String>? = synchronized(Taught) {
            val all = all()
            if (entry !in all) return all
            (all - entry).takeIf(::write)
        }
    }

    /** The writer's own words, their dictionary: one list for this person, whichever note is open. */
    fun words(c: Context) = Kept(File(dir(c), "words"), 40, true, 10_000)

    /** What was chosen to be left alone: one list for this person too. These are words of a note. */
    fun left(c: Context) = Kept(File(dir(c), "left"), 400, false, 2000)

    /** As many changes as are kept for one note: the newest. */
    private const val CHANGES = 200

    /** Where something of one note is, its changes or its language: a file named after the note without saying its name. */
    private fun file(c: Context, what: String, name: String) = File(File(dir(c), what), Shelf.filed(name) + ".json")

    /** One change, if it is one: where, what stood there, what stands there, and whether the writer did it. Nothing else is kept of it. */
    private fun change(told: Any?): JSONObject? {
        val one = (told as? JSONObject)?.takeIf { it.length() == 4 } ?: return null
        val start = one.opt("start").let { if (it is Int || it is Long) (it as Number).toLong() else return null }
        if (start < 0) return null
        return JSONObject().put("start", start).put("was", one.opt("was") as? String ?: return null)
            .put("now", one.opt("now") as? String ?: return null).put("own", one.opt("own") as? Boolean ?: return null)
    }

    /** What was changed in a note, as it was last handed over. None, if nothing was. */
    fun changes(c: Context, name: String): JSONArray = synchronized(this) {
        val told = try { JSONObject(file(c, "changes", name).readText()) } catch (e: Exception) { null }
        told?.takeIf { it.optString("name") == name }?.optJSONArray("changes") ?: JSONArray()
    }

    /** The changes in a note are these from here on. Not if one of them is no change. */
    fun changed(c: Context, name: String, all: Any?): Boolean = synchronized(this) {
        val list = all as? JSONArray ?: return false
        val each = (0 until list.length()).map { change(list.opt(it)) ?: return false }
        if (each.isEmpty()) { file(c, "changes", name).delete(); return true }
        try {
            val file = file(c, "changes", name)
            file.parentFile?.mkdirs()
            Shelf.put(file, JSONObject().put("name", name).put("changes", JSONArray(each.takeLast(CHANGES))).toString().toByteArray())
            true
        } catch (e: Exception) { false }
    }

    /** The language the writer said a note is in, "en" or "nb". Nothing, if the editor finds out. */
    fun language(c: Context, name: String): String? = synchronized(this) {
        val told = try { JSONObject(file(c, "languages", name).readText()) } catch (e: Exception) { null }
        told?.takeIf { it.optString("name") == name }?.optString("language")
    }

    /** The note is in this language from here on. "" is "find out", and then nothing is kept. */
    fun keepLanguage(c: Context, name: String, language: Any?): Boolean = synchronized(this) {
        val file = file(c, "languages", name)
        when (language) {
            "" -> { file.delete(); true }
            "en", "nb" -> try {
                file.parentFile?.mkdirs()
                Shelf.put(file, JSONObject().put("name", name).put("language", language).toString().toByteArray())
                true
            } catch (e: Exception) { false }
            else -> false
        }
    }

    /** What is kept of one note, and not of the writer. */
    private val OF_A_NOTE = listOf("changes", "languages")

    /** The note is gone, and its changes and its language with it. */
    fun forget(c: Context, name: String) { synchronized(this) { OF_A_NOTE.forEach { file(c, it, name).delete() } } }

    /** The notes are another folder's now: what was kept of each was of those that are gone. The writer's two lists are the person's, and stay. */
    fun forgetNotes(c: Context) { synchronized(this) { OF_A_NOTE.forEach { File(dir(c), it).listFiles()?.forEach { file -> file.delete() } } } }
}
