package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

/** When a segment is cut and whether it is sent. */
class DetectorTest {

    private val loud = 0.4f
    private val quiet = 0.01f

    @Test fun `quiet on its own never cuts`() {
        val d = Detector()
        var at = 0f
        repeat(200) { at += 0.05f; assertEquals(Detector.Cut.NONE, d.hear(quiet, at)) }
    }

    @Test fun `speech still going does not cut`() {
        val d = Detector()
        var at = 0f
        repeat(40) { at += 0.05f; assertEquals(Detector.Cut.NONE, d.hear(loud, at)) }
    }

    @Test fun `a sentence then a pause is sent`() {
        val d = Detector()
        var at = 0f
        var cut = Detector.Cut.NONE
        repeat(20) { at += 0.05f; d.hear(loud, at) }        // a second of speech
        repeat(40) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = d.hear(quiet, at) }
        assertEquals(Detector.Cut.SHIP, cut)
    }

    @Test fun `the pause has to be a real one`() {
        val d = Detector()
        var at = 0f
        repeat(20) { at += 0.05f; d.hear(loud, at) }
        // A second of quiet is a breath, not the end of a thought.
        repeat(20) { at += 0.05f; assertEquals(Detector.Cut.NONE, d.hear(quiet, at)) }
    }

    @Test fun `a cough is cut and thrown away`() {
        val d = Detector()
        var at = 0f
        var cut = Detector.Cut.NONE
        repeat(4) { at += 0.05f; d.hear(loud, at) }          // 200ms, under the floor
        repeat(40) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = d.hear(quiet, at) }
        assertEquals(Detector.Cut.DROP, cut)
    }

    @Test fun `a long stretch is cut before it runs away`() {
        val d = Detector()
        var at = 0f
        var cut = Detector.Cut.NONE
        var when_ = 0f
        repeat(400) {
            at += 0.05f
            if (cut == Detector.Cut.NONE) {
                cut = d.hear(loud, at)
                if (cut != Detector.Cut.NONE) when_ = at
            }
        }
        assertEquals(Detector.Cut.SHIP, cut)
        assertEquals(15f, when_, 0.1f)
    }

    @Test fun `it starts again after a cut`() {
        val d = Detector()
        var at = 0f
        repeat(20) { at += 0.05f; d.hear(loud, at) }
        repeat(40) { at += 0.05f; d.hear(quiet, at) }
        var cut = Detector.Cut.NONE
        repeat(20) { at += 0.05f; d.hear(loud, at) }
        repeat(40) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = d.hear(quiet, at) }
        assertEquals(Detector.Cut.SHIP, cut)
    }

    @Test fun `one pause does not cut twice`() {
        val d = Detector()
        var at = 0f
        repeat(20) { at += 0.05f; d.hear(loud, at) }
        var cuts = 0
        repeat(200) { at += 0.05f; if (d.hear(quiet, at) != Detector.Cut.NONE) cuts++ }
        assertEquals(1, cuts)
    }
}

/**
 * The floating button waits five seconds, far longer than the detector does by itself. Thinking mid-sentence is
 * the point of the thing, and being cut off while working out how to say
 * something is worse than waiting a few seconds longer for the words to go.
 * Two was tried and it is a pause, not an ending.
 *
 * The number lives in Bubble, so this reads it from there rather than
 * repeating it: a test that constructs its own two seconds goes on passing
 * while the app does something else, which is what happened when this was
 * written the first time.
 */
class DetectorPatienceTest {

    private val loud = 0.4f
    private val quiet = 0.01f
    private fun button() = Detector(hang = Bubble.HANG, most = Bubble.MOST)

    @Test fun `four seconds of thinking does not end it`() {
        val button = button()
        var at = 0f
        repeat(20) { at += 0.05f; button.hear(loud, at) }
        repeat(80) { at += 0.05f; assertEquals(Detector.Cut.NONE, button.hear(quiet, at)) }
    }

    @Test fun `the same pause ends it when nobody asks for patience`() {
        val plain = Detector()
        var at = 0f
        repeat(20) { at += 0.05f; plain.hear(loud, at) }
        var cut = Detector.Cut.NONE
        repeat(40) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = plain.hear(quiet, at) }
        assertEquals(Detector.Cut.SHIP, cut)
    }

    @Test fun `it does stop, once the pause is really a pause`() {
        val button = button()
        var at = 0f
        repeat(20) { at += 0.05f; button.hear(loud, at) }
        var cut = Detector.Cut.NONE
        repeat(160) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = button.hear(quiet, at) }
        assertEquals(Detector.Cut.SHIP, cut)
    }

    @Test fun `carrying on after thinking keeps it one recording`() {
        // Speak, think for four seconds, speak again. One thought, not two.
        val button = button()
        var at = 0f
        var cuts = 0
        repeat(20) { at += 0.05f; if (button.hear(loud, at) != Detector.Cut.NONE) cuts++ }
        repeat(80) { at += 0.05f; if (button.hear(quiet, at) != Detector.Cut.NONE) cuts++ }
        repeat(20) { at += 0.05f; if (button.hear(loud, at) != Detector.Cut.NONE) cuts++ }
        assertEquals(0, cuts)
    }

    @Test fun `a long dictation is not cut off mid word`() {
        // Fifteen seconds is the detector's own limit. A paragraph into a text field
        // has to be allowed to run.
        val button = button()
        var at = 0f
        var cut = Detector.Cut.NONE
        repeat(600) { at += 0.05f; if (cut == Detector.Cut.NONE) cut = button.hear(loud, at) }
        assertEquals(Detector.Cut.NONE, cut)
    }
}
