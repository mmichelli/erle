package no.michelli.erle

import android.content.Context
import android.os.SystemClock
import org.json.JSONObject

/** Whether the laptop has an AI editor on. Asked now and then, and remembered in between. */
object Editor {
    private const val WAIT = 10_000
    private const val RARELY = 10 * 60_000L
    private const val AGAIN = 60_000L

    private var next = 0L
    private var of = ""

    /** Ask, if it is time to. [changed] is told if the answer is another one, off the main thread. */
    @Synchronized fun look(c: Context, changed: () -> Unit) {
        val host = Config.host(c)
        val key = Config.key(c)
        val now = SystemClock.elapsedRealtime()
        if (!Config.ready(c) || of == "$host $key" && now < next) return
        of = "$host $key"
        next = now + AGAIN
        Thread {
            val reply = Laptop.ask(host, "/editor", key, "{}".toByteArray(), "application/json", WAIT)
            // Another laptop may have been chosen meanwhile.
            if (host != Config.host(c) || key != Config.key(c)) return@Thread
            if (reply is Laptop.Reply.Body) synchronized(this) { next = SystemClock.elapsedRealtime() + RARELY }
            val was = Config.editor(c)
            val on = on(reply, was)
            if (on != was) { Config.saveEditor(c, on); changed() }
        }.start()
    }

    /** What [reply] says of it. No answer leaves it as it [was], and an Erle that doesn't know the question has none. */
    fun on(reply: Laptop.Reply, was: Boolean): Boolean = when (reply) {
        is Laptop.Reply.Body -> try { !JSONObject(reply.text).isNull("editor") } catch (e: Exception) { was }
        is Laptop.Reply.Failed -> was && reply.code != 404
    }
}
