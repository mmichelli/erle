package no.michelli.erle

/** What the pencil on the floating control asks about a field, and what becomes of the answer. */
object Asking {
    enum class Above { NOTHING, NUMBER, PENCIL }

    /** What stands above the ring: how many mistakes, or the pencil when there are none. */
    fun above(text: String?, found: Int, mood: Halo.Mood, editor: Boolean): Above = when {
        mood == Halo.Mood.LISTENING -> Above.NOTHING
        found > 0 -> Above.NUMBER
        text.isNullOrBlank() || !editor -> Above.NOTHING
        else -> Above.PENCIL
    }

    /** Whether a sheet open over [was] is over [now] too: an app that makes itself again has another field with the same words. */
    fun same(was: Field?, now: Field?) =
        was != null && now != null && (was.id == now.id || was.app == now.app && was.text == now.text)

    sealed class Next {
        /** Ask about the marks, or about all of it when there are none. */
        data class Ask(val marks: List<Mark>, val note: String) : Next()
        /** Nothing was drawn or said: the editor reads all of it, as when the control is held. */
        object Read : Next()
        /** Nothing is asked, and the drawing stays to be made better. */
        data class Again(val why: String) : Next()
    }

    fun next(strokes: Int, marks: List<Mark>, note: String): Next = when {
        marks.isNotEmpty() || note.isNotBlank() -> Next.Ask(marks, note.trim())
        strokes == 0 -> Next.Read
        else -> Next.Again("Draw on the words")
    }

    /** An answer: what goes into the text at once, and what is asked first. */
    class Answer(val sure: List<Find>, val questions: List<Find>) {
        val empty get() = sure.isEmpty() && questions.isEmpty()

        /** The same about [to], which was [from] when it was asked. */
        fun carried(from: String, to: String) = Answer(Finds.carried(from, to, sure), Finds.carried(from, to, questions))
    }

    /**
     * What was suggested about [marks]. What lies outside them is left out. What reaches out of
     * them is asked first, and so is what has no single answer.
     */
    fun answer(finds: List<Find>, marks: List<Mark>): Answer {
        val (sure, questions) = finds.mapNotNull(::tight)
            .filter { find -> marks.isEmpty() || marks.any { touches(find, it) } }
            .partition { find -> find.to != null || find.plain && (marks.isEmpty() || marks.any { find.start >= it.start && find.end <= it.end }) }
        return Answer(sure, questions)
    }

    /** Words that come in between two others touch a mark that ends there. */
    private fun touches(find: Find, mark: Mark) =
        if (find.start == find.end) find.start in mark.start..mark.end else find.start < mark.end && mark.start < find.end

    /** Only the words that differ, or null if none do. */
    private fun tight(find: Find): Find? {
        if (find.to != null || find.offers.size != 1) return find
        val was = find.was
        val offer = find.offers[0]
        if (was == offer) return null
        fun between(text: String, at: Int) = at == 0 || at == text.length || text[at - 1].isWhitespace() || text[at].isWhitespace()
        var head = was.commonPrefixWith(offer).length
        while (!between(was, head) || !between(offer, head)) head--
        var tail = minOf(was.commonSuffixWith(offer).length, was.length - head, offer.length - head)
        while (!between(was, was.length - tail) || !between(offer, offer.length - tail)) tail--
        return find.copy(start = find.start + head, end = find.end - tail,
            was = was.substring(head, was.length - tail), offers = listOf(offer.substring(head, offer.length - tail)))
    }

    /** [text] with all that is sure in it, and the questions where they stand then. */
    fun put(text: String, answer: Answer): Pair<Fixed, List<Find>> {
        val (moves, changes) = answer.sure.partition { it.to != null }
        var all = Fixed(text)
        var questions = answer.questions
        var left = moves
        // From the last, so that no place moves.
        var from = text.length + 1
        for (find in changes.sortedByDescending { it.start }) {
            if (find.end > from) continue
            val offer = find.offers[0]
            val gone = gone(all.text, find)
            all = all.with(gone, offer)
            questions = beside(all.text, gone, offer, questions)
            left = beside(all.text, gone, offer, left)
            from = gone.start
        }
        while (left.isNotEmpty()) {
            val move = left[0]
            fun after(others: List<Find>) = Finds.taken(all.text, move, "", others).second
            // Words that were changed go along with their paragraph, and the paragraph is marked itself.
            val words = after(all.words.map { Find(it.start, it.end, it.now, listOf(it.mine)) } + move.copy(to = null, offers = listOf(move.was)))
                .map { Put(it.start, it.offers[0], it.was) }.sortedBy { it.start }
            val now = Finds.taken(all.text, move, "", emptyList()).first
            questions = after(questions)
            left = after(left.drop(1))
            all = Fixed(text, now, words)
        }
        return all to questions
    }

    /** [find] with the space that goes too when its words are left out. */
    private fun gone(text: String, find: Find): Find {
        if (find.offers[0].isNotEmpty()) return find
        val now = Finds.taken(text, find, "", emptyList()).first
        val long = text.length - now.length
        val after = find.start + long <= text.length && text.removeRange(find.start, find.start + long) == now
        val start = if (after) find.start else find.end - long
        return find.copy(start = start, end = start + long, was = text.substring(start, start + long))
    }

    /** Where [others] stand in [now], when [offer] has come for [gone]. */
    private fun beside(now: String, gone: Find, offer: String, others: List<Find>): List<Find> {
        fun at(place: Int) = if (place >= gone.end) place + offer.length - (gone.end - gone.start) else place
        return others.filter { it.to != null || it.end <= gone.start || it.start >= gone.end }
            .map { it.copy(start = at(it.start), end = at(it.end), was = now.substring(at(it.start), at(it.end)), to = it.to?.let(::at)) }
    }
}
