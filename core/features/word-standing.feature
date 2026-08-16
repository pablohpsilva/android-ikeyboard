# BDD specification — a word must EARN the right to veto an autocorrect.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form lives in crates/word-standing/src/lib.rs and
# crates/autocorrect/src/lib.rs.
#
# The defect these close: `is_known` used `contains_key` on a map that already
# counted occurrences, so typing a word ONCE made it permanently uncorrectable.

Feature: Word standing

  @BR-77
  Scenario: A word typed once has not earned protection
    Given the user has typed "teh" once
    And has never defended it
    Then "teh" does not veto a correction

  @BR-77
  Scenario: Reverting an autocorrect earns protection immediately
    Given the autocorrect changed "kubernetes" to something else
    And the user reverted it
    Then "kubernetes" vetoes every future correction

  @BR-77
  Scenario: A habitual typo the user keeps fixing never graduates
    Given the user has typed "recieve" five times
    And has deleted and retyped it five times
    Then "recieve" does not veto a correction

  @BR-77
  Scenario: A word typed often and never rejected graduates
    Given the user has typed "featherkey" three times
    And has never deleted and retyped it
    Then "featherkey" vetoes a correction

  @BR-12
  Scenario: An explicitly added dictionary word is always protected
    Given the user added "Pablo" to the dictionary
    And has never typed it
    Then "Pablo" vetoes every correction
