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
 * An answer that is held is [shown] on the page until it is let go. What takes more than a row is
 * in [Sides].
 */
@SuppressLint("ViewConstructor")
class Panel(c: Context, private val take: (String) -> Unit, private val shown: (String?) -> Unit, private val keep: () -> Unit,
            private val turn: (Find, String, (String?) -> Unit) -> Unit) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val why = Look.label(TextView(c), 14f, Look.ink(c)).apply {
        setPadding(0, dp(12f), 0, dp(12f))
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
    }
    private val answers = Wrapped(c, dp(8f))
    private val sides = Sides(c, take, keep, coloured = false)
    private val room = Most(c, dp(240f)).apply { addView(sides) }

    /** How high what it holds may be. More than that is scrolled to. */
    var most: Int
        get() = room.most
        set(to) { if (to != room.most) { room.most = to; room.requestLayout() } }
    private val close = Look.sign(c, R.drawable.ic_close, "Dismiss", keep).apply { imageTintList = ColorStateList.valueOf(Look.faint(c)) }

    init {
        background = GradientDrawable().apply {
            cornerRadius = dp(8f).toFloat()
            setColor(Look.float(c))
            setStroke(dp(1f), Look.rule(c))
        }
        elevation = dp(2f).toFloat()
        isClickable = true      // a press beside its words is not a press outside it
        addView(LinearLayout(c).apply {
            orientation = VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            addView(why)
            addView(answers, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(12f) })
            addView(room, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { bottomMargin = dp(12f) })
        }, LayoutParams(0, WRAP_CONTENT, 1f).apply { marginStart = dp(12f) })
        addView(close, LayoutParams(dp(48f), dp(48f)))
    }

    /** [whole]: with what the words mean and not the words alone. */
    fun show(find: Find, whole: Boolean) {
        say(find.why)
        if (whole && Sides.needs(find)) {
            when {
                find.slip == Slip.WHO -> sides.who(find, { who, done -> turn(find, who, done) }) { }
                find.senses.isNotEmpty() -> sides.others(find)
                else -> sides.which(find)
            }
            return laid(true)
        }
        for (offer in if (find.to != null) listOf("") else find.offers.take(3)) {
            val words = if (find.to != null) "Move it" else offer.ifEmpty { "Leave out" }
            val lit = if (find.to == null && offer == find.offers[0]) Look.lit(context, words, find.lit) else words
            answers.addView(Look.stand(context, lit) { take(offer) }.apply { setOnTouchListener(Held(this, offer)) })
        }
        // What was written is an answer to it too.
        if (find.slip == Slip.DOUBT) answers.addView(strong("Keep", keep))
        laid()
    }

    /** Something did not come back, and can be asked [again]. */
    fun failed(reason: String, again: () -> Unit) {
        say(reason)
        answers.addView(strong("Again", again).apply { setPadding(0, 0, dp(12f), 0); gravity = Gravity.CENTER_VERTICAL })
        laid()
    }

    /** What is worth remembering of the words that were put right. */
    fun remember(lessons: List<Lesson>) {
        say("Worth remembering")
        sides.remember(lessons)
        laid(true)
    }

    private fun strong(words: String, pressed: () -> Unit) =
        Look.answer(context, words, Look.ink(context), pressed).apply { typeface = Typeface.create(typeface, Typeface.BOLD) }

    private fun say(reason: String) {
        why.text = reason
        why.visibility = if (reason.isEmpty()) GONE else VISIBLE
        answers.removeAllViews()
    }

    private fun laid(large: Boolean = false) {
        room.visibility = if (large) VISIBLE else GONE
        room.scrollTo(0, 0)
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
}
