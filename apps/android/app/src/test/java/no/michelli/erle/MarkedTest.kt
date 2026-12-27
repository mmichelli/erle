package no.michelli.erle

import no.michelli.erle.Marked.Dot
import no.michelli.erle.Marked.Word
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

class MarkedTest {
    private val text = "I think we should keep it.\n\nWe meet on Thursday.\n\nWe walk in the rain\nwhen it is warm.\n\nTwo were against it.\n"

    /** Every letter ten wide, every line twenty high, an empty line ten. */
    private val words = ArrayList<Word>().apply {
        var y = 0f
        var at = 0
        for (line in text.split('\n')) {
            for (m in Regex("\\S+").findAll(line)) add(Word(at + m.range.first, at + m.range.last + 1, 24 + m.range.first * 10f, y, 24 + (m.range.last + 1) * 10f, y + 20))
            y += if (line.isEmpty()) 10f else 20f
            at += line.length + 1
        }
    }

    private fun word(w: String) = words.first { text.startsWith(w, it.start) }
    private fun said(marks: List<Mark>) = marks.map { text.substring(it.start, it.end) }
    private fun of(vararg strokes: List<Dot>) = Marked.of(text, strokes.toList(), words)
    private fun line(vararg dots: Pair<Float, Float>) = dots.toList().zipWithNext().flatMap { (a, b) -> (0 until 12).map { Dot(a.first + (b.first - a.first) * it / 12, a.second + (b.second - a.second) * it / 12) } } + Dot(dots.last().first, dots.last().second)
    private fun round(from: Word, to: Word) = (0..40).map {
        val turn = it * 2.1 * PI / 40
        Dot(((from.left + to.right) / 2 + ((to.right - from.left) / 2 + 6) * cos(turn)).toFloat(), ((from.top + to.bottom) / 2 + ((to.bottom - from.top) / 2 + 5) * sin(turn)).toFloat())
    }

    @Test fun `a circle is about the words in it`() {
        assertEquals(listOf("on Thursday."), said(of(round(word("on Th"), word("Thursday")))))
        assertEquals(listOf("We walk in the rain\nwhen it is warm."), said(of(round(word("We walk"), word("warm").copy(right = word("rain").right)))))
    }

    @Test fun `a line through words or under them is about those words`() {
        val (from, to) = word("walk") to word("the rain")
        assertEquals(listOf("walk in the"), said(of(line(from.left to from.y, to.right to from.y + 2))))
        assertEquals(listOf("walk in the"), said(of(line(from.left to from.bottom + 2, to.right to from.bottom))))
    }

    @Test fun `a bracket beside lines is about the lines`() {
        val (top, end) = word("We walk").top to word("warm").bottom
        assertEquals(listOf("We walk in the rain\nwhen it is warm."), said(of(line(300f to top, 308f to top + 4, 308f to end - 4, 300f to end))))
    }

    @Test fun `an arrow moves the paragraph it begins at, with its head in the same stroke or not`() {
        val two = word("Two")
        val meet = word("We meet")
        val shaft = line(14f to two.y, 6f to 80f, 12f to meet.top - 4)
        val head = line(4f to meet.top + 8, 12f to meet.top - 4, 20f to meet.top + 8)
        val up = Mark(two.start, text.trimEnd().length, meet.start)
        assertEquals(listOf(up), of(shaft, head))
        assertEquals(listOf(up), of(shaft + line(12f to meet.top - 4, 4f to meet.top + 8, 12f to meet.top - 4, 20f to meet.top + 8)))
        assertEquals("two strokes for the head", listOf(up), of(shaft, line(4f to meet.top + 8, 12f to meet.top - 4), line(12f to meet.top - 4, 20f to meet.top + 8)))
        val down = of(line(12f to meet.y, 6f to 100f, 12f to 170f), line(4f to 160f, 12f to 170f, 20f to 160f)).single()
        assertEquals(text.substring(down.start, down.end) to down.to, "We meet on Thursday." to text.length)
    }

