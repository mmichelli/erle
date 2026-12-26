package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.view.View

/** The one mark for a word that was found: a thin wave under it. Darker under the word that is offered. */
class Wave(private val c: Context) {
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val path = Path()

    fun draw(canvas: Canvas, from: Float, to: Float, y: Float, offered: Boolean) {
        pen.color = if (offered) Look.ink(c) else Look.faint(c)
        pen.strokeWidth = c.resources.displayMetrics.density * if (offered) 1.25f else 1f
        val half = Look.dp(c, 3f).toFloat()
        path.reset()
        path.moveTo(from, y)
        var x = from
        var rise = -Look.dp(c, 2.5f).toFloat()
        while (x < to) { path.rQuadTo(half / 2, rise, half, 0f); x += half; rise = -rise }
        canvas.save()
        canvas.clipRect(from, y - half, to, y + half)
        canvas.drawPath(path, pen)
        canvas.restore()
    }
}

/** The waves under the words of another app, on a pane over the whole screen that takes no touches. */
class Waves(c: Context) : View(c) {
    private val wave = Wave(c)
    private var words: List<Pair<Find, Box>> = emptyList()
    private var offered: Find? = null
    private val at = IntArray(2)

    fun show(words: List<Pair<Find, Box>>, offered: Find?) {
        if (words == this.words && offered == this.offered) return
        this.words = words
        this.offered = offered
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        getLocationOnScreen(at)
        for ((find, box) in words)
            wave.draw(canvas, (box.left - at[0]).toFloat(), (box.right - at[0]).toFloat(), (box.bottom - at[1]).toFloat(), find == offered)
    }
}
