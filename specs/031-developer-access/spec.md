# Feature Specification: Developer access in Settings

**Feature Branch**: `devmode-switch`
**Created**: 2026-12-28
**Status**: Draft
**Input**: The owner: "what would it take to make dev mode toggleable in settings, perhaps together
with a wireless counterpart ("wifi debugging")?"

## Context

GlassineOS/boot's `glassine-devmode` (its specs/017) lets approved computers log in over SSH, by USB
and by Wi-Fi, and lets the person approve a computer on the device. This is its page, and its sign in
the bar. The switches, keys and servers are the tool's; Settings keeps none of it.

## User scenarios

### Scenario 1 – Turn it on (Priority: P1)

**Given** Settings > About > Developer access, **when** the person turns on USB or Wi-Fi and enters an
administrator's password, **then** the page shows the command that connects, and the bar shows a sign.

### Scenario 2 – Add a computer (Priority: P1)

**Given** access is on, **when** the person taps Add a computer and connects from it, **then** the page
shows its fingerprint and address; Allow lets it in, Don't allow refuses it.

### Scenario 3 – Take it back (Priority: P1)

**When** the person turns a switch off or removes a computer, **then** it can't connect any more, and
open connections end.

## Requirements

- **FR-001**: About has a row Developer access where the system has `glassine-devmode`, and a page
  behind it. `glassine-settings developer` opens it.
- **FR-002**: Turning USB or Wi-Fi on, approving a network, keeping Wi-Fi on, waiting for a computer
  and allowing one need an administrator's **password**, from administrators too. Turning off and
  removing need an administrator. Refusing a computer and reading the state need nobody.
- **FR-003**: USB is shown only where the board has it.
- **FR-004**: Wi-Fi is on until the next restart; a switch below it keeps it on. In a network that
  wasn't approved the page says so and offers to allow it. In an open network it says that it can't
  be used there.
- **FR-005**: The device waits for a computer only while the page Add a computer is open. The page
  says how to read the computer's own fingerprint, to compare.
  Its command offers that one key only: with an SSH agent a computer offers all it has, and another
  key than the one compared would show up first.
- **FR-006**: The page says that an approved computer has full control of the device and everything on
  it, and that the device can't be reached while it sleeps.
- **FR-007**: While a server listens (`/run/glassine/devmode`), the bar shows a sign at every width.
  A tap opens the page.

## Acceptance

- `test/admin-auth`: who may do what; only the tool's own words and a well-formed fingerprint pass.
- `test/settings`: the page and its states at every window size and in German; the flow with sample data.
- `test/shell`: the sign comes and goes, and is reachable on a narrow screen. The Settings tests check that
  the shell accepts the page's name. On a device: a tap on the sign opens the page.
