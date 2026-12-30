# The built-in BASIC

A reference for the clean-room SC/MP II BASIC that sits in the emulator's
built-in ROM (`crates/core/rom/basic.asm`). It lists every keyword the
interpreter knows, what each one does, the operators, the error reports and the
limits the workspace imposes.

## 1. Getting to the prompt

Start the emulator with the built-in ROM in the socket. The ROM clears the
screen, prints its banner and prompts:

```
SC/MP II BASIC

READY
```

Click the VDU to give it the keyboard focus, then type. Every key reaches the
emulated machine as one byte.

- `Enter` (carriage return) submits the line.
- `Backspace` (code `0x08`) deletes the last character typed on the line.
- Keys are echoed in capitals: lowercase `a`-`z` are converted to `A`-`Z`
  before the line reaches the interpreter, so `print 1+1` is the same as
  `PRINT 1+1`.
- `Esc` while the VDU has the focus, or `Machine > Stop program`, sets the host
  break request. The interpreter polls it once per statement and while it waits
  at the keyboard, prints `?BREAK` and returns to the prompt.

## 2. Two ways to type a line

| What you type | What happens |
| --- | --- |
| A line that starts with a digit, e.g. `10 PRINT "HI"` | The line is **stored** in the program. Typing a number with no statement after it deletes that line. |
| Anything else, e.g. `PRINT 2+3` or `RUN` | The line is **executed immediately** and not stored. |

Statements are separated by `:`, so `10 A=1:B=2:PRINT A+B` is one stored line
with three statements. Spaces are ignored between tokens.

## 3. Numbers

- 16-bit signed two's complement integers, range `-32768` to `32767`.
- Decimal digits only: no fractions, no exponent, no hexadecimal.
- Arithmetic wraps silently on overflow; there is no overflow report.
- Printing shows `-` for a negative number and leaves leading zeros out, so
  `PRINT 2+3*4` prints `14`.

## 4. Variables

- 26 scalar variables named `A` to `Z`. The name is a single letter; `AB` is not
  a variable.
- Each holds one 16-bit signed value.
- `RUN` sets all 26 to zero. `NEW` and `LOAD` do not touch them.

## 5. Functions

There are none. The interpreter has no built-in functions: no `ABS`, `SGN`,
`INT`, `RND`, `PEEK`, `POKE`, `LEN`, `CHR$`, `MID$` or user-defined `FN`.
Expressions are built from numbers, variables, parentheses and the operators
below, and nothing else. There are no string variables, arrays or `DATA`
statements either; a quoted string exists only as an item inside `PRINT`.

## 6. Operators

Listed from the tightest binding to the loosest:

| Precedence | Operators | Notes |
| --- | --- | --- |
| 3 (highest) | `-x` | Unary minus. `+x` is also accepted and does nothing. |
| 2 | `*` `/` | Integer multiply and divide. |
| 1 | `+` `-` | Add and subtract. |
| 0 (lowest) | `=` `<>` `<` `>` `<=` `>=` | Comparisons; compare as signed 16-bit values. |

- Parentheses `(` `)` override precedence and nest up to 8 deep.
- A comparison yields `1` when it is true and `0` when it is false, so
  comparisons can be used as arithmetic values.
- All operators of the same precedence associate left to right.
- Division is implemented as repeated subtraction of the divisor, so it is only
  reliable for non-negative operands. Dividing by zero reports `?DIV0`.
- `<>` means "not equal"; `<` and `>` are read first and the following `=`
  widens them to `<=` and `>=`.

Examples:

```
PRINT 2+3*4                -> 14
PRINT (2+3)*4              -> 20
PRINT -7+2                 -> -5
PRINT 3<5                  -> 1
PRINT A=0                  -> 1 when A is zero
```

## 7. Commands and statements

Seventeen keywords are recognised. A word that is not one of them and is longer
than one letter reports `?SNTX`; a single letter followed by `=` is taken as an
assignment (see `LET`).

