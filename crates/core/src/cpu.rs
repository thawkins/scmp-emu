//! The National Semiconductor SC/MP II (INS8060) processor.
//!
//! The processor has an 8-bit accumulator (`ACC`), an 8-bit extension register
//! (`E`), an 8-bit status register, and four 16-bit pointer registers `P0`..`P3`
//! of which `P0` is the program counter.
//!
//! # The 12-bit pointer rule
//!
//! Every pointer register can only be incremented, decremented or displaced in
//! its low 12 bits; the top nibble is the 4 KiB page and is only changed by
//! [`xpal`](Cpu::step) / `XPAH` on the high byte or by `XPPC`. That is why a
//! program that runs off the end of its page wraps to the start of the same
//! page rather than continuing into the next one.
//!
//! # The `0x80` displacement marker
//!
//! Memory-reference instructions carry a signed 8-bit displacement in their
//! second byte. The value `0x80` is not a displacement of -128; it tells the
//! processor to use the `E` register as the displacement instead, which is how
//! a displacement wider than +/-127 reaches memory.
//!
//! # Serial pins
//!
//! The `SIO` instruction shifts one bit out of `E` bit 0 onto `SOUT` and shifts
//! the `SIN` pin into `E` bit 7. Period NIBL software ignores `SIO` and
//! bit-bangs its terminal on the flag outputs (status bits 2..0) and Sense B
//! (status bit 5), which the status register exposes through `CAS` and `CSA`.

/// Carry/link flag (status bit 7).
pub const FLAG_CY: u8 = 0x80;
/// Overflow flag (status bit 6).
pub const FLAG_OV: u8 = 0x40;
/// Sense B input, read-only (status bit 5).
pub const FLAG_SENSE_B: u8 = 0x20;
/// Sense A input, read-only (status bit 4).
pub const FLAG_SENSE_A: u8 = 0x10;
/// Interrupt enable (status bit 3).
pub const FLAG_IE: u8 = 0x08;
/// The three flag outputs F2, F1 and F0 (status bits 2..0).
pub const FLAG_OUTPUTS: u8 = 0x07;
/// The bits of the status register that a `CAS` instruction may write.
const WRITABLE_STATUS: u8 = 0xCF;
/// The bits of the status register that a `CAS` instruction leaves alone.
const SENSE_BITS: u8 = 0x30;

/// The displacement byte value that means "use E as the displacement".
const DISPLACEMENT_FROM_E: u8 = 0x80;

/// One instruction in the SC/MP II's own microcycle units.
pub const CYCLE_TABLE: [u8; 256] = [
    // 0x00
    8, 7, 5, 5, 6, 6, 5, 6, 5, 5, 5, 5, 5, 5, 5, 5, // 0x10
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, // 0x20
    5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, // 0x30
    8, 8, 8, 8, 8, 8, 8, 8, 5, 5, 5, 5, 7, 7, 7, 7, // 0x40
    6, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, // 0x50
    6, 5, 5, 5, 5, 5, 5, 5, 6, 5, 5, 5, 5, 5, 5, 5, // 0x60
    6, 5, 5, 5, 5, 5, 5, 5, 11, 5, 5, 5, 5, 5, 5, 5, // 0x70
    7, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, // 0x80
    10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 13, // 0x90
    11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, 11, // 0xa0
    10, 10, 10, 10, 10, 10, 10, 10, 22, 22, 22, 22, 10, 10, 10, 10, // 0xb0
    10, 10, 10, 10, 10, 10, 10, 10, 22, 22, 22, 22, 10, 10, 10, 10, // 0xc0
    18, 18, 18, 18, 10, 18, 18, 18, 18, 18, 18, 18, 10, 18, 18, 18, // 0xd0
    18, 18, 18, 18, 10, 18, 18, 18, 18, 18, 18, 18, 10, 18, 18, 18, // 0xe0
    18, 18, 18, 18, 10, 18, 18, 18, 23, 23, 23, 23, 23, 23, 23, 23, // 0xf0
    19, 19, 19, 19, 11, 19, 19, 19, 20, 20, 20, 20, 12, 20, 20, 20,
];

