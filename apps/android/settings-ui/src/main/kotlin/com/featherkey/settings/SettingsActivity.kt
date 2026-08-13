package com.featherkey.settings

/*
 * Settings + first-run onboarding host (BR-22, BR-48). Launcher activity: on first
 * run it shows the onboarding flow (promise + consent, then turning the keyboard
 * on); thereafter it shows settings, grouped into clear sections —
 *
 *   Setup       enable / set FeatherKey as the default keyboard
 *   Languages   active set (reorderable primary) + available to add
 *   Typing      keyboard height, key outlines, haptics (drive KeyboardView)
 *   Privacy     opt-in learning, the privacy promise, and a guarded data wipe
 *
 * The structure, the guarded destructive action, the active/available language
 * split and the appearance section all come from the design brief's "known gaps".
 *
 * The four sections themselves live in the `sections` package (one file each)
 * behind `SettingsRegistry`, so a new settings surface adds one file there and
 * one entry in the registry rather than editing this composable.
 *
 * ⚠️ Authored, not compiled / not design-reviewed.
 */

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import android.view.inputmethod.InputMethodManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.featherkey.onboarding.ConsentStore
import com.featherkey.onboarding.OnboardingFlow
import com.featherkey.platform.DefaultImeStatus
import com.featherkey.platform.KeyboardAppearancePrefs
import com.featherkey.platform.KeyboardLanguage
import com.featherkey.platform.KeyboardLayoutPrefs
import com.featherkey.platform.TypingBehaviorPrefs
import com.featherkey.platform.LanguageCatalog
import com.featherkey.platform.LanguagePrefs
import com.featherkey.settings.sections.SettingsRegistry
import com.featherkey.settings.sections.SettingsState
import java.io.File
import kotlinx.coroutines.launch

class SettingsActivity : ComponentActivity() {

    /**
     * Whether FeatherKey is the system's selected keyboard. Refreshed in
     * [onResume] so returning from system input-method settings (where the user
     * may have just switched to us) updates the setup card and onboarding step live.
     */
    private val isDefaultKeyboard = mutableStateOf(false)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val consent = ConsentStore(applicationContext)
        val langPrefs = LanguagePrefs(applicationContext)
        val appearance = KeyboardAppearancePrefs(applicationContext)
        val layoutPrefs = KeyboardLayoutPrefs(applicationContext)
        val typingPrefs = TypingBehaviorPrefs(applicationContext)
        val languages = LanguageCatalog.all(applicationContext)
        setContent {
            FeatherKeyTheme {
                val scope = rememberCoroutineScope()
                // null = still loading the flag; blank frame avoids flashing the
                // wrong screen (onboarding vs settings) for returning users.
                val onboarded by consent.onboardingComplete.collectAsState(initial = null)
                when (onboarded) {
                    null -> Surface(modifier = Modifier.fillMaxSize()) {}
                    false -> OnboardingFlow(
                        isDefaultKeyboard = isDefaultKeyboard.value,
                        onEnableInSettings = { openImeSettings() },
                        onPickKeyboard = { openImePicker() },
                        onFinish = { learning ->
                            scope.launch {
                                consent.setLearningEnabled(learning)
                                consent.setOnboardingComplete(true)
                            }
                        },
                    )
                    else -> {
                        val learning by consent.learningEnabled.collectAsState(initial = false)
                        SettingsScreen(
                            isDefaultKeyboard = isDefaultKeyboard.value,
                            onEnableKeyboard = { openImeSettings() },
                            languages = languages,
                            initialActive = langPrefs.activeTags(),
                            onActiveChanged = { langPrefs.setActiveTags(it); langPrefs.activeTags() },
                            learningEnabled = learning,
                            onLearningChanged = { scope.launch { consent.setLearningEnabled(it) } },
                            appearance = appearance,
                            layoutPrefs = layoutPrefs,
                            typingPrefs = typingPrefs,
                            hasLearnedData = hasLearnedData(),
                            onClearLearned = { clearLearnedData() },
                        )
                    }
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        val selected = Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
        isDefaultKeyboard.value = DefaultImeStatus.isDefault(selected, packageName, IME_SERVICE_CLASS)
    }

    private fun openImeSettings() {
        startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
    }

    /** The system "choose input method" sheet — step two of turning the keyboard on. */
    private fun openImePicker() {
        (getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager)
            ?.showInputMethodPicker()
    }

    /** True if any learned-data file exists — drives the "nothing to clear" state. */
    private fun hasLearnedData(): Boolean =
        LEARNED_FILES.any { File(filesDir, it).exists() }

    /**
     * Clear learned data by deleting the encrypted store and the shell-side
     * learning files. The next IME session re-provisions a fresh (empty) store.
     * This is the BR-22 "withdraw + erase" escape hatch. (A finer-grained per-word
     * manage UI is BR-9/BR-14, v1.x.)
     */
    private fun clearLearnedData() {
        LEARNED_FILES.forEach { File(filesDir, it).delete() }
    }

    private companion object {
        /** The IME service class, used to build our flattened default-IME component. */
        const val IME_SERVICE_CLASS = "com.featherkey.ime.FeatherKeyImeService"

        /** Everything a "clear learned data" wipes: encrypted store + shell TSVs. */
        val LEARNED_FILES = listOf("featherkey.redb", "usage.tsv", "context.tsv")
    }
}

// ---------------------------------------------------------------------------
// Screen
// ---------------------------------------------------------------------------

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettingsScreen(
    isDefaultKeyboard: Boolean,
    onEnableKeyboard: () -> Unit,
    languages: List<KeyboardLanguage>,
    initialActive: List<String>,
    onActiveChanged: (List<String>) -> List<String>,
    learningEnabled: Boolean,
    onLearningChanged: (Boolean) -> Unit,
    appearance: KeyboardAppearancePrefs,
    layoutPrefs: KeyboardLayoutPrefs,
    typingPrefs: TypingBehaviorPrefs,
    hasLearnedData: Boolean,
    onClearLearned: () -> Unit,
) {
    val snackbar = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    // One state object for the whole registry, rather than each section pulling
    // its own slice of these parameters — see sections/SettingsState.kt.
    val state = SettingsState(
        isDefaultKeyboard = isDefaultKeyboard,
        onEnableKeyboard = onEnableKeyboard,
        languages = languages,
        initialActive = initialActive,
        onActiveChanged = onActiveChanged,
        appearance = appearance,
        layoutPrefs = layoutPrefs,
        typingPrefs = typingPrefs,
        learningEnabled = learningEnabled,
        onLearningChanged = onLearningChanged,
        hasLearnedData = hasLearnedData,
        onClearLearned = onClearLearned,
        onCleared = { scope.launch { snackbar.showSnackbar("Learned data cleared") } },
    )

    Scaffold(
        topBar = { TopAppBar(title = { Text("FeatherKey") }) },
        snackbarHost = { SnackbarHost(snackbar) { Snackbar(it) } },
    ) { inner ->
        Column(
            modifier = Modifier
                .padding(inner)
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(28.dp),
        ) {
            SettingsRegistry.sections.forEach { section -> section(state) }
            Spacer(Modifier.size(12.dp))
        }
    }
}
