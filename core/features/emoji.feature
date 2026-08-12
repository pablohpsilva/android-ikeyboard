# BDD specification — the emoji catalog and the recently-used model.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in crates/emoji/src/recents.rs
# and crates/featherkey-core/src/ffi/tests.rs (emoji_parity_tests); as the
# cucumber harness is wired up (SEDD §12), these steps bind directly to those.

Feature: Emoji catalog and recently-used emoji
  As a person typing on FeatherKey
  I want quick access to a curated emoji set and my own recent picks
  So that reaching for an emoji is as fast as on a modern iOS keyboard (BR-44)

  @BR-44 @mvp
  Scenario: The most recently used emoji leads the recents list
    Given no emoji have been used yet
    When I use "😀" and then "🎹"
    Then the recents list is "🎹", "😀" in that order

  @BR-44 @mvp
  Scenario: Using an emoji again moves it to the front instead of duplicating it
    Given the recents list is "🎹", "😀" in that order
    When I use "😀" again
    Then the recents list is "😀", "🎹" in that order

  @BR-44
  Scenario: The recents list never grows past its cap
    Given no emoji have been used yet
    When I use 40 distinct emoji, one after another
    Then the recents list holds exactly 30 emoji

  @BR-44
  Scenario: Migrating the legacy recents carries them across on upgrade
    Given the legacy Kotlin SharedPreferences recents are "😀", "🎹" in that order
    And no emoji have been used natively yet
    When the one-time migration runs
    Then the recents list is "😀", "🎹" in that order

  @BR-44
  Scenario: An interrupted migration retry does not double the list
    Given the legacy Kotlin SharedPreferences recents are "😀", "🎹" in that order
    When the one-time migration runs twice
    Then the recents list is "😀", "🎹" in that order

  @BR-44
  Scenario: A migrated entry never outranks emoji already used natively
    Given no emoji have been used yet
    And I use "🎹" natively
    When the legacy recents "😀" are migrated in
    Then the recents list is "🎹", "😀" in that order
