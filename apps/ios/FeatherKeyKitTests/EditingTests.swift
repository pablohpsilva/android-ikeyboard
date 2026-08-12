import XCTest
@testable import FeatherKeyKit

/// Proves the cursor-movement/word-selection FFI surface (BR-49) round-trips
/// from Swift, in particular the UTF-16 <-> byte offset contract described in
/// `editing_api`'s doc comment: Swift's `NSRange`/`UITextInput` are UTF-16 at
/// the editor boundary, and the emoji case is the one that actually proves the
/// conversion happens rather than merely exercising the API.
final class EditingTests: XCTestCase {

    /// "a🎹b" is 3 UTF-16 code units ("a", the piano's surrogate pair, "b")
    /// and 5 UTF-8 bytes. Moving left from offset 3 (just after the piano)
    /// must clear the whole surrogate pair in one step, landing at UTF-16
    /// offset 1 — not offset 2, which would split it.
    func testCursorLeftClearsAWholeEmojiSurrogatePair() throws {
        let core = try makeTestCore()
        let moved = try core.cursorLeft(text: "a🎹b", idx: 3)
        XCTAssertEqual(moved, 1)
    }

    func testCursorRightClearsAWholeEmojiSurrogatePair() throws {
        let core = try makeTestCore()
        let moved = try core.cursorRight(text: "a🎹b", idx: 1)
        XCTAssertEqual(moved, 3)
    }

    /// An offset landing inside the piano's surrogate pair (UTF-16 offset 2)
    /// has no byte equivalent and must be rejected as an error, never guessed.
    func testAnOffsetInsideASurrogatePairIsRejected() throws {
        let core = try makeTestCore()
        XCTAssertThrowsError(try core.cursorLeft(text: "a🎹b", idx: 2)) { error in
            guard case FfiError.InvalidOffset = error else {
                return XCTFail("expected InvalidOffset, got \(error)")
            }
        }
    }

    func testCursorWordLeftAndRight() throws {
        let core = try makeTestCore()
        XCTAssertEqual(try core.cursorWordRight(text: "hello world", idx: 0), 5)
        XCTAssertEqual(try core.cursorWordLeft(text: "hello world", idx: 11), 6)
    }

    /// Selecting from inside a word takes the whole word, in UTF-16 offsets.
    func testSelectWordAtReturnsUtf16Bounds() throws {
        let core = try makeTestCore()
        let sel = try core.selectWordAt(text: "hello world", idx: 8)
        XCTAssertEqual(sel.start, 6)
        XCTAssertEqual(sel.end, 11)
    }

    /// A negative offset from a misbehaving caller is an error value, never a
    /// crash — mirrors the `i32 -> usize` boundary conversion in `ffi/editing.rs`.
    func testANegativeOffsetIsRejectedNotACrash() throws {
        let core = try makeTestCore()
        XCTAssertThrowsError(try core.cursorLeft(text: "hello", idx: -1)) { error in
            guard case FfiError.InvalidOffset = error else {
                return XCTFail("expected InvalidOffset, got \(error)")
            }
        }
    }
}
