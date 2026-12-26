package no.michelli.erle

import no.michelli.erle.Marks.Line.*
import no.michelli.erle.Marks.Look
import org.junit.Assert.*
import org.junit.Test

class MarksTest {
    private fun enter(text: String): String {
        val at = text.indexOf('|')
        val with = text.replace("|", "\n")
        val (from, to, put) = Marks.enter(with, at) ?: return with
        return with.replaceRange(from, to, put)
    }

    @Test fun `each line is known for what it is`() {
        val rows = Marks.rows("# Ask\n\nText\n- item\n12. twelfth\n> said\n```\n# not a heading\n```\n#tag")
        assertEquals(listOf(HEADING, GAP, TEXT, ITEM, ITEM, QUOTE, CODE, CODE, CODE, TEXT), rows.map { it.line })
        assertEquals(7, rows[2].start)
    }

    @Test fun `signs are told from words`() {
        val row = Marks.rows("Some **bold** and [[Plan|the plan]] and `a*b*c` 2*3*4").single()
        val words = row.bits.filter { it.look != Look.SIGN }.map { it.look to row.text.substring(it.start, it.end) }
        assertEquals(setOf(Look.BOLD to "bold", Look.LINK to "the plan", Look.CODE to "a*b*c"), words.toSet())
        assertEquals(setOf("**", "[[Plan|", "]]", "`"), row.bits.filter { it.look == Look.SIGN }.map { row.text.substring(it.start, it.end) }.toSet())
    }

    @Test fun `enter begins a paragraph, the next item, or a line of code`() {
        assertEquals("One.\n\n", enter("One.|"))
        assertEquals("# A\n\n", enter("# A|"))
        assertEquals("- a\n- ", enter("- a|"))
        assertEquals("9. a\n10. ", enter("9. a|"))
        assertEquals("- [x] a\n- [ ] ", enter("- [x] a|"))
        assertEquals("- a\n\n", enter("- a\n- |"))
        assertEquals("", enter("- |"))
        assertEquals("```\nx\n", enter("```\nx|"))
        assertEquals("On\n\ne.", enter("On|e."))
    }

    @Test fun `taking away one of the two breaks takes both`() {
        assertTrue(Marks.joined("a\nb", 2))
        assertFalse(Marks.joined("ab", 1))
        assertFalse(Marks.joined("a\n\nb", 2))
    }

    @Test fun `what is said goes after the paragraph the cursor is in`() {
        assertEquals("One.", Marks.near("One.\n\nTwo.", 2))
        assertEquals("One.", Marks.near("One.\n\nTwo.", 5))
        assertEquals("Two.", Marks.near("One.\n\nTwo.", 10))
        assertEquals("", Marks.near("", 0))
    }

    @Test fun `reading only what changed gives the same as reading it all`() {
        val random = java.util.Random(7)
        val bits = listOf("a", " ", "\n", "\n\n", "- ", "# ", "**b**", "```\n", "> ", "`c`", "1. ")
        var text = "# A\n\n- one\n- two\n\nText."
        repeat(3000) {
            val from = random.nextInt(text.length + 1)
            val to = minOf(text.length, from + random.nextInt(4))
            text = text.replaceRange(from, to, if (random.nextBoolean()) bits[random.nextInt(bits.size)] else "")
            if (text.length > 300) text = text.substring(0, 150)
            val step = Marks.rows(text)
            Marks.rows("something else entirely ```"); Marks.rows("")
            // From nothing, it is all read.
            assertEquals(text, Marks.rows(text), step)
            Marks.rows(text)
        }
    }
}
