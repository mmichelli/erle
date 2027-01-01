package no.michelli.erle

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.AtomicFile
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.net.URLEncoder
import java.security.MessageDigest
import java.time.LocalDate
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * The documents on this phone: what each reads, what was written or said here and is not on the
 * laptop yet, and the sending of it.
 *
 * The laptop has the documents. This is what is needed to read and write in them while it is out
 * of reach. Everything is on the phone's disk before it is sent, and is taken away only when the
 * laptop has answered.
 */
object Shelf {
    /** One document in the list, and when it last changed, in milliseconds since 1970. */
    data class Entry(val name: String, val changed: Long)

    private val line = Executors.newSingleThreadExecutor()
    private val ui = Handler(Looper.getMainLooper())
    private val sheets = HashMap<String, Sheet>()

    /** Told, on the main thread, that a document reads otherwise, or the list does, or sending went otherwise. */
    val told = mutableSetOf<() -> Unit>()

    /** Why the laptop did not take the last thing asked, or null when it did. */
    @Volatile var trouble: String? = null
        private set

    /** The service has no folder of notes, so there are no documents. */
    @Volatile var bare = false
        private set

    fun tell() = ui.post { told.toList().forEach { it() } }

    // ── on the disk ─────────────────────────────────────────────────────────

    private fun dir(c: Context, name: String) = File(c.filesDir, name).apply { mkdirs() }

    private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
    private fun sum(words: String) = MessageDigest.getInstance("SHA-256").digest(words.toByteArray())

    /** The name of a document, as a name for a file on the phone. */
    fun filed(name: String) = hex(sum(name).copyOf(16))

    private fun file(c: Context, name: String) = File(dir(c, "notes"), filed(name) + ".json")

    /** Written whole or not at all. */
    fun put(file: File, bytes: ByteArray) {
        val whole = AtomicFile(file)
        val out = whole.startWrite()
        try { out.write(bytes); whole.finishWrite(out) } catch (e: Exception) { whole.failWrite(out); throw e }
    }

    private fun json(file: File): JSONObject? =
        try { JSONObject(AtomicFile(file).readFully().decodeToString()) } catch (e: Exception) { null }

    /** The document as this phone has it, or null if it has never been read. */
    @Synchronized fun sheet(c: Context, name: String): Sheet? = sheets[name] ?: json(file(c, name))?.let { told ->
        fun text(key: String) = if (told.has(key)) told.getString(key) else null
        Sheet(name, text("base") ?: "", text("now") ?: "", text("sent"), text("once"), told.optBoolean("windows"), told.optBoolean("edited"), told.optBoolean("sentEdited")).also { sheets[name] = it }
    }

    @Synchronized private fun keep(c: Context, sheet: Sheet) {
        val names = waiting(c)
        if (sheets.put(sheet.name, sheet) == sheet) return
        if (sheet.waiting) names.add(sheet.name) else names.remove(sheet.name)
        // Written at once, but not while the writer waits: a long note takes a moment at every key.
        if (!unwritten.add(sheet.name)) return
        disk.schedule({ write(c, sheet.name) }, 200, TimeUnit.MILLISECONDS)
    }

    private fun write(c: Context, name: String) {
        write(c, synchronized(this) { if (!unwritten.remove(name)) return; sheets.getValue(name) })
    }

    private val disk = Executors.newSingleThreadScheduledExecutor()
    private val unwritten = HashSet<String>()

    /** Everything typed is on the disk when this returns. */
    fun settle(c: Context) { disk.submit { synchronized(this) { unwritten.toList() }.forEach { write(c, it) } }.get() }

    private fun write(c: Context, sheet: Sheet) {
        put(file(c, sheet.name), JSONObject().put("name", sheet.name).put("base", sheet.base).put("now", sheet.now)
            .put("sent", sheet.sent).put("once", sheet.once).put("windows", sheet.windows)
            .put("edited", sheet.edited).put("sentEdited", sheet.sentEdited).toString().toByteArray())
    }

