# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0](https://codeberg.org/wvhulle/bootvine/compare/v0.4.0...v0.5.0) - 2026-12-16

### Added

- detect nixos specialisation generations

### Changed

- [**breaking**] keep init-system code in the init crates behind one trait
- keep the specialisation inside the booted generation
- name where the system name comes from
- draw with whole glyph tiers instead of per-symbol fallbacks
- no raw escape sequences in strings
- use ratatui layout where possible instead of raw in arithmetic

### Fixed

- skip bootvine.service once the boot finished so kmscon leaves the monitors alone
- shutdown screen not showing
- [**breaking**] completely handover choice of colors or theme to the terminal running the screen

## [0.4.0](https://codeberg.org/wvhulle/bootvine/compare/v0.3.0...v0.4.0) - 2026-12-11

### Added

- [**breaking**] open libfontconfig from BOOTVINE_FONTCONFIG_LIBRARY and stop on a broken terminal font
- [**breaking**] return service manager errors instead of falling back

### Changed

- [**breaking**] split the screen state into components that update and view themselves
- share the glyph table and pass it with the colors as the screen look
- name the fields of the screen components after what they hold
- build the boot tree from stage and unit nodes
- describe health findings as typed facts instead of text
- [**breaking**] install, uninstall and check health through the service manager

### Fixed

- [**breaking**] stop on a config file that cannot be read
- propagate cleanup errors and keep the cause when both fail
- [**breaking**] fail on unexpected systemd connection errors and guard the conventions

### Testing

- check what users see instead of internals

## [0.3.0](https://codeberg.org/wvhulle/bootvine/compare/v0.2.0...v0.3.0) - 2026-12-06

### Added

- pick the kmscon font files for the initrd with bootvine copy-font-files
- [**breaking**] colour the screen with base16 themes through semantic colour names

### Fixed

- stop debug builds from panicking on the flag-only arguments
- log panics to the journal, also under kmscon

### Testing

- remove tests that cannot fail or repeat another test

## [0.2.0](https://codeberg.org/wvhulle/bootvine/compare/v0.1.7...v0.2.0) - 2026-12-02

### Changed

- [**breaking**] carry typed errors instead of strings to the end of the watch
- [**breaking**] name states with enums instead of bools and Options
- [**breaking**] return watch errors from the screen loop instead of through its model
- [**breaking**] poll the inputs in one place, without boxes, channels or a status thread
- drop loops, tuples, trivial helpers and file-wide suppressions

### Fixed

- pass on errors that were dropped or overwritten
- make the terminal raw again after PID 1 resets it in the real root
- end the hand-over under kmscon when a display manager takes the console

### Testing

- name VM checks after the flow and the machine it runs on

## [0.1.7](https://codeberg.org/wvhulle/bootvine/compare/v0.1.6...v0.1.7) - 2026-12-01

### Added

- warn when the kmscon font lacks Nerd Font glyphs

### Documentation

- lead with the console look and give kmscon its own page

## [0.1.6](https://codeberg.org/wvhulle/bootvine/compare/v0.1.5...v0.1.6) - 2026-11-28

### Added

- run bootvine inside kmscon with fontconfig glyph probing
- follow services.kmscon in the NixOS module and record kmscon renders
- prettier colors and lines

### CI

- fix automated recordings

### Changed

- tidy up font config

### Fixed

- luks unlock prompt with kmscon and more nerd glyphs

## [0.1.5](https://codeberg.org/wvhulle/bootvine/compare/v0.1.4...v0.1.5) - 2026-11-23

### Added

- build without libdbus or libsystemd headers
- read the journal without libsystemd
- add bootvine health to check the install, the initramfs and this boot's run

### Changed

- read the journal with sdjournal
- follow the error, option, tuple and iterator conventions in the zbus and journal code

### Documentation

- improve phrasing
- give each operating system its own install and configuration page

### Fixed

- keep systemd's status output silenced until the shutdown screen
- report errors that were silently discarded
- start after dracut-cmdline-ask so its console prompt is not blocked
- retry the switch to the own console until the kernel completes it

## [0.1.4](https://codeberg.org/wvhulle/bootvine/compare/v0.1.3...v0.1.4) - 2026-11-13

