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
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Test

/**
 * The desk on a phone, held to `spec/desk-lines.txt`: the file the desk on the laptop is held to
 * (`crates/desk/tests/lines.rs`). Every case that can be tried without a phone is.
 *
 * The world here: a phone with an empty disk, and a laptop that answers as `docs/api.md` says, on
 * this machine, with a folder that is a list in memory. The checker is `erle-phone` built for this
 * machine: ERLE_PHONE says where, or it is looked for in `target`. Without it the cases that check
 * are skipped, and said to be.
 *
 * What is not as on the laptop, and why:
 *
 *  - `desk again`: the app's memory is dropped with nothing put away ([Shelf.forget]), and the
 *    disk stays. The process is the same one.
 *  - "gets into the note by itself": on a phone Android starts that ([Later]), and here the test
 *    does what that does ([Shelf.sendNow]) while it waits in `reads`.
 *  - a sentence to show (`say`) is the phone's own where the laptop was not reached, and apostrophes
 *    are curly on a phone. The codes are the same.
 *
 * [NOT_TRIED] has the cases that are not tried, each with why. A case in the file that is neither
 * tried nor there fails.
 */
class LinesTest {
    companion object {
        /** Asked by no page on the phone: the list of notes is the app's own screen, and speaking needs a microphone. */
        val NOT_ASKED = setOf("notes", "find", "new", "back", "hear")

        val NOT_TRIED = mapOf(
            "the list, and asked again only what changed" to "the list of notes is the app's own screen (Home), which asks the shelf",
            "find or create" to "finding is the app's own screen (Home)",
            "a new one, from a template, in a folder" to "a new note is made on the app's own screen, and the phone has no templates",
            "a name that is taken" to "a new note is made on the app's own screen",
            "speaking into the page" to "needs a microphone, and the recorder is a service that only Android starts",
            "what is said goes where speaking began, and what was typed meanwhile stays" to "needs a microphone",
            "speaking when nothing can hear" to "needs a microphone",
            "speaking while the service is away" to "needs a microphone",
            "back a version: what was said is taken back, and typing is not" to "needs a microphone, and the phone has no way back a version",
        )

        private fun file(): File = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "spec/desk-lines.txt") }.first { it.exists() }

        private fun checker(): File? = (listOfNotNull(System.getenv("ERLE_PHONE")) +
            generateSequence(File("").absoluteFile) { it.parentFile }.flatMap { sequenceOf("release", "debug").map { kind -> "$it/target/$kind/erle-phone" } })
            .map(::File).firstOrNull { it.canExecute() }
    }

    /** One line of the file: its word and the rest. */
    private data class Step(val at: Int, val word: String, val rest: String)
    private data class Case(val name: String, val steps: List<Step>)

    private fun cases(): List<Case> {
        val all = mutableListOf<Case>()
        file().readLines().forEachIndexed { i, line ->
            if (line.isBlank() || line.startsWith("#")) return@forEachIndexed
            val word = line.substringBefore(' ')
            val rest = line.substringAfter(' ', "")
            if (word == "case") all += Case(rest, emptyList()) else all[all.lastIndex] = all.last().let { it.copy(steps = it.steps + Step(i + 1, word, rest)) }
        }
        return all
    }

    // ── the phone ───────────────────────────────────────────────────────────

    private var disk = Files.createTempDirectory("erle-lines").toFile()
    private val kept = HashMap<String, HashMap<String, Any?>>()

    private fun settings(name: String): SharedPreferences {
        val all = kept.getOrPut(name) { HashMap() }
        val editor = Proxy.newProxyInstance(javaClass.classLoader, arrayOf(SharedPreferences.Editor::class.java)) { me, method, args ->
            synchronized(all) {
                when {
                    method.name.startsWith("put") -> { all[args[0] as String] = args[1]; me }
                    method.name == "remove" -> { all.remove(args[0]); me }
                    method.name == "clear" -> { all.clear(); me }
                    method.name == "commit" -> true
                    else -> null
                }
            }
        }
        return Proxy.newProxyInstance(javaClass.classLoader, arrayOf(SharedPreferences::class.java)) { _, method, args ->
            synchronized(all) {
                when {
                    method.name == "edit" -> editor
                    method.name == "contains" -> args[0] in all
                    method.name == "getAll" -> HashMap(all)
                    method.name.startsWith("get") -> all[args[0]] ?: args[1]
                    else -> null
                }
            }
        } as SharedPreferences
    }

    private val phone = object : ContextWrapper(null) {
        override fun getFilesDir(): File = disk
        override fun getApplicationContext(): Context = this
        override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = settings(name)
    }

    // ── the laptop ──────────────────────────────────────────────────────────

    private class Note(val text: String, val stamp: Long)

    private val notes = LinkedHashMap<String, Note>()
    private val taken = HashSet<String>()
    private var changes = 0L
    @Volatile private var away = false
    @Volatile private var editor = true

    private fun put(name: String, text: String?) = synchronized(notes) {
        changes += 1
        if (text == null) notes.remove(name) else notes[name] = Note(text, changes)
    }

    private fun note(name: String) = synchronized(notes) { notes[name]?.text }

    private val laptop = ServerSocket(0, 20, InetAddress.getByName("127.0.0.1")).also { door ->
        Thread {
            try { while (true) door.accept().use { call -> try { answer(call) } catch (e: Exception) { /* hung up */ } } } catch (e: Exception) { /* closed */ }
        }.apply { isDaemon = true }.start()
    }

    private class No(val code: Int, val error: String, val say: String? = null) : Exception()

    private fun answer(call: Socket) {
        // Nothing answers where the service was: whoever asks is hung up on.
        if (away) return
        val read = call.getInputStream().buffered()
        val head = generateSequence { generateSequence { read.read().toChar() }.takeWhile { it != '\n' }.joinToString("").trim() }.takeWhile { it.isNotEmpty() }.toList()
        val long = head.first { it.startsWith("Content-Length:", ignoreCase = true) }.substringAfter(':').trim().toInt()
        val said = String(read.readNBytes(long))
        val (path, query) = head[0].split(' ')[1].let { it.substringBefore('?') to it.substringAfter('?', "") }
        val (code, body) = try {
            200 to service(path, query.split('&').associate { it.substringBefore('=') to it.substringAfter('=') }, if (said.startsWith("{")) JSONObject(said) else JSONObject())
        } catch (no: No) {
            no.code to JSONObject().put("error", no.error).apply { if (no.say != null) put("say", no.say) }
        }
        val bytes = body.toString().toByteArray()
        call.getOutputStream().apply { write("HTTP/1.1 $code Said\r\nConnection: close\r\nContent-Length: ${bytes.size}\r\n\r\n".toByteArray()); write(bytes); flush() }
    }

    /** What `docs/api.md` says of the few things the phone asks for a note. */
    private fun service(path: String, asked: Map<String, String>, body: JSONObject): JSONObject = synchronized(notes) {
        fun named(): String = body.getString("name").also { name ->
            if (name.isBlank() || name.split('/').any { it.isBlank() || it.startsWith(".") }) throw No(400, "name", "That can't be a note's name")
        }
        fun whole(name: String) = notes[name]?.let { JSONObject().put("name", name).put("note", it.text).put("stamp", it.stamp).put("blocks", JSONArray()) }
            ?: throw No(404, "not there", "It's no longer there")
        when (path) {
            "/docs" -> {
                val state = "s$changes"
                if (body.optString("state") == state) JSONObject().put("same", true)
                else JSONObject().put("documents", JSONArray(notes.keys)).put("changed", JSONObject(notes.mapValues { it.value.stamp })).put("state", state)
            }
            "/doc" -> whole(named())
            "/doc/write" -> {
                val name = named()
                // Done once: the second time nothing is written, and the answer has no note in it.
                if (!taken.add(asked.getValue("once"))) return JSONObject().put("already", true)
                if (body.has("patch")) throw No(409, "whole")
                val (was, now) = body.getString("was") to body.getString("now")
                val stands = notes[name]?.text
                when {
                    stands == null && was.isNotEmpty() -> throw No(404, "not there", "It's no longer there")
                    stands == null || stands == was -> put(name, now)
                    body.optBoolean("together") -> put(name, Sheet.both(was, now, stands))
                    else -> return JSONObject().put("name", name).put("changed", stands)
                }
                whole(name)
            }
            "/ask" -> when {
                !editor -> throw No(503, "no editor")
                body.optJSONArray("marks").let { it == null || it.length() == 0 } && body.optString("note").isBlank() ->
                    throw No(400, "nothing asked", "Mark the words you mean, or say what you want")
                // Whatever it is asked, the editor here says one thing, about the word `thursday`.
                else -> JSONObject().put("suggestions", JSONArray().put(JSONObject().put("sort", "query")
                    .put("start", body.getString("text").indexOf("thursday")).put("end", body.getString("text").indexOf("thursday") + 8)
                    .put("why", "Which day?").put("offers", JSONArray().put("Friday"))))
            }
            else -> throw No(404, "not there")
        }
    }

    // ── the checker ─────────────────────────────────────────────────────────

    private var helper: Process? = null
    private var reads: java.io.BufferedReader? = null
    private var named: String? = null

    private fun started(program: File): Process {
        val process = ProcessBuilder(program.path).redirectError(File("/dev/null")).start()
        helper = process
        reads = process.inputStream.bufferedReader()
        named = null
        return process
    }

    /** As [Helper.answer] asks the one the app carries. */
    @Synchronized private fun check(line: JSONObject, spelled: String): String? {
        val program = checker() ?: return null
        val process = helper?.takeIf { it.isAlive } ?: started(program)
        fun ask(one: JSONObject): String? {
            process.outputStream.apply { write((one.toString() + "\n").toByteArray()); flush() }
            return reads!!.readLine()
        }
        if (named != spelled) { ask(JSONObject().put("names", spelled)); named = spelled }
        return ask(line)
    }

    // ── the desk ────────────────────────────────────────────────────────────

    private val said = LinkedBlockingQueue<JSONObject>()
    private var desk = Lines(phone, ::check) { said.put(JSONObject(it)) }
    private var asked = 0

    @After fun over() {
        laptop.close()
        helper?.destroy()
        disk.deleteRecursively()
        Shelf.forget()
    }

    /** A new world: an empty folder, the service running on it, and a desk that keeps nothing. */
    private fun world() {
        // What the case before still sends is over first.
        CompletableFuture<Boolean>().also { over -> Shelf.sendNow(phone) { over.complete(it) } }.get(30, TimeUnit.SECONDS)
        Shelf.settle(phone)
        Shelf.forget()
        disk.deleteRecursively()
        disk = Files.createTempDirectory("erle-lines").toFile()
        kept.clear()
        settings("erle").edit().putString("host", "http://127.0.0.1:${laptop.localPort}").putString("key", "right").apply()
        synchronized(notes) { notes.clear(); taken.clear(); changes += 1 }
        away = false
        editor = true
        again()
    }

    /** The desk is killed, with no time to put anything away, and started again. */
    private fun again() {
        Shelf.forget()
        said.clear()
        desk = Lines(phone, ::check) { said.put(JSONObject(it)) }
    }

    /** The answer to one line. Other answers that come meanwhile are nobody's here. */
    private fun ask(line: String): JSONObject {
        val q = JSONObject(line)
        val mine = !q.has("id")
        if (mine) q.put("id", "t${++asked}")
        desk.ask(q.toString())
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (System.nanoTime() < until) {
            val a = said.poll(100, TimeUnit.MILLISECONDS) ?: continue
            if (a.opt("id").toString() != q.get("id").toString()) continue
            if (mine) a.remove("id")
            return a
        }
        throw AssertionError("no answer to $line")
    }

    /** Every key has to be there and no other, in any order. "*" stands for any value. */
    private fun same(want: Any?, got: Any?, where: String): String? = when {
        want == "*" -> null
        want is JSONObject -> when {
            got !is JSONObject -> "$where: $got"
            want.keySet() != got.keySet() -> "$where has ${got.keySet().sorted()}, not ${want.keySet().sorted()}"
            else -> want.keySet().firstNotNullOfOrNull { same(want.get(it), got.get(it), "$where.$it") }
        }
        want is JSONArray -> when {
            got !is JSONArray || got.length() != want.length() -> "$where: $got"
            else -> (0 until want.length()).firstNotNullOfOrNull { same(want.get(it), got.get(it), "$where[$it]") }
        }
        want is Number && got is Number -> if (want.toDouble() == got.toDouble()) null else "$where: $got"
        // A sentence to show: the phone writes its apostrophes curly.
        want is String && got is String && where.endsWith(".say") -> if (want == got.replace('’', '\'')) null else "$where: $got"
        else -> if (want == got) null else "$where: $got"
    }

    /** Within ten seconds. Meanwhile what waits is sent as Android would have it sent ([Later]). */
    private fun reads(name: String, text: String): Boolean {
        repeat(50) {
            if (note(name) == text) return true
            Shelf.settle(phone)
            Shelf.sendNow(phone) { }
            Thread.sleep(200)
        }
        return note(name) == text
    }

    /** Tries one case. What went wrong, or null. */
    private fun tried(case: Case): String? {
        world()
        var last: JSONObject? = null
        for (step in case.steps) {
            fun wrong(what: String) = "line ${step.at}, ${step.word} ${step.rest}\n    $what"
            when (step.word) {
                "note" -> put(step.rest.substringBefore(" \""), JSONObject("{\"t\": ${step.rest.substring(step.rest.indexOf(" \"") + 1)}}").getString("t"))
                "gone" -> put(step.rest, null)
                "world" -> when (step.rest) {
                    "service away" -> away = true
                    "service back" -> away = false
                    "editor away" -> editor = false
                    "desk again" -> again()
                    else -> return wrong("this world cannot do that")
                }
                "ask" -> last = if (JSONObject(step.rest).keySet().any { it in NOT_ASKED }) null else ask(step.rest)
                "answer" -> {
                    val got = last ?: continue      // to a line that no page on the phone asks
                    val want = JSONObject(step.rest)
                    // Where the laptop was not reached the phone says so in its own words, and names the laptop.
                    if (want.optString("none") == "away" && got.optString("none") == "away") want.put("say", "*")
                    same(want, got, "answer")?.let { return wrong(it + "\n    the whole answer: $got") }
                }
                "reads" -> {
                    val name = step.rest.substringBefore(" \"")
                    val text = JSONObject("{\"t\": ${step.rest.substring(step.rest.indexOf(" \"") + 1)}}").getString("t")
                    if (!reads(name, text)) return wrong("it reads ${JSONObject.quote(note(name) ?: "nothing")}")
                }
                else -> return wrong("no such word")
            }
        }
        return null
    }

    private fun checks(case: Case) = case.steps.any { it.word == "ask" && JSONObject(it.rest).keySet().any { key -> key in setOf("check", "turn", "others", "learnt", "names") } }

    @Test fun `every case in the file is tried, or is said not to be and why`() {
        val all = cases()
        assertTrue("the file has cases", all.size > 15)
        for (name in NOT_TRIED.keys) assertTrue("no case is called: $name", all.any { it.name == name })
        for (case in all.filter { it.name !in NOT_TRIED }) for (step in case.steps.filter { it.word == "ask" }) {
            val unasked = JSONObject(step.rest).keySet().any { it in NOT_ASKED }
            assertTrue("line ${step.at}: only where the service is away is a line tried around one that no page asks", !unasked || case.name == "the service away")
        }
    }

    @Test fun `the cases that need no checker`() {
        val failed = cases().filter { it.name !in NOT_TRIED && !checks(it) }.mapNotNull { case -> tried(case)?.let { "${case.name}: $it" } }
        if (failed.isNotEmpty()) fail(failed.joinToString("\n\n"))
    }

    @Test fun `the cases that check, with the phone's own checker`() {
        assumeTrue("no erle-phone for this machine: build it (cargo build -p erle-phone), or set ERLE_PHONE", checker() != null)
        val failed = cases().filter { it.name !in NOT_TRIED && checks(it) }.mapNotNull { case -> tried(case)?.let { "${case.name}: $it" } }
        if (failed.isNotEmpty()) fail(failed.joinToString("\n\n"))
    }

    // ── what the file does not say, and a phone needs ───────────────────────

    @Test fun `a note's properties are not on the page, and stay in the note`() {
        world()
        put("Plan", "---\ntags: work\n---\n\nOne.\n")
        assertEquals("One.\n", ask("""{"read": "Plan"}""").getString("text"))
        assertEquals("One.\n\nTwo.\n", ask("""{"write": "Plan", "was": "One.\n", "now": "One.\n\nTwo.\n", "once": "typed-props-1"}""".replace("\n", "\\n")).getString("text"))
        assertTrue(note("Plan"), reads("Plan", "---\ntags: work\n---\n\nOne.\n\nTwo.\n"))
    }

    @Test fun `empty lines at the end of the page stay on the page while it is written`() {
        world()
        put("Plan", "One.\n")
        ask("""{"read": "Plan"}""")
        // Enter, twice, at the end: the answer is the page as it is, or the keys would be taken away again.
        val typed = ask("""{"write": "Plan", "was": "One.\n", "now": "One.\n\n\n", "once": "typed-ends-1"}""".replace("\n", "\\n"))
        assertEquals("One.\n\n\n", typed.getString("text"))
        assertEquals("One.\n\n\n", ask("""{"read": "Plan"}""").getString("text"))
        assertEquals("One.\n\n\nTwo", ask("""{"write": "Plan", "was": "One.\n\n\n", "now": "One.\n\n\nTwo", "once": "typed-ends-2"}""".replace("\n", "\\n")).getString("text"))
        assertTrue(note("Plan"), reads("Plan", "One.\n\n\nTwo\n"))
    }

    @Test fun `a note that was read opens with the laptop out of reach, and says nothing is waiting`() {
        world()
        put("Plan", "One.\n")
        ask("""{"read": "Plan"}""")
        Shelf.settle(phone)     // a fifth of a second later it is on the disk by itself
        away = true
        again()
        val there = ask("""{"read": "Plan"}""")
        assertEquals("One.\n", there.getString("text"))
        assertTrue("nothing waits: $there", !there.has("later") && !there.has("away"))
    }

    @Test fun `a line that is no JSON is answered by nothing, and the next one is answered`() {
        world()
        desk.ask("not a line")
        assertEquals(0, ask("""{"nothing": "known"}""").length())
    }
}
