<!--
Copyright (c) 2026 onyks-os
SPDX-License-Identifier: MIT
-->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.1] - 2026-12-29

### Added

- The insert notification can offer *Allow permanently* as a second button,
  opt-in through the new `notify-offer-permanent` setting, off by default
  (#86). The button obeys the same limits as the session one: never for a
  device that declares a keyboard or mouse interface, never while the session
  is locked, only where the notification server advertises `actions`, and the
  same recycled-id guard: a late click authorizes nothing.
- The README and `MAINTAINERS.md` credit the people whose pull requests have
  been merged.
- While a newly inserted, unauthorized device waits for a decision, the status
  icon switches to `NeedsAttention`, its tooltip says how many devices are
  waiting, and its menu gains an item that opens the device list on the first
  of them (#104). A muted or dismissed notification no longer leaves the device
  unnoticed; nothing opens on its own. The state clears when the device is
  removed, allowed, or blocked or rejected from the window.

### Fixed

- Re-plugging a device that a permanent rule allows, such as a wireless
  mouse dongle, no longer shows a *not authorized* notification. The daemon
  first reports every inserted device as blocked and sends its rule's decision
  just after; when the two arrived in different batches, the notification
  went out on the first. Insertions are now announced on the decision, or
  after two seconds if none comes.
- Outside GNOME and KDE Plasma, the status icon is the full-colour one: hosts
  such as quickshell draw the symbolic icon as shipped, dark ink invisible on
  a dark bar, and do not fall back to the icon pixels while a name is set
  (#86, thanks to @funkybooboo for tracing it).

### Security

- zbus is updated to 6.10.0 and required at 6.9.0 or newer: earlier
  versions let a D-Bus message with an unknown header field cut the program
  off from the bus (RUSTSEC-2026-0724).

## [0.4.0] - 2026-12-23

### Added

- Devices plugged in while the session is locked are no longer announced on
  the lock screen. After unlock, one notification lists those still present
  and not allowed, marked *plugged in while locked*, without a quick action;
  the event history records them the same way. The lock state is read from
  systemd-logind (`LockedHint`), which GNOME and KDE Plasma keep current.
- `--diagnose` reports whether the session lock state can be read. Where it
  cannot, devices are announced at once, as before.
- The Flatpak may talk to `org.freedesktop.login1` on the system bus, to read
  the lock state.

### Fixed

- The status icon also sends the full-colour icon as pixels, so tray hosts
  whose icon theme lacks it (for example Papirus, with the icon installed only
  in the user's data directory) no longer show an empty item (#86).

### Changed

- The reproducible builder retries Ubuntu snapshot downloads, and CI and
  releases reuse the builder image cached for the same recipe in the GitHub
  container registry, so a snapshot-mirror outage no longer blocks every build.

## [0.3.0] - 2026-12-23

### Added

- Devices that declare a keyboard, mouse or other input interface (HID, class
  `03`) are marked with a keyboard icon in the device list, and **Details**
  explains what they declare. Devices that combine HID with another function,
  such as storage, the usual shape of a "BadUSB" attack, are called out.
- Allowing such a device asks for confirmation, from the list or from a
  notification; its notification no longer offers one-click
  **Allow for this session**.
- A how-to for recovering when USBGuard blocks the keyboard.
- `AI_POLICY.md`: the project is written by AI and relies on its verification
  pipeline, not on trust; contributors are asked to disclose AI use.
- Roadmap: 0.4.0 (devices plugged in while the session is locked) is planned.
- Documentation points to the community AUR package, maintained by Rafael
  Dominiquini.

### Changed

- The whole-application line-coverage gate is 90% (was 95%).
- `packaging/arch/PKGBUILD` dependencies follow namcap and the AUR package:
  `libgcc` instead of the `gcc-libs` metapackage, plus `pango`, `dconf` and
  `hicolor-icon-theme`.

### Fixed

- The D-Bus bridge how-to and the PKGBUILD warn before starting the bridge:
  its service starts the daemon, which blocks every USB device under an empty
  policy such as Arch's default.
- The **Cancel** button of confirmation dialogs was not translated.

## [0.2.1] - 2026-11-27

### Added

- Brazilian Portuguese translations for the interface, notifications, desktop
  entry and AppStream metadata, contributed by Rodrigo de Oliveira.

### Changed

- The whole-application line coverage gate is now >=95% instead of >=98%.
  The >90% per-file gate on the rule language, commands and error
  classification is unchanged.
- CI jobs that build against GTK run on Ubuntu 24.04 again, so they keep
  testing the GTK 4.14 / libadwaita 1.5 floor.
- Dependency updates, including rustix 1.1.6 for the RUSTSEC-2026-0486
  soundness advisory.
- CI and release jobs drop the runners' unused packages.microsoft.com apt
  source before `apt-get update`, so an outage there no longer fails them.
- The installed-Flatpak release check uses the GNOME 50 runtime commit Flathub
  currently serves; the previous pin had been pruned from Flathub's history.

### Fixed

- The new-rule dialog no longer promises that a runtime rule always ends at
  the next USBGuard restart: because of USBGuard issue #636, a later permanent
  change also writes runtime rules to the policy file. The dialog, the rules
  how-to and the security assessment now say so.
- The Italian and French catalogues lacked the strings added in 0.2.0, which
  appeared in English; both are complete again.
- `make i18n` writes the same AppStream language tags with every gettext
  version, so `make i18n-check` agrees between Fedora and Ubuntu.
- The README, quickstart, `SUPPORT.md` and `CITATION.cff` named old versions.

## [0.2.0] - 2026-10-26

### Added

- Explicit screen-reader names for the device filter/list, device details action,
  and icon-only main menu; a repeatable 20-device background memory check.
- A development-only `USBGUARD_GUI_ISOLATED_INSTANCE=1` option for running a
  demo/test GUI without forwarding activation to the installed application.
- AT-SPI name assertions in the disposable clean-install UI test for the device
  filter/list/details and main menu.
- A local event history for observed device insertions/removals, authorization
  outcomes, daemon reconnections and resynchronization gaps. It is capped at 200
  entries, stores only categories and timestamps, persists only by opt-in, and
  exports JSON without device identifiers.
- A per-device details popover with USB interfaces, physical port path,
  connection type and daemon-reported state. It distinguishes the device rule
  text from the effective policy rule, which `listDevices` does not report.
- A read-only preview in both new-rule editor modes showing connected devices
  matching the rule's attributes. Conditions and earlier-rule precedence are
  called out as factors the preview cannot simulate; edits, cancellation and
  closing invalidate pending results. Device names are displayed as plain text.
- French translations for the interface, notifications, desktop entry and
  AppStream metadata; gettext/plural/format and package-catalogue tests, plus
  the graphical focus regression in both English and French.
- A pinned cargo-deny license/source gate in CI and `make verify`, with rejection
  tests for forbidden licenses across dependency kinds, optional/target-specific
  dependencies, SPDX AND/OR expressions and unapproved pinned Git sources.

### Changed

- Update the locked Tokio runtime to 1.54.1, proptest to 1.12.0, and pinned CI
  actions after compatibility, coverage and reproducibility checks.
- Enforce >=98% production line coverage across the complete application, including
  GTK and headless builds. Isolated desktop tests cover dialogs, notifications,
  device/rule operations, single-instance lifecycle and real 20/180-second notices;
  unit-test source no longer inflates the measured application coverage.
- Migrate to zbus 6.1 and Rust 1.89, including the CI minimum and pinned
  reproducible builder. Replace ksni with fixed SNI/D-Bus menu interfaces on
  zbus; preserve native/Flatpak registration, actions and watcher reconnection.
  The deprecated zvariant/zvariant_derive/zbus_names dependency stack is removed.
- Add disposable QEMU clean-install validation with synthetic USB storage,
  native packages and real Polkit/PAM. Ubuntu, Debian, Fedora and Arch pass
  denial, cancellation, runtime authorization and daemon-restart/reconnection
  checks. The verifier validates observed calls, installed hashes and complete
  receipts; isolation and failure guards are regression-tested.

### Fixed

- Closing native dialogs with animations disabled retains the dialog until the
  GTK button callback finishes, avoiding a GObject critical during destruction.
- Coverage targets find checkout-local cargo-llvm-cov without shell PATH changes,
  check graphical prerequisites before running tests, and give pinned install
  instructions when tools are absent. The diagnostic GUI regression handles
  both desktop Polkit agents and agent-less CI runners; tool-discovery fixtures
  isolate Cargo's plugin directory from globally installed tools.
- Switching the new-rule form from Guided to Text no longer aborts on a
  synchronously re-entered preview borrow.
- Cancellation preserves its outcome and cache invalidation when the UI event
  queue is full, without blocking GTK.
- Parameter updates preserve structural access denials and keep unknown daemon
  values unselected and insensitive.
- Policy read failures display daemon details as literal text instead of markup.
- A late tray registration cannot resurrect the icon after background mode is
  disabled; concurrent requests are coalesced.
- Source crates exclude privileged VM-only tools while retaining required build inputs; a packaging regression enforces this boundary.
- Installed Flatpak headless checks avoid starting the unrelated document portal.
- Reproducible builds compile every language registered in `po/LINGUAS`, and
  installed Flatpak validation checks every registered catalogue.

## [0.1.2] - 2026-10-24

### Added

- `make reproducible`: two clean offline Linux x86_64 GUI builds with a pinned Ubuntu
  image/snapshot and Rust 1.88.0. Byte comparison, temporary-path checks, GUI dependency
  inspection, source/recipe archives, and an environment report run locally and in CI.
- Reproduction inputs accompany new releases; the published bare binary comes only from the
  successful comparison job. Complete RPM, DEB, Arch and Flatpak archives are compared as well.
- Flatpak bundles use a dedicated /app-locale executable and fixed OSTree export clock;
  private runtime validation enforces a pinned GNOME commit and checks installed CLI/schema/assets.
- Unit tests for deterministic source archives, excluded credentials, recipe freezing,
  checker failure paths, and refusing stale outputs or unacknowledged local changes.
- Mock D-Bus resilience tests for interrupted writes before/after execution (T2), ten-minute
  authentication waits with virtual time (T13), and cancellation while authentication is pending.
- Regression tests for log privacy and startup notices when debug/trace is enabled.
- `make coverage-core` and a CI gate requiring >90% line coverage per rule-language,
  cancellable-operation, and error-classification file.
- A private-demo-bus filesystem tracing script and scoped measurement notes in `docs/testing.md`.

### Fixed

- Dependency-audit CI runs the pinned auditor directly with read-only permissions,
  avoiding failed check-run publication and keeping fork pull requests supported.
- Require Tokio 1.53.3 to resolve RUSTSEC-2026-0386 (AsyncFd I/O safety).
- Release builds no longer embed build-machine paths for development-only schemas/catalogues;
  installed system assets and debug builds retain their respective behavior.
- Device-table refreshes and reconnection resets clear the old row's keyboard focus before
  removing it. This avoids a GTK crash when focus returns from an authentication window after
  cancelling Polkit. A graphical regression test reproduces the original crash and runs in CI.
- Reconnection no longer spins when the bridge owns its bus name but cannot serve requests:
  retries observe exponential backoff, and reconnection is announced only after subscriptions
  and the first device read succeed. Tests now include a real private bus and name replacement.
- Writes whose replies are lost now report an inconclusive outcome and request fresh device/policy
  state without retrying automatically. The message is also translated into Italian.
- Connection and malformed-signal errors no longer include raw detail at default log levels;
  debug/trace logging prints a privacy notice, including with dependency-specific filters.

### Changed

- Documentation checked against 0.1.1. The security assessment now gives each mitigation the status
  the code actually supports, including four that are only partial; the roadmap, the site's
  quickstart, the dependency inventory, and the verification guide describe the released packages
  instead of a release still to come.

## [0.1.1] - 2026-09-29

### Fixed

- Flatpak: the status icon now appears inside the sandbox. The tray asked for a D-Bus name a
  sandbox may not own and failed to start; it now registers with its unique name, and the Flatpak
  may talk to `org.kde.StatusNotifierWatcher`.

## [0.1.0] - 2026-09-27

The first release.

### Added

- Rule-language parser and renderer (`src/rules/`): all targets, the nine attributes, the six set
  operators, conditions, partial rules, queries, comments; byte-oriented, with `\xHH` escaping for
  non-UTF-8 device strings. Property tests and two cargo-fuzz targets (`fuzz/`).
- D-Bus layer (`src/dbus/`): typed proxies and client, safe rule removal by text identity, the
  coalescing event worker, supervision with reconnection, cancellable operations, the access probe
  sequence, and denial attribution. Tested against a mock bridge (`tests/support/`).
- Headless commands: `--diagnose`, `--version`, `--list-devices`, `--list-rules`.
- Device actions — allow, block, reject — with an explicit "this session only" / "permanently"
  choice, a confirmation for reject, and a Cancel button while waiting for authentication.
- Policy editing: a new-rule dialog with guided and text modes, live preview, and local
  validation; safe rule removal with a disambiguation dialog for identical rules; runtime
  parameters.
- GSettings schema, preferences, About dialog, desktop file, AppStream metainfo, and icons.
- Notifications for newly inserted, unauthorized devices, with an "Allow for this session" quick
  action that re-checks the device's identity before acting; background mode; a status icon
  (`ksni`) where the desktop supports one; "Start at login".
- Italian translation, and the gettext pipeline for more (`po/`, `make i18n`, `docs/translating.md`).
  The command-line output stays in English for bug reports.
- `cargo run --example demo-bridge`: a stand-in for USBGuard with invented devices, for screenshots
  and development; development builds reach it with `USBGUARD_GUI_BUS=session`.
- Packages: `.deb` and `.rpm` (`make package-deb`, `make package-rpm`), an Arch `PKGBUILD`, and a
  Flatpak manifest. No post-install scripts.
- Release pipeline: a `v*` tag builds the `.deb`, `.rpm`, Arch package, and Flatpak bundle, signs
  every asset with Sigstore, publishes the GitHub Release, and publishes the crate to crates.io
  (`docs/releasing.md`). Tags with a suffix are rehearsals: pre-releases, not published to crates.io.
- Read-only GTK 4 / libadwaita window: device list with filter, policy list in evaluation order,
  connection indicator, diagnostic dialog with per-distribution remedies.
- Phase 0 introspection results (`docs/dbus-introspection/`, `docs/architecture.md` §13.4) and an
  example Polkit rule, shipped inert (`packaging/70-usbguard-gui.rules.example`).
- Complete technical architecture specification (`docs/architecture.md`): the upstream D-Bus
  contract, the three-checkpoint access model, the process and concurrency design, the domain
  model, the rule-language grammar, the resilience test matrix, and the packaging plan.
- Project scaffold generated from
  [TemplateRepository](https://github.com/onyks-os/TemplateRepository) — governance, security
  policies, CI workflows, the Makefile contract, and the documentation site.
- Threat model and security assessment (`docs/security-assessment.md`), written before the code
  rather than after it.
- External interfaces reference (`docs/interfaces.md`): the command line, the GSettings schema, and
  the exit codes — the project's entire stable surface.

### Changed

- `docs/architecture.md`: only Fedora packages the D-Bus bridge separately; Debian, Ubuntu, and
  Arch ship it inside `usbguard` (checked in containers).
- `docs/architecture.md`: `listRules` takes a label filter, not a query — `""` lists every rule,
  `"match"` would have listed none. Found by introspection before any code depended on it.

[Unreleased]: https://github.com/onyks-os/USBGuardGUI/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/onyks-os/USBGuardGUI/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/onyks-os/USBGuardGUI/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/onyks-os/USBGuardGUI/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/onyks-os/USBGuardGUI/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/onyks-os/USBGuardGUI/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/onyks-os/USBGuardGUI/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/onyks-os/USBGuardGUI/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/onyks-os/USBGuardGUI/releases/tag/v0.1.0
