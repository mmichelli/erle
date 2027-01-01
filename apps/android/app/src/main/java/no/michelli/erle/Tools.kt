package no.michelli.erle

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.BaseAdapter
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import androidx.core.view.ViewCompat

/** What can be open over a page, or beside it. One of them at a time. */
enum class Tool(val title: String) { MORE("More"), FOUND("To look at"), CHANGES("Changes"), FIND("Find and replace") }

/** A line of [Tools]: a heading, a hairline, or a thing to press. */
sealed class Item {
    /** What the things under it are, and how many. */
    data class Head(val words: String, val many: Int) : Item()
    object Rule : Item()

    /** [words], what is said [below] them or at their [end], and a sign beside them that does something else. */
    class Thing(val words: CharSequence, val below: CharSequence = "", val end: String = "", val sign: Int = 0, val says: String = "",
                val signed: () -> Unit = {}, val pressed: (() -> Unit)? = null) : Item()
}

/** A sheet with a name and a list, over the lower part of the page. Where the window is wide it stands beside the page. */
@SuppressLint("ViewConstructor")
class Tools(c: Context, close: () -> Unit) : LinearLayout(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val title = Look.label(TextView(c), 17f, Look.ink(c)).apply {
        typeface = Typeface.create(typeface, Typeface.BOLD)
        gravity = Gravity.CENTER_VERTICAL
        ViewCompat.setAccessibilityHeading(this, true)
    }
    /** What stands over the list: a field, or choices. */
    private val above = LinearLayout(c).apply { orientation = VERTICAL; setPadding(dp(12f), 0, dp(12f), 0) }
    private val list = ListView(c)
    private var items: List<Item> = emptyList()
    private var of: Any? = null

    /** How high it may be when it lies over the page. */
    var most = Int.MAX_VALUE
        set(to) { if (to != field) { field = to; requestLayout() } }

    init {
        orientation = VERTICAL
        background = GradientDrawable().apply { cornerRadius = dp(12f).toFloat(); setColor(Look.float(c)); setStroke(dp(1f), Look.rule(c)) }
        elevation = dp(2f).toFloat()
        isClickable = true
        clipToOutline = true
        addView(LinearLayout(c).apply {
            setPadding(dp(12f), 0, 0, 0)
            addView(title, LayoutParams(0, dp(48f), 1f))
            addView(Look.sign(c, R.drawable.ic_close, "Close", close).apply { imageTintList = ColorStateList.valueOf(Look.faint(c)) }, LayoutParams(dp(48f), dp(48f)))
        }, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        addView(above, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        list.divider = null
        list.itemsCanFocus = true
        list.isVerticalScrollBarEnabled = true
        list.clipToPadding = false
        list.setPadding(0, 0, 0, dp(12f))
        list.adapter = Rows()
        addView(list, LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    /** It shows this from here on. Nothing is made again while it is about the same: a finger may be on it. */
    fun show(tool: Tool, about: Any, over: List<View> = emptyList(), fill: () -> List<Item>) {
        val now = tool to about
        if (now == of) return
        val other = (of as? Pair<*, *>)?.first != tool
        of = now
        if (other) {
            title.text = tool.title
            ViewCompat.setAccessibilityPaneTitle(this, tool.title)
            above.removeAllViews()
            for (view in over) above.addView(view)
        }
        items = fill()
        (list.adapter as BaseAdapter).notifyDataSetChanged()
        if (other) list.setSelection(0)
    }

    /** It is closed, and what it shows next is new. */
    fun shut() { of = null; above.removeAllViews() }

    override fun onMeasure(wide: Int, high: Int) {
        if (MeasureSpec.getMode(high) == MeasureSpec.EXACTLY) return super.onMeasure(wide, high)
        val room = if (MeasureSpec.getMode(high) == MeasureSpec.UNSPECIFIED) most else minOf(most, MeasureSpec.getSize(high))
        super.onMeasure(wide, MeasureSpec.makeMeasureSpec(room, MeasureSpec.AT_MOST))
    }

    private inner class Rows : BaseAdapter() {
        override fun getCount() = items.size
        override fun getItem(at: Int) = items[at]
        override fun getItemId(at: Int) = at.toLong()
        override fun getViewTypeCount() = 3
        override fun getItemViewType(at: Int) = when (items[at]) { is Item.Head -> 0; is Item.Rule -> 1; is Item.Thing -> 2 }
        override fun isEnabled(at: Int) = false      // the row is pressed, and not the list
        override fun areAllItemsEnabled() = false
        override fun getView(at: Int, old: View?, parent: ViewGroup): View = when (val item = items[at]) {
            is Item.Head -> (old as? LinearLayout ?: head()).apply {
                (getChildAt(0) as TextView).text = item.words
                (getChildAt(1) as TextView).text = item.many.toString()
            }
            is Item.Rule -> old ?: LinearLayout(context).apply {
                setPadding(dp(12f), dp(8f), dp(12f), dp(8f))
                addView(View(context).apply { setBackgroundColor(Look.rule(context)) }, LayoutParams(MATCH_PARENT, dp(1f)))
            }
            is Item.Thing -> (old as? Thing ?: Thing()).apply { show(item) }
        }
    }

    private fun head() = LinearLayout(context).apply {
        setPadding(dp(12f), dp(12f), dp(12f), dp(4f))
        addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { ViewCompat.setAccessibilityHeading(this, true) }, LayoutParams(0, WRAP_CONTENT, 1f))
        addView(Look.label(TextView(context), 14f, Look.faint(context)).apply { fontFeatureSettings = "tnum" })
    }

    private inner class Thing : LinearLayout(context) {
        private val words = Look.label(TextView(context), 17f, Look.ink(context)).apply { maxLines = 3; ellipsize = TextUtils.TruncateAt.END }
        private val below = Look.label(TextView(context), 14f, Look.faint(context)).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END; setPadding(0, dp(4f), 0, 0) }
        private val end = Look.label(TextView(context), 17f, Look.faint(context)).apply { fontFeatureSettings = "tnum"; setPadding(dp(12f), 0, 0, 0) }
        private val sign: ImageButton = Look.sign(context, R.drawable.ic_close, "") {}
        private val press = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(48f)
            setPadding(dp(12f), dp(8f), dp(12f), dp(8f))
            addView(LinearLayout(context).apply { orientation = VERTICAL; addView(words); addView(below) }, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(end)
        }

        init {
            gravity = Gravity.CENTER_VERTICAL
            addView(press, LayoutParams(0, WRAP_CONTENT, 1f))
            addView(sign, LayoutParams(dp(48f), dp(48f)))
        }

        fun show(item: Item.Thing) {
            words.text = item.words
            below.text = item.below
            below.visibility = if (item.below.isEmpty()) GONE else VISIBLE
            end.text = item.end
            end.visibility = if (item.end.isEmpty()) GONE else VISIBLE
            press.setOnClickListener(item.pressed?.let { to -> OnClickListener { to() } })
            press.isClickable = item.pressed != null
            if (item.pressed != null) press.setBackgroundResource(Look.pressed(context)) else press.background = null
            sign.visibility = if (item.sign == 0) GONE else VISIBLE
            if (item.sign != 0) sign.setImageResource(item.sign)
            sign.contentDescription = item.says
            sign.setOnClickListener { item.signed() }
        }
    }
}
