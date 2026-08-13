package com.featherkey.onboarding

/*
 * What pressing the mic key should do — BR-21, BR-22, BR-43.
 *
 * FeatherKey's dictation delegates to android.speech.SpeechRecognizer, which on
 * a stock device is a Google service: the audio leaves the device. That is the
 * only part of this keyboard that is not on-device, and it shipped in 0.3.0 with
 * no disclosure anywhere.
 *
 * The decision lives here, as a pure function on two booleans, rather than
 * inline in `startVoiceInput`, because the property that matters is an
 * *ordering* — disclose before asking for the microphone — and an ordering is
 * exactly the kind of thing that is easy to get right once and quietly reverse
 * later. Here it is one testable expression (see DictationConsentTest).
 */

/** What the mic key should do next. */
enum class DictationAction {
    /** Show the off-device disclosure. Records nothing, asks for nothing. */
    SHOW_NOTICE,

    /** Disclosed and accepted, but FeatherKey has no microphone permission. */
    REQUEST_PERMISSION,

    /** Disclosed, accepted, permitted: start listening. */
    START,
}

/**
 * [disclosed] is whether the user has been shown the notice **and accepted it**
 * — declining leaves it false, so the notice is re-offered on the next press
 * rather than suppressed forever. A user who says "not now" has not said "never
 * ask again", and treating those as the same thing is how a consent gate turns
 * into a dismissal.
 */
fun dictationAction(disclosed: Boolean, micGranted: Boolean): DictationAction =
    when {
        // Order is the requirement, not an implementation detail: the user is
        // told where their audio goes BEFORE being asked to grant access to it.
        // Swapping these two arms still asks for consent — just after the
        // system has already asked for the microphone, which is precisely the
        // "discover rather than decide" flow BR-21 exists to prevent.
        !disclosed -> DictationAction.SHOW_NOTICE
        !micGranted -> DictationAction.REQUEST_PERMISSION
        else -> DictationAction.START
    }
