package no.michelli.erle

import java.net.InetAddress
import java.net.ServerSocket
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

class LaptopTest {
    private val text = "text/plain; charset=utf-8"

    @Test fun `an address on a private network is plain http and any other is https`() {
        assertEquals("http://100.64.0.12:8439", Laptop.address(" 100.64.0.12:8439/ "))
        assertEquals("http://laptop:8439", Laptop.address("laptop:8439"))
        assertEquals("https://laptop.example", Laptop.address("laptop.example"))
        assertEquals("https://laptop.example", Laptop.address("https://laptop.example/"))
        assertEquals("", Laptop.address("  "))
    }

    @Test fun `an invitation is an address and a key`() {
        // The laptop app and the Mac app read the same cases.
        for (case in cases("invited")) {
            val two = if (case.has("address")) case.getString("address") to case.getString("key") else null
            assertEquals("$case", two, Laptop.invited(case.getString("link")))
        }
    }

    @Test fun `what is private`() {
        for (a in listOf("10.0.0.2", "192.168.1.4:80", "172.16.0.1", "172.31.9.9", "100.64.0.1", "100.127.0.1",
                         "127.0.0.1", "laptop", "laptop.local", "laptop.tail1.ts.net", "[fd7a::1]:8439", "[::1]"))
            assertTrue(a, Laptop.isPrivate(a))
        for (a in listOf("8.8.8.8", "172.32.0.1", "172.15.0.1", "100.128.0.1", "100.63.0.1", "192.169.0.1", "laptop.example",
                         "10.0.0.2.example", "10.0.0.2@laptop.example", "[2001:db8::1]", ""))
            assertFalse(a, Laptop.isPrivate(a))
    }

    @Test fun `the key is not sent in clear to a public address`() {
        val r = Laptop.ask("http://laptop.example", "/type", "k", ByteArray(0), text, 100)
        assertTrue((r as Laptop.Reply.Failed).why, "https" in r.why)
        assertFalse(r.reached)
    }

    @Test fun `the key does not follow a redirect`() {
        val other = listening()
        other.soTimeout = 500
        val here = listening()
        val answering = Thread { here.accept().use { c ->
            val read = c.getInputStream().bufferedReader()
            while (read.readLine()?.isNotEmpty() == true) { }
            c.getOutputStream().write("HTTP/1.1 307 Over there\r\nLocation: ${at(other)}/type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".toByteArray())
        } }.apply { start() }
        val r = Laptop.ask(at(here), "/type", "k", ByteArray(0), text, 2000)
        answering.join(2000)
        assertEquals("Something went wrong (307)", (r as Laptop.Reply.Failed).why)
        assertThrows(java.net.SocketTimeoutException::class.java) { other.accept() }
        here.close(); other.close()
    }

    @Test fun `nobody there is said as nobody there`() {
        val gone = listening().let { s -> at(s).also { s.close() } }
        val r = Laptop.ask(gone, "/type", "k", ByteArray(0), text, 500) as Laptop.Reply.Failed
        assertFalse(r.reached || r.sent)
        assertFalse((Desk.read(r) as Heard.Trouble).sent)
    }

    @Test fun `no answer to what was sent is not the same as nobody there`() {
        listening().use {
            val r = Laptop.ask(at(it), "/say", "k", ByteArray(3000), text, 200) as Laptop.Reply.Failed
            assertFalse(r.reached)
            assertTrue(r.sent)
        }
    }

    @Test fun `what an answer means`() {
        assertEquals(Heard.Words("hello"), Desk.read(Laptop.Reply.Body("""{"text":"hello"}""")))
        assertTrue(Desk.read(Laptop.Reply.Body("""{"text":""}""")) is Heard.Silence)
        assertTrue(Desk.read(Laptop.Reply.Body("<html>")) is Heard.Trouble)
        assertTrue((Desk.read(Laptop.Reply.Failed("", code = 503, error = "not heard")) as Heard.Trouble).unheard)
        // It may have been typed before something on the way gave up.
        assertFalse((Desk.read(Laptop.Reply.Failed("", code = 504)) as Heard.Trouble).unheard)
    }

    @Test fun `why not is said as the laptop says it`() {
        for ((code, said, why) in listOf(
            Triple(409, """{"error":"taken","say":"That name's already taken"}""", "That name’s already taken"),
            Triple(503, """{"error":"no editor"}""", "The AI editor is off"),
            Triple(403, """{"error":"key"}""", "That key isn’t right"),
            Triple(503, """{"error":"not tidied"}""", "Something went wrong (503)"),
            Triple(404, "{}", "Your laptop needs a newer Erle"),
            Triple(502, "<html>", "Erle isn’t running on laptop"),
            Triple(500, "", "Something went wrong (500)"),
        )) assertEquals(why, Laptop.why(code, said, "laptop"))
    }

    /** Against the real service: ERLE_TEST_URL and ERLE_TEST_KEY, and ERLE_TEST_WAV for a recording. */
    @Test fun `the real service answers`() {
        val url = System.getenv("ERLE_TEST_URL"); assumeTrue(url != null)
        val key = System.getenv("ERLE_TEST_KEY") ?: ""
        assertTrue(Desk.read(Laptop.ask(url, "/type", key, ByteArray(0), text, 5000)) is Heard.Silence)
        assertEquals("That key isn’t right",
            (Laptop.ask(url, "/type", "wrong", ByteArray(0), text, 5000) as Laptop.Reply.Failed).why)
        val wav = java.io.File(System.getenv("ERLE_TEST_WAV") ?: return)
        val heard = Desk.read(Laptop.ask(url, "/transcribe", key, wav.readBytes(), "application/octet-stream", 60000))
        assertTrue("$heard", heard is Heard.Words && "river" in heard.text)
    }

    private fun listening() = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
    private fun at(s: ServerSocket) = "http://127.0.0.1:${s.localPort}"
}
