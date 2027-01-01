package no.michelli.erle

import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import java.io.File
import java.lang.reflect.Proxy
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.file.Files
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What is said into a document, from the phone's disk to a laptop that answers as `docs/api.md` says. */
class ShelfTest {
    private val disk = Files.createTempDirectory("erle").toFile()
    private val told = HashMap<String, Any?>()
    private val phone = object : ContextWrapper(null) {
        override fun getFilesDir(): File = disk
        override fun getApplicationContext(): Context = this
        override fun getSharedPreferences(name: String?, mode: Int): SharedPreferences = settings
    }
    private val settings = Proxy.newProxyInstance(javaClass.classLoader, arrayOf(SharedPreferences::class.java)) { _, method, args ->
        if (method.name.startsWith("get")) told[args[0]] ?: args[1] else null
    } as SharedPreferences

    /** The parts of the one note there is, each with its number. */
    private val blocks = mutableListOf(1 to "Plan", 2 to "The end")
    private val done = HashSet<String>()

    /** The words of these are written, and the answer does not arrive. */
    private val lost = mutableSetOf<String>()

    private val laptop = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")).also { door ->
        Thread { try { while (true) door.accept().use(::answer) } catch (e: Exception) { /* closed */ } }.start()
    }

    private fun answer(call: Socket) {
        val read = call.getInputStream().buffered()
        val head = generateSequence { generateSequence { read.read().toChar() }.takeWhile { it != '\n' }.joinToString("").trim() }.takeWhile { it.isNotEmpty() }.toList()
        val long = head.first { it.startsWith("Content-Length:", ignoreCase = true) }.substringAfter(':').trim().toInt()
        val said = String(read.readNBytes(long)).trim()
        val (path, query) = head[0].split(' ')[1].let { it.substringBefore('?') to it.substringAfter('?', "") }
        val asked = query.split('&').associate { it.substringBefore('=') to it.substringAfter('=') }
        var answer = JSONObject().put("already", true)
        if (path != "/doc/say" || done.add(asked.getValue("once"))) {
            if (path == "/doc/say") blocks.add(blocks.indexOfFirst { "${it.first}" == asked["after"] } + 1, blocks.size + 1 to said)
            answer = JSONObject().put("note", note()).put("blocks", JSONArray(blocks.map { (id, text) -> JSONObject().put("id", id).put("text", text) }))
        }
        if (!lost.remove(said)) call.getOutputStream().write("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n$answer".toByteArray())
    }

    private fun note() = blocks.joinToString("\n\n") { it.second } + "\n"

    /** Kept on the disk, and not sent before [send]. */
    private fun say(words: String) {
        Shelf.say(phone, "Plan", "Plan", words.padEnd(Desk.ENOUGH).toByteArray())
        Thread.sleep(2)     // they are named after the time
    }

    /** Whether nothing is left. */
    private fun send(): Boolean {
        told += listOf("host" to "http://127.0.0.1:${laptop.localPort}", "key" to "k")
        return CompletableFuture<Boolean>().also { over -> Shelf.sendNow(phone) { over.complete(it) } }.get(10, TimeUnit.SECONDS)
    }

    @After fun over() { laptop.close(); disk.deleteRecursively() }

    @Test fun `what is said leaves the phone, and its words are in the note once and in order`() {
        say("one")
        say("two")
        assertTrue(send())
        assertEquals("Plan\n\none\n\ntwo\n\nThe end\n", note())
        assertEquals(note(), Shelf.sheet(phone, "Plan")!!.now)
    }

    @Test fun `an answer that is lost keeps nothing on the phone, and the words are on the page`() {
        lost += "one"
        say("one")
        say("two")
        send()
        assertEquals("the answer to the first was lost", 2, Shelf.unheard(phone, "Plan"))
        assertTrue("something never leaves the phone", send())
        assertEquals(0, Shelf.unheard(phone, "Plan"))
        assertEquals("Plan\n\none\n\ntwo\n\nThe end\n", note())
        assertEquals(note(), Shelf.sheet(phone, "Plan")!!.now)
    }

    /** What was sent for is done, and the next. */
    private fun settled(what: () -> Boolean) { repeat(200) { if (what()) return; Thread.sleep(10) }; assertTrue(what()) }

    @Test fun `with no laptop nothing is waited for, and what could not be heard is kept until there is one`() {
        say("one")
        val heard = Desk.heard(phone, ByteArray(Desk.ENOUGH)) as Heard.Trouble
        assertTrue("it is kept", heard.unheard)
        assertFalse("and not asked again every few seconds", heard.away)
        assertTrue(Desk.heard(phone, ByteArray(10)) is Heard.Silence)
        Shelf.send(phone)
        Thread.sleep(50)
        assertEquals(null, Shelf.trouble)
        assertEquals(1, Shelf.unheard(phone, "Plan"))
        assertTrue(send())
        assertEquals("Plan\n\none\n\nThe end\n", note())
    }

    @Test fun `with no laptop a request is a draft again, and says why`() {
        Asks.change(phone, "Plan") { it.copy(note = "shorter?") }
        Asks.send(phone, "Plan")
        settled { Asks.of(phone, "Plan").sent == null }
        assertEquals("shorter?" to Desk.ALONE, Asks.of(phone, "Plan").let { it.note to it.why })
        Asks.change(phone, "Plan") { Request() }
    }

    @Test fun `a page written with no laptop is still there when one is filled in that does not answer`() {
        assertFalse(Shelf.has(phone))
        Shelf.new(phone, "Mine")
        Shelf.typed(phone, "Mine", "", "Hello")
        assertTrue(Shelf.has(phone))
        told += listOf("host" to "http://127.0.0.1:1", "key" to "k")
        assertTrue(Shelf.has(phone))
        assertEquals(listOf("Mine"), Shelf.list(phone).map { it.name })
        Shelf.settle(phone)
    }
}
