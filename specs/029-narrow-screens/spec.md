# Feature Specification: Narrow screens

**Feature Branch**: `narrow-bar`
**Status**: Draft
**Input**: On a small, narrow screen the top bar had no room for the close button, and the controls in
Overview lay on top of each other, so an app could not be moved to another screen.

## Context

The bar and Overview (spec 001) were laid out for a screen about 700 logical px wide. A small reader
has about 400. What changes is decided by the room there is, measured, never by the device. Where
everything fits, nothing changes.

## User scenarios

### Scenario 1 – Close an app (Priority: P1)

**Given** a narrow screen and an app with the focus, **When** I look at the bar, **Then** its close
button is there, and a tap on it closes the app.

### Scenario 2 – Move an app to another screen (Priority: P1)

**Given** a narrow screen with three screens, **When** I open Overview, tap an app, page to another
screen and tap an arrow, **Then** the app is there.

### Scenario 3 – Manage screens (Priority: P1)

**Given** a narrow screen, **When** I open Overview, **Then** I see one screen a page and can open
it, move it earlier or later, or close it, and no control lies on another.

### Scenario 4 – Many minimized apps (Priority: P2)

**Given** more minimized apps than fit under a preview, **When** I page to the end of Overview,
**Then** I see them all and a tap brings one back.

## Requirements

**Top bar**

- **FR-001**: The focused app's close button (spec 001 FR-005) is in the bar at every width.
- **FR-002**: Where the bar is too narrow for the close button and a few letters of the title, it
  gives up, one after the other and only as far as needed: the battery's percentage (its symbol
  stays); the wide spacing; the app symbols on the screen button (as many as then fit again stay);
  the refresh button (quick settings have Refresh).
- **FR-003**: The title is cut short or left out before the close button. Only for the close button
  does the bar also give up, in this order: the step count of a running system change (its symbol
  stays), the Wi-Fi symbol, the battery symbol.
- **FR-004**: Home, the screen button, the clock with the notification counter, the keyboard button
  and quick settings are always there. Every button stays at least the minimum touch size
  (spec 012 FR-022).
- **FR-005**: The bar keeps room for the close button also while no app has the focus, so that it
  does not rearrange when the focus comes and goes.

**Overview**

- **FR-006**: Where four previews a page leave no room for their controls (two app symbols above
  each other, three controls side by side), Overview shows one screen a page, with the pager and the
  sideways swipe of spec 001 FR-010. The pager works while an app is being moved.
- **FR-007**: There, the moving app's own actions (close, immersive, new screen) are a row under the
  preview, on every page, instead of the half-circle of spec 001 FR-016.
- **FR-008**: There, minimized apps stay under the preview while they fit in one row; more get pages
  of their own after the screens.
- **FR-009**: No two touch targets of the bar or of Overview overlap, and all are on the screen.
- **FR-010**: There, texts are shorter, and the line beside the title is left out where it would be
  cut off.

## Success criteria

- **SC-001**: At 1072 × 1448 pixels and 300 dpi, everything in the scenarios works by touch.
- **SC-002**: At the sizes used before, the bar and Overview look as they did.
