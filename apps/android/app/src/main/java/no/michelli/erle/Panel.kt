package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import android.widget.TextView

/**
 * What is offered for some words on the page: why, what could stand there, and a way to keep them.
 * An answer that is held is [shown] on the page until it is let go.
 */
@SuppressLint("ViewConstructor")
class Panel(c: Context, private val take: (String) -> Unit, private val shown: (String?) -> Unit, keep: () -> Unit) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val why = Look.label(TextView(c), 14f, Look.ink(c)).apply {
        setPadding(0, dp(12f), 0, dp(12f))
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }
    private val answers = Wrapped(c, dp(8f))
    private val close = Look.sign(c, R.drawable.ic_close, "Dismiss", keep).apply { imageTintList = ColorStateList.valueOf(Look.faint(c)) }

    init {
        background = GradientDrawable().apply {
            cornerRadius = dp(8f).toFloat()
            setColor(Look.float(c))
            setStroke(dp(1f), Look.rule(c))
        }
        elevation = dp(2f).toFloat()
        addView(LinearLayout(c).apply {
            orientation = VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            addView(why)
            addView(answers, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(12f) })
        }, LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(12f) })
        addView(close, LayoutParams(dp(48f), dp(48f)))
    }

    fun show(find: Find) {
        say(find.why)
        for (offer in if (find.to != null) listOf("") else find.offers.take(3)) {
            val words = if (find.to != null) "Move it" else offer.ifEmpty { "Leave out" }
            answers.addView(Look.stand(context, words) { take(offer) }.apply { setOnTouchListener(Held(this, offer)) })
        }
        laid()
    }

    /** Something did not come back, and can be asked [again]. */
    fun failed(reason: String, again: () -> Unit) {
        say(reason)
        answers.addView(Look.answer(context, "Again", Look.ink(context), again).apply { typeface = Typeface.create(typeface, Typeface.BOLD); setPadding(0, 0, dp(12f), 0); gravity = Gravity.CENTER_VERTICAL })
        laid()
    }

    private fun say(reason: String) {
        why.text = reason
        why.visibility = if (reason.isEmpty()) GONE else VISIBLE
        answers.removeAllViews()
    }

    private fun laid() {
        val alone = why.visibility == GONE
        answers.visibility = if (answers.childCount == 0) GONE else VISIBLE
        // With no reason to stand beside, the cross is beside the answers.
        (answers.layoutParams as LayoutParams).topMargin = if (alone) dp(12f) else 0
        (close.layoutParams as LayoutParams).gravity = if (alone) Gravity.CENTER_VERTICAL else Gravity.TOP
    }

    /** A finger that rests on an answer sees it in the page. Lifted there, it takes it. */
    private inner class Held(private val view: View, private val offer: String) : OnTouchListener {
        private var seen = false
        private val see = Runnable { seen = true; shown(offer) }
        private fun back() { view.removeCallbacks(see); if (seen) { seen = false; shown(null) } }
        @SuppressLint("ClickableViewAccessibility")      // the press itself is the view's own
        override fun onTouch(v: View, e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> view.postDelayed(see, 200)
                MotionEvent.ACTION_MOVE -> if (e.x < 0 || e.y < 0 || e.x > view.width || e.y > view.height) back()
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> back()
            }
            return false
        }
    }

    /** Beside each other while there is room, then on the next line. */
    private class Wrapped(c: Context, private val space: Int) : ViewGroup(c) {
        override fun onMeasure(widthSpec: Int, heightSpec: Int) {
            val width = MeasureSpec.getSize(widthSpec)
            for (i in 0 until childCount) getChildAt(i).measure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.AT_MOST), MeasureSpec.UNSPECIFIED)
            setMeasuredDimension(width, each(width) { _, _, _ -> })
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            each(r - l) { child, x, y -> child.layout(x, y, x + child.measuredWidth, y + child.measuredHeight) }
        }

        /** Each one's place, and how high they all are. */
        private fun each(width: Int, at: (View, Int, Int) -> Unit): Int {
            var x = 0
            var y = 0
            var high = 0
            for (i in 0 until childCount) {
                val child = getChildAt(i)
                if (x > 0 && x + child.measuredWidth > width) { x = 0; y += high + space; high = 0 }
                at(child, x, y)
                x += child.measuredWidth + space
                high = maxOf(high, child.measuredHeight)
            }
            return y + high
        }
    }
}
