package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.LayerDrawable
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.widget.doAfterTextChanged

/**
 * What takes more than a row to choose between: words with what each means, who did it, other
 * words by their meaning, and what is worth remembering. The same on a page and over another app.
 * It says what was pressed and not for which find: the words around it can have moved since.
 */
@SuppressLint("ViewConstructor")
class Sides(c: Context, private val take: (String) -> Unit, private val keep: () -> Unit,
            /** Over another app what is offered has the colour of the slip. On a page there is one colour. */
            private val coloured: Boolean = true) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)

    init { orientation = VERTICAL }

    private fun text(words: CharSequence, size: Float, colour: Int) = Look.label(TextView(context), size, colour).apply { text = words }
    private fun strong(t: TextView) = t.apply { typeface = Typeface.create(typeface, Typeface.BOLD) }
    private fun put(view: View, above: Float = 0f, wide: Int = MATCH_PARENT) = addView(view, LayoutParams(wide, WRAP_CONTENT).apply { topMargin = dp(above) })

    /** Which one was meant: each with what it means, side by side, and what was written apart from them. */
    fun which(find: Find) {
        removeAllViews()
        val offers = find.offers.take(MOST)
        val cards = offers.indices.map { find.cards[it] }
        val pictures = cards.map { Picture.of(context, it) }
        // On a screen that lies down there is no height for one under the other, or for an example.
        val flat = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
        val choices = LinearLayout(context).apply {
            offers.forEachIndexed { i, offer ->
                val share = if (offers.size > 1) LayoutParams(0, WRAP_CONTENT, 1f) else LayoutParams(dp(ALONE), WRAP_CONTENT)
                addView(LinearLayout(context).apply {
                    orientation = VERTICAL
                    // The words stand on one line, whether all of them have a picture or not.
                    if (pictures.any { it != null }) addView(pictures[i] ?: View(context), LayoutParams(dp(PICTURE), dp(PICTURE)).apply { bottomMargin = dp(8f) })
                    addView(Look.stand(context, shown(find, i), slip(find)) { take(offer) }, LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
                    cards[i]?.let {
                        addView(text(it.meaning, 14f, Look.ink(context)), LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(8f) })
                        if (!flat) addView(text(it.example, 14f, Look.faint(context)), LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply { topMargin = dp(4f) })
                    }
                    setOnClickListener { take(offer) }
                }, share.apply { if (i > 0) marginStart = dp(16f) })
            }
        }
        val wrote = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            val mine = find.cards.last()
            Picture.of(context, mine)?.let { addView(it, LayoutParams(dp(32f), dp(32f)).apply { marginEnd = dp(12f) }) }
            addView(LinearLayout(context).apply {
                orientation = VERTICAL
                addView(text("You wrote", 13f, Look.faint(context)))
                addView(text(find.was, 17f, Look.ink(context)))
                if (mine != null) addView(text(mine.meaning, 14f, Look.ink(context)))
            }, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(strong(Look.answer(context, "Keep", Look.ink(context)) { keep() }))
        }
        val rule = View(context).apply { setBackgroundColor(Look.rule(context)) }
        if (flat) put(LinearLayout(context).apply {
            addView(choices, LayoutParams(0, WRAP_CONTENT, 2f))
            addView(rule, LayoutParams(dp(1f), MATCH_PARENT).apply { marginStart = dp(16f); marginEnd = dp(16f) })
            addView(wrote, LayoutParams(0, WRAP_CONTENT, 1f))
        }) else {
            put(choices)
            addView(rule, LayoutParams(MATCH_PARENT, dp(1f)).apply { topMargin = dp(12f) })
            put(wrote, 8f)
        }
    }

    /** Who did it: the sentence as it would read, who else it may have been, and somebody [typed] or chosen in the field itself. */
    fun who(find: Find, typed: ((String, (String?) -> Unit) -> Unit)?, someone: () -> Unit) {
        removeAllViews()
        var now = find.offers.first()
        val main = Look.loud(Button(context)).apply {
            text = now
            textSize = 17f
            gravity = Gravity.START or Gravity.CENTER_VERTICAL
            setOnClickListener { take(now) }
        }
        val names = Wrapped(context, dp(8f))
        fun chosen(offer: String, at: Int) {
            now = offer
            main.text = offer
            for (i in 0 until names.childCount) names.getChildAt(i).isSelected = i == at
        }
        if (find.who.size > 1 || typed == null) {
            find.who.forEachIndexed { i, name -> names.addView(Look.choice(context, name) { chosen(find.offers[i], i) }) }
            if (typed == null) names.addView(Look.choice(context, "Someone else") { someone() })
            put(names)
        }
        if (typed != null) put(EditText(context).apply {
            Look.label(this, 17f, Look.ink(context))
            hint = "Someone else"
            setHintTextColor(Look.faint(context))
            background = LayerDrawable(arrayOf(ColorDrawable(Look.faint(context)), ColorDrawable(Look.float(context)))).apply { setLayerInset(1, 0, 0, 0, dp(1f)) }
            minHeight = dp(48f)
            setPadding(0, dp(8f), 0, dp(8f))
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI
            doAfterTextChanged { said ->
                val who = said.toString().trim()
                if (who.isEmpty()) chosen(find.offers.first(), 0)
                else typed(who) { offer -> if (offer != null && who == text.toString().trim()) chosen(offer, -1) }
            }
            // The sentence on the button may still be the one before the last letter.
            setOnEditorActionListener { _, action, _ ->
                val who = text.toString().trim()
                if (action == EditorInfo.IME_ACTION_DONE && who.isNotEmpty()) typed(who) { offer -> if (offer != null) take(offer) }
                action == EditorInfo.IME_ACTION_DONE
            }
        }, if (names.childCount > 0) 4f else 0f)
        put(main, 12f)
        chosen(now, 0)
    }

    /** Other words, a row or more for each thing the word can mean. */
    fun others(find: Find) {
        removeAllViews()
        find.senses.forEachIndexed { i, sense ->
            if (sense.says.isNotEmpty()) put(text(sense.says, 14f, Look.faint(context)), if (i > 0) 12f else 0f)
            put(Wrapped(context, dp(8f)).apply { for (offer in sense.offers) addView(Look.stand(context, offer) { take(offer) }) }, if (sense.says.isEmpty() && i > 0) 12f else 8f)
        }
    }

    /** The words that follow the same pattern, with the letters it is about. */
    fun remember(lessons: List<Lesson>) {
        removeAllViews()
        lessons.forEachIndexed { i, lesson ->
            put(text(lesson.name, 14f, Look.ink(context)), if (i > 0) 12f else 0f)
            put(Wrapped(context, dp(16f)).apply { for ((word, lit) in lesson.words) addView(text(Look.lit(context, word, lit), 21f, Look.ink(context))) }, 4f)
        }
    }

    private fun slip(find: Find) = if (coloured) find.slip else Slip.NONE

    /** The [i]th of what is offered, and the letters that the reason is about in the first. */
    private fun shown(find: Find, i: Int) = find.offers[i].ifEmpty { "Leave out" }.let { if (i == 0) Look.lit(context, it, find.lit, slip(find)) else it }

    companion object {
        const val MOST = 3
        private const val PICTURE = 40f

        /** One that stands alone is no wider, or a press far from it would take it. */
        private const val ALONE = 240f

        /** Whether it takes more than a row. */
        fun needs(find: Find) = find.cards.isNotEmpty() || find.slip == Slip.WHO || find.senses.isNotEmpty()
    }
}

/** No higher than [most], and what is more is scrolled to. */
@SuppressLint("ViewConstructor")
class Most(c: Context, var most: Int) : ScrollView(c) {
    init { isVerticalScrollBarEnabled = true; isScrollbarFadingEnabled = false }
    override fun onMeasure(wide: Int, high: Int) {
        val room = if (MeasureSpec.getMode(high) == MeasureSpec.UNSPECIFIED) most else minOf(most, MeasureSpec.getSize(high))
        super.onMeasure(wide, MeasureSpec.makeMeasureSpec(room, MeasureSpec.AT_MOST))
    }
}

/** Beside each other while there is room, then on the next line. */
@SuppressLint("ViewConstructor")
class Wrapped(c: Context, private val space: Int) : ViewGroup(c) {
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
