package no.michelli.erle

import org.json.JSONArray
import org.json.JSONObject

/** The cases in crates/core/tests/cases, which the other apps are tried on as well. */
fun cases(name: String): List<JSONObject> {
    val all = JSONArray(JSONObject::class.java.getResource("/$name.json")!!.readText())
    return (0 until all.length()).map { all.getJSONObject(it) }
}
