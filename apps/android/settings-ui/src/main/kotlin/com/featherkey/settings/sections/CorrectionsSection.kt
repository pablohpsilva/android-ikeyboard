package com.featherkey.settings.sections

/*
 * The four BR-15 switches: auto-correction, predictive text, auto-capitalisation
 * and the "." shortcut.
 *
 * Until this section existed, the only user switch in FeatherKey was the
 * learning opt-in — a keyboard whose whole pitch is that it does what you want
 * had no way to stop it changing your words.
 *
 * Its own section rather than four more rows in "Typing": that section is about
 * how the keyboard LOOKS (height, outlines, haptics, layout). What the keyboard
 * DOES to your text is a different question, and a user looking to stop
 * autocorrect should not have to scroll past keyboard-height chips to find it.
 *
 * ⚠️ Authored, not design-reviewed.
 */

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.featherkey.platform.TypingBehaviorPrefs

@Composable
internal fun CorrectionsSection(prefs: TypingBehaviorPrefs) {
    var autoCorrect by remember { mutableStateOf(prefs.autoCorrect()) }
    var predictions by remember { mutableStateOf(prefs.predictions()) }
    var autoCaps by remember { mutableStateOf(prefs.autoCapitalize()) }
    var period by remember { mutableStateOf(prefs.periodShortcut()) }

    Section("Corrections & predictions") {
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                // Each subtitle says what turning it OFF costs, not what the
                // feature does. Someone reading this screen is deciding whether
                // to switch something off; that is the question to answer.
                ToggleRow(
                    title = "Auto-correction",
                    subtitle = "Fix a mistyped word as you finish it. Off means " +
                        "your words are committed exactly as typed.",
                    checked = autoCorrect,
                    onChange = { autoCorrect = it; prefs.setAutoCorrect(it) },
                )
                ToggleRow(
                    title = "Predictive text",
                    subtitle = "Suggest completions and next words in the strip. " +
                        "Swiped words still appear when this is off.",
                    checked = predictions,
                    onChange = { predictions = it; prefs.setPredictions(it) },
                )
                ToggleRow(
                    title = "Auto-capitalisation",
                    subtitle = "Capitalise the first letter of a sentence.",
                    checked = autoCaps,
                    onChange = { autoCaps = it; prefs.setAutoCapitalize(it) },
                )
                ToggleRow(
                    title = "“.” shortcut",
                    subtitle = "Turn a double space into a full stop and a space.",
                    checked = period,
                    onChange = { period = it; prefs.setPeriodShortcut(it) },
                )
                HorizontalDivider()
                Text(
                    "Changes apply the next time you tap into a text field.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
