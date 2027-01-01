package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import androidx.core.graphics.ColorUtils

/** The mark for a word that was found: a thin wave in the colour of the slip. Thicker under the word that is offered. */
class Wave(private val c: Context) {
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val ground = Paint()
    private val path = Path()

    fun draw(canvas: Canvas, from: Float, to: Float, y: Float, slip: Slip, offered: Boolean) {
        if (slip.asks) return question(canvas, from, to, y, slip, offered)
        pen.color = if (offered && slip == Slip.NONE) Look.ink(c) else Look.slip(c, slip)
        pen.strokeWidth = c.resources.displayMetrics.density * if (offered) 2f else 1f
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

    /** Not a mistake: dashes under a word that is asked about, and dots under one that could say who did it. */
    private fun question(canvas: Canvas, from: Float, to: Float, y: Float, slip: Slip, offered: Boolean) {
        val dp = c.resources.displayMetrics.density
        pen.color = if (offered) Look.ink(c) else Look.slip(c, slip)
        pen.strokeWidth = 2 * dp
        val (long, gap) = if (slip == Slip.DOUBT) 5 * dp to 5 * dp else 0f to 5 * dp
        var x = from + dp
        while (x + long <= to) {
            if (long > 0) canvas.drawLine(x, y, x + long, y, pen) else canvas.drawPoint(x, y, pen)
            x += long + gap
        }
    }

    /** Behind the word that is offered, as behind what could stand there. It lies over the word, so it is thin. */
    fun ground(canvas: Canvas, from: Float, top: Float, to: Float, foot: Float, slip: Slip) {
        ground.color = ColorUtils.setAlphaComponent(if (slip.calm) Look.live(c) else Look.slip(c, slip), 36)
        canvas.drawRect(from, top, to, foot, ground)
    }

    /** Under a word that is the writer's own again: a straight line, as quiet as a rule. */
    fun straight(canvas: Canvas, from: Float, to: Float, y: Float) {
        pen.color = Look.faint(c)
        pen.strokeWidth = c.resources.displayMetrics.density
        canvas.drawLine(from, y, to, y, pen)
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
        for ((find, box) in words) {
            val from = (box.left - at[0]).toFloat()
            val to = (box.right - at[0]).toFloat()
            val y = (box.bottom - at[1]).toFloat()
            if (find == offered) wave.ground(canvas, from, (box.top - at[1]).toFloat(), to, y, find.slip)
            wave.draw(canvas, from, to, y, find.slip, find == offered)
        }
    }
}