    /**
     * The page read [was] and now reads [text]. What came from the laptop may be here already
     * and not on the page yet; typing does not take it away again. [accepted] says that what is new
     * is a suggestion of the editor's.
     */
    @Synchronized fun typed(c: Context, name: String, was: String, text: String, accepted: Boolean = false) {
        val sheet = sheet(c, name) ?: Sheet(name, "", "")
        val shown = sheet.page
        val now = if (was.trimEnd('\n') == shown) text else Sheet.both(was.trimEnd('\n'), text.trimEnd('\n'), shown)
        keep(c, if (accepted) sheet.accepted(now) else sheet.typed(now))
    }

    private var names: MutableSet<String>? = null

    /** The documents with something in them that is not on the laptop. Looked for on the disk once. */
    @Synchronized private fun waiting(c: Context): MutableSet<String> = names ?: dir(c, "notes").listFiles { f -> f.name.endsWith(".json") }.orEmpty()
        .mapNotNull { json(it) }.filter { it.has("sent") || it.optString("now") != it.optString("base") }
        .mapTo(LinkedHashSet()) { it.getString("name") }.also { names = it }

    @Synchronized private fun waits(c: Context) = waiting(c).toList()

    // ── what was said ───────────────────────────────────────────────────────

    private var held: Held? = null

    @Synchronized private fun held(c: Context) = held?.takeIf { it.dir == File(c.filesDir, "said") } ?: Held(dir(c, "said"), { sheet(c, it)?.page ?: "" }, { name, was, now ->
        typed(c, name, was, now)
        settle(c)
    }, ::put, SystemClock::elapsedRealtime).also { held = it }

    private fun voices(c: Context) = held(c).all()

    /** The phone's own speech: whether it can turn what is said into words, and the words of one recording, or null. */
    class Hearer(val able: (Context) -> Boolean, val hear: (Context, ByteArray) -> String?)

    /** [Ears], but where a test or a phone without a microphone puts something in its place. */
    @Volatile internal var ears = Hearer(Ears::able, Ears::hear)

    /** The phone turns into words what the laptop is not there for. They stand in the document as if typed. */
    private fun hearHere(c: Context) = held(c).here({ ears.able(c) }, { Desk.near(c) }, { ears.hear(c, it) }) { voice, words ->
        synchronized(came) { came[voice.name] = words }
        notes.remove(voice.name)?.let { by[it] = "phone" }
        tell()
    }

    /** The note each recording of this run was said into, and who wrote down the last thing said into a note. */
    private val notes = ConcurrentHashMap<String, String>()
    private val by = ConcurrentHashMap<String, String>()

    /** Who wrote down what was last said into this note, "laptop" or "phone", told once. Null if nobody has yet. */
    fun heardBy(name: String): String? = by.remove(name)

    private val came = object : LinkedHashMap<String, String>() {
        override fun removeEldestEntry(eldest: Map.Entry<String, String>) = size > 20
    }

    /** What the phone made of this recording, once it was tried. Null if it still waits, or went to the laptop. */
    fun hereNow(c: Context, voice: File): String? {
        line.submit { }.get()
        return synchronized(came) { came.remove(voice.name) }
    }

    /** How many things said into this document are still only here. */
    fun unheard(c: Context, name: String) = voices(c).count { json(beside(it))?.optString("name") == name }

    private fun beside(voice: File) = File(voice.path.removeSuffix(".ogg") + ".json")

    private var latest = 0L
    /** A name for each, in the order they were said. */
    @Synchronized private fun moment() = maxOf(System.currentTimeMillis(), latest + 1).also { latest = it }

    /** Something was said into a document, after the words [near]. On the disk when this returns. */
    fun say(c: Context, name: String, near: String, voice: ByteArray): File {
        val file = File(dir(c, "said"), "%015d.ogg".format(moment()))
        put(beside(file), JSONObject().put("name", name).put("near", near).put("once", UUID.randomUUID().toString()).toString().toByteArray())
        put(file, voice)
        notes[file.name] = name
        send(c)
        tell()
        return file
    }

