package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The waves under the words of another app's field lie on the words they were made for, or are
 * not there: never where a word was.
 *
 * The field here is a stand-in for what the helper service asks: letters 10 wide on lines 20
 * high, in a frame that shows four lines, which scrolls inside itself. It answers when the test
 * lets it, as another app does: some time after it was asked.
 */
class UnderlinesTest {
    private companion object { const val WIDE = 10; const val HIGH = 20 }

    private inner class Paper(var text: String, var frame: Box = Box(100, 400, 500, 400 + 4 * HIGH), var scrolled: Int = 0,
                              /** It says where its letters are. One that is not honest says where they would be if nothing had scrolled. */
                              val honest: Boolean = true) {
        var keys: Box? = Box(0, 1000, 600, 1400)
        var at = text.length
        var moved = 0
        /** The scroll it answers with: an app can say that its text changed before it has moved its letters. */
        var says: Int? = null

        private fun at(i: Int, lines: Int): Box? {
            val row = text.substring(0, i).count { it == '\n' }
            val column = i - (text.lastIndexOf('\n', i - 1) + 1)
            val top = frame.top + (row - lines) * HIGH
            val left = frame.left + column * WIDE
            return Box(left, top, left + if (text[i] == '\n') 0 else WIDE, top + HIGH).takeIf { top >= frame.top && top + HIGH <= frame.bottom }
        }

        /** Where a letter is on the screen, and where the field says it is. Null when it is not in view. */
        fun real(i: Int) = at(i, scrolled)
        fun said(i: Int) = at(i, if (honest) says ?: scrolled else 0)

        fun find(word: String) = text.indexOf(word).let { Find(it, it + word.length, word, listOf("x")) }
        fun field() = Field("app", "app 1 field", frame, text, at, keys, emptyList(), at, moved)
        fun seen(finds: List<Find>, at: Int) = Underlines.Seen(frame,
            finds.flatMap { find -> Underlines.lines((find.from until find.until).mapNotNull(::said), frame).map { find to it } },
            Underlines.inView(text, at, frame, ::said), Underlines.inView(text, text.length, frame, ::said))
    }

    private var paper = Paper("one teh two\nthree\nfour freind\nfive\n")
    private var shown: List<Pair<Find, Box>> = emptyList()
    private val coming = ArrayList<() -> Unit>()
    private val clock = ArrayList<Pair<Long, Runnable>>()
    private var time = 0L

    private val under = Underlines(
        where = { text, finds, at, done -> val seen = if (text == paper.text) paper.seen(finds, at) else null; coming += { done(seen) } },
        show = { all, _ -> shown = all },
        later = { after, what -> clock += time + after to what },
        never = { what -> clock.removeAll { it.second === what } })

    /** What was asked is answered. */
    private fun answered() { while (coming.isNotEmpty()) coming.removeAt(0)() }

    /** So much time goes by, and what was asked meanwhile is answered. */
    private fun after(ms: Long) {
        time += ms
        for (due in clock.filter { it.first <= time }) { clock.remove(due); due.second.run() }
        answered()
    }

    private fun want(vararg words: String, typed: Boolean = false) = under.want(paper.field(), words.map(paper::find), null, typed)

    /** Every wave lies on the word it was made for, as the field is now, and inside its frame. */
    private fun onWords() = shown.all { (find, box) -> box in Underlines.lines((find.from until find.until).mapNotNull(paper::real), paper.frame) }
    private fun under(word: String) = shown.filter { it.first.was == word }.map { it.second }

    @Test fun `a wave lies under its word`() {
        want("teh", "freind")
        assertTrue(shown.isEmpty())
        answered()
        assertEquals(listOf(Box(140, 400, 170, 420)), under("teh"))
        assertEquals(listOf(Box(150, 440, 210, 460)), under("freind"))
    }

    @Test fun `the field scrolls inside itself by a line, and the waves are gone at once and then under their words`() {
        want("teh", "freind"); answered()
        paper.scrolled = 1; paper.moved++
        want("teh", "freind")
        assertTrue("gone at once", shown.isEmpty())
        answered()
        // The first line is out of view, and the other word is a line higher.
        assertEquals(listOf(Box(150, 420, 210, 440)), under("freind"))
        assertTrue(under("teh").isEmpty() && onWords())
    }

