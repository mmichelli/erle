package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PlacesTest {
    private fun around(text: String, word: String) = text.indexOf(word).let { Places.around(text, it, it + word.length) }
    private fun Places.Around.it() = words.substring(from, to)

    @Test fun `a word is shown in its own sentence`() {
        val text = "We had no milk. Their is a teacher. She left.\n\nAnother line."
        assertEquals("Their is a teacher.", around(text, "Their").words)
        assertEquals("Their", around(text, "Their").it())
        assertEquals("Another line.", around(text, "line").words)
        assertEquals("We had no milk.", around(text, "We").words)
    }

    @Test fun `the sign of an item is not shown, and a long sentence is cut at its words`() {
        assertEquals("teh milk", around("- teh milk", "teh").words)
        val long = "one two three four five six seven eight nine ten eleven teh " + "and so on ".repeat(20)
        val near = around(long, "teh")
        assertEquals("teh", near.it())
        assertTrue(near.words.startsWith("…") && near.words.endsWith("…") && near.words.length < 125)
        assertTrue(near.words.trim('…').split(' ').all { it in long.split(' ') })
    }

    @Test fun `it finds with any capitals or the same, anywhere or a whole word`() {
        val text = "The other Theme, the end: the"
        fun at(caps: Boolean, whole: Boolean) = Places.of(text, "the", caps, whole).map { it.first }
        assertEquals(listOf(0, 5, 10, 17, 26), at(caps = false, whole = false))
        assertEquals(listOf(5, 17, 26), at(caps = true, whole = false))
        assertEquals(listOf(0, 17, 26), at(caps = false, whole = true))
        assertEquals(listOf(0..1), Places.of("aaa", "aa", true, false))
        assertEquals(emptyList<IntRange>(), Places.of(text, "", false, false))
        assertEquals(listOf(4), Places.of("bl\u00e5 \u00c5 ", "\u00e5", false, true).map { it.first })
    }

    @Test fun `all are replaced in one step, and each can be taken back`() {
        val text = "a cat, a cat"
        val (now, puts) = Places.replaced(text, Places.of(text, "a", false, true), "the")
        assertEquals("the cat, the cat", now)
        val changes = Changes.of(listOf(Step(text, 0, false, puts)), now)
        assertEquals(listOf(Change(0, "a", "the", false), Change(9, "a", "the", false)), changes)
    }

    @Test fun `what was found is listed by kind, in the order of the text, and who did it is not`() {
        fun find(at: Int, slip: Slip, cards: Boolean = false) = Find(at, at + 1, "x", listOf("y"), slip = slip, cards = if (cards) listOf(null, null) else emptyList())
        val kinds = Finds.kinds(listOf(find(1, Slip.MARKS), find(2, Slip.SPELLING), find(3, Slip.GRAMMAR, true), find(4, Slip.WHO), find(5, Slip.DOUBT, true), find(6, Slip.SPELLING)))
        assertEquals(listOf("Spelling" to listOf(2, 6), "Mixed up" to listOf(3), "Punctuation" to listOf(1), "Are you sure?" to listOf(5)), kinds.map { (kind, all) -> kind to all.map { it.start } })
    }
}
