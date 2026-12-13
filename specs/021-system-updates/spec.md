# Feature Specification: System updates in Settings

**Feature Branch**: `system-updates-ui`
**Status**: Draft
**Input**: GlassineOS/boot spec 014 (System updates on the device), FR-020 to FR-022: the
setting, the restart offer and the Settings page. The device side (`glassine-deploy update`,
the periodic job, `/run/glassine/update-check`) is boot's.

## Requirements

- **FR-001**: About has a "System update" section where the system has the deployment tool
  (`/usr/sbin/glassine-deploy`); without it the section is absent. It shows the system's
  version and the date it was installed, the result of the last check in plain words (up to
  date, available with the download size, ready, waiting (a metered network, a low battery, or
  a kernel the new system needs first), short of space with how much is missing, not started
  (the device went back to the one before; it is not tried again), no updates published for this device
  yet (not a failure: its base has no channel), failed with the reason) with the time, and a "Check now" button.
- **FR-002**: "Check now" runs `glassine-settings-root update-check`: `glassine-deploy update
  --check --record`, and with automatic updates and an administrator the full `update --yes`
  (the check is the update, as the job does it). A running check or download is shown and
  turns the button off. A found update that waits (Notify only, Off, or a kid) shows a
  "Download" row (`update-install`, administrator).
- **FR-003**: A prepared update shows "Update ready" with "Restart to update" (the menu's
  restart: soft where boot allows, the line says whether the apps close or the device
  restarts) and "Don't install" (`update-drop`: `glassine-deploy unstage`, then a fresh
  check). Boot records the dropped update as declined (result reason `declined`): the job skips it;
  Settings says "You chose not to install this update" and still offers Download.
- **FR-004**: The choice Automatic / Notify only / Off is one word in
  `/etc/glassine/system-updates`, written by `glassine-settings-root system-updates WORD`
  (administrator tier, exit 77 otherwise, atomic, other words exit 2), on the migrate list.
  No file or an empty one is Automatic; any other word counts as Notify only, as the job reads it.
- **FR-005**: `glassine-update-notice` (started by the sway session) shows one notice,
  "Update ready", when the result file says an update is staged, and "Update available" under
  Notify only, once per update (kept in `~/.local/state/glassine/update-noticed`). A tap opens
  Settings on About.
- **FR-006**: The words say "system", "update" and "download size"; never base, deployment,
  delta, stream or channel; "restore point" for the earlier system.
- **FR-007**: `update-info`, `update-check` are open to every desktop user; `system-updates`,
  `update-install`, `update-drop`, `restore-back`, `restore-remove` are administrator tier.
- **FR-008**: Storage shows the restore point where there is one (boot spec 015: the previous
  deployment): its size (what removing it frees), and that it is the system, the added packages and
  the settings as they were on the day it was last in use, without the person's files. "Go back
  to DAY" (`restore-back`: a prepared update is dropped, `glassine-deploy rollback`, then the
  menu's restart) and "Remove it" (`restore-remove`) each ask first and say what is undone or lost.
  Without its system it can't be gone back to; a pinned one can't be removed here.
- **FR-009**: An update short of space says how much is missing, before the download where the check
  knows it, with a button to Storage in the place of Download. The size shown includes the added
  packages' download.
- **FR-010**: A failure says what it means for the person: what went wrong, that nothing was
  changed, and whether it is tried again. "The last check did not work" is only said of a check.
- **FR-011**: When the device removed a restore point to make room, "Update ready" says so in
  the notice, and Settings says it whatever became of that update. An update that fails for want of space gives one notice ("An update
  needs more space"), once per update.

## Success criteria

- **SC-001**: `test/settings/sysupdates.py` covers the parsing of the result file and the
  tool's records, each status wording, each state's rows and the words; renders of each state
  in every theme. `test/settings/updnotice.py` covers which notice is due.
- **SC-002**: `test/admin-auth` covers the tiers, the word, the verbs' calls.
