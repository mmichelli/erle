package no.michelli.erle

import android.content.Context
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener

/**
 * The desk, on a phone. The page in Blood (`apps/blood/web`) asks in lines, and this answers them
 * as `spec/desk-lines.txt` says, from what the app has already: the shelf for a note and every
 * change to it, the helper for the checking, the recorder for what is said, the laptop for the AI
 * editor, and the phone's settings for what is kept. `LinesTest` holds it to that file.
 *
 * A note's text here is the note without its properties, which no page on the phone shows. The
 * empty lines at the end are the page's own while it is open: the shelf keeps a note's ending as
 * the note has it, and the answer to what was typed has to read as the page does, or the page
 * would take the keys away again.
 *
 * The list of notes, finding and a new note are the app's own screen and are not answered here,
 * and the phone has no way back a version.
 *
 * What is said is listened to by [mic], kept by the shelf, and written down by whoever can: the
 * laptop when it is in reach and can hear, else the phone's own speech, and else it waits. The
 * page is told which in a line of its own, `{"heard": "laptop"}` or `"phone"`, before the answer
 * that has the note: the answer is as `spec/desk-lines.txt` has it.
 *
 * [say] is told each answer, on whatever thread it was found on.
 */
class Lines(c: Context, checker: ((JSONObject, String) -> String?)? = null, private val mic: Listens = Microphone, private val say: (String) -> Unit) {
    private val c = c.applicationContext
    private val checker = checker ?: { line, spelled -> Helper.answer(this.c, line, spelled) }

    /** The checker is asked one thing at a time. The editor can take minutes, and nothing waits for it. */
    private val checks = Executors.newSingleThreadExecutor()
    private val editors = Executors.newCachedThreadPool()
    private val clock = Executors.newSingleThreadScheduledExecutor()

    /** The words the page says are the writer's own, beside those the laptop's note has. */
    @Volatile private var names = ""

    /** The page is in front. While it is not, the laptop is not asked every second how the note reads. */
    @Volatile var shown = true

    /** The empty lines at the end of each page, as the page last had them. */
    private val ends = ConcurrentHashMap<String, String>()

    /** One line from the page. */
    fun ask(line: String) {
        val q = try { JSONObject(line) } catch (e: Exception) { return }
        val id = q.opt("id")
        val tell = { a: JSONObject -> say((if (id != null) a.put("id", id) else a).toString()) }
        try {
            when {
                CHECKING.any(q::has) -> checks.execute { tell(check(q)) }
                q.has("kept") -> tell(JSONObject().put("value", kept(q.optString("kept"))))
                q.has("keep") -> tell(keep(q.optString("keep"), q.opt("value")))
                q.has("words") -> tell(listed("words", Taught.words(c), q.opt("words")))
                q.has("left") -> tell(listed("left", Taught.left(c), q.opt("left")))
                q.has("changed") -> tell(changed(q.optString("changed"), q.opt("changes")))
                q.has("changes") -> tell(if (named(q.optString("changes"))) JSONObject().put("changes", Taught.changes(c, q.optString("changes"))) else badName())
                q.has("write") -> write(q, tell)
                q.has("read") -> read(q.optString("read"), tell)
                q.has("ask") -> editors.execute { tell(editor(q)) }
                q.has("hear") -> hear(q, tell)
                NOT_HERE.any(q::has) -> tell(no("not on the phone", "That is not on the phone’s page yet"))
                else -> tell(JSONObject())
            }
        } catch (e: Exception) {
            tell(no("failed", "Something went wrong on this phone"))
        }
    }

    /** The page is closed. What it was told stays on the shelf, and what was said until now is kept there too. */
    /** The note the page is for, and whether the page was told that the laptop no longer has it. */
    @Volatile private var open: String? = null
    private var deleted = false

    /**
     * The laptop no longer has the open note: the page is told in a line that answers nothing,
     * `{"note": "gone"}`, once. What is typed still comes here and is kept ([Shelf.keeps]).
     */
    @Synchronized fun look() {
        val name = open ?: return
        val now = Shelf.gone == name
        if (now && !deleted) say(JSONObject().put("note", "gone").toString())
        deleted = now
    }

    fun close() {
        if (Shelf.keeps == open) Shelf.keeps = null
        level?.cancel(false)
        hearing?.let { if (mic.hears(it)) mic.stop(c) }
        checks.shutdown(); editors.shutdown(); clock.shutdown()
    }

    private fun no(code: String, why: String) = JSONObject().put("error", code).put("say", why)

    // ── checking ────────────────────────────────────────────────────────────

    private fun check(q: JSONObject): JSONObject {
        if (q.has("names")) { names = q.optString("names"); return JSONObject() }
        val line = JSONObject(q.toString()).apply { remove("id") }
        val mine = names.trim()
        val spelled = Shelf.spelled(c).let { if (mine.isEmpty()) it else if (it.isBlank()) mine else it.trimEnd('\n') + "\n" + mine }
        val answer = checker(line, spelled) ?: return no("checker", "The checker stopped")
        return try { JSONObject(answer) } catch (e: Exception) { no("checker", "The checker stopped") }
    }

