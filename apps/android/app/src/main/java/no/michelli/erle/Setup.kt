package no.michelli.erle

import android.Manifest
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings as Sys
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.*
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat

/**
 * Getting it working, one thing at a time.
 *
 * One question a screen, and each answer is tried before moving on: the first step does not want
 * an address that looks right, it wants one that answered. Only two things are needed, the laptop
 * and the microphone. The rest says it is optional and can be walked past.
 */
class Setup : AppCompatActivity() {

    private val ui = Handler(Looper.getMainLooper())

    private lateinit var count: TextView
    private lateinit var bar: View
    private lateinit var barTrack: View
    private lateinit var ask: TextView
    private lateinit var why: TextView
    private lateinit var slot: FrameLayout
    private lateinit var verdict: TextView
    private lateinit var onward: Button
    private lateinit var skip: TextView

    private var step = 0

    /**
     * What the step on screen wants saved when it is left.
     *
     * Set by any step with a field in it, cleared by [show] before the next
     * one draws. Without this the only thing that ever saved an address was
     * the "Try it" button, so typing one and pressing Next discarded it in
     * silence. See [Kept].
     */
    private var keep: (() -> Unit)? = null
    private var proved = false

    /** Somewhere to type is optional; somewhere to write and a microphone are not. */
    private val steps by lazy { listOf(::laptop, ::mic, ::float, ::fill, ::done) }

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        setContentView(screen())
        show()
    }

    override fun onResume() {
        super.onResume()
        // Back from one of Android's own screens, where the answer may have
        // changed without this screen being told.
        Bubble.asWanted(this)
        if (step in 1..3) show()
    }

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)

        count = Look.label(TextView(this), 12f, Look.faint(this)).apply {
            letterSpacing = 0.09f
        }
        barTrack = View(this).apply { setBackgroundColor(Look.rule(this@Setup)) }
        bar = View(this).apply { setBackgroundColor(Look.ink(this@Setup)) }

        ask = Look.heading(TextView(this), 28f).apply {
            setLineSpacing(0f, 1.22f)
            setPadding(0, dp(26f), 0, dp(10f))
        }
        why = Look.label(TextView(this), 15f, Look.faint(this)).apply {
            setLineSpacing(0f, 1.45f)
        }
        slot = FrameLayout(this).apply { setPadding(0, dp(26f), 0, 0) }
        verdict = Look.label(TextView(this), 14f, Look.faint(this)).apply {
            setPadding(0, dp(14f), 0, 0)
        }

        onward = Look.loud(Button(this)).apply { text = "Next" }
        skip = Look.label(TextView(this), 15f, Look.faint(this)).apply {
            text = "Skip"
            setPadding(0, dp(13f), dp(20f), dp(13f))
        }

        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24f), dp(18f), dp(24f), dp(20f))
            addView(count)
            addView(FrameLayout(this@Setup).apply {
                addView(barTrack, FrameLayout.LayoutParams(MATCH_PARENT, dp(2f)))
                addView(bar, FrameLayout.LayoutParams(0, dp(2f)))
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(2f)).apply { topMargin = dp(10f) })
            addView(ask)
            addView(why)
            addView(slot, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(verdict)
            addView(LinearLayout(this@Setup).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(0, dp(18f), 0, 0)
                addView(skip)
                addView(View(this@Setup), LinearLayout.LayoutParams(0, 1, 1f))
                addView(onward)
            }, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }

        return FrameLayout(this).apply {
            setBackgroundColor(Look.page(this@Setup))
            addView(body)
            setOnApplyWindowInsetsListener { v, insets ->
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                             insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                @Suppress("DEPRECATION")
                insets.consumeSystemWindowInsets()
            }
        }
    }

    // ── the frame around each step ──────────────────────────────────────────

    private fun show() {
        proved = false
        keep = null
        slot.removeAllViews()
        verdict.text = ""
        skip.visibility = View.GONE
        onward.text = "Next"
        onward.setOnClickListener { next() }
        count.text = "STEP ${step + 1} OF ${steps.size}"
        bar.post {
            bar.layoutParams = FrameLayout.LayoutParams(
                (barTrack.width * (step + 1) / steps.size), Look.dp(this, 2f))
            bar.requestLayout()
        }
        steps[step]()
        able(proved)
    }

    private fun able(on: Boolean) {
        onward.isEnabled = on
        onward.alpha = if (on) 1f else 0.35f
    }

    private fun next() {
        // Before the step goes, not after. An address that never answered is
        // still the address that was meant, and setting one up before the far end is
        // running is the normal case rather than the odd one.
        keep?.invoke()
        if (step < steps.lastIndex) { step++; show() } else finish()
    }

    private fun optional(word: String = "Skip") {
        skip.visibility = View.VISIBLE
        skip.text = word
        skip.setOnClickListener { next() }
    }

    private fun say(good: Boolean, text: String) {
        verdict.text = text
        verdict.setTextColor(if (good) Look.live(this) else Look.faint(this))
    }

    private fun box(hint: String, value: String, password: Boolean = false) =
        EditText(this).apply {
            setText(value)
            this.hint = hint
            setHintTextColor(Look.faint(this@Setup))
            setTextColor(Look.ink(this@Setup))
            textSize = 19f
            background = null
            inputType = if (password)
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            else InputType.TYPE_TEXT_VARIATION_URI
            // After the kind of input: a password field brings its own typeface.
            typeface = Look.hand(this@Setup)
            setPadding(0, 0, 0, Look.dp(this@Setup, 10f))
        }

    private fun stack(vararg v: View) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        v.forEach { addView(it, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)) }
        addView(View(this@Setup).apply { setBackgroundColor(Look.rule(this@Setup)) },
                LinearLayout.LayoutParams(MATCH_PARENT, Look.dp(this@Setup, 1f)))
    }

    // ── the steps ───────────────────────────────────────────────────────────

    private fun laptop() {
        ask.text = "Where is the laptop?"
        why.text = "Its address on your VPN, or an https address, and the key from its setup. " +
                   "If it also has an address on your network at home, that one is used when it answers."
        val where = box("100.64.0.12:8439", Config.host(this))
        val secret = box("the key", Config.key(this), password = true)
        val here = box("at home (optional)", Config.near(this))
        val test = Look.quiet(Button(this)).apply { text = "Try it" }
        slot.addView(stack(where, secret, here, test))
        val save = {
            Config.save(this, Kept.of(where.text.toString(), Config.host(this)) ?: Config.host(this),
                        Kept.of(secret.text.toString(), Config.key(this)) ?: Config.key(this),
                        here.text.toString())
        }
        keep = save
        test.setOnClickListener {
            save()
            if (!Config.ready(this)) { say(false, "It needs both the address and the key."); return@setOnClickListener }
            say(false, "Asking ${Laptop.where(Config.host(this))}…")
            test.isEnabled = false
            Thread {
                val heard = Desk.answers(this)
                ui.post {
                    test.isEnabled = true
                    if (heard is Heard.Trouble) {
                        // Never a dead end: setting up before the laptop is running is normal.
                        say(false, heard.why)
                        optional("Carry on anyway")
                    } else {
                        proved = true
                        able(true)
                        skip.visibility = View.GONE
                        say(true, "It answered, and took the key.")
                    }
                }
            }.start()
        }
        if (Config.ready(this)) { proved = true; say(false, "Saved from before.") }
    }

    private fun mic() {
        ask.text = "May it use the microphone?"
        why.text = "Needed to hear you. It listens only between two presses."
        if (Mic.allowed(this)) {
            proved = true
            say(true, "Allowed.")
        } else {
            val go = Look.quiet(Button(this)).apply {
                text = "Allow the microphone"
                setOnClickListener {
                    ActivityCompat.requestPermissions(
                        this@Setup, arrayOf(Manifest.permission.RECORD_AUDIO), 1)
                }
            }
            slot.addView(go, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        }
    }

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        show()
    }

    private fun float() {
        ask.text = "Let it float over other apps?"
        why.text = "Optional. It puts a small button on top of whatever you are in, " +
                   "so you can talk into any app without changing keyboard."
        if (Sys.canDrawOverlays(this)) {
            proved = true
            // Allowed is not the same as on screen, and the two were on
            // different screens with nothing joining them, so there was no way
            // to get the button back once it had been hidden.
            slot.addView(Look.quiet(Button(this)).apply {
                fun draw() { text = if (Config.floating(this@Setup)) "Hide it" else "Show it" }
                draw()
                setOnClickListener {
                    val on = !Config.floating(this@Setup)
                    Config.saveFloating(this@Setup, on)
                    if (on) Bubble.start(this@Setup) else Bubble.stop(this@Setup)
                    draw()
                    say(true, if (on) "It is on screen now." else "Hidden.")
                }
            }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
            say(true, if (Config.floating(this)) "Allowed, and on screen."
                      else "Allowed, but hidden.")
        } else {
            optional()
            slot.addView(Look.quiet(Button(this)).apply {
                text = "Allow it to float"
                setOnClickListener {
                    startActivity(Intent(Sys.ACTION_MANAGE_OVERLAY_PERMISSION,
                                         android.net.Uri.parse("package:$packageName")))
                }
            }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
            say(false, "Sideloaded apps: if Android refuses, open this app's info " +
                       "screen, three dots, Allow restricted settings.")
        }
    }

    private fun fill() {
        ask.text = "Let it fill in fields?"
        why.text = "Optional, and only useful with the floating button. It is how the " +
                   "words get into another app. Without it they go to the clipboard " +
                   "and you paste them."
        if (Inserter.running()) {
            proved = true
            say(true, "Allowed.")
        } else {
            optional()
            slot.addView(Look.quiet(Button(this)).apply {
                text = "Open accessibility settings"
                setOnClickListener { startActivity(Intent(Sys.ACTION_ACCESSIBILITY_SETTINGS)) }
            }, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT))
        }
    }

    private fun done() {
        val ready = Recorder.ready(this)
        ask.text = if (ready) "Ready." else "Not quite."
        why.text = if (ready) "The big button, the widget and the tile type on the laptop. The floating " +
                              "button and the keyboard put the words where you are on this phone."
                   else "The laptop or the microphone is not set up, so nothing can be heard yet."
        proved = true
        onward.text = "Done"
        onward.setOnClickListener {
            Bubble.asWanted(this)
            startActivity(Intent(this, Home::class.java).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP))
            finish()
        }
    }
}
