package no.michelli.erle

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.AtomicFile
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URLEncoder
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.Executors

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

    private fun tell() = ui.post { told.toList().forEach { it() } }

    // ── on the disk ─────────────────────────────────────────────────────────

    private fun dir(c: Context, name: String) = File(c.filesDir, name).apply { mkdirs() }

    private fun file(c: Context, name: String): File {
        val sum = MessageDigest.getInstance("SHA-256").digest(name.toByteArray())
        return File(dir(c, "notes"), sum.take(16).joinToString("") { "%02x".format(it) } + ".json")
    }

    private fun put(file: File, bytes: ByteArray) {
        val whole = AtomicFile(file)
        val out = whole.startWrite()
        try { out.write(bytes); whole.finishWrite(out) } catch (e: Exception) { whole.failWrite(out); throw e }
    }

    private fun json(file: File): JSONObject? =
        try { JSONObject(AtomicFile(file).readFully().decodeToString()) } catch (e: Exception) { null }

    /** The document as this phone has it, or null if it has never been read. */
    @Synchronized fun sheet(c: Context, name: String): Sheet? = sheets[name] ?: json(file(c, name))?.let { told ->
        fun text(key: String) = if (told.has(key)) told.getString(key) else null
        Sheet(name, text("base") ?: "", text("now") ?: "", text("sent"), text("once"), told.optBoolean("windows")).also { sheets[name] = it }
    }

    @Synchronized private fun keep(c: Context, sheet: Sheet) {
        if (sheets.put(sheet.name, sheet) == sheet) return
        put(file(c, sheet.name), JSONObject().put("name", sheet.name).put("base", sheet.base).put("now", sheet.now)
            .put("sent", sheet.sent).put("once", sheet.once).put("windows", sheet.windows).toString().toByteArray())
    }

    /** What was typed is on the disk when this returns. */
    @Synchronized fun typed(c: Context, name: String, text: String) =
        keep(c, (sheet(c, name) ?: Sheet(name, "", "")).typed(text))

    private fun waiting(c: Context): List<String> =
        dir(c, "notes").listFiles { f -> f.name.endsWith(".json") }.orEmpty().mapNotNull { json(it)?.optString("name") }
            .filter { sheet(c, it)?.waiting == true }

    // ── what was said ───────────────────────────────────────────────────────

    private fun voices(c: Context) = dir(c, "said").listFiles { f -> f.name.endsWith(".ogg") }.orEmpty().sortedBy { it.name }

    /** How many things said into this document are still only here. */
    fun unheard(c: Context, name: String) = voices(c).count { json(beside(it))?.optString("name") == name }

    private fun beside(voice: File) = File(voice.path.removeSuffix(".ogg") + ".json")

    /** Something was said into a document, after the words [near]. On the disk when this returns. */
    fun say(c: Context, name: String, near: String, voice: ByteArray) {
        val file = File(dir(c, "said"), "%015d.ogg".format(System.currentTimeMillis()))
        put(beside(file), JSONObject().put("name", name).put("near", near).put("once", UUID.randomUUID().toString()).toString().toByteArray())
        put(file, voice)
        send(c)
        tell()
    }

    // ── the list ────────────────────────────────────────────────────────────

    /** Whether there are documents at all: the laptop has told of its folder, and still has one. */
    fun has(c: Context) = !bare && File(c.filesDir, "docs.json").exists()

    /** A new page. It is made on the laptop when something stands on it. */
    @Synchronized fun new(c: Context, name: String) { if (sheet(c, name) == null) keep(c, Sheet(name, "", "")) }

    /** Newest first, with those made here and not yet on the laptop. */
    fun list(c: Context): List<Entry> {
        val there = json(File(c.filesDir, "docs.json"))?.optJSONArray("all") ?: JSONArray()
        val all = (0 until there.length()).map { there.getJSONObject(it) }.map { Entry(it.getString("name"), it.getLong("changed")) }
        val here = waiting(c).filter { name -> all.none { it.name == name } }.map { Entry(it, file(c, it).lastModified()) }
        return (all + here).sortedByDescending { it.changed }
    }

    fun last(c: Context): String? = c.getSharedPreferences("erle", Context.MODE_PRIVATE).getString("last", null)
    fun opened(c: Context, name: String?) =
        c.getSharedPreferences("erle", Context.MODE_PRIVATE).edit().putString("last", name).apply()

    // ── to the laptop and back ──────────────────────────────────────────────

    private fun ask(c: Context, path: String, body: ByteArray, kind: String = "application/json"): Laptop.Reply =
        Laptop.ask(Config.host(c), path, Config.key(c), body, kind, if (path.startsWith("/doc/say")) 90_000 else 15_000)

    private fun ask(c: Context, path: String, body: JSONObject) = ask(c, path, body.toString().toByteArray())

    /** Send what waits, then look at what has changed there. [open] is read if it did. */
    fun send(c: Context, open: String? = null) {
        val app = c.applicationContext
        if (!Config.ready(app)) return
        Later.wanted(app, waits(app))
        line.execute {
            val failed = try { sendAll(app) ?: look(app, open) } catch (e: Exception) { "The phone could not keep it" }
            trouble = failed
            Later.wanted(app, waits(app))
            tell()
        }
    }

    /** The same, for [Later], which has to be told when it is over. True if nothing is left. */
    fun sendNow(c: Context, over: (Boolean) -> Unit) = line.execute {
        try { trouble = sendAll(c) } catch (e: Exception) { }
        tell()
        over(!waits(c))
    }

    private fun waits(c: Context) = waiting(c).isNotEmpty() || voices(c).isNotEmpty()

    /** Everything that waits, oldest first. Why it stopped, or null if it did not. */
    private fun sendAll(c: Context): String? {
        // A recording the laptop could not read is not sent every time the page looks.
        val resting = SystemClock.elapsedRealtime() < rest
        var trouble = if (resting) unread else null
        val sends = waiting(c).map { { write(c, it) } } + if (resting) emptyList() else voices(c).map { { said(c, it) } }
        for (send in sends) {
            val failed = send() as? Laptop.Reply.Failed ?: continue
            if (!failed.reached) return failed.why
            trouble = failed.why
        }
        return trouble
    }

    private fun write(c: Context, name: String): Laptop.Reply? {
        val going = synchronized(this) { sheet(c, name)?.takeIf { it.waiting }?.sending(UUID.randomUUID().toString())?.also { keep(c, it) } } ?: return null
        val asked = JSONObject().put("name", name).put("was", going.there(going.base)).put("now", going.there(going.sent!!)).put("together", true)
        val reply = ask(c, "/doc/write?once=${going.once}", asked)
        if (reply is Laptop.Reply.Body) {
            val told = JSONObject(reply.text)
            synchronized(this) { keep(c, sheet(c, name)!!.landed(if (told.has("note")) told.getString("note") else null)) }
        }
        if (reply is Laptop.Reply.Failed && reply.error == "not there" && going.base.isNotEmpty()) {
            synchronized(this) { keep(c, sheet(c, name)!!.gone()) }
            return write(c, name)
        }
        return reply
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
        val near = Regex("^(#{1,6} +|)").replace(about.optString("near"), "")
        val after = (0 until blocks.length()).map { blocks.getJSONObject(it) }.lastOrNull { near.isNotEmpty() && near in it.getString("text") }?.getInt("id")
        val into = "/doc/say?name=${URLEncoder.encode(name, "UTF-8")}&once=${about.getString("once")}" + (after?.let { "&after=$it" } ?: "")
        val reply = ask(c, into, voice.readBytes(), "application/octet-stream")
        val nothing = reply is Laptop.Reply.Failed && reply.error == "nothing said"
        if (reply is Laptop.Reply.Body) read(c, name, reply.text)
        if (reply is Laptop.Reply.Body || nothing) { voice.delete(); beside(voice).delete() }
        if (reply is Laptop.Reply.Failed && reply.reached && !nothing) { rest = SystemClock.elapsedRealtime() + REST; unread = reply.why }
        return if (nothing) null else reply
    }

    private fun read(c: Context, name: String, answer: String) {
        val told = JSONObject(answer)
        if (told.has("note")) synchronized(this) { keep(c, (sheet(c, name) ?: Sheet(name, "", "")).read(told.getString("note"))) }
    }

    /** What there is, and the open document again if it has changed. */
    private fun look(c: Context, open: String?): String? {
        val reply = ask(c, "/docs", JSONObject())
        if (reply is Laptop.Reply.Failed) { bare = reply.error == "no folder"; return if (bare) null else reply.why }
        bare = false
        val told = JSONObject((reply as Laptop.Reply.Body).text)
        val changed = told.optJSONObject("changed") ?: JSONObject()
        val names = told.getJSONArray("documents").let { all -> (0 until all.length()).map { all.getString(it) } }
        val before = stamps
        stamps = names.associateWith { changed.optLong(it) }
        val all = JSONArray(names.map { JSONObject().put("name", it).put("changed", changed.optLong(it)) })
        put(File(c.filesDir, "docs.json"), JSONObject().put("all", all).toString().toByteArray())
        if (open != null && open in names && (sheet(c, open) == null || stamps[open] != before[open])) {
            val note = ask(c, "/doc", JSONObject().put("name", open))
            if (note is Laptop.Reply.Body) read(c, open, note.text) else stamps = stamps - open
        }
        return null
    }

    private var rest = 0L
    private var unread: String? = null
    private const val REST = 20_000L

    private var stamps: Map<String, Long> = emptyMap()
}
