# Feature Specification: The sleep picture on a panel the kernel drives

**Feature Branch**: `sleep-picture`
**Status**: Draft
**Input**: "A device whose e-ink panel the kernel drives goes to sleep with nothing on screen
that says so. The 'Sleeping' pill must appear over the last page, stay on the panel during
the sleep, and be gone after waking."
**Builds on**: this repository's 004 (the sleep pill), 009 (the shutdown screen), 016 FR-006
(an e-ink panel the kernel drives).

## Context

Where the panel daemon runs, it draws the sleep pill over the page itself (004). Where the
kernel drives the panel (`/etc/glassine/display.conf`: `panel=kernel`) there is no such
daemon: what the panel shows is what the compositor shows. The shell therefore shows the
pill as a surface over everything, and a small program, run by the system's sleep service
around each sleep, asks for it and takes it away.

The sleep service runs its hook as `HOOK sleep`, `HOOK hibernate` or `HOOK wake`, as root,
and kills it with its process group after a time limit (5 s by default). The system
freezes right after the hook returns.

## User scenarios

### Scenario 1 – Going to sleep (Priority: P1)

**Given** a kernel-driven panel and a session,
**When** the device goes to sleep,
**Then** the last page stays, the pill "Sleeping" appears near the bottom edge of what the
person sees, and both stay on the panel during the sleep.

### Scenario 2 – Waking (Priority: P1)

**Given** the pill on screen,
**When** the device wakes,
**Then** the pill is gone, the page is as before and the bar shows the time and battery of
now.

### Scenario 3 – Whatever is on screen (Priority: P1)

**Given** an open app, an immersive app, an open popup or the on-screen keyboard, on a
screen turned any way,
**When** the device goes to sleep,
**Then** the pill lies above all of it, upright for the person, and nothing moves or
changes size.

### Scenario 4 – Hibernation (Priority: P2)

**Given** a device that is told to hibernate at once,
**When** it goes down,
**Then** the pill says "Hibernating", "Press the power key to resume".

### Scenario 5 – Nothing to show it (Priority: P1)

**Given** no session, a shell that doesn't answer, or a panel with a panel daemon,
**When** the device sleeps or wakes,
**Then** the sleep goes on without delay beyond the bounds below.

## Requirements

### The shell

- **FR-001** `glassine-shell sleep-picture sleep|hibernate|off` sends the request of the same
  words to the running shell.
- **FR-002** For `sleep` and `hibernate` the shell shows the pill of 004 with that mode's
  words and "Since HH:MM", in the current voice, font, text size and factor, at the bottom
  of the screen in its current orientation. Its words and layout are the ones of
  `glassine-sleep-pill`: both draw from one source.
- **FR-003** The pill is a surface of its own on the overlay layer, above every window,
  panel, popup and the on-screen keyboard. It reserves no space, covers only its own box
  and takes no input: a tap goes to what is under it. It opens and closes no popup and
  doesn't move the keyboard or the focus.
- **FR-004** The shell answers in `$XDG_RUNTIME_DIR/glassine-sleep-picture.shown`, only
  once the compositor reports the pill's frame on screen: `shown`. When no frame is
  reported within 1.5 s, or the pill can't be drawn, it answers `failed`.
- **FR-005** A second request of the mode that is shown draws nothing and is answered at
  once: the first time text stays. A request of the other mode changes the words.
- **FR-006** While the pill is shown, the shell draws nothing else: no clock, battery,
  Wi-Fi, title, notification or popup reaches the screen, whatever changes meanwhile.
- **FR-007** `off` takes the pill away, answers `off`, and draws at once everything that
  changed meanwhile, the time and battery read anew. Without a pill it only answers.
- **FR-008** A shell that starts (again) shows no pill. The shutdown screen (009) takes the
  pill's place.

### The hook

- **FR-009** `/usr/libexec/glassine-sleep-picture sleep|hibernate|wake`; anything else is a
  usage error (exit 2).
- **FR-010** Without `panel=kernel` in `/etc/glassine/display.conf`, or with `kind=drm`, it
  does nothing and exits 0: the panel daemon draws the pill, and a PC has none.
- **FR-011** It finds the session's shell as `glassine-shutdown-screen` does (the first
  `*/glassine-shell` socket under `/run/user`). Without one it exits 1 at once.
- **FR-012** `sleep`, `hibernate`: it sends the request, waits at most 2 s for the answer,
  and after `shown` waits for the panel to finish drawing, then exits 0. No answer or
  `failed`: exit 1, without the wait for the panel.
- **FR-013** `wake`: it sends `off` and returns without waiting.
- **FR-014** The kernel's driver tells nobody when the panel has finished, so the wait is a
  setting of the device: `panel_draw_ms=N` in `display.conf`, N milliseconds, default 1000
  (a full refresh takes about 0.7 s), at most 2000; another value means the default. With
  the 2 s of FR-012 the hook stays under the sleep service's 5 s.

## Contracts

| Contract | Owned / consumed |
|---|---|
| `glassine-shell sleep-picture sleep\|hibernate\|off`, `$XDG_RUNTIME_DIR/glassine-sleep-picture.shown` | owned |
| `/usr/libexec/glassine-sleep-picture sleep\|hibernate\|wake` | owned; a device names it as its sleep service's hook |
| `display.conf`'s `panel=kernel`, `panel_draw_ms` | consumed; written by the device's stage |

## Edge cases

- **The output turns while the pill is shown:** the shell starts again on a new output size,
  without the pill.
- **A hibernation that starts by itself during a sleep:** the hook isn't called again, the
  pill keeps saying "Sleeping".
- **A wake without a sleep, a sleep call that was killed:** `off` is harmless either way.
- **A wake that never comes to the shell:** the pill stays, and the bar doesn't repaint,
  until a `wake`, an `off` or the shell's next start.

## Success criteria

- **SC-001** In the shell's host test under a headless compositor: the pill in both
  wordings over an open app and above an on-screen keyboard, turned by 90, 180 and 270
  degrees; the screen outside its box unchanged; a tap goes through it; the minute passing
  changes nothing; `off` restores the screen; `off` without a pill and a second `sleep`
  change nothing; a restarted shell shows none.
- **SC-002** In the hook's host test with a stand-in shell: the requests, the panel
  daemon's and PC's no-op, no session, a silent or failing shell, the setting's bounds, the
  total time under 5 s.
- **SC-003** On a device, with the person's go: the pill stays on the panel through a sleep
  and is gone after the wake.

## Out of scope

- The sleep service and the device's file that names the hook.
- A picture for a panel daemon's device (004).
- A pill on a PC.
