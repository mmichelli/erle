package no.michelli.erle

import android.app.PendingIntent
import android.content.Context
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
        fun refresh(c: Context) {
            try { requestListeningState(c, android.content.ComponentName(c, Tile::class.java)) }
            catch (e: Exception) { /* the tile is not on the shade */ }
        }
    }

    override fun onStartListening() {
        qsTile?.apply {
            // Pressable while it is sending, because pressing it then means
            // "give up on that one" and there has to be a way to say it. An
            // unavailable tile during a send that never returns is a control
            // nothing can rescue.
            state = when (Recorder.state) {
                Recorder.Companion.State.LISTENING -> QsTile.STATE_ACTIVE
                else -> QsTile.STATE_INACTIVE
            }
            label = getString(when (Recorder.state) {
                Recorder.Companion.State.LISTENING -> R.string.listening
                Recorder.Companion.State.SENDING -> R.string.sending
                else -> R.string.tap
            })
            updateTile()
        }
    }

    /** Android 14 stopped taking a plain Intent here, and ends the app that passes one. */
    private fun setUp() {
        val i = Intent(this, Setup::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, i, PendingIntent.FLAG_IMMUTABLE))
        else @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated") startActivityAndCollapse(i)
    }

    override fun onClick() {
        if (Recorder.ready(this)) Recorder.toggle(this) else setUp()
        onStartListening()
    }
}
