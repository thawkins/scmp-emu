# SC/MP II (INS8060) instruction set reference

This is the reference the emulator in `crates/core/src/cpu.rs` is written
against. Sources are listed at the end; where the sources disagreed, the choice
is stated.

## Registers

| Register | Width | Notes |
| --- | --- | --- |
| `ACC` | 8 bit | The accumulator |
| `E` | 8 bit | The extension register, only reached through the `0x40`-`0x7F` group, `XAE`, and `SIO`. It also supplies a displacement when an instruction's displacement byte is `0x80` |
| `P0`..`P3` | 16 bit | Four pointer registers. `P0` is the program counter |
| `SR` | 8 bit | The status register (below) |

### The status register

| Bit | 7 | 6 | 5 | 4 | 3 | 2 | 1 | 0 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| | CY/L | OV | Sense B | Sense A | IE | F2 | F1 | F0 |

* **CY/L** (bit 7) - the carry/link flag, set and cleared by `SCL`/`CCL` and by
  the arithmetic instructions.
* **OV** (bit 6) - signed overflow.
* **Sense A / Sense B** (bits 4, 5) - the sense input pins. They are read-only:
  `CSA` copies the whole status register into `ACC`, and `CAS` leaves bits 4 and
  5 untouched.
* **IE** (bit 3) - interrupt enable, set by `IEN` and cleared by `DINT`.
* **F2, F1, F0** (bits 2..0) - the three flag output pins. `CAS` drives them from
  the accumulator. Period NIBL software bit-bangs its terminal on **F0** and
  reads it back on **Sense B**.

All registers are 0 after reset except `SR`, which comes up with Sense B high
(the idle mark level of a serial line).

## Addressing

Every pointer register is 16 bits, but the processor only changes its **low 12
bits**: displacement, increment and decrement wrap inside the pointer's 4 KiB
page. That is why a program running off the end of its page reappears at the
start of the same page, and why `XPAH`/`XPAL` are the only way to change the
page nibble.

A memory-reference instruction carries its displacement in a second byte, read
as a signed 8-bit value:

* `0x00`..`0x7F` - a displacement of `0` to `+127`.
* `0x81`..`0xFF` - a displacement of `-127` to `-1`.
* `0x80` - **not** `-128`: the displacement is taken from the `E` register
  instead. This is how a displacement outside the +/-127 range is reached.

| Form | Syntax | Effective address |
| --- | --- | --- |
| Indexed | `disp(Px)` | `(Px + disp) & 0x0FFF`, in `Px`'s page |
| Auto-indexed, `disp` negative | `@disp(Px)` | `Px` is decremented by `disp` first, then used |
| Auto-indexed, `disp` zero or positive | `@disp(Px)` | `Px` is used, then incremented by `disp` |
| PC-relative (a jump) | `JMP disp` | `P0` after the displacement byte, plus `disp` |
| Immediate | `LDI data` | no address; the second byte is the data |

Because the immediate forms of `LD`, `AND`, `OR`, `XOR`, `DAD`, `ADD` and `CAD`
are encoded as the auto-index form with `P0`, auto-indexing on `P0` does not
exist for those mnemonics.

## Opcode map

`PTR` is the two low bits of the opcode when they select a pointer register.
`ALU` selects the operation in the memory-reference group.

### `0x00`..`0x0F` - control, status and shifts

| Opcode | Mnemonic | Bytes | Operation |
| --- | --- | --- | --- |
| `0x00` | `HALT` | 1 | Stop the processor |
| `0x01` | `XAE` | 1 | `ACC` <-> `E` |
| `0x02` | `CCL` | 1 | `CY/L` <- 0 |
| `0x03` | `SCL` | 1 | `CY/L` <- 1 |
| `0x04` | `DINT` | 1 | `IE` <- 0 |
| `0x05` | `IEN` | 1 | `IE` <- 1 |
| `0x06` | `CSA` | 1 | `ACC` <- `SR` (refreshing the sense bits from the pins) |
| `0x07` | `CAS` | 1 | Writable `SR` bits <- `ACC`; the flag outputs drive F2..F0; sense bits unaffected |
| `0x08` | `NOP` | 1 | - |
| `0x19` | `SIO` | 1 | `SOUT` <- `E0`; `E0..6` <- `E1..7`; `E7` <- `SIN` |
| `0x1C` | `SR` | 1 | `ACC` >>= 1, zero filled |
| `0x1D` | `SRL` | 1 | `ACC` >>= 1, `CY/L` into bit 7 |
| `0x1E` | `RR` | 1 | Rotate `ACC` right one bit |
| `0x1F` | `RRL` | 1 | Rotate `ACC` right through `CY/L` |

### `0x30`..`0x3F` - pointer registers

| Opcode | Mnemonic | Bytes | Operation |
| --- | --- | --- | --- |
| `0x30` + PTR | `XPAL Px` | 1 | `ACC` <-> low byte of `Px` |
| `0x34` + PTR | `XPAH Px` | 1 | `ACC` <-> high byte of `Px` |
| `0x3C` + PTR | `XPPC Px` | 1 | `P0` <-> `Px` (the subroutine return convention uses `P3`) |

### `0x40`..`0x7F` - accumulator and `E`

