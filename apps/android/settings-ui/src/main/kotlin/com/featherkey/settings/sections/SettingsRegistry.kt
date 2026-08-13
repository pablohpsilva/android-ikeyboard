package com.featherkey.settings.sections

import androidx.compose.runtime.Composable

/**
 * The ordered list of settings sections the screen renders.
 *
 * Eight of the thirteen Phase 1 workstreams add a settings surface. Without
 * this registry all eight would edit one SettingsScreen composable; with it,
 * each adds one file here and one line below.
 *
 * The order below matches the order `SettingsScreen` rendered before this
 * split (Setup, Languages, Typing, Privacy & data) — the file actually
 * contains four sections, not the three the scoping plan named illustratively
 * (it called the fourth "LearningSection"; the code's own name is
 * `PrivacySection`, kept as-is here).
 */
object SettingsRegistry {
    val sections: List<@Composable (SettingsState) -> Unit> = listOf(
        { state -> SetupSection(state.isDefaultKeyboard, state.onEnableKeyboard) },
        { state -> LanguagesSection(state.languages, state.initialActive, state.onActiveChanged) },
        { state -> TypingSection(state.appearance, state.layoutPrefs) },
        { state -> CorrectionsSection(state.typingPrefs) },
        { state ->
            PrivacySection(
                learningEnabled = state.learningEnabled,
                onLearningChanged = state.onLearningChanged,
                hasLearnedData = state.hasLearnedData,
                onClearLearned = state.onClearLearned,
                onCleared = state.onCleared,
            )
        },
    )
}
