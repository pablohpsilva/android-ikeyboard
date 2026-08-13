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
import com.featherkey.onboarding.DictationAction
import com.featherkey.onboarding.dictationAction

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

/**
 * Mic: system voice typing via [SpeechRecognizer], committed into the field.
 *
 * ⚠️ This is the ONE part of FeatherKey that is not on-device. [SpeechRecognizer]
 * hands the audio to the platform's recognition service — Google's, on a stock
 * phone. BR-43 permits dictation only under the same privacy guarantees as
 * typing, and BR-21/BR-22 (both Musts) require explicit consent and plain-
 * language visibility for anything collected. Hence the gate below, and hence
 * its position: BEFORE the permission check, so the user learns where their
 * audio goes before being asked for access to it.
 */
internal fun FeatherKeyImeService.startVoiceInput() {
    when (dictationAction(dictationDisclosed, micGranted())) {
        DictationAction.SHOW_NOTICE -> {
            showDictationNotice()
            return
        }
        DictationAction.REQUEST_PERMISSION -> {
            requestMicrophoneAccess()
            return
        }
        DictationAction.START -> Unit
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

internal fun FeatherKeyImeService.micGranted(): Boolean =
    checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

/** Hand off to system app settings, where the microphone permission lives. An
 *  IME cannot request a runtime permission itself — it has no Activity. */
internal fun FeatherKeyImeService.requestMicrophoneAccess() {
    Toast.makeText(this, "Enable microphone access for FeatherKey to use voice typing", Toast.LENGTH_LONG).show()
    val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
        .setData(Uri.fromParts("package", packageName, null))
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { startActivity(intent) }
}

/**
 * Show the off-device disclosure (BR-21, BR-22, BR-43). Addressed by class name
 * so this module needs no compile dependency on :onboarding's Activity, the
 * same way [openKeyboardPreferences] reaches settings-ui.
 *
 * Nothing is recorded and no recognizer is constructed on this path — the
 * refusal case must touch the microphone in no way at all.
 */
internal fun FeatherKeyImeService.showDictationNotice() {
    val intent = Intent()
        .setClassName(packageName, "com.featherkey.onboarding.DictationNoticeActivity")
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    runCatching { startActivity(intent) }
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
