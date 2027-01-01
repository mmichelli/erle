package no.michelli.erle

import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile as QsTile
import android.service.quicksettings.TileService

/**
 * The same toggle in the pull-down shade.
 *
 * Reachable from inside whatever app you are in, without going home first.
 */
class Tile : TileService() {

    companion object {
        /** The tile while the shade is open, which is the only time it can be redrawn. */
        private var shown: Tile? = null

        fun refresh() { shown?.draw() }
    }

    /** The app the button is hidden in, when the shade was opened over a field of it. */
    private var hidden: String? = null

    override fun onStartListening() { shown = this; hidden = Bubble.hiddenHere(); draw() }
    override fun onStopListening() { shown = null }

    private fun draw() {
        qsTile?.apply {
            // Pressable while it is sending, because pressing it then means
            // "give up on that one" and there has to be a way to say it. An
            // unavailable tile during a send that never returns is a control
            // nothing can rescue.
            state = when (Recorder.state) {
                Recorder.Companion.State.LISTENING -> QsTile.STATE_ACTIVE
                else -> QsTile.STATE_INACTIVE
            }
            label = getString(when {
                Recorder.state == Recorder.Companion.State.LISTENING -> R.string.listening
                Recorder.state == Recorder.Companion.State.SENDING -> if (Ears.busy) R.string.here else R.string.sending
                hidden != null -> R.string.show_button
                else -> R.string.app_name
            })
            updateTile()
        }
    }

    /** A recording is started from [Press]. Android 14 takes only a PendingIntent for it. */
    private fun press() {
        val i = Intent(this, Press::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, i, PendingIntent.FLAG_IMMUTABLE))
        else @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated") startActivityAndCollapse(i)
    }

    override fun onClick() {
        val app = hidden
        when {
            Recorder.state != Recorder.Companion.State.IDLE -> Recorder.toggle(this)
            app != null -> { hidden = null; Config.hide(this, app, false); Bubble.again() }
            isLocked -> unlockAndRun { press() }
            else -> press()
        }
        draw()
    }
}
