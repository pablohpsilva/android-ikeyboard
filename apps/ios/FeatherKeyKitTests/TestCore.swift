import Foundation
import Security
@testable import FeatherKeyKit

/// A scratch `KeyboardCore` for host-testable Swift unit tests: a fresh
/// container per call, so each test gets an isolated encrypted store. Factored
/// out of `CoreKeyboardEngineTests.swift`'s inline setup (see
/// `test_decode_at_a_key_centre_returns_that_keys_letter`) so
/// `SmartTypingTests.swift` — which talks to the raw `KeyboardCore` rather
/// than the `CoreKeyboardEngine` wrapper, since the smart-typing methods have
/// no wrapper of their own yet — does not duplicate it.
func makeTestCore() throws -> KeyboardCore {
    let dir = URL(fileURLWithPath: NSTemporaryDirectory())
        .appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    var keyBytes = [UInt8](repeating: 0, count: 32)
    guard SecRandomCopyBytes(kSecRandomDefault, keyBytes.count, &keyBytes) == errSecSuccess else {
        throw NSError(domain: "FeatherKeyTests", code: 1,
                      userInfo: [NSLocalizedDescriptionKey: "RNG failed"])
    }
    let dbPath = dir.appendingPathComponent("core.redb").path
    return try KeyboardCore.open(
        dbPath: dbPath,
        deviceKey: Data(keyBytes),
        languages: [LanguagePack(tag: "en", words: ["hello"], proper: [])]
    )
}