    @Test fun `what touches nothing says nothing, and marks beside each other are one`() {
        assertEquals(emptyList<Mark>(), of(line(40f to 400f, 90f to 440f, 60f to 460f)))
        val meet = word("We meet")
        assertEquals(listOf("We meet on"), said(of(line(meet.left to meet.y, word("meet").right to meet.y), line(word("on Th").left - 2 to meet.y, word("on Th").right to meet.y))))
        assertNull(of(line(meet.left to meet.y, meet.right to meet.y)).single().to)
    }

    @Test fun `taking a change moves the others along`() {
        fun find(was: String, vararg offers: String, to: Int? = null) = text.indexOf(was).let { Find(it, it + was.length, was, offers.toList(), "", to) }
        val change = find("We meet on Thursday.", "Friday.")
        val gone = find("Two were against it.", "")
        val up = find("Two were against it.", to = text.indexOf("We meet"))
        val (one, left) = Finds.taken(text, change, "Friday.", listOf(change, gone, up))
        assertEquals(listOf("Two were against it.", "Two were against it."), left.map { one.substring(it.start, it.end) })
        assertEquals("I think we should keep it.\n\nTwo were against it.\n\nFriday.\n\nWe walk in the rain\nwhen it is warm.\n", Finds.taken(one, left[1], "", left).first)
        assertEquals("I think we should keep it.\n\nFriday.\n\nWe walk in the rain\nwhen it is warm.\n\n", Finds.taken(one, left[0], "", left).first)
    }

    @Test fun `an answer is taken as it is on the laptop`() {
        // The same cases as in crates/core/src/answer.rs. "to" is what it goes to stand before, or the end.
        for (case in cases("taken")) {
            val (text, was) = case.getString("text") to case.getString("was")
            val to = if (case.has("to")) case.getString("to").let { if (it.isEmpty()) text.length else text.indexOf(it) } else null
            val at = text.indexOf(was)
            val now = Finds.taken(text, Find(at, at + was.length, was, emptyList(), "", to), case.optString("offer"), emptyList()).first
            // The empty lines at the end of a note are left here. On the laptop they are put back after.
            assertEquals("$case", case.getString("now"), now.trimEnd('\n'))
        }
    }

    @Test fun `a move takes the others with it, up and down and to the end`() {
        fun find(was: String, to: Int? = null) = text.indexOf(was).let { Find(it, it + was.length, was, listOf("x"), "", to) }
        val rest = listOf(find("think"), find("Thursday"), find("rain"), find("against"))
        for ((was, to, now) in listOf(
            Triple("Two were against it.", text.indexOf("We meet"), "I think we should keep it.\n\nTwo were against it.\n\nWe meet on Thursday.\n\nWe walk in the rain\nwhen it is warm.\n"),
            Triple("I think we should keep it.", text.length, "We meet on Thursday.\n\nWe walk in the rain\nwhen it is warm.\n\nTwo were against it.\n\nI think we should keep it.\n"),
            Triple("We meet on Thursday.", 0, "We meet on Thursday.\n\nI think we should keep it.\n\nWe walk in the rain\nwhen it is warm.\n\nTwo were against it.\n"),
            Triple("We meet on Thursday.", text.indexOf("Two"), "I think we should keep it.\n\nWe walk in the rain\nwhen it is warm.\n\nWe meet on Thursday.\n\nTwo were against it.\n"),
        )) {
            val (text, left) = Finds.taken(text, find(was, to), "", rest)
            assertEquals(now, text)
            assertEquals(listOf("think", "Thursday", "rain", "against"), left.map { text.substring(it.start, it.end) })
        }
    }

    @Test fun `answers find their words again after much was written`() {
        val at = text.indexOf("rain")
        val move = Find(text.indexOf("Two"), text.trimEnd().length, "Two were against it.", emptyList(), "", text.indexOf("We meet"))
        val finds = listOf(Find(at, at + 4, "rain", listOf("sun")), move, Find(0, 7, "I think", listOf("We think")))
        val now = "New first.\n\n" + text.replace("I think", "I know") + "\nNew last.\n"
        val got = Finds.carried(text, now, finds)
        assertEquals(listOf("rain", "Two were against it."), got.map { now.substring(it.start, it.end) })
        assertEquals(now.indexOf("We meet"), got[1].to)
    }
}
