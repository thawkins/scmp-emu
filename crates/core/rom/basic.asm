; ---------------------------------------------------------------------------
; SC/MP II built-in ROM: a clean-room integer BASIC in the spirit of NIBL.
;
; Assembled by `scmp-core`'s own assembler at start-up (see src/rom.rs).
;
; Register conventions:
;   P0  the program counter
;   P1  the text pointer: the character the interpreter is looking at
;   P2  0xF060, the workspace base. Fixed workspace locations are addressed
;       with a negative displacement from it; the 128-byte array window at
;       0xF060..0xF0DF is addressed with `E` as the offset (0x80(p2)), so a
;       variable index can simply be put in E
;   P3  the subroutine return address (see the `call` and `ret` pseudo-ops)
;
; A routine that calls another saves P3 into its own slot with `savep3` and
; restores it with `loadp3`, because the SC/MP has only the one return
; register.
;
; Numbers are 16-bit two's complement integers. The program is stored in the
; RAM just above the input buffer as a list of records
;     [length, number high, number low, text...]
; where a length of zero marks the end of the program.
; ---------------------------------------------------------------------------

; --- I/O registers, as displacements from P2 = 0xF060 ----------------------
        .equ  VDU_DATA,     -96       ; 0xF000  write a character
        .equ  VDU_CONTROL,  -95       ; 0xF001  bit 0 clear screen, bit 1 home
        .equ  VDU_STATUS,   -94       ; 0xF002  bit 0 = key waiting
        .equ  VDU_KEYBOARD, -93       ; 0xF003  read the next key
        .equ  VDU_BREAK,    -90       ; 0xF006  the host asks to stop the program
        .equ  TAPE_COMMAND, -80       ; 0xF010  1 save, 2 load, 3 end
        .equ  TAPE_DATA,    -79       ; 0xF011  program byte stream
        .equ  TAPE_STATUS,  -78       ; 0xF012  bit 0 ready, bit 1 eof, bit 2 err

; --- fixed scratch, displacements from P2 (0xF020..0xF05F) -----------------
        .equ  RESULT_HI,    -64       ; 0xF020  the value of an expression
        .equ  RESULT_LO,    -63
        .equ  TMP0_HI,      -62       ; 0xF022  scratch pair
        .equ  TMP0_LO,      -61
        .equ  TMP1_HI,      -60       ; 0xF024  scratch pair
        .equ  TMP1_LO,      -59
        .equ  PARSE_HI,     -58       ; 0xF026  number being parsed / scratch
        .equ  PARSE_LO,     -57
        .equ  TEXT_LO,      -56       ; 0xF028  saved text pointer
        .equ  TEXT_HI,      -55
        .equ  LINENO_HI,    -54       ; 0xF02A  the line being executed
        .equ  LINENO_LO,    -53
        .equ  RECPTR_LO,    -52       ; 0xF02C  the record being executed
        .equ  RECPTR_HI,    -51
        .equ  SAVE1,        -50       ; 0xF02E  P3 slots, two bytes each
        .equ  SAVE2,        -48       ; 0xF030
        .equ  SAVE3,        -46       ; 0xF032
        .equ  SAVE4,        -44       ; 0xF034
        .equ  SAVE5,        -42       ; 0xF036
        .equ  SAVE6,        -40       ; 0xF038
        .equ  PTMP_LO,      -38       ; 0xF03A  pointer scratch
        .equ  PTMP_HI,      -37
        .equ  COUNT,        -36       ; 0xF03C  byte counter
        .equ  ENTLEN,       -35       ; 0xF03D  second byte counter
        .equ  CHAR,         -34       ; 0xF03E  character scratch
        .equ  SCRATCH,      -33       ; 0xF03F
        .equ  EXPECT,       -32       ; 0xF040  expression: operand (1) or operator (0)
        .equ  OP,           -31       ; 0xF041  operator being parsed
        .equ  TMPBYTE,      -30       ; 0xF042
        .equ  DIGITS,       -29       ; 0xF043..0xF048  number printing buffer
        .equ  LINENUM_HI,   -23       ; 0xF049  the line number just typed
        .equ  LINENUM_LO,   -22
        .equ  SCRATCH2,     -21       ; 0xF04B
        .equ  SRC_LO,       -20       ; 0xF04C  program shuffle pointers
        .equ  SRC_HI,       -19
        .equ  DEST_LO,      -18       ; 0xF04E
        .equ  DEST_HI,      -17
        .equ  GOSUBPTR,     -16       ; 0xF050  next free byte of the GOSUB stack
        .equ  FORPTR,       -15       ; 0xF051  next free byte of the FOR stack
        .equ  TEXTLEN,      -14       ; 0xF052  length of the line being stored
        .equ  SAVE7,        -12       ; 0xF054  P3 slots for the leaf helpers
        .equ  SAVE8,        -10       ; 0xF056
        .equ  SAVE9,        -8       ; 0xF058
        .equ  SAVE10,       -6       ; 0xF05A
        .equ  SAVE11,       -4       ; 0xF05C

; --- the 128-byte array window, offsets from P2 = 0xF060 -------------------
        .equ  VARS,         0x00      ; 26 variables, two bytes each: 0x00..0x33
        .equ  VSTACK,       0x34      ; value stack, 8 entries of two bytes
        .equ  OSTACK,       0x44      ; operator stack, 8 entries
        .equ  VDEPTH,       0x4C
        .equ  ODEPTH,       0x4D
        .equ  FORSTACK,     0x4E      ; FOR frames, 9 bytes each: 0x4E..0x5F
        .equ  GOSUBSTACK,   0x60      ; GOSUB frames, 4 bytes each: 0x60..0x6F
        .equ  CURVAR,       0x75      ; the variable letter being used
        .equ  OPCODE,       0x76      ; the operator being applied
        .equ  LINEMODE,     0x77      ; 1 while executing a stored line
        .equ  TOKBUF,       0x78      ; 8 bytes: the keyword just scanned

; --- the input line buffer, in RAM (addressed through P1). The built-in ROM is
;     bigger than 4 KiB, so the machine's ROM window is 8 KiB and RAM starts
;     at 0x2000 ------------------------------------------------------------
        .equ  INBUF,        0x2000

; --- program storage ------------------------------------------------------
        .equ  PROG,         0x2100
        .equ  PROG_LIMIT,   0x2F00
        .equ  FOR_FRAME,    9

; --- operator codes: the high nibble is the precedence ---------------------
        .equ  OP_ADD,       0x11
        .equ  OP_SUB,       0x12
        .equ  OP_MUL,       0x23
        .equ  OP_DIV,       0x24
        .equ  OP_EQ,        0x05
        .equ  OP_NE,        0x06
        .equ  OP_LT,        0x07
        .equ  OP_GT,        0x08
        .equ  OP_LE,        0x09
        .equ  OP_GE,        0x0A
        .equ  OP_NEG,       0x3B
        .equ  OP_LPAREN,    0x0F
        .equ  OP_RPAREN,    0x0E

; ===========================================================================
        .org  0x0000

; --- reset: set up the workspace pointer, clear the screen, greet ----------
reset:  ldi   #F0
        xpah  p2
        ldi   #60
        xpal  p2                      ; P2 = 0xF060, the workspace base
        ldi   #03
        st    VDU_CONTROL(p2)         ; clear the screen and home the cursor
        ldi   FORSTACK
        st    FORPTR(p2)
        ldi   GOSUBSTACK
        st    GOSUBPTR(p2)
        call  prog_init
        lp1   banner
        call  puts

; --- ready: print the prompt, then read and dispatch a line ---------------
ready:  lp1   prompt
        call  puts
command:
        call  read_line               ; leaves P1 at the start of the line
        call  skip_spaces
        ld    0(p1)
        jz    command                 ; an empty line
        call  is_digit
        jz    numbered_line
        ldi   0
        st    LINEMODE(p2)            ; a direct command
        call  execute_statements
        ldi   0
        st    LINEMODE(p2)
        jmp   ready

; --- a numbered line: store it in the program (or delete it) --------------
numbered_line:
        call  store_numbered
        jmp   ready

banner: .byte #0D, #0A
        .text "SC/MP II BASIC"
        .byte #0D, #0A, 0
prompt: .byte #0D, #0A
        .text "READY"
        .byte #0D, #0A, 0
