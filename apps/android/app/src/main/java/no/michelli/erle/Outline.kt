package no.michelli.erle

/**
 * The headings of a note, and what is under each. A section is its heading and everything to the
 * next one of its level or above, so a section is moved with those inside it.
 */
class Outline(private val text: String) {
    /** One heading. [count] is how many paragraphs and items stand under it, down to the next heading. */
    data class Part(val start: Int, val level: Int, val title: String, val count: Int)

    /** One paragraph under no heading, with the lines that belong to it. */
    data class Loose(val start: Int, val end: Int, val words: String)

    val parts: List<Part>

    /** The paragraphs before the first section, which are in none, and what each says first. */
    val loose: List<Loose>

    /** The first heading is the note's title, when it is the only one of the highest level. It is not moved. */
    val titled: Boolean

    init {
        val found = ArrayList<Part>()
        val before = ArrayList<Loose>()
        var gap = true
        for (row in Marks.rows(text)) when {
            row.line == Marks.Line.HEADING -> found += Part(row.start, row.text.takeWhile { it == '#' }.length, row.said, 0)
            row.line == Marks.Line.GAP -> gap = true
            found.isEmpty() -> {
                if (gap) before += Loose(row.start, row.end, row.said) else before += before.removeAt(before.lastIndex).copy(end = row.end)
                gap = false
            }
            else -> found[found.lastIndex] = found.last().let { it.copy(count = it.count + 1) }
        }
        parts = found
        loose = before
        titled = found.size > 1 && before.isEmpty() && found[0].level == 1 && found.drop(1).none { it.level == 1 }
    }

    /**
     * The note with the loose paragraph [at] last under the heading [under], or before the loose
     * paragraph [before], or after them all.
     */
    fun put(at: Int, under: Int?, before: Int?): String {
        val it = loose[at]
        val to = when {
            under != null -> parts.getOrNull(under + 1)?.start ?: text.length
            before != null -> loose[before].start
            else -> parts.firstOrNull()?.start ?: text.length
        }
        if (to in it.start..it.end || text.substring(it.end, maxOf(it.end, to)).isBlank() && to > it.end && under == null) return text
        val moved = Finds.taken(text, Find(it.start, it.end, text.substring(it.start, it.end), emptyList(), "", to), "", emptyList()).first
        return if (Outline(moved).parts.size == parts.size) moved else text
    }

    /** The note with one more heading at its end, of the level its sections have. */
    fun added(title: String): String {
        val alone = parts.size == 1 && loose.isEmpty() && parts[0].level == 1
        val level = if (parts.isEmpty() || alone) 2 else parts.drop(if (titled) 1 else 0).minOf { it.level }
        val said = text.trimEnd('\n')
        return (if (said.isEmpty()) "" else said + "\n\n") + "#".repeat(level) + " " + title.trim() + text.substring(said.length)
    }

    /** The first heading after [part] that is not inside it. */
    fun after(part: Int) = (part + 1 until parts.size).firstOrNull { parts[it].level <= parts[part].level } ?: parts.size

    fun moves(part: Int) = !(titled && part == 0)

    /**
     * Where [part] can go: before each of these headings, or last. Not before a smaller one, which
     * would then be inside it, and not to where it is.
     */
    fun places(part: Int): List<Int> {
        if (!moves(part)) return emptyList()
        val own = part..after(part)
        return (0..parts.size).filter { it !in own && (it == parts.size || moves(it) && parts[it].level <= parts[part].level) }
    }

    /** The note with [part] before the heading [place], or last. */
    fun moved(part: Int, place: Int): String {
        if (place !in places(part)) return text
        val own = part until after(part)
        val order = (0 until place).filter { it !in own } + own + (place until parts.size).filter { it !in own }
        // A section and the empty lines after it. The note ends as it did, whichever comes last.
        val said = parts.indices.map { text.substring(parts[it].start, parts.getOrNull(it + 1)?.start ?: text.length) }
        val words = said.map { it.trimEnd('\n') }
        val gaps = said.indices.mapTo(ArrayList()) { said[it].substring(words[it].length) }
        if (order.last() != parts.lastIndex) {
            val end = gaps[parts.lastIndex]
            gaps[parts.lastIndex] = gaps[order.last()]
            gaps[order.last()] = end
        }
        val moved = text.substring(0, parts[0].start) + order.joinToString("") { words[it] + gaps[it] }
        // Code that is never closed would swallow what comes after it.
        return if (Outline(moved).parts.size == parts.size) moved else text
    }
}