| Keyword | Form | What it does |
| --- | --- | --- |
| `PRINT` | `PRINT item [, item ...]` | Print strings and expressions |
| `LET` | `LET v=expr` | Assign to a variable |
| `IF` | `IF expr THEN statement` | Conditional |
| `GOTO` | `GOTO expr` | Jump to a line |
| `GOSUB` | `GOSUB expr` | Call a subroutine |
| `RETURN` | `RETURN` | Return from a subroutine |
| `FOR` | `FOR v=a TO b [STEP c]` | Start a counted loop |
| `NEXT` | `NEXT v` | End a counted loop |
| `INPUT` | `INPUT v` | Read a number from the keyboard |
| `REM` | `REM text` | Comment |
| `END` | `END` | Stop the program |
| `NEW` | `NEW` | Empty the program |
| `LIST` | `LIST [n]` | List the program |
| `RUN` | `RUN` | Run the program |
| `CLS` | `CLS` | Clear the screen |
| `SAVE` | `SAVE` | Stream the program out to the host |
| `LOAD` | `LOAD` | Read the program in from the host |

### PRINT

```
PRINT "HELLO WORLD"
PRINT 2+3*4
PRINT "I IS ";I
```

- Items are string literals in double quotes or expressions, and are printed one
  after another with nothing between them.
- `,` between items prints nothing and leaves the newline in place:
  `PRINT 4," SQUARED IS ",16` prints `4 SQUARED IS 16` and ends the line.
- `;` between items prints nothing either, and holds the newline back: if any
  `;` is used in the `PRINT`, no newline is printed when the statement ends.
  Use it to build a line across several `PRINT`s or to keep the cursor on the
  line.
- Neither separator tabs to a column.
- `PRINT` with nothing after it prints a blank line.
- A `PRINT` ends at `:` or at the end of the line.
- An unterminated string prints to the end of the line; it is not an error.
- Numbers are printed exactly as described in section 3, with no leading or
  trailing space added.

### LET

```
LET A=6
LET B=A*7
```

The `LET` keyword is optional: a single letter followed by `=` is an assignment,
so `Z=9` and `LET Z=9` do the same thing. The right-hand side is any expression
(section 6). A word of two or more letters that is not a keyword reports
`?SNTX`.

### IF

```
IF A=0 THEN PRINT "ZERO"
IF A>B THEN GOTO 100
IF A THEN B=B+1
```

- `THEN` is optional; after the expression the interpreter tests the value.
- A non-zero value means true: the statement after `THEN` runs and execution
  continues after it (normally at the next `:` or the next line).
- A zero value means false: the **whole rest of the line** is skipped,
  including anything after a `:` on that line.
- There is no `ELSE`.

### GOTO

```
GOTO 10
GOTO L+1
```

The target may be an expression. A line number that is not in the program
reports `?NOGO`.

### GOSUB and RETURN

```
10 GOSUB 100
20 END
100 PRINT "IN A SUBROUTINE"
110 RETURN
```

- `GOSUB` saves the position to come back to and jumps to the target line; the
  target may be an expression, and a missing line reports `?NOGO`.
- `RETURN` resumes after the `GOSUB` that called the subroutine.
- `RETURN` with no `GOSUB` outstanding reports `?RTRN`.
- Only 4 `GOSUB` frames exist: a fifth nested call reports `?RTRN`.

### FOR and NEXT

```
10 FOR I=1 TO 10
20 PRINT I
30 NEXT I
```

- `FOR v=a TO b [STEP c]`: `TO` is required; `STEP` is optional and defaults to
  `1`. The step may be negative, which counts down.
- The variables and limits are expressions and are evaluated once, when the
  `FOR` statement runs.
- The body always runs at least once: the test is made at `NEXT`, which adds the
  step to the variable and then continues while the variable is `<=` the limit
  (step positive) or `>=` the limit (step negative). On finishing, the frame is
  discarded and control continues after the `NEXT`.
- `NEXT v` must name the variable of the innermost `FOR`. A wrong name or a
  `NEXT` with no `FOR` reports `?NEXT`; a `NEXT` with no variable at all reports
  `?SNTX`.
- Only 2 `FOR` frames exist: a third nested `FOR` reports `?NEXT`.

Counting down:

```
10 FOR I=5 TO 1 STEP -1
20 PRINT I
30 NEXT I
```

### INPUT

```
10 INPUT A
20 PRINT A*2
```