    @Test fun `an answer that was on its way when the field scrolled is not drawn`() {
        want("teh", "freind"); answered()
        paper.moved++
        want("teh", "freind")
        // It is asked before it has scrolled, and answers after.
        paper.scrolled = 1; paper.moved++
        want("teh", "freind")
        answered()
        assertTrue("$shown", shown.isNotEmpty() && onWords())
    }

    @Test fun `a letter is typed before a wave, and it is gone at once and then under its word again`() {
        want("teh", "freind"); answered()
        paper.text = "x" + paper.text; paper.at = 1
        want("teh", "freind", typed = true)
        assertTrue("gone at once", shown.isEmpty())
        answered()
        assertEquals(listOf(Box(150, 400, 180, 420)), under("teh"))
        assertTrue(onWords())
    }

    @Test fun `an answer about the text as it read before is not drawn`() {
        want("teh"); answered()
        val old = paper.field() to paper.find("teh")
        under.want(old.first, listOf(old.second), null)
        paper.text = "xxxx" + paper.text
        want("teh", typed = true)
        answered()
        assertEquals(listOf(Box(180, 400, 210, 420)), under("teh"))
        assertTrue(shown.size == 1 && onWords())
    }

    @Test fun `a word that scrolled out of view has no wave, in the frame or outside it`() {
        paper.scrolled = 2
        want("teh", "freind"); answered()
        assertTrue(under("teh").isEmpty())
        assertEquals(listOf(Box(150, 400, 210, 420)), under("freind"))
        assertTrue(shown.all { (_, box) -> box.top >= paper.frame.top && box.bottom <= paper.frame.bottom })
    }

    @Test fun `letters that a field says are outside its frame get no wave`() {
        val frame = Box(100, 400, 500, 480)
        val inside = Box(100, 440, 130, 460)
        assertEquals(listOf(inside), Underlines.lines(listOf(Box(100, 440, 110, 460), Box(110, 440, 130, 460)), frame))
        assertTrue(Underlines.lines(listOf(Box(100, 480, 130, 500)), frame).isEmpty())
        assertTrue("half below", Underlines.lines(listOf(Box(100, 470, 130, 490)), frame).isEmpty())
        assertTrue("above", Underlines.lines(listOf(Box(100, 360, 130, 380)), frame).isEmpty())
        // A line that scrolled out above still touches the frame where the field has its edge, and nothing is to be seen of it.
        assertTrue("more than half above", Underlines.lines(listOf(Box(100, 350, 130, 410)), frame).isEmpty())
        assertTrue("half above", Underlines.lines(listOf(Box(100, 390, 130, 410)), frame).isEmpty())
        assertEquals("a little above", 1, Underlines.lines(listOf(Box(100, 395, 130, 415)), frame).size)
        // A word on two lines has a box on each.
        assertEquals(2, Underlines.lines(listOf(Box(480, 400, 490, 420), Box(100, 420, 110, 440)), frame).size)
    }

    @Test fun `the keyboard goes and the field moves down, and the waves are gone at once and then under their words`() {
        want("teh", "freind"); answered()
        paper.frame = Box(100, 700, 500, 700 + 4 * HIGH); paper.keys = null
        want("teh", "freind")
        assertTrue("gone at once", shown.isEmpty())
        answered()
        assertEquals(listOf(Box(140, 700, 170, 720)), under("teh"))
        assertTrue(onWords())
    }

    @Test fun `the field grows by a line, and the waves are gone at once and then under their words`() {
        want("teh", "freind"); answered()
        paper.frame = Box(100, 380, 500, 480)
        want("teh", "freind")
        assertTrue("gone at once", shown.isEmpty())
        answered()
        assertEquals(listOf(Box(140, 380, 170, 400)), under("teh"))
    }

    @Test fun `only the keyboard comes, and the waves are asked for again`() {
        paper.keys = null
        want("teh"); answered()
        paper.keys = Box(0, 1000, 600, 1400)
        want("teh")
        assertTrue("gone at once", shown.isEmpty())
        answered()
        assertTrue(shown.size == 1 && onWords())
    }

