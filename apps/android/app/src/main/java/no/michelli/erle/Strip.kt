package no.michelli.erle

import android.content.Context
import android.text.TextUtils
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView

/** The strip on the keyboard: one word that was found, what could stand there, and Keep mine. */
class Strip(c: Context, private val take: (Find, String) -> Unit, private val keep: (Find) -> Unit) : LinearLayout(c) {
    private val why = Look.label(TextView(c), 14f, Look.faint(c)).apply {
        maxLines = 2
        ellipsize = TextUtils.TruncateAt.END
        setPadding(Look.dp(c, 24f), Look.dp(c, 8f), Look.dp(c, 24f), 0)
    }
    private val row = LinearLayout(c).apply { gravity = Gravity.CENTER_VERTICAL; setPadding(Look.dp(c, 12f), 0, 0, 0) }
    private val across = HorizontalScrollView(c).apply { isHorizontalScrollBarEnabled = false; addView(row) }
    /** Always in the same place, however many fixes there are. */
    private val mine = Look.answer(c, "Keep mine", Look.faint(c)) { on?.let(keep) }
    private var on: Find? = null

    init {
        orientation = VERTICAL
        setBackgroundColor(Look.float(c))
        addView(why, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(LinearLayout(c).apply {
            addView(across, LayoutParams(0, MATCH_PARENT, 1f))
            addView(mine, LayoutParams(WRAP_CONTENT, MATCH_PARENT).apply { marginEnd = Look.dp(c, 12f) })
        }, LayoutParams(MATCH_PARENT, Look.dp(c, HIGH)))
        accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    }

    fun offer(find: Find) {
        val same = on?.let { it.was == find.was && it.offers == find.offers && it.why == find.why } == true
        on = find
        if (same) return
        fill(find.why)
        mine.visibility = VISIBLE
        row.addView(Look.answer(context, find.was.replace('\n', ' '), Look.faint(context)) {}.apply {
            isClickable = false
            maxWidth = Look.dp(context, 160f)
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.MIDDLE
        })
        for (offer in find.offers.take(3)) row.addView(Look.answer(context, offer, Look.ink(context)) { on?.let { take(it, offer) } })
    }

    /** Words, or one thing to press. */
    fun say(words: String, pressed: (() -> Unit)? = null) {
        on = null
        fill("")
        mine.visibility = GONE
        row.addView(Look.answer(context, words, if (pressed == null) Look.faint(context) else Look.ink(context)) { pressed?.invoke() }
            .apply { isClickable = pressed != null })
    }

    private fun fill(reason: String) {
        why.text = reason
        why.visibility = if (reason.isEmpty()) GONE else VISIBLE
        row.removeAllViews()
        across.scrollTo(0, 0)
    }

    companion object { const val HIGH = 48f }
}
