package no.michelli.erle

/**
 * What a wizard step keeps when it is left.
 *
 * There was one place that saved an address, and it was inside the "Try it"
 * button. Everything else about the step looked like it was working: the field
 * held the text, Next moved on, the wizard finished. What it had stored was
 * still the empty string, and the app said so in the only way it
 * could, "Cannot reach Erle at " with nothing after it.
 *
 * Two rules, and neither is obvious enough to leave implicit. An empty field
 * is not an instruction to forget: somebody reading a step on the way past
 * should not lose a working address by pressing Next. And unchanged text is
 * not a change, which is the usual case, because the box is filled in with
 * whatever is already stored.
 */
object Kept {

    /** What to store for a field left holding [typed], or null to keep [existing]. */
    fun of(typed: String, existing: String): String? {
        val t = typed.trim()
        return if (t.isEmpty() || t == existing) null else t
    }
}
