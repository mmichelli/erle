package no.michelli.erle

/**
 * One document as this phone has it: how the note read when it was last the same on both sides,
 * and how it reads here now.
 *
 * What is written here is sent as those two texts, and the laptop brings it together with
 * whatever changed there. An answer can be lost on the way, so what was sent is kept until one
 * arrives, and is sent again under the same name, which the laptop does only once.
 *
 * The texts here have plain line breaks. [windows] says that the note's own are Windows ones,
 * and [there] writes them so.
 */
data class Sheet(val name: String, val base: String, val now: String,
                 val sent: String? = null, val once: String? = null, val windows: Boolean = false,
                 /** What is written here and not sent is the editor's, and was accepted. The same of what was sent. */
                 val edited: Boolean = false, val sentEdited: Boolean = false) {

    /** Whether something written here is not known to be on the laptop. */
    val waiting get() = sent != null || now != base

    /** What to send: what is already on its way, or what is written now. */
    fun sending(id: String) = if (sent != null) this else copy(sent = now, once = id, sentEdited = edited)

    /**
     * It is on the laptop. [note] is how the note stands there, or null if that is not known.
     * What was typed meanwhile was typed after what was sent, so that is what it is compared to.
     */
    fun landed(note: String?): Sheet {
        val sent = sent ?: return this
        val landed = copy(base = sent, sent = null, once = null, sentEdited = false)
        return if (note != null) landed.read(note) else landed
    }

    /** The note was read. What is written here and not yet sent is not thrown away for it. */
    fun read(note: String) = if (waiting) this else note.replace("\r\n", "\n").let { Sheet(name, it, it, windows = "\r\n" in note) }

    /** The note is gone from the laptop. What is written here is all there is, and is sent as new. */
    fun gone() = Sheet(name, "", now, windows = windows)

    /** A text of this note, with the line breaks the note has. */
    fun there(text: String) = if (windows) text.replace("\n", "\r\n") else text

    /** The note's properties, which are not shown, and the line breaks at its end. */
    val head get() = front(now)
    private val tail get() = now.substring(head.length).let { it.substring(it.trimEnd('\n').length) }

    /** What is on the page. */
    val page get() = now.substring(head.length).trimEnd('\n')

    /** The page reads [text]. */
    fun typed(text: String): Sheet {
        val words = text.trimEnd('\n')
        if (words == page) return this
        val end = if (page.isEmpty()) "\n" else tail
        return copy(now = if (words.isEmpty()) head else head + words + end, edited = false)
    }

    /** The page reads [text] since a suggestion was accepted. With typing in between, all of it is the writer's. */
    fun accepted(text: String): Sheet {
        val alone = edited || now == (sent ?: base)
        return typed(text).copy(edited = alone)
    }

    /** The lines on the page that are not on the laptop, as places in [text]. */
    fun lighter(text: String): List<IntRange> {
        val there = base.split('\n').toHashSet()
        val out = mutableListOf<IntRange>()
        var at = 0
        for (line in text.split('\n')) {
            if (line.isNotBlank() && line !in there) out += at until at + line.length
            at += line.length + 1
        }
        return out
    }

    companion object {
        /** The properties a note begins with: from a line of three dashes to the next. */
        fun front(note: String): String {
            if (!note.startsWith("---\n")) return ""
            val end = note.indexOf("\n---\n", 3)
            if (end < 0) return ""
            var at = end + 5
            while (at < note.length && note[at] == '\n') at++
            return note.substring(0, at)
        }

        /** What was typed, as a name the laptop can give a file. A stroke puts it in a folder. */
        fun named(typed: String) = typed.split('/')
            .map { it.replace(Regex("[\\\\:\\s\u0000-\u001f]+"), " ").trim().trimStart('.').trim().take(60).trim() }
            .filter { it.isNotEmpty() }.joinToString("/")

        /** The last part of a name: `Work/Plan` is Plan, in Work. */
        fun leaf(name: String) = name.substringAfterLast('/')
        fun within(name: String) = name.substringBeforeLast('/', "")

        /** What turns [from] into [to], in one piece: from, until, and what stands there instead. */
        fun change(from: String, to: String): Triple<Int, Int, String>? {
            if (from == to) return null
            val most = minOf(from.length, to.length)
            var head = 0
            while (head < most && from[head] == to[head]) head++
            if (head > 0 && from[head - 1].isHighSurrogate()) head--         // not through the middle of a character
            var tail = 0
            while (tail < most - head && from[from.length - 1 - tail] == to[to.length - 1 - tail]) tail++
            if (tail > 0 && from[from.length - tail].isLowSurrogate()) tail--
            return Triple(head, from.length - tail, to.substring(head, to.length - tail))
        }

        /** Both changes to [was]: [mine], which is a key or a few, and [theirs]. */
        fun both(was: String, mine: String, theirs: String): String {
            if (mine == theirs) return mine         // the same suggestion taken at both places
            val (from, to, put) = change(was, mine) ?: return theirs
            val (start, end, other) = change(was, theirs) ?: return mine
            val moved = other.length - (end - start)
            return when {
                to <= start -> theirs.replaceRange(from, to, put)
                from >= end -> theirs.replaceRange(from + moved, to + moved, put)
                else -> theirs.replaceRange(start + other.length, start + other.length, put)
            }
        }
    }
}
