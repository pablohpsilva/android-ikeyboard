# BDD specification — the hidden seven-tap reveal on the Voice typing card.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in crates/easter-egg/src/lib.rs
# and crates/featherkey-core/src/ffi/tests.rs; as the cucumber harness is wired
# up (SEDD §12), these steps bind directly to those.
#
# The counting and the message are owned by the core, not the shell: the Android
# settings screen forwards a tap and renders whatever comes back, so this
# behaviour is verified entirely off-device.

Feature: A hidden reveal on the Voice typing card
  As the person who made this keyboard
  I want seven taps on the Voice typing card to reveal a fixed message
  So that the keyboard carries one quiet thing that is not advertised (BR-75)

  @BR-75
  Scenario: Six taps reveal nothing
    Given a fresh reveal latch
    When I tap 6 times
    Then nothing is revealed

  @BR-75
  Scenario: The seventh tap reveals the message
    Given a fresh reveal latch
    When I tap 7 times
    Then the message is revealed on the last tap

  @BR-75
  Scenario: The count restarts after a reveal
    Given a fresh reveal latch
    When I tap 8 times
    Then nothing is revealed on the last tap

  @BR-75
  Scenario: Every further seventh tap reveals it again
    Given a fresh reveal latch
    When I tap 14 times
    Then the message is revealed on the last tap
