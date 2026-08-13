package com.featherkey.ime.input

/*
 * The four BR-15 switches, as pure functions.
 *
 * Each takes the work it guards as a lambda rather than a value. That is the
 * whole design: when a switch is off the lambda is NEVER ENTERED, so "off" is
 * structurally unrepresentable as "we asked the core and threw the answer
 * away". The difference matters — a discarded answer still sends the word to
 * the core, still costs the latency, and still leaves the user's text in a
 * component they asked to stop using.
 *
 * Pure and free-standing (not extensions on the service) so they are testable
 * without an IME, an InputConnection or a device — see TypingBehaviorTest.
 */

import com.featherkey.platform.TypingBehavior

/**
 * The correction to commit for [word]: [correct]'s answer when auto-correction
 * is on and it found one, otherwise [word] exactly as typed.
 */
internal fun correctIfEnabled(
    b: TypingBehavior,
    word: String,
    correct: (String) -> String?,
): String = if (!b.autoCorrect) word else correct(word) ?: word

/**
 * The completions for the suggestion strip, or nothing when predictions are off.
 *
 * Swipe results do not pass through here — [GestureHandler] writes them
 * straight to `keyboard.suggestions` — so turning predictions off empties the
 * strip while a swiped word still appears. That is deliberate: a swipe has no
 * output other than the strip, so suppressing it would break the gesture
 * rather than quiet a suggestion.
 */
internal fun completionsIfEnabled(
    b: TypingBehavior,
    complete: () -> List<String>,
): List<String> = if (!b.predictions) emptyList() else complete()

/** Whether to arm shift for a new sentence. */
internal fun autoCapsIfEnabled(
    b: TypingBehavior,
    decide: () -> Boolean,
): Boolean = if (!b.autoCapitalize) false else decide()

/** The ". " replacement for a double space, or null to leave both spaces. */
internal fun periodShortcutIfEnabled(
    b: TypingBehavior,
    replace: () -> String?,
): String? = if (!b.periodShortcut) null else replace()
