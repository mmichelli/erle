package no.michelli.erle

import android.content.Context
import java.net.HttpURLConnection
import java.net.URL

/**
 * The laptop is in two places at once, and one of them is closer.
 *
 * On the tailnet it answers from anywhere, which is what a pocket needs. On the
 * house network it answers in a few milliseconds, where the tailnet may be
 * relaying through another country. A dictation waits for
 * that round trip, so at home it is worth taking the short way.
 *
 * The rule is only ever an improvement: the near address is used when it
 * answers, and everything falls back to the far one. A near address that has
 * gone away costs one failed connection, not a lost sentence.
 */
object Near {

    /** How long an answer is trusted before asking again, in milliseconds. */
    const val REMEMBER = 30_000L

    /** How long to wait for the near address before deciding it is not here. */
    private const val PATIENCE = 600

    @Volatile private var asked = 0L
    @Volatile private var answered = false
    @Volatile private var about = ""

    /** Which address to use. */
    fun pick(near: String, far: String, answers: Boolean): String =
        if (near.isNotEmpty() && answers) near else far

    /** Is an answer from [asked] still worth using at [now]? */
    fun fresh(asked: Long, now: Long): Boolean =
        asked != 0L && now - asked < REMEMBER

    /**
     * Where the words go.
     *
     * Call this off the main thread: deciding may involve opening a socket.
     */
    fun where(c: Context): String {
        val far = Config.host(c)
        val near = Config.near(c)
        if (near.isEmpty()) return far
        return pick(near, far, answers(near))
    }

    /**
     * Forget what was decided.
     *
     * For the moment the address itself changes, when the remembered answer is
     * about somewhere else and waiting for it to go stale would be a puzzle.
     */
    fun forget() {
        asked = 0L
        about = ""
    }

    private fun answers(near: String): Boolean {
        val now = System.currentTimeMillis()
        if (near == about && fresh(asked, now)) return answered
        answered = reachable(near)
        asked = now
        about = near
        return answered
    }

    /**
     * Does anything answer there?
     *
     * Any reply at all counts, including a refusal. The question is whether the
     * laptop is on this network, and a 404 from it answers that as well as a
     * 200 does. Only silence means it is not here.
     */
    private fun reachable(near: String): Boolean {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(near).openConnection() as HttpURLConnection).apply {
                requestMethod = "HEAD"
                connectTimeout = PATIENCE
                readTimeout = PATIENCE
                useCaches = false
            }
            conn.responseCode > 0
        } catch (x: Exception) {
            false
        } finally {
            conn?.disconnect()
        }
    }
}