msg_syntax:
        .byte #0D, #0A
        .text "?SNTX"
        .byte #0D, #0A, 0
msg_nogo:
        .byte #0D, #0A
        .text "?NOGO"
        .byte #0D, #0A, 0
msg_div0:
        .byte #0D, #0A
        .text "?DIV0"
        .byte #0D, #0A, 0
msg_next:
        .byte #0D, #0A
        .text "?NEXT"
        .byte #0D, #0A, 0
msg_rtrn:
        .byte #0D, #0A
        .text "?RTRN"
        .byte #0D, #0A, 0
msg_area:
        .byte #0D, #0A
        .text "?AREA"
        .byte #0D, #0A, 0
msg_break:
        .byte #0D, #0A
        .text "?BREAK"
        .byte #0D, #0A, 0

; ===========================================================================
; puts: print the NUL-terminated string at P1, leaving P1 past the NUL.
; ===========================================================================
puts:   ld    @1(p1)
        jz    puts_done
        st    VDU_DATA(p2)
        jmp   puts
puts_done:
        ret

; ===========================================================================
; putc: write the character in ACC to the VDU. `call` preserves ACC, so a
; routine can load it, call putc and go on.
; ===========================================================================
putc:   st    VDU_DATA(p2)
        ret

; ===========================================================================
; getc: wait for a key and return it in ACC.
;
; While it waits it also polls the break register, so a program parked in INPUT
; can still be stopped from the host. A break requested while no program is
; running (LINEMODE is zero) is taken and ignored.
; ===========================================================================
getc:   ld    VDU_STATUS(p2)
        jnz   getc_ready
        ld    VDU_BREAK(p2)
        jz    getc
        ld    LINEMODE(p2)
        jnz   bas_break
        jmp   getc
getc_ready:
        ld    VDU_KEYBOARD(p2)
        ret

; ===========================================================================
; read_line: read a line into INBUF, echoed in capitals, and leave P1 at its
; start with the line NUL-terminated.
; ===========================================================================
read_line:
        savep3 SAVE1
        ldi   <INBUF
        xpal  p1
        ldi   >INBUF
        xpah  p1
        ldi   0
        st    COUNT(p2)
rl_next:
        call  getc
        xae
        ldi   #0D
        scl
        cae
        jz    rl_cr
        ldi   #08
        scl
        cae
        jz    rl_backspace
        ; capitals only, as the period terminal was
        lde
        scl
        cai   #0x61
        ani   #0x80
        jnz   rl_store
        lde
        scl
        cai   #0x7B
        ani   #0x80
        jz    rl_store
        lde
        scl
        cai   #0x20
        xae
rl_store:
        lde
        st    @1(p1)
        call  putc
        ild   COUNT(p2)
        jmp   rl_next
rl_backspace:
        ld    COUNT(p2)
        jz    rl_next
        dld   COUNT(p2)
        ld    @-1(p1)
        ldi   #08
        call  putc
        ldi   #20
        call  putc
        ldi   #08
        call  putc
        jmp   rl_next
rl_cr:
        ldi   #0D
        call  putc
        ldi   #0A
        call  putc
        ldi   0
        st    @1(p1)
        ldi   <INBUF
        xpal  p1
        ldi   >INBUF
        xpah  p1
        loadp3 SAVE1
        ret

; ===========================================================================
; skip_spaces: advance P1 past any spaces.
; ===========================================================================
skip_spaces:
        ld    0(p1)
        scl
        cai   #0x20
        jnz   skip_spaces_done
        ld    @1(p1)
        jmp   skip_spaces
skip_spaces_done:
        ret

; ===========================================================================
; is_digit / is_letter: ACC = 0 when the character in ACC is one, 1 if not.
; ===========================================================================
is_digit:
        st    CHAR(p2)
        scl
        cai   #0x30
        ani   #0x80
        jnz   is_digit_no
        ld    CHAR(p2)
        scl
        cai   #0x3A
        ani   #0x80
        jz    is_digit_no
        ldi   0
        ret
is_digit_no:
        ldi   1
        ret

is_letter:
        st    CHAR(p2)
        scl
        cai   #0x41
        ani   #0x80
        jnz   is_letter_no
        ld    CHAR(p2)
        scl
        cai   #0x5B
        ani   #0x80
        jz    is_letter_no
        ldi   0
        ret
is_letter_no:
        ldi   1
        ret

; ===========================================================================
; parse_number: parse the decimal number at P1 into PARSE, leaving P1 past its
; digits. ACC = 0 on success, 1 when there was no digit.
; ===========================================================================
parse_number:
        savep3 SAVE9
        ldi   0
        st    PARSE_HI(p2)
        st    PARSE_LO(p2)
        st    COUNT(p2)
pn_loop:
        ld    0(p1)
        call  is_digit
        jnz   pn_end
        ld    0(p1)
        scl
        cai   #0x30
        st    SCRATCH(p2)             ; the digit
        call  mul10                   ; PARSE = PARSE * 10
        ld    SCRATCH(p2)
        ccl
        add   PARSE_LO(p2)
        st    PARSE_LO(p2)
        ldi   0
        add   PARSE_HI(p2)
        st    PARSE_HI(p2)
        ild   COUNT(p2)
        ld    @1(p1)
        jmp   pn_loop
pn_end:
        ld    COUNT(p2)
        jz    pn_fail
        loadp3 SAVE9
        ldi   0
        ret
pn_fail:
        loadp3 SAVE9
        ldi   1
        ret

; --- mul10: PARSE = PARSE * 10 (16-bit, no overflow check) -----------------
mul10:
        ; PARSE = PARSE * 10, as eight shifted copies plus two plain ones
        ld    PARSE_HI(p2)
        st    TMP1_HI(p2)
        ld    PARSE_LO(p2)
        st    TMP1_LO(p2)
        ldi   3
        st    ENTLEN(p2)
m10_shift:
        ccl
        ld    PARSE_LO(p2)
        xae
        lde
        ade
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        xae
        lde
        ade
        st    PARSE_HI(p2)
        dld   ENTLEN(p2)
        jnz   m10_shift
        ldi   2
        st    ENTLEN(p2)
m10_add:
        ccl
        ld    PARSE_LO(p2)
        add   TMP1_LO(p2)
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        add   TMP1_HI(p2)
        st    PARSE_HI(p2)
        dld   ENTLEN(p2)
        jnz   m10_add
        ret

; ===========================================================================
; print_number: print the signed 16-bit value in RESULT in decimal.
; ===========================================================================
print_number:
        savep3 SAVE7
        ld    RESULT_HI(p2)
        ani   #0x80
        jz    pnum_positive
        ldi   #'-'
        call  putc
        scl
        ldi   0
        cad   RESULT_LO(p2)
        st    RESULT_LO(p2)
        ldi   0
        cad   RESULT_HI(p2)
        st    RESULT_HI(p2)
pnum_positive:
        ; the divisor table pointer lives in RAM, because `call putc` overwrites P3
        ldi   <divisors
        st    SRC_LO(p2)
        ldi   >divisors
        st    SRC_HI(p2)
        ldi   5
        st    ENTLEN(p2)              ; five divisors to go
        ldi   0
        st    TMPBYTE(p2)             ; no digit printed yet
pnum_digit:
        ld    SRC_LO(p2)
        xpal  p3
        ld    SRC_HI(p2)
        xpah  p3
        ld    @1(p3)
        st    TMP0_HI(p2)
        ld    @1(p3)
        st    TMP0_LO(p2)
        ldi   0
        xpal  p3
        st    SRC_LO(p2)
        ldi   0
        xpah  p3
        st    SRC_HI(p2)
        ld    TMP0_HI(p2)
        or    TMP0_LO(p2)
        jz    pnum_done               ; the table ends with a zero word
        dld   ENTLEN(p2)
        ldi   0
        st    CHAR(p2)                ; the digit
pnum_subtract:
        scl
        ld    RESULT_LO(p2)
        cad   TMP0_LO(p2)
        st    SCRATCH(p2)
        ld    RESULT_HI(p2)
        cad   TMP0_HI(p2)
        st    SCRATCH2(p2)
        ldi   0
        adi   0                       ; ACC = the carry: 1 while RESULT >= TMP0
        jz    pnum_emit
        ld    SCRATCH(p2)
        st    RESULT_LO(p2)
        ld    SCRATCH2(p2)
        st    RESULT_HI(p2)
        ild   CHAR(p2)
        jmp   pnum_subtract
