package no.michelli.erle

import android.app.Activity
import android.content.Intent
import android.os.Bundle

/**
 * One press, from a place that is not the app: a screen with nothing on it, gone at once.
 *
 * Since Android 14 the microphone cannot be opened by an app that is not in front, and a press on
 * the tile does not count as being in front. The app is ended for trying. This is in front.
 */
class Press : Activity() {
    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (Recorder.ready(this)) Recorder.toggle(this)
        else startActivity(Intent(this, Setup::class.java))
        finish()
    }
}
