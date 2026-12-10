# Feature Specification: Flatpak updates policy

**Feature Branch**: `flatpak-updates`
**Status**: Draft
**Input**: GlassineOS/hub#25: system-wide Flatpak apps update on their own; a person can
turn that off or make it a notice.

## Context

An hourly job (the images stage `glassine-common`, `glassine-flatpak-update`) updates the
system-wide Flatpak apps when the last good run is 20 hours old or more, while online. App
stores do not download updates themselves: the job is the only automatic install. This
feature gives the person a choice, kept in one file the job reads.

## Requirements

- **FR-001**: Apps shows a "Flatpak updates" row with three choices: Automatic (the
  default), Notify only, Off, each with a line saying what it does.
- **FR-002**: The choice is one word (`automatic`, `notify`, `off`) in
  `/etc/glassine/flatpak-updates`. No file, an empty file or an unknown word means
  Automatic.
- **FR-003**: Settings writes it through `glassine-settings-root flatpak-updates WORD`: an
  administrator's tier (exit 77 for anyone else, the password page asks), the file replaced
  atomically, any other word refused with exit 2.
- **FR-004**: The file is on the migrate list, so an update, a rollback's next deployment
  and the reset that keeps settings carry it.
- **FR-005**: Under Notify only the job installs and removes nothing; it lists the apps
  with an update, one id per line, in `/var/lib/glassine/flatpak-updates-pending`. The Apps
  row's line shows how many wait. Under Off the job does nothing and removes that list;
  under Automatic a good run removes it.
- **FR-006**: A change takes effect at the job's next hourly run; the minimum interval, the
  network check and the pins on runtime extensions are unchanged.

## Success criteria

- **SC-001**: The root helper's host test covers the tier (refused for a kid, accepted for an
  administrator), the three words and a refused word.
- **SC-002**: The job's host test covers each word, no file, an unknown word, the interval,
  no network and a failed update.
