package com.featherkey.ffi

/*
 * Thin, curated wrapper over the UniFFI-generated `KeyboardCore` bindings.
 *
 * ⚠️ AUTHORED, NOT COMPILED. The `com.featherkey.ffi.generated.*` symbols below
 * are produced by `uniffi-bindgen` from crates/featherkey-core/src/ffi.rs (see
 * android/ffi-bridge/rust-overlay/APPLY.md). Their exact names (e.g. whether the
 * error type is `FfiException` and the constructor is `KeyboardCore.open`) are
 * UniFFI-version dependent — reconcile this file against the actually-generated
 * code the first time you build. The wrapper exists so the rest of the app codes
 * against a stable, non-generated surface.
 */

import com.featherkey.ffi.generated.FfiAutocorrectOutcome
import com.featherkey.ffi.generated.FfiCorrection
import com.featherkey.ffi.generated.FfiCorrectionSignal
import com.featherkey.ffi.generated.FfiDialKey
import com.featherkey.ffi.generated.FfiShiftMode
import com.featherkey.ffi.generated.FfiDecode
import com.featherkey.ffi.generated.FfiEmojiCategory
import com.featherkey.ffi.generated.FfiLatinLayout
import com.featherkey.ffi.generated.FfiRankCandidate
import com.featherkey.ffi.generated.FfiRanked
import com.featherkey.ffi.generated.FfiSource
import com.featherkey.ffi.generated.FfiSuggestion
import com.featherkey.ffi.generated.FfiSwipeBias
import com.featherkey.ffi.generated.FfiTapOffset
import com.featherkey.ffi.generated.FfiTransition
import com.featherkey.ffi.generated.FfiWordFreq
import com.featherkey.ffi.generated.KeyboardCore
import com.featherkey.ffi.generated.LanguagePack
import com.featherkey.ffi.generated.SensitiveField

/** A language, its sorted lexicon, and its canonical-cased proper nouns (BR-69). */
data class Language(val tag: String, val words: List<String>, val proper: List<String> = emptyList())

/** One layout key for the shell to render, in the layout's logical space. */
data class LayoutKeyDto(
    val label: String,
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
)

/** The active layout page. */
enum class LayoutPage { ALPHA, NUMERIC, SYMBOLS }

/** The Latin key arrangement, or AUTO (per-language default). */
enum class LatinLayout { AUTO, QWERTY, QWERTZ, AZERTY }

/** The real-world outcome of the last gated autocorrect, fed back to the core's
 *  neural gate as a training signal (mirrors the core's `AutocorrectOutcome`). */
enum class AutocorrectOutcome { REVERTED, KEPT, REACHED }

/**
 * What the shift key is asking for. A separate type from `:keyboard-view`'s
 * `ShiftMode` only because this module cannot depend on the view (the view must
 * never reach the native bridge); the IME maps between them. The rule itself —
 * double-tap locks, the next tap releases — lives in
 * `featherkey-smart-typing`, once.
 */
enum class ShiftState { OFF, ONE_SHOT, LOCKED }

/**
 * A learning signal derived from how the user reacted to a correction. The
 * shell's own view of `FfiCorrectionSignal`, so IME code never imports a
 * generated type.
 */
sealed class CorrectionSignal {
    /** The user immediately undid an autocorrect; [word] is what they had typed. */
    data class RevertAfterAutocorrect(val word: String) : CorrectionSignal()

    /** The user picked a suggestion that was not top-ranked for [prefix]. */
    data class LowerRankedPick(val prefix: String, val picked: String) : CorrectionSignal()

    /** The user deleted a just-committed word and retyped; [word] was rejected. */
    data class DeleteRetype(val word: String) : CorrectionSignal()
}

/** One dialpad key for the shell to render: the character it types, its E.161
 *  letters or "+" hint, and its long-press alternate ("" = none). */
data class DialKeyDto(val label: String, val sub: String, val alt: String)

