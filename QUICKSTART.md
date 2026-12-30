# Quickstart

Get the SC/MP II emulator building and a BASIC program running in about five
minutes.

## 1. Build

Requires Rust 1.95 or later (edition 2024).

```sh
cargo build --release     # or: cargo build
```

## 2. Run

```sh
cargo run -p scmp-emu
```

The window opens with the built-in BASIC already in the ROM socket. The VDU
shows the banner and a `READY` prompt.

## 3. Type at the prompt

Click the VDU to give it the keyboard focus, then type. Every key reaches the
emulated machine as one byte.

```
READY
10 PRINT "HELLO"
20 GOTO 10
RUN
```

The program prints `HELLO` over and over. To stop it, press `Esc` (with the VDU
focused) or use `Machine > Stop program`. The VDU shows `?BREAK` and returns to
`READY`; the program is still in memory, so `LIST` shows it and `RUN` starts it
again.

## 4. A first program

```
10 FOR I=1 TO 10
20 PRINT I;" SQUARED IS ";I*I
30 NEXT I
40 END
RUN
```

Also try `LIST` to list the program, `NEW` to empty it, and `CLS` to clear the
screen.

## 5. Save and load

Programs are saved and loaded as ASCII program text on the host's disk.

- `File > Save program` writes the program in the machine to a file.
- `File > Open program` offers a file's bytes to BASIC, so `LOAD` reads it.

From BASIC, `SAVE` streams the program to the host and `LOAD` reads it back.
Writes go through `craft-atomic`, so a failed save cannot truncate the previous
file.

## 6. Stop, pause and reset

| Action | What it does |
| --- | --- |
| `Esc` (VDU focused) | Stop the running BASIC program with `?BREAK` |
| `Machine > Stop program` | Same as `Esc` |
| `Machine > Pause / Run` | Stop or restart the emulated clock |
| `Machine > Reset` | Reset the processor and the machine |

`Pause` stops the clock, not the program: the program resumes where it left off
when the clock runs again. `Stop program` ends the program itself.

## 7. Change the RAM size

`Machine` offers the RAM size in whole 1 KiB pages, from 1 to 64 KiB. Changing
it rebuilds the machine from reset.

The built-in BASIC needs at least 4 KiB of RAM, because its ROM is two 4 KiB
pages and its program area starts at `0x2100`.

## 8. Use your own NIBL ROM

The original National Semiconductor NIBL ROM is copyrighted and is **not**
included. If you have a NIBL image, point the emulator at it (`Machine`
panel / settings: ROM path).

A NIBL ROM uses none of the memory-mapped VDU registers. Instead it bit-bangs a
10-bit asynchronous serial frame on the SC/MP's Flag 0 output and reads it back
on Sense B. The emulator models the far end of that wire at bit level and feeds
those bytes to the same terminal and keyboard, so the window and keyboard work
the same way.

A 4 KiB NIBL image leaves RAM at `0x1000`, the layout NIBL expects.

## 9. Check everything

```sh
cargo fmt --check
cargo clippy --all-targets
cargo nextest run
cargo audit
```

## Next steps

- `docs/scmp-ii-isa.md` - the SC/MP II instruction set the core implements.
- `docs/nibl-system-notes.md` - how a NIBL system is laid out in memory.
- `SPEC.md` - the full specification, including the memory map and the
  built-in BASIC's statements and error reports.
