# Feature Specification: Screens and windows

**Feature Branch**: `shell-home`
**Created**: 2026-11-06
**Status**: Draft
**Input**: The "Glassine OS Shell" design canvas, Shell page (boards `shell.*`), and the shell spec's "Screens and windows" section.

## Context

A screen holds one to four windows. Until now the top bar opened a screen menu with per-window actions,
Overview had a separate button, and the four windows of a 2 × 2 screen shared one inner line. The design
moves every app and screen action into Overview, opened from the bar's screen button, and keeps the layout
on the dividers, each with its own position. Home becomes its own app (`GlassineOS/home` spec 001); this spec covers how the
shell shows and hides it and what happens to a screen with no apps.

## User scenarios

### Scenario 1 – See which screen I am on (Priority: P1)

**Given** three screens, the second with Notes and Files side by side,
**When** I look at the top bar,
**Then** next to the Home button it shows "2/3" in a small screen frame followed by the Notes and Files icons in
reading order, and that does not change when I tap from Notes into Files; the title beside it does.

### Scenario 2 – Manage screens in Overview (Priority: P1)

**Given** four screens,
**When** I tap the screen button,
**Then** Overview opens with every screen as a preview (four per page), the current one double-framed, app
icons in four slots around each preview, and under each preview buttons to move it earlier, close it with
its apps, or move it later. Tapping a preview goes to that screen.

### Scenario 3 – Move an app (Priority: P1)

**Given** Overview is open,
**When** I tap an app's icon,
**Then** switching screens pauses, previews fade, every app's icon appears inside its screen, arrows beside
apps offer the sides the moving app can take, and Close app, Immersive (or Leave immersive) and New
screen sit in a half-circle around the moving app's icon, pointing out of the screen.
Tapping an arrow places the app; tapping another app's icon picks that app; tapping the moving app's icon,
the header's undo button or Escape cancels.

### Scenario 4 – Arrange windows on the dividers (Priority: P1)

**Given** a screen with three or four windows,
**When** I tap any divider,
**Then** every divider shows its Swap button at its middle; on a 2 × 2 screen a round crossing toggle sits
where the separate lines would meet. The buttons stay until I tap a divider again, tap elsewhere or press
Escape, so several swaps take one tap each.

### Scenario 5 – Resize each line on its own (Priority: P2)

**Given** a 2 × 2 screen,
**When** I drag the inner line of the top half,
**Then** only an outline moves while I drag, it snaps to ⅓, ½, ⅔ and to the bottom half's line, and the
windows redraw once when I let go; the bottom half's line stays where it was.

### Scenario 6 – A screen with no apps (Priority: P1)

**Given** I am on screen 2 of 7 and it has one app,
**When** I close that app,
**Then** the screen stays, empty, with Home over it; the bar reads "2/7" with no app icons; tapping an app on
Home fills this screen. Leaving Home any other way removes the empty screen. When it is the only screen,
Home stays until an app opens.

**Given** the session starts and its only screen has no apps,
**Then** Home is over it, as over any empty screen: the bar reads "1/1", Escape and the Home button do nothing,
and the first app opened fills the screen.

### Scenario 7 – Go Home and back (Priority: P1)

**When** I tap the bar's Home button (leftmost) or swipe four fingers up,
**Then** Home appears over the whole current screen with the bar above it; tapping Home again, Escape
or opening an app hides it. Over a screen with no apps Home is shown without asking (FR-040).

## Requirements

**Top bar**
- **FR-001**: The bar's leftmost button shows and hides Home; it looks pressed while Home is shown.
- **FR-002**: Right after the Home button, on the left, is the screen button: the screen's number and the screen
  count ("2/4") inside a small screen frame with a thick top edge, then the icons of its apps in reading order;
  it is as wide as what it shows. No layout glyph. It names the screen and does not change with focus.
- **FR-003**: The screen button opens Overview and looks pressed while Overview is open. There is no separate
  Overview button and no screen menu.
- **FR-004**: While a screen is empty under Home, the screen button shows its number and count with no icons.
- **FR-005**: Between the screen button and the clock: the focused window's title (its app's name when the
  window has none), cut short with an ellipsis where it does not fit, then a close button (×) that closes that
  window. Neither shows while Home is shown, while Overview is open, or while no window on the current screen
  has focus; the title alone is left out when the space is too narrow for a few characters. A title that keeps
  changing repaints the bar at most once a second.

