package no.michelli.erle

/**
 * One string field out of a small JSON object.
 *
 * There is no JSON library here for the same reason there is no networking
 * one: this app records your voice, and every dependency is another thing
 * that could read it. Two replies, one field each, is not worth a jar.
 *
 * It is a scanner rather than a regex because a regex cannot do it. Greedy,
 * it runs to the last quote in the body and returns the rest of the object
 * along with the words. Non-greedy, it stops at the first quote somebody
 * spoke. A quote inside a string and a quote ending one look identical
 * unless you are counting backslashes.
 */
object Json {

    /** The value of [name], or null if the reply does not have one. */
    fun field(body: String, name: String): String? {
        var at = body.indexOf("\"" + name + "\"")
        if (at < 0) return null
        at += name.length + 2
        while (at < body.length && body[at].isWhitespace()) at++
        if (at >= body.length || body[at] != ':') return null
        at++
        while (at < body.length && body[at].isWhitespace()) at++
        if (at >= body.length || body[at] != '"') return null
        at++

        val out = StringBuilder()
        while (at < body.length) {
            val c = body[at]
            if (c == '"') return out.toString()
            if (c != '\\') { out.append(c); at++; continue }
            at++
            if (at >= body.length) return null                 // truncated
            when (val e = body[at]) {
                'n' -> out.append('\n')
                't' -> out.append('\t')
                'r' -> out.append('\r')
                'b' -> out.append('\b')
                'f' -> out.append('\u000C')
                'u' -> {
                    if (at + 4 >= body.length) return null
                    val code = body.substring(at + 1, at + 5).toIntOrNull(16) ?: return null
                    out.append(code.toChar())
                    at += 4
                }
                else -> out.append(e)                          // " \ / and the rest
            }
            at++
        }
        return null                                            // never closed
    }
}