/// The bus the processor talks to: memory, and the pins a status write or read
/// reaches.
pub trait Bus {
    /// Read one byte of memory or an input device.
    fn read(&mut self, addr: u16) -> u8;
    /// Write one byte of memory or an output device.
    fn write(&mut self, addr: u16, value: u8);
    /// The Sense A and Sense B inputs as status bits (0x10 and 0x20).
    fn sense(&mut self) -> u8 {
        FLAG_SENSE_A | FLAG_SENSE_B
    }
    /// The three flag outputs were just written by a `CAS`.
    fn flags_written(&mut self, _flags: u8) {}
    /// Shift one bit out through the serial `SOUT` pin.
    fn serial_out(&mut self, _bit: u8) {}
    /// The bit currently on the serial `SIN` pin.
    fn serial_in(&mut self) -> u8 {
        1
    }
    /// Account for the microcycles one instruction took.
    fn advance_cycles(&mut self, _cycles: u32) {}
    /// Total microcycles since reset.
    fn cycles(&self) -> u64 {
        0
    }
}

/// The SC/MP II register set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cpu {
    /// The 8-bit accumulator.
    pub acc: u8,
    /// The 8-bit extension register.
    pub e: u8,
    /// The status register: CY, OV, Sense B, Sense A, IE and the flag outputs.
    pub sr: u8,
    /// The four 16-bit pointer registers; `p[0]` is the program counter.
    pub p: [u16; 4],
    /// Set by `HALT` until the next reset.
    pub halted: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// A processor as it comes out of reset: all registers clear, Sense B high
    /// (the idle level of a serial line), interrupts disabled.
    pub fn new() -> Self {
        Self { acc: 0, e: 0, sr: FLAG_SENSE_B, p: [0; 4], halted: false }
    }

    /// Put the processor back into its reset state; it fetches from address
    /// zero again.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// The program counter (`P0`).
    pub fn pc(&self) -> u16 {
        self.p[0]
    }

    /// The carry/link flag.
    pub fn carry(&self) -> bool {
        self.sr & FLAG_CY != 0
    }

    /// The overflow flag.
    pub fn overflow(&self) -> bool {
        self.sr & FLAG_OV != 0
    }

    /// Whether interrupts are enabled.
    pub fn interrupts_enabled(&self) -> bool {
        self.sr & FLAG_IE != 0
    }

    /// The three flag outputs (F2, F1, F0).
    pub fn flag_outputs(&self) -> u8 {
        self.sr & FLAG_OUTPUTS
    }

    /// Execute one instruction and return the number of microcycles it took.
    pub fn step<B: Bus>(&mut self, bus: &mut B) -> u32 {
        if self.halted {
            return 0;
        }
        let opcode = self.fetch(bus);
        self.execute(opcode, bus)
    }

    /// Reset a page-wrapped address: the low 12 bits increment, the high nibble
    /// stays.
    fn next_in_page(addr: u16) -> u16 {
        (addr & 0xF000) | (addr.wrapping_add(1) & 0x0FFF)
    }

    /// Fetch one byte through `P0`, advancing it within its 4 KiB page.
    fn fetch<B: Bus>(&mut self, bus: &mut B) -> u8 {
        let addr = self.p[0];
        let byte = bus.read(addr);
        self.p[0] = Self::next_in_page(addr);
        byte
    }

    /// The effective address of a memory-reference instruction.
    ///
    /// `opcode & 3` names the pointer. `opcode & 4` selects auto-indexing: a
    /// negative displacement pre-decrements the pointer before the access, a
    /// zero or positive one post-increments it after. The immediate forms of
    /// `LD`, `AND`, `OR`, `XOR`, `DAD`, `ADD` and `CAD` are encoded as the
    /// auto-index form with `P0` and carry no address.
    fn effective_address<B: Bus>(&mut self, opcode: u8, bus: &mut B) -> u16 {
        let pointer = (opcode & 3) as usize;
        let displacement = self.fetch(bus) as i8;
        let displacement = if displacement as u8 == DISPLACEMENT_FROM_E { self.e as i8 } else { displacement };
        let base = self.p[pointer];
        let displaced = |disp: i8| -> u16 {
            let raw = (base as i32 + disp as i32) as u16;
            (base & 0xF000) | (raw & 0x0FFF)
        };
        if opcode & 4 == 0 {
            return displaced(displacement);
        }
        if displacement < 0 {
            let address = displaced(displacement);
            self.p[pointer] = address;
            address
        } else {
            self.p[pointer] = displaced(displacement);
            base
        }
    }

    /// `PTR + displacement` staying inside the pointer's 4 KiB page, for jumps.
    fn relative_target(&self, opcode: u8, displacement: i8) -> u16 {
        let base = self.p[(opcode & 3) as usize];
        let raw = (base as i32 + displacement as i32) as u16;
        (base & 0xF000) | (raw & 0x0FFF)
    }

    /// Execute one fetched opcode.
    fn execute<B: Bus>(&mut self, opcode: u8, bus: &mut B) -> u32 {
        match opcode {
            0x00 => self.halted = true,
            0x01 => std::mem::swap(&mut self.acc, &mut self.e),
            0x02 => self.sr &= !FLAG_CY,
            0x03 => self.sr |= FLAG_CY,
            0x04 => self.sr &= !FLAG_IE,
            0x05 => self.sr |= FLAG_IE,
            0x06 => {
                let sense = bus.sense() & SENSE_BITS;
                self.sr = (self.sr & !SENSE_BITS) | sense;
                self.acc = self.sr;
            }
            0x07 => {
                self.sr = (self.acc & WRITABLE_STATUS) | (self.sr & SENSE_BITS);
                bus.flags_written(self.sr & FLAG_OUTPUTS);
            }
            0x08 => {}
            0x19 => {
                let out = self.e & 1;
                bus.serial_out(out);
                let input = bus.serial_in() & 1;
                self.e = (self.e >> 1) | (input << 7);
            }
            0x1c => self.acc >>= 1,
            0x1d => self.acc = (self.acc >> 1) | self.sr & FLAG_CY,
            0x1e => self.acc = self.acc.rotate_right(1),
            0x1f => {
                let outgoing = self.acc & 1 != 0;
                let incoming = self.carry();
                self.acc = (self.acc >> 1) | if incoming { 0x80 } else { 0 };
                self.set_flag(FLAG_CY, outgoing);
            }
            0x30..=0x33 => {
                let pointer = &mut self.p[(opcode & 3) as usize];
                let low = (*pointer & 0x00FF) as u8;
                *pointer = (*pointer & 0xFF00) | self.acc as u16;
                self.acc = low;
            }
            0x34..=0x37 => {
                let pointer = &mut self.p[(opcode & 3) as usize];
                let high = (*pointer >> 8) as u8;
                *pointer = (self.acc as u16) << 8 | (*pointer & 0x00FF);
                self.acc = high;
            }
            0x3c..=0x3f => {
                let pointer = (opcode & 3) as usize;
                self.p.swap(pointer, 0);
            }
            0x40 => self.acc = self.e,
            0x50 => self.acc &= self.e,
            0x58 => self.acc |= self.e,
            0x60 => self.acc ^= self.e,
            0x68 => self.decimal_add(self.e),
            0x70 => self.add(self.e),
            0x78 => self.add(!self.e),
            0x8f => self.acc = 0xFF,
            0x90..=0x93 => {
                let displacement = self.fetch(bus) as i8;
                self.p[0] = self.relative_target(opcode, displacement);
            }
            0x94..=0x97 => self.branch(opcode, bus, self.acc & 0x80 == 0),
            0x98..=0x9b => self.branch(opcode, bus, self.acc == 0),
            0x9c..=0x9f => self.branch(opcode, bus, self.acc != 0),
            0xa8..=0xab => {
                let address = self.effective_address(opcode, bus);
                let value = bus.read(address).wrapping_add(1);
                bus.write(address, value);
                self.acc = value;
            }
            0xb8..=0xbb => {
                let address = self.effective_address(opcode, bus);
                let value = bus.read(address).wrapping_sub(1);
                bus.write(address, value);
                self.acc = value;
            }
            0xc0..=0xc3 | 0xc5..=0xc7 => {
                let address = self.effective_address(opcode, bus);
                self.acc = bus.read(address);
            }
            0xc4 => self.acc = self.fetch(bus),
            0xc8..=0xcb | 0xcd..=0xcf => {
                let address = self.effective_address(opcode, bus);
                bus.write(address, self.acc);
            }
            0xd0..=0xd3 | 0xd5..=0xd7 => {
                let address = self.effective_address(opcode, bus);
                self.acc &= bus.read(address);
            }
            0xd4 => {
                let immediate = self.fetch(bus);
                self.acc &= immediate;
            }
            0xd8..=0xdb | 0xdd..=0xdf => {
                let address = self.effective_address(opcode, bus);
                self.acc |= bus.read(address);
            }
            0xdc => {
                let immediate = self.fetch(bus);
                self.acc |= immediate;
            }
            0xe0..=0xe3 | 0xe5..=0xe7 => {
                let address = self.effective_address(opcode, bus);
                self.acc ^= bus.read(address);
            }
            0xe4 => {
                let immediate = self.fetch(bus);
                self.acc ^= immediate;
            }
            0xe8..=0xeb | 0xed..=0xef => {
                let address = self.effective_address(opcode, bus);
                let operand = bus.read(address);
                self.decimal_add(operand);
            }
            0xec => {
                let immediate = self.fetch(bus);
                self.decimal_add(immediate);
            }
            0xf0..=0xf3 | 0xf5..=0xf7 => {
                let address = self.effective_address(opcode, bus);
                let operand = bus.read(address);
                self.add(operand);
            }
            0xf4 => {
                let immediate = self.fetch(bus);
                self.add(immediate);
            }
            0xf8..=0xfb | 0xfd..=0xff => {
                let address = self.effective_address(opcode, bus);
                let operand = bus.read(address);
                self.add(!operand);
            }
            0xfc => {
                let immediate = self.fetch(bus);
                self.add(!immediate);
            }
            other => {
                // An opcode the SC/MP II does not implement behaves as a no-op;
                // one with the high bit set still consumed its displacement byte.
                if other & 0x80 != 0 {
                    let _ = self.fetch(bus);
                }
            }
        }
        let cycles = CYCLE_TABLE[opcode as usize] as u32;
        bus.advance_cycles(cycles);
        cycles
    }

    /// A conditional jump: when `taken`, `P0` becomes the displaced pointer;
    /// otherwise the displacement byte is still consumed.
    fn branch<B: Bus>(&mut self, opcode: u8, bus: &mut B, taken: bool) {
        let displacement = self.fetch(bus) as i8;
        if taken {
            self.p[0] = self.relative_target(opcode, displacement);
        }
    }

    /// Set or clear one status bit.
    fn set_flag(&mut self, flag: u8, set: bool) {
        if set {
            self.sr |= flag;
        } else {
            self.sr &= !flag;
        }
    }

    /// Binary add with carry in, setting CY and OV: `ACC = ACC + value + CY`.
    fn add(&mut self, value: u8) {
        let carry = u16::from(self.carry());
        let sum = self.acc as u16 + value as u16 + carry;
        let result = sum as u8;
        let overflow = (!(self.acc ^ value) & (self.acc ^ result) & 0x80) != 0;
        self.set_flag(FLAG_OV, overflow);
        self.set_flag(FLAG_CY, sum > 0xFF);
        self.acc = result;
    }

    /// Decimal add with carry in: `ACC = ACC + value + CY` in binary coded
    /// decimal, setting CY when the two-digit result carries out.
    fn decimal_add(&mut self, value: u8) {
        let carry = u16::from(self.carry());
        let low = (self.acc & 0x0F) as u16 + (value & 0x0F) as u16 + carry;
        let low = if low > 9 { low + 6 } else { low };
        let high = (self.acc & 0xF0) as u16 + (value & 0xF0) as u16 + low;
        let carried = high > 0x99;
        let total = if carried { high + 0x60 } else { high };
        self.set_flag(FLAG_CY, carried);
        self.acc = (total & 0xFF) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A flat 64 KiB memory with the Sense pins and the serial pins recorded.
    struct TestBus {
        memory: Vec<u8>,
        sense: u8,
        flags_seen: Vec<u8>,
        serial_out: Vec<u8>,
        serial_in: VecDeque<u8>,
        cycles: u64,
    }

    impl TestBus {
        fn with(program: &[u8]) -> Self {
            let mut memory = vec![0u8; 0x10000];
            memory[..program.len()].copy_from_slice(program);
            Self { memory, sense: FLAG_SENSE_A | FLAG_SENSE_B, flags_seen: Vec::new(), serial_out: Vec::new(), serial_in: VecDeque::new(), cycles: 0 }
        }

        fn run(&mut self, cpu: &mut Cpu, instructions: usize) {
            for _ in 0..instructions {
                if cpu.step(self) == 0 {
                    break;
                }
            }
        }
    }

    impl Bus for TestBus {
        fn read(&mut self, addr: u16) -> u8 {
            self.memory[addr as usize]
        }
        fn write(&mut self, addr: u16, value: u8) {
            self.memory[addr as usize] = value;
        }
        fn sense(&mut self) -> u8 {
            self.sense
        }
        fn flags_written(&mut self, flags: u8) {
            self.flags_seen.push(flags);
        }
        fn serial_out(&mut self, bit: u8) {
            self.serial_out.push(bit);
        }
        fn serial_in(&mut self) -> u8 {
            self.serial_in.pop_front().unwrap_or(1)
        }
        fn advance_cycles(&mut self, cycles: u32) {
            self.cycles += u64::from(cycles);
        }
        fn cycles(&self) -> u64 {
            self.cycles
        }
    }

    #[test]
    fn reset_clears_the_registers_and_leaves_sense_b_high() {
        let cpu = Cpu::new();
        assert_eq!(cpu.sr, FLAG_SENSE_B, "the idle serial line reads high");
        assert_eq!(cpu.pc(), 0);
        assert!(!cpu.carry(), "the carry flag starts clear");
    }

    #[test]
    fn a_program_runs_off_the_end_of_its_page_into_the_start_of_the_same_page() {
        let mut bus = TestBus::with(&[0; 16]);
        bus.memory[0x0FFC..0x1000].fill(0x08);
        let mut cpu = Cpu::new();
        cpu.p[0] = 0x0FFC;
        bus.run(&mut cpu, 4);
        assert_eq!(cpu.pc(), 0x0000, "P0 wraps to the start of its 4 KiB page");
    }

    #[test]
    fn loading_a_displacement_uses_the_named_pointer() {
        // LD 5(P1) ; LD -1(P1) ; LD 0(P2)
        let program = [0xC1, 0x05, 0xC1, 0xFF, 0xC2, 0x00];
        let mut bus = TestBus::with(&program);
        bus.memory[0x2005] = b'B';
        bus.memory[0x2FFF] = b'C';
        bus.memory[0x2006] = 0x5A;
        let mut cpu = Cpu::new();
        cpu.p[1] = 0x2000;
        cpu.p[2] = 0x2006;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, b'B');
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, b'C', "a negative displacement wraps inside the pointer's page");
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x5A);
    }

    #[test]
    fn a_displacement_of_0x80_takes_the_offset_from_the_extension_register() {
        // LD 0x80(P1) with E = 0x10 reads P1 + 0x10.
        let program = [0xC1, 0x80];
        let mut bus = TestBus::with(&program);
        bus.memory[0x3010] = 0x77;
        let mut cpu = Cpu::new();
        cpu.p[1] = 0x3000;
        cpu.e = 0x10;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x77);
    }

    #[test]
    fn auto_indexing_post_increments_a_positive_displacement_and_pre_decrements_a_negative_one() {
        // LD @1(P1) ; LD @-1(P1) ; LD @0(P1)
        let program = [0xC5, 0x01, 0xC5, 0xFF, 0xC5, 0x00];
        let mut bus = TestBus::with(&program);
        bus.memory[0x4000] = 0x11;
        bus.memory[0x4001] = 0x22;
        let mut cpu = Cpu::new();
        cpu.p[1] = 0x4000;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x11, "the access uses the old pointer");
        assert_eq!(cpu.p[1], 0x4001, "and the pointer moves on afterwards");
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x11, "a negative displacement pre-decrements back to 0x4000");
        assert_eq!(cpu.p[1], 0x4000);
    }

    #[test]
    fn auto_indexing_keeps_the_pointer_inside_its_page() {
        let program = [0xC5, 0x01];
        let mut bus = TestBus::with(&program);
        let mut cpu = Cpu::new();
        cpu.p[1] = 0x4FFF;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.p[1], 0x4000, "the pointer wraps inside its own 4 KiB page");
    }

    #[test]
    fn the_immediate_forms_load_operate_on_the_accumulator() {
        // LDI 0x0F ; ANI 0x3C ; ORI 0x40 ; XRI 0xFF ; ADI 0x01
        let program = [0xC4, 0x0F, 0xD4, 0x3C, 0xDC, 0x40, 0xE4, 0xFF, 0xF4, 0x01];
        let mut bus = TestBus::with(&program);
        let mut cpu = Cpu::new();
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x0F);
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x0C);
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x4C);
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0xB3);
        cpu.sr &= !FLAG_CY;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0xB4);
    }

    #[test]
    fn add_sets_carry_and_overflow() {
        let mut bus = TestBus::with(&[0xF4, 0x01]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x7F;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x80);
        assert!(!cpu.carry(), "0x7F + 1 does not carry out of eight bits");
        assert!(cpu.overflow(), "but it does overflow the signed range");
    }

    #[test]
    fn carry_participates_in_the_next_add() {
        let mut bus = TestBus::with(&[0xF4, 0x00]);
        let mut cpu = Cpu::new();
        cpu.acc = 0xFF;
        cpu.sr |= FLAG_CY;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x00);
        assert!(cpu.carry());
    }

    #[test]
    fn complement_and_add_subtracts_through_the_carry_link() {
        // SCL ; CAI 1  -> ACC = ACC + !1 + 1 = ACC - 1
        let mut bus = TestBus::with(&[0x03, 0xFC, 0x01]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x10;
        bus.run(&mut cpu, 2);
        assert_eq!(cpu.acc, 0x0F);
    }

    #[test]
    fn decimal_add_produces_binary_coded_decimal_digits() {
        let mut bus = TestBus::with(&[0xEC, 0x25]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x38;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x63, "38 + 25 is 63 in decimal, not 0x5D");
        assert!(!cpu.carry());
    }

    #[test]
    fn decimal_add_sets_carry_when_the_digits_carry_out() {
        let mut bus = TestBus::with(&[0xEC, 0x60]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x50;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x10);
        assert!(cpu.carry());
    }

    #[test]
    fn shifts_and_rotates_use_the_carry_link() {
        // RRL ; SRL ; SR ; RR
        let mut bus = TestBus::with(&[0x1F, 0x1D, 0x1C, 0x1E]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x81;
        cpu.sr &= !FLAG_CY;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x40, "a zero carry shifts in at the top");
        assert!(cpu.carry(), "the bit shifted out lands in the carry link");
        cpu.acc = 0x02;
        cpu.sr |= FLAG_CY;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x81, "SRL shifts the carry link in");
        cpu.acc = 0x81;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x40, "SR is a plain logical shift right");
        cpu.acc = 0x81;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0xC0, "RR rotates through the top bit");
    }

    #[test]
    fn exchanging_pointer_halves_sets_up_a_sixteen_bit_address() {
        // XPAH P2 ; XPAL P2  with ACC = 0x30 then 0x00 -> P2 = 0x3000
        let mut bus = TestBus::with(&[0x36, 0x32]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x30;
        bus.run(&mut cpu, 1);
        cpu.acc = 0x00;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.p[2], 0x3000);
    }

    #[test]
    fn xppc_swaps_the_program_counter_with_a_pointer() {
        // XPPC P3
        let mut bus = TestBus::with(&[0x3F]);
        let mut cpu = Cpu::new();
        cpu.p[3] = 0x1234;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.pc(), 0x1234);
        assert_eq!(cpu.p[3], 0x0001, "the return address is parked in P3");
    }

    #[test]
    fn jump_stays_in_the_current_page() {
        // JMP -2  (at address 0x0010)
        let mut bus = TestBus::with(&[0; 0x20]);
        bus.memory[0x10] = 0x90;
        bus.memory[0x11] = 0xFE;
        let mut cpu = Cpu::new();
        cpu.p[0] = 0x0010;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.pc(), 0x0010);
    }

    #[test]
    fn conditional_jumps_consume_the_displacement_even_when_not_taken() {
        // JZ +4 ; NOP  with ACC != 0
        let mut bus = TestBus::with(&[0x98, 0x04, 0x08]);
        let mut cpu = Cpu::new();
        cpu.acc = 1;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.pc(), 2, "the displacement byte is still fetched");
        cpu.acc = 0;
        cpu.p[0] = 0;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.pc(), 6, "a taken jump lands on the displaced address");
    }

    #[test]
    fn increment_and_decrement_act_on_memory_and_the_accumulator() {
        // ILD 1(P2) ; DLD 1(P2)
        let mut bus = TestBus::with(&[0xAA, 0x01, 0xBA, 0x01]);
        bus.memory[0x5001] = 0xFE;
        let mut cpu = Cpu::new();
        cpu.p[2] = 0x5000;
        bus.run(&mut cpu, 1);
        assert_eq!(bus.memory[0x5001], 0xFF);
        assert_eq!(cpu.acc, 0xFF);
        bus.run(&mut cpu, 1);
        assert_eq!(bus.memory[0x5001], 0xFE);
        assert_eq!(cpu.acc, 0xFE);
    }

    #[test]
    fn storing_writes_the_accumulator_to_memory() {
        let mut bus = TestBus::with(&[0xCA, 0x02]);
        let mut cpu = Cpu::new();
        cpu.p[2] = 0x6000;
        cpu.acc = 0x42;
        bus.run(&mut cpu, 1);
        assert_eq!(bus.memory[0x6002], 0x42);
    }

    #[test]
    fn cas_writes_the_flag_outputs_and_leaves_the_sense_bits_alone() {
        let mut bus = TestBus::with(&[0x07]);
        bus.sense = FLAG_SENSE_B;
        let mut cpu = Cpu::new();
        cpu.acc = 0xFF;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.sr & FLAG_OUTPUTS, 0x07, "the flag outputs take the accumulator bits");
        assert_eq!(cpu.sr & FLAG_SENSE_B, FLAG_SENSE_B, "Sense B is an input and cannot be written");
        assert_eq!(cpu.sr & FLAG_SENSE_A, 0, "Sense A follows the pin");
        assert_eq!(bus.flags_seen, vec![0x07]);
    }

    #[test]
    fn csa_reads_the_sense_pins_into_the_accumulator() {
        let mut bus = TestBus::with(&[0x06]);
        bus.sense = 0;
        let mut cpu = Cpu::new();
        cpu.sr |= FLAG_SENSE_B;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc & FLAG_SENSE_B, 0, "Sense B going low is visible to the program");
        bus.sense = FLAG_SENSE_B;
        cpu.p[0] = 0;
        bus.run(&mut cpu, 1);
        assert_ne!(cpu.acc & FLAG_SENSE_B, 0);
    }

    #[test]
    fn sio_shifts_the_extension_register_one_bit_out_and_one_bit_in() {
        let mut bus = TestBus::with(&[0x19, 0x19]);
        bus.serial_in = VecDeque::from(vec![1, 0]);
        let mut cpu = Cpu::new();
        cpu.e = 0b0000_0011;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.e & 0x80, 0x80, "the bit on SIN arrives at the top");
        assert_eq!(cpu.e & 1, 1, "the old bit 0 was shifted out");
        bus.run(&mut cpu, 1);
        assert_eq!(bus.serial_out, vec![1, 1], "SOUT carried E bit 0 each time");
    }

    #[test]
    fn halt_stops_the_processor() {
        let mut bus = TestBus::with(&[0x00, 0x08]);
        let mut cpu = Cpu::new();
        assert_eq!(cpu.step(&mut bus), 8);
        assert!(cpu.halted);
        assert_eq!(cpu.step(&mut bus), 0, "a halted processor takes no more cycles");
    }

    #[test]
    fn an_unknown_opcode_behaves_as_a_no_op() {
        let mut bus = TestBus::with(&[0x0F, 0x08]);
        let mut cpu = Cpu::new();
        cpu.acc = 0x55;
        bus.run(&mut cpu, 1);
        assert_eq!(cpu.acc, 0x55);
        assert_eq!(cpu.pc(), 1);
    }

    #[test]
    fn the_cycle_counter_accumulates_instruction_costs() {
        let mut bus = TestBus::with(&[0x08, 0x08, 0xC4, 0x00]);
        let mut cpu = Cpu::new();
        bus.run(&mut cpu, 3);
        assert_eq!(bus.cycles(), 5 + 5 + 10);
    }
}