    // ── what is kept ────────────────────────────────────────────────────────

    private fun settings() = c.getSharedPreferences("page", Context.MODE_PRIVATE)

    private fun kept(key: String): Any =
        if (key.startsWith(LANGUAGE_OF)) Taught.language(c, key.removePrefix(LANGUAGE_OF)) ?: JSONObject.NULL
        else settings().getString(key, null)?.let { try { JSONTokener(it).nextValue() } catch (e: Exception) { null } } ?: JSONObject.NULL

    /** A number, yes or no, or a short word: never a note's words. */
    private fun keep(key: String, value: Any?): JSONObject {
        // Under a note's name, so it is beside the changes in the note and not among the settings.
        if (key.startsWith(LANGUAGE_OF)) {
            val name = key.removePrefix(LANGUAGE_OF)
            return if (named(name) && Taught.keepLanguage(c, name, value)) JSONObject() else no("not kept", "That can’t be kept")
        }
        val small = when (value) {
            null, JSONObject.NULL -> null
            is Number, is Boolean -> value.toString()
            is String -> if (value.length > 40 || '\n' in value) return no("not kept", "That is too long to keep") else JSONObject.quote(value)
            else -> return no("not kept", "That can’t be kept")
        }
        settings().edit().apply { if (small == null) remove(key) else putString(key, small) }.apply()
        return JSONObject()
    }

    // ── what the writer taught ──────────────────────────────────────────────

    private fun badName() = no("name", "That can’t be a note’s name")

    /** One of the writer's lists, asked for, or with one entry more or less. Answered at once, and nobody is asked. */
    private fun listed(key: String, list: Taught.Kept, how: Any?): JSONObject {
        val add = (how as? JSONObject)?.opt("add") as? String
        val drop = (how as? JSONObject)?.opt("drop") as? String
        val all = if (add != null) list.add(add) else if (drop != null) list.drop(drop) else list.all()
        return if (all == null) no("not kept", "That can’t be kept") else JSONObject().put(key, JSONArray(all))
    }

    /** The changes in a note, handed whole. */
    private fun changed(name: String, all: Any?) = when {
        !named(name) -> badName()
        Taught.changed(c, name, all) -> JSONObject()
        else -> no("not kept", "That can’t be kept")
    }

    // ── the note ────────────────────────────────────────────────────────────

    private fun named(name: String) = name.isNotEmpty() && Sheet.named(name) == name

    /** The note as the page has it: what is on the page, and the empty lines at its end. */
    private fun shown(sheet: Sheet) = sheet.page + (ends[sheet.name] ?: sheet.now.substring(sheet.head.length + sheet.page.length))

    private fun told(sheet: Sheet) = JSONObject().put("text", shown(sheet)).put("stamp", Shelf.stamp(sheet.name) ?: JSONObject.NULL)

    /**
     * What waits is sent first, and then the note is as it stands on the laptop. With the laptop
     * out of reach it is the note as this phone has it, if it ever read it. [already] is for what
     * was handed over a second time: the same answer, and it says so.
     */
    private fun read(name: String, tell: (JSONObject) -> Unit, already: Boolean = false) {
        if (!named(name)) return tell(badName())
        val answer = { failed: Laptop.Reply.Failed? ->
            val sheet = Shelf.sheet(c, name)
            tell(when {
                sheet != null && (failed == null || !failed.reached || sheet.waiting) -> told(sheet).apply {
                    if (!already) put("name", name)
                    if (sheet.waiting) put("later", true)
                    if (already) put("already", true)
                }
                failed == null -> no("not there", "It’s no longer there")
                !failed.reached -> JSONObject().put("away", true)
                else -> no(failed.error.ifEmpty { "refused" }, failed.why)
            // A note that is gone takes what was changed in it along.
            }.also { if (it.optString("error") == "not there") Taught.forget(c, name) })
        }
        if (shown) {
            open = name
            Shelf.keeps = name
            Shelf.readNow(c, name) { failed -> answer(failed); look() }
        } else answer(Laptop.Reply.Failed("", reached = false, sent = false))
    }

    /**
     * The page read `was` and reads `now`. The shelf does that change to the note as it has it and
     * writes it down, and the answer is how the note reads here. Nobody is asked: the next `read`
     * sends it, and Android does if the page is gone by then.
     */
    private fun write(q: JSONObject, tell: (JSONObject) -> Unit) {
        val name = q.optString("write")
        val once = q.optString("once")
        if (!ONCE.matches(once)) return tell(no("once", "That has no name of its own, so it can’t be kept"))
        if (!named(name)) return tell(no("name", "That can’t be a note’s name"))
        val was = q.optString("was")
        val now = q.optString("now")
        val sheet = synchronized(this) {
            if (once in taken()) null else {
                Shelf.begin(c, name, was)
                Shelf.typed(c, name, was, now)
                Shelf.settle(c)
                take(once)
                ends[name] = now.substring(now.trimEnd('\n').length)
                Shelf.sheet(c, name)
            }
        } ?: return read(name, tell, already = true)
        tell(told(sheet))
    }

