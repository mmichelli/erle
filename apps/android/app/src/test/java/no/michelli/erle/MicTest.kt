package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Two numbers come out of the microphone and they are not interchangeable.
 *
 * One is for deciding and one is for drawing. The detector's threshold is a
 * fraction of full scale, so what it is given must be a fraction of full
 * scale. The ring wants something perceptual instead, square rooted and
 * boosted, because raw amplitude spends most of its range on volumes nobody
 * produces and speech would barely move the edge.
 *
 * They were the same call. The floating button handed the drawing number to
 * the detector, so a threshold meaning amplitude eighteen hundred meant
 * amplitude thirty six instead: below the noise in any room. It never saw
 * silence and so it never stopped, which is exactly what was found by standing
 * still and saying nothing for five seconds.
 */
class MicTest {

    /** A quiet room, roughly. Well under speech, well over nothing. */
    private val quiet = 200

    /** Ordinary speech into a phone. */
    private val talking = 9000

    @Test fun `the deciding number is a fraction of full scale`() {
        assertEquals(0.5f, Mic.loudness(16384), 0.001f)
        assertEquals(1f, Mic.loudness(32768), 0.001f)
        assertEquals(0f, Mic.loudness(0), 0.001f)
    }

    /** The bug, stated as a test. */
    @Test fun `a quiet room is quiet to the detector`() {
        assertTrue("a quiet room read as speech, so it would never stop",
                   Mic.loudness(quiet) < Detector.SPEECH)
    }

    @Test fun `talking is speech to the detector`() {
        assertTrue(Mic.loudness(talking) > Detector.SPEECH)
    }

    @Test fun `the drawing number would have called that quiet room speech`() {
        // Why the two must not be the same call. This is not a bug in `shown`;
        // it is right for a ring and wrong for a threshold.
        assertTrue(Mic.shown(quiet) > Detector.SPEECH)
    }

    @Test fun `the drawing number uses most of its range on speech`() {
        // The point of it: ordinary talking should move the ring a long way,
        // not sit near the bottom of the scale.
        assertTrue(Mic.shown(talking) > 0.6f)
        assertTrue(Mic.shown(talking) <= 1f)
    }

    @Test fun `neither goes outside nought and one`() {
        for (amp in listOf(0, 1, 200, 9000, 32767, 99999)) {
            assertTrue(Mic.loudness(amp) in 0f..1f)
            assertTrue(Mic.shown(amp) in 0f..1f)
        }
    }

    @Test fun `silence is silence to both`() {
        assertEquals(0f, Mic.loudness(0), 0.0001f)
        assertEquals(0f, Mic.shown(0), 0.0001f)
    }
}
