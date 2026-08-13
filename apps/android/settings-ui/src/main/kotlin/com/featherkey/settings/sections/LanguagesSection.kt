package com.featherkey.settings.sections

/*
 * Languages section — moved verbatim out of SettingsActivity.kt's "Languages" region.
 */

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Card
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import com.featherkey.platform.KeyboardLanguage

@Composable
internal fun LanguagesSection(
    languages: List<KeyboardLanguage>,
    initialActive: List<String>,
    onActiveChanged: (List<String>) -> List<String>,
) {
    // Ordered active tags (first = primary). All edits go through [update], which
    // keeps at least one active and reflects the *persisted* result — setActiveTags
    // may expand/reorder the set (e.g. the Luxembourgish companion bundle), so we
    // adopt what it actually saved rather than the raw request.
    var active by remember { mutableStateOf(initialActive.filter { tag -> languages.any { it.tag == tag } }) }
    fun update(next: List<String>) {
        if (next.isEmpty()) return // never leave zero languages selected
        active = onActiveChanged(next).filter { tag -> languages.any { it.tag == tag } }
    }

    val byTag = languages.associateBy { it.tag }
    val activeLangs = active.mapNotNull { byTag[it] }
    val available = languages.filter { it.tag !in active }

    Section("Languages") {
        LanguageCard(active, activeLangs, available, onUpdate = ::update)
        Text(
            "Several languages can be active at once — the keyboard blends them and " +
                "follows what you’re writing in. The primary language leads the space bar.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 4.dp, top = 8.dp),
        )
    }
}

/** The card itself: the active languages, then the ones that can be added.
 *  Split out of [LanguagesSection] only for length; it holds no state of its
 *  own and every edit still goes through the caller's `update`. */
@Composable
private fun LanguageCard(
    active: List<String>,
    activeLangs: List<KeyboardLanguage>,
    available: List<KeyboardLanguage>,
    onUpdate: (List<String>) -> Unit,
) {
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(vertical = 8.dp)) {
            Text(
                "Active",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(start = 20.dp, top = 12.dp, bottom = 4.dp),
            )
            activeLangs.forEachIndexed { index, lang ->
                LanguageRow(
                    lang = lang,
                    isPrimary = index == 0,
                    canRemove = activeLangs.size > 1,
                    onMakePrimary = { onUpdate(listOf(lang.tag) + active.filter { it != lang.tag }) },
                    onRemove = { onUpdate(active.filter { it != lang.tag }) },
                )
            }

            if (available.isNotEmpty()) {
                HorizontalDivider(modifier = Modifier.padding(horizontal = 20.dp, vertical = 8.dp))
                Text(
                    "Add a language",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(start = 20.dp, bottom = 4.dp),
                )
                available.forEach { lang ->
                    AvailableLanguageRow(lang = lang, onAdd = { onUpdate(active + lang.tag) })
                }
            }
        }
    }
}

@Composable
private fun LanguageRow(
    lang: KeyboardLanguage,
    isPrimary: Boolean,
    canRemove: Boolean,
    onMakePrimary: () -> Unit,
    onRemove: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(lang.displayName, style = MaterialTheme.typography.bodyLarge)
                if (isPrimary) {
                    Spacer(Modifier.size(8.dp))
                    Pill("Primary")
                }
            }
            if (!lang.hasLexicon) LayoutOnlyCaption()
        }
        if (isPrimary) {
            if (canRemove) TextButton(onClick = onRemove) { Text("Remove") }
        } else {
            TextButton(onClick = onMakePrimary) { Text("Make primary") }
            TextButton(onClick = onRemove) { Text("Remove") }
        }
    }
}

@Composable
private fun AvailableLanguageRow(lang: KeyboardLanguage, onAdd: () -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                lang.displayName,
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            if (!lang.hasLexicon) LayoutOnlyCaption()
        }
        OutlinedButton(onClick = onAdd) { Text("Add") }
    }
}

/** Honest treatment of a language we ship a layout but no word list for. */
@Composable
private fun LayoutOnlyCaption() {
    Text(
        "Layout only — no predictions yet",
        style = MaterialTheme.typography.labelSmall,
        color = MaterialTheme.colorScheme.outline,
    )
}
