# Feature Specification: an app opens in one repaint

**Feature Branch**: `first-picture`

**Created**: 2026-12-28

**Status**: Accepted by the maintainer as a goal on 2026-12-28 ("what should be 1 repaint"); the
rules below are the agent's.

## Why

A Wayland window learns its size and scale only once it has shown something. So every app drew
itself first at a size it guessed, then again at the size of its tile. On the Tolino Vision 3 HD
that was measured for Settings: a picture of 702 x 884 after 0.8 s, then the tile's 504 x 629
after another 1.1 s. The launch placeholder guessed too (300 x 300, on black). When an app opens
on a screen of its own, its window appeared beside the current app first, so that one was drawn
at half its width and back. Every step is a repaint of an e-ink panel, and may leave a ghost.

## User Scenarios & Testing

### User Story 1 - An app opens (Priority: P1)

The person taps an app. The placeholder fills the app's place at once. Then the app stands there,
complete. Nothing in between.

**Acceptance Scenarios**:

1. **Given** Home on an empty screen, **When** an app is tapped, **Then** the placeholder's first
   picture has the size and scale of its place, and so has the app's first picture.
2. **Given** an app on the current screen, **When** another opens on a screen of its own, **Then**
   the first app is never drawn at another size.
3. **Given** an app that takes longer than the placeholder waits, **When** it opens at last,
   **Then** it still gets the size of its place before it draws.
4. **Given** an app that shows a small start window or a dialog first, **When** that opens,
   **Then** it keeps its own size and the placeholder stays for the app's main window.

### Edge Cases

- An app that ignores the size it is told: shown as before, drawn again at its tile's size.
- An app opened beside others on the current screen: the others are resized, once.
- A compositor without these rules (an older package): apps open as before.

## Requirements

- **FR-001**: A tiled window is told the size of its place, the output's scale and that it is
  tiled before it draws for the first time.
- **FR-002**: The place of a starting app is its launch placeholder's: the placeholder's process
  is an ancestor of the app's, or the app's id is one the placeholder names.
- **FR-003**: The app takes its placeholder's place in one step with its first picture: same
  position, same size, same screen. No other window is configured for it.
- **FR-004**: A window for a screen of its own opens there. The other screens' windows are not
  configured for it.
- **FR-005**: Windows that float (a dialog, a fixed size, a rule of the session) are told no size.
- **FR-006**: A screen's plain background colour is drawn by the compositor itself. No area of a
  screen is black because a program is missing or not yet running.

## Success Criteria

- **SC-001**: From the tap to the finished app the screen changes twice: the placeholder, the app.
- **SC-002**: An app that follows what it is told draws its first screen once.
