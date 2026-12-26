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

    /** The same laptop on the network at home, if there is a shorter way. [Near] chooses. */
    fun near(c: Context): String = prefs(c).getString("near", "") ?: ""

    fun save(c: Context, host: String, key: String, near: String) {
        prefs(c).edit()
            .putString("host", Laptop.address(host))
            .putString("key", key.trim())
            .putString("near", Laptop.address(near))
            .apply()
        Near.forget()
    }

    fun ready(c: Context) = host(c).isNotEmpty() && key(c).isNotEmpty()

    /** Whether the floating button is wanted. On once Android allows it, until it is hidden. */
    fun floating(c: Context) = prefs(c).getBoolean("floating", true)
    fun saveFloating(c: Context, on: Boolean) = prefs(c).edit().putBoolean("floating", on).apply()
}
