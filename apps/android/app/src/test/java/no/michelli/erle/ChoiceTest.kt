package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class ChoiceTest {
    private val text = "teh cat adn dog"
    private val teh = Find(0, 3, "teh", listOf("the"))
    private val adn = Find(8, 11, "adn", listOf("and"))
    private val choice = Choice()

    @Test fun `what is on offer stays when a check finds something nearer, until the cursor moves`() {
        assertEquals(teh, choice.near(text, listOf(teh), null, 15))
        assertEquals(teh, choice.near(text, listOf(teh, adn), teh, 15))
        assertEquals(adn, choice.near(text, listOf(teh, adn), teh, 14))
    }

    @Test fun `it stays with its words when something is written above them elsewhere`() {
        fun down(find: Find) = find.copy(start = find.start + 5, end = find.end + 5)
        choice.near(text, listOf(teh), null, 15)
        assertEquals(down(teh), choice.near("New.\n$text", listOf(teh, adn).map(::down), teh, 20))
    }

    @Test fun `one that is no longer found is not offered`() {
        choice.near(text, listOf(teh), null, 15)
        assertEquals(adn, choice.near(text, listOf(adn), teh, 15))
        assertEquals(null, choice.near(text, emptyList(), teh, 15))
    }

    @Test fun `going through them, the one on offer stays, and then the next, and round again`() {
        val all = listOf(teh, adn)
        assertEquals(teh, choice.through(all, all, teh, 5))
        assertEquals(adn, choice.through(all, all, null, 5))
        assertEquals(teh, choice.through(all, all, null, 12))
        assertEquals(null, choice.through(emptyList(), emptyList(), teh, 0))
    }
}
