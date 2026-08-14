# BDD specification — smart typing (auto-capitalization, double-space-period,
# smart punctuation).
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in
# crates/smart-typing/tests/smart_typing_spec.rs; as the cucumber harness is
# wired up (SEDD §12), these steps bind directly to it.

Feature: Smart typing assistance
  As a person typing on FeatherKey
  I want obvious mechanical edits made for me
  So that my prose is correctly capitalized and punctuated without extra taps

  @BR-48 @mvp
  Scenario: The first letter of a field is capitalized
    Given the text before the caret is ""
    Then the next letter is auto-capitalized

  @BR-48 @mvp
  Scenario: The first letter of a new sentence is capitalized
    Given the text before the caret is "Hello world. "
    Then the next letter is auto-capitalized

  @BR-48 @mvp
  Scenario: A letter mid-word is not capitalized
    Given the text before the caret is "Hello wor"
    Then the next letter is not auto-capitalized

  @BR-48 @mvp
  Scenario: A double space becomes a period and a space
    Given the text before the caret is "hello "
    When I type a space
    Then the trailing space is replaced with ". "

  @BR-48 @mvp
  Scenario: A single space between words is left alone
    Given the text before the caret is "hello"
    When I type a space
    Then nothing is replaced

  @BR-48 @mvp
  Scenario: A quote at the start of a span opens
    Given the text before the caret is ""
    When I type a straight double quote
    Then the committed character is the opening curly quote "“"

  @BR-48 @mvp
  Scenario: A quote after a letter closes
    Given the text before the caret is "bye"
    When I type a straight double quote
    Then the committed character is the closing curly quote "”"

  @BR-48
  Scenario: A newline starts a new sentence
    Given the text before the caret is "hello\n"
    When the keyboard decides the next letter's case
    Then it capitalizes

  @BR-48
  Scenario: A picked suggestion keeps the word's leading capital
    Given the user typed "Hel"
    When the suggestion "hello" is committed
    Then the committed text is "Hello"

  @BR-48 @BR-69
  Scenario: A word right after a sentence terminator is a sentence start
    Given the text before the caret is "Hi. paris"
    And the committed word is "paris"
    Then the word began a new sentence

  @BR-48 @BR-69
  Scenario: A word after another ordinary word is not a sentence start
    Given the text before the caret is "hi paris"
    And the committed word is "paris"
    Then the word did not begin a new sentence

  @BR-48
  Scenario: Sentence punctuation pulls tight against the word before it
    Given the text before the caret is "word "
    When I type a comma
    Then the trailing space is removed and the comma is committed

  # The shift key's state machine: the other half of capitalization. Auto-caps
  # decides whether the caret wants a capital; this decides what the key is
  # asking for. They meet in shift_after_auto_caps.

  @BR-48
  Scenario: One shift tap capitalizes only the next letter
    Given the shift key is off
    When I tap shift once and type a letter
    Then that letter is capitalized and the one after it is not

  @BR-48
  Scenario: Two quick shift taps lock caps
    Given the shift key is off
    When I tap shift twice within the double-tap window
    Then caps lock is engaged

  @BR-48
  Scenario: Caps lock survives typing whole words
    Given caps lock is engaged
    When I type several words with spaces between them
    Then every letter is capitalized and the lock is still engaged

  @BR-48
  Scenario: A third quick tap releases the lock rather than re-locking it
    Given caps lock is engaged
    When I tap shift again straight away
    Then the shift key returns to off

  @BR-48
  Scenario: Auto-capitalization cannot cancel a lock the user set
    Given caps lock is engaged
    When the caret moves somewhere that wants lowercase
    Then caps lock is still engaged

  @BR-48
  Scenario: Typing between two shift taps prevents an accidental lock
    Given I tap shift, type a letter, then tap shift again quickly
    When the second tap is handled
    Then the shift key is a one-shot, not a lock
