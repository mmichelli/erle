package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class ChangesTest {
    /** A page that is changed as [Page] does it. */
    private class Paged(var text: String) {
        val steps = mutableListOf<Step>()
        fun type(now: String) { steps += Step(text, 0, false); text = now }
        fun put(vararg words: Pair<String, String>) {
            var now = text
            var from = 0
            val puts = words.map { (was, right) -> now.indexOf(was, from).let { at -> now = now.replaceRange(at, at + was.length, right); from = at + right.length; Put(at, was, right) } }
            steps += Step(text, 0, false, puts)
            text = now
        }
        fun all() = Changes.of(steps, text)
        fun said() = all().map { "${it.was}>${it.now}" }
        fun back(one: Change) { steps += Step(text, 0, false, listOf(Put(one.start, one.now, one.was))); text = text.replaceRange(one.start, one.end, one.was) }
    }

    @Test fun `each word that was put right is listed where it stands now, and typing is not`() {
        val page = Paged("I was runing becuase")
        page.put("runing" to "running", "becuase" to "because")
        page.type("So I was running because")
        page.type("So I was running because of it")
        assertEquals(listOf(Change(9, "runing", "running"), Change(17, "becuase", "because")), page.all())
    }

    @Test fun `taken back in any order, the text is what it was`() {
        for (order in listOf(listOf(0, 0, 0), listOf(2, 1, 0), listOf(1, 1, 0))) {
            val page = Paged("teh cat adn teh dog")
            page.put("teh" to "the", "adn" to "and", "teh" to "the")
            for (at in order) page.back(page.all()[at])
            assertEquals("teh cat adn teh dog", page.text)
            assertEquals(emptyList<String>(), page.said())
        }
    }

    @Test fun `a word changed twice is one change, and so is a sentence over words that were changed`() {
        val page = Paged("The windw was broken.")
        page.put("windw" to "window")
        page.put("window" to "pane")
        assertEquals(listOf("windw>pane"), page.said())
        page.put("The pane was broken" to "Tom broke the pane")
        assertEquals(listOf("The windw was broken>Tom broke the pane"), page.said())
    }

    @Test fun `what was typed in a change goes with it, and what was typed over is gone`() {
        val page = Paged("a teh b")
        page.put("teh" to "the")
        page.type("a tahe b")
        assertEquals(listOf("teh>tahe"), page.said())
        page.type("nothing")
        assertEquals(emptyList<String>(), page.said())
    }

    @Test fun `words that are not all that differs are taken for typing`() {
        assertEquals(emptyList<Change>(), Changes.of(listOf(Step("one two", 0, false, listOf(Put(0, "one", "1")))), "1 two three"))
    }
}
