package com.featherkey.settings.sections

import com.featherkey.platform.KeyboardAppearancePrefs
import com.featherkey.platform.KeyboardLanguage
import com.featherkey.platform.KeyboardLayoutPrefs
import com.featherkey.platform.TypingBehaviorPrefs

/**
 * Everything the settings sections read, and the callbacks they invoke.
 *
 * One state object rather than each section taking its own parameter list:
 * [SettingsRegistry] can then hold a `List<@Composable (SettingsState) -> Unit>`
 * and a new section only needs its field(s) added here plus one entry in the
 * registry — not a change to every call site that builds a section's arguments.
 *
 * Fields are derived from what `SetupSection`, `LanguagesSection`,
 * `TypingSection` and `PrivacySection` actually read, not from a fixed list —
 * see each section file for the field(s) it consumes.
 */
data class SettingsState(
    // Setup
    val isDefaultKeyboard: Boolean,
    val onEnableKeyboard: () -> Unit,
    // Languages
    val languages: List<KeyboardLanguage>,
    val initialActive: List<String>,
    val onActiveChanged: (List<String>) -> List<String>,
    // Typing (keyboard appearance)
    val appearance: KeyboardAppearancePrefs,
    val layoutPrefs: KeyboardLayoutPrefs,
    val typingPrefs: TypingBehaviorPrefs,
    // Privacy & data
    val learningEnabled: Boolean,
    val onLearningChanged: (Boolean) -> Unit,
    val hasLearnedData: Boolean,
    val onClearLearned: () -> Unit,
    val onCleared: () -> Unit,
)
