package com.featherkey.ffi

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * The only test in this repository that loads the real native core.
 *
 * ## The failure it exists for
 *
 * The committed UniFFI bindings and the built library can disagree — either one
 * can be the stale side. UniFFI raises an API-checksum mismatch on the first
 * call, [FeatherKeyBridge]'s callers wrap construction in `runCatching`, the
 * bridge stays null, and **the keyboard cannot type at all while every function
 * key still works.** It has happened twice in this project's history.
 *
 * Nothing in `ci-local.sh` could catch it: `bindings_check.py` compares the
 * committed bindings to the Rust *source*, never to a built binary. This test
 * closes that gap by calling through the real generated bindings into a real
 * `cdylib`.
 *
 * It goes through [FeatherKeyBridge] rather than the generated `KeyboardCore`
 * directly, so the hand-written wrapper — the one layer with no other test —
 * is exercised on the same pass.
 *
 * ## Why it is allowed to skip, and when it is not
 *
 * A test that silently skips is a test that silently never runs. So: absent a
 * host library this SKIPS, keeping `./gradlew test` usable on a machine without
 * cargo — but it FAILS when `FEATHERKEY_REQUIRE_NATIVE` is set, which
 * `ci-local.sh` and CI both do. The skip is a developer convenience; the gate
 * is not optional.
 *
 * Build the library with:
 *
 *     cargo build -p featherkey-core --features uniffi
 */
class NativeCoreSmokeTest {

    /** Gradle forwards no environment by default and `build.gradle.kts` forwards
     *  this one unconditionally, so an *empty* value means unset. */
    private fun required(): Boolean =
        !System.getenv("FEATHERKEY_REQUIRE_NATIVE").isNullOrEmpty()

    private fun libraryDir(): String? = System.getProperty("jna.library.path")

    /** Only a *loadable* library counts. `cargo build` leaves `libfeatherkey_core.a`,
     *  `.d` and `.rlib` beside the shared object, so a prefix match reports
     *  "present" for a directory JNA cannot load anything from — and the skip
     *  path is then never taken, turning a missing library into an
     *  UnsatisfiedLinkError instead of a clear message. */
    private fun libraryPresent(): Boolean =
        libraryDir()?.let { dir ->
            File(dir).listFiles()?.any { f ->
                f.name.startsWith("libfeatherkey_core.") &&
                    (f.name.endsWith(".dylib") || f.name.endsWith(".so"))
            }
        } == true

    private fun skipOrFail() {
        if (required()) {
            throw AssertionError(
                "FEATHERKEY_REQUIRE_NATIVE is set but no libfeatherkey_core.* was found in " +
                    "${libraryDir()} — build it with " +
                    "`cargo build -p featherkey-core --features uniffi`",
            )
        }
        assumeTrue(
            "no host library; skipping. Set FEATHERKEY_REQUIRE_NATIVE=1 to make this fatal.",
            false,
        )
    }

    private fun openBridge(): FeatherKeyBridge {
        val db = Files.createTempDirectory("featherkey-smoke")
            .resolve("core.redb")
            .toString()
        return FeatherKeyBridge.open(
            dbPath = db,
            deviceKey = ByteArray(32) { 7 },
            languages = listOf(
                // Frequency order, most frequent first — NOT alphabetical.
                Language("en", listOf("the", "cat", "car", "dog")),
            ),
        )
    }

    @Test
    fun `the committed bindings match the built library`() {
        if (!libraryPresent()) return skipOrFail()

        val bridge = openBridge()
        try {
            // One call per exported Rust module. A checksum mismatch throws on
            // the first call reached, so the breadth here is about identifying
            // WHICH module drifted — it is not a coverage exercise, and the
            // per-assertion labels are what make the failure legible.
            assertTrue("ffi/layout.rs: layoutKeys", bridge.layoutKeys().isNotEmpty())
            assertTrue("ffi/layout.rs: activeLanguages", bridge.activeLanguages().contains("en"))
            // The fixture above pins the primary language to "en", so the period
            // form is deterministic here; the locale table itself is tested in
            // featherkey-layout-engine, not across the boundary.
            assertEquals("ffi/layout.rs: decimalSeparator", "." to ",", bridge.decimalSeparator())
            assertEquals("ffi/keymap.rs: no alternates for q", emptyList<String>(), bridge.alternatesFor("q"))
            assertTrue("ffi/keymap.rs: alternates for e", bridge.alternatesFor("e").isNotEmpty())
            assertTrue("ffi/decode.rs: suggest", bridge.suggest("", "ca").any { it.word == "cat" })
            assertTrue("ffi/emoji.rs: emojiCategories", bridge.emojiCategories().isNotEmpty())
            assertTrue("ffi/typing.rs: autoCapitalize", bridge.autoCapitalize(""))
            assertEquals("ffi/typing.rs: matchCase", "Cat", bridge.matchCase("Dog", "cat"))
            assertTrue("ffi/lifecycle.rs: persist", runCatching { bridge.persist() }.isSuccess)
        } finally {
            // In a finally so a failed assertion cannot leak the native handle
            // into whatever runs next in this JVM.
            bridge.close()
        }
    }

    @Test
    fun `the layout the bindings report is the one decode resolves against`() {
        // The two sides of the same contract, checked through the real library:
        // the shell draws from layoutKeys() and taps come back through decode().
        // If those ever describe different coordinate spaces, every keystroke
        // lands on the wrong key — and no pure-Rust test can see a marshalling
        // bug that only appears across the FFI.
        if (!libraryPresent()) return skipOrFail()

        val bridge = openBridge()
        try {
            val key = bridge.layoutKeys().first()
            val decoded = bridge.decode(key.x + key.width / 2f, key.y + key.height / 2f)
            assertEquals(
                "a touch at a key's centre must decode to that key",
                key.label,
                decoded.best,
            )
        } finally {
            bridge.close()
        }
    }
}
