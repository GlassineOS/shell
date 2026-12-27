# Feature Specification: Settings and the first-run setup as native programs

**Feature Branch**: `rust-settings`
**Created**: 2026-12-26
**Status**: Implemented
**Input**: The owner approved "an atomic switch across all device targets": Settings and the
first-run setup become Rust programs without GTK and Python, and every device changes in the same
release.

## Context

Settings and the setup draw everything themselves; the toolkit gives them a window, input, the
input method, the clipboard, a file dialog and a main loop. For that a device carries Python and
GTK. On a reader with 512 MB of memory and 4 GB of storage the installed size matters: on Alpine
3.24 armv7, sway with the drawing libraries and NetworkManager is about 52 MiB, with Python and
the toolkit version in use today about 362 MiB (simulated installs, 2026-12-26). The memory the
programs use has not been measured.

The C programs of this repository (the shell, the window model) have neither GTK nor Python and
stay as they are.

## User scenarios

### Scenario 1 – Nothing looks or works differently (Priority: P1)

**Given** a device that had the earlier Settings,
**When** it is updated and the person opens any page, in any theme, size, display and language,
**Then** the page looks the same, every control does the same, and every choice made before is
still there.

### Scenario 2 – A small device has room (Priority: P1)

**Given** a reader with 512 MB of memory and no usable GPU,
**When** its system is installed,
**Then** Settings and the setup work by touch on it, and neither Python nor GTK is installed for
them.

### Scenario 3 – Every device changes at once (Priority: P1)

**Given** the tablet, the PC and the reader,
**When** the release with the new programs is published,
**Then** each of them gets the new programs in that release, and no release has both versions.

### Scenario 4 – Going back (Priority: P1)

**Given** a device updated to the new programs,
**When** the person goes back to the system from before the update,
**Then** the earlier Settings opens with all choices, those made in the new one included.

### Scenario 5 – Only what the device has (Priority: P2)

**Given** a device without Bluetooth, sound or a pen,
**When** Settings opens,
**Then** it shows no page or section for them, and their software need not be installed.

## Requirements

### The same as before

- **FR-001**: The program names, their pages, arguments and printed answers that other programs
  use stay: `glassine-settings [PAGE]`, `app:ID` and the page aliases; `glassine-setup`,
  `--needs` and `--prefill`; the application id `org.glassine.Settings`.
- **FR-002**: Every file the two programs read or write keeps its path and format, and every
  root helper and bus call keeps its form.
- **FR-003**: Specs 011, 012, 014, 015, 016, 018, 020, 021, 022, 023 and 024 apply unchanged.
  Where one names the toolkit, its behaviour applies and not the toolkit.
- **FR-004**: The renders without a window (`--render`, `--demo`) stay, with the same options, and
  give the same pictures as the last Python version. A deliberate difference is listed in the
  pull request that makes it, with both pictures.
- **FR-005**: Drawn text fields work with the session's input method as in spec 024 (purpose and
  hints, surrounding text, preedit; a password gives out nothing) and with the on-screen keyboard.
- **FR-006**: The whole program works by keyboard as before.
- **FR-007**: A file to import can still be chosen where the device has a system file dialog
  (elsewhere: open question 4).

### The programs

- **FR-008**: The two programs are Rust, draw through GlassineOS/ui's Rust binding (ui spec 007)
  and use neither GTK nor Python, in their own process or in one they start for their own work.
- **FR-009**: They work without a GPU, with touch as the only input, on a 1072 x 1448 portrait
  display (6 inch, 300 dpi), with 512 MB of memory and one slow processor core (Cortex-A9), and
  are built for aarch64, x86_64 and armv7.
- **FR-010**: What a Rust program needs for its window (surface, scales, input, text input,
  clipboard, buffers) is one library, used by these two programs and usable by the assistant app.
- **FR-011**: A page or section for hardware or a service that is not there is not shown. That is
  found out on the device; no device name is in shared code.
- **FR-012**: The software behind such pages is optional for the package, so an image can leave it
  out. The session starts without it: nothing it would start is retried without end or reported
  as a failure.