pnum_emit:
        ; a leading zero is left out, but the last digit always shows
        ld    CHAR(p2)
        jnz   pnum_print
        ld    TMPBYTE(p2)
        jnz   pnum_print
        ld    ENTLEN(p2)
        jnz   pnum_skip
pnum_print:
        ldi   1
        st    TMPBYTE(p2)
        ld    CHAR(p2)
        ccl
        adi   #0x30
        call  putc
pnum_skip:
        jmp   pnum_digit
pnum_done:
        loadp3 SAVE7
        ret

divisors:
        .word 10000, 1000, 100, 10, 1, 0

; ===========================================================================
; prog_init: make the program empty.
; ===========================================================================
prog_init:
        ldi   <PROG
        xpal  p1
        ldi   >PROG
        xpah  p1
        ldi   0
        st    @1(p1)
        ret

; ===========================================================================
; save_text / restore_text: park P1 in TEXT. save_text leaves P1 unchanged.
; ===========================================================================
save_text:
        ldi   0
        xpal  p1
        st    TEXT_LO(p2)
        ldi   0
        xpah  p1
        st    TEXT_HI(p2)
        ld    TEXT_LO(p2)
        xpal  p1
        ld    TEXT_HI(p2)
        xpah  p1
        ret

restore_text:
        ld    TEXT_LO(p2)
        xpal  p1
        ld    TEXT_HI(p2)
        xpah  p1
        ret

; ===========================================================================
; enter_line: P1 points at a record; set RECPTR and LINENO from it and leave
; P1 at the text.
; ===========================================================================
enter_line:
        ldi   0
        xpal  p1
        st    RECPTR_LO(p2)
        ldi   0
        xpah  p1
        st    RECPTR_HI(p2)
        ld    RECPTR_LO(p2)
        xpal  p1
        ld    RECPTR_HI(p2)
        xpah  p1
        ld    1(p1)
        st    LINENO_HI(p2)
        ld    2(p1)
        st    LINENO_LO(p2)
        ld    @1(p1)                  ; the length byte
        ld    @1(p1)                  ; the number, high
        ld    @1(p1)                  ; the number, low
        ret

; ===========================================================================
; next_line: move to the record after RECPTR. ACC = 1 when the program ended.
; ===========================================================================
next_line:
        savep3 SAVE11
        ld    RECPTR_LO(p2)
        xpal  p1
        ld    RECPTR_HI(p2)
        xpah  p1
        ld    0(p1)
        jz    next_line_end           ; a terminator: nothing runs after us
        st    ENTLEN(p2)
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
next_line_skip:
        ld    ENTLEN(p2)
        jz    next_line_terminate
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   next_line_skip
next_line_terminate:
        ld    @1(p1)
        jmp   next_line_here
next_line_here:
        ld    0(p1)
        jz    next_line_end
        call  enter_line
        loadp3 SAVE11
        ldi   0
        ret
next_line_end:
        loadp3 SAVE11
        ldi   1
        ret

; ===========================================================================
; find_line: search the program for the number in LINENUM. ACC = 0 and the
; record entered when it is there, 1 when it is not.
; ===========================================================================
find_line:
        savep3 SAVE10
        ldi   <PROG
        xpal  p1
        ldi   >PROG
        xpah  p1
fl_loop:
        ld    0(p1)
        jz    fl_not_found
        ld    1(p1)
        st    SCRATCH(p2)
        ld    2(p1)
        st    SCRATCH2(p2)
        scl
        ld    SCRATCH2(p2)
        cad   LINENUM_LO(p2)
        jnz   fl_next
        ld    SCRATCH(p2)
        cad   LINENUM_HI(p2)
        jnz   fl_next
        call  enter_line
        loadp3 SAVE10
        ldi   0
        ret
fl_next:
        ld    0(p1)
        st    ENTLEN(p2)
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
fl_skip:
        ld    ENTLEN(p2)
        jz    fl_terminate
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   fl_skip
fl_terminate:
        ld    @1(p1)
        jmp   fl_loop
fl_not_found:
        loadp3 SAVE10
        ldi   1
        ret

; ===========================================================================
; find_insert: leave P1 (and PTMP) at the first record whose number is not
; less than LINENUM, or at the terminator.
; ===========================================================================
find_insert:
        ldi   <PROG
        xpal  p1
        ldi   >PROG
        xpah  p1
fi_loop:
        ld    0(p1)
        jz    fi_done
        ld    1(p1)
        st    SCRATCH(p2)
        ld    2(p1)
        st    SCRATCH2(p2)
        scl
        ld    SCRATCH2(p2)
        cad   LINENUM_LO(p2)
        ld    SCRATCH(p2)
        cad   LINENUM_HI(p2)
        ani   #0x80
        jz    fi_done                 ; the record's number >= the target
        ld    0(p1)
        st    ENTLEN(p2)
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
fi_skip:
        ld    ENTLEN(p2)
        jz    fi_terminate
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   fi_skip
fi_terminate:
        ld    @1(p1)
        jmp   fi_loop
fi_done:
        ldi   0
        xpal  p1
        st    PTMP_LO(p2)
        ldi   0
        xpah  p1
        st    PTMP_HI(p2)
        ld    PTMP_LO(p2)
        xpal  p1
        ld    PTMP_HI(p2)
        xpah  p1
        ret

; ===========================================================================
; store_numbered: store the numbered line at P1 in the program, or delete the
; line when nothing follows the number.
; ===========================================================================
store_numbered:
        savep3 SAVE2
        call  parse_number
        jnz   err_syntax
        ld    PARSE_HI(p2)
        st    LINENUM_HI(p2)
        ld    PARSE_LO(p2)
        st    LINENUM_LO(p2)
        call  skip_spaces
        call  save_text               ; TEXT = where the statement text starts
        ; measure the text
        ldi   0
        st    TEXTLEN(p2)
sn_measure:
        ld    0(p1)
        jz    sn_measured
        ild   TEXTLEN(p2)
        ld    @1(p1)
        jmp   sn_measure
sn_measured:
        ld    TEXTLEN(p2)
        jz    sn_delete
        call  find_insert             ; PTMP = the insertion address
        call  prog_make_room          ; shift the tail up by 3 + TEXTLEN
        ; write the record at PTMP
        ld    PTMP_LO(p2)
        xpal  p1
        ld    PTMP_HI(p2)
        xpah  p1
        ld    TEXTLEN(p2)
        st    @1(p1)                  ; the length
        ld    LINENUM_HI(p2)
        st    @1(p1)
        ld    LINENUM_LO(p2)
        st    @1(p1)                  ; the text follows
        ; copy the text from TEXT
        ld    TEXTLEN(p2)
        st    ENTLEN(p2)
        ld    TEXT_LO(p2)
        xpal  p3
        ld    TEXT_HI(p2)
        xpah  p3
sn_copy:
        ld    ENTLEN(p2)
        jz    sn_terminate
        ld    @1(p3)
        st    @1(p1)
        dld   ENTLEN(p2)
        jmp   sn_copy
sn_terminate:
        ldi   0
        st    @1(p1)                  ; the end of the line's text
        jmp   sn_done
sn_delete:
        call  find_insert
        ld    0(p1)
        jz    sn_done                 ; the program has no such line
        ld    1(p1)
        st    SCRATCH(p2)
        ld    2(p1)
        st    SCRATCH2(p2)
        scl
        ld    SCRATCH2(p2)
        cad   LINENUM_LO(p2)
        jnz   sn_done
        ld    SCRATCH(p2)
        cad   LINENUM_HI(p2)
        jnz   sn_done
        ; the record is here: shift everything after it down over it
        ld    0(p1)
        st    TEXTLEN(p2)             ; the length of the record being removed
        ldi   0
        xpal  p1
        st    SRC_LO(p2)
        ldi   0
        xpah  p1
        st    SRC_HI(p2)              ; SRC = the record
        ; DEST = SRC + 4 + length
        ccl
        ld    SRC_LO(p2)
        adi   4
        st    DEST_LO(p2)
        ld    SRC_HI(p2)
        adi   0
        st    DEST_HI(p2)
        ccl
        ld    DEST_LO(p2)
        add   TEXTLEN(p2)
        st    DEST_LO(p2)
        ld    DEST_HI(p2)
        adi   0
        st    DEST_HI(p2)
        call  prog_shift_down
