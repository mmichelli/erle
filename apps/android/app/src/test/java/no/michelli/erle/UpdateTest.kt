package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** When an update waits, and when there is a row about it. */
class UpdateTest {
    private val now = 100 * Update.DAY
    private fun row(ready: Boolean = true, allowed: Boolean = true, asks: Boolean = false, days: Double = 0.0) =
        Update.row(ready, allowed, asks, now - (days * Update.DAY).toLong(), now)

    @Test fun `nothing is said about an update that goes by itself`() {
        assertNull(row())
        assertNull(row(ready = false))
        assertNull("a bad network is not a message", row(ready = false, days = 2.9))
        assertNull("it is not here yet, so there is nothing to allow", row(ready = false, allowed = false))
    }

    @Test fun `the writer is needed to allow it, or to say yes to Android`() {
        assertEquals(Update.Row.ALLOW, row(allowed = false))
        assertEquals(Update.Row.ASK, row(asks = true))
        assertEquals("the switch comes before the question", Update.Row.ALLOW, row(allowed = false, asks = true))
        assertEquals("the download would not help", Update.Row.ALLOW, row(allowed = false, days = 9.0))
    }

    @Test fun `after three days of trying it is the download`() {
        assertEquals(Update.Row.DOWNLOAD, row(days = 3.1))
        assertEquals(Update.Row.DOWNLOAD, row(ready = false, days = 3.1))
    }

    @Test fun `it waits while something is in use, and for a while after`() {
        var speaking = false
        Middle.watch(this) { speaking }
        assertFalse("a program that was only just started for this has nothing in the middle", Middle.busy(1000))
        speaking = true
        assertTrue(Middle.busy(1000))
        speaking = false
        Middle.touched(2000)
        assertTrue(Middle.busy(2000 + Middle.STILL - 1))
        assertFalse(Middle.busy(2000 + Middle.STILL))
        Middle.window(true, 3000)
        assertTrue("a page is on the screen, however long", Middle.busy(3000 + 10 * Middle.STILL))
        Middle.window(false, 4000)
        assertTrue(Middle.busy(5000))
        assertFalse(Middle.busy(4000 + Middle.STILL))
        speaking = true
        Middle.leave(this)
        assertFalse("what is gone is not in use", Middle.busy(4000 + Middle.STILL))
    }
}
