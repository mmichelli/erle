package no.michelli.erle

import android.content.Context
import org.json.JSONObject

/** The desk, on a phone. Not written yet: every line is answered as one that is no question. */
class Lines(c: Context, checker: ((JSONObject, String) -> String?)? = null, private val say: (String) -> Unit) {
    fun ask(line: String) {
        val q = try { JSONObject(line) } catch (e: Exception) { return }
        say(JSONObject().apply { q.opt("id")?.let { put("id", it) } }.toString())
    }
}
