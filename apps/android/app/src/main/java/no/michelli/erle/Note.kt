package no.michelli.erle

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.inputmethod.EditorInfo
import androidx.appcompat.widget.AppCompatEditText
import androidx.core.widget.doAfterTextChanged

/** What is asked about the marks on the page, written. While it is said instead, it shows the voice. */
class Note(c: Context, changed: () -> Unit, send: () -> Unit) : AppCompatEditText(c) {
    private fun dp(n: Float) = Look.dp(context, n)
    private val ground = GradientDrawable().apply { cornerRadius = dp(8f).toFloat(); setColor(Look.float(c)) }
    private val pen = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND; strokeWidth = dp(2f).toFloat() }
    private val levels = ArrayDeque<Float>()
    private var setting = false

    /** The microphone is open for it. */
    var listening = false
        set(to) {
            if (to == field) return
            field = to
            levels.clear()
            edge()
            isCursorVisible = !to
            setTextColor(if (to) 0 else Look.ink(context))
            setHintTextColor(if (to) 0 else Look.faint(context))
        }

    init {
        background = ground
        elevation = dp(2f).toFloat()
        gravity = Gravity.CENTER_VERTICAL
        minHeight = dp(56f)
        setPadding(dp(12f), dp(12f), dp(12f), dp(12f))
        Look.label(this, 17f, Look.ink(c))
        setHintTextColor(Look.faint(c))
        // Lines as it needs them, and the key under them sends.
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
        setHorizontallyScrolling(false)
        maxLines = 4
        imeOptions = EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_EXTRACT_UI
        setOnEditorActionListener { _, action, _ -> (action == EditorInfo.IME_ACTION_SEND).also { if (it) send() } }
        doAfterTextChanged { if (!setting) changed() }
        edge()
    }

    private fun edge() = ground.setStroke(dp(if (listening) 2f else 1f), if (listening) Look.live(context) else Look.rule(context))

    /** The request says this, and it was not typed. */
    fun show(words: String) {
        if (words == text.toString()) return
        setting = true
        setText(words)
        setSelection(words.length)
        setting = false
    }

    fun hear(level: Float) { levels.addLast(level.coerceIn(0f, 1f)); invalidate() }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        if (!listening) return
        val step = dp(5f).toFloat()
        val room = width - 2 * dp(16f)
        while (levels.size > room / step) levels.removeFirst()
        pen.color = Look.live(context)
        val middle = height / 2f
        levels.forEachIndexed { i, level ->
            val half = dp(1f) + level * dp(14f)
            canvas.drawLine(dp(16f) + i * step, middle - half, dp(16f) + i * step, middle + half, pen)
        }
    }
}
