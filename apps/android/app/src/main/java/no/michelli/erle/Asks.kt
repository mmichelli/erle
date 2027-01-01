package no.michelli.erle

import android.content.Context
import android.util.AtomicFile
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors

/**
 * One line drawn on a page. It hangs on the letter [at], so it stays by its words when the page
 * changes. The dots are in dp: across from the edge of the page, down from the top of that line.
 */
data class Stroke(val at: Int, val dots: List<Marked.Dot>) {
    /** Where it is when [from] has become [to]. */
    fun moved(from: String, to: String): Stroke {
        val (start, end, put) = Sheet.change(from, to) ?: return this
        return when {
            at >= end -> copy(at = at + put.length - (end - start))
            at > start -> copy(at = start)
            else -> this
        }
    }
}

/**
 * What is asked about a document, drawn and written, and what came back. It is a draft until it
 * is [sent], under a name of its own: an answer to another one is nobody's.
 */
data class Request(
    /** How the page read when it was drawn on, and the marks and strokes on it. */
    val text: String = "", val marks: List<Mark> = emptyList(), val strokes: List<Stroke> = emptyList(),
    val note: String = "", val sent: String? = null,
    /** Why it came back without an answer. */
    val why: String = "",
    /** What was suggested and is not answered yet, in the text [of]. [answer] is the request it came of last. */
    val finds: List<Find> = emptyList(), val of: String = "", val answer: String? = null) {

    val drafted get() = strokes.isNotEmpty() || note.isNotBlank()

    /** Nothing is asked any more. What was suggested stays. */
    fun done() = Request(finds = finds, of = of, answer = answer)

    /** The answer to it is here. What was suggested before and is not about the same words stays too. */
    fun answered(new: List<Find>): Request {
        // Of the two texts, that of the older suggestions is the later: it was the page when this
        // was asked, and follows what is written since.
        val now = if (finds.isEmpty()) text else of
        val come = Finds.carried(text, now, new)
        val old = finds.filterNot { f -> come.any { it.start < f.end && f.start < it.end } }
        return Request(finds = (old + come).sortedBy { it.start }, of = now, answer = sent)
    }

    fun json(name: String): JSONObject = JSONObject().put("name", name).put("text", text).put("note", note).put("sent", sent).put("why", why).put("of", of).put("answer", answer)
        .put("marks", JSONArray(marks.map { JSONObject().put("start", it.start).put("end", it.end).put("to", it.to) }))
        .put("strokes", JSONArray(strokes.map { one -> JSONObject().put("at", one.at).put("dots", JSONArray(one.dots.flatMap { listOf(it.x.toDouble(), it.y.toDouble()) })) }))
        .put("finds", JSONArray(finds.map { JSONObject().put("start", it.start).put("end", it.end).put("was", it.was).put("offers", JSONArray(it.offers)).put("why", it.why).put("to", it.to) }))

    companion object {
        private fun <T> JSONArray.each(one: (JSONObject) -> T) = (0 until length()).map { one(getJSONObject(it)) }
        private fun JSONObject.number(key: String) = if (has(key)) getInt(key) else null
        private fun JSONObject.words(key: String) = if (has(key)) getString(key) else null

        fun of(told: JSONObject) = Request(
            told.getString("text"),
            told.getJSONArray("marks").each { Mark(it.getInt("start"), it.getInt("end"), it.number("to")) },
            told.getJSONArray("strokes").each { one ->
                val dots = one.getJSONArray("dots")
                Stroke(one.getInt("at"), (0 until dots.length() step 2).map { Marked.Dot(dots.getDouble(it).toFloat(), dots.getDouble(it + 1).toFloat()) })
            },
            told.getString("note"), told.words("sent"), told.getString("why"),
            told.getJSONArray("finds").each { one ->
                val offers = one.getJSONArray("offers")
                Find(one.getInt("start"), one.getInt("end"), one.getString("was"), (0 until offers.length()).map { offers.getString(it) }, one.getString("why"), one.number("to"))
            },
            told.getString("of"), told.words("answer"))
    }
}

/**
 * The requests on this phone, one for each document. Like what is written and said, a request is
 * on the disk before it is sent, and waits there while the laptop is out of reach.
 */
object Asks {
    private val line = Executors.newSingleThreadExecutor()
    private val disk = Executors.newSingleThreadExecutor()
    private var all: HashMap<String, Request>? = null

    /** The laptop did not answer the last time. */
    @Volatile var away = false
        private set

