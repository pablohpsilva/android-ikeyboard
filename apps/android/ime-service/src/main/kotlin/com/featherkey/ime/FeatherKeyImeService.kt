package com.featherkey.ime

/*
 * The FeatherKey IME. Shell-side composition of the input path: touch → native
 * decode → commit, with word-boundary correct + gated learning, live prediction
 * strip, shift, page switching, plus globe (IME switch) and mic (system voice).
 *
 * Privacy invariants:
 *  - E-2 / BR-26: the field's sensitivity is captured on every onStartInput and
 *    passed to every learn call, so a password field is never learned from.
 *  - BR-29/30/31: native calls are wrapped so a fault at the seam degrades to a
 *    dropped keystroke, never a crash of the host editor.
 */

import android.graphics.PointF
import android.inputmethodservice.InputMethodService
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.speech.SpeechRecognizer
import android.view.View
import android.view.inputmethod.EditorInfo
import com.featherkey.ffi.FeatherKeyBridge
import com.featherkey.ffi.FieldSensitivity
import com.featherkey.ffi.LatinLayout
import com.featherkey.ime.input.applyAutoCaps
import com.featherkey.ime.input.applyFieldLayout
import com.featherkey.ime.input.applyLanguages
import com.featherkey.ime.input.applyShiftTap
import com.featherkey.ime.input.commitSuggestion
import com.featherkey.ime.input.handleAccent
import com.featherkey.ime.input.handleChar
import com.featherkey.ime.input.handleEmoji
import com.featherkey.ime.input.handleFunction
import com.featherkey.ime.input.handleGesture
import com.featherkey.ime.input.handleTouch
import com.featherkey.ime.input.loadVocab
import com.featherkey.ime.input.refreshEmojiState
import com.featherkey.ime.input.renderKeys
import com.featherkey.ime.input.spaceHint
import com.featherkey.ime.input.updateSuggestions
import com.featherkey.keyboard.KeyboardView
import com.featherkey.onboarding.ConsentStore
import com.featherkey.platform.DeviceDictionary
import com.featherkey.platform.EditorInfoSensitivity
import com.featherkey.platform.KeyboardAppearancePrefs
import com.featherkey.platform.TypingBehavior
import com.featherkey.platform.TypingBehaviorPrefs
import com.featherkey.platform.KeyboardLayoutChoice
import com.featherkey.platform.KeyboardLayoutPrefs
import com.featherkey.platform.KeystoreKeyProvider
import com.featherkey.platform.LanguagePrefs
import com.featherkey.platform.PhysicalKeyboardLayout
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext

class FeatherKeyImeService : InputMethodService() {

    /** The native bridge. Opened off the main thread ([bridgeJob]) so the heavy
     *  keystore + lexicon + FST work never blocks the keyboard from appearing;
     *  null until that completes. Input-path callers gate on [ensureBridgeReady]. */
    @Volatile internal var bridge: FeatherKeyBridge? = null
    /** The in-flight [bridge] open, joined by [ensureBridgeReady] on first use. */
    private var bridgeJob: Job? = null
    internal val ioScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    internal var field: FieldSensitivity = FieldSensitivity { false }
    internal val pending = StringBuilder()
    private var persistJob: Job? = null

    internal var keyboard: KeyboardView? = null
    internal var recognizer: SpeechRecognizer? = null

    private lateinit var langPrefs: LanguagePrefs
    /** Keyboard height / outlines / haptics prefs, re-read per field like languages. */
    private lateinit var appearancePrefs: KeyboardAppearancePrefs
    private lateinit var typingPrefs: TypingBehaviorPrefs

