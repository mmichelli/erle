package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class WorkingTest {
    private fun scene(since: Float, still: Boolean = false) = Working.scene(since, still)

    @Test fun `the microphone gives way to writing at once`() {
        assertEquals(Working.Scene(1f, 0f, 0f), scene(0f))
        assertEquals(Working.Scene(0f, 1f, 0f), scene(.3f))
    }

    @Test fun `the bird comes only when the wait is long, and stays`() {
        assertEquals(0f, scene(Working.LONG).bird)
        assertEquals(Working.Scene(0f, 0f, 1f), scene(Working.LONG + 1))
        assertEquals(Working.Scene(0f, 0f, 1f), scene(600f))
    }

    @Test fun `with animations off nothing changes`() {
        for (since in listOf(0f, 1f, 60f)) assertEquals(Working.Scene(0f, 1f, 0f), scene(since, still = true))
    }
}
