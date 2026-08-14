package com.featherkey.platform

/**
 * Which signals a committed word is allowed to feed, given consent and field
 * sensitivity.
 *
 * Split out of the IME service's learning seam so the judgement is a pure
 * function, testable on a host JVM: the rest of that seam is extension functions
 * on `InputMethodService`, which cannot be constructed off-device. This is the
 * same extraction as [SpellVerdict], [SessionPlan] and [LanguageBundle].
 *
 * ## Why there are two gates and not one
 *
 * These two questions were previously answered by a single guard, in one
 * statement, in this order:
 *
 * ```kotlin
 * if (word.isEmpty() || field.isSensitive() || !learningEnabled) return
 * ```
 *
 * That made **language momentum** — which was observed after this guard —
 * conditional on the learning-consent switch. Momentum is not learned data: it
 * is an in-memory, continuously decayed per-language weight, rebuilt from
 * nothing on every process start and absent from every persistence path. But the
 * correction ranker's score contains `ln(momentum_weight)`, and an unobserved
 * language sits at the momentum floor (0.05), contributing `ln(0.05) ≈ -3.0`.
 * A user with "learn from what I type" **off** therefore had every non-primary
 * language pinned ~2.6 below the autocorrect apply threshold — further than the
 * neural gate's bounded ±1.5 residual can ever reach. Autocorrect was not merely
 * cold in those languages; it was unreachable.
 *
 * So the two gates are separated and named:
 *
 * * **BR-26 (sensitivity)** binds *everything*. Nothing typed into a password
 *   field feeds any signal, ephemeral or stored.
 * * **BR-22 (consent)** binds only what is *collected* — the learned vocabulary,
 *   frequencies and bigrams. It has no business gating ephemeral typing context,
 *   and gating it there produced a failure no user could predict from the
 *   switch's label.
 *
 * The per-user neural autocorrect **gate** is deliberately *not* covered here: it
 * is a learned model, so it stays behind consent with the rest of learning.
 */
object TypingSignals {

    /**
     * May this word update ephemeral typing context (language momentum)?
     *
     * Sensitivity gates it (BR-26); consent does not (BR-22), because nothing is
     * collected or stored. An empty word carries no signal.
     */
    fun mayObserveLanguage(word: String, sensitive: Boolean): Boolean =
        word.isNotEmpty() && !sensitive

    /**
     * May this word be learned — recorded into the user's vocabulary, frequency
     * table and next-word context?
     *
     * Strictly stronger than [mayObserveLanguage]: learning writes down what the
     * user typed, so it needs consent (BR-22) *and* a non-sensitive field
     * (BR-26). No consent value opens a sensitive field.
     */
    fun mayLearn(word: String, sensitive: Boolean, consented: Boolean): Boolean =
        mayObserveLanguage(word, sensitive) && consented
}
