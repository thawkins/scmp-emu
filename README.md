# SC/MP II Emulator

An emulator for the National Semiconductor **SC/MP II (INS8060)** with a
virtual **VDU**, a **NIBL**-style BASIC running inside the emulated processor,
and a means of saving and loading BASIC programs on the host's disk.

The desktop application is built on [egui] and the
[storytold craft-libs](https://github.com/storytold/craft-libs) (`craft-ui`,
`craft-settings`, `craft-atomic`, `craft-quit`).

## What it does

* **SC/MP II (INS8060) processor** - all 256 opcodes, the 12-bit pointer page
  rule, the `0x80` displacement marker that takes the offset from `E`,
  auto-indexing with pre-decrement and post-increment, the serial `SIO`
  instruction, the flag outputs and sense inputs, and `HALT`. See
  [`docs/scmp-ii-isa.md`](docs/scmp-ii-isa.md).
* **Variable RAM, up to 64 KiB** - the RAM size is a settings value (1 to 64
  KiB in whole 1 KiB pages). The machine is rebuilt from reset when it changes.
* **Virtual VDU** - a 16 x 64 character terminal, the geometry of the Elekterminal
  that period NIBL users ran their machines on. The built-in ROM writes to it
  through memory-mapped registers; a supplied NIBL ROM reaches the same terminal
  through the bit-banged serial line on Flag 0 / Sense B.
* **Program files on disk** - BASIC programs are saved and loaded as ASCII
  program text, written atomically through `craft-atomic`.
* **Built-in ROM** - a clean-room SC/MP II ROM assembled at start-up from the
  SC/MP assembly source in `crates/core/rom/basic.asm` by this project's own
  assembler. The original National Semiconductor NIBL ROM is copyrighted and is
  **not** included; you can point the emulator at a NIBL image you supply.

## Build and run

```sh
cargo build --release     # or: cargo build
cargo run -p scmp-emu
```

Requirements: Rust 1.95 or later (edition 2024). The Craft UI libraries are
pinned to one `rev` of `storytold/craft-libs` in the root `Cargo.toml`, together
with the `storytold/egui` fork it is built on.

## Using the window

| Area | What it does |
| --- | --- |
| **Menu bar** | `File`: open a program into BASIC, save the program out, quit. `Machine`: run/pause, reset, choose the RAM size. `View`: show or hide the machine panel. |
| **Machine panel** | The emulated clock, the ROM in the socket, the program file, the ROM path, and the processor registers. |
| **VDU** | Click it to give it the keyboard focus, then type. The emulated machine receives every key as a byte. |
| **Status bar** | Run state, program counter, RAM size, cycles run, and the last message. |

## Memory map

| Address range | Contents |
| --- | --- |
| `0x0000`..`0x0FFF` | The 4 KiB ROM socket: the built-in BASIC or a NIBL image you supply |
| `0x1000`..`0x1000 + ram_bytes` | RAM, sized by the settings value |
| `0xF000`..`0xF0FF` | The I/O page: sixteen device registers and 240 bytes of scratch RAM |

### I/O page registers

| Address | Register |
| --- | --- |
| `0xF000` | VDU data: a character written here goes to the terminal |
| `0xF001` | VDU control: bit 0 clears the screen, bit 1 homes the cursor |
| `0xF002` | VDU status: bit 0 is set while a keyboard byte is waiting |
| `0xF003` | VDU keyboard: reads the next byte, 0 when none is waiting |
| `0xF004` | VDU cursor column (read/write) |
| `0xF005` | VDU cursor row (read/write) |
| `0xF010` | Program store command: 1 save, 2 load, 3 end |
| `0xF011` | Program store data |
| `0xF012` | Program store status: bit 0 ready, bit 1 end of file, bit 2 error |

A NIBL ROM uses none of these: it bit-bangs a 10-bit asynchronous serial frame
(one start bit, eight data bits least-significant first, one stop bit) on the
SC/MP's Flag 0 output and reads it back on Sense B. The emulator models the far
end of that wire at bit level, timed by the processor's microcycle counter, and
feeds those bytes to the same terminal and keyboard.

## Repository layout

```
crates/core   scmp-core: processor, machine, VDU, serial line, program store,
              assembler and the ROM source
crates/app    scmp-emu: the egui application
docs/         the SC/MP II instruction set, the NIBL system notes and the
              craft-libs usage guide
```

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test
```

## Licence

MIT OR Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.

The NIBL ROM binary is not included and remains the property of its owners;
supply your own image if you want to run NIBL.

[egui]: https://github.com/emilk/egui
