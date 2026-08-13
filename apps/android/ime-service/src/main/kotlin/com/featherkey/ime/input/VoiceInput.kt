package com.featherkey.ime.input

/*
 * The two escape hatches of [FeatherKeyImeService] that hand off to the rest of
 * the system: the globe key (FeatherKey's own settings) and the mic key (system
 * voice typing via SpeechRecognizer, committed straight into the field).
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.widget.Toast
import com.featherkey.ime.FeatherKeyImeService

/**
 * Globe: open FeatherKey's own preferences — the keyboard's settings screen,
 * where languages (several at once), on-device learning, and learned data are
 * managed. Launched as a new task (the standard way an IME hands off to an
 * Activity, mirroring [startVoiceInput]'s permission escape hatch). Addressed
 * by class name so this module needs no compile dependency on settings-ui.
 */
internal fun FeatherKeyImeService.openKeyboardPreferences() {
    val intent = Intent()
        .setClassName(packageName, "com.featherkey.settings.SettingsActivity")
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { startActivity(intent) }
}

/** Mic: system voice typing via [SpeechRecognizer], committed into the field. */
internal fun FeatherKeyImeService.startVoiceInput() {
    if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
        Toast.makeText(this, "Enable microphone access for FeatherKey to use voice typing", Toast.LENGTH_LONG).show()
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
            .setData(Uri.fromParts("package", packageName, null))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { startActivity(intent) }
        return
    }
    if (!SpeechRecognizer.isRecognitionAvailable(this)) {
        Toast.makeText(this, "Voice typing isn't available on this device", Toast.LENGTH_SHORT).show()
        return
    }
    recognizer?.destroy()
    recognizer = SpeechRecognizer.createSpeechRecognizer(this).also { sr ->
        sr.setRecognitionListener(voiceListener())
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, false)
        runCatching { sr.startListening(intent) }
    }
}

internal fun FeatherKeyImeService.voiceListener() = object : RecognitionListener {
    override fun onResults(results: Bundle?) {
        val text = results
            ?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
            ?.firstOrNull()
            ?.takeIf { it.isNotBlank() }
        if (text != null) currentInputConnection?.commitText("$text ", 1)
        recognizer?.destroy(); recognizer = null
    }

    override fun onError(error: Int) { recognizer?.destroy(); recognizer = null }
    override fun onReadyForSpeech(params: Bundle?) {}
    override fun onBeginningOfSpeech() {}
    override fun onRmsChanged(rmsdB: Float) {}
    override fun onBufferReceived(buffer: ByteArray?) {}
    override fun onEndOfSpeech() {}
    override fun onPartialResults(partialResults: Bundle?) {}
    override fun onEvent(eventType: Int, params: Bundle?) {}
}
