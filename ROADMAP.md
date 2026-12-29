# USBGuardGUI Development Roadmap

This document outlines the **realistic, near-term** development plan for USBGuardGUI. Items
beyond this scope are tracked as ideas in
[GitHub Issues](https://github.com/onyks-os/USBGuardGUI/issues) rather than as committed
release dates.

The ordering below is deliberately **not** the dependency order of
[`docs/architecture.md`](docs/architecture.md). That document is organized by what depends on what;
this one is organized by what can be built, tested, and understood in isolation first. The two
disagree in one important place: the GTK/Tokio bridge (§5.3–5.4) is architecturally central and is
scheduled last, because it is the one piece that cannot be verified without everything around it
already working.

No milestone carries a date. The architecture document's own estimate assumes fluency in async
Rust; treat elapsed time as an output of the work, not an input to it.

---

## Current Status (v0.4.1)

Delivered:

- Complete technical architecture specification, and the project scaffold, CI, and governance.
- **Phase 0**: introspection, Polkit actions, bus policy, error shapes, signal and target
  mappings, and the IPC identity test, all on usbguard 1.1.4; packaging of Debian, Ubuntu, and
  Arch checked in containers (`docs/architecture.md` §13.4).
- **Phase 1**: the rule-language parser and renderer, with property tests and two cargo-fuzz
  targets (10⁶ inputs each, no findings).
- **Phase 2**: typed D-Bus client, mock bridge for tests, `--list-devices` / `--list-rules`.
- **Phase 3**: the probe sequence, denial attribution, per-distribution remedies, `--diagnose`.
- **Phase 4 / v0.1.0**: runtime bootstrap, channel bridge, coalescing worker, supervisor with
  reconnection, the window, GSettings, desktop file, AppStream metainfo, and icon. T1, T3, T4, T5,
  T6, and T15 pass against the mock. Memory: PSS within target; RSS within target only with the
  software renderer (`docs/architecture.md` §13.2).
- **Policy actions (shipped in v0.1.0)**: device actions with the runtime/permanent choice, the policy view
  with safe removal and the disambiguation dialog, the new-rule dialog (guided and text modes),
  cancellable operations with the 20 s / 180 s notices, runtime parameters, preferences.
- **Beyond the plan**: notifications with a quick action (§9.5), background mode and the tray
  icon (§9.6), start at login, and localization (§9.7) with an Italian translation.
- **Packaging and release**: `.deb` (built on Ubuntu 24.04, installs on Debian and Ubuntu), `.rpm`
  (installs on Fedora, pulling in `usbguard-dbus`), an Arch package, and a Flatpak bundle, built
  and signed by one release workflow; the crate on crates.io.

Released: **0.1.0** (2026-09-27), with everything above, and **0.1.1** (2026-09-29), which fixes the
status icon in the Flatpak. **0.1.2** adds the reliability and reproducible-package
follow-ups below; [release validation](docs/verification.md#remote-012-validation-2026-10-24)
records the candidate and stable workflows. The historical acting-on-policy scope below shipped in 0.1.0.

**0.2.0 is released** (2026-10-26), including all four approved product milestones,
the D-Bus migration and validation work. See the
[stable release](https://github.com/onyks-os/USBGuardGUI/releases/tag/v0.2.0) and
[release verification](docs/verification.md#stable-020-release-verification-2026-10-26).
The feature scope agreed for 0.2 is complete. 0.3.0 and 0.4.0 shipped both
[planned milestones](#planned-milestones-2026-11-27); no further milestone is planned yet.
**0.2.1** (2026-11-27) is the first maintenance release: Brazilian Portuguese,
completed Italian and French catalogues, the USBGuard #636 warning and dependency updates;
see its [release verification](docs/verification.md#stable-021-release-verification-2026-11-27).
**0.3.0** (2026-12-23) marks input (HID) devices, confirms before allowing them and adds the
keyboard-recovery how-to. **0.4.0** (2026-12-23) holds notices for devices plugged in while the
session is locked until unlock. **0.4.1** (2026-12-29) adds the status icon's attention state for
devices waiting for a decision and fixes a false notice on re-plugging an allowed device; see
[release verification](docs/verification.md).

---

## Phase 0 — Verify the upstream contract

**Goal:** replace every assumption about USBGuard's D-Bus interface with an observation, before any
code depends on one.

No code is written in this phase. Every statement in `docs/architecture.md` marked **[P0]** is an
assumption; introspection settles it, and where introspection disagrees with the document, the
document is corrected.

| Item | Description |
| :--- | :---------- |
| **Interface introspection** | Full signatures of the three interfaces, captured with `gdbus introspect` and committed to `docs/dbus-introspection/<distro>-<version>.xml`. |
| **Signal observation** | `gdbus monitor` during real insertion and removal, to see what the daemon actually emits and in what order. |
| **Polkit action identifiers** | Read from the installed policy file rather than assumed. |
| **Bus policy** | The contents of `org.usbguard1.conf` as the distribution ships it — checkpoint A. |
| **Rule corpus** | A collection of real `usbguard list-rules` output, which becomes the fixture set for the parser in Phase 1. |

**Exit criterion:** the `[P0]` markers in `docs/architecture.md` are resolved, and the introspection
XML is committed.

---

## Phase 1 — The rule language, and the type system

**Goal:** a parser and renderer for the USBGuard rule language that round-trips every rule in the
Phase 0 corpus, with no daemon, no display, and no async.

This is scheduled first among the code phases because it is the only component that can be proven
correct in isolation: string in, struct out, struct back to string. It is also where the type system
is learned — `enum`, pattern matching, `Result` and `?`, `&str` against `String`, iterators, and
Cargo's integrated tests — without the compiler's ownership rules being tangled up with a runtime.

| Item | Description |
| :--- | :---------- |
| **Newtypes and enums** | `DeviceId`, `RuleId`, `UsbId`, `InterfaceType`, `Target`, `Persistence` (§6.1). Twenty lines that teach the type system better than a chapter of a book. |
| **Lexer and parser** | `src/rules/lexer.rs`, `src/rules/parser.rs` (§7). No `unwrap`, no panic, no unbounded allocation — every input originates outside the program. |
| **Canonical renderer** | `src/rules/render.rs`: quoting, escaping, and a round-trip check. |
| **Round-trip property tests** | `proptest` over generated rules, plus the Phase 0 corpus as a fixture set. |
| **Fuzz target** | `cargo fuzz` over the parser, wired into CI. Target: zero panics over 10⁶ inputs. |
| **Error taxonomy** | `ParseError` and the shape of `AppError` (§6.3). |

**Exit criterion:** `make verify` is green, parser line coverage is above 90%, and a short fuzz run
in CI finds nothing.

---

## Phase 2 — A command-line prototype

**Goal:** read the device list and the ruleset from the running daemon and print them. Async, but
the minimum amount, in a context where a mistake ends the process instead of corrupting a UI.

| Item | Description |
| :--- | :---------- |
| **D-Bus proxies** | `src/dbus/proxies.rs` (§8) — the only place raw signatures appear, generated from the Phase 0 XML. |
| **Typed client** | `src/dbus/client.rs`: the proxies wrapped in the domain types from Phase 1. |
| **Mock daemon** | A stub implementation of the three interfaces on a private bus, so the D-Bus tests never touch a live system daemon. |
| **`usbguard-gui --version`** | Version, plus the USBGuard version detected on the bus. |

**Exit criterion:** the prototype's device list matches `usbguard list-devices` on a real system.

---

## Phase 3 — Diagnostics

**Goal:** the program can explain, precisely, why it cannot reach the daemon.

A good exercise in modelling with enums, and the component that decides whether most users ever see
the program work at all — the D-Bus bridge is optional packaging on every reference distribution,
so "bridge not installed" will be the single most common first-run outcome.

| Item | Description |
| :--- | :---------- |
| **`AccessState`** | The nine-variant state type of §4.1. |
| **Probe sequence** | §4.2, in order, stopping at the first failure. Probe 6 stays deliberately empty: the only honest test of write access is a write. |
| **Denial attribution** | §4.3 — classifying which of the three checkpoints refused, with `DeniedUnattributed` as the honest fallback. |
| **Per-distribution remedies** | The install command for the bridge on Fedora, Debian, Ubuntu, and Arch. |
| **`usbguard-gui --diagnose`** | The probe sequence as a headless command, exercisable in CI without a display. |

**Exit criterion:** T8 and T9 of the resilience matrix pass — bridge absent and bridge stopped are
reported as *different* states, each with its own remedy.

---

## Phase 4 — v0.1.0: a window that lists devices, read-only

**Goal:** something that runs on the author's desktop and shows the truth about it.

Deliberately far smaller than the program described in `docs/architecture.md` §1.2. No tray, no
notifications, no rule editing, no device actions, no runtime-parameter changes — those are the
milestones after this one. A working read-only window is worth more than a half-finished complete
architecture.

| Item | Description |
| :--- | :---------- |
| **Runtime bootstrap** | §5.2 — the Tokio runtime alongside the GLib main loop, and the `clippy.toml` `disallowed-methods` lint that keeps them apart. |
| **The channel bridge** | §5.3 — immutable `UiEvent` values over an executor-agnostic channel. The hardest single piece in the project; approach it already knowing what `Send`, `Sync`, and `Arc` mean and why an `Rc` does not cross threads. |
| **Event worker and coalescing** | §5.4 — insertion bursts absorbed under a fixed latency ceiling. |
| **Supervision and reconnection** | §5.5 — backoff, and cache invalidation on return rather than trusting stale state. |
| **Window shell and device view** | §9.1, §9.2 — `AdwApplication`, the view stack, and the device list. |
| **Diagnostic panel** | §9 — the Phase 3 state surfaced in the interface, not just on stdout. |

**Exit criterion:** the window survives T1 (bridge stopped with the window open), T3 (a 40-device
insertion burst, against the mock), and T6 (a device name containing quotes, backslashes, and
non-UTF-8 bytes) — and idles under the memory target of §13.2.

---

## v0.2.0 scope: acting on policy (shipped in 0.1.0)

**Goal:** the window can change what it displays, with the runtime/persistent distinction made
explicit at every step.

| Item | Description |
| :--- | :---------- |
| **Device actions** | Allow, block, reject — each with an explicit choice between a runtime-only effect and a persisted rule, preselected to runtime-only. |
| **Policy view** | §9.3 — the ruleset in evaluation order. |
| **Safe rule removal** | §6.4 — rule text as identity, re-read immediately before use, `AlreadyGone` rather than removing the wrong rule. |
| **New-rule dialog** | §9.4, built on the Phase 1 parser and renderer. |
| **Cancellable operations** | §5.7 — a Polkit prompt the user leaves open for ten minutes must not time out. |
| **Runtime parameters** | `ImplicitPolicyTarget` and `InsertedDevicePolicy`, where the access model permits. |

---

## Reliability follow-up (v0.1.2)

- **Real-world regression fixes**: cancelling authentication no longer leaves focus pointing
  at a detached device-table row. The reproducing graphical test runs separately in CI. An
  already-owned but failing bridge observes capped exponential backoff; reconnection is only
  announced after the first successful snapshot. A private-bus test covers actual name changes.

- **T2 and T13 automated**: lost write replies are explicitly inconclusive, with mock tests
  before and after execution; a ten-minute authentication wait uses virtual time. Cancellation
  is also tested while a real mock D-Bus request is pending. The window requests fresh state
  after an inconclusive result and never retries the write automatically.
- **Log privacy tested**: default/info logs exclude device identifiers even when a daemon error
  contains them. Detailed connection/decoding errors are debug-only; enabling debug or trace
  prints a privacy notice, including with a dependency-specific filter.
- **Filesystem access measured**: GUI background startup and headless diagnostics traced on a
  private demo bus. System libraries access system configuration; no direct first-party accesses
  or system-path writes were observed. See [validation notes](docs/testing.md) for scope and reproduction.
- **Coverage enforced**: `make coverage-core` and a CI job require more than 90% line coverage
  in every rule-language file and the commands/error-classification modules.

## Reproducible Linux binary and all package formats (v0.1.2)

- A pinned Ubuntu digest, archive snapshot, and Rust 1.88.0 toolchain build the
  GUI binary twice, offline and in different paths, without shared target caches.
- `make reproducible` enforces byte equality, rejects temporary build paths,
  checks GUI dependencies, and writes a report identifying the exact source and recipe.
- CI runs the gate; releases take the bare binary, RPM, DEB, Arch package and Flatpak bundle only from its successful result.
  Published 0.1.0/0.1.1 artifacts and other package formats are not covered retroactively.
- Flatpak bundles and their dedicated /app executables must also match; a private
  runtime test enforces a pinned GNOME commit and checks installed CLI/schema/assets.
- Development asset paths are excluded from release builds. The normal developer
  toolchain and the stable/beta/MSRV matrix are unchanged.
- Local validation on 2026-10-18 passed for the archived modified worktree: both
  GUI binaries were byte-identical. See [recorded evidence](docs/verification.md#local-validation-2026-10-18);
  remote CI on the clean 0.1.2 commit and the complete release-candidate pipeline also passed
  on 2026-10-24. See [published evidence](docs/verification.md#remote-012-validation-2026-10-24).

## Maintenance and release overview

### Release overview

| Version | Status | Scope |
| :------ | :----- | :---- |
| **0.1.0** | Released | Device list/search/filter; runtime or permanent allow/block/reject; policy editor and safe removal; diagnostics; preferences; notifications, background/tray, autostart; English/Italian; native and Flatpak packages. |
| **0.1.1** | Released | Flatpak status-icon correction. |
| **0.1.2** | Released | Authentication-cancellation crash fix, reconnect backoff, inconclusive-write handling, log privacy, per-file core coverage, reproducible binaries and all package formats. |
| **0.2.0** | Released 2026-10-26 | Rule/device preview, device details, private local event history and desktop quality; zbus 6.1, direct SNI/menu and Rust 1.89; four clean-system daemon/Polkit checks; >=98% production line coverage, GTK included. Includes the already-merged French catalogues and license/source/CI maintenance. |
| **0.2.1** | Released 2026-11-27 | Brazilian Portuguese; Italian/French catalogues completed; USBGuard #636 runtime-rule warning; gettext-independent AppStream tags; CI on Ubuntu 24.04 with a >=95% coverage gate; dependency updates including rustix 1.1.6 (RUSTSEC-2026-0486). |
| **0.3.0** | Released 2026-12-23 | Input (HID) devices marked in the list, details and notifications; confirmation before allowing them and no one-click notification allow; keyboard-recovery how-to; coverage gate 90%; AUR package credited and Arch dependencies corrected. |
| **0.4.0** | Released 2026-12-23 | Devices plugged in while the session is locked: no notice on the lock screen, one notice after unlock marked *plugged in while locked*, history entry; lock state from logind `LockedHint`, reported by `--diagnose`; Flatpak may read logind; reproducible builder retries snapshot downloads. |
| **0.4.1** | Current stable; released 2026-12-29 | Status icon `NeedsAttention` while an inserted device waits for a decision (#104); no false *not authorized* notice on re-plugging an allowed device; opt-in *Allow permanently* notification button (#86); full-colour tray icon outside GNOME/Plasma; zbus 6.10 (RUSTSEC-2026-0724). |

The old “v0.2.0 scope” above is historical: those policy actions shipped in
0.1.0. The new 0.2.0 target contains the post-0.1.2 dependency and validation work
and all four product milestones below. The candidate and stable release gates
passed. No further feature release is currently committed.

Real-daemon/Polkit checks now pass on disposable Ubuntu, Debian, Fedora and Arch
installations, including cancelled and successful real PAM authentication and
GUI reconnection. [Testing evidence](docs/testing.md#zbus-6-and-real-clean-system-validation-2026-10-2425)
records the exact virtual-device/agent scope and package versions.

### Maintenance policy

The approved feature scope is complete. Maintenance covers actionable bug reports,
security fixes, periodic dependency/advisory review and compatibility with new
GTK, desktop and distribution versions. Preserve the >=90% whole-application line
coverage gate and validate release packages when shipping changes. Coverage and
passing tests are evidence, not a guarantee that no defects remain.

New features require a concrete use case and a separately agreed scope; the agreed
ones are listed under *Planned milestones*. Additional
languages and the upstream API proposal below remain optional ideas, not
unfinished requirements for this release.

### Approved product milestones (2026-10-25)

The following work was approved in priority order and is included in the 0.2.0
release after passing its acceptance checks. Further languages
remain deferred; they are not prerequisites for these milestones.

| Priority | Milestone | Scope and acceptance criteria | Status |
| :--- | :--- | :--- | :--- |
| **1** | **Preview matching devices before adding a rule** | A read-only action in both rule-editor modes asks USBGuard which currently connected devices match the attributes. Show results, no matches, errors and cancellation; discard results after edits or closing. State explicitly that conditions and rule precedence are not simulated. No authorization or policy mutation is performed. Test target-independent queries, hostile text, stale replies and failure paths; maintain >=98% application line coverage. | Released in 0.2.0 |
| **2** | **Device details and observed decisions** | Add an accessible per-device details view for USB interfaces/functions, physical port topology, connection type and daemon-reported state/rule text. Label the source and distinguish that device description from the effective policy rule. Show a matched rule only when USBGuard reports an unambiguous, current identity; otherwise say that the API does not provide it. Test missing/malformed fields, hostile strings and invalidation on row replacement/reconnection. | Released in 0.2.0 |
| **3** | **Local event history** | Show insertions, removals, authorization outcomes and reconnections observed while the app runs. Mark observation gaps; bound retention and make persistence opt-in. Offer export with identifiers obscured and test redaction. | Released in 0.2.0 |
| **4** | **Desktop quality** | Measure and reduce memory usage; verify keyboard navigation, screen-reader labels, Wayland and GNOME/KDE behavior. Track repeatable measurements and desktop-specific regressions. | Validated for 0.2.0. Memory baseline, installed Fedora AT-SPI/keyboard and native Weston checks passed. Corrected diagnostic executable passed 7/7 cases on GNOME and Plasma with 10/30 stress cycles and fatal criticals; application coverage 98.0917%. The exact 0.2.0 RPM passed all five installed Fedora acceptance cases; see release verification. |

All four retain the unprivileged D-Bus architecture. Each completed milestone must
pass the existing tests, coverage and packaging gates before release. The first
preview is an attribute-match snapshot, not a promise that saving a rule immediately
changes those devices or that it wins over earlier policy rules.

### Planned milestones (2026-11-27)

Agreed with the maintainer after comparing with
[gunchev/usbguard_gui](https://github.com/gunchev/usbguard_gui), another USBGuard front end.
Two of its ideas address real risks that this program does not handle yet; they are planned
as separate releases so each gets its own acceptance run.

| Release | Milestone | Scope and acceptance criteria | Status |
| :--- | :--- | :--- | :--- |
| **0.3.0** | **Recognize devices that act as input devices** | A device declaring a HID interface (class `03`) can type or click on its own; one that also declares storage or another function is the usual shape of a "BadUSB" attack. Mark such devices in the list, the details view and the notification, and say which interfaces they declare. Do not offer the notification's quick *Allow* for them: allowing one needs the window and a confirmation that names the risk. The marking is a description of what the device declares, not a verdict on whether it is malicious. Also add a how-to for recovering when the policy blocks the keyboard. Test single-function, composite and malformed interface lists, hostile names, notification servers with and without actions, and keyboard-only operation; translate every new string in it/fr/pt_BR; keep >=90% application line coverage. | Released in 0.3.0 |
| **0.4.0** | **Devices plugged in while the session is locked** | Read the session's lock state from logind (`LockedHint`) rather than a desktop-specific screensaver API; confirming that GNOME and Plasma keep it current is part of acceptance. A device inserted while locked gets no quick action; after unlock, one notification lists what arrived, marked as *plugged in while locked*, and the event history records it. If the lock state cannot be read, behave as today and say so in the diagnostics. Test lock/unlock races, devices removed before unlock, missing logind and repeated lock cycles; validate on GNOME and Plasma in the disposable guests; keep >=90% coverage. | Released in 0.4.0 |

Not adopted from that project, deliberately:

- **A Polkit rule that grants policy changes without a password.** Installing a Polkit rule
  stays the administrator's decision (see *Explicitly Out of Scope*).
- **"Once" actions that delete an existing permanent rule.** Here permanent rules are managed
  in the rule editor, where the user sees which rule is removed.
- **A blocking pop-up dialog on every insertion.** Desktop notifications already offer the
  action and do not steal focus; 0.3.0 and 0.4.0 restrict that action where it is risky.

| Item | Description |
| :--- | :---------- |
| **D-Bus dependency migration** | Implemented: zbus 6.1 with Rust 1.89 in the application, CI and pinned builder. The fixed SNI/menu interfaces run directly on zbus, replacing ksni and the deprecated stack; wire, watcher-restart and GTK regression tests pass. See DEPENDENCIES.md. |
| **Clean-install verification** | Complete for the four reference guests: native package installation, real daemon/Polkit/PAM, denial/cancellation/success and restart/reconnection; receipts are linked from docs/testing.md. |
| **Translations** | French shipped in 0.2.0 and Brazilian Portuguese in 0.2.1. Open issues invite Spanish, Russian, Chinese, German, and Japanese; [docs/translating.md](docs/translating.md) explains how. |
| **Arch User Repository** | Available: the community [`usbguard-gui`](https://aur.archlinux.org/packages/usbguard-gui) package, maintained by Rafael Dominiquini since 2026-12-03. Our `packaging/arch/PKGBUILD` adopted its more precise dependency list. |

One upstream contribution is worth more than any of them: proposing
`removeRuleIfMatches(id, expected_text)` to USBGuard would eliminate the rule-removal race at its
root rather than narrowing it client-side.

Flathub is not planned for now. The Flatpak bundle attached to each release installs on any
distribution.

---

## Explicitly Out of Scope

Stating what the project will *not* do is as valuable as stating what it will.

- **Editing `usbguard-daemon.conf` or the IPC access-control files.** Both are root-owned `0600`
  files. Editing them would require privilege escalation and would contradict the program's central
  property. The program diagnoses the configuration and prints the command; it does not run it.
- **Installing the Polkit rule.** An example is shipped under `packaging/` and never activated.
  Granting an unprivileged user the right to change USB policy is the administrator's decision.
- **Offline editing of `rules.conf`** without a running daemon. The file is unreadable to an
  unprivileged user, and writing it behind the daemon's back desynchronizes its in-memory ruleset
  from disk.
- **Managing `RuleFolder` entries as distinct objects.** The daemon exposes the effective ruleset
  already aggregated; there is no D-Bus accessor for the per-folder decomposition.
- **Replacing the `usbguard` CLI.** Operations with no D-Bus equivalent — `generate-policy`,
  `add-user`, `read-descriptor` — are not reimplemented.
- **Any privileged code path**: no setuid bit, no helper daemon, no capability acquisition. If a
  feature needs one, the feature does not happen.
- **Non-Linux platforms.** USBGuard is Linux-only.

---

## How to Influence the Roadmap

Open an issue describing the use case you are blocked on. Roadmap items are prioritized by the number
of users affected and by alignment with the project's stated goals, not by request order.