    /** What was said for a place that is gone, or could not be listened to yet: into the day's document. */
    fun today(c: Context, voice: ByteArray) = say(c, LocalDate.now().toString(), "", voice)

    // ── the list ────────────────────────────────────────────────────────────

    /** Whether there are documents at all: the laptop has told of its folder, and still has one, or there is something made here that it has not got. */
    fun has(c: Context) = waits(c).isNotEmpty() || Config.ready(c) && !bare && File(c.filesDir, "docs.json").exists()

    /**
     * A new page. It is made on the laptop when something stands on it. One of that name that was
     * deleted there does not come back with its old words.
     */
    @Synchronized fun new(c: Context, name: String) {
        val old = sheet(c, name)
        if (old != null && (old.waiting || onLaptop(c).any { it.name == name })) return
        seen.remove(name)
        keep(c, Sheet(name, "", ""))
    }

    /** Newest first, with those made here and not yet on the laptop. The same list until one changes. */
    @Synchronized fun list(c: Context): List<Entry> {
        val all = onLaptop(c)
        val waits = waits(c)
        listed?.let { (of, with, list) -> if (of === all && with == waits) return list }
        val names = if (waits.isEmpty()) emptySet() else all.mapTo(HashSet()) { it.name }
        val here = waits.filter { it !in names }.map { Entry(it, file(c, it).lastModified()) }
        return (all + here).sortedByDescending { it.changed }.also { listed = Triple(all, waits, it) }
    }

    private var listed: Triple<List<Entry>, List<String>, List<Entry>>? = null

    /** Whether this document can be opened with the laptop out of reach. */
    @Synchronized fun here(c: Context, name: String) = name in sheets || file(c, name).exists()

    private val finder = Executors.newSingleThreadExecutor()

    /**
     * The documents with this in them, each with its line. The laptop is asked, first for those
     * with the words and then for those that are about it, and [found] is told of each. With the
     * laptop out of reach it is what this phone has. [still] is asked before anything is begun.
     */
    fun find(c: Context, typed: String, still: () -> Boolean, found: (List<Pair<String, String>>) -> Unit) {
        val app = c.applicationContext
        finder.execute {
            for (near in listOf(false, true)) {
                if (!still() || (near && Looking.pattern(typed) != null)) return@execute
                val reply = ask(app, "/docs/find", JSONObject().put("words", typed).put("near", near))
                val all = if (reply is Laptop.Reply.Body) JSONObject(reply.text).getJSONArray("found").let { hits ->
                    (0 until hits.length()).map { hits.getJSONObject(it) }.map { it.getString("name") to it.getString("line") }
                } else findHere(app, typed)
                ui.post { if (still()) found(all) }
                if (reply !is Laptop.Reply.Body) return@execute
            }
        }
    }

    private fun findHere(c: Context, typed: String): List<Pair<String, String>> {
        val looking = Looking.of(typed) ?: return emptyList()
        val times = list(c).associate { it.name to it.changed }
        val names = dir(c, "notes").listFiles { f -> f.name.endsWith(".json") }.orEmpty().mapNotNull { json(it)?.optString("name") }
        return names.filter { it in times }.sortedByDescending { times[it] }.mapNotNull { name -> sheet(c, name)?.let { looking.line(it.page) }?.let { name to it } }.take(50)
    }

    @Volatile private var there: List<Entry>? = null

    private fun onLaptop(c: Context) = there ?: readList(c).also { there = it }

    private fun readList(c: Context): List<Entry> {
        val all = json(File(c.filesDir, "docs.json"))?.optJSONArray("all") ?: JSONArray()
        return (0 until all.length()).map { all.getJSONObject(it) }.map { Entry(it.getString("name"), it.getLong("changed")) }
    }

    /** Words the writer has said are theirs, in this document. */
    fun kept(c: Context, name: String): Set<String> = c.getSharedPreferences("kept", Context.MODE_PRIVATE).getStringSet(name, null) ?: emptySet()
    fun keepWord(c: Context, name: String, word: String) =
        c.getSharedPreferences("kept", Context.MODE_PRIVATE).edit().putStringSet(name, kept(c, name) + word).apply()

