# SC/MP II Emulator - Specification

Version 0.1.1. This is the master specification for the emulator: what the
emulated machine is, what the application does, and what it deliberately does
not do.

## 1. Scope

An emulator for the National Semiconductor **SC/MP II (INS8060)** processor with
a virtual **VDU**, a **BASIC** interpreter running inside the emulated processor,
and a way of saving and loading BASIC programs on the host's disk.

Out of scope: cycle-accurate timing at the instruction level, tape or cassette
emulation, multi-user or networked operation, and the distribution of the
original National Semiconductor NIBL ROM, which is copyrighted.

## 2. Processor core (`scmp-core::cpu`)

The core implements the full SC/MP II instruction set (see
`docs/scmp-ii-isa.md`).

- All 256 opcodes.
- Four 16-bit pointer registers `P0`-`P3`; `P0`-`P2` are 12-bit (address within
  the current 4 KiB page), `P3` is the 16-bit program counter.
- The 12-bit pointer page rule: memory operands resolve within the page of the
  pointer used.
- The `0x80` displacement marker: when the low byte of an immediate displacement
  has bit 7 set, the displacement is taken from extension register `E`, so `E`
  acts as an index register.
- Auto-indexing: pre-decrement and post-increment on memory operand forms.
- Status register: carry, overflow, sense inputs, flag outputs, and the interrupt
  enable bit.
- Serial `SIO` shift instruction, `HALT`, and the delay/counter instructions.
- Every instruction advances the CPU's microcycle counter, which is what the
  serial line is timed against.

## 3. Machine (`scmp-core::machine`)

- **Memory map**

  | Address range | Contents |
  | --- | --- |
  | `0x0000`..ROMSIZE | ROM window |
  | ROMSIZE..ROMSIZE+ram_bytes | RAM, sized by the settings value |
  | `0xF000`..`0xF0FF` | I/O page: 32 device registers, 224 bytes scratch RAM |

- **ROM window**: the smallest power of two that holds the ROM image, never less
  than 4 KiB. A 4 KiB NIBL image leaves RAM at `0x1000`; the 8 KiB built-in BASIC
  leaves RAM at `0x2000`.
- **RAM size**: 1 to 64 KiB in whole 1 KiB pages, taken from settings. Changing it
  rebuilds the machine from reset.
- **I/O page**: a 32-byte device window followed by scratch RAM. The device window
  is 32 bytes so the program store registers at `0xF010` are reachable.

### I/O page registers

| Address | Register |
| --- | --- |
| `0xF000` | VDU data: a character written here goes to the terminal |
| `0xF001` | VDU control: bit 0 clears the screen, bit 1 homes the cursor |
| `0xF002` | VDU status: bit 0 set while a keyboard byte is waiting |
| `0xF003` | VDU keyboard: next byte, 0 when none is waiting |
| `0xF004` | VDU cursor column (read/write) |
| `0xF005` | VDU cursor row (read/write) |
| `0xF006` | Break: the host sets it, reading clears it |
| `0xF010` | Program store command: 1 save, 2 load, 3 end |
| `0xF011` | Program store data |
| `0xF012` | Program store status: bit 0 ready, bit 1 end of file, bit 2 error |

## 4. VDU (`scmp-core::vdu`)

- 16 rows by 64 columns, the geometry of the period Elekterminal.
- Written through the memory-mapped registers above.
- Handles carriage return, line feed, backspace and form feed, scrolls at the
  bottom row, and wraps at column 64.
- Keyboard input is a byte queue; the host pushes keys and the guest reads them.
- The break register (`0xF006`) is a host-to-guest one-shot flag.

## 5. Serial line (`scmp-core::serial`)

For a NIBL ROM supplied by the operator, which uses none of the memory-mapped
registers:

- A 10-bit asynchronous frame: one start bit, eight data bits least-significant
  first, one stop bit.
- Sent by bit-banging Flag 0 and read back on Sense B.
- The far end of the wire is modelled at bit level and timed by the processor's
  microcycle counter.
- Bytes reaching the far end go to the same VDU terminal and keyboard.

## 6. Program store (`scmp-core::tape`)

A byte stream the host turns into a file:

- The guest issues commands (save, load, end) and moves bytes through the data
  register and status bits.
- The host loads the file's bytes so the guest can read them and collects the
  bytes the guest writes.