sn_done:
        loadp3 SAVE2
        ret

; --- prog_make_room: open a gap of 3 + TEXTLEN bytes at PTMP by moving every
;     byte from PTMP to the end of the program upwards ------------------------
prog_make_room:
        savep3 SAVE3
        ; walk from PTMP to the terminator record
        ld    PTMP_LO(p2)
        xpal  p1
        ld    PTMP_HI(p2)
        xpah  p1
pmr_walk:
        ld    0(p1)
        jz    pmr_found
        ld    0(p1)
        st    ENTLEN(p2)
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
pmr_skip:
        ld    ENTLEN(p2)
        jz    pmr_terminate
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   pmr_skip
pmr_terminate:
        ld    @1(p1)
        jmp   pmr_walk
pmr_found:
        ; SRC = the terminator's address
        ldi   0
        xpal  p1
        st    SRC_LO(p2)
        ldi   0
        xpah  p1
        st    SRC_HI(p2)
        ; DEST = SRC + 4 + TEXTLEN
        ccl
        ld    SRC_LO(p2)
        adi   4
        st    DEST_LO(p2)
        ld    SRC_HI(p2)
        adi   0
        st    DEST_HI(p2)
        ccl
        ld    DEST_LO(p2)
        add   TEXTLEN(p2)
        st    DEST_LO(p2)
        ld    DEST_HI(p2)
        adi   0
        st    DEST_HI(p2)
        ; refuse to push the program past its limit (address PROG_LIMIT)
        ld    DEST_HI(p2)
        scl
        cai   #>PROG_LIMIT
        ani   #0x80
        jnz   pmr_ok
        jmp   err_area
pmr_ok:
        ; the number of bytes to move is SRC - PTMP + 1
        scl
        ld    SRC_LO(p2)
        cad   PTMP_LO(p2)
        st    PARSE_LO(p2)
        ld    SRC_HI(p2)
        cad   PTMP_HI(p2)
        st    PARSE_HI(p2)
        ccl
        ld    PARSE_LO(p2)
        adi   1
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        adi   0
        st    PARSE_HI(p2)
        ; copy backwards: P1 = SRC + 1 down, P3 = DEST + 1 down
        ld    SRC_LO(p2)
        xpal  p1
        ld    SRC_HI(p2)
        xpah  p1
        ld    @1(p1)
        ld    DEST_LO(p2)
        xpal  p3
        ld    DEST_HI(p2)
        xpah  p3
        ld    @1(p3)
pmr_copy:
        ld    @-1(p1)
        st    @-1(p3)
        scl
        ld    PARSE_LO(p2)
        cai   1
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        cai   0
        st    PARSE_HI(p2)
        ld    PARSE_LO(p2)
        or    PARSE_HI(p2)
        jnz   pmr_copy
        loadp3 SAVE3
        ret

; --- prog_shift_down: remove 3 + TEXTLEN bytes at SRC, moving everything from
;     DEST (the byte after the record) down to SRC --------------------------
prog_shift_down:
        savep3 SAVE3
        ; find the terminator from DEST
        ld    DEST_LO(p2)
        xpal  p1
        ld    DEST_HI(p2)
        xpah  p1
psd_walk:
        ld    0(p1)
        jz    psd_found
        ld    0(p1)
        st    ENTLEN(p2)
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
psd_skip:
        ld    ENTLEN(p2)
        jz    psd_terminate
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   psd_skip
psd_terminate:
        ld    @1(p1)
        jmp   psd_walk
psd_found:
        ; P1 = the terminator; the byte count is (terminator - DEST) + 1
        ldi   0
        xpal  p1
        st    SCRATCH(p2)             ; the terminator address, low
        ldi   0
        xpah  p1
        st    SCRATCH2(p2)            ; and high
        scl
        ld    SCRATCH(p2)
        cad   DEST_LO(p2)
        st    PARSE_LO(p2)
        ld    SCRATCH2(p2)
        cad   DEST_HI(p2)
        st    PARSE_HI(p2)
        ccl
        ld    PARSE_LO(p2)
        adi   1
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        adi   0
        st    PARSE_HI(p2)
        ; copy forwards from DEST to SRC
        ld    DEST_LO(p2)
        xpal  p1
        ld    DEST_HI(p2)
        xpah  p1
        ld    SRC_LO(p2)
        xpal  p3
        ld    SRC_HI(p2)
        xpah  p3
psd_copy:
        ld    @1(p1)
        st    @1(p3)
        scl
        ld    PARSE_LO(p2)
        cai   1
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        cai   0
        st    PARSE_HI(p2)
        ld    PARSE_LO(p2)
        or    PARSE_HI(p2)
        jnz   psd_copy
        loadp3 SAVE3
        ret

; ===========================================================================
; variable access: ACC is the letter 'A'..'Z'
; ===========================================================================
load_var:
        scl
        cai   #0x41
        ccl
        xae
        lde
        ade                           ; ACC = 2 * index
        xae
        ld    0x80(p2)
        st    RESULT_HI(p2)
        ccl
        lde
        adi   1
        xae
        ld    0x80(p2)
        st    RESULT_LO(p2)
        ret

store_var:
        scl
        cai   #0x41
        ccl
        xae
        lde
        ade
        xae
        ld    RESULT_HI(p2)
        st    0x80(p2)
        ccl
        ccl
        lde
        adi   1
        xae
        ld    RESULT_LO(p2)
        st    0x80(p2)
        ret

; ===========================================================================
; the value stack: RESULT pushed and popped
; ===========================================================================
val_push:
        ccl
        ld    VDEPTH(p2)
        xae
        lde
        ade
        ccl
        adi   VSTACK
        xae
        ld    RESULT_HI(p2)
        st    0x80(p2)
        ccl
        ccl
        lde
        adi   1
        xae
        ld    RESULT_LO(p2)
        st    0x80(p2)
        ild   VDEPTH(p2)
        ret

val_pop:
        dld   VDEPTH(p2)
        ccl
        xae
        lde
        ade
        ccl
        adi   VSTACK
        xae
        ld    0x80(p2)
        st    RESULT_HI(p2)
        ccl
        lde
        adi   1
        xae
        ld    0x80(p2)
        st    RESULT_LO(p2)
        ret

; ===========================================================================
; the operator stack
; ===========================================================================
op_push:
        st    CHAR(p2)
        ld    ODEPTH(p2)
        ccl
        adi   OSTACK
        xae
        ld    CHAR(p2)
        st    0x80(p2)
        ild   ODEPTH(p2)
        ret

op_pop:
        dld   ODEPTH(p2)
        ccl
        adi   OSTACK
        xae
        ld    0x80(p2)
        ret

op_peek:
        ld    ODEPTH(p2)
        scl
        cai   1
        ccl
        adi   OSTACK
        xae
        ld    0x80(p2)
        ret

op_precedence:
        sr
        sr
        sr
        sr
        ret

; ===========================================================================
; op_from_text: read the operator at P1, advancing P1 past it. ACC is the
; operator code, or zero when the character is not an operator.
; ===========================================================================
op_from_text:
        ld    0(p1)
        scl
        cai   #'+'
        jz    oft_add
        ld    0(p1)
        scl
        cai   #'-'
        jz    oft_sub
        ld    0(p1)
        scl
        cai   #'*'
        jz    oft_mul
        ld    0(p1)
        scl
        cai   #'/'
        jz    oft_div
        ld    0(p1)
        scl
        cai   #'='
        jz    oft_eq
        ld    0(p1)
        scl
        cai   #')'
        jz    oft_rparen
        ld    0(p1)
        scl
        cai   #'<'
        jz    oft_lt
        ld    0(p1)
        scl
        cai   #'>'
        jz    oft_gt
        ldi   0
        ret
oft_add:
        ld    @1(p1)
        ldi   #OP_ADD
        ret
oft_sub:
        ld    @1(p1)
        ldi   #OP_SUB
        ret
oft_mul:
        ld    @1(p1)
        ldi   #OP_MUL
        ret
oft_div:
        ld    @1(p1)
        ldi   #OP_DIV
        ret
oft_eq:
        ld    @1(p1)
        ldi   #OP_EQ
        ret
