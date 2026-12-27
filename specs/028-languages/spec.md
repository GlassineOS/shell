# Feature Specification: Languages

**Feature Branch**: `german`
**Created**: 2026-12-27
**Status**: Draft
**Input**: The owner: "I need german translations for the entire shell and settings as well as an
ability to change locale globally"

## Context

A device has one language. Everything the shell shows (the bar and its views, Overview, notices, the
sleep pill, Settings, the first-run setup) is in that language where a translation exists, and
apps are told the same language. English is the language of the source text; German is complete.

## User scenarios

### Scenario 1 – Change the language (Priority: P1)

**Given** a running desktop in English,
**When** an administrator picks Deutsch in Settings > Language,
**Then** Settings and the bar are German at once, apps opened afterwards start in German, and after
a restart the whole desktop is German.

### Scenario 2 – Choose it at first start (Priority: P1)

**Given** a device without an account,
**When** the person taps Deutsch on the setup's language step,
**Then** the setup itself continues in German, and the desktop after it is German.

### Scenario 3 – Another country's formats (Priority: P2)

**Given** a device in English,
**When** the person picks Deutsch under Formats,
**Then** apps opened afterwards write dates, numbers, money and paper sizes the German way and
keep English text.

### Scenario 4 – Apps' own translations (Priority: P2)

**Given** a device set to German without the packages that hold apps' translations,
**When** the person opens Language,
**Then** the page says that apps may stay English, and offers to get the translations. The person
decides, because they take space.

## Requirements

- **FR-001**: The language is one setting of the device, kept where the first-run setup writes it.
  Changing it needs an administrator, like the time zone.
- **FR-002**: Settings has a page Language with the languages the setup offers, each by its own name.
  It says of each whether the desktop is translated into it.
- **FR-003**: A change applies at once to Settings and the bar with its views, and to every app
  opened after it. The page says that open apps, and the rest of the desktop, follow when they are
  opened again, and offers to restart the desktop.
- **FR-004**: Formats is a second choice: the language's own (the default) or another language's. It
  applies to apps. The shell's own dates and numbers follow the language.
- **FR-005**: The setup changes to a language as soon as it is chosen.
- **FR-006**: Text without a translation is shown in English. A missing or damaged catalogue never
  stops a program.
- **FR-007**: What people or other programs named (networks, devices, apps, files, accounts,
  packages) is never translated. An app's name and description come from the app, in the device's
  language where it has one.
- **FR-008**: Sentences are translated whole, never assembled from translated pieces, and counts use
  the language's plural.
- **FR-009**: Flatpak apps get the chosen language's files with their next update.
- **FR-010**: German addresses the person in one form throughout, the impersonal one where it is
  natural ("Neu starten") and "du" elsewhere, and uses the same word for the same thing on every page.
- **FR-011**: German text fits: no button, tab or title is cut off at any window size the English
  one fits.
- **FR-012**: Logs, command lines and the answers programs give each other stay English.

## Success criteria

- **SC-001**: With a test language that marks every translated text, no page, sheet, step or view
  shows unmarked text except names (FR-007).
- **SC-002**: The German catalogue has every text of the source, none left over, and the same
  placeholders in each.
- **SC-003**: Every page and state is drawn in German at every tested window size without an error.
- **SC-004**: On a running desktop, a language change is on the bar within 2 seconds.
