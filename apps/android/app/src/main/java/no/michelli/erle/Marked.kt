package no.michelli.erle

import kotlin.math.abs
import kotlin.math.hypot

/** A place on the page that was drawn at. [to] is where an arrow points: before the letter there. */
data class Mark(val start: Int, val end: Int, val to: Int? = null)

/** What was drawn on the page, read as the words it is about. Sizes are in dp. */
object Marked {
    data class Dot(val x: Float, val y: Float)

    /** One word where it stands on the page. */
    data class Word(val start: Int, val end: Int, val left: Float, val top: Float, val right: Float, val bottom: Float) {
        val x get() = (left + right) / 2
        val y get() = (top + bottom) / 2
    }

    private class Box(dots: List<Dot>) {
        val left = dots.minOf { it.x }
        val right = dots.maxOf { it.x }
        val top = dots.minOf { it.y }
        val bottom = dots.maxOf { it.y }
        val size get() = hypot(right - left, bottom - top)
    }

    /** The head of an arrow is smaller than this, and its shaft is longer than twice it. */
    private const val HEAD = 40f
    private const val NEAR = 28f

    /**
     * The marks, in the order they were drawn. A stroke is about the words it goes round or
     * through, or the lines it stands beside. One that touches nothing says nothing.
     */
    fun of(text: String, strokes: List<List<Dot>>, words: List<Word>): List<Mark> {
        if (words.isEmpty()) return emptyList()
        val out = ArrayList<Mark>()
        var i = 0
        while (i < strokes.size) {
            val stroke = strokes[i++]
            var arrow = arrow(stroke)
            // The head is often drawn after the shaft, in one stroke or two.
            while (i < strokes.size && Box(stroke).size > 2 * HEAD && Box(strokes[i]).size < HEAD) {
                val end = listOf(stroke.last(), stroke.first()).firstOrNull { tip -> strokes[i].any { away(it, tip) < NEAR } } ?: break
                arrow = if (end == stroke.last()) stroke.first() to end else stroke.last() to end
                i++
            }
            out += (arrow?.let { (from, tip) -> pointed(text, from, tip, words) } ?: covered(stroke, words)) ?: continue
        }
        return joined(text, out)
    }

    private fun away(a: Dot, b: Dot) = hypot(a.x - b.x, a.y - b.y)

    /** Where a stroke that ends in a head of its own begins and points, or null if it is no arrow. */
    private fun arrow(stroke: List<Dot>): Pair<Dot, Dot>? {
        val from = stroke.first()
        val tip = stroke.maxBy { away(it, from) }
        val head = stroke.drop(stroke.indexOf(tip))
        val shaft = away(from, tip)
        if (shaft < 2 * HEAD || head.size < 3) return null
        val back = head.maxOf { away(it, tip) }
        // A circle goes back to where it began, and a bracket only turns to one side.
        return if (back in 8f..HEAD && head.drop(head.indexOf(head.maxBy { away(it, tip) })).any { away(it, tip) < back / 2 }) from to tip else null
    }

    private fun pointed(text: String, from: Dot, tip: Dot, words: List<Word>): Mark? {
        val at = paragraph(text, words.minBy { 3 * abs(it.y - from.y) + abs(it.x - from.x) }.start)
        val under = words.firstOrNull { it.y > tip.y && paragraph(text, it.start).first == it.start }
        val to = under?.start ?: words.last().let { last -> text.indexOf("\n\n", last.end).let { if (it < 0) text.length else it + 2 } }
        return Mark(at.first, at.last + 1, to.takeIf { it < at.first || it > at.last + 3 })
    }

    private fun covered(stroke: List<Dot>, words: List<Word>): Mark? {
        val box = Box(stroke)
        val high = words.first().bottom - words.first().top
        // A line through words, or under them, is about the one line of text it is nearest to.
        val flat = box.bottom - box.top < high * .8f
        val inside = if (flat) {
            val y = (box.top + box.bottom) / 2 - high * .3f
            val on = words.filter { it.x in box.left - 6..box.right + 6 }.minByOrNull { abs(it.y - y) }?.takeIf { abs(it.y - y) < high }
            words.filter { on != null && it.top == on.top && it.x in box.left - 6..box.right + 6 }
        } else words.filter { it.x in box.left - 4..box.right + 4 && it.y in box.top - 2..box.bottom + 2 }
        val beside = inside.ifEmpty { if (flat) emptyList() else words.filter { it.y in box.top - 4..box.bottom + 4 } }
        return if (beside.isEmpty()) null else Mark(beside.minOf { it.start }, beside.maxOf { it.end })
    }

    /** The paragraph that the letter [at] is in. */
    fun paragraph(text: String, at: Int): IntRange {
        val start = text.lastIndexOf("\n\n", maxOf(0, at - 1)).let { if (it < 0) 0 else it + 2 }
        val end = text.indexOf("\n\n", at).let { if (it < 0) text.trimEnd('\n').length else it }
        return start until maxOf(start, end)
    }

    /** Two marks with only a space between them are one: a line that was marked line by line. */
    private fun joined(text: String, marks: List<Mark>): List<Mark> {
        val out = ArrayList<Mark>()
        for (mark in marks) {
            val last = out.lastOrNull()
            val near = last != null && last.to == null && mark.to == null && mark.start <= last.end + 1 && mark.end >= last.start - 1 &&
                (mark.start < last.end || text.substring(minOf(last.end, mark.start), mark.start).isBlank())
            if (near) out[out.lastIndex] = Mark(minOf(last!!.start, mark.start), maxOf(last.end, mark.end)) else out += mark
        }
        return out.distinct()
    }
}
