package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * What the field says, in the keyboard's place while it is put right. A word that was put right
 * lies on blue, and pressed it is the writer's own again. One that is not sure has its wave, and
 * is asked about below. Any other word can be pressed for other words, and under it all is what is
 * worth remembering. Drawn down, it goes.
 */
@SuppressLint("ViewConstructor")
class Review(
    c: Context, take: (Find, String) -> Unit, keep: (Find) -> Unit, private val turn: (Put) -> Unit,
    private val ask: (Find) -> Unit, private val look: (Int) -> Unit, someone: (Find) -> Unit, undo: () -> Unit, private val close: () -> Unit,
) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val said = Said(c)
    private val learnt = Sides(c, { }, { })
    private val worth = LinearLayout(c).apply {
        orientation = VERTICAL
        setPadding(dp(24f), dp(12f), dp(24f), dp(12f))
        addView(Look.title(c, "Worth remembering"))
        addView(learnt, LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8f) })
        visibility = GONE
    }
    private val scroll = ScrollView(c).apply {
        isVerticalScrollBarEnabled = false
        addView(LinearLayout(c).apply { orientation = VERTICAL; addView(said, LayoutParams(MATCH_PARENT, WRAP_CONTENT)); addView(worth, LayoutParams(MATCH_PARENT, WRAP_CONTENT)) })
    }
    private val strip = Strip(c, take, keep, someone) { }
    private val back = Look.answer(c, "Undo", Look.ink(c), undo).apply { typeface = Typeface.create(typeface, Typeface.BOLD); setPadding(dp(24f), 0, dp(24f), 0) }

    init {
        orientation = VERTICAL
        setBackgroundColor(Look.float(c))
        addView(View(c).apply { setBackgroundColor(Look.rule(c)) }, LayoutParams(MATCH_PARENT, dp(1f)))
        addView(scroll, LayoutParams(MATCH_PARENT, 0, 1f))
        addView(strip, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(LinearLayout(c).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(back, LayoutParams(WRAP_CONTENT, dp(48f)))
            addView(View(c), LayoutParams(0, 1, 1f))
            addView(Look.loud(Button(c)).apply { text = "Done"; setOnClickListener { close() } }, LayoutParams(WRAP_CONTENT, dp(48f)).apply { marginEnd = dp(24f) })
        }, LayoutParams(MATCH_PARENT, dp(72f)))
    }

    /** [put] is what was put right in [text], [open] what is not, and [asked] the one of those that is offered. */
    fun show(text: String, put: List<Put>, open: List<Find>, asked: Find?) {
        said.show(text, put, open, asked)
        back.visibility = if (put.isEmpty()) View.INVISIBLE else View.VISIBLE
        strip.visibility = if (asked == null) View.GONE else View.VISIBLE
        if (asked != null) strip.offer(asked)
        // When nothing is asked any more.
        worth.visibility = if (taught && asked == null) View.VISIBLE else View.GONE
        val now = asked?.from
        if (now != null && now != at) scroll.post { said.top(now)?.let { if (it < scroll.scrollY || it + dp(40f) > scroll.scrollY + scroll.height) scroll.smoothScrollTo(0, it - dp(8f)) } }
        at = now
    }

    /** Where the one is that was asked about last. */
    private var at: Int? = null

    /** What is worth remembering of the words that were put right. */
    fun remember(lessons: List<Lesson>) {
        taught = lessons.isNotEmpty()
        learnt.remember(lessons)
    }

    private var taught = false
    val teaches get() = worth.visibility == View.VISIBLE

    /** How high the question may be in all of [high], so that the words are still read above it. */
    fun room(high: Int) { strip.most = maxOf(dp(96f), high - dp(72f + Strip.HIGH + 72f)) }

    // ── drawn down ──────────────────────────────────────────────────────────

    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private var downX = 0f
    private var downY = 0f

    override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) { downX = e.rawX; downY = e.rawY }
        val down = e.rawY - downY
        return e.actionMasked == MotionEvent.ACTION_MOVE && down > slop && down > Math.abs(e.rawX - downX) && scroll.scrollY == 0
    }

    @SuppressLint("ClickableViewAccessibility")      // Done does the same
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_MOVE -> translationY = maxOf(0f, e.rawY - downY)
            MotionEvent.ACTION_UP -> if (translationY > height / 4) close() else animate().translationY(0f).setDuration(120)
            MotionEvent.ACTION_CANCEL -> animate().translationY(0f).setDuration(120)
        }
        return true
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        translationY = 0f
        scroll.scrollTo(0, 0)
        // In a long text the first word that was put right may be further down.
        scroll.post { said.first()?.let { if (it > scroll.height / 2) scroll.scrollTo(0, it - scroll.height / 3) } }
    }

    /** The words themselves, large enough to read, with room between the lines to press one. */
    private inner class Said(c: Context) : TextView(c) {
        private val wave = Wave(c)
        private val pen = Paint(Paint.ANTI_ALIAS_FLAG)
        private var put: List<Put> = emptyList()
        private var open: List<Find> = emptyList()
        private var asked: Find? = null

        init {
            Look.label(this, 21f, Look.ink(c))
            setPadding(dp(24f), dp(16f), dp(24f), dp(12f))
            setLineSpacing(dp(10f).toFloat(), 1f)
        }

        fun show(words: String, put: List<Put>, open: List<Find>, asked: Find?) {
            if (text.toString() != words) text = words
            this.put = put
            this.open = open
            this.asked = asked
            invalidate()
        }

        /** The top of the line that the first word that was put right is on. */
        fun first(): Int? = put.firstOrNull()?.let { top(it.start) }

        /** The top of the line that this place is on. */
        fun top(at: Int): Int? = layout?.let { totalPaddingTop + it.getLineTop(it.getLineForOffset(at.coerceAtMost(text.length))) }

        /** Each line of the words from [start] to [end]: left, top, right and the foot of its letters. */
        private fun each(start: Int, end: Int, draw: (Float, Float, Float, Float) -> Unit) {
            val lines = layout ?: return
            if (end > text.length) return
            for (line in lines.getLineForOffset(start)..lines.getLineForOffset(end)) {
                val from = maxOf(start, lines.getLineStart(line))
                val to = minOf(end, lines.getLineVisibleEnd(line))
                if (from >= to) continue
                val base = lines.getLineBaseline(line)
                val right = if (to == lines.getLineEnd(line)) lines.getLineRight(line) else lines.getPrimaryHorizontal(to)
                draw(lines.getPrimaryHorizontal(from), base + paint.fontMetrics.ascent, right, base + paint.fontMetrics.descent)
            }
        }

        override fun onDraw(canvas: Canvas) {
            canvas.save()
            canvas.translate(totalPaddingLeft.toFloat(), totalPaddingTop.toFloat())
            for (word in put) each(word.start, word.end) { left, top, right, foot ->
                if (word.back) wave.straight(canvas, left, right, foot) else ground(canvas, left, top, right, foot, Slip.NONE)
            }
            for (find in open) each(find.from, find.until) { left, top, right, foot ->
                if (find == asked) ground(canvas, left, top, right, foot, find.slip)
                wave.draw(canvas, left, right, foot, find.slip, find == asked)
            }
            canvas.restore()
            super.onDraw(canvas)
        }

        private fun ground(canvas: Canvas, left: Float, top: Float, right: Float, foot: Float, slip: Slip) {
            val out = dp(2f).toFloat()
            pen.color = Look.tint(context, slip)
            canvas.drawRect(left - out, top, right + out, foot + out, pen)
        }

        private var pressed = -1
        @SuppressLint("ClickableViewAccessibility")      // reached by the strip and by the field itself
        override fun onTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> pressed = getOffsetForPosition(e.x, e.y)
                MotionEvent.ACTION_UP -> {
                    val at = pressed
                    put.firstOrNull { at in it.start..it.end }?.let(turn)
                        ?: open.filter { at in it.from..it.until }.minByOrNull { if (it.wrong) 0 else 1 }?.let(ask) ?: look(at)
                }
            }
            return true
        }
    }
}