/** The current field's sensitivity, supplied by the IME from `EditorInfo`. */
fun interface FieldSensitivity {
    fun isSensitive(): Boolean
}

/**
 * Owns the single native core handle for the process. Construct once (per active
 * IME session) via [open]; call [close] to release the native object.
 */
class FeatherKeyBridge private constructor(private val core: KeyboardCore) : AutoCloseable {

    companion object {
        /**
         * Open the core over [languages], backed by an encrypted DB at [dbPath]
         * keyed by [deviceKey] (32 bytes from the Android Keystore, BR-62).
         */
        fun open(dbPath: String, deviceKey: ByteArray, languages: List<Language>): FeatherKeyBridge {
            require(deviceKey.size == 32) { "device key must be 32 bytes" }
            val packs = languages.map { LanguagePack(it.tag, it.words, it.proper) }
            return FeatherKeyBridge(KeyboardCore.open(dbPath, deviceKey, packs))
        }
    }

    fun decode(x: Float, y: Float): FfiDecode = core.decode(x, y)

    fun suggest(preceding: String, prefix: String): List<FfiSuggestion> =
        core.suggest(preceding, prefix)

    /** Rank shell-gathered candidates with current language momentum. */
    fun rank(candidates: List<FfiRankCandidate>, k: Int): List<FfiRanked> = core.rank(candidates, k)

    /** Multilingual momentum-aware correction (never clobbers a known word). */
    fun chooseCorrection(
        text: String,
        deviceKnown: List<String>,
        deviceCands: List<FfiRankCandidate>,
    ): FfiCorrection = core.chooseCorrection(text, deviceKnown, deviceCands)

    /**
     * Fold a committed word's recogniser languages into momentum. The caller must
     * only invoke this when consent is on and the field is not sensitive.
     */
    fun observeLanguage(recognizers: List<String>) = core.observeLanguage(recognizers)

    /** Learn a committed word unless the field is sensitive (E-2 / BR-26). The
     *  core records it against [preceding] (the previous committed word) so the
     *  bigram/context model lives entirely in the core. */
    fun learnWord(preceding: String, word: String, field: FieldSensitivity) =
        core.learnWord(preceding, word, field.asForeign())

    /** The canonical proper-noun spelling to apply for [word] at a boundary, or
     *  null to leave it as typed (BR-69). The core owns the lexicon + guard. */
    fun properCase(word: String, isSentenceStart: Boolean): String? =
        core.properCase(word, isSentenceStart)

    /** Record [word] as a habitual mid-sentence proper noun (BR-69). The core
     *  gates it on consent + field sensitivity, so this is safe to call for
     *  every committed word. */
    fun observeProperNoun(word: String, isSentenceStart: Boolean, field: FieldSensitivity) =
        core.observeProperNoun(word, isSentenceStart, field.asForeign())

    /**
     * Rank the suggestion strip in one core call. With a non-empty [prefix] the
     * core returns predictor completions + [device] candidates blended by
     * language momentum with the dictionary accent fold-group variant guaranteed;
     * with an empty [prefix] it returns the next-word predictions for [preceding].
     */
    fun rankSuggestions(preceding: String, prefix: String, device: List<FfiRankCandidate>): List<FfiRanked> =
        core.rankSuggestions(preceding, prefix, device)

    /** The user's learned word frequencies (read-back of what learning recorded). */
    fun learnedFrequencies(): List<FfiWordFreq> = core.learnedFrequencies()

    /**
     * The swipe decoder's bias: every word the user has an opinion about, with
     * the discount that opinion earned it (BR-78). An **override map** — a word
     * absent here has no opinion and must fall through to the frequency curve.
     */
    fun swipeBias(): List<FfiSwipeBias> = core.swipeBias()