    fun last(c: Context): String? = c.getSharedPreferences("erle", Context.MODE_PRIVATE).getString("last", null)
    fun opened(c: Context, name: String?) {
        missing = null
        gone = null
        c.getSharedPreferences("erle", Context.MODE_PRIVATE).edit().putString("last", name).apply()
    }

    // ── to the laptop and back ──────────────────────────────────────────────

    private fun ask(c: Context, path: String, body: ByteArray, kind: String = "application/json"): Laptop.Reply =
        Laptop.ask(Config.host(c), path, Config.key(c), body, kind, if (path.startsWith("/doc/say")) 90_000 else 15_000)

    private fun ask(c: Context, path: String, body: JSONObject) = ask(c, path, body.toString().toByteArray())

    /** Send what waits, then look at what has changed there. [open] is read if it did. */
    fun send(c: Context, open: String? = null) {
        val app = c.applicationContext
        if (!Config.ready(app)) return alone(app)
        Later.wanted(app, left(app))
        line.execute {
            val failed = try { sendAll(app) ?: look(app, open) } catch (e: Exception) { "Couldn’t save it on this phone" }
            trouble = failed
            Later.wanted(app, left(app))
            tell()
        }
        Asks.go(app) { Later.wanted(app, left(app)) }
    }

    /**
     * There is no laptop. What was said is heard here, and what could not be is kept until there is
     * one, or the phone has the language. Nothing is out of reach, so that is no trouble. What only
     * a laptop can answer is told so at once.
     */
    private fun alone(c: Context) {
        Asks.go(c)
        if (voices(c).isEmpty() && trouble == null) return
        line.execute {
            trouble = try { hearHere(c); null } catch (e: Exception) { "Couldn’t save it on this phone" }
            tell()
        }
    }

    /** The same, for [Later], which has to be told when it is over. True if nothing is left. */
    fun sendNow(c: Context, over: (Boolean) -> Unit) = line.execute {
        try { trouble = sendAll(c) } catch (e: Exception) { }
        tell()
        Asks.go(c) { over(!left(c)) }
    }

    /**
     * From here on another laptop, or the same one by another address. What the phone has are copies
     * of somebody's notes, and none of them goes to somebody else: with another key they are taken
     * away. [done] is told false, and nothing is changed, while something here is not sent yet.
     */
    fun move(c: Context, host: String, key: String, done: (Boolean) -> Unit) {
        val app = c.applicationContext
        // After what is being sent, and before anything else is.
        line.execute {
            val other = Config.ready(app) && Config.key(app) != key
            val free = !other || !left(app)
            if (free) {
                if (other) { first.submit { }.get(); empty(app) }
                Config.save(app, host, key)
            }
            ui.post { done(free) }
            tell()
        }
    }

    private fun empty(c: Context) {
        settle(c)
        synchronized(this) {
            dir(c, "notes").listFiles()?.forEach { it.delete() }
            Taught.forgetChanges(c)
            File(c.filesDir, "docs.json").delete()
            sheets.clear()
            seen.clear()
            names = null
            there = null
            listed = null
            stamps = emptyMap()
            state = ""
            spell = 0L
            bare = false
            trouble = null
        }
        opened(c, null)
        spelled(c, "")
    }

    private fun left(c: Context) = waits(c).isNotEmpty() || voices(c).isNotEmpty() || Asks.waits(c)

    /** What was said is words first if the laptop is away, and also when it went away in the middle. */
    private fun sendAll(c: Context): String? {
        hearHere(c)
        return sendWaiting(c)?.also { hearHere(c) }
    }

