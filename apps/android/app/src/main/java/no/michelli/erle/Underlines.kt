package no.michelli.erle

/**
 * The waves under the words of another app's field: where they stand, and when that is asked again.
 *
 * A wave is drawn only at a place that was asked for the text and the field's frame as they are
 * now. Whatever can move letters (a key, the field scrolling inside itself, growing or moving, the
 * keyboard) takes the waves away at once, and their places are asked for again. An app may say
 * that its text changed before it has moved its letters, and say nothing when it has, so it is
 * asked twice more, a moment later.
 *
 * Some fields say where a letter would stand if the field had not scrolled inside itself: the wave
 * is then as many lines too low as the field has scrolled. One is found out when, a good half
 * second after a key, the letter at the cursor is still said to be outside the field, where nobody
 * types. From then on it gets waves only while all of its text is in view: then nothing is scrolled.
 *
 * [where] asks the field and answers some time later, or with null when the field does not say.
 * [show] draws. [later] does something after so many milliseconds, and [never] takes that back.
 */
class Underlines(private val where: (text: String, finds: List<Find>, at: Int, done: (Seen?) -> Unit) -> Unit,
                 private val show: (List<Pair<Find, Box>>, Find?) -> Unit,
                 private val later: (Long, Runnable) -> Unit,
                 private val never: (Runnable) -> Unit) {

    /**
     * What a field said when it was asked: its [frame] then, a box for each line a word is on,
     * and whether the cursor and the end of the text are in view. Null where it would not say.
     */
    data class Seen(val frame: Box, val words: List<Pair<Find, Box>>, val cursor: Boolean?, val end: Boolean?)

    /** All that the places of the letters hang on. */
    private data class For(val id: String, val text: String, val frame: Box, val keys: Box?, val moved: Int)

    companion object {
        /** The app has laid its text out again by now, and by now it has stopped moving. */
        const val SOON = 150L
        const val SETTLED = 600L

        /**
         * A box for each line the [letters] of a word are on. Not one that is outside the [frame]
         * or reaches out of it: those letters scrolled out of view. A field has an edge of its own
         * inside its frame, where a line that is gone still touches it, so only a little over the
         * top is let be.
         */
        fun lines(letters: List<Box>, frame: Box): List<Box> = letters.groupBy { it.bottom }.map { (foot, line) ->
            Box(line.minOf { it.left }, line.minOf { it.top }, line.maxOf { it.right }, foot)
        }.filter { it.meets(frame) && it.bottom <= frame.bottom && it.top >= frame.top - it.height / 4 }

        /**
         * Whether the line the cursor is on, at [at] in [text], is in the [frame]. [letter] is where
         * one letter stands, or null if the field says it is not in view. After a line break the
         * cursor is a line lower than the letter before it. Null when nothing can be said.
         */
        fun inView(text: String, at: Int, frame: Box, letter: (Int) -> Box?): Boolean? {
            var before = at.coerceAtMost(text.length) - 1
            var down = 0
            while (before >= 0 && text[before] == '\n') { before--; down++ }
            if (before < 0) return null
            // The letter may be out of view above, with the cursor in view under it.
            val box = letter(before) ?: return if (down == 0) false else null
            val middle = (box.top + box.bottom) / 2 + down * box.height
            return middle in frame.top..frame.bottom
        }
    }

    private var now: For? = null
    private var finds: List<Find> = emptyList()
    private var offered: Find? = null
    private var at = 0
    private var typed = false
    private var turn = 0
    private var drawn: List<Pair<Find, Box>> = emptyList()

    /** The fields that were found out: they say where letters would stand if nothing had scrolled. */
    private val unscrolled = HashSet<String>()

    private val again = Runnable { ask(sure = false) }
    private val last = Runnable { ask(sure = true) }

    /**
     * These are to be underlined in this field, as it is now. [typed] says that the writer is
     * typing, so the cursor is in view. With no field or nothing found, nothing is drawn.
     */
    fun want(field: Field?, found: List<Find>, offer: Find?, typed: Boolean = false) {
        val key = field?.takeIf { found.isNotEmpty() }?.let { For(it.id, it.text, it.box, it.keys, it.moved) }
        if (key == null) return none()
        if (key != now) {
            // Letters may have moved. No wave stays where a word was.
            drawn = emptyList()
            this.typed = typed
            never(again); never(last)
            later(SOON, again); later(SETTLED, last)
        }
        now = key
        finds = found
        offered = offer
        at = field.at
        drawn = drawn.filter { it.first in found }
        show(drawn, offered)
        ask(sure = false)
    }

    /** Nothing is underlined, and what was asked is not waited for. */
    fun none() {
        if (now == null && drawn.isEmpty()) return
        now = null
        turn++
        drawn = emptyList()
        never(again); never(last)
        show(drawn, null)
    }

    private fun ask(sure: Boolean) {
        val key = now ?: return
        val mine = ++turn
        where(key.text, finds, at) { seen ->
            // Not an answer to what was asked before the letters moved, and not one about another frame.
            if (mine != turn || key != now) return@where
            if (sure && typed && seen?.cursor == false) unscrolled += key.id
            drawn = if (seen == null || seen.frame != key.frame || key.id in unscrolled && seen.end != true) emptyList()
                    else seen.words.filter { it.first in finds }
            show(drawn, offered)
        }
    }
}
