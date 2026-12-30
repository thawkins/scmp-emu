# Project Statistics

Generated at commit `7bab865` (2026-12-30), version 0.1.1.

## Source size

| Area | Files | Lines |
| --- | ---: | ---: |
| `crates/core/src` (emulator core) | 9 | 3,354 |
| `crates/core/tests` (integration tests) | 4 | 313 |
| `crates/app/src` (egui application) | 3 | 745 |
| **Rust total** | **16** | **4,412** |
| `crates/core/rom/basic.asm` (SC/MP assembly, not Rust) | 1 | 2,494 |

Largest source files:

| File | Lines |
| --- | ---: |
| `crates/core/src/asm.rs` | 904 |
| `crates/core/src/cpu.rs` | 776 |
| `crates/core/src/machine.rs` | 585 |
| `crates/app/src/main.rs` | 441 |
| `crates/core/src/vdu.rs` | 315 |
| `crates/core/src/serial.rs` | 303 |

## Tests

| Test file | Tests |
| --- | ---: |
| `crates/core/tests/test_basic.rs` | 23 |
| `crates/core/tests/test_builtin_rom.rs` | 4 |
| `crates/core/tests/test_sizes.rs` | 1 |
| **Total** | **28** |

Tests run with `cargo nextest`; `crates/core` uses one `all` target
(`autotests = false`).

## Documentation

| File | Lines |
| --- | ---: |
| `README.md` | 148 |
| `docs/craft-libs-usage.md` | 1,719 |
| `docs/nibl-system-notes.md` | 797 |
| `docs/scmp-ii-isa.md` | 192 |
| `SPEC.md` | 181 |
| `QUICKSTART.md` | 112 |
| `CHANGELOG.md` | 66 |
| `STATS.md` | 73 |

## Dependencies

| Metric | Value |
| --- | ---: |
| Locked packages in `Cargo.lock` | 422 |
| Direct dependencies (`scmp-core`) | 0 |
| Direct dependencies (`scmp-emu`) | 9 (of which 4 are `craft-*` crates) |
| Git-pinned dependencies | craft-libs (1 rev), storytold egui fork (1 rev), storytold winit fork (1 rev) |
| `cargo audit` vulnerabilities | 0 |
| `cargo audit` unmaintained warnings | 3 (`zbus_names`, `zvariant`, `zvariant_derive`) |

## Commits

| Metric | Value |
| --- | ---: |
| Commits (whole history) | 3 |
| First commit | `424d62e` - Initial SC/MP II emulator |
| Latest commit | `7bab865` - Halve the VDU glyphs and let a running BASIC program be stopped |

## Toolchain

- Rust 1.95 minimum (edition 2024); built and tested with rustc 1.101.0.
- Workspace crates: `scmp-core`, `scmp-emu`.