    /** The user replaced [rejected] — a word committed from a gesture — with
     *  [picked]. Records against the displaced word and promotes the chosen one.
     *  Call this **or** [observeStripPick] for a pick, never both. */
    fun observeSwipeReplaced(rejected: String, picked: String, field: FieldSensitivity) =
        core.observeSwipeReplaced(rejected, picked, field.asForeign())

    /** The learned per-key tap offsets, to re-centre gesture key positions. */
    fun tapOffsets(): List<FfiTapOffset> = core.tapOffsets()

    /** Note a lower-ranked strip pick (gated by field sensitivity in the core). */
    fun observeStripPick(prefix: String, picked: String, field: FieldSensitivity) =
        core.observeStripPick(prefix, picked, field.asForeign())

    /** Note a delete-then-retype of [word] (gated by field sensitivity in the core). */
    fun observeDeleteRetype(word: String, field: FieldSensitivity) =
        core.observeDeleteRetype(word, field.asForeign())

    /** Train the neural autocorrect gate on the [outcome] of the last gated
     *  correction (reverted / kept / manually reached) — gated by field
     *  sensitivity in the core (E-2 / BR-26). */
    fun observeAutocorrectOutcome(outcome: AutocorrectOutcome, field: FieldSensitivity) =
        core.observeAutocorrectOutcome(
            when (outcome) {
                AutocorrectOutcome.REVERTED -> FfiAutocorrectOutcome.REVERTED
                AutocorrectOutcome.KEPT -> FfiAutocorrectOutcome.KEPT
                AutocorrectOutcome.REACHED -> FfiAutocorrectOutcome.REACHED
            },
            field.asForeign(),
        )

    /** Import legacy bigram transitions into the core's context model (migration). */
    fun importContext(transitions: List<FfiTransition>) = core.importContext(transitions)

    /** Import legacy learned word frequencies into the core's personalization model (migration). */
    fun importFrequencies(frequencies: List<FfiWordFreq>) = core.importFrequencies(frequencies)

    /** Fold a tap offset unless the field is sensitive (E-2 / BR-26). */
    fun observeTap(key: String, dx: Float, dy: Float, field: FieldSensitivity) =
        core.observeTap(key, dx, dy, field.asForeign())

    // ---- Correction events (BR-12) -----------------------------------------
    //
    // The one-slot revert lookback and the bounded withheld-note reach window
    // live in `featherkey-correction-events`; the shell only reports what the
    // user did. Every method here is a plain forward — the mapping below is the
    // whole of the shell's involvement.

    /** Record that the field autocorrected [from] to [to] (arms the revert lookback). */
    fun correctionOnAutocorrect(from: String, to: String) = core.correctionOnAutocorrect(from, to)

    /** Clear the revert lookback after an intervening edit; [AutocorrectOutcome.KEPT]
     *  when a correction survived. Idempotent. */
    fun correctionReset(): AutocorrectOutcome? = core.correctionReset()?.toShell()

    /** A backspace that undoes the last edit. */
    fun correctionOnBackspaceUndo(): CorrectionSignal? = core.correctionOnBackspaceUndo()?.toShell()

    /** The user picked suggestion [picked] at [index] for [prefix]. */
    fun correctionOnSuggestionPicked(prefix: String, index: Int, picked: String): CorrectionSignal? =
        core.correctionOnSuggestionPicked(prefix, index, picked)?.toShell()

    /** The user deleted a committed word and retyped; [old] is the rejected form. */
    fun correctionOnDeleteRetype(old: String): CorrectionSignal =
        core.correctionOnDeleteRetype(old).toShell()

    /** Record that the gate withheld a correction to [word]. */
    fun correctionNoteWithheld(word: String) = core.correctionNoteWithheld(word)

    /** The user manually committed/picked [word]; [AutocorrectOutcome.REACHED]
     *  iff it matches the withheld correction. */
    fun correctionOnManualWord(word: String): AutocorrectOutcome? =
        core.correctionOnManualWord(word)?.toShell()

