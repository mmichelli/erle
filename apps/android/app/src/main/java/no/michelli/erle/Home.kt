package no.michelli.erle

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

/** One button: press, talk, press again, and it is typed on the laptop. */
class Home : AppCompatActivity() {
    private val ui = Handler(Looper.getMainLooper())
    private lateinit var ring: Halo
    private lateinit var line: TextView

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        setContentView(screen())
        if (b == null && !Config.ready(this)) startActivity(Intent(this, Setup::class.java))
    }

    override fun onResume() {
        super.onResume()
        Bubble.asWanted(this)
        ui.post(watch)
        ask()
    }

    override fun onPause() {
        ui.removeCallbacks(watch)
        super.onPause()
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        ring = Halo(this).apply {
            contentDescription = getString(R.string.tap)
            isClickable = true
            isFocusable = true
            setOnClickListener { press() }
        }
        line = Look.label(TextView(this), 20f, Look.ink(this)).apply {
            gravity = Gravity.CENTER
            maxLines = 10
            ellipsize = TextUtils.TruncateAt.END
            setPadding(dp(24f), dp(8f), dp(24f), 0)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        val settings = Look.quiet(Button(this)).apply {
            text = "Settings"
            setOnClickListener { startActivity(Intent(this@Home, Setup::class.java)) }
        }
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setBackgroundColor(Look.page(this@Home))
            addView(View(this@Home), LinearLayout.LayoutParams(0, 0, 1f))
            addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(View(this@Home), LinearLayout.LayoutParams(0, 0, 1f))
            addView(ring, LinearLayout.LayoutParams(dp(168f), dp(168f)))
            addView(settings, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply {
                topMargin = dp(32f); bottomMargin = dp(24f)
            })
            setOnApplyWindowInsetsListener { v, insets ->
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                             insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                insets
            }
        }
    }

    private fun press() {
        when {
            !Config.ready(this) -> startActivity(Intent(this, Setup::class.java))
            !Mic.allowed(this) -> Mic.ask(this)
            else -> Recorder.toggle(this)
        }
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) press() else Mic.refused(this)
    }

    /** Is the laptop there? Said before anything is, not after. */
    private fun ask() {
        if (!Config.ready(this)) return
        Thread {
            val heard = Desk.answers(this)
            ui.post {
                if (Recorder.state != Recorder.Companion.State.IDLE) return@post
                line.text = if (heard is Heard.Trouble) heard.why else Recorder.said ?: ""
            }
        }.start()
    }

    private var last = Recorder.Companion.State.IDLE

    private val watch = object : Runnable {
        override fun run() {
            val state = Recorder.state
            ring.mood(Widget.moodOf(state))
            if (state == Recorder.Companion.State.LISTENING) ring.hear(Widget.level)
            if (state != last) {
                ring.contentDescription = getString(when (state) {
                    Recorder.Companion.State.LISTENING -> R.string.stop
                    Recorder.Companion.State.SENDING -> R.string.cancel
                    Recorder.Companion.State.IDLE -> R.string.tap
                })
                line.text = if (state == Recorder.Companion.State.IDLE) Recorder.said ?: "" else ""
                last = state
            }
            ui.postDelayed(this, 125)
        }
    }
}