| Opcode | Mnemonic | Bytes | Operation |
| --- | --- | --- | --- |
| `0x40` | `LDE` | 1 | `ACC` <- `E` |
| `0x50` | `ANE` | 1 | `ACC` &= `E` |
| `0x58` | `ORE` | 1 | `ACC` |= `E` |
| `0x60` | `XRE` | 1 | `ACC` ^= `E` |
| `0x68` | `DAE` | 1 | Decimal add `ACC` + `E` + `CY/L` |
| `0x70` | `ADE` | 1 | Binary add `ACC` + `E` + `CY/L` |
| `0x78` | `CAE` | 1 | `ACC` + complement of `E` + `CY/L` |
| `0x8F` | `DLY` | 1 | Delay 13 to 131593 microcycles; `ACC` <- `0xFF` |

### `0x90`..`0x9F` - jumps

| Opcode | Mnemonic | Bytes | Operation |
| --- | --- | --- | --- |
| `0x90` + PTR | `JMP disp` | 2 | `P0` <- `Px + disp` (same page) |
| `0x94` + PTR | `JP disp` | 2 | Jump if `ACC` >= 0 |
| `0x98` + PTR | `JZ disp` | 2 | Jump if `ACC` = 0 |
| `0x9C` + PTR | `JNZ disp` | 2 | Jump if `ACC` != 0 |

The displacement byte is consumed whether or not the branch is taken.

### `0xA0`..`0xBF` - memory increment and decrement

| Opcode | Mnemonic | Bytes | Operation |
| --- | --- | --- | --- |
| `0xA8` + PTR | `ILD disp(Px)` | 2 | `(addr)` <- `(addr)` + 1; `ACC` <- the result |
| `0xB8` + PTR | `DLD disp(Px)` | 2 | `(addr)` <- `(addr)` - 1; `ACC` <- the result |

### `0xC0`..`0xFF` - memory reference

Bits 5..3 select `ALU`; bit 2 set means auto-indexed; when bits 2..0 are `100`
the instruction is the immediate form.

| ALU | Indexed (`base + PTR`) | Auto-indexed (`base + 4 + PTR`) | Immediate |
| --- | --- | --- | --- |
| 000 | `0xC0` `LD disp(Px)` | `0xC4` `LD @disp(Px)` | `0xC4` `LDI data` |
| 001 | `0xC8` `ST disp(Px)` | `0xCC` `ST @disp(Px)` | - |
| 010 | `0xD0` `AND disp(Px)` | `0xD4` `AND @disp(Px)` | `0xD4` `ANI data` |
| 011 | `0xD8` `OR disp(Px)` | `0xDC` `OR @disp(Px)` | `0xDC` `ORI data` |
| 100 | `0xE0` `XOR disp(Px)` | `0xE4` `XOR @disp(Px)` | `0xE4` `XRI data` |
| 101 | `0xE8` `DAD disp(Px)` | `0xEC` `DAD @disp(Px)` | `0xEC` `DAI data` |
| 110 | `0xF0` `ADD disp(Px)` | `0xF4` `ADD @disp(Px)` | `0xF4` `ADI data` |
| 111 | `0xF8` `CAD disp(Px)` | `0xFC` `CAD @disp(Px)` | `0xFC` `CAI data` |

`CAD` adds the complement of its operand with the carry link, so `SCL; CAD x`
subtracts `x`.

## Flags

* `ADD`, `ADI`, `ADE`, `CAD`, `CAI`, `CAE` set `CY/L` (unsigned carry out) and
  `OV` (signed overflow). They include the incoming `CY/L` as a carry in.
* `DAE`, `DAD`, `DAI` add in binary coded decimal and set `CY/L` only.
* `SCL`/`CCL` write `CY/L`; `RRL` writes `CY/L` from the bit rotated out.
* `CAS` writes bits 7, 6, 3, 2, 1 and 0 of the status register from the
  accumulator.
* There is no zero flag: a conditional jump tests `ACC` itself.

## Cycles

`crates/core/src/cpu.rs` carries the per-opcode microcycle table. The
instruction groups cost: implied 5-8, memory reference 18, `ILD`/`DLD` 22,
immediate 10-15, jumps 9-11, `DLY` 13 plus the delay run.

## Serial I/O

Two routes exist and period software picks one:

* **`SIO`** shifts one bit through `E`: bit 0 leaves on `SOUT` and `SIN` arrives
  at bit 7.
* **Flag 0 / Sense B** - a bit-bang loop: `CAS` drives the flag outputs (bit 0 is
  Flag 0) and `CSA` reads Sense B at bit 5. NIBL uses this route, with the flag
  writes timed by a delay loop so the far end sees 10-bit frames at the chosen
  baud rate.

## References

* [National Semiconductor SC/MP - Wikipedia](https://en.wikipedia.org/wiki/National_Semiconductor_SC/MP):
  register set, status bit layout, addressing and the `0x80` displacement marker.
* [`kwhr0/emu8060` `INS8060.cpp`](https://github.com/kwhr0/emu8060) (MIT): the
  per-opcode dispatch and the microcycle table.
* [`ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter`](https://github.com/ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter)
  `EMULATOR/scmp.py` (BSD-3): the decimal-add algorithm and the auto-index rules.
* [`docs/nibl-system-notes.md`](nibl-system-notes.md): how NIBL drives the serial
  pins and the VDU.

### Where the sources disagree

* `kwhr0/emu8060` increments `P0` as a full 16-bit value when fetching, while
  the datasheet summary and `ekuester`'s emulator wrap inside the 4 KiB page.
  This emulator wraps: the page rule is documented behaviour and the page-wrap
  test in `cpu.rs` pins it.
* `kwhr0/emu8060` notes `SIO`, `DLY`, `DAE` and `DAD` as unimplemented; they
  are implemented here from `ekuester`'s decimal-add routine and the
  datasheet descriptions.