oft_rparen:
        ld    @1(p1)
        ldi   #OP_RPAREN
        ret
oft_lt:
        ld    @1(p1)
        ld    0(p1)
        scl
        cai   #'='
        jnz   oft_lt_ne
        ld    @1(p1)
        ldi   #OP_LE
        ret
oft_lt_ne:
        ld    0(p1)
        scl
        cai   #'>'
        jnz   oft_lt_plain
        ld    @1(p1)
        ldi   #OP_NE
        ret
oft_lt_plain:
        ldi   #OP_LT
        ret
oft_gt:
        ld    @1(p1)
        ld    0(p1)
        scl
        cai   #'='
        jnz   oft_gt_plain
        ld    @1(p1)
        ldi   #OP_GE
        ret
oft_gt_plain:
        ldi   #OP_GT
        ret

; ===========================================================================
; eval_expr: evaluate the expression at P1 into RESULT, leaving P1 at the
; first character that is not part of it.
; ===========================================================================
eval_expr:
        savep3 SAVE3
        ldi   0
        st    VDEPTH(p2)
        st    ODEPTH(p2)
        ldi   1
        st    EXPECT(p2)
ee_loop:
        ld    EXPECT(p2)
        jz    ee_operator
        ; ---- an operand ----
        call  skip_spaces
        ld    0(p1)
        jz    err_syntax
        call  is_digit
        jnz   ee_not_digit
        call  parse_number
        jnz   err_syntax
        ld    PARSE_HI(p2)
        st    RESULT_HI(p2)
        ld    PARSE_LO(p2)
        st    RESULT_LO(p2)
        call  val_push
        ldi   0
        st    EXPECT(p2)
        jmp   ee_loop
ee_not_digit:
        ld    0(p1)
        call  is_letter
        jnz   ee_not_letter
        ld    0(p1)
        call  load_var
        ld    @1(p1)
        call  val_push
        ldi   0
        st    EXPECT(p2)
        jmp   ee_loop
ee_not_letter:
        ld    0(p1)
        scl
        cai   #'('
        jnz   ee_not_lparen
        ld    @1(p1)
        ldi   #OP_LPAREN
        call  op_push
        jmp   ee_loop
ee_not_lparen:
        ld    0(p1)
        scl
        cai   #'-'
        jnz   ee_not_minus
        ld    @1(p1)
        ldi   #OP_NEG
        call  op_push
        jmp   ee_loop
ee_not_minus:
        ld    0(p1)
        scl
        cai   #'+'
        jnz   err_syntax
        ld    @1(p1)
        jmp   ee_loop
        ; ---- an operator ----
ee_operator:
        call  skip_spaces
        ld    0(p1)
        jz    ee_finish
        call  op_from_text
        jz    ee_finish
        st    OP(p2)
        scl
        cai   #OP_RPAREN
        jz    ee_close_paren
        ; pop while the top operator binds at least as tightly
ee_pop:
        ld    ODEPTH(p2)
        jz    ee_push
        call  op_peek
        scl
        cai   #OP_LPAREN
        jz    ee_push
        call  op_peek
        call  op_precedence
        st    SCRATCH(p2)
        ld    OP(p2)
        call  op_precedence
        xae
        ld    SCRATCH(p2)
        scl
        cae                           ; ACC = top precedence - new precedence
        ani   #0x80
        jnz   ee_push
        call  op_pop
        call  apply_op
        jmp   ee_pop
ee_push:
        ld    OP(p2)
        call  op_push
        ldi   1
        st    EXPECT(p2)
        jmp   ee_loop
ee_close_paren:
        ld    ODEPTH(p2)
        jz    err_syntax
        call  op_pop
        st    OP(p2)                  ; keep the operator across the comparison
        scl
        cai   #OP_LPAREN
        jz    ee_loop
        ld    OP(p2)
        call  apply_op
        jmp   ee_close_paren
ee_finish:
        ld    ODEPTH(p2)
        jz    ee_done
        call  op_pop
        st    OP(p2)
        scl
        cai   #OP_LPAREN
        jz    err_syntax
        ld    OP(p2)
        call  apply_op
        jmp   ee_finish
ee_done:
        ld    VDEPTH(p2)
        scl
        cai   1
        jnz   err_syntax
        call  val_pop
        loadp3 SAVE3
        ret

; ===========================================================================
; apply_op: ACC is the operator code; it takes its operands off the value
; stack and pushes the result.
; ===========================================================================
apply_op:
        st    OPCODE(p2)              ; before savep3, which uses ACC to load P3
        savep3 SAVE4
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x0B
        jz    ap_neg
        ; a binary operator: pop the right operand, then the left one
        call  val_pop
        ld    RESULT_HI(p2)
        st    TMP0_HI(p2)
        ld    RESULT_LO(p2)
        st    TMP0_LO(p2)
        call  val_pop
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   1
        jz    ap_add
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   2
        jz    ap_sub
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   3
        jz    ap_mul
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   4
        jz    ap_div
        call  ap_compare
        call  val_push
        loadp3 SAVE4
        ret
ap_add:
        ccl
        ld    RESULT_LO(p2)
        add   TMP0_LO(p2)
        st    RESULT_LO(p2)
        ld    RESULT_HI(p2)
        add   TMP0_HI(p2)
        st    RESULT_HI(p2)
        call  val_push
        loadp3 SAVE4
        ret
ap_sub:
        scl
        ld    RESULT_LO(p2)
        cad   TMP0_LO(p2)
        st    RESULT_LO(p2)
        ld    RESULT_HI(p2)
        cad   TMP0_HI(p2)
        st    RESULT_HI(p2)
        call  val_push
        loadp3 SAVE4
        ret
ap_neg:
        call  val_pop
        scl
        ldi   0
        cad   RESULT_LO(p2)
        st    RESULT_LO(p2)
        ldi   0
        cad   RESULT_HI(p2)
        st    RESULT_HI(p2)
        call  val_push
        loadp3 SAVE4
        ret
ap_mul:
        ldi   0
        st    PARSE_HI(p2)
        st    PARSE_LO(p2)
        ldi   16
        st    COUNT(p2)
am_loop:
        ld    TMP0_LO(p2)
        ani   #0x01
        jz    am_no_add
        ccl
        ld    PARSE_LO(p2)
        add   RESULT_LO(p2)
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        add   RESULT_HI(p2)
        st    PARSE_HI(p2)
am_no_add:
        ccl
        ld    RESULT_LO(p2)
        xae
        lde
        ade
        st    RESULT_LO(p2)
        ld    RESULT_HI(p2)
        xae
        lde
        ade
        st    RESULT_HI(p2)
        ld    TMP0_LO(p2)
        ani   #0x01
        st    SCRATCH(p2)
        ld    TMP0_LO(p2)
        sr
        st    TMP0_LO(p2)
        ld    TMP0_HI(p2)
        sr
        st    TMP0_HI(p2)
        ld    SCRATCH(p2)
        jz    am_no_high
        ld    TMP0_HI(p2)
        ori   #0x80
        st    TMP0_HI(p2)
am_no_high:
        dld   COUNT(p2)
        jnz   am_loop
        ld    PARSE_HI(p2)
        st    RESULT_HI(p2)
        ld    PARSE_LO(p2)
        st    RESULT_LO(p2)
        call  val_push
        loadp3 SAVE4
        ret
ap_div:
        ld    TMP0_HI(p2)
        or    TMP0_LO(p2)
        jz    err_div0
        ldi   0
        st    PARSE_HI(p2)
        st    PARSE_LO(p2)
ad_loop:
        scl
        ld    RESULT_LO(p2)
        cad   TMP0_LO(p2)
        st    SCRATCH(p2)
        ld    RESULT_HI(p2)
        cad   TMP0_HI(p2)
        st    SCRATCH2(p2)
        ldi   0
        adi   0                       ; ACC = the carry: 1 when RESULT >= TMP0
        jz    ad_done
        ld    SCRATCH(p2)
        st    RESULT_LO(p2)
        ld    SCRATCH2(p2)
        st    RESULT_HI(p2)
        ccl
        ld    PARSE_LO(p2)
        adi   1
        st    PARSE_LO(p2)
        ld    PARSE_HI(p2)
        adi   0
        st    PARSE_HI(p2)
        jmp   ad_loop