**Overview**
- **FR-010**: Screens show as previews, four per page (two by two), paged in the header ("‹ 1/2 ›") and by
  horizontal swipe. The current screen has a heavy double frame. Tapping a preview goes to that screen.
- **FR-011**: Around each preview are four icon slots, two per side, one per quarter (top-left, bottom-left on
  the left; top-right, bottom-right on the right). A window's icon (48 px) sits in the first quarter it covers
  in reading order, so an app alone on its screen sits top left.
- **FR-012**: An immersive app's icon has a heavy ring, its preview shows only that app, and the screen's title
  reads "<App> immersive · <others> hidden".
- **FR-013**: Under each preview: move earlier, close screen (with all its apps; unavailable for the last
  screen), move later; the arrows are faint at the ends. Moving a screen keeps the page on it. Hidden while an
  app is moving.
- **FR-014**: Tapping an app's icon starts a move: previews fade, slot icons empty, each app's icon appears
  inside its screen at its window's centre, the moving one highlighted.
- **FR-015**: The arrows offered beside an app follow the spec's table: a target screen with 1 app offers all
  four sides (the side sets the split); 2 apps, the two sides that split each app's half; 3 apps, only the
  sides that split the whole half; 4 apps none (the screen dims, its title says no room). On the moving app's
  own screen the same rules apply to the screen without the moving app, and arrows that would change nothing
  are left out; an app alone on its screen gets none.
- **FR-016**: The moving app's actions (Close app; Immersive or Leave immersive; New screen, only when its screen
  has more than one window) form a half-circle around its icon that points out of the screen:
  for a window narrower than the screen, Close on the side facing the nearest edge with Immersive above and
  New screen below; for a full-width half, Close toward the top or bottom edge with Immersive left and New
  screen right. A spot within 46 px of another icon, arrow or action, or leaving the preview by more than 8 px,
  moves to the first free spot around the icon. Action buttons are solid and 44 px; arrows are dashed.
- **FR-017**: Tapping another app's icon picks that app instead; tapping the moving app's own icon, the header's
  × (shown as ↶ while moving) or Escape cancels.
- **FR-018**: The screen an app leaves closes its gap: a split half that loses a window becomes whole again, and
  a screen left empty is removed (except FR-040).
- **FR-019**: Immersive shows the app over the whole panel, the bar included, whether it is alone on its screen or
  not; the screen's other windows stay tiled underneath, hidden. Leave immersive brings the bar and the other
  windows back. An app that asks for full screen itself (its own full-screen control) is immersive the same way, and
  leaves it the same way. There is no full screen that keeps the bar. New screen puts the app on a new screen right
  after its own.

**Dividers**
- **FR-020**: Every split has its own divider (a 20 px bar with a grip): the main divider between the halves and
  an inner divider inside each split half. Three windows have one inner divider, four have two; the two inner
  dividers of a 2 × 2 screen line up only when their positions are equal.
- **FR-021**: Each divider has its own position: r for the main line, ri[0] and ri[1] for the inner lines. Each
  drags on its own; only an outline moves while dragging; windows redraw once on release. A line snaps to ⅓,
  ½ and ⅔; an inner line also snaps to the other inner line.
- **FR-022**: Tapping any divider shows every divider's buttons at once, each at the middle of its divider; the
  main divider's button sits a quarter along when inner dividers meet it. Swap is on every divider: on the main
  divider it exchanges the halves (with three windows, the whole window and the pair change places), on an
  inner divider the two windows of that half. Direction sits next to Swap only on a two-window screen; its glyph
  shows the arrangement it switches to.
- **FR-023**: On a 2 × 2 screen one line runs straight through the crossing and the other axis is two separate
  lines. In divider mode a 44 px round crossing toggle sits on the through-line where the separate lines would
  meet; tapping it makes the other axis run through: the two separate lines meet at their average, the old
  through-line splits at its own position, and every window keeps its quarter. Three-window screens have no
  toggle. Swap on the through-line sits a quarter of the way along, away from the toggle.
- **FR-024**: The buttons stay until a divider is tapped again, something else is tapped or Escape is pressed.

**Home and empty screens**
- **FR-029**: The home app is a setting of the session: Home by default, any app may take its place. Everything below
  that says Home means the home app.
