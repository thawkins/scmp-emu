# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.2] - 2026-12-30

### Added

- `docs/howtos/BASIC.md`, a manual for the built-in BASIC: all 17 keywords, the
  operator set and its precedence (there are no built-in functions), the seven
  error reports and every workspace limit, each taken from
  `crates/core/rom/basic.asm`.

## [0.1.1] - 2026-12-30

The first tagged release. Everything recorded under 0.1.0 below is included;
that version was never tagged.

### Added

- Documentation set: `SPEC.md` (the master specification), `QUICKSTART.md`,
  `STATS.md` (project statistics) and this `CHANGELOG.md`.

## [0.1.0] - 2026-12-30

### Added

#### 7bab865 - Halve the VDU glyphs and let a running BASIC program be stopped

- Break register at `0xF006`: the host sets it and the ROM clears it on reading.
- The built-in BASIC polls the break register once per statement and inside the
  `getc` wait loop, so a break also ends an `INPUT` prompt.
- A break prints `?BREAK` and returns to the `READY` prompt, leaving the program
  in memory.
- `Esc` while the VDU has keyboard focus, and `Machine > Stop program`, trigger a
  break.

#### 6be56c8 - Built-in BASIC: an SC/MP II interpreter in the ROM

- Integer BASIC in the built-in ROM: line entry into a record list,
  `LIST`/`NEW`/`RUN`, `PRINT` with string literals and expressions, `LET` and
  bare assignment, `IF..THEN`, `GOTO`, `GOSUB`/`RETURN`, `FOR..NEXT` with `STEP`,
  `INPUT`, `REM`, `END`, `CLS` and `SAVE`/`LOAD` over the program store.
- 16-bit signed expression evaluation by a shunting-yard pass (value stack and
  operator stack in the I/O page scratch RAM) with `+ - * /`, unary minus,
  parentheses and the comparisons `= <> < > <= >=`.
- Errors `?SNTX`, `?NOGO`, `?DIV0`, `?NEXT`, `?RTRN` and `?AREA`, each returning
  to the prompt.
- The ROM is two 4 KiB pages because the SC/MP program counter wraps inside its
  page; control crosses between them through `call` (16-bit `P3`).
- Assembler: refuses an item that would straddle a page boundary, widens a branch
  whose target is out of page range to a 16-bit `call` sequence, and understands
  the `call`/`ret`/`lp1`/`savep3`/`loadp3` pseudo-instructions.
- The ROM socket size follows the image: a 4 KiB NIBL image leaves RAM at
  `0x1000`, the 8 KiB built-in BASIC leaves RAM at `0x2000`.

### Fixed

#### 6be56c8 - Built-in BASIC: an SC/MP II interpreter in the ROM

- The I/O page's device window is 32 bytes, so the program store registers at
  `0xF010` are reachable.
- The machine's memory map uses the configured ROM window rather than a fixed
  4 KiB.

#### 424d62e - Initial SC/MP II emulator: core, VDU, program store and egui app

- Initial release:
  - SC/MP II (INS8060) core: all 256 opcodes, the 12-bit pointer page rule, the
    `0x80` displacement marker taking its offset from `E`, auto-indexing with
    pre-decrement and post-increment, the status register bits and `SIO`.
  - Machine with a configurable RAM size (1 to 64 KiB in 1 KiB pages), a ROM
    socket, and an I/O page with a 16 x 64 VDU, keyboard register and
    byte-stream program store.
  - Bit-level model of the NIBL serial wire on Flag 0 / Sense B, timed by the
    processor's microcycle counter.
  - Clean-room assembler and the initial line-monitor ROM
    (`crates/core/rom/basic.asm`).
  - egui desktop app on the storytold craft-libs: menu bar, custom-painted VDU
    taking keyboard focus, machine panel and status bar.

[0.1.2]: https://github.com/thawkins/scmp-emu/releases/tag/v0.1.2
[0.1.1]: https://github.com/thawkins/scmp-emu/releases/tag/v0.1.1
[0.1.0]: https://github.com/thawkins/scmp-emu/releases/tag/v0.1.0
