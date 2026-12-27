package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Test

class FindsTest {
    private fun found(vararg all: Triple<Int, Int, String>) =
        """{"found":[${all.joinToString { """{"start":${it.first},"end":${it.second},"offers":["${it.third}"]}""" }}]}"""

    @Test fun `each line is asked about once, without its sign, and code not at all`() {
        assertEquals(listOf("Plan", "one", "two"), Finds.lines("# Plan\n\n- one\n- two\n- one\n\n```\nx\n```\n"))
    }

    @Test fun `an answer is put back on its line, counted past a character that is two`() {
        val lines = listOf("A \uD83D\uDE00 teh", "and becuase")
        // Characters: 'A', ' ', the face, ' ', then teh is 4..7. The next line begins at 9.
        val known = Finds.answer(lines, found(Triple(4, 7, "the"), Triple(13, 20, "because")))
        assertEquals(listOf("teh"), known.getValue(lines[0]).map { it.was })
        val text = "- A \uD83D\uDE00 teh\n- and becuase"
        val all = Finds.on(text, known, emptySet())
        assertEquals(listOf("teh", "becuase"), all.map { text.substring(it.start, it.end) })
    }

    @Test fun `what is kept, unfinished, in code or a small letter in a list is left alone`() {
        fun on(text: String, at: IntRange, offer: String, kept: Set<String> = emptySet(), typing: Int = -1): Int {
            val line = Finds.lines(text)
            return Finds.on(text, Finds.answer(line, found(Triple(at.first, at.last + 1, offer))), kept, typing).size
        }
        assertEquals(1, on("so teh", 3..5, "the"))
        assertEquals(0, on("so teh", 3..5, "the", kept = setOf("teh")))
        assertEquals(0, on("so teh", 3..5, "the", typing = 6))
        assertEquals(0, on("so `teh`", 4..6, "the"))
        assertEquals(0, on("- milk", 0..3, "Milk"))
        assertEquals(1, on("milk", 0..3, "Milk"))
    }

    @Test fun `the one at the cursor is offered, or the last one before it on the line`() {
        val text = "teh cat adn dog\nteh end"
        val all = listOf(Find(0, 3, "teh", listOf()), Find(8, 11, "adn", listOf()), Find(16, 19, "teh", listOf()))
        assertEquals(0, Finds.near(text, all, 2)?.start)
        assertEquals(8, Finds.near(text, all, 14)?.start)
        assertEquals(16, Finds.near(text, all, 23)?.start)
        assertEquals(null, Finds.near("x\ny", listOf(Find(0, 1, "x", listOf())), 3))
    }

    @Test fun `what was found stays with its words while the text around them changes`() {
        val finds = listOf(Find(0, 3, "teh", listOf("the")), Find(8, 11, "adn", listOf("and")))
        assertEquals(listOf(finds[1].copy(start = 12, end = 15)), Finds.still("teh cat adn", "the big cat adn", finds))
        assertEquals(finds, Finds.still("teh cat adn", "teh cat adn dog", finds.take(1)) + finds[1])
    }

    @Test fun `the editor counts characters, and gives a reason`() {
        val told = """{"suggestions": [{"sort": "query", "start": 2, "end": 5, "why": "Which?", "offers": []}]}"""
        assertEquals(listOf(Find(3, 6, "cat", emptyList(), "Which?")), Finds.edits("\uD83D\uDE00 cat", told))
    }

    @Test fun `the editor suggests about running text only`() {
        val text = "# A big plan\n\nA big river.\n\n- a big list\n\n> a big quote\n\n```\na big code\n```"
        val all = Regex("big").findAll(text).map { Find(it.range.first, it.range.last + 1, "big", listOf("wide")) }.toList()
        assertEquals(listOf("A big river.", "- a big list"), Finds.prose(text, all).map { f -> Marks.rows(text).first { f.start in it.start..it.end }.text })
    }

    @Test fun `all that is sure is put right at once, and any one of them can be the writer's again`() {
        fun find(text: String, was: String, to: String, sure: Boolean = true) = text.indexOf(was).let { Find(it, it + was.length, was, listOf(to), sure = sure) }
        val text = "I dont no wich won"
        val finds = listOf(find(text, "wich", "which"), find(text, "dont", "don't"), find(text, "no", "know"), find(text, "won", "one", sure = false))
        val all = Finds.fixed(text, finds)
        fun reads(all: Fixed) = all.words.map { all.text.substring(it.start, it.end) }
        assertEquals("I don't know which won", all.text)
        assertEquals(listOf("don't", "know", "which"), reads(all))
        val one = all.turned(all.words[1])
        assertEquals("I don't no which won", one.text)
        assertEquals(listOf("don't", "no", "which"), reads(one))
        assertEquals(all, one.turned(one.words[1]))
        // And one that was asked about.
        val more = one.with(find(one.text, "won", "one"), "one")
        assertEquals("I don't no which one", more.text)
        assertEquals(listOf("don't", "no", "which", "one"), reads(more))
        assertEquals(text, Finds.fixed(text, finds.filterNot { it.sure }).text)
    }
}
