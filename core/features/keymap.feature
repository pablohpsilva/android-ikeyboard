# BDD specification — long-press accent alternates.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in crates/keymap/src/lib.rs and
# crates/featherkey-core/src/ffi/tests.rs (keymap_parity_tests); as the cucumber
# harness is wired up (SEDD §12), these steps bind directly to those.

Feature: Long-press accent alternates
  As a person typing on FeatherKey
  I want holding a letter to offer the accented variants my language actually uses
  So that a straight-down slide lands on the accent I meant (BR-72, BR-18)

  @BR-72
  Scenario: Holding a letter with accents offers its full variant set
    Given no active languages have been set
    When I hold "e"
    Then the offered variants are "é", "è", "ê", "ë"

  @BR-72
  Scenario: Holding a letter with no accents offers nothing
    Given no active languages have been set
    When I hold "q"
    Then no variants are offered

  @BR-18
  Scenario: The active languages order the offered variants
    Given German is the active language
    When I hold "a"
    Then "ä" is offered before "â"

  @BR-18
  Scenario: A different active language re-orders the same letter's variants
    Given French is the active language
    When I hold "e"
    Then "é" is offered before "ë"

  @BR-18
  Scenario: An accent-less primary language defers to a secondary that has one
    Given English is the primary active language and Portuguese is also active
    When I hold "a"
    Then the offered variants match Portuguese's ordering alone
