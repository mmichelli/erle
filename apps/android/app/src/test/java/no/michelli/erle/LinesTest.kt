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
 *  - the microphone is a stand-in ([StandIn]): nothing is recorded, and what it hands over is kept
 *    and sent as a recording is. The file's ears are the laptop's. The phone's own speech is a
 *    stand-in too, and is off in the file's cases: a phone without the language.
 *  - `ears back`: the phone does not send a recording that could not be read again at once, but
 *    after twenty seconds. The test moves the phone's clock.
 *
 * [NOT_TRIED] has the cases that are not tried, each with why. A case in the file that is neither
 * tried nor there fails.
 */
class LinesTest {
    companion object {
        /** Asked by no page on the phone: the list of notes is the app's own screen, and the phone has no way back a version. */
        val NOT_ASKED = setOf("notes", "find", "new", "back")

        /** What the recogniser hears, whatever is recorded. */
        const val HEARD = "the list goes out on friday"

        val NOT_TRIED = mapOf(
            "the list, and asked again only what changed" to "the list of notes is the app's own screen (Home), which asks the shelf",
            "find or create" to "finding is the app's own screen (Home)",
            "a new one, from a template, in a folder" to "a new note is made on the app's own screen, and the phone has no templates",
            "a name that is taken" to "a new note is made on the app's own screen",
            "back a version: what was said is taken back, and typing is not" to "the phone has no way back a version",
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
    /** The laptop can hear a recording. */
    @Volatile private var ears = true
    /** So many answers are lost on the way back: what was asked is done, and the phone is not told. */
    @Volatile private var lost = 0
    /** The answer to the next recording is lost. */
    @Volatile private var losing = false

    /** How many recordings came. */
    @Volatile private var says = 0

    private fun put(name: String, text: String?) = synchronized(notes) {
        changes += 1
        if (text == null) notes.remove(name) else notes[name] = Note(text, changes)
    }

    private fun note(name: String) = synchronized(notes) { notes[name]?.text }

    private fun door(port: Int) = ServerSocket().also { door ->
        door.reuseAddress = true
        door.bind(java.net.InetSocketAddress(InetAddress.getByName("127.0.0.1"), port), 20)
        Thread {
            try { while (true) door.accept().use { call -> try { answer(call) } catch (e: Exception) { /* hung up */ } } } catch (e: Exception) { /* closed */ }
        }.apply { isDaemon = true }.start()
    }

    private var laptop = door(0)

    /** Out of reach: nothing is there to knock on. And in reach again, at the same address. */
    private fun reach(on: Boolean) {
        val port = laptop.localPort
        laptop.close()
        if (on) laptop = door(port)
    }

    private class No(val code: Int, val error: String, val say: String? = null) : Exception()

    private fun answer(call: Socket) {
        // Nothing answers where the service was: whoever asks is hung up on.
        if (away) return
        val read = call.getInputStream().buffered()
        val head = generateSequence { generateSequence { read.read() }.takeWhile { it >= 0 && it != '\n'.code }.map { it.toChar() }.joinToString("").trim() }.takeWhile { it.isNotEmpty() }.toList()
        // Only a knock, to see whether somebody is in.
        if (head.isEmpty()) return
        val long = head.first { it.startsWith("Content-Length:", ignoreCase = true) }.substringAfter(':').trim().toInt()
        val said = String(read.readNBytes(long))
        val (path, query) = head[0].split(' ')[1].let { it.substringBefore('?') to it.substringAfter('?', "") }
        val (code, body) = try {
            200 to service(path, query.split('&').associate { it.substringBefore('=') to it.substringAfter('=') }, if (said.startsWith("{")) JSONObject(said) else JSONObject())
        } catch (no: No) {
            no.code to JSONObject().put("error", no.error).apply { if (no.say != null) put("say", no.say) }
        }
        if (lost > 0) { lost -= 1; return }
        val bytes = body.toString().toByteArray()
        call.getOutputStream().apply { write("HTTP/1.1 $code Said\r\nConnection: close\r\nContent-Length: ${bytes.size}\r\n\r\n".toByteArray()); write(bytes); flush() }
    }

    /** What `docs/api.md` says of the few things the phone asks for a note. */
    private fun service(path: String, asked: Map<String, String>, body: JSONObject): JSONObject = synchronized(notes) {
        fun named(): String = body.getString("name").also { name ->
            if (name.isBlank() || name.split('/').any { it.isBlank() || it.startsWith(".") }) throw No(400, "name", "That can't be a note's name")
        }
        fun parts(text: String) = text.trim('\n').split(Regex("\n{2,}")).filter { it.isNotBlank() }
        // A part has a number of its own, which stays when others come before it.
        fun id(part: String) = part.hashCode() and 0xffffff
        fun whole(name: String) = notes[name]?.let { note ->
            JSONObject().put("name", name).put("note", note.text).put("stamp", note.stamp)
                .put("blocks", JSONArray(parts(note.text).map { JSONObject().put("id", id(it)).put("text", it) }))
        } ?: throw No(404, "not there", "It's no longer there")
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
            "/doc/new" -> {
                val name = named()
                if (name in notes) throw No(409, "taken")
                put(name, "")
                whole(name)
            }
            // What was said, as a part of its own after the part `after`, or last. Whatever is recorded, it hears one thing.
            "/doc/say" -> {
                val name = java.net.URLDecoder.decode(asked.getValue("name"), "UTF-8")
                says += 1
                val stands = notes[name]?.text ?: throw No(404, "not there", "It's no longer there")
                if (!ears) throw No(503, "not heard")
                if (!taken.add(asked.getValue("once"))) return JSONObject().put("already", true)
                val all = parts(stands)
                val at = asked["after"]?.toInt()?.let { after -> all.indexOfLast { id(it) == after } + 1 }?.takeIf { it > 0 } ?: all.size
                put(name, (all.take(at) + HEARD + all.drop(at)).joinToString("\n\n") + "\n")
                if (losing) { losing = false; lost = 1 }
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
    private var mic = StandIn()
    private var desk = Lines(phone, ::check, mic) { said.put(JSONObject(it)) }
    private var asked = 0
    /** The number of the `hear` that is open, for the loudness that comes under it. */
    private var hears: Any? = null

    /** The phone's own speech: off, or it hears what the recogniser hears. */
    private fun phoneHears(on: Boolean) { Shelf.ears = Shelf.Hearer({ on }, { _, _ -> HEARD }) }

    @After fun over() {
        laptop.close()
        helper?.destroy()
        disk.deleteRecursively()
        Shelf.forget()
        Shelf.ears = Shelf.Hearer(Ears::able, Ears::hear)
        android.os.SystemClock.now = 0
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
        ears = true
        lost = 0
        phoneHears(false)
        again()
    }

    /** What the desk said about the open note by itself, in lines that answer nothing. */
    private val aboutNote = java.util.concurrent.CopyOnWriteArrayList<String>()

    /** The desk is killed, with no time to put anything away, and started again. */
    private fun again() {
        Shelf.forget()
        said.clear()
        mic = StandIn()
        aboutNote.clear()
        desk = Lines(phone, ::check, mic) { line -> JSONObject(line).let { if (it.has("note")) aboutNote += it.getString("note"); said.put(it) } }
    }

    /** Somebody speaks: waited for until a loudness above 0 has come for the `hear` that is open. */
    private fun speaks() {
        mic.level = 0.5f
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(10)
        while (System.nanoTime() < until) {
            val a = said.poll(100, TimeUnit.MILLISECONDS) ?: continue
            if (a.opt("id")?.toString() == hears.toString() && a.optDouble("level", 0.0) > 0) return
        }
        throw AssertionError("nothing said how loud it is")
    }

    /** The answer to one line. Other answers that come meanwhile are nobody's here. */
    private fun ask(line: String): JSONObject {
        val q = JSONObject(line)
        val mine = !q.has("id")
        if (mine) q.put("id", "t${++asked}")
        if (q.optString("hear") == "start") hears = q.get("id")
        desk.ask(q.toString())
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (System.nanoTime() < until) {
            val a = said.poll(100, TimeUnit.MILLISECONDS) ?: continue
            if (a.opt("id")?.toString() != q.get("id").toString()) continue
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
                    "ears away" -> ears = false
                    // What the laptop could not read is sent again after twenty seconds: they are over.
                    "ears back" -> { ears = true; android.os.SystemClock.now += 21_000 }
                    "speaks" -> speaks()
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

    @Test fun `the language of a note is in the phone's own files and in no setting, and is gone with the note`() {
        world()
        val of = "text-language:Work/Plan"
        fun language() = ask("""{"kept": "$of"}""").opt("value")
        assertEquals(JSONObject.NULL, language())
        assertEquals(0, ask("""{"keep": "$of", "value": "nb"}""").length())
        assertEquals("nb", language())
        assertTrue("${kept.keys}", kept.keys.none { "Plan" in it })
        assertTrue(File(disk, "taught").walkTopDown().none { "Plan" in it.name })
        for (no in listOf("\"Hei\"", "2")) assertEquals(no, "not kept", ask("""{"keep": "$of", "value": $no}""").optString("error"))
        assertEquals("nb", language())
        // "Find out" is nothing kept, and so is a note that is gone, or is in another laptop's folder.
        for (gone in listOf<() -> Unit>({ ask("""{"keep": "$of", "value": ""}""") }, { Taught.forget(phone, "Work/Plan") }, { Taught.forgetNotes(phone) })) {
            ask("""{"keep": "$of", "value": "nb"}""")
            gone()
            assertEquals(JSONObject.NULL, language())
        }
    }

    @Test fun `what the writer taught is in the phone's own files and in no setting, under no note's name, and only the newest`() {
        world()
        put("Work/Plan", "my friend\n")
        val one = """{"start": 3, "was": "freind", "now": "friend", "own": false}"""
        assertEquals(0, ask("""{"changed": "Work/Plan", "changes": [$one]}""").length())
        assertEquals(1, ask("""{"words": {"add": "gooseberry"}}""").getJSONArray("words").length())
        assertEquals(1, ask("""{"left": {"add": "teh"}}""").getJSONArray("left").length())
        val files = File(disk, "taught").walkTopDown().filter { it.isFile }.map { it.relativeTo(disk).path }.toList()
        assertEquals("$files", 3, files.size)
        assertTrue("$files", files.none { "Plan" in it })
        val settings = kept.values.joinToString { it.toString() }
        assertTrue(settings, listOf("gooseberry", "teh", "freind").none { it in settings })
        // What is no change changes nothing.
        for (no in listOf("""[{"start": 3, "was": "a", "now": "b"}]""", """[{"start": 3, "was": "a", "now": "b", "own": false, "more": 1}]""",
            """[{"start": -1, "was": "a", "now": "b", "own": false}]""", """[{"start": 3.5, "was": "a", "now": "b", "own": false}]""", """[$one, "x"]""")) {
            assertEquals(no, "not kept", ask("""{"changed": "Work/Plan", "changes": $no}""").optString("error"))
        }
        assertEquals(1, ask("""{"changes": "Work/Plan"}""").getJSONArray("changes").length())
        // The newest 200 changes, and the newest 2000 that were left alone.
        val many = (0 until 250).joinToString(",") { """{"start": $it, "was": "a", "now": "b", "own": false}""" }
        ask("""{"changed": "Work/Plan", "changes": [$many]}""")
        ask("""{"changes": "Work/Plan"}""").getJSONArray("changes").let { assertEquals(200 to 50, it.length() to it.getJSONObject(0).getInt("start")) }
        for (n in 0 until 2001) Taught.left(phone).add("left $n")
        ask("""{"left": {}}""").getJSONArray("left").let { assertEquals(2000 to "left 1", it.length() to it.getString(0)) }
        // A word is one word, and not one that begins with a space.
        for (no in listOf(" led", "tab\tbed", "x".repeat(41))) assertEquals(no, "not kept", ask(JSONObject().put("words", JSONObject().put("add", no)).toString()).optString("error"))
        // Another laptop has other notes: what was changed in these is gone, and the writer's own lists are the person's.
        Taught.forgetNotes(phone)
        assertEquals(0, ask("""{"changes": "Work/Plan"}""").getJSONArray("changes").length())
        assertEquals(1, ask("""{"words": {}}""").getJSONArray("words").length())
        // An empty list is no file.
        ask("""{"words": {"drop": "gooseberry"}}""")
        assertTrue(!File(disk, "taught/words").exists())
    }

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

    // ── speaking: who writes it down ────────────────────────────────────────

    private val one = """{"hear": "start", "name": "Plan", "near": "One."}"""

    /** The lines that were said to the page and answer no question: who wrote down what was said. */
    @Test fun `the note is deleted on the laptop while it is open, and what is typed stays on the phone, the page is told once, and nothing brings the note back`() {
        world()
        put("Plan", "One.\n")
        ask("""{"read": "Plan"}""")
        put("Plan", null)
        // Typed after that: it is on the phone's shelf, and the page has it.
        val typed = ask("""{"write": "Plan", "was": "One.\n", "now": "One.\n\nTwo.\n", "once": "typed-gone-1"}""".replace("\n", "\\n"))
        assertEquals("One.\n\nTwo.\n", typed.getString("text"))
        // The page asks how the note reads, as it does every second. The laptop says it is not there: it is not sent as a new one.
        for (again in 1..3) {
            val there = ask("""{"read": "Plan"}""")
            assertEquals("One.\n\nTwo.\n", there.getString("text"))
            assertTrue("it waits: $there", there.optBoolean("later"))
            assertEquals("the laptop has it again", null, note("Plan"))
        }
        assertEquals("One.\n\nTwo.\n", Shelf.sheet(phone, "Plan")?.now)
        // The page is told, once.
        assertEquals(listOf("gone"), aboutNote.toList())
        // The page closes. From then on the shelf does what it always did with words the laptop has no note for:
        // they go there as a new note, so that they are not only on the phone.
        desk.close()
        CompletableFuture<Boolean>().also { over -> Shelf.sendNow(phone) { over.complete(it) } }.get(30, TimeUnit.SECONDS)
        assertTrue(note("Plan"), reads("Plan", "One.\n\nTwo.\n"))
    }

    private fun heardBy(): List<String> = said.filter { it.has("heard") }.map { it.getString("heard") }

    private fun spoken(): JSONObject {
        assertEquals(0.0, ask(one).getDouble("level"), 0.0)
        speaks()
        said.clear()
        val heard = ArrayList<JSONObject>()
        // The line that says who heard it comes before the answer, and is kept for looking at.
        val q = JSONObject("""{"hear": "stop", "id": "stop"}""")
        desk.ask(q.toString())
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
        while (System.nanoTime() < until) {
            val a = said.poll(100, TimeUnit.MILLISECONDS) ?: continue
            if (a.opt("id") == "stop") { heard.forEach(said::put); return a.apply { remove("id") } }
            if (a.has("heard")) heard += a
        }
        throw AssertionError("no answer to stop")
    }

    @Test fun `the laptop in reach and able to hear writes down what was said, after the paragraph, and the page is told who did`() {
        world()
        put("Plan", "One.\n\nTwo.\n")
        ask("""{"read": "Plan"}""")
        phoneHears(true)        // the phone could, and is not asked to
        val answer = spoken()
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", answer.getString("text"))
        assertEquals(listOf("laptop"), heardBy())
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", note("Plan"))
        assertEquals("nothing is kept when it has landed", 0, Shelf.unheard(phone, "Plan"))
    }

    @Test fun `with the laptop out of reach the phone's own speech writes it down, and the laptop gets the words once when it is back`() {
        world()
        put("Plan", "One.\n\nTwo.\n")
        ask("""{"read": "Plan"}""")
        Shelf.settle(phone)
        reach(false)
        phoneHears(true)
        val answer = spoken()
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", answer.getString("text"))
        assertEquals(listOf("phone"), heardBy())
        assertEquals("the laptop has not got it yet", "One.\n\nTwo.\n", note("Plan"))
        reach(true)
        assertTrue(note("Plan"), reads("Plan", "One.\n\n$HEARD\n\nTwo.\n"))
        // Sent again and again, it is there once.
        repeat(3) { CompletableFuture<Boolean>().also { over -> Shelf.sendNow(phone) { over.complete(it) } }.get(30, TimeUnit.SECONDS) }
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", note("Plan"))
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", ask("""{"read": "Plan"}""").getString("text"))
    }

    @Test fun `when neither can hear it is kept and said to be later, and is in the note once when the laptop can`() {
        world()
        put("Plan", "One.\n\nTwo.\n")
        ask("""{"read": "Plan"}""")
        Shelf.settle(phone)
        reach(false)
        val answer = spoken()
        assertTrue("$answer", answer.optBoolean("later") && answer.length() == 1)
        assertEquals(emptyList<String>(), heardBy())
        assertEquals(1, Shelf.unheard(phone, "Plan"))
        // Typed meanwhile, on the phone.
        ask("""{"write": "Plan", "was": "One.\n\nTwo.\n", "now": "One.\n\nTwo, typed meanwhile.\n", "once": "typed-later-1"}""".replace("\n", "\\n"))
        // The app is killed: the recording is on the disk.
        again()
        assertEquals(1, Shelf.unheard(phone, "Plan"))
        reach(true)
        assertTrue(note("Plan"), reads("Plan", "One.\n\n$HEARD\n\nTwo, typed meanwhile.\n"))
        assertEquals(0, Shelf.unheard(phone, "Plan"))
    }

    @Test fun `a recording that is sent twice, because the answer was lost, is in the note once`() {
        world()
        put("Plan", "One.\n\nTwo.\n")
        ask("""{"read": "Plan"}""")
        // The laptop hears it and writes it down, and its answer never comes.
        losing = true
        phoneHears(true)        // the phone has words for nothing that went out: only the laptop knows what became of it
        val answer = spoken()
        assertEquals("it went out twice", 2, says)
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", note("Plan"))
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", answer.getString("text"))
        assertEquals(listOf("laptop"), heardBy())
        assertEquals(0, Shelf.unheard(phone, "Plan"))
        // And whatever is sent after that changes nothing.
        CompletableFuture<Boolean>().also { over -> Shelf.sendNow(phone) { over.complete(it) } }.get(30, TimeUnit.SECONDS)
        assertEquals("One.\n\n$HEARD\n\nTwo.\n", note("Plan"))
    }

    @Test fun `without the microphone, or with nobody to hear, it says why and records nothing`() {
        world()
        put("Plan", "One.\n")
        ask("""{"read": "Plan"}""")
        mic.why = "no microphone" to "Erle needs the microphone first"
        val no = ask(one)
        assertEquals("no microphone", no.getString("error"))
        assertEquals("Erle needs the microphone first", no.getString("say"))
        assertEquals("not listening", ask("""{"hear": "stop"}""").getString("error"))
        assertEquals(0, Shelf.unheard(phone, "Plan"))
    }

    @Test fun `the page closes while it listens, and what was said until then is kept`() {
        world()
        put("Plan", "One.\n")
        ask("""{"read": "Plan"}""")
        ask(one)
        speaks()
        desk.close()
        assertTrue(note("Plan"), reads("Plan", "One.\n\n$HEARD\n"))
    }
}
