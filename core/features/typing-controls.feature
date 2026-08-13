# BDD specification — the user's control over what the keyboard does to their text.
#
# BR-15: "Autocorrect aggressiveness must be user-adjustable (including the
# ability to reduce or disable it)." Until now the only switch in FeatherKey was
# `learningEnabled`: auto-correction, predictive text, auto-capitalisation and
# the double-space period shortcut could not be turned off at all.
#
# This closes the "disable" half. A three-level aggressiveness SCALE is
# deliberately not built — there is no second concrete case for a middle setting
# yet, and the core's autocorrect gate already carries a confidence floor that
# such a scale would tune rather than replace. Recorded as deferred, not
# forgotten.
#
# The executable form is TypingBehaviorTest.kt. Each scenario's real assertion is
# that the core is NOT CONSULTED when a switch is off — "asked and discarded the
# answer" is a different and worse behaviour that a result-based check cannot
# tell apart.

Feature: Typing behaviours can be turned off
  As a person who does not want the keyboard changing my words
  I want to switch off auto-correction, predictions, auto-capitalisation and
  the period shortcut independently
  So that the keyboard does what I tell it (BR-15)

  @BR-15
  Scenario: Auto-correction off leaves the typed word alone
    Given auto-correction is switched off
    When I type a word one letter away from a dictionary word
    Then the word I typed is committed unchanged
    And the core is not asked for a correction

  @BR-15
  Scenario: Predictions off empties the strip but keeps swipe results
    Given predictive text is switched off
    When I type a prefix
    Then no completions appear in the suggestion strip
    But a swiped word still appears, because a swipe has no other output

  @BR-15
  Scenario: Auto-capitalisation off leaves the shift key alone
    Given auto-capitalisation is switched off
    When I start a new sentence
    Then shift is not armed

  @BR-15
  Scenario: The period shortcut off leaves a double space as two spaces
    Given the "." shortcut is switched off
    When I type two spaces
    Then two spaces are committed

  @BR-15
  Scenario: Each switch is independent
    Given auto-correction is switched off
    And predictive text is switched on
    When I type a prefix
    Then completions still appear in the suggestion strip

  @BR-15
  Scenario: Every behaviour is on for someone who never opens settings
    Given I have just upgraded from a version without these switches
    Then auto-correction, predictions, auto-capitalisation and the period
      shortcut are all still on
