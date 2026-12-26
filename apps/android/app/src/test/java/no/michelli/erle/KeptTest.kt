package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * What a wizard step keeps when you leave it.
 *
 * The address used to be saved in one place only: inside the "Try it" handler.
 * Typing it and pressing Next threw it away without saying so, and the app
 * screen then reported "Cannot reach Erle at " with nothing after "at",
 * because the stored value was the empty string.
 *
 * Leaving a step now keeps what is in the field. The rules are here rather
 * than in the activity so they can be stated and checked.
 */
class KeptTest {

    @Test fun `what was typed is what is kept`() {
        assertEquals("laptop.example:8437",
                     Kept.of("laptop.example:8437", ""))
    }

    /**
     * Emptying a field is not the same as asking for the address to be
     * forgotten. A cleared box and Next would otherwise wipe a working setup
     * on the way past a step somebody was only reading.
     */
    @Test fun `an empty field leaves the saved address alone`() {
        assertNull(Kept.of("", "100.64.0.32:8437"))
    }

    @Test fun `a field of spaces is an empty field`() {
        assertNull(Kept.of("   ", "100.64.0.32:8437"))
    }

    /** The box is filled with what is already stored, so this is the common case. */
    @Test fun `unchanged text is not written again`() {
        assertNull(Kept.of("100.64.0.32:8437", "100.64.0.32:8437"))
    }

    @Test fun `stray whitespace is not part of an address`() {
        assertEquals("100.64.0.32:8437", Kept.of("  100.64.0.32:8437  ", ""))
    }

    /**
     * The point of the fix. An address that cannot be reached is still the
     * address that was meant, and it is the one most likely to be typing:
     * setting up before the far end is running is the normal case, not the
     * odd one.
     */
    @Test fun `an address that never answered is still kept`() {
        assertEquals("laptop.example:8437",
                     Kept.of("laptop.example:8437", "100.64.0.12:8437"))
    }
}