- The app writes the collected bytes to disk atomically through
  `craft-atomic`.

## 7. Assembler (`scmp-core::asm`)

- Two-pass SC/MP assembler, used at start-up to build the built-in ROM from
  `crates/core/rom/basic.asm`.
- Supports labels, expressions, and page-relative jumps.
- Refuses an item that would straddle a 4 KiB page boundary, and widens a branch
  whose target is out of page range to a 16-bit `call` sequence.
- Pseudo-instructions for working around the single return register `P3`:
  `call`, `ret`, `lp1`, `savep3`, `loadp3`.

## 8. Built-in BASIC (`crates/core/rom/basic.asm`)

A clean-room SC/MP II BASIC, assembled at start-up and run on the emulated
processor. It is two 4 KiB pages; control passes between them only through
`call`. It needs at least 4 KiB of RAM.

- **Data**: 16-bit signed integers; 26 variables `A`-`Z`.
- **Expressions**: `+ - * /`, parentheses, unary minus, and the comparisons
  `= <> < > <= >=`, evaluated by a shunting-yard pass using a value stack and an
  operator stack in the I/O page scratch RAM.
- **Lines**: numbers 1 to 32767, several statements per line separated by `:`.
- **Statements**: `PRINT`, `LET` and bare assignment, `IF expr THEN statement`,
  `GOTO`, `GOSUB`, `RETURN`, `FOR v=a TO b [STEP c]`, `NEXT v`, `INPUT v`,
  `REM`, `END`, `NEW`, `CLS`, `LIST [n]`, `RUN`, `SAVE`, `LOAD`.
- **Errors**: `?SNTX`, `?NOGO`, `?DIV0`, `?NEXT`, `?RTRN`, `?AREA`, each
  returning to the prompt.
- **Break**: `?BREAK` stops a running program - including one looping on `GOTO`
  or parked in `INPUT` - and returns to `READY` leaving the program in memory.
  The BASIC polls the break register once per statement and inside the `getc`
  wait loop.
- **Storage layout**: input buffer at `0x2000`, program from `0x2100` as records
  of `[length, number high, number low, text, 0]` ended by a zero length,
  workspace in scratch RAM from `0xF020` to `0xF0DF`.

## 9. Desktop application (`scmp-emu`)

Built on egui and the storytold craft-libs (`craft-ui`, `craft-settings`,
`craft-atomic`, `craft-quit`).

- **Menu bar**: `File` (open a program into BASIC, save the program out, quit),
  `Machine` (run/pause, reset, stop the running program, choose the RAM size),
  `View` (show or hide the machine panel).
- **Machine panel**: the emulated clock, the ROM in the socket, the program file,
  the ROM path, and the processor registers.
- **VDU view**: custom-painted 16 x 64 grid, click to take keyboard focus; every
  key is delivered to the machine as a byte. The glyphs are drawn at half the
  cell size, which leaves the spacing the period terminal had. `Esc` stops the
  running BASIC program.
- **Status bar**: run state, program counter, RAM size, cycles run, and the last
  message.
- **Settings** (`craft-settings`): RAM size and ROM path, persisted between runs.
- **Program files**: saved and loaded as ASCII program text through
  `craft-atomic`.

## 10. Tests

All tests live in `crates/core/tests/` as one `all` target (`autotests = false`),
run with `cargo nextest`:

- `test_builtin_rom.rs` - the ROM boots, prints its banner, echoes a typed line,
  handles carriage return and backspace.
- `test_basic.rs` - the BASIC language: expressions, variables, control flow,
  `FOR..NEXT`, `INPUT`, `LIST`, `NEW`, `SAVE`/`LOAD`, the error reports, and the
  break behaviour.
- `test_sizes.rs` - the built-in ROM fits its window.

## 11. Quality gates

- `cargo fmt --check`
- `cargo clippy --all-targets` (workspace lints: `unsafe_code = "forbid"`,
  `cognitive_complexity`, `too_many_arguments` and `wildcard_imports` denied)
- `cargo nextest run`
- `cargo audit`

## 12. Non-goals

- Distributing a NIBL ROM image. The emulator only provides the socket; the
  operator supplies the image.
- Emulating cassette tape hardware or the physical Elekterminal.
- A TUI. The only front end is the egui desktop application.
