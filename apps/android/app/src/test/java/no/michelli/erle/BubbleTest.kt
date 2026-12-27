package no.michelli.erle

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * When the floating button is on screen.
 *
 * It used to be always, which is a button sitting over whatever you are
 * reading for the whole day in order to be useful for the few seconds you are
 * typing. It now follows the cursor: there when a field has focus, gone when
 * there is not one.
 *
 * Two rules that are not obvious. It must never disappear while it is
 * recording, because focus moves for all sorts of reasons and a button that
 * vanishes mid-sentence takes the sentence with it. And without the
 * accessibility service there is no way to know whether anything is focused,
 * so the honest answer is to show it always rather than never.
 */
class BubbleTest {

    @Test fun `a focused field is what it is for`() {
        assertTrue(Bubble.wanted(focused = true, mood = Halo.Mood.WAITING, watching = true))
    }

    @Test fun `nothing focused, nothing to type into`() {
        assertFalse(Bubble.wanted(focused = false, mood = Halo.Mood.WAITING, watching = true))
    }

    /** Focus moves for all sorts of reasons. Losing it must not lose the words. */
    @Test fun `it does not vanish while it is listening`() {
        assertTrue(Bubble.wanted(focused = false, mood = Halo.Mood.LISTENING, watching = true))
    }

    @Test fun `nor while the laptop is still working on it`() {
        assertTrue(Bubble.wanted(focused = false, mood = Halo.Mood.WORKING, watching = true))
    }

    /**
     * No accessibility service means no way to know what is focused. Showing
     * it always is wrong sometimes; showing it never is wrong always.
     */
    @Test fun `without the service to watch, it stays where it was`() {
        assertTrue(Bubble.wanted(focused = false, mood = Halo.Mood.WAITING, watching = false))
    }

    @Test fun `a dead far end still hides when there is no field`() {
        assertFalse(Bubble.wanted(focused = false, mood = Halo.Mood.GONE, watching = true))
    }

    @Test fun `it goes with the keyboard, but not while it has something to do`() {
        fun wanted(mood: Halo.Mood, watching: Boolean = true) = Bubble.wanted(focused = true, mood = mood, watching = watching, keys = false)
        assertFalse(wanted(Halo.Mood.WAITING))
        assertFalse(wanted(Halo.Mood.GONE))
        assertTrue(wanted(Halo.Mood.LISTENING))
        assertTrue(wanted(Halo.Mood.WORKING))
        assertTrue(wanted(Halo.Mood.WAITING, watching = false))
    }

    @Test fun `hidden in this app, but not while it is listening`() {
        assertFalse(Bubble.wanted(focused = true, mood = Halo.Mood.WAITING, watching = true, hidden = true))
        assertTrue(Bubble.wanted(focused = true, mood = Halo.Mood.LISTENING, watching = true, hidden = true))
    }
}