### Added

- show a summary of errors before handing over to emergency or rescue mode
- support OpenRC behind one ServiceManager trait
- support Nix users without flakes

### Changed

- repaint on writes to the console instead of on timers
- run the screen as an Elm application
- split into bootvine-screen, bootvine-systemd-link and bootvine
- use more enums instead of bools

### Fixed

- hand over to the emergency shell when needed
- crash explicitly instead of silently ignoring errors
- bootvine shows up too late during shutdown
- auto-login as root to the demonstration VM

### Build

- publish bootvine-screen and bootvine-systemd-link with bootvine

### Miscellaneous

- update tokio from yanked 1.54.0 to 1.54.1
- update Cargo.lock dependencies

## [0.1.3](https://codeberg.org/wvhulle/bootvine/compare/v0.1.2...v0.1.3) - 2026-11-05

### Fixed

- do not report collected systemd jobs as failed
- keep systemd status off the display manager until the boot finishes

## [0.1.2](https://codeberg.org/wvhulle/bootvine/compare/v0.1.1...v0.1.2) - 2026-11-02

### Added

- show the kernel's image loading progress while resuming from hibernation
- say when the screen is waiting for the system manager

### Changed

- reduce screen spacing to a small named set and declarative layouts

### Fixed

- repaint the whole screen while the root switches
- finish console setup before resuming from hibernation

## [0.1.1](https://codeberg.org/wvhulle/bootvine/compare/v0.1.0...v0.1.1) - 2026-10-30

### Changed

- read the release environment from the crate build and generate the sample machine apps
- keep recordings on an orphan branch

## [0.1.0](https://codeberg.org/wvhulle/bootvine/releases/tag/v0.1.0) - 2026-10-25

### Added

- follow shutdowns on the boot console
- font-aware glyphs, quieter tree and timeline
- support luks
- better tree view
- show the demo passphrase and say when an answer was wrong
- print the version with --version
- animate at 60 fps with timers in hundredths and bars that grow by eighths
- move install commands from xtask into clap subcommands
- show timeout timer

### Build

- raise MSRV to 1.91 for const Duration::from_mins
- shrink the release binary from 2.82 MB to 1.74 MB
- add tokio and futures for the stream loop

### Changed

- reduce polling
- build graph first and then render
- give modules descriptive names
- build the waiting graph once with petgraph
- fit and fold the waiting forest in the view
- split model and view into files under 500 lines
- decide phase, milestones and quit keys once
- keep unit timestamps as one Activity
- derive errors with thiserror
- group modules by data-flow stage behind a thin main
- parse systemd state strings at the bus boundary
- parse systemd strings with serde_plain
- reorganise flake, tests and repo tasks
- drive the spinner by time instead of frame count
- drive the watch loop with async streams in the Elm style

### Documentation

- compact README, move workflow to CONTRIBUTING
- add boot screenshots
- GIFs and install steps
- automate gif generation
- improve documentation of settings using a subcommand
- add metadata for crates.io

### Fixed

- stand down when started after boot finished
- separation of tree and timeline
- arrow glyph
- add luks prompt to fix broken on external keyboard
- shutdown
- make prompt LUKS more visible
- passing control to display manager too early
- add license
- animation timeline loops
- handover too early
- yield the console once the display manager starts
- deal with scripted initrd changes in nixos unstable
- Ubuntu bugs

### Miscellaneous

- upgrade inputs
- set initial version 0.1.0

### Other

- live systemd boot dependency tree on a dedicated VT
- libdbus feed thread, dedicated VT, stage sections, bead timeline, demo example
- single-threaded feed, Duration timestamps, fields over getters, jiff formatting
- portable unit, dracut and mkinitcpio hooks, self-quieting console, minimal NixOS module
- palette options, finished-run timeline, readable unit names, repaint on reconnect, handover frame
- rename boot-tree to bootvine

### Performance

- small improvements
- reach each sibling once when nesting waiting units
- await systemd replies instead of blocking the screen
- rebuild the waiting tree only when the boot changed
- repaint the whole console only when something disturbed it

### Testing

- shutdown demo
- share boot fixtures between model and view tests
- measure the cost of one boot frame