    /** The names of what was handed over, on the disk: the newest last. One handed over twice is taken once. */
    private var took: LinkedHashSet<String>? = null
    private fun file() = File(c.filesDir, "once.txt")
    private fun taken() = took ?: LinkedHashSet(try { file().readLines() } catch (e: Exception) { emptyList() }).also { took = it }

    private fun take(once: String) {
        val all = taken()
        all += once
        while (all.size > REMEMBERED) all.remove(all.first())
        Shelf.put(file(), all.joinToString("\n").toByteArray())
    }

    // ── the AI editor ───────────────────────────────────────────────────────

    private fun none(code: String, why: String) = JSONObject().put("none", code).put("say", why)

    private fun editor(q: JSONObject): JSONObject {
        if (!Config.ready(c)) return none("away", Desk.ALONE)
        val body = JSONObject().put("text", q.optString("ask")).put("marks", q.optJSONArray("marks") ?: JSONArray()).put("note", q.optString("note"))
        return when (val reply = Laptop.ask(Config.host(c), "/ask", Config.key(c), body.toString().toByteArray(), "application/json", READS)) {
            is Laptop.Reply.Failed -> none(if (reply.reached) reply.error.ifEmpty { "refused" } else "away", reply.why)
            is Laptop.Reply.Body -> try {
                val all = JSONObject(reply.text).getJSONArray("suggestions")
                for (i in 0 until all.length()) all.getJSONObject(i).let { if (!it.has("to")) it.put("to", JSONObject.NULL) }
                JSONObject().put("suggestions", all)
            } catch (e: Exception) { none("no answer", "The editor didn’t answer") }
        }
    }

    // ── what is said ────────────────────────────────────────────────────────

    /** The note that is listened for, and the clock that says how loud it is. */
    @Volatile private var hearing: String? = null
    private var level: ScheduledFuture<*>? = null

    /**
     * [mic] does the listening, and the shelf keeps what was said until it is in the note.
     * `stop` is answered when that is put away and the shelf has tried to send it: with the note,
     * or with `later` while what was said still waits to be heard.
     */
    private fun hear(q: JSONObject, tell: (JSONObject) -> Unit) {
        when (q.optString("hear")) {
            "start" -> {
                val name = q.optString("name")
                if (hearing != null || !mic.idle) return tell(no("listening", "Erle is listening already"))
                if (!named(name)) return tell(no("name", "That can’t be a note’s name"))
                mic.cannot(c)?.let { (code, why) -> return tell(no(code, why)) }
                hearing = name
                mic.start(c, name, q.optString("near"))
                tell(JSONObject().put("level", 0))
                level?.cancel(false)
                level = clock.scheduleAtFixedRate({
                    if (mic.hears(name)) tell(JSONObject().put("level", mic.level.toDouble().coerceIn(0.0, 1.0)))
                }, 100, 100, TimeUnit.MILLISECONDS)
            }
            "stop" -> {
                val name = hearing ?: return tell(no("not listening", "Erle isn’t listening"))
                level?.cancel(false)
                stop(name, tell, 0)
            }
            else -> tell(JSONObject())
        }
    }

    /** The microphone may not be open yet when the page asks it to stop: Android opens it a moment after it is asked to. */
    private fun stop(name: String, tell: (JSONObject) -> Unit, waited: Int) {
        if (!mic.hears(name) && !mic.idle && waited < OPENS) {
            clock.schedule({ stop(name, tell, waited + 1) }, 100, TimeUnit.MILLISECONDS)
            return
        }
        if (mic.hears(name)) mic.stop(c)
        put(name, tell, 0)
    }

    /** Waits for what was said to be put away, and then for the shelf to send it, or to hear it here. */
    private fun put(name: String, tell: (JSONObject) -> Unit, waited: Int) {
        if (!mic.idle && waited < PATIENCE) {
            clock.schedule({ put(name, tell, waited + 1) }, 100, TimeUnit.MILLISECONDS)
            return
        }
        hearing = null
        Shelf.readNow(c, name) {
            val sheet = Shelf.sheet(c, name)
            val who = Shelf.heardBy(name)
            if (sheet == null || Shelf.unheard(c, name) > 0) return@readNow tell(JSONObject().put("later", true))
            // Who wrote it down, in a line that answers nothing: the page says it quietly.
            if (who != null) say(JSONObject().put("heard", who).toString())
            tell(told(sheet))
        }
    }

    private companion object {
        val CHECKING = listOf("check", "turn", "others", "learnt", "names")
        /** The setting that is one note's: which language it is in. */
        const val LANGUAGE_OF = "text-language:"
        val NOT_HERE = listOf("notes", "find", "new", "back")
        val ONCE = Regex("[A-Za-z0-9-]{8,64}")
        const val REMEMBERED = 500
        const val READS = 180_000
        /** Tenths of a second to wait for the recorder. */
        const val PATIENCE = 2200
        /** And for the microphone to open. */
        const val OPENS = 30
    }
}
