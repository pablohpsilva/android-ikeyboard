package com.featherkey.settings.sections

/*
 * Setup section — moved verbatim out of SettingsActivity.kt's "Setup" region.
 */

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
internal fun SetupSection(isDefaultKeyboard: Boolean, onEnableKeyboard: () -> Unit) {
    Section("Setup") {
        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                if (isDefaultKeyboard) {
                    StatusRow(ok = true, text = "FeatherKey is your default keyboard")
                    Text(
                        "You can switch keyboards any time from your phone’s keyboard settings.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    StatusRow(ok = false, text = "FeatherKey isn’t your keyboard yet")
                    Text(
                        "Turn FeatherKey on in your system keyboard list, then choose it as " +
                            "your keyboard.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Button(onClick = onEnableKeyboard, modifier = Modifier.fillMaxWidth()) {
                        Text("Open keyboard settings")
                    }
                }
            }
        }
    }
}

/** A status line: a filled/hollow dot in the semantic colour + the state text. */
@Composable
private fun StatusRow(ok: Boolean, text: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Surface(
            shape = androidx.compose.foundation.shape.CircleShape,
            color = if (ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline,
            content = {},
            modifier = Modifier.size(10.dp),
        )
        Spacer(Modifier.size(10.dp))
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
}
