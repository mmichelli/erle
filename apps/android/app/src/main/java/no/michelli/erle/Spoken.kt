package no.michelli.erle

import android.content.Context
import android.os.Handler

/** Something said, the place it was said for, and why it ended if nobody pressed. */
class Said<P>(val voice: ByteArray, val into: P, val why: String) {
    /** Put its words in by the first of [ways] that works. False if none does, or another place is [here] now: they are not for that one. */
    fun lands(here: P, vararg ways: () -> Boolean) = into == here && ways.any { it() }
}

/**
 * What the laptop has not answered yet. One at a time and oldest first, tried again while the
 * laptop is out of reach. None of it is dropped: with its place gone, or refused, it goes into the
 * day's document. Only silence and what is too long do not.
 *
 * All of it but [hear] is on the main thread. Nothing here knows about Android, so it is tried
 * without a phone.
 */
class Spoken<P>(
    private val hear: (ByteArray) -> Heard,
    private val aside: (() -> Unit) -> Unit,
    /** On the main thread, after so many milliseconds. */
    private val later: (Long, () -> Unit) -> Unit,
    private val shelve: (ByteArray) -> Unit,
    /** The place that words would go to now. */
    private val here: () -> P,
    /** What came of one. If the laptop was away it still waits, or was shelved and nothing [waits]. */
    private val came: (Heard, Said<P>) -> Unit,
) {
    private val said = ArrayDeque<Said<P>>()
    private var asking = false
    private var turn = 0

    val waits get() = said.isNotEmpty()

    fun say(voice: ByteArray, why: String = "") {
        said.addLast(Said(voice, here(), why))
        ask()
    }

    /** Nobody is waiting for the words any more. */
    fun shelve() {
        while (waits) shelve(said.removeFirst().voice)
    }

    private fun ask() {
        turn++      // what was to be tried later is tried now
        if (asking) return
        val next = said.firstOrNull() ?: return
        asking = true
        aside {
            val heard = hear(next.voice)
            later(0) { answered(next, heard) }
        }
    }

    private fun answered(one: Said<P>, heard: Heard) {
        asking = false
        if (said.firstOrNull() !== one) return ask()        // shelved meanwhile
        if (heard.away) {
            if (one.into != here()) shelve() else again()
            came(heard, one)
            return
        }
        said.removeFirst()
        if (heard is Heard.Trouble && heard.unheard) shelve(one.voice)
        came(heard, one)
        ask()
    }

    private fun again() {
        val mine = turn
        later(AGAIN) { if (turn == mine) ask() }
    }

    companion object {
        const val AGAIN = 3000L

        fun <P> on(c: Context, ui: Handler, here: () -> P, came: (Heard, Said<P>) -> Unit) = Spoken(
            { Desk.heard(c, it) }, { Thread(it).start() }, { wait, run -> ui.postDelayed(run, wait) }, { Shelf.today(c, it) }, here, came)
    }
}
