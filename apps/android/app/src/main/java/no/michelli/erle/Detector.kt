package no.michelli.erle

/**
 * Where one thing said ends and the next begins.
 *
 * Speech is a peak above 0.055. A segment ends after a stretch of quiet, and anything under four
 * hundred milliseconds was a cough.
 *
 * The clock is handed in and there is no Android in here, so the rule can be tested without a
 * phone or a voice.
 */
class Detector(
    /** Quiet after speech before it counts as the end. */
    private val hang: Float = HANG,
    /** Nothing shorter than this was a word. */
    private val least: Float = LEAST,
    /** And nothing runs longer than this. */
    private val most: Float = MOST,
) {

    enum class Cut {
        /** Keep going. */
        NONE,
        /** End of something said. Send it. */
        SHIP,
        /** Too short to have been a word. Cut it and throw it away. */
        DROP,
    }

    companion object {
        const val SPEECH = 0.055f
        const val HANG = 1.5f        // quiet after speech before it counts as the end
        const val LEAST = 0.4f       // anything shorter was not a word
        const val MOST = 15f         // and nothing runs longer than this
    }

    /** Whether it is in the middle of something being said. */
    var speaking = false
        private set

    private var began = 0f
    private var quiet = 0f

    /** One reading of how loud it is, at [at] seconds into the recording. */
    fun hear(peak: Float, at: Float): Cut {
        if (peak > SPEECH) {
            if (!speaking) { speaking = true; began = at }
            quiet = 0f
        } else if (speaking) {
            if (quiet == 0f) quiet = at
            if (at - quiet > hang) return end(if (quiet - began > least) Cut.SHIP else Cut.DROP)
        }
        if (speaking && at - began > most) return end(Cut.SHIP)
        return Cut.NONE
    }

    private fun end(what: Cut): Cut {
        speaking = false
        quiet = 0f
        return what
    }
}
