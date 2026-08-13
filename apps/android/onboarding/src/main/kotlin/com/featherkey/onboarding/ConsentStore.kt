package com.featherkey.onboarding

/*
 * BR-22 — the user's consent to on-device learning, persisted and withdrawable.
 *
 * On-device learning is ON by default (the adaptive keyboard learns from what
 * the user types out of the box). The flag is read by the IME before it learns
 * and can be withdrawn from settings at any time. Sensitivity gating (BR-26)
 * still applies unconditionally — password/OTP fields are never learned from,
 * regardless of this flag. Stored in plain (non-secret) DataStore preferences —
 * it is a boolean preference, not personal data.
 *
 * ⚠️ Authored, not compiled.
 */

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.dataStore: DataStore<Preferences> by preferencesDataStore(name = "featherkey_consent")

class ConsentStore(private val context: Context) {

    private val learningEnabledKey = booleanPreferencesKey("learning_enabled")
    private val onboardingCompleteKey = booleanPreferencesKey("onboarding_complete")
    private val dictationDisclosedKey = booleanPreferencesKey("dictation_disclosed")

    /** Whether on-device learning is enabled. Default: true (learn by default). */
    val learningEnabled: Flow<Boolean> =
        context.dataStore.data.map { it[learningEnabledKey] ?: true }

    suspend fun setLearningEnabled(enabled: Boolean) {
        context.dataStore.edit { it[learningEnabledKey] = enabled }
    }

    /**
     * Whether first-run onboarding has been completed. Default: false. This is
     * kept separate from [learningEnabled] on purpose: "learning is off" and
     * "we have never asked" are different states, and only the latter should show
     * the consent flow. The launcher activity reads this to decide whether to open
     * onboarding or settings.
     */
    val onboardingComplete: Flow<Boolean> =
        context.dataStore.data.map { it[onboardingCompleteKey] ?: false }

    suspend fun setOnboardingComplete(complete: Boolean) {
        context.dataStore.edit { it[onboardingCompleteKey] = complete }
    }

    /**
     * Whether the user has been shown the dictation notice **and accepted it**
     * (BR-21, BR-22, BR-43). Default: false.
     *
     * Default-false is load-bearing rather than incidental: 0.3.0 shipped
     * dictation with no disclosure at all, so an existing install has never seen
     * the notice and must see it on the next mic press. There is no migration
     * that could set this true honestly.
     *
     * Declining leaves it false, so "Not now" re-offers on the next press
     * instead of being remembered as a refusal — see [dictationAction].
     */
    val dictationDisclosed: Flow<Boolean> =
        context.dataStore.data.map { it[dictationDisclosedKey] ?: false }

    suspend fun setDictationDisclosed(disclosed: Boolean) {
        context.dataStore.edit { it[dictationDisclosedKey] = disclosed }
    }
}
