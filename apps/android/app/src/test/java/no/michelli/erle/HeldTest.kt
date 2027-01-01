package no.michelli.erle

import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files
import kotlin.random.Random

/** What is said into a document is there once, whoever listened, and however it went wrong. */
class HeldTest {
    private class Killed : RuntimeException()

    private val dir = Files.createTempDirectory("held").toFile()
    @After fun gone() { dir.deleteRecursively() }

    private var page = "Plan\n\nThe end"
    private var able = true
    private var near = false
    private var now = 0L
    private var ears: (String) -> String? = { it }
    /** The app ends before, or right after, this is written down. */
    private var dies: (() -> Boolean)? = null

    private fun held() = Held(dir, { page }, { _, was, to ->
        assertEquals(page, was)
        if (dies?.invoke() == true) throw Killed()
        page = to
        if (dies?.invoke() == true) throw Killed()
    }, { file, bytes -> file.writeBytes(bytes) }, { now })
    private var held = held()

    private fun say(words: String, near: String = "Plan") {
        val file = File(dir, "%03d.ogg".format(said++))
        held.note(file, JSONObject().put("name", "A").put("near", near).put("once", words))
        file.writeText(words)
    }
    private var said = 0

    private fun here() = held.here({ able }, { near }, { ears(String(it)) }) { _, _ -> }

    // The laptop: what it has done, and its own note of it.
    private val done = mutableListOf<String>()
    private fun laptop(answers: Boolean = true, arrives: Boolean = true, hears: Boolean = true) {
        for (voice in held.toSend()) {
            val reply = held.send(voice) {
                val once = held.about(voice)!!.getString("once")
                when {
                    !arrives -> Laptop.Reply.Failed("away", reached = false, sent = false)
                    !hears && once !in done -> Laptop.Reply.Failed("deaf", code = 503, error = Laptop.NOT_HEARD)
                    else -> {
                        if (once !in done) done += once
                        if (answers) Laptop.Reply.Body("{}") else Laptop.Reply.Failed("away", reached = false)
                    }
                }
            }
            if (reply is Laptop.Reply.Body) held.delete(voice)
        }
    }

    private fun times(words: String) = page.split("\n\n").count { it == words } + done.count { it == words }

    @Test fun `with the laptop away the words are in the page where they were said, in order, and the recording is gone`() {
        say("one"); say("two")
        here()
        assertEquals("Plan\n\none\n\ntwo\n\nThe end", page)
        assertTrue(dir.list()!!.isEmpty())
        near = true
        laptop()
        assertEquals("the laptop is never given them", emptyList<String>(), done)
    }

    @Test fun `with the laptop there, or a phone that cannot, it waits for the laptop`() {
        say("one")
        near = true; here()
        near = false; able = false; here()
        able = true; ears = { null }; here()
        assertEquals("Plan\n\nThe end", page)
        laptop()
        assertEquals(1, times("one"))
    }

    @Test fun `what may be on the laptop already waits for it, and is there once`() {
        say("one")
        laptop(answers = false)
        here()
        held = held(); here()
        assertEquals("Plan\n\nThe end", page)
        laptop()
        assertEquals(1, times("one"))
        assertTrue(held.all().isEmpty())
    }

    @Test fun `what never got there, or was not heard there, the phone takes over`() {
        say("one")
        laptop(arrives = false); here()
        assertEquals(1, times("one"))
        say("two")
        near = true
        laptop(hears = false); here()
        assertEquals(1, times("two"))
        assertEquals(emptyList<String>(), done)
    }

    @Test fun `words that were changed since stay as they were changed`() {
        say("one")
        here()
        page = page.replace("one", "won")
        near = true
        here(); laptop(); held = held(); here()
        assertEquals("Plan\n\nwon\n\nThe end", page)
    }

    @Test fun `words that stand there already are not taken for the new ones`() {
        page = "Plan\n\nyes"
        say("yes", "")
        here()
        assertEquals("Plan\n\nyes\n\nyes", page)
    }

    @Test fun `it goes after the paragraph it was said after, or at the end`() {
        assertEquals("## Plan\n\nso\n\nEnd", Held.after("## Plan\n\nEnd", "## Plan", "so"))
        assertEquals("a\nb\n\nso", Held.after("a\nb", "a", "so"))
        assertEquals("a\n\nso", Held.after("a", "gone", "so"))
        assertEquals("so", Held.after("", "x", "so"))
    }

    @Test fun `whatever goes wrong and whenever, nothing is lost and nothing is there twice`() {
        for (seed in 0 until 2000) {
            val dice = Random(seed)
            dir.listFiles()!!.forEach { it.delete() }
            page = "Plan\n\nThe end"; done.clear(); held = held(); dies = null; said = 0
            val all = mutableListOf<String>()
            repeat(25) {
                now += dice.nextLong(40_000)
                when (dice.nextInt(7)) {
                    0, 1 -> say("words $it".also { all += it })
                    2 -> near = !near
                    3 -> { ears = if (dice.nextBoolean()) ({ it }) else ({ null }); able = dice.nextInt(4) > 0 }
                    4 -> laptop(dice.nextBoolean(), dice.nextBoolean(), dice.nextInt(4) > 0)
                    5 -> { dies = { dice.nextInt(3) == 0 }; try { here() } catch (e: Killed) { held = held() }; dies = null }
                    6 -> here()
                }
                for (one in all) {
                    val kept = held.all().any { String(it.readBytes()) == one }
                    assertTrue("$seed: $one twice", times(one) <= 1)
                    assertTrue("$seed: $one lost", kept || times(one) == 1)
                }
            }
            able = true; near = true; here(); laptop(); here()
            for (one in all) assertEquals("$seed: $one in the end", 1, times(one))
        }
    }
}
