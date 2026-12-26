package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class HaloTest {
    @Test fun `the clock in the middle`() {
        assertEquals("0:00", Halo.clock(0))
        assertEquals("0:09", Halo.clock(9))
        assertEquals("2:00", Halo.clock(120))
    }
}
