# BDD specification — swipe/glide decoding lives in the shared Rust core.
# The SHARK²-style decoder was moved out of the Android Kotlin shell into
# `featherkey-gesture` and exposed over the FFI as `decode_gesture`, so a swipe
# is decoded by the same engine on every platform. The observable behaviour is
# path-in / ranked-words-out through the core (BR-41), consumed by iOS this wave.

Feature: FeatherKey decodes swipe gestures in the shared core
  As a person glide-typing on the FeatherKey keyboard
  I want a swipe across a word's letters to insert that word
  So that swipe typing uses the exact engine on every platform, not a Swift copy

  @BR-41 @BR-70
  Scenario: A swipe over a word's letters decodes to that word
    Given the FeatherKey iOS keyboard is shown in a text field
    When the user glides the finger across the letters of "hello"
    Then the shared core decodes the path to the word "hello"
    And the word is committed with a trailing space
    And the decision came from the shared core, not from Swift

  @BR-41
  Scenario: A quick tap is never treated as a swipe
    Given the FeatherKey iOS keyboard is shown in a text field
    When the user taps a single key without gliding
    Then the gesture is classified as a tap, not a swipe
    And the per-key tap decode inserts the character as usual

  @BR-41
  Scenario: The other glide candidates are offered as alternatives
    Given the user has glided a word onto the field
    When the core returns more than one candidate for the path
    Then the remaining candidates appear in the suggestion strip
    And picking one replaces the committed word in place

  # A finger cannot trace a repeated letter, so "geet" and "gëtt" fold to the
  # same key path and their ideal polylines are identical — the location and
  # shape channels tie exactly and the discount decides alone. Whose evidence
  # breaks that tie is BR-78.

  @BR-78
  Scenario: A word the user has earned beats a commoner word of the same shape
    Given two words whose key paths trace the same polyline
    And the commoner one carries no evidence from the user
    And the rarer one has been defended by the user
    When the gesture is decoded
    Then the rarer, defended word ranks first

  @BR-78
  Scenario: A profile with no learned data decodes by bundled frequency alone
    Given no word carries any evidence from the user
    When a gesture is decoded
    Then the ranking is exactly the bundled-frequency ranking

  @BR-78
  Scenario: The keyboard's own guess does not outrank the word the user chose
    Given the keyboard has committed the same wrong word from a gesture repeatedly
    And the user has replaced it every time
    When the same gesture is decoded again
    Then the word the user chose ranks first

  @BR-79
  Scenario: After a gesture commits, every strip slot is an alternative
    Given a gesture has committed its best candidate
    Then the suggestion strip does not contain that candidate
    And picking the first suggestion still records it as the user's choice
