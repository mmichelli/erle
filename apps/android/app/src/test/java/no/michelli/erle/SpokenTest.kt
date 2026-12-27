package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SpokenTest {
    private val away = Heard.Trouble("away", reached = false)
    private var laptop: (String) -> Heard = { Heard.Words(it) }
    private var place = "a"

    private val asked = mutableListOf<String>()
    private val shelved = mutableListOf<String>()
    /** What came, where it was for, and whether something waited then. */
    private val came = mutableListOf<Triple<Heard, String, Boolean>>()

    /** Requests that are out, and what the main thread is to do, and when. */
    private val out = ArrayDeque<() -> Unit>()
    private val due = mutableListOf<Pair<Long, () -> Unit>>()
    private var now = 0L

    private val spoken: Spoken<String> = Spoken(
        { voice -> String(voice).let { asked += it; laptop(it) } },
        { out.addLast(it) },
        { wait, run -> due += now + wait to run },
        { shelved += String(it) },
        { place },
        { heard, said -> told(heard, said) })

    private fun told(heard: Heard, said: Said<String>) { came += Triple(heard, said.into, spoken.waits) }

    private fun say(what: String) = spoken.say(what.toByteArray())

    /** The one request that is out is answered, and the main thread hears of it. */
    private fun answer() {
        assertEquals(1, out.size)
        out.removeFirst()()
        pass(0)
    }

    private fun pass(time: Long) {
        now += time
        while (true) {
            val next = due.filter { it.first <= now }.minByOrNull { it.first } ?: return
            due.remove(next)
            next.second()
        }
    }

    @Test fun `away and then back`() {
        laptop = { away }
        say("one")
        answer()
        assertEquals(listOf(Triple(away, "a", true)), came)
        pass(Spoken.AGAIN - 1)
        assertTrue(out.isEmpty())
        pass(1)
        laptop = { Heard.Words("words") }
        answer()
        assertEquals(Triple(Heard.Words("words"), "a", false), came.last())
        pass(60_000)
        assertEquals(listOf("one", "one"), asked)
        assertTrue(shelved.isEmpty())
    }

    @Test fun `two are asked one at a time and in order`() {
        say("one")
        place = "b"
        say("two")
        answer()
        assertEquals(listOf("one"), asked)
        answer()
        assertEquals(listOf(Triple(Heard.Words("one"), "a", true), Triple(Heard.Words("two"), "b", false)), came)
        assertTrue(out.isEmpty())
    }

    @Test fun `one said while the laptop is away asks at once, and there is still one try every three seconds`() {
        laptop = { away }
        say("one")
        answer()
        pass(1000)
        say("two")
        answer()
        pass(Spoken.AGAIN - 1)
        assertTrue(out.isEmpty())
        pass(1)
        answer()
        assertEquals(listOf("one", "one", "one"), asked)
    }

    @Test fun `one said while another is asked about does not stop the trying`() {
        laptop = { away }
        say("one")
        say("two")
        answer()
        laptop = { Heard.Words(it) }
        pass(Spoken.AGAIN)
        answer()
        answer()
        assertEquals(listOf("one", "one", "two"), asked)
        assertFalse(spoken.waits)
    }

    @Test fun `the place goes while the laptop is away`() {
        laptop = { away }
        say("one")
        answer()
        say("two")
        place = "b"
        answer()
        assertEquals(listOf("one", "two"), shelved)
        assertEquals(Triple(away, "a", false), came.last())
        pass(60_000)
        assertTrue(out.isEmpty())
    }

    @Test fun `shelved while it is asked about, and another said after it`() {
        say("one")
        spoken.shelve()
        say("two")
        assertEquals(1, out.size)
        answer()
        assertTrue(came.isEmpty())
        answer()
        assertEquals(listOf("one"), shelved)
        assertEquals(listOf(Triple(Heard.Words("two"), "a", false)), came)
    }

    @Test fun `what could not be heard is kept, and the next is asked`() {
        val unheard = Heard.Trouble("no", unheard = true)
        laptop = { if (it == "one") unheard else Heard.Words(it) }
        say("one")
        say("two")
        answer()
        answer()
        assertEquals(listOf("one"), shelved)
        assertEquals(listOf(unheard, Heard.Words("two")), came.map { it.first })
    }

    @Test fun `what the laptop or something before it refused is kept, and told`() {
        val refused = listOf(403 to """{"error":"key"}""", 403 to "<html>", 404 to "", 500 to """{"error":"failed"}""", 502 to "<html>", 503 to "", 504 to "")
            .map { (code, said) -> Laptop.Reply.Failed(Laptop.why(code, said, "laptop"), code = code, error = Json.field(said, "error") ?: "") } + Laptop.Reply.Body("<html>")
        for ((n, reply) in refused.withIndex()) {
            laptop = { Desk.read(reply, typed = false) }
            say("$n")
            answer()
            assertEquals("$reply", (0..n).map { "$it" }, shelved)
            assertTrue("$reply", (came.last().first as Heard.Trouble).unheard)
        }
        assertFalse(spoken.waits)
    }

    @Test fun `silence and what is too long are told, and not kept`() {
        val no = Desk.read(Laptop.Reply.Failed("That’s too long to send", code = 413, error = "too big"), typed = false)
        for (heard in listOf(Heard.Silence("nothing"), no)) {
            laptop = { heard }
            say("one")
            answer()
            assertEquals(Triple(heard, "a", false), came.last())
        }
        pass(60_000)
        assertTrue(shelved.isEmpty() && out.isEmpty())
    }

    @Test fun `words go in by the first way there is, and never into another field than they were said for`() {
        val said = Said(ByteArray(0), "a", "")
        val tried = mutableListOf<String>()
        fun way(name: String, works: Boolean) = { tried += name; works }
        assertTrue(said.lands("a", way("typed", true), way("pasted", true)))
        assertTrue(said.lands("a", way("typed", false), way("pasted", true)))
        assertFalse(said.lands("a", way("typed", false), way("pasted", false)))
        assertEquals(listOf("typed", "typed", "pasted", "typed", "pasted"), tried)
        tried.clear()
        assertFalse(said.lands("b", way("typed", true), way("pasted", true)))
        assertTrue(tried.isEmpty())
    }

    @Test fun `closed while one is asked about and one waits`() {
        say("one")
        say("two")
        spoken.shelve()
        answer()
        assertEquals(listOf("one", "two"), shelved)
        assertTrue(came.isEmpty() && out.isEmpty())
    }

    @Test fun `closed between two tries`() {
        laptop = { away }
        say("one")
        answer()
        spoken.shelve()
        pass(60_000)
        assertEquals(listOf("one"), shelved)
        assertEquals(1, asked.size)
        assertFalse(spoken.waits)
    }
}
