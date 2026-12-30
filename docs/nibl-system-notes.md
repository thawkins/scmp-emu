# NIBL / SC/MP II + VDU hobbyist system — research notes

Scope: the classic National Semiconductor SC/MP II (INS8060) system running NIBL
("National Industrial BASIC Language"), the Elektor/NIBL-E variant, its storage medium,
the hobbyist VDU designs, and the licensing situation of the ROM images.

Status: **secondary-source research only**. Everything here was read off the web
(URLs in [References](#references)). No GPL/LGPL/AGPL source was opened — see §4 for the
list of repositories that were deliberately *not* read.

Where the sources disagree or are ambiguous I say so explicitly rather than picking a
number silently.

---

## 1. NIBL BASIC — what it is, ROM, memory map, hardware

### 1.1 What NIBL is

* NIBL = **National Industrial BASIC Language**, a Tiny BASIC derivative written by
  **Mark Alexander** at National Semiconductor (dated 29 Nov 1976) for the SC/MP.
  It was derived from the Tiny BASIC originally published in Dr. Dobb's Journal
  (Steve Leininger's program), but "an almost complete re-write" — the IL (Intermediate
  Language) approach, speed, and language extensions were NS's own work
  ([dos4ever](https://www.dos4ever.com/SCMP/SCMP.html)).
* Architecture: the interpreter is split into (a) a small **I.L. (Intermediate Language)
  program** that is itself interpreted, and (b) a set of SC/MP machine-code subroutines
  called by the I.L. program. The I.L. supervisor sits in the middle of the 4K image so
  that short 8-bit offsets from `P3` can reach the hot routines
  ([dos4ever](https://www.dos4ever.com/SCMP/SCMP.html);
  [ekuester repo notes](https://github.com/ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter)).
* Full annotated assembler source was **published** in:
  * **Dr. Dobb's Journal, Nov/Dec 1976 (Vol. 1)** — article by Mark Alexander.
  * **Elektor, May 1979**, Table 1 — complete hex listing of NIBL-E.
  * A separate National Semiconductor cross-assembler listing dated 17 Dec 1976.
* Documentation: NS *NIBL Reference Guide* and NS *Tiny BASIC Users Manual* (Nov 1980),
  both mirrored at
  [theoddys.com](https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html).
  A one-page "Summary of NIBL statements and commands" (reproduced from the INS8295
  datasheet) is at [dos4ever.com/SCMP/NIBL.html](https://www.dos4ever.com/SCMP/NIBL.html).

### 1.2 ROM part number and size

| Item | Value |
|---|---|
| Part number | **INS8295** ("INS8295N" in the Elektor BOM) |
| Type | factory-programmed mask ROM; a programmed version of the **INS8332** 32 Kbit (4K × 8) mask-ROM device |
| Size | **4096 bytes (4K × 8)** |
| Location in map | Page 0: `$0000`–`$0FFF` |

Sources: [dos4ever](https://www.dos4ever.com/SCMP/SCMP.html) ("The original NIBL program
was available in a ROM with type number INS8295. The INS8295 is a programmed version of the
INS8332"); Elektor May 1979 BASIC microcomputer BOM, `IC10 = INS8295N`, "The NIBL-BASIC
interpreter is a 4096 byte program for the SC/MP"; eBay/parts listings describe the
INS8295D as "a factory-programmed 32K-bit (4K × 8) mask ROM"
([greenbrookonline listing](https://greenbrookonline.com/products/104146)).

Note the interpreter text is only *about* 4K ("occupies nearly 4K bytes" — Elektor NIBL-E
article), but it is a 4K image and it must live in a 4K-aligned page.

**Where to get an image right now:** the `ekuester` repository ships assembled binaries —
`NIBL/NIBL.bin` (4078 B, loads at `$0000`), `NIBLE/NIBLE.bin` (4087 B, loads at `$1000`)
and `MONITOR/MONITOR.bin` (3014 B, Küster's own SC/MP monitor) — plus the Intel HEX forms
and the 1976 Dr. Dobb's article scan. See §4.2 for the file inventory and the licensing
split (the repo is BSD-3, but the NIBL/NIBL-E binaries themselves are National
Semiconductor's copyright, not BSD).

### 1.3 Memory map — classic (National Semiconductor) NIBL

SC/MP pages are 4 K. The hardware only compares the upper address nibble for
page selection, so nothing automatically "switches page" — the `PAGE=n` statement is a
software page change ([Elektor May 1979](https://www.elektormagazine.com/magazine/elektor-197905/58335)).

```
$0000-$0FFF  Page 0   NIBL interpreter ROM (INS8295, 4K)
$1000-$1FFF  Page 1   RAM  -- MUST be RAM: interpreter workspace + user program
$2000-$2FFF  Page 2   default / auto-run program page (RAM or ROM)
$3000-$3FFF  Page 3   optional program page
$4000-$4FFF  Page 4   optional program page
$5000-$5FFF  Page 5   optional program page
$6000-$6FFF  Page 6   optional program page
$7000-$7FFF  Page 7   optional program page
$8000-$FFFF           unused by NIBL (7 pages = bottom 32K used at most)
```

Source: [theoddys NIBL page](https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html)
("BASIC programs are stored in up to seven 4K Pages from $1000 (the first page is actually
about 300 bytes shorter because the Interpreter uses some of this space for its own
storage)… A fully populated NIBL setup therefore fills the bottom 32K").

**Boot address:** the SC/MP fetches its first instruction from **`$0000`** after reset.
The NIBL image starts at `$0000` with a `NOP` and then its initialisation
(`LDPI P2,VARS` / `LDPI P1,PGM` — verified in the SBASM rebuild of the NS listing,
[NIBL.asm](https://www.theoddys.com/acorn/scmp/mk14/nibl/NIBL.asm), lines 125–140).

**On power-up NIBL also inspects Page 2**: if a valid program is present there it is run
immediately; otherwise the interpreter falls back to editing Page 1.

### 1.4 Page 1 workspace layout (the exact numbers)

From the SBASM rebuild of the National Semiconductor source
([NIBL.asm](https://www.theoddys.com/acorn/scmp/mk14/nibl/NIBL.asm), `.EQ` block around
lines 93–103). All addresses are for plain NIBL at `$0000`; for NIBL-E add `$1000`.

| Range | Size | Symbol | Contents |
|---|---|---|---|
| `$1000`–`$101B` | 28 | — | interpreter's own RAM variables (pointers, stacks ptrs, `PAGE`, flags; addressed as `VARS-1` … `VARS-28`) |
| `$101C`–`$104F` | 52 | `VARS` | 26 numeric variables **A–Z**, 2 bytes each, **high byte first**: A = `$101C`/`$101D`, B = `$101E`/`$101F`, … |
| `$1050`–`$1069` | 26 | `AESTK` | arithmetic expression stack |
| `$106A`–`$1079` | 16 | `SBRSTK` | GOSUB stack |
| `$107A`–`$1089` | 16 | `DOSTAK` | DO/UNTIL stack |
| `$108A`–`$10A5` | 28 | `FORSTK` | FOR/NEXT stack |
| `$10A6`–`$10D5` | 48 | `PCSTAK` | I.L. CALL stack (also where `P3` is aimed for the IL supervisor) |
| `$10D6`–`$111F` | 74 | `LBUF` | line input buffer |
| **`$1120`** … | — | `PGM` | **user program text starts here** |

The 2-byte variable layout is confirmed independently by
[dos4ever](https://www.dos4ever.com/SCMP/SCMP.html): "variable A is stored at #101C
(high order byte) and #101D (lower order byte)".

**Small discrepancy worth knowing about:** the period documentation quotes the workspace as
**285 bytes with the user program starting at `$111E`** — Elektor May 1979: "the first 285
bytes of this memory are used by NIBL for storing data… from address 111Eh is available to
the user"; dos4ever also says `$111E`. The SBASM rebuild of the (other) NS listing gives
`$1120`. This is a 2-byte difference between the two source versions; do **not** hard-code
it in an emulator — the interpreter loads its own `PGM` constant at init, so both work as
long as you run the matching ROM image.

### 1.5 Memory map — NIBL-E (Elektor, May 1979)

Elektor moved NIBL up one page so that the Elbug monitor could own page 0. The result is
NIBL-E, "some 300 modifications with respect to the original"
([Elektor May 1979](https://www.elektormagazine.com/magazine/elektor-197905/58335)).

```
$0000-$05FF  Elbug monitor ROM (also occupies the low 1.5K)
$0600-$06FF  interrupt encoder / multiplexer card (incompletely decoded, unused)
$0700-$07FF  HEXIO card  ($0700-$0707 hex LED display, $0708 hex keypad)
$0800-$0BFF  unused
$0C00-$0FFF  RAM  (Elbug uses $0FC9-$0FFF)
$1000-$1FFF  NIBL-E interpreter ROM  (page 1)
$2000-$2FFF  RAM  -- interpreter workspace  ->  user program from ~$211E/$211F
$3000-$7FFF  pages 3..7, program storage (RAM or ROM)
```

Source: [moria.de, "SC/MP: CPU card for the NDR Klein computer"](https://www.moria.de/tech/scmp/cpuscmp)
for the Elektor system map, plus the Elektor NIBL-E article for the NIBL-E placement.
Elektor gives the Page-2 program start as `211F` hex ("21 IF" in the OCR) and says every
other page simply starts at `P000` (i.e. `$3000`, `$4000`, …).

**Booting NIBL-E:** it does *not* auto-start. You start Elbug, then type
`ru1000ru` (`RUN 1000`); you then get the `>` prompt. Elbug keeps the cassette routines,
which is the whole point of the rearrangement.

Because the original NIBL checks page 2 for a program and then tries to write an
"end-of-program" marker into every page (failing/blocking if that page is ROM), NIBL-E
adds an alternate entry point that skips the page-blocking initialisation; Elektor prints
it as a second `ru…ru` command (OCR of the scan is imperfect — it reads `rulFF0ru`,
i.e. most likely `ru1FF0ru`). Treat the exact address as "printed in the article".

Two other notes from Elektor that matter for emulation:

* The baud-rate delay constants given in the article are valid for **SC/MP @ 1 MHz crystal
  and SC/MP II @ 2 MHz crystal** — i.e. an SC/MP II at 2 MHz behaves like an SC/MP at
  1 MHz per micro-cycle.
* Original NIBL-E runs at **110 baud**; up to **1200 baud** is possible with the Elekterminal
  by patching the delay table (Table 2 of the article).

### 1.6 What hardware NIBL expects — serial I/O, and *no* UART/ACIA

This is the single most important hardware fact:

> **NIBL has no UART, no ACIA, no 6850, no memory-mapped I/O at all.** It bit-bangs an
> asynchronous serial character stream directly off the SC/MP's status/flag pins.

Specifically:

* Serial **out** = SC/MP **Flag 0** output (status register bit, `SF0`/`STAT`).
* Serial **in** = SC/MP **Sense B** input.
* **Flag 1** drives a **paper-tape reader relay** (via a buffer) — a leftover from the
  original teletype-with-punch-and-reader target. Rebuilds often have a "FIX4" that
  removes it.
* The SC/MP's dedicated serial pins **SIN/SOUT** and the `SIO` instruction exist but are
  **not used by NIBL** ([quinapalus](https://quinapalus.com/psb.html); dos4ever: "Although
  the SC/MP is equipped with a serial input and output they are not used by the
  interpreters so that they can be used by a user application").
* `STAT` is exposed to BASIC as a pseudo-variable, so BASIC programs can read the sense
  inputs and write the flag outputs directly — that is why writing the status register's
  three LSBs makes them appear on the flag pins. This was the intended industrial-control
  market.

Sources: [Elektor May 1979](https://www.elektormagazine.com/magazine/elektor-197905/58335)
("NIBL uses Flag 0 and Sense B as serial data out- and input respectively");
[dos4ever](https://www.dos4ever.com/SCMP/SCMP.html) ("Instead Flag 0 is used as output and
SENSEB is used as serial input. A standard circuit around the well known MAX232 is used to
bring these signals to RS232 level");
[theoddys](https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html) ("There is no UART the
serial interface is 'bit banged'").

**Baud rate:** 110 baud in the shipping ROM. Because the timing is a software delay loop,
the baud rate is a function of CPU clock, and period/modern builds offer 110/300/600/1200
(and 2400 at 4 MHz) purely by changing the delay constants
([theoddys NIBL build options](https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html)).

**Character set:** **capitals only** (uppercase). Both dos4ever and Phil's PICL notes
repeat this warning. `CONTROL/H` and `SHIFT/O` (back-arrow) both mean "delete last
character"; `CONTROL/U` kills the whole input line
([dos4ever NIBL summary](https://www.dos4ever.com/SCMP/NIBL.html)).

**Implication for an emulator:** model a *byte-level serial channel* attached to Flag 0
(TX) and Sense B (RX) with a configurable baud/CPU-clock relationship, and a simple
terminal line discipline. That is all the hardware NIBL needs. Everything else (hex keypad,
VDU, cassette) is either optional or lives in the monitor ROM, not in NIBL.

---

## 2. Program save/load medium

### 2.1 There is no binary "CSAVE" format in NIBL

NIBL does **not** have `CSAVE`, `SAVE`, `LOAD`, or any binary object format. This is
explicit in several places:

* **NIBL was designed for a paper-tape reader/punch.** "This allows the user to save a
  program by listing it with the Paper Tape Punch turned ON; the tape can be entered to
  NIBL at any time through the Paper Tape [Reader]" (National Semiconductor NIBL manual
  text reproduced in the PICL/NIBL manual PDF,
  [SCMPNIBL.PDF](https://www.mccrash-racing.co.uk/philg/picl/SCMPNIBL.PDF)).
* Elektor May 1979: "A program can be entered in two ways: from the keyboard of a terminal,
  or by means of a paper-tape reader or some similar device. In the latter case, the
  reader-relay should be controlled by the flag 1 output… For this, a cassette interface is
  required, as well as some additional 'software'." And: "Storing a program on paper-tape is
  a simple matter: **a LIST command provides simultaneous outputs to the terminal and to
  the puncher** via flag 0."
* Elektor May 1980, "BASIC cassette interface": "No cassette interface is included in the
  BASIC microcomputer described in Elektor May 1979; furthermore, **NIBL doesn't include
  suitable cassette routines**." A separate Eurocard with its own EPROM software was
  published to fill that gap
  ([elektormagazine 198005/44400](https://www.elektormagazine.com/magazine/elektor-198005/44400)).

### 2.2 So what does the saved image look like?

**The saved artefact is the ASCII listing.** Concretely:

1. Type `LIST` (no carriage return).
2. Turn on the punch / terminal-emulator capture.
3. Press return. NIBL emits the program as plain ASCII text, one numbered line per line,
   terminated with CR.
4. Trim the first and last lines (the `LIST` echo and the trailing prompt).

dos4ever documents exactly this workflow with a PC terminal emulator
([dos4ever "Saving NIBL programs"](https://www.dos4ever.com/SCMP/SCMP.html)):

* **Save:** `LIST` then capture to a file, then "use a file editor to remove the first and
  last lines from the listing".
* **Load:** set the terminal's transmit character delay (NIBL tokenises as it receives and
  is slow on the SC/MP — dos4ever used char delay 1 and CR delay 3 at 1200 baud), then
  transmit the file; a dummy `<return>` afterwards clears the error.

Note the asymmetry: **in RAM** programs are tokenised (a binary token form — "NIBL
tokenizes the commands before storing them in the program memory" — dos4ever), but **on
any external medium they are stored as ASCII source**. There is no documented binary dump
format to emulate, and no checksums, block headers or load addresses.

### 2.3 The two period alternatives that *do* store binary blocks

If you want a binary-save model, it comes from the *monitor*, not from BASIC:

* **Elbug cassette routine** (Elektor SC/MP monitor). In the NIBL-E world you:
  1. note the program's address range — ask NIBL with `PRINT TOP` (returns the first free
     address, i.e. end+1);
  2. `LINK 0` to get back into Elbug;
  3. use Elbug's cassette save with the start/end addresses;
  4. `ru1000ru` to re-enter NIBL-E.
  To load: `NEW (P)` to select the target page, `LINK 0`, Elbug cassette load, then
  `ru1000ru` and `RUN`.
  ([Elektor May 1979, NIBL-E article](https://www.elektormagazine.com/magazine/elektor-197905/58335))
  Page 2 starts at `$211F`; other pages start at `P000`.
* **MK14 cassette interface** (PE May 1979, Science of Cambridge): "the length and starting
  address must be set up in three memory locations", then `GO` — about 4 characters per
  second. That is a raw memory-block dump, not a BASIC-file format.

**Emulator recommendation:** implement program storage as "ASCII text in, ASCII text out".
Anything fancier is invention. If you offer a `.bas` save/load, make it the plain LISTed
text, byte-identical to what `LIST` produces, so files round-trip with real hardware.

---

## 3. The classic "SC/MP II + VDU" designs and how the VDU is interfaced

### 3.1 The headline answer

**In the classic SC/MP + NIBL systems there is no memory-mapped VDU, no CRTC, and no
ACIA.** The NIBL machine's "VDU" is a **separate serial terminal**. The well-remembered
6845-based VDU cards belong to the **Acorn 6502 System** machines and to the **Elektor Junior
Computer (6502)** — not to the SC/MP.

Three distinct, documented schemes exist. In rough order of how often they were actually
built for NIBL:

| # | Scheme | CPU sees | Used by |
|---|---|---|---|
| A | **Serial dumb terminal** (dominant, period-correct) | a byte stream on Flag 0 / Sense B | Elektor SC/MP + NIBL-E + **Elekterminal** |
| B | **Memory-mapped shared screen RAM + DMA** | 512 bytes of ordinary memory | **MK14 VDU** (Sinclair/SoC, and the well-documented replicas) |
| C | **CRT card + parallel ASCII keyboard** | memory-mapped (details in a printed book only) | German *SC/MP Microcomputer Handbuch* follow-up to the Elektor series |

### (A) The serial VDU — Elektor **Elekterminal** (the real "NIBL VDU")

Published Elektor **December 1978**. This is the terminal you plugged the Elektor BASIC
microcomputer into; the Elektor article says the complete BASIC microcomputer "consists of
not more than two Eurocard-sized printed circuit boards" plus *"An obvious choice for in-
and output unit is the Elekterminal"*.

Terminal-side specification ([Elektor, "elekterminal"](https://www.elektormagazine.com/articles/elekterminal-affordable-way-to-communicate)):

* **1024 characters per page, formatted as 16 lines × 64 characters** (5×7 pixel character
  cell, not 7×9, to keep the video bandwidth down for TV modulators).
* Optional plug-in expansion to **16 pages**.
* Baud rates **75, 110, 150, 300, 600, 1200**.
* Serial options: 6- or 7-bit ASCII, even/odd/no parity, 1 or 2 stop bits.
* **TTL or RS-232C** levels.
* Normal or inverted video; hardware cursor control and hardware scrolling; full or half
  duplex.
* Silicon: a **Thomson-CSF (Sescosem) SF.F 96364 CRT controller**, a bank of **2102A
  1K×1 static RAMs** for page memory, an **AY-5-1013 / MM5303 UART**, and a 1024-bit
  character PROM (SFC71301E, equivalent 74S387). 21 ICs total.

**Interface to the CPU:** the SC/MP's **Flag 0** (out) and **Sense B** (in), bit-banged,
through a simple level-shifter/RS-232 driver. The Elektor BASIC microcomputer's interface
section is exactly that: "The flag 0 output of the processor drives transistor T1; in turn,
this transistor switches a current source… relatively easy to obtain a low output impedance
as required by the RS232C/V24 standard." (Elektor May 1979). No registers, no address
decode, no interrupt.

**To emulate this you need:** a serial terminal model — 16×64 screen, CR/LF/BS/scroll, and
optionally the 7-bit ASCII filtering. The CPU side is pure byte I/O on Flag 0 / Sense B.

### (B) The memory-mapped SC/MP VDU — the **MK14 VDU**

This is the one genuine "memory-mapped character buffer on the SC/MP bus" design, and it is
documented in detail (including the original Sinclair board's quirks) at
[theoddys MK14E VDU operation](https://www.theoddys.com/acorn/scmp/scmp_replicas/mk14e/mk14e_vdu/mk14e_vdu_operation.html)
and [theoddys MK14E VDU](https://www.theoddys.com/acorn/scmp/scmp_replicas/mk14e/mk14e_vdu/mk14e_vdu.html).
It is an MK14-class device (4K map), so it is *not* used with NIBL, but it is the design
people mean when they say "memory-mapped SC/MP VDU".

**CPU view:** 512 bytes of plain read/write memory. There is **no cursor-position
register, no `6845`-style register file, no write-only data port**. Software writes
character codes (or graphics bytes) straight into memory. The cursor is just a character
you write, or the inverse-video bit.

**Bus sharing:** the SRAM is single-ported and shared between CPU and VDU. The VDU takes the
bus by **DMA**, using the SC/MP's built-in bus arbitration:

* At the start of each video line the VDU drives **`NENIN`** high (bus request).
* The CPU finishes its current cycle and answers on `NENOUT`; after ~15 µs the VDU enables
  its address/data buffers and owns the bus for the rest of the line.
* `NENIN` is held active for the line duration by ORing it with line sync.
* Consequence for an emulator: the CPU is **paused** whenever the VDU is reading. The
  visible effect is that the CPU runs a few percent slower, and there is no wait-state
  handshake the software can observe. Model it as "steal N% of cycles", not as a register.

**Addressing:** A0–A7 come from the VDU's ripple-counter chain (256 bytes per half);
the upper address bits come from configuration links (`b9`…`b17` on the original board,
DIL switch S1 on the replica — the original only decoded 4 bits). In the standard MK14
arrangement the 512-byte screen is split across **two 256-byte pages, `$0B00`–`$0BFF`
and `$0F00`–`$0FFF`** (the standard RAM at `$F00` and the expansion RAM at `$B00`); the MK14
VDU manual's bring-up step is "connect b9, b11 and b12 through a 1K resistor to +5 V. The
VDU will now display the normal RAM (0F00–0FFF) and extra RAM (0B00→0BFF)"
([MK14 VDU manual, jmprecision mirror](http://jmprecision.co.uk/pgm-download_media.php?name=mk14VDU.pdf)).
The MK14E VDU extends the page selection to the full 64K.

Note the *other* documented arrangement, from **Practical Electronics, May 1979**
(A. A. Berk's MK14 expansion article): the PE VDU interface is wired so "the VDU screen
then occupies the addresses **X400 to X7FF**" — a 1K block replacing the top two ROM
shadows — after lifting A11 from the RAM chip enables and re-decoding with a 4011
([planetsinclair mirror of PE 5/79](https://planetsinclair.meulie.net/computers/mk14/mk14_pe0579.htm)).
So the VDU base address is a *link/decoding choice*, not a fixed architectural address.
That article also notes "no buffering was found necessary on any of the busses to drive the
VDU as it presents almost entirely low power loads".

**Display format:**

* Text: **32 lines × 16 characters** (16 characters per line, read out 8 times to build the
  8 pixel rows of a character line). Each character is an 8×8 cell; a standard 5×7 glyph sits
  in it with 1 pixel space left and 2 right.
* Graphics: **64 lines × 64 pixels**, 8 consecutive bytes per row, MSB first.
* Font: original = **DM8678CAB** character generator (64 chars); replicas substitute a 2732
  EPROM holding 128 characters / 4 selectable fonts.
* Inverse video: **bit 7 (or bit 6, link-selectable)** of the stored character byte.
* Timing: **4 MHz** dot clock (can be the CPU clock or a local oscillator — the two are
  effectively asynchronous), 12-stage ripple counter at 125 kHz, 20 ms frame, 15.625 kHz
  character line rate, 2 MHz pixel shift rate in graphics / 4 MHz in text.
* Replica bug worth knowing: the row counter reset is late, so the font rows are read out in
  the order 8,1,2,3,4,5,6,7 — relevant only if you dump the original font PROM.

**Caveat:** the MK14 has only 4 K total, so it cannot run NIBL at all
([theoddys](https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html): "It is unfortunately
not possible to run NIBL in any form on the MK14 computer because of the restricted memory
map, only 4K total").

### (C) The Elektor/German "CRT card"

The Elektor SC/MP series was continued in the German book **"SC/MP Microcomputer
Handbuch"**, which "replaced the serial console with a CRT card and a parallel ASCII
keyboard interface along with a bunch [of] other cards". The same source notes "I did not
find any system of that kind at the web"
([moria.de](https://www.moria.de/tech/scmp/cpuscmp)). So a memory-mapped CRT card for the
Elektor SC/MP bus did exist in print, but its address map is not available online and I
could not verify it. Do not invent an address for it.

### 3.4 Explicit answers to the specific hypotheses in the question

* **Memory-mapped character buffer?** Only in the MK14 VDU (§3B). NIBL-era systems: no.
* **Which addresses?** MK14 VDU: 512 bytes at link-selected pages, conventionally
  `$0B00`–`$0BFF` + `$0F00`–`$0FFF`; the PE interface variant puts it at `$0400`–`$07FF`.
* **40×25 text?** No. That is the Acorn 40×25 Teletext board and the Elektor **Junior**
  (6502) VDU. The SC/MP serial terminal is **16×64** (Elekterminal); the SC/MP
  memory-mapped VDU is **16 chars × 32 lines**.
* **A 6845 CRTC?** No. Every 6845 VDU design in this era that turns up in searches is
  6502-based (Acorn System 2/3/4/5 40×25 and 80×25 boards, Elektor Junior VDU card
  September 1983). The SC/MP designs use a discrete counter chain (MK14 VDU) or a
  terminal-side CRT controller (Elekterminal's SFF96364). An emulator that expects a 6845
  register file on the SC/MP bus will never be driven by any period SC/MP software.
* **A 6850 ACIA at an address like `0x0C00`?** No. NIBL never touches a UART, and
  `$0C00` in the Elektor SC/MP map is **plain RAM** (`$0C00`–`$0FFF`, with Elbug using
  `$0FC9`–`$0FFF`). In the MK14 map `$0C00` is a shadow copy of the INS8154 RAM/IO chip.
  Modern NIBL boards also avoid ACIA: Ronald Dekker's SC/MP and Kris Sekula's MGH8060 both
  use an **8255 PPI** (`$A000`–`$BFFF` / `$A000`–`$A003`) rather than a 6850.

### 3.5 Practical emulation plan for the "VDU"

1. **Primary**: implement a serial terminal on Flag 0 / Sense B with the Elekterminal
   geometry (16 lines × 64 columns, CR/LF/BS, scrolling, cursor). This is what every period
   NIBL user actually looked at, and it is what the ROM's `PRINT` output assumes.
2. **Optional fidelity**: expose the serial line as a "TTY capture" so `LIST` output can be
   saved as an ASCII program file (see §2.2) — that is the period save/load mechanism.
3. **Optional extra**: a memory-mapped 512-byte framebuffer with the MK14 VDU's text
   (16×32, 8×8 cell, bit 7 = inverse) and graphics (64×64) modes, with the CPU stall
   modelled as cycle stealing. Keep it clearly separate from NIBL, which cannot use it.

---

## 4. Licensing status of the NIBL ROM binary

### 4.1 Is the original ROM image copyrighted?

**Yes — treat it as fully copyrighted, with no licence grant.**

* The INS8295 is a **National Semiconductor factory-programmed mask ROM**. Mask ROM
  contents are the manufacturer's copyrighted work/mask work; nothing about being a mask
  ROM puts it in the public domain.
* National Semiconductor has **never published a licence for the NIBL ROM image**. The
  company was acquired by **Texas Instruments in 2011**, so any residual rights sit with TI,
  and there is no known grant, "free for hobby use" statement, or abandonment declaration.
* The *source* was published (Dr. Dobb's Journal Nov/Dec 1976; Elektor May 1979 Table 1;
  NS's own *Tiny BASIC Users Manual* and *NIBL Reference Guide*), which is why third parties
  can and do rebuild the binary byte-for-byte from the printed listing. **Public availability
  of a listing is not a licence to distribute the binary.** The NIBL-E modification is
  Elektor's own edit of NS code (still NS-derived).
* Third-party projects state the position explicitly, e.g. the `iruka-git/SCMP3Emulator`
  README: "NIBL BASICの著作権はNS社にあります" — *"the copyright of NIBL BASIC belongs to
  National Semiconductor"*.

**Practical consequence for your emulator:** the ROM image is exactly as encumbered as any
other 1970s ROM (`MK14 SCIOS`, `Commodore KERNAL`, `Apple Monitor`, …). Bundling it in a
repository is what most hobby emulators do, but it is not licensed. The safe pattern is:
ship the emulator without the ROM, document where the user may obtain a copy for
preservation, and let the user point the emulator at it. The *source* is available from
publicly archived magazines, so a clean rebuild from the printed listing is also possible —
but the rebuilt binary is still NS's code.

### 4.2 Open-source / freely licensed NIBL-compatible implementations and SC/MP emulators

Licences were checked via the GitHub API on the repos listed. Repos without a `LICENSE`
file are marked as such rather than guessed.

#### Permissive (safe to read, subject to the caveat below)

| Project | Licence | What it is | URL |
|---|---|---|---|
| `ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter` | **BSD-3-Clause** | **NIBLFP** — Erich Küster's floating-point NIBL derivative (12 KB, `$D000`–`$FEFF`, entry `$DFC1`, scratch `$7C00`–`$7FFF`), current v7.9; repo also carries Küster's OCR'd NIBL / NIBL-E / MONITOR / Elbug assembler sources and a small Python SC/MP emulator | <https://github.com/ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter> |
| `kwhr0/emu8060` | **MIT** | Small C++ SC/MP (II) emulator (`INS8060.cpp/.hpp`, `SCMP2`-style) | <https://github.com/kwhr0/emu8060> |
| `yanataka60/SC-MP-II-Single-Board-Computer` | **MIT** | KiCad board for the dos4ever "SC/MP revisited" NIBL machine | <https://github.com/yanataka60/SC-MP-II-Single-Board-Computer> |
| `iruka-git/SCMP2Emulator` | README states **MIT** ("The MIT License, Copyright (c) 2012 AVRetc"); **no LICENSE file in the repo**, GitHub reports *None* | C SC/MP-II emulator that runs NIBL | <https://github.com/iruka-git/SCMP2Emulator> |
| `iruka-git/SCMP3Emulator` | **No LICENSE file.** README says "licence follows EmulatorKit" | C SC/MP-III emulator for NIBL BASIC | <https://github.com/iruka-git/SCMP3Emulator> |
| `iruka-git/SCMP2_NIBLFP_2024BASIC` | **No LICENSE file** | SC/MP-II emulator + NIBLFP_2024 BASIC | <https://github.com/iruka-git/SCMP2_NIBLFP_2024BASIC> |

#### `ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter` — verified contents

This is the **most useful single repository** for the project: it is where ready-to-use
**NIBL**, **NIBL-E** and an **SC/MP monitor** ROM image can be obtained, together with the
original 1976 source and a working Python SC/MP emulator. Verified file inventory
(GitHub API, `main` branch):

| Path | Size | What it is |
|---|---|---|
| `NIBL/NIBL.bin` | 4078 B | **NIBL ROM image, ready to drop into a 4K page at `$0000`** (binary) |
| `NIBL/NIBL.hex` | 9704 B | same, Intel HEX (~4K payload) |
| `NIBL/nibl_19761217.asm` | 88.7 KB | the National Semiconductor listing dated **17 December 1976** |
| `NIBL/NIBL.lst` | 375 KB | assembled listing |
| `NIBL/dr_dobbs_journal_vol_01_1976_333-349.pdf` | 15.8 MB | **the Dr. Dobb's Journal 1976 NIBL article scan** (primary source) |
| `NIBLE/NIBLE.bin` | 4087 B | **NIBL-E ROM image** (Elektor, relocated to `$1000`) |
| `NIBLE/NIBLE.hex` | 9722 B | NIBL-E, Intel HEX |
| `NIBLE/NIBLE.asm` | 83.7 KB | NIBL-E assembler source |
| `NIBLE/INTERPRETATIVE_LANGUAGE.md` | 2.0 KB | note on the I.L. design |
| `MONITOR/MONITOR.bin` | 3014 B | **SC/MP monitor ROM image** (Küster's own, ~1982) |
| `MONITOR/MONITOR.hex` | 6550 B | monitor, Intel HEX |
| `MONITOR/MONITOR.asm` | 21.0 KB | monitor source |
| `MONITOR/DESCRIPTION.md` / `BESCHREIBUNG.md` | — | monitor command reference (EN / DE) |
| `EMULATOR/scmp.py` | 12.8 KB | standalone **SC/MP emulator in Python** |
| `EMULATOR/scmp_curses.py` | 11.5 KB | same, with a curses terminal UI |
| `EMULATOR/NIBL.hex`, `NIBLE.hex`, `MONITOR.hex`, `NIBLFP.hex` | 9–27 KB | prebuilt images the emulator loads |
| `EMULATOR/CALENDAR.BAS`, `KALENDA.BAS`, `LUNAR.BAS` (+ `.hex`) | — | sample NIBL programs |
| `NIBLFP/NIBLFP.bin` | **12288 B** | NIBLFP floating-point interpreter — the full **12 KB** |
| `NIBLFP_2024/`, `NIBLFP_ORIG/` | — | modernised v7.9 source, and the OCR'd 1980s originals |
| `LICENSE` | 1560 B | "The BSD 3-Clause Open Software License" |

Notes that matter for emulation and for licensing:

* The **SC/MP monitor** here is **not** Elbug/Kitbug and **not** National Semiconductor's.
  It is Erich Küster's own monitor (origin ~1982) written in the same I.L. style as NIBL;
  the first two bits of the high address byte select routines, so **the monitor only runs
  in pages C–F** (`$C000`–`$FFFF`); code area `$C03E`–`$C05A`. Commands are `DO`, `TSTSTR`,
  `GOTO`, `END` plus helpers such as `GETASC`. Because it is Küster's own work it is
  genuinely covered by the repo's BSD-3 licence.
* The **NIBL and NIBL-E images/sources are National Semiconductor's (and Elektor's)
  copyright**, reproduced by re-OCRing the published listings. The repo's BSD-3 licence
  cannot and does not relicense them. So:
  * **BSD-3 clean:** `EMULATOR/scmp.py`, `scmp_curses.py`, the whole `MONITOR/` tree, and
    `NIBLFP/` / `NIBLFP_2024/` / `NIBLFP_ORIG/` (Küster's own work).
  * **Not BSD-3:** `NIBL/` and `NIBLE/` (NS/Elektor code) — usable as a *test ROM* for the
    emulator the same way any other period ROM image is, but do not treat it as licensed
    and do not copy the code into your own sources.
* The `EMULATOR/` directory is the closest thing to a reference "how to run NIBL on an
  emulated SC/MP": it feeds `NIBL.hex` / `NIBLE.hex` / `MONITOR.hex` to `scmp.py`, so it
  also serves as a cross-check target for your own core (it is BSD-3, so reading it is
  fine under the clean-room rule — unlike everything in §4.3).

#### Non-commercial / unlicensed (avoid for a clean-room implementation)

| Project | Licence | Notes | URL |
|---|---|---|---|
| `Kris-Sekula/MGH8060` | **CC BY-NC 4.0** | SC/MP II + NIBL single-board computer (8255 PPI at `$A000`, RAM `$2000`–`$7FFF`, ROM `$0000`–`$1FFF` + `$8000`–`$FFFF`); NonCommercial, so incompatible with any commercial use | <https://github.com/Kris-Sekula/MGH8060> |
| Karen Orton's **PICL / KO2019** and Phil G's **PICLV2 / KitbugPlusPlus** | No formal licence stated; Phil's PCB Gerbers say "use freely but please don't sell for profit" | Cycle-accurate SC/MP emulation in PIC firmware + the genuine 1976 NIBL code in ROM. Source of the `PAGE2.SYS` / `PAGE3.SYS` NIBL add-on (extra commands + assembler) | <https://www.mccrash-racing.co.uk/philg/picl/picl.htm> |
| dos4ever (Ronald Dekker) SC/MP + NIBL, and his Excel-VBA ELBUG/NIBL emulator | No licence stated | The canonical modern NIBL hardware reference; the Excel VBA emulator is downloadable but unlicensed | <https://www.dos4ever.com/SCMP/SCMP.html> |

### 4.3 ⚠️ GPL / LGPL / AGPL — **DO NOT READ OR USE ANY OF THESE**

Clean-room rule noted and honoured: I did **not** open any source file in the projects
below. I inspected only their public documentation/README/licence metadata. They are listed
so you know they exist and can deliberately avoid them.

| Project | Licence | What it is | URL | Status |
|---|---|---|---|---|
| **Pound Shop BASIC** (Mark Owen, quinapalus) | **GNU GPL v2** | ARM Cortex-M0 SC/MP emulator (~2200 bytes of ARM assembler) + a *slightly modified copy of the NIBL interpreter* (exactly 4 KB) in flash. Page states: "The emulator is open source, licensed under version 2 of the GNU GPL." | <https://quinapalus.com/psb.html> | **GPL-2.0 — do not read.** (Only the descriptive HTML page was read, for the factual statements about flag/sense pins and `STAT`.) |
| **SpareTimeGizmos/Emulators** | **GNU GPL-2.0** | Collection of emulators incl. "SC/MP-II (INS8060) w/ NIBL BASIC SBC" and "SC/MP-III (INS8070) w/ MIBL2"; `scmp2/tests/` contains `nibl.hex` and `nibl.cmd` | <https://github.com/SpareTimeGizmos/Emulators> | **GPL-2.0 — do not read** (incl. the test hex files, which are derived from the GPL repo). |
| **MAME** — `src/devices/cpu/scmp/` | **GNU GPL-2.0** (MAME as a whole; some parts BSD-3) | MAME's SC/MP/INS8060 CPU core | <https://github.com/mamedev/mame> (`src/devices/cpu/scmp/`) | **GPL-2.0 — do not read.** Existence and licence confirmed; file contents not opened. |
| **SC/MP Processor Emulator** (SourceForge) | **GNU GPL v3** | 8-bit ISP-8A 500D/600D ("SC/MP") emulator | <https://sourceforge.net/projects/scmp-emulator/> | **GPL-3.0 — do not read.** |

If you need a reference SC/MP core, use one of the permissive ones in §4.2
(`kwhr0/emu8060` MIT, or `ekuester`'s Python emulator BSD-3), or write your own from the
National Semiconductor SC/MP data sheet / instruction guide, which are the primary
architecture documents and are not GPL.

---

## 5. NIBL command set and numeric type

### 5.1 Numeric model

* **Integers only**: **16-bit signed two's-complement**, range **−32767 … +32767**.
  No floating point in NIBL. (NIBL-FP / NIBLFP is a separate, later, 12 KB floating-point
  derivative by Erich Küster whose command set mimics Commodore PET BASIC.)
* **26 numeric variables: A–Z**, each 2 bytes, stored big-endian at `$101C`+.
* No arrays, no string variables in the classic sense — strings live *in the program text*
  or in memory and are addressed through `$` (string) and `@` (indirect byte) operators.
* **Hex constants** are written with a leading `#` (`#FF`, `#2000`), max 4 hex digits.
* Operators: `+ - * /`, relational `< > = <= >= <>`, logical `AND OR NOT`.
* Multiple statements per line separated by `:`. Line numbers **0 … 32767**.
* Keywords must not contain spaces; spaces between tokens are optional.

### 5.2 Keywords / statements (authoritative list)

Taken from the NIBL parser in the SBASM rebuild of the NS source
([NIBL.asm](https://www.theoddys.com/acorn/scmp/mk14/nibl/NIBL.asm)) and cross-checked
against the NS "Summary of NIBL statements and commands"
([dos4ever mirror](https://www.dos4ever.com/SCMP/NIBL.html)).

**Program control / editing commands**

| Keyword | Meaning |
|---|---|
| `LIST` / `LIST n` | list program from the first line, or from line `n` |
| `RUN` | run from the lowest line number |
| `CLEAR` | zero all variables and reset all stacks |
| `NEW` | erase the program in the current page |
| `NEW n` | erase the program in page `n` (`n` = 2…7) |
| `PAGE` | read current page (`PAGE` as an expression) / `PAGE=n` to switch page (or `PAGE=PAGE+1` to chain to the next page) |

**Statements**

| Keyword | Meaning |
|---|---|
| `LET` (optional; `LET` may be omitted) | assignment |
| `IF expr THEN stmt` / `IF expr GOTO n` / `IF expr LET …` | conditional |
| `GOTO` / `GO TO` | (n may be an expression: `GOTO X+5`) |
| `GOSUB` / `GO SUB` | subroutine call |
| `RETURN` | subroutine return |
| `FOR v=a TO b [STEP c]` … `NEXT v` | loop |
| `DO` … `UNTIL expr` | PASCAL-influenced post-test loop — a NIBL innovation over stock Tiny BASIC |
| `INPUT` | `INPUT X`, `INPUT X,Y,Z`, `INPUT $(U+20)` (string input!) |
| `PRINT` / `PR` | `PRINT "…"`, `PRINT "F=",M*A`; `;` suppresses the automatic CR |
| `LINK n` | call SC/MP machine code at decimal address `n` |
| `REM` | comment |
| `END` | breakpoint marker: prints a break message + current line, returns to edit mode |
| `STAT=n` | write the SC/MP status register (three LSBs appear on the flag outputs); reads back the sense inputs |
| `$var = "text"` / `$(addr)` | string assignment / indirect string access |
| `@addr` / `@(expr)` | byte indirection: `LET @V=100`, `LET W=@V` (0…255 per byte) |

**Functions / pseudo-variables**

| Name | Meaning |
|---|---|
| `PAGE` | current page number |
| `TOP` | highest address of the NIBL program in the current page — used to find free memory |
| `STAT` | SC/MP status register (flags out / senses in) |
| `RND(a,b)` | random integer in range a…b |
| `MOD(a,b)` | remainder of a/b |

**Not in NIBL:** no `DIM`, no arrays, no `DATA`/`READ`/`RESTORE`, no `SAVE`/`LOAD`/`CSAVE`/
`CLOAD`, no `PEEK`/`POKE` by name (use `@`), no `ON…GOTO`, no `RESTORE`, no `WAIT`, no
`IN`/`OUT`.

**Error messages** (returned as short words): `CHAR` (missing quote), `DIV0` (divide by
zero), `END"` (no closing quote on string), `FOR` (FOR without NEXT), `NEST` (nesting limit
exceeded in expressions / FOR / GOSUB), `NEXT` (NEXT without FOR), `NOGO` (line number does
not exist), `RTRN` (RETURN without GOSUB), `SNTX` (syntax error), `STMT` (statement used
improperly), `UNTL` (UNTIL without DO), `VALU` (constant format/value error), `AREA` (no
room left in the current page).

**Line editing:** `SHIFT/O` (back-arrow, Teletype) and `CONTROL/H` both delete the last
character; `CONTROL/U` deletes the whole current line; repeated `BREAK` interrupts a running
program and returns to edit mode.

### 5.3 Variants worth knowing about

| Variant | Origin | Notes |
|---|---|---|
| **NIBL** | National Semiconductor, 1976 | page 0 (`$0000`), 110 baud, INS8295 ROM |
| **NIBL-E** | Elektor, May 1979 (D. Hendriksen) | relocated to `$1000`, ~300 patches, 6 program pages, uses Elbug's cassette routines, up to 1200 baud |
| **NIBL-FP / NIBLFP** | Erich Küster, late 1970s; v7.9 modernised | 12 KB at `$D000`–`$FEFF`, entry `$DFC1` (`LINK #DFC1`), scratch `$7C00`–`$7FFF`, float command set modelled on PET BASIC |
| **PAGE2.SYS / PAGE3.SYS** | Karen Orton (page 2), Phil G (page 3) | NIBL add-on: extra commands + an assembler, sits in a NIBL page; calls NIBL's `GECO`/`PUTC`/`REST` at fixed addresses |
| **NIBL2 / MIBL2** | National Semiconductor | the SC/MP III (INS8070/8072/8073) family: the **INS8073** is an INS8072 with NIBL2 in on-chip mask ROM (2562 bytes) |

---

## 6. Condensed implementation checklist

1. **RAM/ROM decode**: `$0000`–`$0FFF` ROM (NIBL) or `$1000`–`$1FFF` (NIBL-E); page 1/2
   onwards RAM. Nothing else is needed to boot.
2. **Serial I/O**: bit-banged async on **Flag 0 out / Sense B in**; Flag 1 = paper-tape
   relay; 110 baud default; bit period derived from CPU clock. `STAT` reads/writes map to
   the real flag/sense bits.
3. **Boot**: CPU starts at `$0000`. NIBL checks page 2 for a program and runs it if present.
4. **Program storage**: ASCII LIST text only. No binary format exists to implement.
5. **Display**: a 16×64 serial terminal (Elekterminal geometry). Optional MK14-style
   512-byte memory-mapped framebuffer, 16×32 chars or 64×64 graphics, 8×8 cells, bit 7 =
   inverse, CPU paused by DMA (`NENIN`) during video reads.
6. **Do not** implement a 6845 CRTC register file, an 6850 ACIA, or a 40×25 screen for the
   SC/MP/NIBL target — no period software will drive them. `$0C00` is RAM (Elektor map) or
   an INS8154 shadow (MK14 map), not a UART.
7. **ROM supply**: for development, fetch `NIBL/NIBL.bin` (and optionally `NIBLE/NIBLE.bin`,
   `MONITOR/MONITOR.bin`) from
   <https://github.com/ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter>
   — see §4.2 for what is BSD-3 there and what is not. Do **not** vendor the NIBL ROM image
   in your own repo unless you are comfortable with the copyright position; make it
   user-supplied. Reject any GPL source (§4.3).
8. **Cross-check target**: the same repo's `EMULATOR/scmp.py` + `EMULATOR/NIBL.hex` is a
   BSD-3, working NIBL-on-SC/MP setup you can diff behaviour against (safe to read; the GPL
   projects in §4.3 are not).

---

## References

1. theoddys.com — "SC/MP BASIC – NIBL" (NIBL / NIBL-E / NIBL-FP overview, ROM images,
   `NIBL.asm` SBASM rebuild, links to the NS *NIBL Reference Guide* and *Tiny BASIC Users
   Manual*): <https://www.theoddys.com/acorn/scmp/mk14/nibl/nibl.html>
2. theoddys.com — `NIBL.asm` (SBASM rebuild of the National Semiconductor listing; source of
   the `VARS`/`AESTK`/`SBRSTK`/`DOSTAK`/`FORSTK`/`PCSTAK`/`LBUF`/`PGM` addresses and the
   keyword parser): <https://www.theoddys.com/acorn/scmp/mk14/nibl/NIBL.asm>
3. Ronald Dekker, "SC/MP revisited — A SC/MP micro-computer with NIBL Tiny-BASIC"
   (history, Mark Alexander quotes, INS8295/INS8332, page-1 layout, saving programs,
   Flag 0 / Sense B, floating-point interpreter): <https://www.dos4ever.com/SCMP/SCMP.html>
4. Ronald Dekker — "Summary of NIBL statements and commands": <https://www.dos4ever.com/SCMP/NIBL.html>
5. Elektor, May 1979 — "BASIC microcomputer" (SC/MP II card, `IC10 = INS8295N`, 4096-byte
   interpreter, workspace 285 bytes, user program from `$111E`, Flag 0 / Sense B, paper-tape
   relay on Flag 1): <https://www.elektormagazine.com/magazine/elektor-197905/58335>
6. Elektor, May 1979 — "NIBL-E: A BASIC interpreter for the Elektor SC/MP system"
   (D. Hendriksen) — full text + hex listing in the issue PDF:
   <https://ia801000.us.archive.org/28/items/ElektorMagazine/Elektor%5Bnonlinear.ir%5D%201979-05_text.pdf>
   (article also mirrored as a scanned PDF at
   <https://www.theoddys.com/acorn/scmp/mk14/scmp_documents_library/elektor_articles/NIBL-E%20(Elektor%20May%201979).pdf>)
7. Elektor, May 1980 — "BASIC cassette interface – interface and software on one Eurocard"
   ("NIBL doesn't include suitable cassette routines"):
   <https://www.elektormagazine.com/magazine/elektor-198005/44400>
8. moria.de — "SC/MP: CPU card for the NDR Klein computer" (Elektor SC/MP system memory
   map with `$0C00`–`$0FFF` RAM, NIBL-E at `$1000`, SC/MP → SC/MP II clock/micro-cycle
   relationship, the German *SC/MP Microcomputer Handbuch* CRT card):
   <https://www.moria.de/tech/scmp/cpuscmp>
9. moria.de — "SC/MP: Software" (NIBL / NIBL-E / Elbug / ESS archives, software-UART
   notes): <https://www.moria.de/tech/scmp/software>
10. Elektor — "elekterminal: An Affordable Way to Communicate" (Elekterminal specs:
    1024 chars / 16 lines × 64 columns, 75–1200 baud, AY-5-1013 UART, SFF96364 CRT
    controller, TTL or RS-232C):
    <https://www.elektormagazine.com/articles/elekterminal-affordable-way-to-communicate>
11. theoddys.com — "MK14E VDU Operation" (DMA via `NENIN`, 512 bytes shared screen RAM,
    32 lines × 16 chars, 64×64 graphics, character EPROM, invert bit, 4 MHz timing):
    <https://www.theoddys.com/acorn/scmp/scmp_replicas/mk14e/mk14e_vdu/mk14e_vdu_operation.html>
12. theoddys.com — "MK14E VDU" (links `b9`–`b17`, `LK1`–`LK9`, 64K page select, DM8678CAB
    replacement, fonts):
    <https://www.theoddys.com/acorn/scmp/scmp_replicas/mk14e/mk14e_vdu/mk14e_vdu.html>
13. MK14 VDU manual (jmprecision mirror) — "connect b9, b11 and b12 … will now display the
    normal RAM (0F00–0FFF) and extra RAM (0B00→0BFF)":
    <http://jmprecision.co.uk/pgm-download_media.php?name=mk14VDU.pdf>
14. A. A. Berk, *Practical Electronics*, May 1979 — MK14 memory map, cassette interface,
    and PE VDU interface at `X400`–`X7FF` (planetsinclair mirror):
    <https://planetsinclair.meulie.net/computers/mk14/mk14_pe0579.htm>
15. "SC/MP Based Nibbler System" (Digi-Key board running NIBL; bitsavers manual pointer):
    <https://bitsofthegoldenage.org/sc-mp-based-nibbler-system>
16. Phil G — PICL / PICLV2 (genuine 1976 NIBL in PIC ROM, SC/MP emulation, NIBL-E toolkit
    relocated to `$7400`, PAGE2.SYS/PAGE3.SYS, "capitals only" and baud notes):
    <https://www.mccrash-racing.co.uk/philg/picl/picl.htm>
17. NIBL manual text (National Semiconductor, reproduced in the PICL manual PDF) —
    "save a program by listing it with the Paper Tape Punch turned ON":
    <https://www.mccrash-racing.co.uk/philg/picl/SCMPNIBL.PDF>
18. Kris Sekula, MGH8060 (SC/MP II + NIBL SBC, 8255 PPI at `$A000`, memory map,
    CC BY-NC 4.0): <https://github.com/Kris-Sekula/MGH8060>
19. INS8295D part listing — "factory-programmed 32K-bit (4K × 8) mask ROM … National
    Semiconductor SC/MP microprocessor development systems": <https://greenbrookonline.com/products/104146>
20. Erich Küster, `ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter`
    (BSD-3-Clause; ships `NIBL/NIBL.bin`, `NIBLE/NIBLE.bin`, `MONITOR/MONITOR.bin`, the NS
    1976 listing, the Dr. Dobb's 1976 article scan, NIBLFP 12 KB, and the `EMULATOR/`
    Python SC/MP emulator):
    <https://github.com/ekuester/SCMP-INS8060-NIBL-FloatingPoint-TinyBASIC-Interpreter>
21. `kwhr0/emu8060` — SC/MP (II) emulator (MIT): <https://github.com/kwhr0/emu8060>
22. `iruka-git/SCMP2Emulator` (README says MIT, no LICENSE file):
    <https://github.com/iruka-git/SCMP2Emulator>
23. `iruka-git/SCMP3Emulator` (no LICENSE file; "licence follows EmulatorKit";
    "NIBL BASICの著作権はNS社にあります"): <https://github.com/iruka-git/SCMP3Emulator>
24. `iruka-git/SCMP2_NIBLFP_2024BASIC` (no LICENSE file):
    <https://github.com/iruka-git/SCMP2_NIBLFP_2024BASIC>
25. `yanataka60/SC-MP-II-Single-Board-Computer` (MIT):
    <https://github.com/yanataka60/SC-MP-II-Single-Board-Computer>

**⚠ GPL projects referenced for avoidance only — do not read the source:**

26. Pound Shop BASIC, quinapalus — **GPL-2.0**: <https://quinapalus.com/psb.html>
27. SpareTimeGizmos/Emulators (SC/MP-II + NIBL SBC, SC/MP-III + MIBL2) — **GPL-2.0**:
    <https://github.com/SpareTimeGizmos/Emulators>
28. MAME, `src/devices/cpu/scmp/` — **GPL-2.0** (MAME as a whole):
    <https://github.com/mamedev/mame>
29. SC/MP Processor Emulator (SourceForge) — **GPL-3.0**:
    <https://sourceforge.net/projects/scmp-emulator/>

**Background / comparison (not SC/MP, cited to rule things out):**

30. theoddys.com — Acorn 40×25 Teletext VDU interface (memory-mapped character RAM +
    MC6845 + SAA5050, 6502 bus):
    <https://theoddys.com/acorn/acorn_system_hardware/40x25_vdu_(teletext)_interface_board/40x25_vdu_(teletext)_interface_board.html>
31. theoddys.com — Acorn 80×25 VDU interface board (2K screen at `$1000`–`$17FF`,
    MC6845): <https://theoddys.com/acorn/acorn_system_hardware/80x25_vdu_interface_board/80x25_vdu_interface_board.html>
32. Elektor, September 1983 — "VDU card – video for computers" (Junior Computer / 6502,
    6845 + 2K 6116 video RAM):
    <https://www.elektormagazine.com/magazine/elektor-198309/45143>
33. retro.hansotten.nl — Elekterminal article archive:
    <http://retro.hansotten.nl/6502-sbc/elektuur-junior/junior/elekterminal>
34. "An introduction to the NSC INS8073" (SC/MP III, NIBL2 in on-chip mask ROM):
    <https://8073sbc.wordpress.com/2019/05/09/an-introduction-to-the-nsc-ins8073-2>

---

### Notes on source reliability

* The `NIBL.asm` address table (§1.4) and the keyword list (§5.2) come from a 2024 SBASM
  re-formatting of a National Semiconductor listing. They agree with the period
  documentation to within 2 bytes on the program-start address, which is called out in §1.4.
* The NIBL-E hex listing and the "second start address" (`rulFF0ru` in the OCR) come from a
  text-layer OCR of the Elektor May 1979 issue; the OCR mangles some hex digits (`21 IF`
  = `211F`, `111Eh` is fine). Verify against the scanned pages before relying on an exact
  address.
* The MK14 VDU material (theoddys) is derived from the original Sinclair/Science of
  Cambridge board and a modern replica, cross-checked against the PE May 1979 article and
  the MK14 VDU manual's bring-up text.
* Statements about the *German* CRT card are from a single second-hand source
  ([moria.de](https://www.moria.de/tech/scmp/cpuscmp)) and are unverified beyond it.
