package no.michelli.erle

import android.content.Context
import android.os.SystemClock
import org.json.JSONArray
import org.json.JSONObject

/** What came of one thing said. */
sealed class Heard {
    data class Words(val text: String) : Heard()
    data class Silence(val why: String) : Heard()
    /** [reached] is false when nothing answered at the far end, and [sent] when it cannot have the recording either. [unheard] is a recording that is to be kept: it was refused, and may be taken later. */
    data class Trouble(val why: String, val reached: Boolean = true, val unheard: Boolean = false, val sent: Boolean = true,
                       /** [deaf]: the laptop is there, and has nothing to listen with. */
                       val deaf: Boolean = false) : Heard()

    /** The laptop is out of reach, and may be back. */
    val away get() = this is Trouble && !reached
}

/** One recording to the laptop. Which of the two is asked says where the words land. */
object Desk {
    /** The laptop has to hear it and tidy it, and the first time may have to load a model. */
    private const val WAIT = 90_000

    /** A model on the laptop itself can take minutes. A little more than the laptop gives it. */
    private const val READS = 260_000

    /** Less than this is a slip of the thumb. The service has the same limit. */
    const val ENOUGH = 2000

    private const val TOO_LONG = 413

    /** There is no laptop, and the phone cannot do it. */
    const val ALONE = "Connect to your laptop first"

    /** The phone listens, and has not the language, or did not hear all of it. */
    private const val UNSURE = "Your phone couldn’t write that down"

    /** For a field on this phone: the words come back, and nothing is typed on the laptop. */
    fun heard(c: Context, voice: ByteArray?): Heard {
        if (voice == null || voice.size < ENOUGH) return send(c, "/transcribe", voice)
        return hearing(c.applicationContext).hear(voice)
    }

    /** Whether the laptop answers. Without one there is nobody to wait for. */
    fun near(c: Context, fresh: Boolean = false) = Config.ready(c) && Reach.near(Config.host(c), fresh)

    /** One for all of the app: it knows what the phone could not do a moment ago. */
    private var hearing: Hearing? = null
    @Synchronized private fun hearing(c: Context) = hearing ?: Hearing(
        { Ears.able(c) }, { near(c, it) }, { send(c, "/transcribe", it) }, { Ears.hear(c, it) }, SystemClock::elapsedRealtime,
    ).also { hearing = it }

    /** For the laptop: typed into whatever window has focus there. */
    fun typed(c: Context, voice: ByteArray?): Heard {
        if (voice == null || voice.size < ENOUGH || !Config.ready(c) || !Ears.able(c)) return send(c, "/say", voice)
        val host = Config.host(c)
        if (!Reach.near(host)) return Heard.Trouble("Couldn’t connect to ${Laptop.where(host)}", reached = false, sent = false)
        return unless({ !Reach.near(host, fresh = true) }, 3000, Hearing.GONE) { send(c, "/say", voice) }
    }

    /** Whether the laptop answers and takes the key, and whose it is. Words that are none are typed nowhere. */
    fun answers(c: Context): Heard {
        val reply = Laptop.ask(Config.host(c), "/type", Config.key(c), ByteArray(0), "text/plain; charset=utf-8", WAIT)
        val guest = reply is Laptop.Reply.Failed && reply.error == Laptop.NOT_YOURS
        if (guest || reply is Laptop.Reply.Body) Config.saveGuest(c, guest)
        return if (guest) Heard.Silence("") else read(reply)
    }

    /** What the editor said of a text, and what to say about it: that it is nothing, or why there is no answer. */
    class Suggested(val finds: List<Find>?, val why: String?, val reached: Boolean = true)

    /** What the laptop's editor suggests about [text]. */
    fun suggests(c: Context, text: String): Suggested {
        if (!Config.ready(c)) return Suggested(null, ALONE)
        return read(text, Laptop.ask(Config.host(c), "/edit", Config.key(c), text.toByteArray(), "text/plain; charset=utf-8", READS))
    }

    /** What it suggests when it is asked about the marks on a text. */
    fun asks(c: Context, request: Request): Suggested {
        if (!Config.ready(c)) return Suggested(null, ALONE)
        val text = request.text
        fun at(place: Int) = text.codePointCount(0, place)
        val marks = JSONArray(request.marks.map { JSONObject().put("start", at(it.start)).put("end", at(it.end)).put("to", it.to?.let(::at)) })
        val body = JSONObject().put("text", text).put("marks", marks).put("note", request.note).toString().toByteArray()
        val began = SystemClock.elapsedRealtime()
        val read = read(text, Laptop.ask(Config.host(c), "/ask", Config.key(c), body, "application/json", READS))
        // It was reached and never answered. Asking the same again would take as long.
        return if (SystemClock.elapsedRealtime() - began >= READS) Suggested(read.finds, read.why) else read
    }

    private fun read(text: String, reply: Laptop.Reply): Suggested {
        if (reply is Laptop.Reply.Failed) return Suggested(null, reply.why, reply.reached)
        val all = try { Finds.edits(text, (reply as Laptop.Reply.Body).text) } catch (e: Exception) { return Suggested(null, "The editor didn’t answer") }
        return Suggested(all, if (all.isEmpty()) "No suggestions" else null)
    }

    private fun send(c: Context, path: String, voice: ByteArray?): Heard {
        if (voice == null) return Heard.Trouble("Couldn’t record anything")
        if (voice.size < ENOUGH) return Heard.Silence("That was too short")
        // Not as if it were out of reach: nobody is coming back, so it is kept and not waited for.
        if (!Config.ready(c)) return Heard.Trouble(if (Ears.there(c)) UNSURE else ALONE, unheard = true, sent = false)
        return read(Laptop.ask(Config.host(c), path, Config.key(c), voice, "application/octet-stream", WAIT), typed = path == "/say")
    }

    /**
     * What an answer means. What was to be [typed] there may have been, so it is kept only when the laptop
     * says that it was not heard. What was to come back is kept whatever refused it, but for one that is
     * too long: it would be refused the same way each time it was sent. For a guest the day's note is
     * in a folder of their own.
     */
    fun read(r: Laptop.Reply, typed: Boolean = true): Heard = when (r) {
        is Laptop.Reply.Failed -> Heard.Trouble(r.why, r.reached, if (typed) r.error == Laptop.NOT_HEARD else r.reached && r.code != TOO_LONG, r.sent, r.deaf)
        is Laptop.Reply.Body -> {
            val said = Json.field(r.text, "text")
            when {
                said == null -> Heard.Trouble("Something went wrong on your laptop", unheard = !typed)
                said.isBlank() -> Heard.Silence("Didn’t catch that. Try again")
                else -> Heard.Words(said)
            }
        }
    }
}