- **FR-030**: Home is shown over the whole current screen, under the bar, when the Home button is tapped, the Home gesture
  runs (four fingers up), or the current screen has no apps (the session starts on an empty screen, or its last
  app closes). The bar stays above it. Home covers the work area as it is: when that changes (the screen turns, the on-screen
  keyboard comes or goes), it follows. Home shown while an app on the screen is immersive ends that first (FR-019).
- **FR-031**: Home hides when an app opens, when the Home button is tapped again, or on Escape.
- **FR-040**: Whenever the current screen has no apps (the session starts on an empty screen, its last app closes,
  or the view lands on an empty screen), that screen stays, empty, under Home. Opening an app from Home fills it.
  Leaving Home any other way removes it. When it is the only screen, Home stays until an app opens (Escape and
  the Home button do nothing then).
- **FR-041**: Previous screen and Next screen are the gestures' names for switching screens.

**Gestures and immersive apps**
- **FR-060**: Edge swipes: a finger that lands within 24 px (logical) of one of the panel's four edges and moves
  straight inward by the swipe distance runs that edge's action. Each edge (top, bottom, left, right; as the
  screen is turned) has its own action in the gesture setting, from the same list as the finger swipes. An edge
  set to Nothing leaves its touches to the apps as they are; on an edge with an action, the app under the finger
  gets the touch at once and a cancel when the swipe is recognised. Defaults: top = Show bar, the others Nothing.
- **FR-061**: Show bar: while an app on the current screen is immersive, the bar comes up above it, without ending
  immersive. It goes again 5 s after the last touch on the bar; a popup opened from it keeps it up until the popup
  closes. With no immersive app the action does nothing.
- **FR-062**: An immersive app can always be left without the bar: the finger swipes and edge swipes keep working
  over it (Leave immersive, Minimize, Home, Overview, Show bar). When the gesture setting sets none of the swipes
  or edges to one of these, the top edge works as Show bar all the same.
- **FR-064**: Over an immersive app the on-screen keyboard, the bar's popups and the app's own dialogs (FR-055)
  still show, above it; a tap outside a popup closes it as on any screen.
- **FR-065**: Overview previews an immersive app's screen from its content, as any other screen (FR-010).
- **FR-063**: Each app has a preferred mode, a setting on its page in Settings > Apps: Tiled (the default) or
  Immersive. An app set to Immersive opens its windows immersive (not its dialogs, FR-055). Changing the setting
  changes how its next windows open, not the open ones.

**Launching apps**
- **FR-045**: Home and the other apps open an app through the shell with the app's desktop id, where it goes (`new`:
  a screen of its own right after the current one, or the empty screen under Home; `here`: beside the apps on the
  current screen) and at most one argument: an absolute path of a regular file that exists, opened with the app, or, for the
  Settings app, the name of a Settings page to open (a tab, a sub-page, a tab's section such as `power#2`, or `app:` and
  an app's desktop id for that app's page; Settings opens its Apps list for an app it does not list). The argument always
  reaches Settings: its desktop entry's command line takes it as the URL field code.
- **FR-046**: The shell hands a file to the app the way the app's desktop entry asks for files (its single-file,
  file-list or URL field codes); an entry without one gets the file as its last argument. The command line is never
  given to a shell, so no character in a file name has a meaning beyond the name. Apps installed as Flatpaks go the
  same way, through their own desktop entry. The program is always the entry's own: an entry whose command line
  has no program word before the field code is refused when it is given a file (FR-047), never run with the file as
  the command.
- **FR-047**: A launch with an argument that is not an absolute path of an existing regular file (or, for Settings, not
  the name of a page Settings opens on, `app:` with an id of other characters than letters, digits and `. _ + -`, or longer than 200 included), or with more than one argument, starts nothing, changes nothing about
  where the next window goes, and is
  logged with the reason.
- **FR-048**: Where the window goes is settled before the app starts, so its launch placeholder already sits there.
- **FR-049**: An app whose desktop entry says it runs once (D-Bus activatable, or a single main window) and that already
  has a window is not given a new place: the shell asks for no new screen, shows no placeholder and goes to that
  window's screen with the window focused, for `new` and `here` alike. Without an argument it starts nothing: there is
  one copy, whether or not the app itself can hand a second start over. With an argument it starts the launch all the
  same, so the running app gets it (e.g. the Settings page); an app that takes files and says it runs once has to hand
  them over. While such an app is starting and has no window yet, a launch without an argument starts nothing either.
  The same holds for any app opened from the app drawer or by a tap on its notification. Other apps open a further
  window as in FR-045.