- Prints `?`, waits for a line of keyboard input and stores the number in the
  variable.
- Only decimal digits are accepted: the line is parsed as an unsigned decimal
  number. A sign or any other character reports `?SNTX`.
- The break request ends the wait, so a program parked in `INPUT` can be stopped
  with `Esc`.

### REM

```
10 REM THIS LINE IS IGNORED
```

The rest of the line is skipped. Nothing on it is stored or executed.

### END

Stops the running program and returns to the prompt. The program stays in
memory. A program that runs off its last line also stops and returns to the
prompt.

### NEW

Empties the program. Variables keep the values they had.

### CLS

Clears the screen and homes the cursor.

### LIST

```
LIST            list the whole program
LIST 100        list from line 100 to the end
```

Each line is printed as its number, one space, then the stored text:

```
10 PRINT "HI"
20 END
```

### RUN

Sets all 26 variables to zero, empties the `FOR` and `GOSUB` stacks and runs the
program from its first line. `RUN` may be typed at the prompt, or used inside a
program to restart it.

### SAVE and LOAD

`SAVE` and `LOAD` move the program through the program store: the byte-stream
device at `0xF010`-`0xF012` that the application turns into the program file on
the host's disk.

- `SAVE` streams the stored lines out. The application then writes them to the
  program file atomically (`craft-atomic`).
- `LOAD` replaces the program with the lines the application offers from that
  file. The interpreter does not test the store's status bits, so a host-side
  failure shows in the status bar rather than from BASIC.
- The byte stream is the program's record list, not plain text: for each line a
  length byte, the line number as two bytes (high then low) and the statement
  text, ended by a zero length byte.

## 8. Error reports

Every report ends the running program and returns to the prompt; the program
stays in memory.

| Report | Meaning |
| --- | --- |
| `?SNTX` | Syntax: an unknown word, a malformed expression, an unclosed parenthesis, `NEXT` with no variable, non-numeric `INPUT`, a keyword longer than 8 letters, or a stray character |
| `?NOGO` | `GOTO` or `GOSUB` to a line number that is not in the program |
| `?DIV0` | Division by zero |
| `?NEXT` | `NEXT` without a matching `FOR`, a `NEXT` naming the wrong variable, or the `FOR` stack is full (2 frames) |
| `?RTRN` | `RETURN` without a `GOSUB`, or the `GOSUB` stack is full (4 frames) |
| `?AREA` | The program would no longer fit in the program area |
| `?BREAK` | The host asked the program to stop (`Esc` or `Machine > Stop program`) |

## 9. Limits

| Limit | Value |
| --- | --- |
| Number range | 16-bit signed, `-32768` to `32767`, wrapping on overflow |
| Variables | 26, `A` to `Z` |
| Line numbers | 1 to 32767, stored as a signed 16-bit value |
| Program area | `0x2100` to `0x2EFF`, 3,584 bytes |
| Cost of a line | 4 bytes plus the length of its text (length, number high, number low, text, terminator) |
| Input line | 256 bytes at `0x2000`; the ROM does not stop you typing past it, so keep lines under 255 characters |
| Expression depth | 8 values and 8 operators on the two stacks |
| `FOR` nesting | 2 frames |
| `GOSUB` nesting | 4 frames |
| Keyword length | 8 letters |
| Screen | 16 rows by 64 columns; output scrolls when it reaches the bottom |

## 10. Worked example

```
10 REM SQUARES, THEN HALVE A NUMBER YOU TYPE
20 FOR N=1 TO 5
30 PRINT N," SQUARED IS ",N*N
40 NEXT N
50 INPUT A
60 IF A<=0 THEN GOTO 90
70 PRINT A," DIVIDED BY 2 IS ",A/2
80 GOTO 100
90 PRINT "MUST BE POSITIVE"
100 END
```

Type it, run `LIST` to see it, `RUN` to run it, and `SAVE` to write it to the
program file. While it runs, `Esc` stops it with `?BREAK`.

## 11. Related documents

- `README.md` - the emulator as a whole, including the I/O page registers.
- `SPEC.md` - the full specification of the machine and the interpreter.
- `docs/nibl-system-notes.md` - how a NIBL system is laid out in memory.
