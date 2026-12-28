package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AskingTest {
    private val text = "Friday is fine and I might be about ten minutes late"

    private fun find(text: String, was: String, vararg offers: String) = text.indexOf(was).let { Find(it, it + was.length, was, offers.toList()) }
    private fun mark(text: String, words: String) = text.indexOf(words).let { Mark(it, it + words.length) }
    private fun Fixed.marked() = words.map { text.substring(it.start, it.end) }

    /** The text with the answer in it, and what is asked. */
    private fun put(text: String, finds: List<Find>, marks: List<Mark> = emptyList()) = Asking.put(text, Asking.answer(finds, marks))

    @Test fun `the number when there are mistakes, and the pencil when there are none`() {
        fun above(text: String? = "Hi", found: Int = 0, mood: Halo.Mood = Halo.Mood.WAITING, editor: Boolean = true) = Asking.above(text, found, mood, editor)
        assertEquals(Asking.Above.PENCIL, above())
        assertEquals(Asking.Above.PENCIL, above(mood = Halo.Mood.GONE))
        assertEquals(Asking.Above.NUMBER, above(found = 2))
        assertEquals(Asking.Above.NUMBER, above(found = 2, editor = false))
        assertEquals(Asking.Above.NOTHING, above(editor = false))
        assertEquals(Asking.Above.NOTHING, above(text = " "))
        assertEquals(Asking.Above.NOTHING, above(text = null))
        assertEquals(Asking.Above.NOTHING, above(found = 2, mood = Halo.Mood.LISTENING))
    }

    @Test fun `a field that comes back with the same words is the same field`() {
        val was = Field("app", "app 1 name", Box(0, 0, 9, 9), "We meet", 7, null, emptyList())
        assertTrue(Asking.same(was, was.copy(text = "We met")))
        assertTrue(Asking.same(was, was.copy(id = "app 2 name")))
        assertFalse(Asking.same(was, was.copy(id = "app 2 name", text = "")))
        assertFalse(Asking.same(was, was.copy(app = "other", id = "other 1 name")))
        assertFalse(Asking.same(was, null))
    }

    @Test fun `what is asked, by what was drawn and said`() {
        val marks = listOf(Mark(0, 6))
        assertEquals(Asking.Next.Ask(marks, "shorter"), Asking.next(1, marks, " shorter "))
        assertEquals(Asking.Next.Ask(emptyList(), "shorter"), Asking.next(0, emptyList(), "shorter"))
        assertEquals(Asking.Next.Ask(marks, ""), Asking.next(1, marks, ""))
        assertEquals(Asking.Next.Read, Asking.next(0, emptyList(), " "))
        assertTrue(Asking.next(1, emptyList(), "") is Asking.Next.Again)
    }

    @Test fun `only the words that differ are changed`() {
        val (all, asks) = put(text, listOf(find(text, "might be about ten minutes late", "might be ten minutes late, sorry")), listOf(mark(text, "about ten minutes late")))
        assertEquals("Friday is fine and I might be ten minutes late, sorry", all.text)
        assertEquals(listOf("ten minutes late, sorry"), all.marked())
        assertEquals(text, all.before)
        assertTrue(asks.isEmpty())
    }

    @Test fun `what was not marked is left alone, and what reaches out of the marks is asked`() {
        val marks = listOf(mark(text, "about ten"))
        val (all, asks) = put(text, listOf(find(text, "fine", "great"), find(text, "ten minutes", "half an hour")), marks)
        assertEquals(text, all.text)
        assertEquals(listOf("ten minutes"), asks.map { it.was })
        assertTrue(Asking.answer(listOf(find(text, "fine", "great")), marks).empty)
        assertTrue(Asking.answer(listOf(find(text, "fine", "fine")), emptyList()).empty)
    }

    @Test fun `words that are left out take a space with them`() {
        for ((was, now) in listOf("Friday " to "is fine and I might be about ten minutes late", "about" to "Friday is fine and I might be ten minutes late",
                "late" to "Friday is fine and I might be about ten minutes")) {
            val (all, _) = put(text, listOf(find(text, was, "")))
            assertEquals(now, all.text)
            assertEquals(text, all.turned(all.words[0]).text)
        }
    }

    @Test fun `several at once, and the questions stay by their words`() {
        val finds = listOf(find(text, "Friday", "Saturday"), find(text, "fine", "good", "great"), find(text, "about", ""), find(text, "ten", "five"), find(text, "late", "late, sorry"))
        val (all, asks) = put(text, finds)
        assertEquals("Saturday is fine and I might be five minutes late, sorry", all.text)
        assertEquals(listOf("Saturday", "five", "", "late, sorry"), all.marked())
        assertEquals(listOf(12 to "fine"), asks.map { it.start to it.was })
    }

    @Test fun `a paragraph is moved, with what was changed in it`() {
        val text = "One is here.\n\nTwo is there.\n\nThree."
        val move = find(text, "One is here.").copy(to = text.length)
        val (all, _) = put(text, listOf(move, find(text, "here", "near"), find(text, "there", "far")))
        assertEquals("Two is far.\n\nThree.\n\nOne is near.", all.text)
        assertEquals(listOf("far", "One is near.", "near"), all.marked())
        assertEquals(text, all.before)
    }

    @Test fun `an emoji beside a change is not cut`() {
        val text = "Fine \uD83D\uDE00"
        assertEquals("Fine \uD83D\uDE03", put(text, listOf(find(text, text, "Fine \uD83D\uDE03"))).first.text)
    }

    @Test fun `the laptop says whether it has an editor, and silence changes nothing`() {
        fun on(reply: Laptop.Reply, was: Boolean) = Editor.on(reply, was)
        assertTrue(on(Laptop.Reply.Body("""{"editor":{"model":"m","at":"here"}}"""), false))
        assertFalse(on(Laptop.Reply.Body("""{"editor":null}"""), true))
        for (was in listOf(true, false)) assertEquals(was, on(Laptop.Reply.Failed("", reached = false), was))
        assertFalse(on(Laptop.Reply.Failed("", code = 404), true))
        assertTrue(on(Laptop.Reply.Failed("", code = 403), true))
    }
}
