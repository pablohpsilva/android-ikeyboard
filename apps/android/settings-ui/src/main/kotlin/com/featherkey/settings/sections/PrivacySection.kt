package com.featherkey.settings.sections

/*
 * Privacy & data section — moved verbatim out of SettingsActivity.kt's
 * "Privacy & data" region. The plan that scoped this split named this
 * section "LearningSection" illustratively; the code's own name is
 * PrivacySection ("Privacy & data"), which this file keeps.
 */

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.featherkey.ffi.generated.EasterEgg

@Composable
internal fun PrivacySection(
    learningEnabled: Boolean,
    onLearningChanged: (Boolean) -> Unit,
    hasLearnedData: Boolean,
    onClearLearned: () -> Unit,
    onCleared: () -> Unit,
) {
    var confirmClear by remember { mutableStateOf(false) }
    // Optimistic local mirror so the "nothing to clear" state updates immediately
    // after a wipe without needing to re-read the filesystem.
    var dataPresent by remember { mutableStateOf(hasLearnedData) }

    Section("Privacy & data") {
        LearningCard(learningEnabled, onLearningChanged)

        Spacer(Modifier.size(12.dp))

        DictationDisclosure()

        Spacer(Modifier.size(12.dp))

        ClearDataControl(dataPresent, onClear = { confirmClear = true })
    }

    if (confirmClear) {
        ClearDataDialog(
            onConfirm = {
                confirmClear = false
                onClearLearned()
                dataPresent = false
                onCleared()
            },
            onDismiss = { confirmClear = false },
        )
    }
}

/** The learning opt-in, raised into a primary-tinted card: the strongest trust
 *  control shouldn't read as quiet helper text (a brief "known gap"). */
@Composable
private fun LearningCard(learningEnabled: Boolean, onLearningChanged: (Boolean) -> Unit) {
    ElevatedCard(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.elevatedCardColors(
            containerColor = MaterialTheme.colorScheme.primaryContainer,
            contentColor = MaterialTheme.colorScheme.onPrimaryContainer,
        ),
    ) {
        Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Learn from what I type", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Learned words stay on this device. Nothing is uploaded, ever.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                Spacer(Modifier.size(12.dp))
                Switch(checked = learningEnabled, onCheckedChange = onLearningChanged)
            }
            if (!learningEnabled) {
                Text(
                    "FeatherKey isn’t learning anything right now. Turn this on for " +
                        "suggestions that adapt to how you write.",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

/**
 * The one exception to the on-device promise, stated where someone looking for
 * it will find it (BR-22).
 *
 * This is deliberately not a toggle. Voice typing is already opt-in per use —
 * it happens only when the mic key is pressed, and the first press asks. A
 * switch here would imply the feature does something in the background, which
 * it does not.
 *
 * This card also carries the BR-75 reveal. Everything about it — how many taps,
 * what the message is, when it fires — belongs to the Rust core; this composable
 * only forwards a tap and renders whatever comes back. There is no counter and
 * no message text in Kotlin, so an iOS shell gets the same behaviour from the
 * same rule.
 *
 * `indication = null` is deliberate: the card must not look tappable. An easter
 * egg that advertises itself is a button.
 */
@Composable
private fun DictationDisclosure() {
    // Never let an easter egg take the privacy screen down with it: if the
    // native library cannot load here, `egg` is null and the card is simply
    // inert — exactly the behaviour before this existed.
    val egg = remember { runCatching { EasterEgg() }.getOrNull() }
    var revealed by remember { mutableStateOf<String?>(null) }
    DisposableEffect(egg) { onDispose { runCatching { egg?.close() } } }

    Card(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                enabled = egg != null,
            ) { revealed = runCatching { egg?.tap() }.getOrNull() },
    ) {
        Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Voice typing", style = MaterialTheme.typography.titleMedium)
            Text(
                "Voice typing is the one part of FeatherKey that is not " +
                    "on-device. FeatherKey does not do speech recognition " +
                    "itself: when you tap the microphone, your audio is sent " +
                    "to your device's speech recognition service — on most " +
                    "phones that is Google — and their privacy policy applies " +
                    "to it, not ours.",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                "The first time you tap the microphone, FeatherKey asks. " +
                    "Everything else the keyboard does stays on this device.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }

    revealed?.let { message -> RevealDialog(message) { revealed = null } }
}

/** The BR-75 reveal. [message] comes from the core verbatim and is never
 *  edited, truncated or localized here. Its own composable so that
 *  [DictationDisclosure] stays inside the 60-line function cap. */
@Composable
private fun RevealDialog(message: String, onDismiss: () -> Unit) {
    androidx.compose.material3.AlertDialog(
        onDismissRequest = onDismiss,
        text = { Text(message, style = MaterialTheme.typography.bodyLarge) },
        confirmButton = { TextButton(onClick = onDismiss) { Text("Amen") } },
    )
}

/** Clear learned data — guarded. Replaced by an honest empty state (rather than
 *  a disabled button) when there is nothing to clear. */
@Composable
private fun ClearDataControl(dataPresent: Boolean, onClear: () -> Unit) {
    if (dataPresent) {
        OutlinedButton(
            onClick = onClear,
            modifier = Modifier.fillMaxWidth(),
            colors = ButtonDefaults.outlinedButtonColors(
                contentColor = MaterialTheme.colorScheme.error,
            ),
        ) { Text("Clear learned data") }
    } else {
        Text(
            "Nothing learned yet — as you type, your common words will start " +
                "appearing sooner.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 4.dp),
        )
    }
}

@Composable
private fun ClearDataDialog(onConfirm: () -> Unit, onDismiss: () -> Unit) {
    androidx.compose.material3.AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Clear learned data?") },
        text = {
            Text(
                "This erases everything FeatherKey has learned on this device — your " +
                    "added words, typing habits and next-word patterns. It can’t be " +
                    "undone, and nothing is backed up anywhere to restore from.",
            )
        },
        confirmButton = {
            TextButton(
                onClick = onConfirm,
                colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
            ) { Text("Clear everything") }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text("Keep it") } },
    )
}