ad_done:
        ld    PARSE_HI(p2)
        st    RESULT_HI(p2)
        ld    PARSE_LO(p2)
        st    RESULT_LO(p2)
        call  val_push
        loadp3 SAVE4
        ret

; --- ap_compare: compare RESULT with TMP0 and leave 1 or 0 in RESULT ------
ap_compare:
        scl
        ld    RESULT_LO(p2)
        cad   TMP0_LO(p2)
        st    SCRATCH(p2)
        ld    RESULT_HI(p2)
        cad   TMP0_HI(p2)
        st    SCRATCH2(p2)
        ld    SCRATCH(p2)
        or    SCRATCH2(p2)
        st    CHAR(p2)                ; zero when the two are equal
        ld    SCRATCH2(p2)
        ani   #0x80
        st    SCRATCH2(p2)            ; 0x80 when the left is smaller
        ldi   0
        st    RESULT_HI(p2)
        st    RESULT_LO(p2)
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x05
        jz    ac_eq
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x06
        jz    ac_ne
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x07
        jz    ac_lt
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x08
        jz    ac_gt
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x09
        jz    ac_le
        ld    OPCODE(p2)
        ani   #0x0F
        scl
        cai   #0x0A
        jz    ac_ge
        ret
ac_eq:
        ld    CHAR(p2)
        jz    ac_true
        ret
ac_ne:
        ld    CHAR(p2)
        jnz   ac_true
        ret
ac_lt:
        ld    CHAR(p2)
        jz    ac_done
        ld    SCRATCH2(p2)
        jnz   ac_true
        ret
ac_gt:
        ld    CHAR(p2)
        jz    ac_done
        ld    SCRATCH2(p2)
        jz    ac_true
        ret
ac_le:
        ld    CHAR(p2)
        jz    ac_true
        ld    SCRATCH2(p2)
        jnz   ac_true
        ret
ac_ge:
        ld    CHAR(p2)
        jz    ac_true
        ld    SCRATCH2(p2)
        jz    ac_true
ac_done:
        ret
ac_true:
        ldi   1
        st    RESULT_LO(p2)
        ret

; ===========================================================================
; execute_statements: run the statements at P1 until the line ends and, while
; executing a stored line, until the program ends.
; ===========================================================================
execute_statements:
        savep3 SAVE2
es_loop:
        ; polled once per statement, so a loop that never reads the keyboard
        ; can still be stopped from the host
        ld    VDU_BREAK(p2)
        jnz   bas_break
        call  skip_spaces
        ld    0(p1)
        jz    es_line_done
        scl
        cai   #':'
        jnz   es_statement
        ld    @1(p1)
        jmp   es_loop
es_statement:
        call  execute_statement
        jmp   es_loop
es_line_done:
        ld    LINEMODE(p2)
        jz    es_done
        call  next_line
        jnz   es_done
        jmp   es_loop
es_done:
        loadp3 SAVE2
        ret

; ===========================================================================
; execute_statement: find the handler for the keyword at P1 and run it.
; ===========================================================================
execute_statement:
        savep3 SAVE6
        call  skip_spaces
        call  find_handler
        jnz   es_assignment
        ld    TMP0_LO(p2)
        xpal  p3
        ld    TMP0_HI(p2)
        xpah  p3
        xppc  p3                      ; into the handler; P3 becomes the address below
        loadp3 SAVE6
        ret
es_assignment:
        ld    COUNT(p2)
        scl
        cai   1
        jnz   err_syntax
        call  h_let_common
        loadp3 SAVE6
        ret

; ===========================================================================
; find_handler: scan the keyword at P1. Leaves P1 past it and the handler's
; address in TMP0. ACC = 0 on a match, 1 when the word is not a keyword.
; ===========================================================================
find_handler:
        savep3 SAVE8
        ; copy the letters into TOKBUF
        ldi   0
        st    COUNT(p2)
fh_copy:
        ld    0(p1)
        call  is_letter
        jnz   fh_copied
        ld    COUNT(p2)
        scl
        cai   8
        jz    err_syntax
        ld    COUNT(p2)
        ccl
        adi   TOKBUF
        xae
        ld    0(p1)
        st    0x80(p2)
        ild   COUNT(p2)
        ld    @1(p1)
        jmp   fh_copy
fh_copied:
        call  save_text               ; TEXT = the text after the word
        ld    COUNT(p2)
        jz    fh_none
        lp1   keyword_table
fh_entry:
        ld    @1(p1)                  ; the entry's length
        jz    fh_none
        st    ENTLEN(p2)
        ld    COUNT(p2)
        scl
        cad   ENTLEN(p2)
        jnz   fh_skip                 ; a different length
        ldi   #TOKBUF
        xae
fh_compare:
        ld    @1(p1)                  ; the entry's next letter
        st    CHAR(p2)
        dld   ENTLEN(p2)
        ld    0x80(p2)                ; the matching letter of the word
        scl
        cad   CHAR(p2)
        jnz   fh_skip                 ; they differ
        ccl
        lde
        adi   1
        xae
        ld    ENTLEN(p2)
        jnz   fh_compare
        ; a match: the handler's address follows
        ld    @1(p1)
        st    TMP0_HI(p2)
        ld    @1(p1)
        st    TMP0_LO(p2)
        call  restore_text
        loadp3 SAVE8
        ldi   0
        ret
fh_skip:
        ; skip the entry's remaining letters and its two address bytes
        ld    ENTLEN(p2)
fh_skip_loop:
        jz    fh_skip_address
        ld    @1(p1)
        dld   ENTLEN(p2)
        jmp   fh_skip_loop
fh_skip_address:
        ld    @1(p1)
        ld    @1(p1)
        jmp   fh_entry
fh_none:
        call  restore_text
        loadp3 SAVE8
        ldi   1
        ret

; --- the keyword table: length, letters, handler address -------------------
keyword_table:
        .byte 5
        .text "PRINT"
        .word h_print
        .byte 3
        .text "LET"
        .word h_let
        .byte 2
        .text "IF"
        .word h_if
        .byte 4
        .text "GOTO"
        .word h_goto
        .byte 5
        .text "GOSUB"
        .word h_gosub
        .byte 6
        .text "RETURN"
        .word h_return
        .byte 3
        .text "FOR"
        .word h_for
        .byte 4
        .text "NEXT"
        .word h_next
        .byte 5
        .text "INPUT"
        .word h_input
        .byte 3
        .text "REM"
        .word h_rem
        .byte 3
        .text "END"
        .word h_end
        .byte 3
        .text "NEW"
        .word h_new
        .byte 4
        .text "LIST"
        .word h_list
        .byte 3
        .text "RUN"
        .word h_run
        .byte 3
        .text "CLS"
        .word h_cls
        .byte 4
        .text "SAVE"
        .word h_save
        .byte 4
        .text "LOAD"
        .word h_load
        .byte 0

; ===========================================================================
; PRINT "text", expressions ...
; ===========================================================================
h_print:
        savep3 SAVE5
        ldi   0
        st    TMPBYTE(p2)             ; set while a ';' holds the newline back
hp_loop:
        call  skip_spaces
        ld    0(p1)
        jz    hp_finish
        scl
        cai   #':'
        jz    hp_finish
        ld    0(p1)
        scl
        cai   #0x22                  ; a quote
        jz    hp_string
        ld    0(p1)
        scl
        cai   #';'
        jz    hp_semicolon
        ld    0(p1)
        scl
        cai   #','
        jz    hp_comma
        call  eval_expr
        call  print_number
        jmp   hp_loop
hp_string:
        ld    @1(p1)                  ; the opening quote
hp_string_loop:
        ld    0(p1)
        jz    hp_finish
        scl
        cai   #0x22
        jz    hp_string_end
        ld    @1(p1)
        call  putc
        jmp   hp_string_loop
hp_string_end:
        ld    @1(p1)
        jmp   hp_loop
hp_comma:
        ld    @1(p1)
        jmp   hp_loop
hp_semicolon:
        ld    @1(p1)
        ldi   1
        st    TMPBYTE(p2)
        jmp   hp_loop
hp_finish:
        ld    TMPBYTE(p2)
        jnz   hp_done
        ldi   #0D
        call  putc
        ldi   #0A
        call  putc
hp_done:
        ldi   0
        st    TMPBYTE(p2)
        loadp3 SAVE5
        ret

