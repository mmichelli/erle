package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class PlaceTest {
    private val screen = Box(0, 100, 1000, 2000)
    private val keys = Box(0, 1300, 1000, 2000)
    private fun at(field: Box, buttons: List<Box> = emptyList(), keys: Box? = this.keys) = Place.of(field, keys, screen, buttons, 100, 180, 10)

    @Test fun `above the start of the field, away from Send`() {
        val field = Box(150, 1150, 850, 1290)
        assertEquals(10 to 1040, at(field, listOf(Box(870, 1150, 980, 1290))))
    }

    @Test fun `higher when it would lie on a button`() =
        assertEquals(10 to 890, at(Box(150, 1150, 850, 1290), listOf(Box(0, 1000, 200, 1100))))

    @Test fun `in the corner over the keyboard when the field fills the screen`() =
        assertEquals(890 to 1190, at(Box(0, 200, 1000, 2000)))

    @Test fun `on the screen when the field is at the top of it`() =
        assertEquals(10 to 100, at(Box(0, 100, 1000, 200)))
}
