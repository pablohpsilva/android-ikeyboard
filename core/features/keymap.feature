# BDD specification — long-press accent alternates.
#
# Gherkin scenarios are tagged to the Business Requirement they verify (ARCH §8).
# The executable form of these scenarios lives in crates/keymap/src/lib.rs and
# crates/featherkey-core/src/ffi/tests.rs (keymap_parity_tests); as the cucumber
# harness is wired up (SEDD §12), these steps bind directly to those.

Feature: Long-press key alternates
  As a person typing on FeatherKey
  I want holding a key to offer the variants my language actually uses —
  accented letters, and the currency, dash and quote forms
  So that a straight-down slide lands on the character I meant (BR-72, BR-18)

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

  # --- Symbol keys (D4). Same lookup, same ordering rule: a symbol is a base
  # key like any other, so `alternates_for` answers for it without a second
  # table or a second FFI method.

  @BR-72
  Scenario: Holding the currency key offers the other currencies
    Given no active languages have been set
    When I hold "$"
    Then "€" is offered
    And "£" is offered

  @BR-18
  Scenario: The active language orders the currencies
    Given Portuguese is the active language
    When I hold "$"
    Then "R$" is offered first

  @BR-18
  Scenario: A euro-area language leads the currencies with the euro
    Given German is the active language
    When I hold "$"
    Then "€" is offered first

  @BR-72
  Scenario: Bitcoin is reachable but never leads
    Given no active languages have been set
    When I hold "$"
    Then the Bitcoin sign is offered last
    And no active language ever offers it first

  @BR-72
  Scenario: Holding the hyphen offers the dashes
    Given no active languages have been set
    When I hold "-"
    Then the offered variants are "–", "—", "•"

  @BR-72
  Scenario: Holding a quote offers the typographic quotes
    Given no active languages have been set
    When I hold a double quote
    Then the offered variants are the curly quotes and the guillemets

  @BR-72
  Scenario: A symbol with no variants offers nothing
    Given no active languages have been set
    When I hold "@"
    Then no variants are offered
