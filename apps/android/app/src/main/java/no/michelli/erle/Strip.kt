package no.michelli.erle

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs

/**
 * The row on the keyboard. One word that was found: why, and what could stand there, marked as the
 * word is. Swept aside, or crossed, the word stays the writer's.
 */
@SuppressLint("ViewConstructor")
class Strip(c: Context, private val take: (Find, String) -> Unit, private val keep: (Find) -> Unit) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)

    /** An editor's reason is a sentence, and has a line of its own. */
    private val why = reason().apply { setPadding(dp(24f), dp(8f), dp(24f), 0) }
    private val row = LinearLayout(c).apply { gravity = Gravity.CENTER_VERTICAL; setPadding(dp(12f), 0, 0, 0) }
    private val across = HorizontalScrollView(c).apply { isHorizontalScrollBarEnabled = false; addView(row) }
    private val cross = Look.sign(c, R.drawable.ic_close, "Dismiss") { on?.let(keep) }.apply { imageTintList = ColorStateList.valueOf(Look.faint(c)) }
    private var on: Find? = null

    init {
        orientation = VERTICAL
        setBackgroundColor(Look.float(c))
        addView(why, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(LinearLayout(c).apply {
            addView(across, LayoutParams(0, MATCH_PARENT, 1f))
            addView(cross, LayoutParams(dp(48f), MATCH_PARENT).apply { marginEnd = dp(8f) })
        }, LayoutParams(MATCH_PARENT, dp(HIGH)))
        accessibilityLiveRegion = ACCESSIBILITY_LIVE_REGION_POLITE
    }

    private fun reason() = Look.label(TextView(context), 14f, Look.faint(context)).apply {
        maxLines = 2
        ellipsize = TextUtils.TruncateAt.END
    }

    fun offer(find: Find) {
        val same = on?.let { it.was == find.was && it.offers == find.offers && it.why == find.why } == true
        on = find
        if (same) return
        val short = find.why.length <= SHORT
        fill(if (short) "" else find.why)
        cross.visibility = VISIBLE
        if (short && find.why.isNotEmpty()) row.addView(reason().apply { text = find.why; setPadding(dp(12f), 0, 0, 0) })
        for (offer in find.offers.take(3)) {
            val words = offer.ifEmpty { "Leave out" }
            row.addView(Look.stand(context, words, find.slip) { on?.let { take(it, offer) } }.apply { minHeight = 0; setPadding(dp(12f), 0, dp(12f), dp(2f)) }, LayoutParams(WRAP_CONTENT, dp(36f)).apply { marginStart = dp(12f) })
        }
    }

    /** Words, or one thing to press. */
    fun say(words: String, pressed: (() -> Unit)? = null) {
        on = null
        fill("")
        row.addView(Look.answer(context, words, if (pressed == null) Look.faint(context) else Look.ink(context)) { pressed?.invoke() }
            .apply { isClickable = pressed != null })
    }

    private fun fill(reason: String) {
        why.text = reason
        why.visibility = if (reason.isEmpty()) GONE else VISIBLE
        cross.visibility = GONE
        row.removeAllViews()
        across.scrollTo(0, 0)
        animate().cancel()
        translationX = 0f
        alpha = 1f
    }

    // ── sweeping ────────────────────────────────────────────────────────────

    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private var downX = 0f
    private var sweeping = false
    private var speed: VelocityTracker? = null

    /** A move to the side is a sweep, also when it began on an answer: it never takes one. */
    override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) { downX = e.rawX; sweeping = false }
        if (e.actionMasked == MotionEvent.ACTION_MOVE && on != null && abs(e.rawX - downX) > slop) sweeping = true
        return sweeping
    }

    @SuppressLint("ClickableViewAccessibility")      // the cross does the same for who cannot sweep
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val find = on ?: return true
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { downX = e.rawX; speed = VelocityTracker.obtain() }
            MotionEvent.ACTION_MOVE -> {
                if (speed == null) speed = VelocityTracker.obtain()
                translationX = e.rawX - downX
                alpha = 1 - abs(translationX) / width / 2
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                val fast = speed?.run { computeCurrentVelocity(1000); xVelocity } ?: 0f
                speed?.recycle()
                speed = null
                val gone = e.actionMasked == MotionEvent.ACTION_UP && (abs(translationX) > width / 4 || abs(fast) > dp(600f) && fast * translationX > 0)
                if (gone) away(find) else animate().translationX(0f).alpha(1f).setDuration(120)
            }
        }
        // Counted on the screen, for the row moves under the finger.
        speed?.addMovement(MotionEvent.obtain(e).apply { setLocation(e.rawX, e.rawY) })
        return true
    }

    private fun away(find: Find) {
        animate().translationX(if (translationX < 0) -width.toFloat() else width.toFloat()).alpha(0f).setDuration(120).setListener(object : AnimatorListenerAdapter() {
            override fun onAnimationEnd(done: Animator) { animate().setListener(null); if (on == find) { on = null; keep(find) } }
        })
    }

    companion object {
        const val HIGH = 48f

        /** A reason no longer than this stands beside the answers. */
        private const val SHORT = 20
    }
}
