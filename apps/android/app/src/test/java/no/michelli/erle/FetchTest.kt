package no.michelli.erle

import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** A download, from a server that hangs up, has nothing, or has too much. */
class FetchTest {
    private val whole = ByteArray(300_000) { (it * 7).toByte() }
    private val part = File.createTempFile("erle", "part")

    /** What was asked, and how each question is answered. */
    private val asked = mutableListOf<String>()
    private val answers = ArrayDeque<(Socket) -> Unit>()

    private val server = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).also { door ->
        Thread { try { while (true) door.accept().use { call ->
            val read = call.getInputStream().bufferedReader()
            asked += generateSequence { read.readLine() }.takeWhile { it.isNotEmpty() }.joinToString("\n")
            answers.removeFirst()(call)
        } } catch (e: Exception) { /* closed */ } }.start()
    }

    private fun says(head: String, body: ByteArray = ByteArray(0), long: Int = body.size) = answers.add { call ->
        call.getOutputStream().run { write("HTTP/1.1 $head\r\nContent-Length: $long\r\nConnection: close\r\n\r\n".toByteArray()); write(body); flush() }
    }

    private val url = "http://127.0.0.1:${server.localPort}/erle.apk"
    private fun into(stop: () -> Boolean = { false }) = Fetch.into(part, url, whole.size.toLong(), plain = true, stop = stop)

    @After fun over() { server.close(); part.delete() }

    @Test fun `one that was cut off goes on where it was`() {
        says("200 OK", whole.copyOf(100_000), long = whole.size)
        assertEquals(Fetch.End.CUT, into())
        val had = part.length().toInt()
        assertTrue("nothing was kept", had > 0)
        says("206 Partial Content", whole.copyOfRange(had, whole.size))
        assertEquals(Fetch.End.WHOLE, into())
        assertTrue("Range: bytes=$had-" in asked[1])
        assertArrayEquals(whole, part.readBytes())
    }

    @Test fun `a server that cannot go on begins again`() {
        part.writeBytes(ByteArray(1000))
        says("200 OK", whole)
        assertEquals(Fetch.End.WHOLE, into())
        assertArrayEquals(whole, part.readBytes())
    }

    @Test fun `it is not asked for again when all of it is here`() {
        part.writeBytes(whole)
        assertEquals(Fetch.End.WHOLE, into())
        assertTrue(asked.isEmpty())
    }

    @Test fun `what is too long is not read to its end`() {
        says("200 OK", ByteArray(3_000_000))
        into()
        assertTrue(part.length() < 1_000_000)
        assertTrue(part.length() > whole.size)
    }

    @Test fun `Android stops it, and what came is kept`() {
        says("200 OK", whole)
        var asked = 0
        assertEquals(Fetch.End.CUT, into { ++asked > 2 })
        assertTrue(part.length() > 0)
    }

    @Test fun `what is not there is not there`() {
        says("404 Not Found")
        assertEquals(Fetch.End.NOT, into())
        says("404 Not Found")
        assertNull(Fetch.small(url, plain = true))
    }

    @Test fun `nobody is told what phone this is`() {
        says("200 OK", "{}".toByteArray())
        assertEquals("{}", Fetch.small(url, plain = true)!!.decodeToString())
        assertTrue("User-Agent: Erle\n" in asked[0] + "\n")
        assertTrue("0.1" !in asked[0].replace("127.0.0.1", ""))
    }

    @Test fun `a list that has no end is not taken`() {
        says("200 OK", ByteArray(70_000))
        assertNull(Fetch.small(url, plain = true))
    }

    @Test fun `only over https`() {
        assertThrows(IOException::class.java) { Fetch.small(url) }
        assertEquals(Fetch.End.CUT, try { Fetch.into(part, url, 10) } catch (e: IOException) { Fetch.End.CUT })
        assertTrue(asked.isEmpty())
    }
}
