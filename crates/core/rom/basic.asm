; ---------------------------------------------------------------------------
; SC/MP II built-in ROM.
;
; Assembled by `scmp-core`'s own assembler at start-up (see src/rom.rs).
;
; Register conventions:
;   P0  the program counter
;   P1  the text pointer: the character the interpreter is looking at
;   P2  0xF040, the workspace base. Fixed workspace locations are addressed
;       with a displacement from it; the 128-byte array window at
;       0xF040..0xF0BF is addressed with `E` as the displacement (0x80(p2))
;   P3  the subroutine return address (see the `call` and `ret` pseudo-ops)
;
; This stage is the line monitor: it clears the screen, greets, and reads
; lines from the VDU keyboard, echoing them.
; ---------------------------------------------------------------------------

; --- I/O registers, as displacements from P2 = 0xF040 ----------------------
        .equ  VDU_DATA,    -64        ; 0xF000  write a character
        .equ  VDU_CONTROL, -63        ; 0xF001  bit 0 clear screen, bit 1 home
        .equ  VDU_STATUS,  -62        ; 0xF002  bit 0 = key waiting
        .equ  VDU_KEYBOARD,-61        ; 0xF003  read the next key

; --- the input line buffer, in the RAM at 0x1000 (addressed through P1) ----
        .equ  INBUF,       0x1000
        .equ  INBUF_MAX,   80

; --- P3 save slots in the fixed workspace, as displacements from P2 ---------
        .equ  SAVE1,       -30        ; 0xF022  read_line's return address
        .equ  SAVE2,       -28        ; 0xF024  spare

; ===========================================================================
        .org  0x0000

; --- reset: set up the workspace pointer, clear the screen, greet ----------
reset:  ldi   #F0
        xpah  p2
        ldi   #40
        xpal  p2                      ; P2 = 0xF040, the workspace base
        ldi   #03
        st    VDU_CONTROL(p2)         ; clear the screen and home the cursor
        lp1   banner
        call  puts

main:   call  read_line
        lp1   prompt
        call  puts
        jmp   main

banner: .byte #0D, #0A
        .text "SC/MP II MONITOR"
        .byte #0D, #0A, 0
prompt: .byte #0D, #0A
        .text "READY"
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
; getc: wait for a key and return it in ACC.
; ===========================================================================
getc:   ld    VDU_STATUS(p2)
        jz    getc
        ld    VDU_KEYBOARD(p2)
        ret

; ===========================================================================
; putc: write the character in E to the VDU. The character is passed in E
; because the `call` pseudo-instruction uses ACC to load P3.
; ===========================================================================
putc:   lde
        st    VDU_DATA(p2)
        ret

; ===========================================================================
; read_line: read a line from the keyboard into INBUF, echoing as it goes.
; Returns with P1 pointing at the start of the line and the line NUL-terminated.
; ===========================================================================
read_line:
        savep3 SAVE1                  ; calling getc and putc overwrites P3
        ldi   <INBUF
        xpal  p1
        ldi   >INBUF
        xpah  p1                      ; P1 = INBUF, the write position
read_next:
        call  getc                    ; ACC = the character, which goes into E
        xae                           ; E = the character, for good
        ldi   #0D
        scl
        cae                           ; ACC = 13 - character: zero for a CR
        jz    read_cr
        ldi   #08
        scl
        cae                           ; zero for a backspace
        jz    read_backspace
        lde                           ; the character itself
        st    @1(p1)                  ; store it and advance
        call  putc                    ; echo it
        jmp   read_next
read_cr:
        ldi   #0D
        xae
        call  putc
        ldi   #0A
        xae
        call  putc
        ldi   0
        st    @1(p1)                  ; terminate the line
        ldi   <INBUF
        xpal  p1
        ldi   >INBUF
        xpah  p1                      ; P1 = the start of the line again
        loadp3 SAVE1
        ret
read_backspace:
        ld    -1(p1)                  ; is there anything to delete?
        jz    read_next
        ld    @-1(p1)                 ; step the write position back
        ldi   #08
        xae
        call  putc
        ldi   #20
        xae
        call  putc
        ldi   #08
        xae
        call  putc
        jmp   read_next