    /** A hard field boundary: drop all retained correction state. */
    fun correctionClear() = core.correctionClear()

    /** Bound the withheld note's reach window without emitting a signal. */
    fun correctionExpireWithheld() = core.correctionExpireWithheld()

    // ---- Shift transitions (BR-48) -----------------------------------------
    //
    // Pure (state, input) -> state. The view still owns the mode, because it
    // already stores it to draw the key; only the decision moved.

    /** The mode after a shift tap [gapMs] after the previous one. Pass
     *  [Long.MAX_VALUE] when no shift tap immediately preceded this one. */
    fun shiftOnTap(current: ShiftState, gapMs: Long): ShiftState =
        core.shiftOnTap(current.toFfi(), gapMs).toShell()

    /** The mode after a letter is committed: a one-shot is spent, a lock holds. */
    fun shiftAfterLetter(current: ShiftState): ShiftState =
        core.shiftAfterLetter(current.toFfi()).toShell()

    /** The mode after auto-capitalization re-evaluates the caret. Inert under
     *  caps lock. */
    fun shiftAfterAutoCaps(current: ShiftState, wantsCaps: Boolean): ShiftState =
        core.shiftAfterAutoCaps(current.toFfi(), wantsCaps).toShell()

    fun addToDictionary(word: String) = core.addToDictionary(word)

    /** The keys of the active layout for the view to render. */
    fun layoutKeys(): List<LayoutKeyDto> =
        core.layoutKeys().map { LayoutKeyDto(it.label, it.x, it.y, it.width, it.height) }

    /** The dialpad's four rows for the primary active language (BR-74),
     *  row-major. The last row is the separator and "0"; the view adds backspace
     *  as its third cell. */
    fun dialpadRows(): List<List<DialKeyDto>> =
        core.dialpadKeys().map { row -> row.map { DialKeyDto(it.label, it.sub, it.alt) } }

    /** The dialpad's separator key for the primary active language (BR-74):
     *  the character the key shows, and the one behind its long-press. */
    fun decimalSeparator(): Pair<String, String> =
        core.decimalSeparator().let { it.label to it.alternate }

    /** Switch layout page; fetch [layoutKeys] again afterwards. */
    fun setPage(page: LayoutPage) = when (page) {
        LayoutPage.ALPHA -> core.useAlphaLayout()
        LayoutPage.NUMERIC -> core.useNumericLayout()
        LayoutPage.SYMBOLS -> core.useSymbolsLayout()
    }

    /** Choose the Latin arrangement; fetch [layoutKeys] again afterwards. */
    fun setLatinLayout(layout: LatinLayout) = core.setLatinLayout(
        when (layout) {
            LatinLayout.AUTO -> FfiLatinLayout.AUTO
            LatinLayout.QWERTY -> FfiLatinLayout.QWERTY
            LatinLayout.QWERTZ -> FfiLatinLayout.QWERTZ
            LatinLayout.AZERTY -> FfiLatinLayout.AZERTY
        }
    )

    fun activeLanguages(): List<String> = core.activeLanguages()

    fun setActiveLanguages(languages: List<Language>) =
        core.setActiveLanguages(languages.map { LanguagePack(it.tag, it.words, it.proper) })

    /** Persist learned vocabulary. Call off the input thread (debounced). */
    fun persist() = core.persist()

    // ---- Smart typing (BR-48): auto-caps, double-space-period, smart quotes,
    // case matching, and the two BR-69/punctuation helpers that used to live in
    // Kotlin's TypingRules. One rule, one place — see featherkey-smart-typing. ----

    // ---- Emoji catalog and recently-used (BR-44) --------------------------

    /** The bundled emoji catalog, in display order. */
    fun emojiCategories(): List<FfiEmojiCategory> = core.emojiCategories()

    /** The user's recently-used emoji, most-recent-first. */
    fun emojiRecents(): List<String> = core.emojiRecents()

