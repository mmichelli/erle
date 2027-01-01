package no.michelli.erle

import org.json.JSONObject
import java.io.File

/**
 * What was said into documents and is only on this phone: a recording, and beside it a note of
 * where it was said.
 *
 * It is heard once. As long as the laptop cannot have it, the phone may turn it into words, and
 * those stand in the page as if they were typed there; the recording is then gone, and the laptop
 * is never given it. When all of it went out and no answer came, the laptop may have put the words
 * in already. Only the laptop knows, so then it waits for the laptop, which does it once.
 *
 * Nothing here needs a phone but the disk, so it is tried without one.
 */
class Held(
    val dir: File,
    /** How a document reads here now. */
    private val page: (String) -> String,
    /** It reads this from now on, and that is on the disk when this returns. */
    private val write: (name: String, was: String, now: String) -> Unit,
    private val put: (File, ByteArray) -> Unit,
    clock: () -> Long,
) {
    private val failed = Failed<String>(clock)
    private val deaf = HashSet<String>()

    fun all() = dir.listFiles { f -> f.name.endsWith(".ogg") }.orEmpty().sortedBy { it.name }
    /** What the laptop may be given: not what the phone has words for, which were on their way into the page. */
    fun toSend() = all().filter { about(it)?.has(WORDS) != true }
    fun beside(voice: File) = File(voice.path.removeSuffix(".ogg") + ".json")
    fun about(voice: File): JSONObject? = try { JSONObject(beside(voice).readText()) } catch (e: Exception) { null }
    fun note(voice: File, about: JSONObject) = put(beside(voice), about.toString().toByteArray())
    fun delete(voice: File) { voice.delete(); beside(voice).delete() }

    /** To the laptop. That it goes is on the disk first, and is taken back only if it cannot have come, or was refused. */
    fun send(voice: File, ask: () -> Laptop.Reply): Laptop.Reply {
        val about = about(voice) ?: JSONObject()
        val before = about.has(OUT)
        if (!before) note(voice, about.put(OUT, true))
        val reply = ask()
        if (reply !is Laptop.Reply.Failed) return reply
        // One that went out before may have been done then, unless the laptop says it was not heard.
        val not = reply.error == Laptop.NOT_HEARD || !before && (!reply.sent || reply.deaf || reply.error.isNotEmpty())
        if (not) {
            about.remove(OUT)
            note(voice, about)
            if (reply.deaf) deaf += voice.name
        }
        return reply
    }

    /**
     * The phone hears what the laptop cannot, oldest first. [told] is given the words of each.
     * [near] is asked only when there is something to hear.
     */
    fun here(able: () -> Boolean, near: () -> Boolean, hear: (ByteArray) -> String?, told: (File, String) -> Unit) {
        for (voice in all()) {
            val about = about(voice) ?: continue
            if (!about.has(WORDS)) {
                if (about.has(OUT) || failed.lately(voice.name) || !able() || voice.name !in deaf && near()) continue
                val words = hear(voice.readBytes())
                if (words == null) { failed.add(voice.name); continue }
                // First kept beside the recording. If the app ends here, they are not heard again.
                note(voice, about.put(WORDS, words).put(HAD, times(page(about.getString("name")), words)))
            }
            land(voice, about)
            told(voice, about.getString(WORDS))
        }
    }

    /** It has been turned into words, which may be in the page already if the app ended in the middle of it. */
    private fun land(voice: File, about: JSONObject) {
        val (name, words) = about.getString("name") to about.getString(WORDS)
        val was = page(name)
        if (times(was, words) <= about.getInt(HAD)) write(name, was, after(was, about.optString("near"), words))
        follow(voice, about, words)
        deaf -= voice.name
        delete(voice)
    }

    /** What was said next in the same place goes after [new] and not before it. */
    fun follow(voice: File, about: JSONObject, new: String) {
        for (next in all()) {
            if (next == voice) continue
            val told = about(next) ?: continue
            if (told.optString("name") == about.optString("name") && told.optString("near") == about.optString("near")) note(next, told.put("near", new))
        }
    }

    companion object {
        private const val OUT = "out"
        private const val WORDS = "words"
        private const val HAD = "had"

        private fun times(text: String, words: String) = generateSequence(text.indexOf(words)) { text.indexOf(words, it + 1) }.takeWhile { it >= 0 }.count()

        /** [near] without the sign of a heading. */
        fun bare(near: String) = Regex("^(#{1,6} +|)").replace(near, "")

        /** [page] with [words] as a paragraph of their own after the one with [near] in it, or at the end. */
        fun after(page: String, near: String, words: String): String {
            if (page.isBlank()) return words
            val at = bare(near).let { if (it.isEmpty()) -1 else page.lastIndexOf(it) }
            val end = (if (at < 0) -1 else page.indexOf("\n\n", at)).let { if (it < 0) page.trimEnd().length else it }
            return page.substring(0, end) + "\n\n" + words + page.substring(end)
        }
    }
}
