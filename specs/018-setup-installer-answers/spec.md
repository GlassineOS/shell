# Feature Specification: The first-run setup starts from the installer's answers

**Feature Branch**: `setup-installer-answers`
**Status**: Draft
**Input**: GlassineOS/installer spec 001 FR-012d (the language and keyboard layout the person
chose in the installer, kept by the installed system as `/etc/glassine/settings-applied`).

## Context

The installer asks for the language and the keyboard layout of the system it installs, and the
installed system starts with them (its console keymap, its language). The first-run setup
still asks for the language, the location and the keyboard, because nothing in `/etc` says
they were confirmed there. It must not make the person pick them again from its own defaults:
it shows the steps with the installer's answers already selected, so one tap confirms them
and a change is just as easy.

## Requirements

- **FR-001**: The setup's own record of what it has asked is `/etc/glassine/setup.conf`, as
  before: with it missing the Location and Keyboard steps are asked, whatever else exists.
  The installer's answers never replace it and never take a step away.
- **FR-002**: When `/etc/glassine/settings-applied` exists (the system's note of the language
  and keyboard layout it started with, lines `language=ID` and `keyboard=ID` as the installer's
  description names them, e.g. `en-us`, `de`), the setup selects them when it opens, in the
  Location step's language list and the Keyboard step's layout list, where the setup offers
  that id (a language id matches the setup's language code regardless of case).
- **FR-003**: An id the setup doesn't offer, a missing key, a file with no values (the system
  records `none` when the installer left nothing) or no file leaves what the setup chose
  without it: the layout the OSK configuration implies, else US, and its default language.
- **FR-004**: What `setup.conf` already holds wins over the installer's answers: a setup that
  has run once (and asks again only what a reset removed) keeps the person's own choices.
- **FR-005**: `glassine-setup --prefill` prints the language, layout and steps the setup would open with, without a window, so that a test of a whole system can see them; `glassine-setup --render OUT.png --step S` (without `--demo`) draws that step from the real system's state.
- **FR-006**: The setup only reads the file. It writes the person's confirmed choices to
  `setup.conf` and the places it always wrote them to, as before.

## Success criteria

- **SC-001**: A test with `settings-applied` naming German and the German layout and no
  `setup.conf` sees the Location and Keyboard steps asked, with German and the German layout
  selected; with `setup.conf` naming another language and layout, those; with `none` or unknown
  ids, the setup's defaults.
- **SC-002**: The installer drive's test installs with German and the German layout and
  sees, on the installed system's first start, the setup's Keyboard step with the German
  layout selected.
