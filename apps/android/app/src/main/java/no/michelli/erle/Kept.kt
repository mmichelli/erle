package no.michelli.erle

/**
 * What a field in [Setup] keeps when it is left. An empty field is not an instruction to forget
 * a working address, and unchanged text is not a change.
 */
object Kept {

    /** What to store for a field left holding [typed], or null to keep [existing]. */
    fun of(typed: String, existing: String): String? {
        val t = typed.trim()
        return if (t.isEmpty() || t == existing) null else t
    }
}
