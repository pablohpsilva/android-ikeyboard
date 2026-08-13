package com.featherkey.settings.sections

/*
 * Typing (keyboard appearance) section — moved verbatim out of
 * SettingsActivity.kt's "Typing (keyboard appearance)" region.
 */

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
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
import com.featherkey.platform.KeyboardAppearancePrefs
import com.featherkey.platform.KeyboardHeight
import com.featherkey.platform.KeyboardLayoutChoice
import com.featherkey.platform.KeyboardLayoutPrefs

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
internal fun TypingSection(appearance: KeyboardAppearancePrefs, layoutPrefs: KeyboardLayoutPrefs) {
    var height by remember { mutableStateOf(appearance.height()) }
    var outlines by remember { mutableStateOf(appearance.keyOutlines()) }
    var haptics by remember { mutableStateOf(appearance.haptics()) }
    var layout by remember { mutableStateOf(layoutPrefs.choice()) }

    Section("Typing") {
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                Text("Keyboard height", style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    HeightOption("Compact", height == KeyboardHeight.COMPACT) {
                        height = KeyboardHeight.COMPACT; appearance.setHeight(height)
                    }
                    HeightOption("Standard", height == KeyboardHeight.STANDARD) {
                        height = KeyboardHeight.STANDARD; appearance.setHeight(height)
                    }
                    HeightOption("Tall", height == KeyboardHeight.TALL) {
                        height = KeyboardHeight.TALL; appearance.setHeight(height)
                    }
                }
                HorizontalDivider()
                Text("Keyboard layout", style = MaterialTheme.typography.titleMedium)
                // FlowRow (not Row): four chips overflow one line on narrow screens —
                // on-device the AZERTY chip clipped into a vertical column. FlowRow
                // wraps the overflow chip onto a second line instead.
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    LayoutOption("Auto", layout == KeyboardLayoutChoice.AUTO) {
                        layout = KeyboardLayoutChoice.AUTO; layoutPrefs.setChoice(layout)
                    }
                    LayoutOption("QWERTY", layout == KeyboardLayoutChoice.QWERTY) {
                        layout = KeyboardLayoutChoice.QWERTY; layoutPrefs.setChoice(layout)
                    }
                    LayoutOption("QWERTZ", layout == KeyboardLayoutChoice.QWERTZ) {
                        layout = KeyboardLayoutChoice.QWERTZ; layoutPrefs.setChoice(layout)
                    }
                    LayoutOption("AZERTY", layout == KeyboardLayoutChoice.AZERTY) {
                        layout = KeyboardLayoutChoice.AZERTY; layoutPrefs.setChoice(layout)
                    }
                }
                HorizontalDivider()
                ToggleRow(
                    title = "Key outlines",
                    subtitle = "Add a hairline border around every key.",
                    checked = outlines,
                    onChange = { outlines = it; appearance.setKeyOutlines(it) },
                )
                ToggleRow(
                    title = "Haptic feedback",
                    subtitle = "A gentle tick when you press a key.",
                    checked = haptics,
                    onChange = { haptics = it; appearance.setHaptics(it) },
                )
                Text(
                    "Changes apply the next time the keyboard opens.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun HeightOption(label: String, selected: Boolean, onSelect: () -> Unit) {
    FilterChip(selected = selected, onClick = onSelect, label = { Text(label) })
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LayoutOption(label: String, selected: Boolean, onSelect: () -> Unit) {
    FilterChip(selected = selected, onClick = onSelect, label = { Text(label) })
}