    /** Everything that waits, oldest first. Why it stopped, or null if it did not. */
    private fun sendWaiting(c: Context): String? {
        // A recording the laptop could not read is not sent every time the page looks.
        val resting = SystemClock.elapsedRealtime() < rest
        var trouble = if (resting) unread else null
        val sends = waits(c).map { { sent(c, it) } } + if (resting) emptyList() else held(c).toSend().map { { said(c, it) } }
        for (send in sends) {
            val failed = send() as? Laptop.Reply.Failed ?: continue
            if (!failed.reached) return failed.why
            trouble = failed.why
        }
        return trouble
    }

    private fun sent(c: Context, name: String): Laptop.Reply? {
        // The laptop no longer has the note that is open in the new page: what is written stays here, and is not asked about again.
        if (name == keeps && gone == name) return null
        val going = synchronized(this) { sheet(c, name)?.takeIf { it.waiting }?.sending(UUID.randomUUID().toString())?.also { keep(c, it) } } ?: return null
        settle(c)       // what is sent and its name, or it is sent under another after a crash, and done twice
        val was = going.there(going.base)
        val now = going.there(going.sent!!)
        val path = "/doc/write?once=${going.once}"
        val about = { JSONObject().put("name", name).put("edited", going.sentEdited) }
        val whole = { ask(c, path, about().put("was", was).put("now", now).put("together", true)) }
        val change = if (was.length > SHORT) Sheet.change(was, now) else null
        var reply = if (change == null) whole() else ask(c, path, about().put("patch", patch(was, change)))
        if (change != null && reply is Laptop.Reply.Failed && reply.error == "whole") reply = whole()
        if (reply is Laptop.Reply.Body) {
            val told = JSONObject(reply.text)
            val note = when {
                told.optBoolean("same") -> now
                told.has("note") -> told.getString("note")
                else -> null
            }
            synchronized(this) { keep(c, sheet(c, name)!!.landed(note)) }
            if (told.has("stamp")) seen[name] = told.getLong("stamp")
            if (note == null) return sent(c, name) ?: reply     // it was there already: now what was typed since
        }
        if (reply is Laptop.Reply.Failed && reply.error == "not there" && going.base.isNotEmpty()) {
            if (name == keeps) {
                // It is all there is of the note now, and is sent under a new name of its own when the page has closed.
                synchronized(this) { keep(c, sheet(c, name)!!.gone()) }
                gone = name
                return reply
            }
            synchronized(this) { keep(c, sheet(c, name)!!.gone()) }
            return sent(c, name)
        }
        return reply
    }

    /** Under this, a note is sent whole. */
    private const val SHORT = 4000

    private fun patch(was: String, change: Triple<Int, Int, String>): JSONObject {
        val (from, to, put) = change
        return JSONObject().put("of", hex(sum(was))).put("at", was.codePointCount(0, from)).put("cut", was.codePointCount(from, to)).put("put", put)
    }

    private fun said(c: Context, voice: File): Laptop.Reply? {
        val about = json(beside(voice)) ?: return null
        val name = about.getString("name")
        val there = ask(c, "/doc", JSONObject().put("name", name)).let {
            // Deleted there, or never made: what was said is not lost with it.
            if (it is Laptop.Reply.Failed && it.error == "not there") ask(c, "/doc/new", JSONObject().put("name", name)) else it
        }
        if (there !is Laptop.Reply.Body) return there
        val blocks = JSONObject(there.text).getJSONArray("blocks")
        val near = Held.bare(about.optString("near"))
        val after = (0 until blocks.length()).map { blocks.getJSONObject(it) }.lastOrNull { near.isNotEmpty() && near in it.getString("text") }?.getInt("id")
        val into = "/doc/say?name=${URLEncoder.encode(name, "UTF-8")}&once=${about.getString("once")}" + (after?.let { "&after=$it" } ?: "")
        // If the answer is lost, only this tells later which part it became.
        if (!about.has("were")) put(beside(voice), about.put("were", blocks).toString().toByteArray())
        val host = Config.host(c)
        val gone = { ears.able(c) && !Reach.near(host, fresh = true) }
        var reply = held(c).send(voice) { unless(gone, 3000, Laptop.Reply.Failed(Hearing.GONE.why, reached = false)) { ask(c, into, voice.readBytes(), "application/octet-stream") } }
        val already = reply is Laptop.Reply.Body && JSONObject(reply.text).optBoolean("already")
        if (already) reply = ask(c, "/doc", JSONObject().put("name", name))
        val nothing = reply is Laptop.Reply.Failed && reply.error == "nothing said"
        if (reply is Laptop.Reply.Body) {
            read(c, name, reply.text)
            follow(c, voice, about, if (already) about.getJSONArray("were") else blocks, JSONObject(reply.text).getJSONArray("blocks"))
            notes.remove(voice.name)?.let { by[it] = "laptop" }
        }
        if (reply is Laptop.Reply.Body || nothing) { voice.delete(); beside(voice).delete() }
        if (reply is Laptop.Reply.Failed && reply.reached && !nothing) { rest = SystemClock.elapsedRealtime() + REST; unread = reply.why }
        return if (nothing) null else reply
    }