; ===========================================================================
; LET A = expr, and the bare A = expr form
; ===========================================================================
h_let:
        savep3 SAVE5
        call  skip_spaces
        ld    0(p1)
        call  is_letter
        jnz   err_syntax
        ld    0(p1)
        st    CURVAR(p2)
        ld    @1(p1)
        jmp   h_let_assign
h_let_common:
        savep3 SAVE5
        ld    TOKBUF(p2)
        st    CURVAR(p2)
h_let_assign:
        call  skip_spaces
        ld    0(p1)
        scl
        cai   #'='
        jnz   err_syntax
        ld    @1(p1)
        call  eval_expr
        ld    CURVAR(p2)
        call  store_var
        loadp3 SAVE5
        ret

; ===========================================================================
; IF expr THEN statement
; ===========================================================================
h_if:
        savep3 SAVE5
        call  eval_expr
        call  skip_spaces
        ld    0(p1)
        scl
        cai   #'T'
        jnz   hi_test
        ld    @1(p1)                  ; T
        ld    @1(p1)                  ; H
        ld    @1(p1)                  ; E
        ld    @1(p1)                  ; N
hi_test:
        ld    RESULT_HI(p2)
        or    RESULT_LO(p2)
        jnz   hi_true
hi_skip:
        ld    0(p1)
        jz    hi_done
        ld    @1(p1)
        jmp   hi_skip
hi_true:
        loadp3 SAVE5
        ret
hi_done:
        loadp3 SAVE5
        ret

; ===========================================================================
; GOTO expr
; ===========================================================================
h_goto:
        savep3 SAVE5
        call  eval_expr
        ld    RESULT_HI(p2)
        st    LINENUM_HI(p2)
        ld    RESULT_LO(p2)
        st    LINENUM_LO(p2)
        call  find_line
        jnz   err_nogo
        loadp3 SAVE5
        ret

; ===========================================================================
; GOSUB expr / RETURN
; ===========================================================================
gosub_push:
        st    CHAR(p2)
        ld    GOSUBPTR(p2)
        xae
        ld    CHAR(p2)
        st    0x80(p2)
        ild   GOSUBPTR(p2)
        ret

gosub_pop:
        dld   GOSUBPTR(p2)
        xae
        ld    0x80(p2)
        ret

h_gosub:
        savep3 SAVE5
        call  eval_expr               ; the target line, leaving P1 past it
        call  save_text               ; TEXT = the statement to come back to
        ld    GOSUBPTR(p2)
        ccl
        adi   4
        scl
        cai   #GOSUBSTACK + 16
        ani   #0x80
        jz    err_rtrn                ; there is no room for another frame
        ld    TEXT_LO(p2)
        call  gosub_push
        ld    TEXT_HI(p2)
        call  gosub_push
        ld    RECPTR_LO(p2)
        call  gosub_push
        ld    RECPTR_HI(p2)
        call  gosub_push
        ld    RESULT_HI(p2)
        st    LINENUM_HI(p2)
        ld    RESULT_LO(p2)
        st    LINENUM_LO(p2)
        call  find_line
        jnz   err_nogo
        loadp3 SAVE5
        ret

h_return:
        savep3 SAVE5
        ld    GOSUBPTR(p2)
        scl
        cai   GOSUBSTACK
        jz    err_rtrn
        call  gosub_pop
        st    RECPTR_HI(p2)
        call  gosub_pop
        st    RECPTR_LO(p2)
        call  gosub_pop
        st    TEXT_HI(p2)
        call  gosub_pop
        st    TEXT_LO(p2)
        call  restore_text
        loadp3 SAVE5
        ret

; ===========================================================================
; FOR v = a TO b [STEP c]
; ===========================================================================
for_push:
        st    CHAR(p2)
        ld    FORPTR(p2)
        xae
        ld    CHAR(p2)
        st    0x80(p2)
        ild   FORPTR(p2)
        ret

for_pop_byte:
        dld   FORPTR(p2)
        xae
        ld    0x80(p2)
        ret

.org  0x1000
; ---------------------------------------------------------------------------
; Page 1 of the ROM: the statement handlers. Control only reaches this page by
; `call` (16-bit P3), never by falling through a page boundary.
; ---------------------------------------------------------------------------
h_for:
        savep3 SAVE5
        call  skip_spaces
        ld    0(p1)
        call  is_letter
        jnz   err_syntax
        ld    0(p1)
        st    CURVAR(p2)
        ld    @1(p1)
        call  skip_spaces
        ld    0(p1)
        scl
        cai   #'='
        jnz   err_syntax
        ld    @1(p1)
        call  eval_expr
        ld    CURVAR(p2)
        call  store_var
        ; TO
        call  skip_spaces
        ld    0(p1)
        scl
        cai   #'T'
        jnz   err_syntax
        ld    @1(p1)
        ld    @1(p1)
        call  skip_spaces
        call  eval_expr
        ; keep the limit in TMP0
        ld    RESULT_HI(p2)
        st    TMP0_HI(p2)
        ld    RESULT_LO(p2)
        st    TMP0_LO(p2)
        ; a default step of one
        ldi   0
        st    TMP1_HI(p2)
        ldi   1
        st    TMP1_LO(p2)
        call  skip_spaces
        ld    0(p1)
        scl
        cai   #'S'
        jnz   hf_push
        ld    @1(p1)                  ; S
        ld    @1(p1)                  ; T
        ld    @1(p1)                  ; E
        ld    @1(p1)                  ; P
        call  skip_spaces
        call  eval_expr
        ld    RESULT_HI(p2)
        st    TMP1_HI(p2)
        ld    RESULT_LO(p2)
        st    TMP1_LO(p2)
hf_push:
        call  save_text               ; the loop body starts here
        ld    FORPTR(p2)
        ccl
        adi   FOR_FRAME
        scl
        cai   #FORSTACK + 18
        ani   #0x80
        jz    err_next                ; there is no room for another frame
        ld    CURVAR(p2)
        call  for_push
        ld    TMP0_HI(p2)
        call  for_push
        ld    TMP0_LO(p2)
        call  for_push
        ld    TMP1_HI(p2)
        call  for_push
        ld    TMP1_LO(p2)
        call  for_push
        ld    TEXT_HI(p2)
        call  for_push
        ld    TEXT_LO(p2)
        call  for_push
        ld    RECPTR_HI(p2)
        call  for_push
        ld    RECPTR_LO(p2)
        call  for_push
        loadp3 SAVE5
        ret

; ===========================================================================
; NEXT v
; ===========================================================================
h_next:
        savep3 SAVE5
        call  skip_spaces
        ld    0(p1)
        call  is_letter
        jnz   err_syntax
        ld    0(p1)
        st    CURVAR(p2)
        ld    @1(p1)
        ; the innermost frame
        ld    FORPTR(p2)
        scl
        cai   FOR_FRAME
        st    PTMP_LO(p2)
        ld    FORPTR(p2)
        scl
        cai   #FORSTACK
        jz    err_next                ; there is no FOR at all
        ; does the frame belong to this variable?
        ld    PTMP_LO(p2)
        xae
        ld    0x80(p2)
        scl
        cad   CURVAR(p2)
        jnz   err_next
        ; the limit
        ld    PTMP_LO(p2)
        ccl
        adi   1
        xae
        ld    0x80(p2)
        st    TMP0_HI(p2)
        ld    PTMP_LO(p2)
        ccl
        adi   2
        xae
        ld    0x80(p2)
        st    TMP0_LO(p2)
        ; the step
        ld    PTMP_LO(p2)
        ccl
        adi   3
        xae
        ld    0x80(p2)
        st    TMP1_HI(p2)
        ld    PTMP_LO(p2)
        ccl
        adi   4
        xae
        ld    0x80(p2)
        st    TMP1_LO(p2)
        ; the variable takes a step
        ld    CURVAR(p2)
        call  load_var
        ccl
        ld    RESULT_LO(p2)
        add   TMP1_LO(p2)
        st    RESULT_LO(p2)
        ld    RESULT_HI(p2)
        add   TMP1_HI(p2)
        st    RESULT_HI(p2)
        ld    CURVAR(p2)
        call  store_var
        ; has the loop finished?
        ld    TMP1_HI(p2)
        ani   #0x80
        jnz   hn_counting_down
        ; step positive: go again while the variable <= the limit
        scl
        ld    TMP0_LO(p2)
        cad   RESULT_LO(p2)
        ld    TMP0_HI(p2)
        cad   RESULT_HI(p2)
        ani   #0x80
        jnz   hn_finish
        jmp   hn_again