    /**
     * The four BR-15 switches for the current field. Read on `onStartInput`
     * like the appearance snapshot, so a change in settings takes effect on the
     * next field rather than mid-word. Defaults to all-on, which is also the
     * value an upgrading user gets until they touch anything.
     */
    @Volatile internal var typing = TypingBehavior()
    /** The user's chosen Latin key arrangement (BR-68), re-read per field. */
    private lateinit var layoutPrefs: KeyboardLayoutPrefs
    /** The active languages currently loaded into the core (order = preference). */
    internal var currentTags: List<String> = emptyList()
    /** Frequency-ranked vocabulary for suggestions + swipe (loaded off the input path). */
    @Volatile internal var vocab: Vocabulary = Vocabulary.empty()
    /** Swipe candidates bucketed by first key, rebuilt with [vocab]; scanned per
     *  gesture instead of re-deriving every word's key path each swipe. */
    @Volatile internal var gestureIndex: GestureDecoder.Index = GestureDecoder.Index.EMPTY
    /** The in-flight [vocab] load, joined by [ensureVocabReady] on a cold-start gesture. */
    internal var vocabJob: Job? = null
    /**
     * The device's own dictionary (Android TextServices) for the primary
     * language — the base vocabulary for scripts we bundle no word list for
     * (Russian, Greek, …). Its lookups are async; the callback refreshes the
     * strip. Never queried in a sensitive field (E-2/BR-26).
     */
    internal lateinit var deviceDict: DeviceDictionary
    /** Derives correction learning signals (revert, lower-ranked pick, delete-retype)
     *  from the raw editing events; the core consumes the resulting observations. */
    /** The correction-signal derivation lives in the core
     *  (`featherkey-correction-events`); the shell only reports events. Absent
     *  bridge = no signal, which is the same degradation as any other learning
     *  call and never blocks typing. */
    /** The last committed word, lowercased — the context for the next prediction. */
    @Volatile internal var lastWord: String? = null
    /** The word last committed as a single atomic unit (swipe / picked suggestion),
     *  so a whole-word backspace can report the rejected form as a delete-retype. */
    internal var lastAtomicWord: String? = null
    /**
     * Length of the text last committed as a single unit — a picked suggestion
     * (word + trailing space) or a swipe result — or 0 if the last edit was not
     * such a unit. While non-zero, the next single backspace deletes that whole
     * span instead of one character, so a wrong swipe or suggestion clears in one
     * tap. Any other edit (typing, space, emoji, a new field) disarms it.
     */
    internal var atomicSpan: Int = 0
    /** The active field's inputType — drives [getCursorCapsMode] auto-capitalization. */
    internal var editorInputType: Int = 0
    /** The active field's raw imeOptions — Enter routing (see [EnterKey]). */
    internal var editorImeOptions: Int = 0
    /** The active field's requested IME action (Send/Search/Next/…), masked out. */
    internal var editorAction: Int = EditorInfo.IME_ACTION_UNSPECIFIED
    /** Logical-space centre of each letter key, for computing tap offsets to learn. */
    @Volatile internal var keyCenters: Map<Char, PointF> = emptyMap()
    /** The learning-consent toggle (BR-22); learning is off until opted in. */
    @Volatile internal var learningEnabled = false

    /**
     * Whether the user has seen and accepted the off-device dictation notice
     * (BR-21, BR-22, BR-43). Mirrored from the DataStore flow exactly as
     * [learningEnabled] is, because `startVoiceInput` is a synchronous touch
     * handler and cannot suspend to read it.
     *
     * Default false, and the asynchronous mirror means it reads false for the
     * first moments of a session. That fails SAFE: the worst case is the notice
     * shown once more than strictly necessary, never dictation starting
     * undisclosed.
     */
    @Volatile internal var dictationDisclosed = false

    // Coalesces multiple device-dictionary results that land within a frame into a
    // single strip refresh (each language answers separately; without this a
    // keystroke re-runs rankForStrip once per answering language).
    private val refreshStrip = Runnable { updateSuggestions() }

    /**
     * Whether the system draws its IME navigation bar inside the keyboard window,
     * read once here at service creation and pushed into every input view.
     *
     * Read here, and only here, on purpose. `Settings.Secure` is a
     * ContentResolver call; issuing one from the view's layout path deadlocks
     * against system_server while it is waiting on this IME, and the keyboard
     * then never appears — no crash, nothing in the log. Service creation
     * happens before any keyboard window exists, so it is safe.
     *
     * The cost is that a navigation-style change is picked up when the IME
     * process next starts rather than instantly. That is a rare, deliberate
     * user action, and it restarts the IME anyway.
     */
    private var imeNavBarPresent = true

    /**
     * Read the navigation style once, *after* the current binding completes.
     *
     * The post is the whole point. `Settings.Secure` is a ContentResolver call,
     * and every synchronous place to put one inside an IME turned out to be a
     * path where system_server is already waiting on this service — the view's
     * layout pass, and `onCreate` itself. The call then deadlocks and the
     * keyboard simply never appears: no crash, no log line, nothing. Running it
     * from a posted message means the bind has returned before the query starts.
     *
     * The cost is that a navigation-style change is picked up when the IME
     * process next starts rather than instantly — a rare, deliberate action that
     * restarts the IME anyway.
     */
    private fun readNavStyleWhenIdle() {
        Handler(Looper.getMainLooper()).post {
            val gesture = runCatching {
                Settings.Secure.getInt(contentResolver, NAVIGATION_MODE, GESTURE_NAVIGATION)
            }.getOrDefault(GESTURE_NAVIGATION) == GESTURE_NAVIGATION
            imeNavBarPresent = gesture
            keyboard?.imeNavBarPresent = gesture
        }
    }