**Dialogs**
- **FR-055**: An app's dialogs (its floating windows; they belong to the app by its process, whatever their app id) are
  always on the screen of one of its windows. When a window moves to another screen (opened onto an immersive app's screen or
  onto a new screen, New screen, Overview's arrows), the app's dialogs on the screen it leaves go
  with it. A dialog on a screen with none of its app's windows (it opened after its window moved away) goes to the
  screen of the window that moved last, else the focused one, else the newest. The view does not change for a dialog.
- **FR-056**: A dialog that opens partly outside the work area (under the bar or the on-screen keyboard) is placed in
  the middle of the work area, made no larger than it. Only when it opens: a dialog moved afterwards stays where it is
  put. Home and an immersive app are not dialogs.

**General**
- **FR-050**: Every control here is reachable with Tab and pressed with Enter or Space; Escape closes the top
  panel or cancels the move; focus ring 2 px with a 2 px offset.
- **FR-051**: No animation; nothing redraws more than once a second; dragging shows only an outline.
- **FR-052**: Copy says "screen", never workspace; every state is told apart by shape, weight, outline or a word.
- **FR-053**: Works in the four voices (White, Editorial, Stationery, Scrapbook), in portrait and landscape.

## Contracts

| Contract | Owned / consumed | Version | Spec location |
|---|---|---|---|
| Window-model commands (the shell to the window model: place, swap, swap within a half, crossing, direction, immersive, new screen, move and close screens) | owned | 3 | this repository, README "Runtime interfaces" |
| Divider list (the window model to the shell: each divider's place, kind main/inner and half) | owned | 2 | this repository, README "Runtime interfaces" |
| The home-app rule (which app, show, hide, fill the empty screen) | owned | 1 | this spec; consumed by `GlassineOS/home` |
| Launching apps (desktop id, where, an optional file or Settings page, apps that run once: FR-045 to FR-049) | owned | 2 | this spec and README "Runtime interfaces"; consumed by `GlassineOS/home` |

## Device scope and risk

Device-neutral. No device risk: nothing flashes or touches boot, recovery or user data.

## Acceptance

- Host: the window-model tests (headless sway) cover every command above with 1–4 windows, both directions,
  the own-screen move, the crossing toggle, per-line positions and screen reorder/close.
- Host: an app with one process maps a window and a dialog with another app id; the window goes to another screen
  (a new screen for a new window, New screen, the arrows) with the dialog opened before or after it moves: the
  dialog is on the window's screen; a dialog opened taller than the work area under a top bar is inside it, one that
  fits is left where it opened, one moved under the bar stays there.
- Host: Home follows the work area when the on-screen keyboard (wvkbd) comes and goes.
- Host: the home app is started again after any exit while the session runs, and not once sway or the Wayland display
  is gone.
- Host: the shell and the window model together on headless sway: divider mode from the window model's own divider
  list, swaps reaching the window model, Home shown and hidden from the bar, the empty screen, a launch landing on a new
  screen and its argument reaching the app.
- Host: renders of the bar, Overview (browse and move, portrait and landscape) and divider mode in every voice.
- Host: an edge swipe on each edge runs its action and cancels the app's touch; an edge set to Nothing reaches the app
  untouched; Show bar raises the bar over an immersive app and it goes again 5 s later; Home over an immersive app
  ends immersive; an app set to Immersive opens immersive.
- Hardware (supervised): taps on the screen button, Overview, a move, divider mode and a drag on the device.

## Out of scope

- Home's own content (`GlassineOS/home` spec 001).
- Settings and Packages (already built).

## Success criteria

- **SC-001**: Every action in the spec's action table (open on a new screen / this screen, go to screen, move,
  immersive, close app, close screen, reorder, swap, direction) takes at most two taps from a screen.
- **SC-002**: A move, swap, crossing flip or line drag causes exactly one panel update of the screen when it
  takes effect.
- **SC-003**: Opening Overview or divider mode updates only the panel area it covers.
