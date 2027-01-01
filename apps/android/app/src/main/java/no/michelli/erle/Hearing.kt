package no.michelli.erle

import java.net.InetSocketAddress
import java.net.Socket
import java.net.URI
import java.util.concurrent.ExecutionException
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

/**
 * Who turns something said into words: the laptop when it can be reached, and otherwise the phone.
 * Nobody is asked to choose.
 *
 * For words that come back to this phone. Nothing is typed on the laptop for it, so the phone may
 * hear it again when the laptop went away without an answer.
 *
 * Nothing here knows about Android, so it is tried without a phone.
 */
class Hearing(
    /** Whether the phone can do it at all: a recogniser on the phone itself, with the language. */
    private val able: () -> Boolean,
    /** Asked with true while an answer is waited for: then it is how it is now. */
    private val near: (Boolean) -> Boolean,
    private val laptop: (ByteArray) -> Heard,
    /** Null if it could not, or is not sure it heard all of it. */
    private val phone: (ByteArray) -> String?,
    private val clock: () -> Long,
    private val every: Long = 3000,
) {
    private val failed = Failed<Int>(clock)

    fun hear(voice: ByteArray): Heard {
        if (!able()) return laptop(voice)
        if (!near(false)) here(voice)?.let { return it }
        val said = unless({ !near(true) }, every, GONE) { laptop(voice) }
        return (if (said.away || said is Heard.Trouble && said.deaf) here(voice) else null) ?: said
    }

    private fun here(voice: ByteArray): Heard? {
        val which = voice.contentHashCode()
        if (failed.lately(which)) return null
        return phone(voice)?.let { Heard.Words(it) }.also { if (it == null) failed.add(which) }
    }

    companion object {
        val GONE = Heard.Trouble("Your laptop didn’t answer", reached = false)
    }
}

/** What the phone could not do is not tried again at once: it would end the same way. */
class Failed<K>(private val clock: () -> Long) {
    private val at = HashMap<K, Long>()
    @Synchronized fun add(what: K) { at[what] = clock() }
    @Synchronized fun lately(what: K): Boolean {
        at.values.removeAll { clock() - it >= REST }
        return what in at
    }

    private companion object { const val REST = 60_000L }
}

/**
 * The answer of [ask], or [lost] when it is [gone] before there is one, looked at twice. An answer
 * that comes after that is nobody's.
 */
fun <T> unless(gone: () -> Boolean, every: Long, lost: T, ask: () -> T): T {
    val answer = FutureTask(ask)
    Thread(answer).start()
    while (true) try {
        return answer.get(every, TimeUnit.MILLISECONDS)
    } catch (e: TimeoutException) {
        if (gone() && gone() && !answer.isDone) return lost
    } catch (e: ExecutionException) {
        throw e.cause ?: e
    }
}

/**
 * Whether the laptop is there, found out while somebody is still talking, so that nobody waits for
 * it afterwards. Only a door is knocked on: nothing is sent, not the key either.
 */
object Reach {
    private const val KNOCK = 2500
    private const val THERE = 5_000L
    private const val AWAY = 20_000L

    private class Look(val base: String, val began: Long) { val task = FutureTask { knock(base) } }
    private var last: Look? = null

    /** Begin to find out. */
    @Synchronized private fun look(base: String, fresh: Boolean): Look {
        val now = System.nanoTime() / 1_000_000
        last?.takeIf { it.base == base }?.let {
            if (!it.task.isDone) return it
            if (!fresh && now - it.began < (if (it.task.get()) THERE else AWAY)) return it
        }
        return Look(base, now).also { last = it; Thread(it.task).start() }
    }

    fun begin(base: String) { look(base, false) }

    /** Not for the main thread: it can take as long as [KNOCK]. [fresh] is not what was so a moment ago. */
    fun near(base: String, fresh: Boolean = false): Boolean = look(base, fresh).task.get()

    private fun knock(base: String): Boolean = try {
        val to = URI(base)
        val port = if (to.port > 0) to.port else if (to.scheme == "https") 443 else 80
        Socket().use { it.connect(InetSocketAddress(to.host.trim('[', ']'), port), KNOCK) }
        true
    } catch (e: Exception) { false }
}