    override fun onCreate() {
        super.onCreate()
        readNavStyleWhenIdle()
        langPrefs = LanguagePrefs(this)
        appearancePrefs = KeyboardAppearancePrefs(this)
        typingPrefs = TypingBehaviorPrefs(this)
        layoutPrefs = KeyboardLayoutPrefs(this)
        currentTags = langPrefs.activeTags()
        // The device dictionary's async lookups refresh the strip on completion.
        deviceDict = DeviceDictionary(this) {
            keyboard?.removeCallbacks(refreshStrip)
            keyboard?.postDelayed(refreshStrip, DEVICE_REFRESH_COALESCE_MS)
        }
        deviceDict.setLanguages(currentTags)
        loadVocab(currentTags)
        val consent = ConsentStore(applicationContext)
        consent.learningEnabled
            .onEach { learningEnabled = it }
            .launchIn(ioScope)
        consent.dictationDisclosed
            .onEach { dictationDisclosed = it }
            .launchIn(ioScope)
        // Open the native bridge off the main thread. Provisioning the keystore
        // key, parsing the lexicon word lists and building the core's FSTs together
        // cost ~1s+ on older devices; doing them here (in onCreate, on the main
        // thread) would block the keyboard from appearing that whole time. Instead
        // the keyboard shows immediately with the view's fallback QWERTY, letter
        // taps still decode (the tap model is geometry-only), and the first call
        // that truly needs the core waits for this via [ensureBridgeReady]. The
        // real layout swaps in when the open completes.
        bridgeJob = ioScope.launch {
            // Degrade-don't-crash (BR-29/30/31): a keystore, lexicon-parse or
            // store-open fault here must NOT crash the IME. An uncaught throw in
            // this coroutine kills the service — the keyboard then shows only the
            // suggestion strip and never reopens (a locked/corrupt redb after the
            // process is killed mid-write can make open() throw on every start). On
            // failure the bridge stays null: the view still renders its fallback
            // QWERTY and every bridge call site is null-safe, so typing survives.
            runCatching {
                val key = KeystoreKeyProvider(this@FeatherKeyImeService).provisionDataKey()
                try {
                    val dbPath = File(filesDir, "featherkey.redb").absolutePath
                    bridge = FeatherKeyBridge.open(dbPath, key, Lexicons.load(applicationContext, currentTags))
                } finally {
                    key.fill(0) // wipe the shell's copy whether or not open succeeded
                }
            }
            // One-time migration of legacy plaintext learning (usage.tsv/context.tsv)
            // into the now-open encrypted core, then secure-delete the cleartext.
            // Off the main thread, after open; failure leaves the files for a retry
            // on the next launch (set-semantics makes that idempotent). BR-13/BR-62.
            bridge?.let { b -> runCatching { LegacyMigration.migrate(filesDir, b) } }
            bridge?.let { b -> runCatching { EmojiRecentsMigration.migrate(this@FeatherKeyImeService, filesDir, b) } } // BR-44
            withContext(Dispatchers.Main) { keyboard?.keys = renderKeys(); refreshEmojiState(keyboard) }
        }
        // Ease the whole keyboard up when it shows and down when it hides.
        window?.window?.setWindowAnimations(R.style.ImeWindowAnimation)
    }

    /**
     * Block until the native bridge has finished opening, if it hasn't already.
     * The open runs off the main thread ([bridgeJob]); the input path can't decode
     * or rank without it, so the first keystroke/gesture joins the in-flight open
     * (reusing its work, never reloading). Only ever blocks once, and only for the
     * open's remaining time — which has been running since onCreate, so much of it
     * overlaps the user reaching for the first key. Mirrors [ensureVocabReady].
     */
    internal fun ensureBridgeReady() {
        if (bridge != null) return
        runCatching { runBlocking { bridgeJob?.join() } }
    }

    override fun onCreateInputView(): View {
        val view = KeyboardView(this)
        view.imeNavBarPresent = imeNavBarPresent
        view.keys = renderKeys() // fallback QWERTY until the bridge finishes opening
        view.spaceHint = spaceHint(currentTags)
        view.onAccentAlternates = { ch -> runCatching { bridge?.alternatesFor(ch.toString()) }.getOrNull() ?: emptyList() }
        view.onKeyTouch = { x, y -> handleTouch(x, y) }
        view.onCharKey = { ch -> handleChar(ch) }
        view.onShiftTap = { gapMs -> applyShiftTap(gapMs) }
        view.onFunctionKey = { fk -> handleFunction(fk) }
        view.onSuggestion = { i -> commitSuggestion(i) }
        view.onGesture = { pathPts, centers -> handleGesture(pathPts, centers) }
        view.onEmoji = { emoji -> handleEmoji(emoji) }
        view.onAccentKey = { ch -> handleAccent(ch) }
        refreshEmojiState(view) // already-open bridge case; the bridgeJob callback covers the rest
        keyboard = view
        applyAppearance()
        return view
    }

