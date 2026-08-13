package com.featherkey.onboarding

/*
 * The off-device dictation disclosure (BR-21, BR-22, BR-43).
 *
 * WHY AN ACTIVITY. An InputMethodService has no Activity window, so showing a
 * Dialog from the keyboard means grafting the IME's window token onto it
 * (TYPE_APPLICATION_ATTACHED_DIALOG) — a pattern that is version- and
 * OEM-sensitive. This is a consent gate: it must not fail open on somebody's
 * phone. A transparent Activity launched with FLAG_ACTIVITY_NEW_TASK reuses the
 * escape hatch `startVoiceInput` already ships for the missing-microphone-
 * permission case, so it is a flow known to work on this codebase's devices.
 *
 * The accepted cost: accepting returns focus to the field but does NOT start
 * dictation — the user presses the mic key again. No auto-resume flag. A
 * keyboard that starts listening on its own after an Activity closes is a worse
 * surprise than one extra tap, and "conservative by default" is the only
 * defensible setting for a microphone.
 *
 * ⚠️ Authored, not compiled against a device.
 */

import android.app.Activity
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch

class DictationNoticeActivity : ComponentActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            DictationNotice(
                onAccept = {
                    lifecycleScope.launch {
                        ConsentStore(applicationContext).setDictationDisclosed(true)
                        finishWith(Activity.RESULT_OK)
                    }
                },
                // Declining writes nothing: the flag stays false, so the notice
                // is offered again next time. "Not now" is not "never ask again".
                onDecline = { finishWith(Activity.RESULT_CANCELED) },
            )
        }
    }

    private fun finishWith(result: Int) {
        setResult(result)
        finish()
    }
}

/**
 * The copy is the deliverable here, so it is stated plainly and without
 * euphemism: name the recipient, name the data, and say outright that this is
 * the exception to the on-device promise. "May use online services" would
 * satisfy a lawyer and mislead a user; BR-22 asks for plain language.
 */
@Composable
internal fun DictationNotice(onAccept: () -> Unit, onDecline: () -> Unit) {
    Surface(color = MaterialTheme.colorScheme.surface) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                "Voice typing leaves your device",
                style = MaterialTheme.typography.headlineSmall,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                "Everything else FeatherKey does — what it learns, what it " +
                    "predicts, what it corrects — happens on this device and " +
                    "never leaves it.",
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                "Voice typing is the exception. FeatherKey does not do speech " +
                    "recognition itself. When you tap the microphone, your " +
                    "audio is sent to your device's speech recognition " +
                    "service — on most phones that is Google — and their " +
                    "privacy policy applies to it, not ours.",
                style = MaterialTheme.typography.bodyMedium,
            )
            Text(
                "You can keep using every other part of the keyboard without " +
                    "this.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
            ) {
                TextButton(onClick = onDecline) { Text("Not now") }
                Button(onClick = onAccept) { Text("Use voice typing") }
            }
        }
    }
}
