package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Which of the two addresses to send the words to.
 *
 * The laptop is reachable twice over: on the tailnet from anywhere, and on the
 * house wire at home. Both work, but the tailnet was relaying
 * through Helsinki at 44ms while the same machine is 2ms away on the wire, and
 * a dictation waits for the round trip.
 *
 * The near address is therefore preferred whenever it answers, and the far one
 * is what everything falls back to. Never the other way around: a near address
 * that does not answer must cost nothing, because most of the time it
 * is not in the house.
 */
class NearTest {

    private val near = "http://10.0.0.250:8439"
    private val far = "http://100.64.0.32:8439"

    @Test fun `no near address means the far one`() {
        assertEquals(far, Near.pick("", far, answers = true))
    }

    @Test fun `a near address that answers is used`() {
        assertEquals(near, Near.pick(near, far, answers = true))
    }

    @Test fun `a near address that does not answer is not used`() {
        assertEquals(far, Near.pick(near, far, answers = false))
    }

    /** Off the network entirely: the far address is all there is. */
    @Test fun `no far address is still no far address`() {
        assertEquals("", Near.pick("", "", answers = false))
    }

    /**
     * Asking costs a connection attempt, so the answer is kept for a while.
     * Short enough that walking in the front door is noticed without a
     * restart, long enough that a burst of dictation asks once.
     */
    @Test fun `a fresh answer is reused`() {
        assertTrue(Near.fresh(asked = 1_000L, now = 1_000L + Near.REMEMBER - 1))
    }

    @Test fun `a stale answer is asked again`() {
        assertFalse(Near.fresh(asked = 1_000L, now = 1_000L + Near.REMEMBER))
    }

    /** Nothing has been asked yet, which is not the same as a "no". */
    @Test fun `never having asked is not fresh`() {
        assertFalse(Near.fresh(asked = 0L, now = 5_000L))
    }
}