    /**
     * Push the current appearance preferences (height, key outlines, haptics) into
     * the keyboard view. Read synchronously and re-applied on each [onStartInput],
     * so a change made in settings takes effect on the next field — the same
     * pattern [applyLanguages] uses.
     */
    private fun applyAppearance() {
        typing = typingPrefs.snapshot()
        val a = appearancePrefs.snapshot()
        keyboard?.applyAppearance(
            heightScale = a.height.scale,
            keyOutlines = a.keyOutlines,
            haptics = a.haptics,
        )
    }

    /**
     * Push the chosen Latin layout to the core, then re-pull the rendered keys so
     * render and decode stay in lockstep. Read-on-next-field, like [applyLanguages]
     * and [applyAppearance]. AUTO resolves to a probed physical-keyboard layout if
     * one is attached, else stays AUTO so the core uses the per-language default.
     */
    private fun applyLayout() {
        val choice = layoutPrefs.choice()
        val resolved = if (choice == KeyboardLayoutChoice.AUTO) {
            runCatching { PhysicalKeyboardLayout.detect() }.getOrNull() ?: KeyboardLayoutChoice.AUTO
        } else {
            choice
        }
        val kind = when (resolved) {
            KeyboardLayoutChoice.AUTO -> LatinLayout.AUTO
            KeyboardLayoutChoice.QWERTY -> LatinLayout.QWERTY
            KeyboardLayoutChoice.QWERTZ -> LatinLayout.QWERTZ
            KeyboardLayoutChoice.AZERTY -> LatinLayout.AZERTY
        }
        runCatching { bridge?.setLatinLayout(kind) }
        // The alpha page may have changed; re-pull keys (also refreshes keyCenters
        // for the tap model via renderKeys()'s `.also`, same as applyLanguages).
        keyboard?.let { it.keys = renderKeys() }
    }

    override fun onStartInput(info: EditorInfo?, restarting: Boolean) {
        super.onStartInput(info, restarting)
        val sensitive = EditorInfoSensitivity.isSensitive(info)
        field = FieldSensitivity { sensitive } // captured once per field (E-2)
        pending.clear()
        atomicSpan = 0
        lastWord = null // a new field starts with no preceding-word context
        runCatching { bridge?.correctionClear() } // a new field is a hard boundary: no correction
        // judgment (revert lookback or withheld note) leaks across fields
        editorInputType = info?.inputType ?: 0
        editorImeOptions = info?.imeOptions ?: 0
        editorAction = editorImeOptions and EditorInfo.IME_MASK_ACTION
        keyboard?.suggestions = emptyList()
        applyFieldLayout()
        // Pick up any language or appearance changes made in settings since the
        // last field (both are read synchronously and take effect from here on).
        applyLanguages(langPrefs.activeTags())
        applyLayout()
        applyAppearance()
        applyAutoCaps() // start a sentence/name field already shifted
    }

    /** Once the input view is actually up, arm auto-caps for the field. onStartInput
     *  can run before the view exists (keyboard == null there), so the first field's
     *  capitalization must be set here or it is lost. */
    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        applyFieldLayout()
        applyAutoCaps()
    }

    override fun onFinishInput() {
        super.onFinishInput()
        pending.clear()
        atomicSpan = 0
        keyboard?.suggestions = emptyList()
        keyboard?.removeCallbacks(refreshStrip)
        schedulePersist(immediate = true)
    }

    internal fun schedulePersist(immediate: Boolean = false) {
        persistJob?.cancel()
        persistJob = ioScope.launch {
            if (!immediate) delay(PERSIST_DEBOUNCE_MS)
            runCatching { bridge?.persist() }
        }
    }

    override fun onDestroy() {
        recognizer?.destroy()
        deviceDict.close()
        ioScope.cancel()
        runCatching { bridge?.persist() }
        runCatching { bridge?.close() }
        super.onDestroy()
    }

    internal companion object {
        /** `Settings.Secure` key for the device's navigation style. */
        private const val NAVIGATION_MODE = "navigation_mode"

        /** Gesture navigation (0 = three-button, 1 = two-button) — the only mode
         *  that draws an IME navigation bar inside the keyboard's own window. */
        private const val GESTURE_NAVIGATION = 2

        const val PERSIST_DEBOUNCE_MS = 3_000L
        const val SUGGESTIONS = 3 // strip capacity
        // A rival key must carry at least this share of the best key's confidence
        // to override it on word-continuation grounds — so only a genuinely close
        // (between-keys) tap is rescued, never a far, clearly-different key.
        internal const val AMBIGUOUS_TAP_RATIO = 0.5f
        private const val DEVICE_REFRESH_COALESCE_MS = 16L // ~one frame; batch same-keystroke device results
        // Chars to fetch before the cursor to find the last grapheme cluster on
        // backspace — comfortably longer than the widest emoji cluster (a tag-flag
        // like the England flag is 14 UTF-16 units; a 4-person ZWJ family is 11).
        internal const val GRAPHEME_LOOKBEHIND = 32
    }
}