    /** What was said next in the same place goes after this and not before it. */
    private fun follow(c: Context, voice: File, about: JSONObject, before: JSONArray, now: JSONArray) {
        val were = (0 until before.length()).mapTo(HashSet()) { before.getJSONObject(it).getInt("id") }
        val new = (0 until now.length()).map { now.getJSONObject(it) }.lastOrNull { it.getInt("id") !in were }?.getString("text")?.trimEnd()?.substringAfterLast('\n') ?: return
        held(c).follow(voice, about, new)
    }

    private fun read(c: Context, name: String, answer: String) {
        val told = JSONObject(answer)
        if (told.has("note")) synchronized(this) { keep(c, (sheet(c, name) ?: Sheet(name, "", "")).read(told.getString("note"))) }
    }

    /**
     * A document about to be opened for the first time is asked for at once, past whatever waits
     * in [line]. The answer is for an empty place only: by then the page may have been read, and
     * written on.
     */
    fun fetch(c: Context, name: String) {
        val app = c.applicationContext
        if (here(app, name)) return
        first.execute {
            val note = ask(app, "/doc", JSONObject().put("name", name).put("brief", true)) as? Laptop.Reply.Body ?: return@execute
            synchronized(this) {
                if (here(app, name)) return@execute
                read(app, name, note.text)
                seen[name] = JSONObject(note.text).optLong("stamp")
            }
            tell()
        }
    }

    private val first = Executors.newSingleThreadExecutor()

    /**
     * The open document, when it was deleted or renamed on the laptop. It has to be [missing] twice:
     * some editors take a file away for a moment to save it.
     */
    @Volatile var gone: String? = null
        private set

    /**
     * The note that is open in the new page. While it is, words typed into a note that the laptop
     * deleted are not sent there as a new note: that would bring it back under the eyes of whoever
     * deleted it. They stay on this shelf, and the page says so. When the page closes they are
     * sent as new, as ever, so that they are not only on the phone.
     */
    @Volatile var keeps: String? = null
    @Volatile private var missing: String? = null

    /** What there is, and the open document again if it has changed. */
    private fun look(c: Context, open: String?): String? = looked(c, open)?.why

