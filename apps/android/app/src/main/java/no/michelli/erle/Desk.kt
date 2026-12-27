package no.michelli.erle

import android.content.Context

/** What came of one thing said. */
sealed class Heard {
    data class Words(val text: String) : Heard()
    data class Silence(val why: String) : Heard()
    /** [reached] is false when nothing answered at the far end. */
    data class Trouble(val why: String, val reached: Boolean = true) : Heard()
}

/** One recording to the laptop. Which of the two is asked says where the words land. */
object Desk {
    /** The laptop has to hear it and tidy it, and the first time may have to load a model. */
    private const val WAIT = 90_000

    /** A model on the laptop itself can take minutes. A little more than the laptop gives it. */
    private const val READS = 260_000

    /** Less than this is a slip of the thumb. The service has the same limit. */
    const val ENOUGH = 2000

    /** For a field on this phone: the words come back, and nothing is typed on the laptop. */
    fun heard(c: Context, voice: ByteArray?) = send(c, "/transcribe", voice)

    /** For the laptop: typed into whatever window has focus there. */
    fun typed(c: Context, voice: ByteArray?) = send(c, "/say", voice)

    /** Whether the laptop answers and takes the key. Words that are none are typed nowhere. */
    fun answers(c: Context): Heard =
        read(Laptop.ask(Config.host(c), "/type", Config.key(c), ByteArray(0), "text/plain; charset=utf-8", WAIT))

    /** What the editor said of a text, and what to say about it: that it is nothing, or why there is no answer. */
    class Suggested(val finds: List<Find>?, val why: String?, val reached: Boolean = true)

    /** What the laptop's editor suggests about [text]. */
    fun suggests(c: Context, text: String): Suggested {
        val reply = Laptop.ask(Config.host(c), "/edit", Config.key(c), text.toByteArray(), "text/plain; charset=utf-8", READS)
        if (reply is Laptop.Reply.Failed) return Suggested(null, when (reply.error) {
            "no editor" -> "Suggestions are off on the laptop"
            "no sign-in" -> "The laptop is not signed in to its model"
            "" -> reply.why
            "editor" -> "The editor did not answer"
            else -> reply.error.replaceFirstChar { it.uppercase() }
        }, reply.reached)
        val all = try { Finds.edits(text, (reply as Laptop.Reply.Body).text) } catch (e: Exception) { return Suggested(null, "The editor did not answer") }
        return Suggested(all, if (all.isEmpty()) "Nothing to change" else null)
    }

    private fun send(c: Context, path: String, voice: ByteArray?): Heard {
        if (!Config.ready(c)) return Heard.Trouble("No laptop set")
        if (voice == null) return Heard.Trouble("Nothing recorded")
        if (voice.size < ENOUGH) return Heard.Silence("Too short")
        return read(Laptop.ask(Config.host(c), path, Config.key(c), voice, "application/octet-stream", WAIT))
    }

    fun read(r: Laptop.Reply): Heard = when (r) {
        is Laptop.Reply.Failed -> Heard.Trouble(r.why, r.reached)
        is Laptop.Reply.Body -> {
            val said = Json.field(r.text, "text")
            when {
                said == null -> Heard.Trouble("Unreadable answer from the laptop")
                said.isBlank() -> Heard.Silence("Nothing heard")
                else -> Heard.Words(said)
            }
        }
    }
}