    /** Record [emoji] as the most recently used. */
    fun recordEmojiUse(emoji: String) = core.recordEmojiUse(emoji)

    /** Migrate legacy recents (already most-recent-first) from the retired
     *  Kotlin `EmojiRecents` SharedPreferences store into the core
     *  (set-semantics; idempotent — safe to call again on a retry). */
    fun importEmojiRecents(recents: List<String>) = core.importEmojiRecents(recents)

    /** Should the next character begin a capitalized word? */
    fun autoCapitalize(preceding: String): Boolean = core.autoCapitalize(preceding)

    /** The ". " replacement for the double-space shortcut, or null. [typed] is a
     *  single character as a string; UniFFI has no bare-char type. */
    fun doubleSpacePeriod(preceding: String, typed: String): String? =
        core.doubleSpacePeriod(preceding, typed)

    /** [typed] curled to its typographic quote form, or returned unchanged. */
    fun smartQuote(preceding: String, typed: String): String = core.smartQuote(preceding, typed)

    /** [target] recased to match [source]'s casing. */
    fun matchCase(source: String, target: String): String = core.matchCase(source, target)

    /** Long-press accent variants for [base] (a single character, as a string;
     *  UniFFI has no bare-char type), ordered by the active languages. */
    fun alternatesFor(base: String): List<String> = core.alternatesFor(base)

    /** Did the word ending at the caret ([word], already present in [before]'s
     *  tail) begin a new sentence? BR-69's proper-noun capitalization input. */
    fun precedingWordStartsSentence(before: String, word: String): Boolean =
        core.precedingWordStartsSentence(before, word)

    /** Should [typed] pull tight against a preceding space ("word ," -> "word,")?
     *  The caller still checks separately whether the caret is actually preceded
     *  by a space to collapse. */
    fun collapsesPrecedingSpace(typed: String): Boolean = core.collapsesPrecedingSpace(typed)

    override fun close() = core.destroy() // UniFFI object disposal

    /** Generated correction signal -> the shell's own. Total: the generated
     *  sealed class has exactly these three variants, so no else branch can be
     *  reached, and adding a fourth in Rust makes this fail to compile — which is
     *  the point. */
    private fun FfiCorrectionSignal.toShell(): CorrectionSignal = when (this) {
        is FfiCorrectionSignal.RevertAfterAutocorrect -> CorrectionSignal.RevertAfterAutocorrect(word)
        is FfiCorrectionSignal.LowerRankedPick -> CorrectionSignal.LowerRankedPick(prefix, picked)
        is FfiCorrectionSignal.DeleteRetype -> CorrectionSignal.DeleteRetype(word)
    }

    private fun ShiftState.toFfi(): FfiShiftMode = when (this) {
        ShiftState.OFF -> FfiShiftMode.OFF
        ShiftState.ONE_SHOT -> FfiShiftMode.ONE_SHOT
        ShiftState.LOCKED -> FfiShiftMode.LOCKED
    }

    private fun FfiShiftMode.toShell(): ShiftState = when (this) {
        FfiShiftMode.OFF -> ShiftState.OFF
        FfiShiftMode.ONE_SHOT -> ShiftState.ONE_SHOT
        FfiShiftMode.LOCKED -> ShiftState.LOCKED
    }

    /** Generated outcome -> the shell's own. */
    private fun FfiAutocorrectOutcome.toShell(): AutocorrectOutcome = when (this) {
        FfiAutocorrectOutcome.REVERTED -> AutocorrectOutcome.REVERTED
        FfiAutocorrectOutcome.KEPT -> AutocorrectOutcome.KEPT
        FfiAutocorrectOutcome.REACHED -> AutocorrectOutcome.REACHED
    }

    private fun FieldSensitivity.asForeign(): SensitiveField =
        object : SensitiveField {
            override fun isSensitive(): Boolean = this@asForeign.isSensitive()
        }
}
