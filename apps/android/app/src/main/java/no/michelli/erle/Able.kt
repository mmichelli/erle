package no.michelli.erle

import android.app.Activity
import android.os.Build
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView

/** In [Setup]: what this phone can do by itself when the laptop is away, and the language to get for it. */
class Able(private val on: Activity) {
    val view = LinearLayout(on).apply { orientation = LinearLayout.VERTICAL; setPadding(0, 0, 0, Look.dp(on, 24f)) }
    private val told = { look() }
    private var asked = false

    fun open() { Ears.told += told; look() }
    fun close() { Ears.told -= told }

    private fun look() = Ears.look(on) { if (!on.isDestroyed) draw(it) }

    private fun row(text: String, size: Float, colour: Int) = Look.label(TextView(on), size, colour).also {
        it.text = text
        view.addView(it, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = Look.dp(on, 8f) })
    }

    private fun draw(can: Ears.Can) {
        view.removeAllViews()
        row("Speech on this phone", 14f, Look.faint(on))
        for (line in lines(can, Build.VERSION.SDK_INT, Ears.used(on))) row(line, 17f, Look.ink(on))
        if (can.onDevice) Ears.why?.let { row("Last time: $it", 17f, Look.ink(on)) }
        val get = offer(can, Ears.used(on)) ?: return
        row(if (asked) "Getting ${Tongues.short(get)}" else "Get ${Tongues.short(get)}", 17f, if (asked) Look.faint(on) else Look.ink(on)).apply {
            minHeight = Look.dp(on, 48f)
            gravity = android.view.Gravity.CENTER_VERTICAL
            if (asked) return
            paint.isFakeBoldText = true
            accessibilityDelegate = object : View.AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(v: View, info: android.view.accessibility.AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(v, info)
                    info.className = "android.widget.Button"
                }
            }
            setOnClickListener { asked = true; Ears.fetch(on, get); draw(can) }
        }
    }

    companion object {
        fun lines(can: Ears.Can, android: Int, used: List<String>): List<String> {
            fun names(tags: List<String>) = tags.map(Tongues::name).sorted().joinToString(", ")
            if (android < 33) return listOf("No: needs Android 13")
            if (!can.onDevice) return listOf("No")
            if (!can.known) return listOf("Yes, languages unknown")
            return listOf("Yes", "Ready: " + names(can.ready).ifEmpty { "none" }) +
                listOf("On the way: " to can.coming, "Can be added: " to can.more).filter { it.second.isNotEmpty() }.map { it.first + names(it.second) } +
                Tongues.each(used).filter { Tongues.like(it, can.ready + can.coming + can.more) == null }.map { "Not here: ${Tongues.short(it)}" }
        }

        /** The first language in use that the phone could have and has not. */
        fun offer(can: Ears.Can, used: List<String>) =
            Tongues.each(used).filter { Tongues.like(it, can.ready + can.coming) == null }.firstNotNullOfOrNull { Tongues.like(it, can.more) }
    }
}
