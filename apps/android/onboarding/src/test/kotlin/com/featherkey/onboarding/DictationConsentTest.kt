package com.featherkey.onboarding

import com.featherkey.onboarding.DictationAction.REQUEST_PERMISSION
import com.featherkey.onboarding.DictationAction.SHOW_NOTICE
import com.featherkey.onboarding.DictationAction.START
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The mic key's decision, extracted so the rule that matters for BR-21 —
 * disclosure BEFORE the permission request — is testable without an Activity,
 * a recognizer, or a device.
 */
class DictationConsentTest {

    @Test
    fun `an undisclosed user is shown the notice before anything else`() {
        assertEquals(SHOW_NOTICE, dictationAction(disclosed = false, micGranted = true))
    }

    @Test
    fun `disclosure comes before the permission request`() {
        // The case that encodes BR-21. Even with no microphone permission, the
        // FIRST thing that happens is the disclosure — the user learns where
        // their audio goes before being asked for access to it, not after.
        // Reversing these two lines would still "work" and would still ask for
        // consent; it would just ask for it in the wrong order, which is the
        // whole thing the requirement is about.
        assertEquals(SHOW_NOTICE, dictationAction(disclosed = false, micGranted = false))
    }

    @Test
    fun `a disclosed user without permission is sent to the permission flow`() {
        assertEquals(REQUEST_PERMISSION, dictationAction(disclosed = true, micGranted = false))
    }

    @Test
    fun `a disclosed user with permission dictates`() {
        assertEquals(START, dictationAction(disclosed = true, micGranted = true))
    }

    @Test
    fun `dictation is never the answer for an undisclosed user`() {
        // Exhaustive over the input space: there are four combinations and START
        // must not appear in either undisclosed one. This is the assertion that
        // would catch a future edit adding a "but the permission is already
        // granted, so just go" shortcut.
        for (granted in listOf(true, false)) {
            val action = dictationAction(disclosed = false, micGranted = granted)
            assertEquals(
                "undisclosed + micGranted=$granted must disclose, never start",
                SHOW_NOTICE,
                action,
            )
        }
    }
}
