package com.featherkey.settings.sections

/*
 * Privacy & data section — moved verbatim out of SettingsActivity.kt's
 * "Privacy & data" region. The plan that scoped this split named this
 * section "LearningSection" illustratively; the code's own name is
 * PrivacySection ("Privacy & data"), which this file keeps.
 */

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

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
