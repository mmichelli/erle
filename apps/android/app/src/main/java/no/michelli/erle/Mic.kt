package no.michelli.erle

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.media.AudioRecordingConfiguration
import android.media.MediaRecorder
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.io.File

/**
 * The microphone, started and stopped.
 *
 * There were three of these, one in the floating button, one in the keyboard
 * and one in the widget, identical apart from the filename. Ogg/Opus at 16k
 * mono: a sentence is a few tens of kilobytes on a phone connection, and
 * ffmpeg on the other end reads it without being told what it is.
 *
 * It can end by itself: a call takes the microphone, or the recorder fails. Then [ended] is told
 * why, on the main thread, and what was heard until then is had by [stop] as always.
 */
class Mic(private val c: Context, name: String, private val ended: (String) -> Unit) {

    companion object {
        /** Android ends the app if a recording service starts without this. */
        fun allowed(c: Context) =
            ContextCompat.checkSelfPermission(c, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

        fun ask(a: Activity) =
            ActivityCompat.requestPermissions(a, arrayOf(Manifest.permission.RECORD_AUDIO), 1)

        /** Refused for good, Android no longer asks. Then the way to it is the app's own page. */
        fun refused(a: Activity) {
            if (ActivityCompat.shouldShowRequestPermissionRationale(a, Manifest.permission.RECORD_AUDIO)) return
            a.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${a.packageName}")))
        }

        /** Amplitude as a fraction of full scale. What a threshold compares. */
        fun loudness(amp: Int) = (amp / 32768f).coerceIn(0f, 1f)

        /** Amplitude as it should look. What a ring draws. */
        fun shown(amp: Int) =
            kotlin.math.sqrt((amp / 12000f).coerceIn(0f, 1f))
    }

    private val file = File(c.cacheDir, name)
    private var rec: MediaRecorder? = null

    /** What Android takes from this app is not an error to it: it goes on recording, and records silence. */
    private val taken = object : AudioManager.AudioRecordingCallback() {
        override fun onRecordingConfigChanged(now: List<AudioRecordingConfiguration>) {
            if (rec != null && now.any { it.isClientSilenced }) ended("Your phone muted the microphone")
        }
    }

    /**
     * True if it is recording. False means the microphone refused, which is
     * almost always the permission, and the caller has to say so: from a
     * keyboard or a floating window there is no dialog to raise.
     */
    fun start(): Boolean {
        Middle.touched()
        Ears.warm(c)
        if (Config.ready(c)) Reach.begin(Config.host(c))
        file.delete()
        return try {
            rec = (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(c)
                   else @Suppress("DEPRECATION") MediaRecorder()).apply {
                setAudioSource(MediaRecorder.AudioSource.VOICE_RECOGNITION)
                setOutputFormat(MediaRecorder.OutputFormat.OGG)
                setAudioEncoder(MediaRecorder.AudioEncoder.OPUS)
                setAudioSamplingRate(16000)
                setAudioChannels(1)
                setOutputFile(file.absolutePath)
                setOnErrorListener { _, _, _ -> if (rec != null) ended("The recording stopped") }
                registerAudioRecordingCallback(c.mainExecutor, taken)
                prepare(); start()
            }
            true
        } catch (e: Exception) {
            release()
            false
        }
    }

    /**
     * The recording, as far as it came, or null if the press was too quick to have captured one.
     *
     * The file is deleted here and not after the send: it is somebody's voice, and the next
     * recording uses the same name while this one may still be on its way.
     */
    fun stop(): ByteArray? {
        try { rec?.stop() } catch (e: Exception) { }        // it had failed, or had nothing yet
        release()
        val said = if (file.length() > 0) file.readBytes() else null
        file.delete()
        return said
    }

    /**
     * The loudest it has been since this was last asked, as a raw amplitude.
     *
     * Asking sets it back to nothing, so ask once and give the same number to [loudness] and to
     * [shown]. Two calls in a row gave the second one a silence that was not there.
     */
    fun peak(): Int = try {
        rec?.maxAmplitude ?: 0
    } catch (e: Exception) {
        0                                   // asked after it stopped
    }

    private fun release() {
        val done = rec ?: return
        rec = null
        try { done.unregisterAudioRecordingCallback(taken) } catch (e: Exception) { }
        done.release()
    }
}
