# BDD specification — dictation's off-device delegation.
#
# FeatherKey's mic key hands audio to android.speech.SpeechRecognizer, which on
# a stock device is a Google service: the audio leaves the device. That is the
# one part of this keyboard that is not on-device, and 0.3.0 shipped it with no
# disclosure anywhere — onboarding, settings, or the key itself.
#
# BR-43 permits dictation only if it "honor[s] the same privacy/on-device
# guarantees as typing — no audio or transcript leaves the device without
# explicit consent". BR-43 is a Could, but its text is conditional and the
# condition is live: dictation IS offered. The obligation is independently
# carried by two Musts — BR-21 (no collection without explicit, informed,
# opt-in consent) and BR-22 (plain-language visibility into what is collected).
#
# The executable form of the decision below is DictationConsentTest.kt; the
# Activity and the recognizer are covered by the on-device acceptance pass.

Feature: Dictation discloses that it leaves the device
  As a person who chose FeatherKey because typing stays on my device
  I want to be told, before I use dictation, that my voice does not
  So that I can decide rather than discover (BR-21, BR-22, BR-43)

  @BR-21 @BR-22 @BR-43
  Scenario: The first press of the mic key discloses before listening
    Given I have never been shown the dictation notice
    When I press the mic key
    Then the notice is shown
    And no audio is recorded

  @BR-21
  Scenario: Disclosure comes before the permission request
    Given I have never been shown the dictation notice
    And FeatherKey does not have microphone permission
    When I press the mic key
    Then the notice is shown rather than the permission prompt

  @BR-21
  Scenario: Declining starts no recognizer
    Given the dictation notice is shown
    When I choose "Not now"
    Then no speech recognizer is created
    And the notice is shown again the next time I press the mic key

  @BR-43
  Scenario: Accepting is remembered
    Given I have accepted the dictation notice
    When I press the mic key
    Then dictation starts without showing the notice again

  @BR-22
  Scenario: The delegation is discoverable without pressing the key
    Given I am reading FeatherKey's privacy information
    Then it states that dictation sends audio to the device's speech service
    And that this is the only part of the keyboard that is not on-device