- **FR-013**: The Python helpers that every device needs (the password check, applying the setup,
  the network's password agent, the update notice) are ported in the same switch. The others may
  stay Python and are then optional.

### The switch

- **FR-014**: The new programs are on a branch, and in no published package, until every page, the
  setup and the helpers of FR-013 are done.
- **FR-015**: The switch is one release for all device targets; it removes the Python Settings and
  setup in the same change. No other program loses what it reads or sets through them. The
  assistant's settings tools are not part of the system at the switch; they are built on these
  programs' code.
- **FR-016**: Before it, the owner has used the new programs on the tablet and agreed.
- **FR-017**: While the port is under way, corrections go into the Python version and are carried
  over; the list of what is still to carry over is empty at the switch.
- **FR-018**: The existing tests keep their checks. Those that call the Python code directly
  (17 of `test/settings`, `test/setup/flow.py`) are rewritten to check the programs from outside
  or as tests of the Rust code; a check that is dropped is named with its reason.

### The trial

- **FR-019**: First only the window library and the Wi-Fi pages are built, with demo data and
  with a device's real networks. The owner sees the result before any other page is started.
- **FR-020**: The trial reports, for the Python version and the new one, measured the same way:
  memory in use with the page open, time from start to the first picture, installed size, and
  every pixel difference of the Wi-Fi pages in all themes at factors 1, 1.6 and 2 and at the factor of the 300 dpi reader
  display (FR-009).

## Edge cases

- A page not ported yet is asked for during the trial: the program says so and exits non-zero.
- The display's scale changes, or the display goes, while a text field is open: as before.
- The session has no input method: hardware keys type into the drawn fields.
- The accounts service lets only Settings change accounts, by the program's file: it accepts a
  compiled `/usr/bin/glassine-settings` already (GlassineOS/pim spec 001 FR-020).

## Success criteria

- **SC-001**: The trial's Wi-Fi pages have no pixel difference, or only ones the owner accepted.
- **SC-002**: With a page open the new Settings uses at most half of the Python version's memory.
- **SC-003**: The first picture comes no later than the Python version's, on the tablet and the reader.
- **SC-004**: The reader's image has no GTK and no Python that this repository asks for.
- **SC-005**: At the switch, every check of today's Settings and setup tests passes against the
  new programs or is named as dropped.

### Dropped checks

- That a status change redraws one row only: the window library sends the display only what
  differs between two pictures (tested there).
- That each text style is drawn at its size, and that the greys and the colours are the theme's:
  GlassineOS/ui's tests. Before the switch every page was compared with the Python one's picture.
- That GTK's own scaling of text (`GDK_DPI_SCALE`) is kept out, and that the points GTK merges
  between two frames are kept: there is no GTK.
- That the password check works without `crypt` in Python's library: there is no Python.

If SC-001 or SC-002 is not met by the trial, the owner decides whether the port goes on.

## Contracts

| Contract | Owned / consumed | Spec location |
|---|---|---|
| Command lines, files and bus names of Settings and the setup | owned, unchanged | README "Runtime interfaces" |
| Rust drawing API | consumed (GlassineOS/ui) | ui spec 007 |
| Who may change accounts | consumed (GlassineOS/pim) | pim spec 001 |
| The reader's image and its parts | consumer (GlassineOS/images) | images spec 006 (in work) |

## Out of scope

- A new look, new pages or new settings.
- The shell and the window model; other Python programs of the organization.
- Another network service instead of NetworkManager.

## Open questions

1. **New features in Settings during the port**: they wait for the switch (proposed), or are built
   twice. Corrections always go in (FR-017).
2. **Where the window library lives**: GlassineOS/ui beside the drawing (proposed), or a
   repository of its own.
3. **The Python and Rust drawing are two implementations** (the binding draws through the C
   library). Whether they agree to the pixel is not known; the trial answers it (FR-020).
4. **The file dialog** on a device without one: no import there (proposed; the reader has no known
   need for it), or a small list of the home folder's files drawn by Settings.
5. Decision 0015 brought Rust in for the installer. A decision record for its use in desktop
   programs goes with this spec.
