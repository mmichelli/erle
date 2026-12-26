package no.michelli.erle

import kotlin.math.abs
import kotlin.random.Random
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HaloTest {
    @Test fun `the clock in the middle`() {
        assertEquals("0:00", Halo.clock(0))
        assertEquals("0:09", Halo.clock(9))
        assertEquals("2:00", Halo.clock(120))
    }

    @Test fun `however it bends, the line meets itself and stays inside its room`() {
        val round = 2 * Math.PI.toFloat()
        for (seed in 0..200) {
            val form = Halo.Form(Random(seed))
            for (time in listOf(0f, 1.7f, 900f)) {
                assertEquals(form.bend(0f, time), form.bend(round, time), 0.01f)
                for (i in 0..60) {
                    assertTrue(abs(form.bend(i * round / 60, time)) <= 1.001f)
                    assertTrue(form.ink(i * round / 60, time) in 0f..1.001f)
                }
            }
        }
        // The widest ring, bent as far as it goes with all its ink: still inside the view.
        assertTrue(0.70f + Halo.BEND + Halo.THICKEN + 0.02f < 1f)
    }

    @Test fun `two recordings do not bend alike`() {
        val angles = List(30) { it * 0.2f }
        assertNotEquals(angles.map { Halo.Form(Random(1)).bend(it, 0f) }, angles.map { Halo.Form(Random(2)).bend(it, 0f) })
    }
}