    private fun dir(c: Context) = File(c.filesDir, "asks").apply { mkdirs() }

    private fun every(c: Context) = all ?: HashMap<String, Request>().also { all ->
        for (file in dir(c).listFiles { f -> f.name.endsWith(".json") }.orEmpty()) try {
            val told = JSONObject(AtomicFile(file).readFully().decodeToString())
            all[told.getString("name")] = Request.of(told)
        } catch (e: Exception) { }
        this.all = all
    }

    @Synchronized fun of(c: Context, name: String): Request = every(c)[name] ?: Request()

    /** The request becomes what [next] makes of it. */
    @Synchronized fun change(c: Context, name: String, next: (Request) -> Request): Request {
        val app = c.applicationContext
        val was = of(app, name)
        val now = next(was)
        if (now == was) return was
        every(app)[name] = now
        disk.execute { write(app, name) }
        return now
    }

    /** Every request is on the disk when this returns. */
    fun settle() { disk.submit { }.get() }

    private fun write(c: Context, name: String) {
        val now = of(c, name)
        val file = File(dir(c), Shelf.filed(name) + ".json")
        if (now == Request(answer = now.answer)) AtomicFile(file).delete()
        else Shelf.put(file, now.json(name).toString().toByteArray())
    }

    // ── what is said about it ───────────────────────────────────────────────

    private fun voices(c: Context, name: String) =
        dir(c).listFiles { f -> f.name.startsWith(Shelf.filed(name)) && f.name.endsWith(".ogg") }.orEmpty().sortedBy { it.name }

    /** How many things said about this document are not written out yet. */
    fun unheard(c: Context, name: String) = voices(c, name).size

    /** What was said is not part of the request after all. */
    fun forget(c: Context, name: String) = voices(c, name).forEach { it.delete() }

    /** Something was said about a document. On the disk when this returns, and sent with the rest if [send]. */
    fun said(c: Context, name: String, voice: ByteArray?, send: Boolean) {
        if (voice != null && voice.size >= Desk.ENOUGH) {
            Shelf.put(File(dir(c), "${Shelf.filed(name)}-%015d.ogg".format(System.currentTimeMillis())), voice)
        }
        if (send) send(c, name) else Shelf.tell()
    }

    // ── to the laptop and back ──────────────────────────────────────────────

    /** Ask what is drafted. */
    fun send(c: Context, name: String) {
        val ready = unheard(c, name) > 0
        change(c, name) { if (ready || it.drafted) it.copy(sent = UUID.randomUUID().toString(), why = "") else it }
        Shelf.tell()
        Shelf.send(c)
    }

    /** It is a draft again, and whatever is answered to it now is not listened to. */
    fun recall(c: Context, name: String) = change(c, name) { it.copy(sent = null, why = "") }

    @Synchronized private fun waiting(c: Context) = every(c).filterValues { it.sent != null }.keys.toList()
    fun waits(c: Context) = waiting(c).isNotEmpty()

    @Volatile private var going = false

    /** Ask what waits. [over] is told when that is done, or cannot be. */
    fun go(c: Context, over: () -> Unit = {}) {
        val app = c.applicationContext
        if (!waits(app) || going) return over()
        going = true
        line.execute {
            try { away = !waiting(app).all { answer(app, it) } } finally { going = false }
            Shelf.tell()
            over()
        }
    }

    /** One request is asked, and what came of it kept. False if the laptop could not be reached. */
    private fun answer(c: Context, name: String): Boolean {
        val id = of(c, name).sent ?: return true
        // Only while it is still this one that is waited for.
        fun mine(next: (Request) -> Request) = change(c, name) { if (it.sent == id) next(it) else it }.also { Shelf.tell() }
        fun failed(why: String): Boolean { mine { it.copy(sent = null, why = why) }; return true }
        for (voice in voices(c, name)) {
            val heard = Desk.heard(c, voice.readBytes())
            if (of(c, name).sent != id) return true
            when (heard) {
                is Heard.Words -> { mine { it.copy(note = "${it.note} ${heard.text}".trim()) }; settle() }
                is Heard.Silence -> {}
                is Heard.Trouble -> return if (heard.reached) failed(heard.why) else false
            }
            voice.delete()
        }
        val going = of(c, name)
        if (going.sent != id) return true
        if (!going.drafted) return failed("Didn’t catch that")
        val read = Desk.asks(c, going)
        val finds = read.finds ?: return if (read.reached) failed(read.why!!) else false
        mine { it.answered(finds) }
        return true
    }
}
