package no.michelli.erle

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch

/** Who listens: a laptop and a phone that are both made up. */
class HearingTest {
    private val away = Heard.Trouble("away", reached = false)
    private var able = true
    private var near = true
    private var now = 0L
    private var laptop: () -> Heard = { Heard.Words("by the laptop") }
    private var phone: () -> String? = { "by the phone" }
    private val asked = mutableListOf<String>()

    private val hearing = Hearing({ able }, { near },
        { synchronized(asked) { asked += "laptop" }; laptop() }, { asked += "phone"; phone() }, { now }, every = 20)

    private fun hear(what: String = "a") = hearing.hear(what.toByteArray())

    @Test fun `the laptop listens when it is there, and the phone is not asked`() {
        assertEquals(Heard.Words("by the laptop"), hear())
        assertEquals(listOf("laptop"), asked)
    }

    @Test fun `the phone listens at once when the laptop is away`() {
        near = false
        assertEquals(Heard.Words("by the phone"), hear())
        assertEquals(listOf("phone"), asked)
    }

    @Test fun `a phone that cannot leaves it as it was`() {
        able = false; near = false; laptop = { away }
        assertEquals(away, hear())
        assertEquals(listOf("laptop"), asked)
    }

    @Test fun `a laptop that goes away in the middle is not waited for, and its late answer is nobody's`() {
        val late = CountDownLatch(1)
        laptop = { near = false; late.await(); Heard.Words("by the laptop") }
        assertEquals(Heard.Words("by the phone"), hear())
        late.countDown()
        assertEquals(listOf("laptop", "phone"), asked)
    }

    @Test fun `a slow laptop that is still there is waited for`() {
        laptop = { Thread.sleep(150); Heard.Words("by the laptop") }
        assertEquals(Heard.Words("by the laptop"), hear())
        assertEquals(listOf("laptop"), asked)
    }

    @Test fun `a laptop with nothing to listen with is helped, and one that refuses the key is heard`() {
        laptop = { Heard.Trouble("not heard", unheard = true, deaf = true) }
        assertEquals(Heard.Words("by the phone"), hear())
        laptop = { Heard.Trouble("That key isn’t right", unheard = true) }
        assertEquals("That key isn’t right", (hear("b") as Heard.Trouble).why)
    }

    @Test fun `when neither can, it is still away, so it is kept, and the phone is not asked each time`() {
        near = false; laptop = { away }; phone = { null }
        assertTrue(hear().away)
        assertTrue(hear().away)
        assertEquals(1, asked.count { it == "phone" })
        phone = { "by the phone" }
        assertEquals("another recording is tried", Heard.Words("by the phone"), hear("b"))
        now += 60_000
        assertEquals(Heard.Words("by the phone"), hear())
    }

    @Test fun `a door is knocked on, and nothing is sent`() {
        val door = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"))
        val base = "http://127.0.0.1:${door.localPort}"
        assertTrue(Reach.near(base))
        assertEquals(-1, door.accept().use { it.getInputStream().read() })
        door.close()
        assertTrue("known a moment ago", Reach.near(base))
        assertFalse(Reach.near(base, fresh = true))
        assertFalse(Reach.near("not an address"))
    }
}
