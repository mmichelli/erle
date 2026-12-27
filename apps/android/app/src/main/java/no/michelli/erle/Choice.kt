package no.michelli.erle

/**
 * Which of what was found is on offer. It changes when the writer goes elsewhere or answers, and
 * not because a check came back: somebody is about to press it.
 */
class Choice {
    /** Where the cursor was when the last one was chosen for it. */
    private var cursor = -1

    /** Going through [round] from [after] on. The one that is [offered] stays while it is among [all]. */
    fun through(round: List<Find>, all: List<Find>, offered: Find?, after: Int): Find? =
        offered?.takeIf { it in all } ?: round.firstOrNull { it.start >= after } ?: round.firstOrNull()

    /** The one for the cursor [at] a place in [text]. */
    fun near(text: String, all: List<Find>, offered: Find?, at: Int): Find? {
        val moved = at - cursor
        cursor = at
        // Written above by somebody else, the cursor and the words have gone down together.
        val stays = offered?.let { was -> all.firstOrNull { it.start == was.start + moved && it.was == was.was && it.offers == was.offers } }
        return stays ?: Finds.near(text, all, at)
    }
}