    /** The same, with all of why not. */
    private fun looked(c: Context, open: String?): Laptop.Reply.Failed? {
        val reply = ask(c, "/docs", JSONObject().put("state", state))
        if (reply is Laptop.Reply.Failed) { bare = reply.error == "no folder"; return if (bare) null else reply }
        bare = false
        val told = JSONObject((reply as Laptop.Reply.Body).text)
        val had = open != null && onLaptop(c).any { it.name == open }
        if (!told.optBoolean("same")) {
            val changed = told.optJSONObject("changed") ?: JSONObject()
            val now = if (told.has("documents")) HashMap() else HashMap(stamps)
            told.optJSONArray("gone")?.let { gone -> for (i in 0 until gone.length()) gone.getString(i).let { now.remove(it); Taught.forget(c, it) } }
            for (name in changed.keys()) now[name] = changed.getLong(name)
            stamps = now
            there = stamps.map { (name, at) -> Entry(name, at) }
            val all = JSONArray(stamps.map { (name, at) -> JSONObject().put("name", name).put("changed", at) })
            put(File(c.filesDir, "docs.json"), JSONObject().put("all", all).toString().toByteArray())
            state = told.optString("state")
        }
        when {
            open == null || open in stamps -> { missing = null; gone = null }
            missing == open -> gone = open
            had -> missing = open
        }
        val stamp = stamps[open]
        if (open != null && stamp != null && stamp != seen[open]) {
            val note = ask(c, "/doc", JSONObject().put("name", open).put("brief", true))
            if (note is Laptop.Reply.Body) { read(c, open, note.text); seen[open] = JSONObject(note.text).optLong("stamp", stamp) }
        }
        val now = SystemClock.elapsedRealtime()
        if (now >= spell) {
            spell = now + SPELLS
            (ask(c, "/note", JSONObject().put("name", "Style sheet")) as? Laptop.Reply.Body)?.let { spelled(c, JSONObject(it.text).getString("text")) }
        }
        return null
    }

    // ── for the page that asks in lines (Lines) ─────────────────────────────

    /** When the note last changed on the laptop, as far as this phone knows. */
    fun stamp(name: String): Long? = seen[name]

    /** The page says the note read [was]. If this phone has never read it, that is how it read. */
    @Synchronized fun begin(c: Context, name: String, was: String) {
        if (sheet(c, name) == null) keep(c, Sheet(name, "", "").read(was))
    }

    /**
     * What waits is sent, and the note is read again if it has changed on the laptop, after
     * whatever was asked before. [done] is told why not, or null: then [sheet] has the note as it
     * stands there. Not on the main thread.
     */
    fun readNow(c: Context, name: String, done: (Laptop.Reply.Failed?) -> Unit) {
        val app = c.applicationContext
        if (!Config.ready(app)) {
            alone(app)
            // After what the phone itself is turning into words: then they are in the note.
            line.execute { done(Laptop.Reply.Failed(Desk.ALONE, reached = false, sent = false)) }
            return
        }
        line.execute {
            val failed = try {
                val unsent = sendAll(app)
                val looked = looked(app, name)
                trouble = unsent ?: looked?.why
                when {
                    looked != null -> looked
                    name in stamps || sheet(app, name)?.waiting == true -> null
                    // It is in no list: the laptop says why, or it is a note that no list has.
                    else -> when (val note = ask(app, "/doc", JSONObject().put("name", name).put("brief", true))) {
                        is Laptop.Reply.Failed -> note
                        is Laptop.Reply.Body -> { read(app, name, note.text); seen[name] = JSONObject(note.text).optLong("stamp"); null }
                    }
                }
            } catch (e: Exception) { Laptop.Reply.Failed("Couldn’t save it on this phone", reached = false) }
            tell()
            done(failed)
        }
    }

    /** The app was killed: nothing is known that is not on the disk. Only the tests do this. */
    @Synchronized internal fun forget() {
        sheets.clear(); unwritten.clear(); names = null; held = null; listed = null; there = null
        state = ""; stamps = emptyMap(); seen.clear(); trouble = null; missing = null; gone = null; keeps = null
        rest = 0L; unread = null; notes.clear(); by.clear()
    }

    // ── small slips ─────────────────────────────────────────────────────────

    private val checker = Executors.newSingleThreadExecutor()
    private val known = object : LinkedHashMap<String, List<Find>>(64, .75f, true) {
        override fun removeEldestEntry(eldest: Map.Entry<String, List<Find>>) = size > 20_000
    }

    /** How the writer spells names, from the note that says so. */
    fun spelled(c: Context) = c.getSharedPreferences("erle", Context.MODE_PRIVATE).getString("spelled", "")!!

    private fun spelled(c: Context, note: String) {
        if (note == spelled(c)) return
        c.getSharedPreferences("erle", Context.MODE_PRIVATE).edit().putString("spelled", note).apply()
        synchronized(known) { known.clear() }      // found with the old spellings
    }

