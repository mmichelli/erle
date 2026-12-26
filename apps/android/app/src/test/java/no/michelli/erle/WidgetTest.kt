package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The home screen widget wears the same face as the floating button.
 *
 * It used to have its own three drawables and its own words, which meant two
 * places deciding what the live colour means. They drifted: the button learned that
 * resting is blue and the widget did not. The widget draws the same [Halo]
 * now, so there is one answer to what a colour means and one place it lives.
 *
 * The widget is also what the button stopped doing. The button follows the
 * cursor and is gone when no field has focus, so dictating something to the
 * clipboard needed a home, and this is a control on the home screen where
 * nothing is focused by definition.
 */
class WidgetTest {

    @Test fun `resting is the resting colour, not the live one`() {
        assertEquals(Halo.Mood.WAITING, Widget.moodOf(Recorder.Companion.State.IDLE))
    }

    @Test fun `recording is the one thing in the live colour`() {
        assertEquals(Halo.Mood.LISTENING, Widget.moodOf(Recorder.Companion.State.LISTENING))
    }

    @Test fun `waiting on the laptop reads as working, not as listening`() {
        assertEquals(Halo.Mood.WORKING, Widget.moodOf(Recorder.Companion.State.SENDING))
    }

    /** Every state maps to something, and no two states look the same. */
    @Test fun `the three states are three different faces`() {
        val faces = Recorder.Companion.State.values().map { Widget.moodOf(it) }
        assertEquals(faces.size, faces.toSet().size)
    }
}
