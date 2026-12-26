package no.michelli.erle

import android.Manifest
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat

/** One button: press, talk, press again, and it is typed on the laptop. */
class Home : AppCompatActivity() {
    private val ui = Handler(Looper.getMainLooper())
    private lateinit var ring: Halo
    private lateinit var word: TextView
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
        word = Look.heading(TextView(this), 40f).apply { gravity = Gravity.CENTER }
        line = Look.label(TextView(this), 15f, Look.faint(this)).apply {
            gravity = Gravity.CENTER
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
            addView(word, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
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
            !Mic.allowed(this) ->
                ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.RECORD_AUDIO), 1)
            else -> Recorder.toggle(this)
        }
    }

    /** Is the laptop there? Said before anything is, not after. */
    private fun ask() {
        if (!Config.ready(this)) { line.text = "The laptop is not set up yet."; return }
        line.text = "Asking the laptop…"
        Thread {
            val heard = Desk.answers(this)
            ui.post {
                if (Recorder.state == Recorder.Companion.State.IDLE)
                    line.text = if (heard is Heard.Trouble) heard.why else "It is typed on the laptop."
            }
        }.start()
    }

    private var last = Recorder.Companion.State.IDLE

    private val watch = object : Runnable {
        override fun run() {
            val state = Recorder.state
            ring.mood(Widget.moodOf(state))
            if (state == Recorder.Companion.State.LISTENING) ring.hear(Widget.level)
            word.text = when (state) {
                Recorder.Companion.State.LISTENING -> "Listening"
                Recorder.Companion.State.SENDING -> "Sending"
                Recorder.Companion.State.IDLE -> "Ready"
            }
            if (state != last) {
                ring.contentDescription = getString(when (state) {
                    Recorder.Companion.State.LISTENING -> R.string.stop
                    Recorder.Companion.State.SENDING -> R.string.cancel
                    Recorder.Companion.State.IDLE -> R.string.tap
                })
                line.text = when (state) {
                    Recorder.Companion.State.LISTENING -> "Press again when you are done."
                    Recorder.Companion.State.SENDING -> "Press to give up on it."
                    Recorder.Companion.State.IDLE -> Recorder.said ?: ""
                }
                last = state
            }
            ui.postDelayed(this, 125)
        }
    }
}