    /** When to ask for it again: it changes seldom. */
    private var spell = 0L
    private const val SPELLS = 60_000L

    /** What was found in the lines of this text so far. */
    fun found(text: String): Map<String, List<Find>> = synchronized(known) { Finds.lines(text).mapNotNull { line -> known[line]?.let { line to it } }.toMap() }

    /** Load the rules before they are needed, so that the first word is not waited for. */
    fun warm(c: Context) {
        val app = c.applicationContext
        checker.execute { Helper.check(app, "", spelled(app)) }
    }

    /** Ask about the lines not asked about yet, and tell when there is an answer. */
    fun check(c: Context, text: String) {
        val app = c.applicationContext
        val new = synchronized(known) { Finds.lines(text).filter { it !in known } }
        if (new.isEmpty()) return
        checker.execute {
            // A few lines at a time, so that a long note is marked from the top while it is read.
            for (some in synchronized(known) { new.filter { it !in known } }.chunked(10)) {
                val found = Helper.check(app, Finds.asked(some), spelled(app)) ?: return@execute
                val answer = Finds.answer(some, found)
                synchronized(known) { known.putAll(answer) }
                tell()
            }
        }
    }

    /**
     * What may be wrong in the words of another app. They are kept nowhere, so not among the lines
     * known either. Null if the phone could not check it. [done] is not called on the main thread.
     */
    fun checkOnce(c: Context, text: String, done: (List<Find>?) -> Unit) {
        val app = c.applicationContext
        val mine = ++newest
        checker.execute {
            // Typed on since: nobody waits for this one any more, and the next one waits for it.
            if (mine != newest) return@execute done(null)
            val lines = Finds.lines(text)
            done(if (lines.isEmpty()) emptyList() else Helper.check(app, Finds.asked(lines), spelled(app))?.let { Finds.on(text, Finds.answer(lines, it), emptySet()) })
        }
    }

    @Volatile private var newest = 0

    /** Asks the helper, and tells [done] on the main thread what [read] makes of it. Null if there is no answer. */
    private fun <T> ask(c: Context, line: JSONObject, read: (String) -> T?, done: (T?) -> Unit) {
        val app = c.applicationContext
        checker.execute {
            val answer = Helper.answer(app, line, spelled(app))?.let { try { read(it) } catch (e: JSONException) { null } }
            ui.post { done(answer) }
        }
    }

    /** Other words for the one [at] these places of [text]. Null if there are none. */
    fun others(c: Context, text: String, at: IntRange, done: (Find?) -> Unit) {
        // What stands before it on its line says which form of the other word is right.
        val from = text.lastIndexOf('\n', at.first - 1) + 1
        fun place(i: Int) = text.codePointCount(from, i)
        ask(c, JSONObject().put("others", text.substring(from, at.last + 1)).put("start", place(at.first)).put("end", place(at.last + 1)), { Finds.others(text, at, from, it) }, done)
    }

    /** The sentence that [find] asks about, with [who] as the one who did it. */
    fun turn(c: Context, find: Find, who: String, done: (String?) -> Unit) =
        ask(c, JSONObject().put("turn", find.was).put("at", find.was.codePointCount(0, find.from - find.start)).put("who", who), { Finds.turned(find, it) }, done)

    /** What is worth remembering of these words: what was written, and what it is now. */
    fun learnt(c: Context, pairs: List<Pair<String, String>>, done: (List<Lesson>) -> Unit) {
        if (pairs.size < 2) return done(emptyList())
        ask(c, JSONObject().put("learnt", JSONArray(pairs.map { JSONArray(listOf(it.first, it.second)) })), Finds::lessons) { done(it.orEmpty()) }
    }

    private var rest = 0L
    private var unread: String? = null
    private const val REST = 20_000L

    /** How the folder stood when it was last told of, and which version of each note was read. */
    private var state = ""
    private var stamps: Map<String, Long> = emptyMap()
    private val seen = ConcurrentHashMap<String, Long>()
}
