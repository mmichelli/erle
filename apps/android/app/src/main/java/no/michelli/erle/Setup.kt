package no.michelli.erle

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings as Sys
import android.text.InputType
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.*
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.widget.SwitchCompat
import androidx.core.widget.doOnTextChanged

/** The laptop, and the floating button. Tried as it is filled in; when it answers, this is done. */
class Setup : AppCompatActivity() {

    private val ui = Handler(Looper.getMainLooper())

    private lateinit var host: EditText
    private lateinit var key: EditText
    private lateinit var verdict: TextView
    private lateinit var float: SwitchCompat
    private lateinit var next: TextView

    /** The latest try. An answer to an earlier one is about an address no longer in the field. */
    private var asked = 0

    /** Opened because nothing was set up, so it goes away once something is. */
    private var first = false
    private var connected = false

    /** An invitation was taken. */
    private var came = false

    /** The button is being turned on, which takes two of Android's screens. */
    private var turningOn = false

    /** Android's accessibility screen has been opened from here. */
    private var sent = false

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        first = !Config.ready(this)
        setContentView(screen())
        val link = intent.data?.toString()
        // Android opens it with the same link again when it comes back to this from the list of apps.
        if (b == null && link != null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) invited(link) else attempt()
    }

    override fun onResume() {
        super.onResume()
        Bubble.asWanted(this)
        if (turningOn) turnOn()
        draw()
    }

    override fun onPause() {
        save()
        super.onPause()
    }

    // ── the laptop ──────────────────────────────────────────────────────────

    private fun save() {
        if (host.text.trim().startsWith(Laptop.INVITATION)) return      // it is asked about first
        Config.save(this,
            Kept.of(host.text.toString(), Config.host(this)) ?: Config.host(this),
            Kept.of(key.text.toString(), Config.key(this)) ?: Config.key(this))
    }

    /** An invitation is asked about once, and only then kept, or anything sent to where it points. */
    private fun invited(link: String) {
        fun shown() { host.setText(Config.host(this)); key.setText(Config.key(this)) }
        asked++
        shown()
        val (address, secret) = Laptop.invited(link) ?: run { verdict.text = "Not an invitation"; return }
        val before = Laptop.where(Config.host(this))
        AlertDialog.Builder(this)
            .setTitle("Connect to $address?")
            .apply { if (before.isNotEmpty() && before != address) setMessage("Instead of $before") }
            .setNegativeButton(R.string.cancel) { _, _ -> attempt() }
            .setOnCancelListener { attempt() }
            .setPositiveButton("Connect") { _, _ ->
                Shelf.move(this, address, secret) { moved ->
                    shown()
                    came = moved
                    if (moved) attempt() else verdict.text = "Not everything here is sent to $before yet"
                }
            }
            .show()
    }

    /** Only when a field is left, never while typing: the key would go to half an address. */
    private fun attempt() {
        val mine = ++asked
        connected = false
        verdict.text = ""
        if (!Config.ready(this)) return
        Thread {
            val heard = Desk.answers(this)
            ui.post {
                if (mine != asked) return@post
                connected = heard !is Heard.Trouble
                verdict.text = if (heard is Heard.Trouble) heard.why else "Connected"
                if (connected) { if (Mic.allowed(this)) settled() else Mic.ask(this) }
            }
        }.start()
    }

    private fun settled() {
        if (!connected || !(first || came)) return
        // The camera is behind this, and not Erle.
        if (came) startActivity(Intent(this, Home::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP))
        finish()
    }

    private fun left() {
        val before = Config.host(this) to Config.key(this)
        save()
        if (before != Config.host(this) to Config.key(this)) attempt()
    }

    // ── what Android has to allow ───────────────────────────────────────────

    private fun appInfo() =
        startActivity(Intent(Sys.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))

    override fun onRequestPermissionsResult(code: Int, perms: Array<out String>, got: IntArray) {
        super.onRequestPermissionsResult(code, perms, got)
        if (Mic.allowed(this)) { Bubble.asWanted(this); settled() } else Mic.refused(this)
        draw()
    }

    private fun press() {
        if (float.isChecked) turnOn() else { Config.saveFloating(this, false); Bubble.stop(this) }
        draw()
    }

    /** Over other apps first, then into their fields. Called again on the way back from each. */
    private fun turnOn() {
        val asking = !turningOn
        turningOn = true
        Config.saveFloating(this, true)
        when {
            !Sys.canDrawOverlays(this) ->
                if (asking) startActivity(Intent(Sys.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName")))
                else turningOn = false
            !Inserter.running() && !sent -> {
                sent = true
                startActivity(Intent(Sys.ACTION_ACCESSIBILITY_SETTINGS))
            }
            else -> turningOn = false
        }
        Bubble.asWanted(this)
    }

    /** What is so, not what was pressed. */
    private fun draw() {
        float.isChecked = Sys.canDrawOverlays(this) && Config.floating(this)
        next.visibility = if (float.isChecked && !Inserter.running()) View.VISIBLE else View.GONE
        // An app from outside the store is refused until this is found, and Android does not say where it is.
        next.text = if (sent) "App info → ⋮ → Allow restricted settings" else "Allow typing in other apps"
    }

    // ── the screen ──────────────────────────────────────────────────────────

    private fun screen(): View {
        fun dp(n: Float) = Look.dp(this, n)
        val rows = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(24f), dp(24f), dp(24f), dp(24f))
            // Somewhere for the focus to be other than the first field, which would open the keyboard.
            isFocusableInTouchMode = true
        }
        val wide = { LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT) }

        fun field(name: String, value: String, example: String = "", secret: Boolean = false): EditText {
            val box = EditText(this).apply {
                id = View.generateViewId()
                setText(value)
                hint = example
                textSize = 18f
                setSingleLine()
                inputType = InputType.TYPE_CLASS_TEXT or
                    if (secret) InputType.TYPE_TEXT_VARIATION_PASSWORD else InputType.TYPE_TEXT_VARIATION_URI
                typeface = Look.hand(this@Setup)    // after the input type, which brings its own
                background = null
                setPadding(0, dp(6f), 0, dp(10f))
                setOnFocusChangeListener { _, on -> if (!on) left() }
                setOnEditorActionListener { _, action, _ ->
                    if (action == EditorInfo.IME_ACTION_DONE) { save(); attempt() }
                    false
                }
            }
            rows.addView(Look.label(TextView(this), 14f, Look.faint(this)).apply { text = name; labelFor = box.id })
            rows.addView(box, wide())
            rows.addView(View(this).apply { setBackgroundColor(Look.rule(this@Setup)) },
                         LinearLayout.LayoutParams(MATCH_PARENT, dp(1f)).apply { bottomMargin = dp(20f) })
            return box
        }

        host = field("Laptop address", Config.host(this), "100.64.0.12:8439")
        // Pasted, and not typed a letter at a time.
        host.doOnTextChanged { text, _, before, count ->
            val link = text.toString()
            if (count > before + 1 && link.trim().startsWith(Laptop.INVITATION)) host.post { invited(link) }
        }
        key = field("Key", Config.key(this), secret = true)
        verdict = Look.label(TextView(this), 14f, Look.faint(this)).apply {
            minHeight = dp(40f)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        rows.addView(verdict, wide())

        float = SwitchCompat(this).apply {
            text = "Floating button"
            textSize = 18f
            typeface = Look.hand(this@Setup)
            setTextColor(Look.ink(this@Setup))
            minHeight = dp(56f)
            setOnClickListener { press() }
        }
        rows.addView(float, wide())
        next = Look.label(TextView(this), 14f, Look.faint(this)).apply {
            minHeight = dp(48f)
            setOnClickListener { if (sent) appInfo() else turnOn() }
        }
        rows.addView(next, wide())

        return ScrollView(this).apply {
            setBackgroundColor(Look.page(this@Setup))
            addView(rows)
            setOnApplyWindowInsetsListener { v, insets ->
                @Suppress("DEPRECATION")
                v.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop,
                             insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
                @Suppress("DEPRECATION")
                insets.consumeSystemWindowInsets()
            }
        }
    }
}
