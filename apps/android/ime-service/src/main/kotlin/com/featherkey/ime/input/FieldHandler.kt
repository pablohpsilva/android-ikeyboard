package com.featherkey.ime.input

/*
 * The per-field seam of [FeatherKeyImeService]: the layout, capitalization,
 * language and vocabulary state that is re-derived every time a new editor
 * field is started.
 *
 * Extracted verbatim from FeatherKeyImeService as `internal` extensions on the
 * service, so the service keeps ownership of the state these read and write.
 */

import android.view.inputmethod.InputConnection
import com.featherkey.ffi.FeatherKeyBridge
import com.featherkey.ime.AutoCaps
import com.featherkey.ime.FeatherKeyImeService
import com.featherkey.keyboard.DialKey
import com.featherkey.ime.FeatherKeyImeService.Companion.GRAPHEME_LOOKBEHIND
import com.featherkey.ime.FieldLayout
import com.featherkey.ime.GestureDecoder
import com.featherkey.ime.Lexicons
import com.featherkey.ime.Vocabulary
import com.featherkey.keyboard.KeyboardView
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking

/** Apply the field-appropriate initial page + affix keys. Called from both
 *  onStartInput and onStartInputView because onStartInput can run before the
 *  view exists (keyboard == null there), so the first field's layout would
 *  otherwise be lost — the same reason applyAutoCaps is re-applied there. */
internal fun FeatherKeyImeService.applyFieldLayout() {
    keyboard?.resetPage(FieldLayout.initialPage(editorInputType))
    keyboard?.affixKeys = FieldLayout.affixKeys(editorInputType)
    applyDialpad()
}

/** Push the dialpad's rows (BR-74) from the core, which owns both the E.161
 *  keypad and the locale rule deciding its separator key.
 *
 *  Read through `runCatching` like every other bridge call. On failure this
 *  returns without pushing, leaving the view on `FALLBACK_DIALPAD` — so a
 *  numeric field in crash-guard safe mode still gets a working period-form
 *  keypad, exactly as the alpha page falls back to `FALLBACK_QWERTY`. */
internal fun FeatherKeyImeService.applyDialpad() {
    val rows = runCatching { bridge?.dialpadRows() }.getOrNull() ?: return
    keyboard?.setDialpadRows(rows.map { row -> row.map { DialKey(it.label, it.sub, it.alt) } })
}

/**
 * Auto-capitalization (precise but flexible). Arms the shift as a one-shot when
 * the caret sits where a capital belongs: never in password/email/URL/number
 * fields; the field's own [InputConnection.getCursorCapsMode] request if it
 * makes one; otherwise the core's [FeatherKeyBridge.autoCapitalize] sentence-
 * start fallback (start of field, after a newline, or after ". "/"! "/"? "), so
 * capitalization "just works" even where the editor sets no caps flag. Goes
 * through [KeyboardView.armShift], inert under caps lock, so a mid-word or
 * post-space call never fights a lock the user asked for.
 */
internal fun FeatherKeyImeService.applyAutoCaps() {
    val kb = keyboard ?: return
    val ic = currentInputConnection ?: return
    // BR-15: with the switch off, shift is left alone and nothing below runs —
    // including the editor's own caps-mode query.
    armShift(autoCapsIfEnabled(typing) { shouldCapitalize(ic) })
}

private fun FeatherKeyImeService.shouldCapitalize(ic: InputConnection): Boolean {
    if (!AutoCaps.isCapitalizableTextField(editorInputType)) return false
    if (ic.getCursorCapsMode(editorInputType) != 0) return true
    // Generous lookbehind so a trailing whitespace/newline run reads correctly.
    val before = ic.getTextBeforeCursor(GRAPHEME_LOOKBEHIND, 0)?.toString() ?: ""
    return runCatching { bridge?.autoCapitalize(before) }.getOrNull() ?: false
}

/** Push [tags] to the core (if changed) and reflect them on the space bar. */
internal fun FeatherKeyImeService.applyLanguages(tags: List<String>) {
    if (tags != currentTags) {
        runCatching { bridge?.setActiveLanguages(Lexicons.load(this, tags)) }
        currentTags = tags
        deviceDict.setLanguages(tags)
        loadVocab(tags)
        // The primary language may have changed the core's alpha script
        // (e.g. Latin → Cyrillic), so re-pull the rendered keys; renderKeys()
        // also refreshes keyCenters for the tap model via its `.also`.
        keyboard?.keys = renderKeys()
        // The primary language may also have flipped the decimal separator, and
        // a numeric field can be open right now.
        applyDialpad()
        // onAccentAlternates reads the bridge live; no accent re-wiring needed here.
    }
    keyboard?.spaceHint = spaceHint(tags)
}

/** Build the frequency vocabulary off the input thread; swap it in when ready.
 *  The [Job] is kept so a gesture arriving before the load lands can wait for
 *  it (see [ensureVocabReady]) rather than decoding against an empty list. */
internal fun FeatherKeyImeService.loadVocab(tags: List<String>) {
    vocabJob?.cancel()
    vocabJob = ioScope.launch {
        val loaded = Vocabulary.load(applicationContext, tags)
        gestureIndex = GestureDecoder.Index.build(loaded.words)
        vocab = loaded
        // On a cold start the strip may be empty for the word already being
        // typed (the load is async); refresh it now that the data is ready.
        keyboard?.post { updateSuggestions() }
    }
}

/**
 * Swipe decoding needs the full word list synchronously, but the vocabulary
 * loads asynchronously ([loadVocab]). On a cold start the very first gesture
 * can beat that load and — with an empty word set — decode to nothing (the
 * "first swipe does nothing, second works" bug). If the list isn't ready yet,
 * briefly join the in-flight load (reusing its work, not reloading) so the
 * first swipe decodes against a real vocabulary. Only ever blocks once, and
 * only for the load's remaining time.
 */
internal fun FeatherKeyImeService.ensureVocabReady() {
    if (vocab.words.isNotEmpty()) return
    runCatching { runBlocking { vocabJob?.join() } }
}
