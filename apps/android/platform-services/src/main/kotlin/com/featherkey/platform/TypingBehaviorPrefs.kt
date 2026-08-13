package com.featherkey.platform

/*
 * What the keyboard is allowed to do to the user's text — BR-15.
 *
 * BR-15 asks that autocorrect aggressiveness be "user-adjustable (including the
 * ability to reduce or disable it)". Until this existed, the only switch in
 * FeatherKey was the learning opt-in: auto-correction, predictive text,
 * auto-capitalisation and the double-space period shortcut could not be turned
 * off at all.
 *
 * A SEPARATE class from [KeyboardAppearancePrefs] rather than four more fields
 * on it: "how the keyboard looks" and "what the keyboard does to my text" are
 * two different reasons to change (ARCH §4, SOLID). Same mechanism though —
 * plain SharedPreferences, read synchronously per field, because none of this
 * is personal data and the IME needs it on the input path.
 *
 * Not [com.featherkey.onboarding.ConsentStore]: that store holds privacy
 * consent, which is asynchronous, auditable and withdrawable. These are
 * preferences about behaviour, not permissions.
 *
 * ⚠️ Authored, not compiled.
 */

import android.content.Context

/**
 * A snapshot of the typing-behaviour switches, read together for one field.
 *
 * Every default is `true`. That is not neutrality — it is the upgrade contract:
 * a user who never opens settings must see exactly the keyboard they had
 * before these switches existed.
 */
data class TypingBehavior(
    val autoCorrect: Boolean = true,
    val predictions: Boolean = true,
    val autoCapitalize: Boolean = true,
    val periodShortcut: Boolean = true,
)

class TypingBehaviorPrefs(context: Context) {

    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    /** Replace a mistyped word with the correction the core chose. */
    fun autoCorrect(): Boolean = prefs.getBoolean(KEY_AUTOCORRECT, true)

    fun setAutoCorrect(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_AUTOCORRECT, enabled).apply()
    }

    /** Offer completions and next-word predictions in the suggestion strip. */
    fun predictions(): Boolean = prefs.getBoolean(KEY_PREDICTIONS, true)

    fun setPredictions(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_PREDICTIONS, enabled).apply()
    }

    /** Capitalize the first letter of a sentence automatically. */
    fun autoCapitalize(): Boolean = prefs.getBoolean(KEY_AUTOCAPS, true)

    fun setAutoCapitalize(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_AUTOCAPS, enabled).apply()
    }

    /** Turn a double space into ". " at the end of a sentence. */
    fun periodShortcut(): Boolean = prefs.getBoolean(KEY_PERIOD, true)

    fun setPeriodShortcut(enabled: Boolean) {
        prefs.edit().putBoolean(KEY_PERIOD, enabled).apply()
    }

    /** Read all four at once — what the IME reads on `onStartInput`. */
    fun snapshot(): TypingBehavior =
        TypingBehavior(autoCorrect(), predictions(), autoCapitalize(), periodShortcut())

    private companion object {
        const val FILE = "featherkey_typing"
        const val KEY_AUTOCORRECT = "auto_correct"
        const val KEY_PREDICTIONS = "predictions"
        const val KEY_AUTOCAPS = "auto_capitalize"
        const val KEY_PERIOD = "period_shortcut"
    }
}
