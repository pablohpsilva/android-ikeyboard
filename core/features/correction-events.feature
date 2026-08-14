# BDD specification — correction events (deriving learning signals from how the
# user reacts to a correction).
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in
# crates/correction-events/src/tests.rs, ported one-for-one from the Kotlin
# CorrectionDetectorTest that previously specified these rules.

Feature: Correction signals from the user's own behaviour
  As a person typing on FeatherKey
  I want the keyboard to learn from how I react to its corrections
  So that it stops making the ones I keep undoing, and makes the ones I keep reaching for

  @BR-12
  Scenario: Undoing a correction is a leave-my-word-alone signal
    Given the keyboard autocorrected "teh" to "the"
    When I immediately press backspace to undo it
    Then a revert signal is emitted carrying the word I actually typed

  @BR-12
  Scenario: A backspace long after a correction is not an undo
    Given the keyboard autocorrected "teh" to "the"
    And I have since picked a suggestion
    When I press backspace
    Then no revert signal is emitted

  @BR-12
  Scenario: Typing on after a correction confirms it
    Given the keyboard autocorrected "teh" to "the"
    When I keep typing instead of undoing it
    Then the correction is reported as kept

  @BR-12
  Scenario: Reaching by hand a correction that was withheld confirms the gate was too cautious
    Given the gate withheld a correction to "cat"
    When I manually type "cat" at the very next word
    Then the correction is reported as reached

  @BR-12
  Scenario: A withheld correction reached much later is not counted
    Given the gate withheld a correction to "cat"
    And I have since committed an unrelated word
    When I type "cat"
    Then no reached signal is emitted

  @BR-12
  Scenario: Picking a suggestion that was not the top one is a ranking signal
    Given the strip offered several completions for "te"
    When I pick the second one rather than the first
    Then a lower-ranked-pick signal is emitted for that prefix

  @BR-12
  Scenario: Picking the top suggestion says nothing about the ranking
    Given the strip offered several completions for "te"
    When I pick the first one
    Then no lower-ranked-pick signal is emitted

  @BR-26
  Scenario: Moving to a new field leaks no correction judgment
    Given the keyboard autocorrected a word and the gate withheld another
    When I move to a different input field
    Then all retained correction state is dropped without emitting a signal
