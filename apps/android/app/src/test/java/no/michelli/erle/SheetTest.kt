package no.michelli.erle

import org.junit.Assert.*
import org.junit.Test
import kotlin.random.Random

class SheetTest {
    private val sheet = Sheet("Plan", "One.\n", "One.\n")

    @Test fun `what is typed waits until it is on the laptop`() {
        val typed = sheet.typed("One. Two.")
        assertFalse(sheet.waiting)
        assertTrue(typed.waiting)
        assertEquals("One. Two.\n", typed.now)
        val done = typed.sending("a").landed("One. Two.\n\nDesk.\n")
        assertFalse(done.waiting)
        assertEquals("One. Two.\n\nDesk.", done.page)
    }

    @Test fun `what is typed while it is on its way is sent after it`() {
        val on = sheet.typed("One. Two.").sending("a").typed("One. Two. Three.")
        assertEquals("the same is sent again under the same name", "a", on.sending("b").once)
        val done = on.landed("One. Two.\n\nDesk.\n")
        assertEquals("One. Two.\n", done.base)
        assertEquals("One. Two. Three.\n", done.now)
        assertTrue(done.waiting)
        assertEquals("b", done.sending("b").once)
    }

    @Test fun `a note that is read never takes the place of words not sent`() {
        val typed = sheet.typed("Mine.")
        assertEquals(typed, typed.read("Theirs.\n"))
        assertEquals("Theirs.", sheet.read("Theirs.\n").page)
    }

    @Test fun `the properties are not on the page and stay in the note`() {
        val note = Sheet("a", "---\ntags: x\n---\n\n# Ask\n", "---\ntags: x\n---\n\n# Ask\n")
        assertEquals("# Ask", note.page)
        assertEquals("---\ntags: x\n---\n\n# Ask more\n", note.typed("# Ask more").now)
        assertEquals("", Sheet.front("---\nnot closed"))
    }

    @Test fun `opening a note and typing nothing changes nothing`() {
        for (note in listOf("", "a", "a\n", "a\n\n\n", "---\nx: 1\n---\n", "# A\n\ntext\n"))
            assertEquals(note, Sheet("n", note, note).let { it.typed(it.page) }.now)
    }

    @Test fun `only the lines the laptop does not have are lighter`() {
        assertEquals(listOf(6 until 10), sheet.lighter("One.\n\nTwo."))
    }

    @Test fun `the smallest change is made, so the cursor stays`() {
        assertEquals(Triple(5, 5, "wo t"), Sheet.change("one three", "one two three"))
        assertNull(Sheet.change("a", "a"))
        for ((a, b) in listOf("aa" to "aaa", "" to "x", "abc" to "", "abcabc" to "abc")) {
            val (from, to, text) = Sheet.change(a, b)!!
            assertEquals(b, a.replaceRange(from, to, text))
        }
    }

    @Test fun `a name that was typed can be the name of a file`() {
        assertEquals("Work/Plan", Sheet.named(" Work / Plan "))
        assertEquals("What next", Sheet.named("What: next"))
        assertEquals("hidden", Sheet.named(".hidden"))
        assertEquals("", Sheet.named(" / . "))
    }

    @Test fun `a note with Windows line breaks keeps them`() {
        val note = Sheet("a", "", "").read("One\r\n\r\nTwo\r\n")
        assertEquals("One\n\nTwo", note.page)
        assertEquals("One\r\n\r\nThree\r\n", note.typed("One\n\nThree").let { it.there(it.now) })
        assertEquals(note, note.typed(note.page))
    }

    @Test fun `what was written in a note that is gone is sent as a new one`() {
        val note = Sheet("a", "One\n", "One\nTwo\n").sending("x").gone()
        assertEquals("" to "One\nTwo\n", note.base to note.now)
        assertTrue(note.waiting && note.sent == null)
    }

    @Test fun `a key typed while a change from the laptop was on its way takes nothing away`() {
        val was = "One\n\nTwo\n\nThree"
        assertEquals("One\n\nTwo\n\nThree!\n\nFour", Sheet.both(was, "One\n\nTwo\n\nThree!", "$was\n\nFour"))
        assertEquals("Zero\n\nOne\n\nTwo!\n\nThree", Sheet.both(was, "One\n\nTwo!\n\nThree", "Zero\n\n$was"))
        assertEquals("One!\n\nTwo\n\nThree, there", Sheet.both(was, "One!\n\nTwo\n\nThree", "$was, there"))
        assertEquals("X", Sheet.both("a", "a", "X"))
    }

    @Test fun `the same change at both places is made once`() {
        assertEquals("One two", Sheet.both("One", "One two", "One two"))
        assertEquals("Won", Sheet.both("One", "Won", "Won"))
    }

    /** Every sign stands once in [was], so that one that is lost, doubled or moved can be seen. */
    @Test fun `two changes at once lose nothing, whatever they are`() {
        val old = ('a'..'z').map { it.toString() } + listOf("\uD83D\uDE00", "\uD83D\uDE01", "\uD83D\uDE02", "\n")
        val chance = Random(7)
        fun signs(text: String) = text.codePoints().toArray().map { String(Character.toChars(it)) }
        fun changed(from: List<String>, new: List<String>): List<String> {
            val start = chance.nextInt(from.size + 1)
            val end = start + chance.nextInt(minOf(4, from.size - start) + 1)
            return from.take(start) + new.take(chance.nextInt(4)) + from.drop(end)
        }
        repeat(20_000) {
            val was = old.shuffled(chance).take(chance.nextInt(9))
            val mine = changed(was, listOf("A", "B", "C"))
            val theirs = changed(was, listOf("1", "2", "3"))
            val both = signs(Sheet.both(was.joinToString(""), mine.joinToString(""), theirs.joinToString("")))
            val case = "$was, $mine, $theirs: $both"
            assertEquals(case, both.distinct(), both)
            assertEquals(case, mine - was.toSet(), both.filter { it in "ABC" })
            assertEquals(case, theirs - was.toSet(), both.filter { it in "123" })
            assertEquals(case, was.filter { it in mine && it in theirs }, both.filter { it in was && it in mine && it in theirs })
        }
    }

    @Test fun `a change does not go through the middle of a character`() {
        assertEquals(Triple(1, 3, "\uD83D\uDE01"), Sheet.change("a\uD83D\uDE00b", "a\uD83D\uDE01b"))
    }

    @Test fun `an accepted suggestion is the editor's until something is typed with it`() {
        val one = sheet.accepted("Won.")
        assertTrue(one.sending("a").sentEdited)
        assertTrue("two in a row", one.accepted("Won!").sending("a").sentEdited)
        assertFalse(one.typed("Won. Two.").sending("a").sentEdited)
        assertFalse(sheet.typed("One. Two.").accepted("Won. Two.").sending("a").sentEdited)
        val on = sheet.typed("One. Two.").sending("a").accepted("Won. Two.")
        assertFalse("what is on its way was typed", on.sentEdited)
        assertTrue(on.landed(null).sending("b").sentEdited)
    }
}