hn_counting_down:
        ; step negative: go again while the variable >= the limit
        scl
        ld    RESULT_LO(p2)
        cad   TMP0_LO(p2)
        ld    RESULT_HI(p2)
        cad   TMP0_HI(p2)
        ani   #0x80
        jnz   hn_finish
hn_again:
        ld    PTMP_LO(p2)
        ccl
        adi   6
        xae
        ld    0x80(p2)
        xpal  p1
        ld    PTMP_LO(p2)
        ccl
        adi   5
        xae
        ld    0x80(p2)
        xpah  p1
        ld    PTMP_LO(p2)
        ccl
        adi   7
        xae
        ld    0x80(p2)
        st    RECPTR_HI(p2)
        ld    PTMP_LO(p2)
        ccl
        adi   8
        xae
        ld    0x80(p2)
        st    RECPTR_LO(p2)
        loadp3 SAVE5
        ret
hn_finish:
        ld    FORPTR(p2)
        scl
        cai   FOR_FRAME
        st    FORPTR(p2)
        loadp3 SAVE5
        ret

; ===========================================================================
; INPUT v
; ===========================================================================
h_input:
        savep3 SAVE5
        call  skip_spaces
        ld    0(p1)
        call  is_letter
        jnz   err_syntax
        ld    0(p1)
        st    CURVAR(p2)
        ld    @1(p1)
        call  save_text               ; the statement resumes after the variable
        ldi   #'?'
        call  putc
        call  read_line
        ld    <INBUF
        xpal  p1
        ldi   >INBUF
        xpah  p1
        call  skip_spaces
        call  parse_number
        jnz   err_syntax
        ld    PARSE_HI(p2)
        st    RESULT_HI(p2)
        ld    PARSE_LO(p2)
        st    RESULT_LO(p2)
        ld    CURVAR(p2)
        call  store_var
        call  restore_text
        loadp3 SAVE5
        ret

; ===========================================================================
; REM, END, NEW, CLS
; ===========================================================================
h_rem:
        ld    0(p1)
        jz    h_rem_done
        ld    @1(p1)
        jmp   h_rem
h_rem_done:
        ret

h_end:
        ld    0(p1)
        jz    h_end_done
        ld    @1(p1)
        jmp   h_end
h_end_done:
        ldi   0
        st    LINEMODE(p2)
        ret

h_new:
        savep3 SAVE5
        call  prog_init
        ldi   <PROG
        xpal  p1
        ldi   >PROG
        xpah  p1
        loadp3 SAVE5
        ret

h_cls:
        ldi   #03
        st    VDU_CONTROL(p2)
        ret

; ===========================================================================
; LIST [n]
; ===========================================================================
h_list:
        savep3 SAVE5
        call  skip_spaces
        ldi   0
        st    LINENUM_HI(p2)
        st    LINENUM_LO(p2)
        ld    0(p1)
        call  is_digit
        jnz   hl_start
        call  parse_number
        ld    PARSE_HI(p2)
        st    LINENUM_HI(p2)
        ld    PARSE_LO(p2)
        st    LINENUM_LO(p2)
hl_start:
        lp1   PROG
hl_loop:
        ld    0(p1)                   ; the record length
        jz    hl_done
        st    COUNT(p2)
        ; print the number when it is not less than the one asked for
        ld    1(p1)
        st    RESULT_HI(p2)
        ld    2(p1)
        st    RESULT_LO(p2)
        scl
        ld    RESULT_LO(p2)
        cad   LINENUM_LO(p2)
        ld    RESULT_HI(p2)
        cad   LINENUM_HI(p2)
        ani   #0x80
        jnz   hl_skip
        call  print_number
        ldi   #0x20
        call  putc
        ld    @1(p1)                  ; the length
        ld    @1(p1)                  ; the number, high
        ld    @1(p1)                  ; the number, low
hl_text:
        ld    COUNT(p2)
        jz    hl_crlf
        ld    @1(p1)
        call  putc
        dld   COUNT(p2)
        jmp   hl_text
hl_crlf:
        ld    @1(p1)                  ; step over the line's terminator
        ldi   #0D
        call  putc
        ldi   #0A
        call  putc
        jmp   hl_loop
hl_skip:
        ld    @1(p1)
        ld    @1(p1)
        ld    @1(p1)
hl_skip_text:
        ld    COUNT(p2)
        jz    hl_skip_terminate
        ld    @1(p1)
        dld   COUNT(p2)
        jmp   hl_skip_text
hl_skip_terminate:
        ld    @1(p1)
        jmp   hl_loop
hl_done:
        loadp3 SAVE5
        ret

; ===========================================================================
; RUN
; ===========================================================================
h_run:
        savep3 SAVE5
        ; empty the stacks and the variables
        ldi   FORSTACK
        st    FORPTR(p2)
        ldi   GOSUBSTACK
        st    GOSUBPTR(p2)
        ldi   0
        st    VDEPTH(p2)
        st    ODEPTH(p2)
        ldi   0
        xae
hr_clear:
        ldi   0
        st    0x80(p2)
        ccl
        ccl
        lde
        adi   1
        xae
        lde
        scl
        cai   #52
        jnz   hr_clear
        ldi   1
        st    LINEMODE(p2)
        lp1   PROG
        ld    0(p1)
        jz    hr_empty
        call  enter_line              ; P1 now points at the first line's text
hr_empty:
        loadp3 SAVE5
        ret

; ===========================================================================
; SAVE / LOAD: stream the program to and from the host's file
; ===========================================================================
h_save:
        savep3 SAVE5
        ldi   #1
        st    TAPE_COMMAND(p2)
        lp1   PROG
hs_record:
        ld    0(p1)                   ; the record's length
        st    TAPE_DATA(p2)           ; a zero length ends the program
        jz    hs_end
        st    COUNT(p2)
        ld    @1(p1)
        st    TAPE_DATA(p2)           ; the line number, high
        ld    @1(p1)
        st    TAPE_DATA(p2)           ; the line number, low
        ld    @1(p1)
hs_text:
        ld    COUNT(p2)
        jz    hs_terminator
        ld    @1(p1)
        st    TAPE_DATA(p2)
        dld   COUNT(p2)
        jmp   hs_text
hs_terminator:
        ld    @1(p1)                  ; step over the in-memory terminator
        jmp   hs_record
hs_end:
        ldi   #3
        st    TAPE_COMMAND(p2)
        loadp3 SAVE5
        ret

h_load:
        savep3 SAVE5
        ldi   #2
        st    TAPE_COMMAND(p2)
        lp1   PROG
hl2_record:
        ld    TAPE_DATA(p2)           ; the next record's length
        st    @1(p1)
        jz    hl2_end
        st    COUNT(p2)
        ld    TAPE_DATA(p2)
        st    @1(p1)                  ; the line number, high
        ld    TAPE_DATA(p2)
        st    @1(p1)                  ; the line number, low
hl2_text:
        ld    COUNT(p2)
        jz    hl2_terminator
        ld    TAPE_DATA(p2)
        st    @1(p1)
        dld   COUNT(p2)
        jmp   hl2_text
hl2_terminator:
        ldi   0
        st    @1(p1)                  ; the record's in-memory terminator
        jmp   hl2_record
hl2_end:
        ldi   #3
        st    TAPE_COMMAND(p2)
        loadp3 SAVE5
        ret

; ===========================================================================
; the error entries: print the message and go back to the prompt
; ===========================================================================
err_syntax:
        lp1   msg_syntax
        jmp   bas_error
err_nogo:
        lp1   msg_nogo
        jmp   bas_error
err_div0:
        lp1   msg_div0
        jmp   bas_error
err_next:
        lp1   msg_next
        jmp   bas_error
err_rtrn:
        lp1   msg_rtrn
        jmp   bas_error
err_area:
        lp1   msg_area
        jmp   bas_error
bas_error:
        call  puts
        ldi   0
        st    LINEMODE(p2)
        jmp   ready

; --- the host asked for the running program to stop ------------------------
bas_break:
        ldi   0
        st    LINEMODE(p2)
        lp1   msg_break
        call  puts
        jmp   ready
