package no.michelli.erle

/**
 * How the page read before something was done, and where the cursor was. [taken] says that what
 * differs from it is a suggestion's. [puts] are the words that were put in by a press, where they
 * stand after it, and none when it was typed.
 */
class Step(val text: String, val at: Int, val taken: Boolean, val puts: List<Put> = emptyList())

/** Words that were changed by a press: [was], and [now] from [start] on. It was wrong, or else only said in another way. */
data class Change(val start: Int, val was: String, val now: String, val slipped: Boolean = true) {
    val end get() = start + now.length
}

/**
 * What was changed on a page, word by word, read out of the steps that Undo has. Nothing is kept
 * for it. What the writer typed is not in it, and a change that was typed over is gone.
 */
object Changes {
    fun of(steps: List<Step>, now: String): List<Change> = steps.indices.fold(emptyList()) { all, i ->
        val (from, to) = steps[i].text to (steps.getOrNull(i + 1)?.text ?: now)
        pressed(all, from, to, steps[i].puts) ?: typed(all, from, to)
    }

    /** One after the other, from the first. Null if they are not all that differs. */
    private fun pressed(all: List<Change>, from: String, to: String, puts: List<Put>): List<Change>? {
        if (puts.isEmpty()) return null
        var (text, out) = from to all
        for (put in puts.sortedBy { it.start }) {
            if (!text.startsWith(put.mine, put.start)) return null
            val end = put.start + put.mine.length
            val (in_, rest) = out.partition { it.start < end && put.start < it.end }
            // Together with what was changed there before: how it read at first, and how it reads now.
            val a = minOf(put.start, in_.minOfOrNull { it.start } ?: put.start)
            val b = maxOf(end, in_.maxOfOrNull { it.end } ?: end)
            val was = in_.sortedByDescending { it.start }.fold(text.substring(a, b)) { words, one -> words.replaceRange(one.start - a, one.end - a, one.was) }
            val is_ = text.substring(a, put.start) + put.right + text.substring(end, b)
            val by = put.right.length - put.mine.length
            text = text.replaceRange(put.start, end, put.right)
            out = (rest.map { if (it.start >= end) it.copy(start = it.start + by) else it } + Change(a, was, is_, put.slipped || in_.any { it.slipped })).filter { it.was != it.now }.sortedBy { it.start }
        }
        return out.takeIf { text == to }
    }

    private fun typed(all: List<Change>, from: String, to: String): List<Change> {
        val (start, end, put) = Sheet.change(from, to) ?: return all
        val by = put.length - (end - start)
        return all.mapNotNull {
            when {
                it.end <= start -> it
                it.start >= end -> it.copy(start = it.start + by)
                // Written in the middle of it.
                it.start <= start && it.end >= end -> it.copy(now = to.substring(it.start, it.end + by))
                else -> null
            }
        }.filter { it.was != it.now }
    }
}
