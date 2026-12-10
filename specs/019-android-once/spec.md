# Feature Specification: Restart into the other system, once

**Feature Branch**: `android-once`
**Status**: Draft
**Input**: A device that keeps another system beside GlassineOS (the Note Air's stock
Android on slot A): the Power popup's "Restart into" target for it, and what it may write.

## Context

The Power popup's "Restart into" row offers the machine's other system. A restart into it
is a one-time start: GlassineOS/boot's loader answers its parent bootloader
`boot=other:<name>` once (boot `docs/handback.md`, "The other system"), and the next start
is the ordinary one again. The target must never be a permanent switch of the machine's
default system: that leaves the GlassineOS loader (and so the start menu, the recovery
hand-over and every way back) unreachable until the person finds another way.

## Requirements

- **FR-001**: The target's second line says it is one time: "This once — the next restart
  returns here". A line that does not fit the card takes two lines.
- **FR-002**: The root helper's `android` verb restarts into the other system once:
  where the loader takes the one-time request (`glassine-loader-mark can-request
  other:android`) it shows the shutdown screen for the other system and runs
  `glassine-reboot-clean other:android`; else, where the loader takes the start menu
  request (`can-request menu`), it restarts into the start menu, where the person picks the
  other system; else it refuses with exit 3. It writes no boot slot and no partition table,
  on any path.
- **FR-003**: A refused `android` shows no shutdown screen and restarts nothing.
- **FR-004**: The permanent switch (the other system active and marked successful in the
  boot slots, `glassine-slot set-active`) is the separate verb `android-default`. It is not
  in the Power popup, and it refuses unless its second word is `confirmed`: a settings page
  that offers it names the way back (the start menu is gone once the switch is made; only
  the other system's own tools, or a restore of the boot slots, undo it) and asks first.

## Success criteria

- **SC-001**: The root helper's host test covers `android` with the one-time request, with
  only the start menu, with neither (exit 3, nothing written, no screen), and
  `android-default` with and without `confirmed`, with a failing slot write, and with no
  second system; none of the `android` paths runs the slot tool.
