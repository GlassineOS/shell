# Feature Specification: Apps the system can tell apart

**Feature Branch**: `app-model`
**Status**: Draft
**Input**: GlassineOS/docs decision 0019 (app identity): every app start gives the app a
group of its own, named after its app id, and the background manager keeps that name.

## Context

Services in the person's session keep things per app: the search service keeps each
collection for the app that made it. They ask the system which app is calling. A
sandboxed app carries its identity in its sandbox. An ordinary app is one of the
person's processes like any other, unless the system marks it when it starts.

The shell starts the apps and runs the background manager, which gives hidden apps less
processor time and freezes them. Both work on the same grouping of processes, so the
mark and the priorities have to live side by side.

An app's id is the name of its desktop entry.

## User scenarios

### Scenario 1 – An app is known from its start (Priority: P1)

**Given** an installed app,
**When** the person starts it from Home or the shell,
**Then** every process of that app is marked with the app's id from its first moment,
and a service the app calls is told that id by the system.

### Scenario 2 – The mark survives hiding (Priority: P1)

**Given** a marked app,
**When** it is hidden, slowed, frozen, thawed and shown again,
**Then** a service it calls at any of these times is told the same id.

### Scenario 3 – Other ways to start (Priority: P2)

**Given** an app with an id of its own that is not started by the shell (the home app,
an app the session bus starts for a request, a command-line tool),
**When** it is started through the system's launch helper,
**Then** it is marked the same way.

### Scenario 4 – A start never fails because of the mark (Priority: P1)

**Given** a system where the mark can't be given (no process grouping, a person who may
not ask for it, an id with no installed app),
**When** the app is started,
**Then** it runs as before, without a mark.

## Requirements

- **FR-001** The shell starts every app through the launch helper, under the id of the
  app's desktop entry. The home app and the apps the session's key bindings start are
  started the same way.
- **FR-001a** The shell's own apps have reverse-DNS ids: Settings is
  `org.glassine.Settings`.
- **FR-002** The launch helper marks the process and then becomes the app: the app has
  the environment, the limits and the process id it would have had without the helper.
- **FR-003** The mark is a process group named after the app id in the form launchers
  on other Linux systems use, so that a service needs one rule for both.
- **FR-004** A process the app starts belongs to the app, unless it is itself started
  through the launch helper under another id.
- **FR-005** The background manager keeps the mark in every state it puts a process in
  (front, boosted, background, frozen) and back. Its own rules are unchanged: which
  processes it slows, freezes and leaves alone is decided as without marks.
- **FR-006** Marks nobody carries any more are removed.
- **FR-007** Only the system's privileged part gives a mark. It gives one only for an
  id that has a desktop entry in the system's application folders, and only to a process
  of the person who asks. A person's own application folder is not read.
- **FR-008** When the mark can't be given, the launch helper starts the app all the
  same and says nothing.
- **FR-009** The mark is a naming convention. A program that runs as the person outside
  a sandbox can start itself under the id of an installed app; the mark does not claim
  otherwise.

## Not here

- Which id a service accepts and what it allows that app: the service's own spec (for
  search, GlassineOS/search spec 001 FR-032).
- Apps in a sandbox: their identity is the sandbox's.
- Renaming an app's desktop entry to its id: the app's repository.

## Success criteria

- **SC-001** In the background manager's host test an app started through the launch
  helper is in a group named after its id in front, when frozen and when shown again,
  together with its child process, and no empty group is left at the end.
- **SC-002** The same test shows every refusal of FR-007: an id that is no id, an id
  without an installed app, an id only in a person's own folder, another person's
  process.
- **SC-003** The shell's host test shows a launch going through the launch helper with
  the app's id, and the launch placeholder following the app's process.
- **SC-004** On a device: the search service accepts an app started from Home under its
  id, also after the app was frozen and shown again. *Owed.*
