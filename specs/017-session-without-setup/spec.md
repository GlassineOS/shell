# Feature Specification: The session without the first-run setup

**Feature Branch**: `session-without-setup`
**Status**: Draft
**Input**: GlassineOS/images spec 004 (the installer drive's live session): the real desktop
for a temporary account, with no first-run setup, started on a request of the system rather
than by an account or setup record the system has.

## Context

The session asks the first-run setup for what a system is missing: an account, the look, the
language, location and keyboard, a network, software. A live session has none of that and
must not ask: its account is made for the session and gone with it, its language and
keyboard layout were chosen before the desktop started, and it writes nothing that outlives
it. The system that starts the session says so, in a way that can't outlive that start.

## Requirements

- **FR-001**: The system can ask the session to run without the first-run setup by a marker
  that exists only for the running system (a file under `/run`, `/run/glassine/no-setup`). While
  the marker exists the session never starts the setup, whatever the setup would ask for, and
  starts the desktop for the existing account straight away. Without the marker the session
  is as it was.
- **FR-002**: The desktop user is the first account the system has (as before); a system
  that asks for no setup but has no account gets none made by the session: the session says
  so in its log and runs as the default name it already falls back to.
- **FR-003**: With the marker, the session's health check judges the desktop by the
  compositor, the window model and the shell, as it does once the setup is done.
- **FR-004**: The session reads the keyboard layout of the hardware keyboards from the
  account's own configuration, so a system that wants a layout for the account writes it
  there before the session starts (no new interface).
- **FR-005**: The marker is a runtime interface: README's "Runtime interfaces" names it,
  and nothing in the shell creates it.

## Success criteria

- **SC-001**: A test starts the session with the marker and an account and sees the desktop
  without the setup; without the marker and with the setup account it sees the setup,
  as before.
