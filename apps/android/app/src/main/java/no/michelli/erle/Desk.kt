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

    /** Less than this is a slip of the thumb. The service has the same limit. */
    private const val ENOUGH = 2000

    /** For a field on this phone: the words come back, and nothing is typed on the laptop. */
    fun heard(c: Context, voice: ByteArray?) = send(c, "/transcribe", voice)

    /** For the laptop: typed into whatever window has focus there. */
    fun typed(c: Context, voice: ByteArray?) = send(c, "/say", voice)

    /** Whether the laptop answers and takes the key. Words that are none are typed nowhere. */
    fun answers(c: Context): Heard =
        read(Laptop.ask(Near.where(c), "/type", Config.key(c), ByteArray(0), "text/plain; charset=utf-8", WAIT))

    private fun send(c: Context, path: String, voice: ByteArray?): Heard {
        if (!Config.ready(c)) return Heard.Trouble("Open Erle and set the address and the key")
        if (voice == null) return Heard.Trouble("The microphone recorded nothing")
        if (voice.size < ENOUGH) return Heard.Silence("Too short. Hold it a moment longer.")
        return read(Laptop.ask(Near.where(c), path, Config.key(c), voice, "application/octet-stream", WAIT))
    }

    fun read(r: Laptop.Reply): Heard = when (r) {
        is Laptop.Reply.Failed -> Heard.Trouble(r.why, r.reached)
        is Laptop.Reply.Body -> {
            val said = Json.field(r.text, "text")
            when {
                said == null -> Heard.Trouble("The laptop sent a reply this cannot read")
                said.isBlank() -> Heard.Silence("Nothing was heard")
                else -> Heard.Words(said)
            }
        }
    }
}
