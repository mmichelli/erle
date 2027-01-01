package no.michelli.erle

import android.content.Context

/**
 * What listens for a note, for the page that asks in lines ([Lines]). On a phone it is the
 * recorder, which Android starts. Where there is no microphone something stands in for it.
 */
interface Listens {
    /** Why it cannot listen now, as the word for it and a sentence to show, or null. */
    fun cannot(c: Context): Pair<String, String>?
    /** Nothing is open, and nothing is being put away. */
    val idle: Boolean
    /** It is open for this note. */
    fun hears(name: String): Boolean
    fun start(c: Context, name: String, near: String)
    /** What was said goes to the shelf ([Shelf.say]), which keeps it until it is in the note. */
    fun stop(c: Context)
    /** How loud it is, from 0 to 1. */
    val level: Float
}

/** The phone's microphone: the recorder, as the page in Kotlin uses it. */
object Microphone : Listens {
    override fun cannot(c: Context) = when {
        !Mic.allowed(c) -> "no microphone" to "Erle needs the microphone first"
        // Neither a laptop nor the phone's own speech: nobody would ever hear it.
        !Config.hears(c) -> "nobody hears" to Desk.ALONE
        else -> null
    }
    override val idle get() = Recorder.state == Recorder.Companion.State.IDLE
    override fun hears(name: String) = Recorder.hears(name)
    override fun start(c: Context, name: String, near: String) = Recorder.toggle(c, Recorder.Companion.Into(name, near))
    override fun stop(c: Context) = Recorder.toggle(c)
    override val level get() = Widget.level
}

/**
 * No microphone: an emulator, or a test. Nothing is recorded. What it hands the shelf when it
 * stops is kept, sent and heard as a recording is, so all but the microphone is the real thing.
 */
class StandIn : Listens {
    /** Why it cannot, if it is to refuse. */
    @Volatile var why: Pair<String, String>? = null
    @Volatile private var into: Pair<String, String>? = null
    @Volatile override var level = 0f

    override fun cannot(c: Context) = why
    override val idle get() = into == null
    override fun hears(name: String) = into?.first == name
    override fun start(c: Context, name: String, near: String) { into = name to near }
    override fun stop(c: Context) {
        val (name, near) = into ?: return
        Shelf.say(c, name, near, ByteArray(Desk.ENOUGH) { 1 })
        into = null
    }
}
