plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.featherkey.ffi"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        // The UniFFI bindgen writes generated Kotlin into src/main/kotlin/uniffi/…
        // and the cargo-ndk build drops per-ABI .so files into src/main/jniLibs/.
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin { jvmToolchain(17) }

    testOptions.unitTests.all {
        // Where NativeCoreSmokeTest looks for the HOST-target library built by
        // `cargo build -p featherkey-core --features uniffi`. Resolved from this
        // module rather than the working directory so it holds however Gradle is
        // invoked. core/target/ is git-ignored, so the artifact cannot be
        // committed (native binaries are never checked in — see .gitignore).
        it.systemProperty(
            "jna.library.path",
            project.projectDir.resolve("../../../core/target/debug").canonicalPath,
        )
        // Gradle forwards NO environment to test JVMs, so this has to be
        // explicit. It is empty when unset, which the test treats as "not
        // required" — hence isNullOrEmpty() there rather than a null check.
        it.environment("FEATHERKEY_REQUIRE_NATIVE", System.getenv("FEATHERKEY_REQUIRE_NATIVE") ?: "")

        // ALWAYS re-run. Neither of this test's real inputs — the environment
        // flag, and whether a host library exists on disk outside the Gradle
        // tree — is something Gradle tracks, so it happily reports UP-TO-DATE
        // and leaves the previous run's results in place.
        //
        // That is not a theoretical concern: it happened here. ci-local.sh
        // reported ALL GATES PASSED while this task never executed and the
        // stale XML from an earlier skipped run stood in for it — the gate
        // against a silently-absent check, silently absent. Two tests, about a
        // second; correctness is worth more than the second.
        it.outputs.upToDateWhen { false }
    }
}

dependencies {
    // JNA is the runtime the UniFFI-generated bindings use to load libfeatherkey_core.so.
    // The @aar classifier bundles the native JNA dispatcher for Android.
    implementation("net.java.dev.jna:jna:5.15.0@aar")
    // The SAME JNA without the classifier: NativeCoreSmokeTest runs on a host
    // JVM, where the aar's Android dispatcher is useless. The two coexist —
    // only the test source set sees the plain jar.
    testImplementation("net.java.dev.jna:jna:5.15.0")
    testImplementation("junit:junit:4.13.2")
    implementation(libs.androidx.core.ktx)
}
