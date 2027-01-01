package no.michelli.erle

import android.content.Context

/**
 * Where the laptop is, and the key that lets this type on it.
 *
 * In the app's private preferences, never in a log or a URL: it is a password for pressing keys
 * on somebody's computer.
 */
object Config {
    private fun prefs(c: Context) = c.getSharedPreferences("erle", Context.MODE_PRIVATE)

    fun host(c: Context): String = prefs(c).getString("host", "") ?: ""
    fun key(c: Context): String = prefs(c).getString("key", "") ?: ""

    fun save(c: Context, host: String, key: String) {
        prefs(c).edit().apply {
            if (key.trim() != key(c)) remove("guest")
            if (key.trim() != key(c) || Laptop.address(host) != host(c)) remove("editor")
            putString("host", Laptop.address(host))
            putString("key", key.trim())
            remove("near")
        }.apply()
    }

    /** Whether the laptop is somebody else's: it hears and keeps notes, and nothing is typed on it. */
    fun guest(c: Context) = prefs(c).getBoolean("guest", false)
    fun saveGuest(c: Context, on: Boolean) = prefs(c).edit().putBoolean("guest", on).apply()

    /** Whether the laptop has an AI editor, as it said last. */
    fun editor(c: Context) = prefs(c).getBoolean("editor", false)
    fun saveEditor(c: Context, on: Boolean) = prefs(c).edit().putBoolean("editor", on).apply()

    /** Whether there is a laptop. */
    fun ready(c: Context) = host(c).isNotEmpty() && key(c).isNotEmpty()

    /** Whether somebody can listen: the laptop, or the phone itself. */
    fun hears(c: Context) = ready(c) || Ears.there(c)

    /** Whether the floating button is wanted. On once Android allows it, until it is hidden. */
    /** Whether a note opens on the page written in Blood ([Blood]) and not on the one in Kotlin ([Page]). */
    fun newPage(c: Context) = prefs(c).getBoolean("new page", false)
    fun saveNewPage(c: Context, on: Boolean) = prefs(c).edit().putBoolean("new page", on).apply()

    fun floating(c: Context) = prefs(c).getBoolean("floating", true)
    fun saveFloating(c: Context, on: Boolean) = prefs(c).edit().putBoolean("floating", on).apply()

    /** Where somebody dragged the button to in this app, or null. */
    fun place(c: Context, app: String): Pair<Int, Int>? =
        prefs(c).getString("place $app", null)?.split(' ')?.let { (x, y) -> x.toInt() to y.toInt() }
    fun savePlace(c: Context, app: String, x: Int, y: Int) = prefs(c).edit().putString("place $app", "$x $y").apply()

    /** Whether the button is hidden in this app. */
    fun hidden(c: Context, app: String) = prefs(c).getBoolean("hidden $app", false)
    fun hide(c: Context, app: String, on: Boolean) =
        prefs(c).edit().apply { if (on) putBoolean("hidden $app", true) else remove("hidden $app") }.apply()
}
