package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.text.TextPaint
import android.text.TextUtils
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View

/**
 * A handle at the right edge of something long: dragged, it goes anywhere in it, and says where
 * that is. It lies over what it moves, and takes no touch that is not on it.
 */
@SuppressLint("ViewConstructor")
class Handle(c: Context, private val on: Way) : View(c) {
    /** What it moves. */
    interface Way {
        /** How far down it is, from 0 to 1, or null when there is nowhere to go. */
        fun at(): Float?
        fun go(to: Float)
        /** Where that is. */
        fun says(): String
    }

    private fun dp(n: Float) = Look.dp(context, n).toFloat()
    private val bar = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Look.ink(c) }
    private val card = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Look.float(c); setShadowLayer(dp(12f), 0f, dp(4f), 0x33000000) }
    private val words = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Look.ink(c); typeface = Look.hand(c); isFakeBoldText = true
        textSize = android.util.TypedValue.applyDimension(android.util.TypedValue.COMPLEX_UNIT_SP, 28f, resources.displayMetrics)
    }
    private var held: Float? = null
    private var said = ""

    init { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO }

    private val tall = dp(48f)
    private fun top(at: Float) = at * (height - tall)

    override fun onDraw(canvas: Canvas) {
        val at = on.at() ?: return
        val top = top(at)
        canvas.drawRoundRect(width - dp(6f), top, width + dp(6f), top + tall, dp(3f), dp(3f), bar)
        if (held == null || said.isEmpty()) return
        val most = width - dp(56f) - dp(24f) - dp(32f)
        val text = TextUtils.ellipsize(said, words, most, TextUtils.TruncateAt.END).toString()
        val right = width - dp(56f)
        val left = right - words.measureText(text) - dp(32f)
        val high = words.fontMetrics.run { descent - ascent } + dp(24f)
        val up = (top + tall / 2 - high / 2).coerceIn(dp(8f), maxOf(dp(8f), height - high - dp(8f)))
        canvas.drawRoundRect(left, up, right, up + high, dp(12f), dp(12f), card)
        canvas.drawText(text, left + dp(16f), up + dp(12f) - words.fontMetrics.ascent, words)
    }

    @SuppressLint("ClickableViewAccessibility")      // a screen reader scrolls the list itself
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val top = top(on.at() ?: return false)
                if (e.x < width - dp(32f) || e.y !in top - dp(8f)..top + tall + dp(8f)) return false
                held = e.y - top
                said = on.says()
                performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
            }
            MotionEvent.ACTION_MOVE -> {
                on.go(((e.y - (held ?: return false)) / (height - tall)).coerceIn(0f, 1f))
                val now = on.says()
                if (now != said) performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                said = now
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> held = null
        }
        invalidate()
        return true
    }
}