    @Test fun `an answer about another frame than the field has now is not drawn`() {
        val was = paper.frame
        want("teh"); answered()
        // The field has moved, and nothing has said so yet: it answers for where it is.
        paper.frame = Box(100, 700, 500, 780)
        under.want(paper.field().copy(box = was), listOf(paper.find("teh")), null)
        answered()
        assertTrue("$shown", shown.isEmpty())
    }

    @Test fun `an app that says its text changed before it moved its letters, and nothing after, is asked again`() {
        paper = Paper("one\ntwo\nthree teh\nfour")
        want("teh"); answered()
        // Enter at the end: a fifth line, and the field scrolls by one. It answers before it has.
        paper.text += "\n"; paper.at = paper.text.length; paper.scrolled = 1; paper.says = 0
        want("teh", typed = true)
        answered()
        paper.says = null
        assertFalse("the fault that is guarded against: it stands where the word was", onWords())
        after(Underlines.SOON)
        assertEquals(listOf(Box(160, 420, 190, 440)), under("teh"))
        assertTrue(onWords())
    }

    @Test fun `a field that says where letters would be if it had not scrolled gets no waves while it is scrolled`() {
        paper = Paper("one\ntwo\nthree teh\nfour", honest = false)
        want("teh"); answered()
        assertTrue(shown.size == 1 && onWords())
        // Enter at the end: a fifth line, and it scrolls by one. It says the word is where it was: a line too low.
        paper.text += "\n"; paper.at = paper.text.length; paper.scrolled = 1
        want("teh", typed = true)
        after(Underlines.SETTLED)
        assertTrue("found out: $shown", shown.isEmpty())
        // And from the first answer on, as long as not all of it is in view.
        paper.text += "five"; paper.at = paper.text.length
        want("teh", typed = true); answered()
        assertTrue(shown.isEmpty())
        // All of it is in view again: nothing is scrolled, and what it says is right.
        paper.text = "one\ntwo\nthree teh\nfour"; paper.at = paper.text.length; paper.scrolled = 0
        want("teh", typed = true); answered()
        assertTrue(shown.size == 1 && onWords())
    }

    @Test fun `a field that says where its letters are keeps its waves when it is scrolled, by typing or by a finger`() {
        paper = Paper("one\ntwo\nthree teh\nfour")
        want("teh"); answered()
        paper.text += "\n"; paper.at = paper.text.length; paper.scrolled = 1
        want("teh", typed = true)
        after(Underlines.SETTLED)
        assertEquals(listOf(Box(160, 420, 190, 440)), under("teh"))
        // A finger drags the text down again: the cursor is out of view, and nobody is typing.
        paper.scrolled = 0; paper.moved++
        want("teh")
        after(Underlines.SETTLED)
        assertEquals(listOf(Box(160, 440, 190, 460)), under("teh"))
        assertTrue(onWords())
    }

    @Test fun `the line the cursor is on, after a line break too`() {
        val frame = Box(0, 0, 100, 40)
        val letter = { i: Int -> Box(i * 10, 20, i * 10 + 10, 40).takeIf { i < 3 } }
        assertEquals(true, Underlines.inView("abc", 3, frame, letter))
        // After a line break the cursor is a line lower: below this frame.
        assertEquals(false, Underlines.inView("abc\n", 4, frame, letter))
        assertEquals(false, Underlines.inView("abcd", 4, frame, letter))
        assertNull("the letter is out of view above, and the cursor may not be", Underlines.inView("abcd\n", 5, frame, letter))
        assertNull(Underlines.inView("\n", 1, frame, letter))
    }

    @Test fun `nothing moved, and the waves stay while they are asked for again`() {
        want("teh", "freind"); answered()
        paper.at = 2
        want("teh", "freind")
        assertEquals("no blink when only the cursor moved", 2, shown.size)
        want("teh")
        assertEquals("one was fixed or kept", 1, shown.size)
        under.none()
        assertTrue(shown.isEmpty())
        answered(); after(Underlines.SETTLED)
        assertTrue("nothing that was asked comes back", shown.isEmpty())
    }
}
