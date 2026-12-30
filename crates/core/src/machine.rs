//! The emulated SC/MP II machine: the processor, its memory map and its I/O page.
//!
//! # Memory map
//!
//! | Address range | Contents |
//! | --- | --- |
//! | `0x0000`..`0x0FFF` | the 4 KiB ROM socket: the built-in BASIC or a NIBL image |
//! | `0x1000`..`0x1000 + ram_bytes` | RAM, sized by the configuration |
//! | `0xF000`..`0xF0FF` | the I/O page: sixteen device registers and 240 bytes of scratch RAM |
//!
//! The scratch RAM at `0xF010`..`0xF0FF` is always present, whatever the RAM
//! size, so a ROM has a workspace it can reach with a pointer fixed at the I/O
//! page. The I/O page wins over ordinary RAM where a large RAM size reaches it.
//!
//! # I/O page
//!
//! | Address | Register |
//! | --- | --- |
//! | `0xF000` | VDU data: a character written here goes to the terminal |
//! | `0xF001` | VDU control: bit 0 clears the screen, bit 1 homes the cursor |
//! | `0xF002` | VDU status: bit 0 is set while a keyboard byte is waiting |
//! | `0xF003` | VDU keyboard: reads the next byte, or 0 when none is waiting |
//! | `0xF004` | VDU cursor column (read/write) |
//! | `0xF005` | VDU cursor row (read/write) |
//! | `0xF006` | VDU break: the host sets it to stop the running program; reading clears it |
//! | `0xF010` | program store command (1 save, 2 load, 3 end) |
//! | `0xF011` | program store data |
//! | `0xF012` | program store status |
//!
//! A NIBL ROM uses none of this: it bit-bangs a serial frame on Flag 0/Sense B
//! and the machine feeds those bytes to the same terminal and keyboard.

use std::collections::VecDeque;

use crate::config::MachineConfig;
use crate::cpu::{Bus, Cpu, FLAG_OUTPUTS, FLAG_SENSE_A, FLAG_SENSE_B};
use crate::serial::SerialLine;
use crate::tape::TapeDevice;
use crate::vdu::{KeyboardBuffer, Screen};

/// The first address of the I/O page.
pub const IO_PAGE: u16 = 0xF000;
/// The last address of the I/O page.
pub const IO_PAGE_END: u16 = 0xF0FF;
/// The device registers occupy the first 32 bytes of the I/O page (the VDU at
/// `0xF000` and the program store at `0xF010`); the rest of the page is scratch
/// RAM that stays present whatever the RAM size is.
pub const IO_REGISTER_BYTES: u16 = 0x0020;
/// VDU data register: write a character to the terminal.
pub const VDU_DATA: u16 = 0xF000;
/// VDU control register: bit 0 clears the screen, bit 1 homes the cursor.
pub const VDU_CONTROL: u16 = 0xF001;
/// VDU status register: bit 0 is set while a keyboard byte is waiting.
pub const VDU_STATUS: u16 = 0xF002;
/// VDU keyboard register: reads the next byte, 0 when none is waiting.
pub const VDU_KEYBOARD: u16 = 0xF003;
/// VDU cursor column register.
pub const VDU_CURSOR_COLUMN: u16 = 0xF004;
/// VDU cursor row register.
pub const VDU_CURSOR_ROW: u16 = 0xF005;
/// VDU break register: the host sets it to stop a running program, and reading
/// it clears it. A ROM polls it in its interpreter loop; the built-in BASIC
/// checks it once per statement and while waiting at the keyboard, so pressing
/// Escape stops a loop that would otherwise never look at the keyboard again.
pub const VDU_BREAK: u16 = 0xF006;
/// Program store command register.
pub const TAPE_COMMAND: u16 = 0xF010;
/// Program store data register.
pub const TAPE_DATA: u16 = 0xF011;
/// Program store status register.
pub const TAPE_STATUS: u16 = 0xF012;
/// Control bit: blank the screen.
pub const VDU_CONTROL_CLEAR: u8 = 0x01;
/// Control bit: move the cursor to the top left corner.
pub const VDU_CONTROL_HOME: u8 = 0x02;
/// Status bit: a keyboard byte is waiting.
pub const VDU_STATUS_KEY_READY: u8 = 0x01;
/// What an unprogrammed ROM byte or unmapped address reads back as.
const OPEN_BUS: u8 = 0xFF;
/// Keyboard bytes buffered before further typing is dropped.
const KEYBOARD_LIMIT: usize = 512;

/// The address space and the devices hanging off it.
#[derive(Debug)]
pub struct MachineBus {
    rom: Vec<u8>,
    rom_window: u32,
    ram: Vec<u8>,
    ram_base: u32,
    ram_end: u32,
    screen: Screen,
    keyboard: KeyboardBuffer,
    tape: TapeDevice,
    serial: SerialLine,
    sio_received: VecDeque<u8>,
    io_scratch: [u8; 256],
    break_requested: bool,
    cycles: u64,
}

impl MachineBus {
    /// Build the address space described by `config`.
    pub fn new(config: &MachineConfig) -> Self {
        let ram_base = u32::from(config.ram_base());
        let ram_end = config.ram_end();
        let ram_len = ram_end.saturating_sub(ram_base) as usize;
        Self {
            rom: config.rom().to_vec(),
            rom_window: config.rom_window(),
            ram: vec![0; ram_len],
            ram_base,
            ram_end,
            screen: Screen::standard(),
            keyboard: KeyboardBuffer::with_limit(KEYBOARD_LIMIT),
            tape: TapeDevice::new(),
            serial: SerialLine::new(),
            sio_received: VecDeque::new(),
            io_scratch: [0; 256],
            break_requested: false,
            cycles: 0,
        }
    }

    /// Ask the ROM to stop the program it is running: the break register reads
    /// as one until the ROM polls it.
    pub fn request_break(&mut self) {
        self.break_requested = true;
    }

    /// Drop a break request that has not been taken yet.
    pub fn clear_break(&mut self) {
        self.break_requested = false;
    }

    /// The terminal the VDU registers and the serial line write to.
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The keyboard queue the VDU registers and the serial line read from.
    pub fn keyboard_mut(&mut self) -> &mut KeyboardBuffer {
        &mut self.keyboard
    }

    /// The program store.
    pub fn tape(&self) -> &TapeDevice {
        &self.tape
    }

    /// The program store, for the host to hand over or pick up program files.
    pub fn tape_mut(&mut self) -> &mut TapeDevice {
        &mut self.tape
    }

    /// The serial line, for the host to set the bit period.
    pub fn serial_mut(&mut self) -> &mut SerialLine {
        &mut self.serial
    }

    /// Microcycles since reset.
    pub fn cycles(&self) -> u64 {
        self.cycles
    }

    /// How much RAM is fitted, in bytes.
    pub fn ram_bytes(&self) -> usize {
        self.ram.len()
    }

    /// The contents of the ROM socket.
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// Whether `addr` is answered by the I/O page.
    fn is_io(addr: u16) -> bool {
        (IO_PAGE..=IO_PAGE_END).contains(&addr)
    }

    /// Whether `addr` is backed by RAM (the I/O page wins where they overlap).
    fn is_ram(&self, addr: u16) -> bool {
        let addr = u32::from(addr);
        addr >= self.ram_base && addr < self.ram_end && !Self::is_io(addr as u16)
    }

    /// Whether `addr` is inside the ROM window.
    fn is_rom(&self, addr: u16) -> bool {
        u32::from(addr) < self.rom_window
    }

    /// Whether `addr` is one of the sixteen device registers rather than the
    /// scratch RAM that shares the page.
    fn is_device(addr: u16) -> bool {
        (IO_PAGE..IO_PAGE + IO_REGISTER_BYTES).contains(&addr)
    }

    /// Read an I/O register.
    fn read_io(&mut self, addr: u16) -> u8 {
        if !Self::is_device(addr) {
            return self.io_scratch[usize::from(addr - IO_PAGE)];
        }
        match addr {
            VDU_STATUS => {
                if self.keyboard.is_empty() {
                    0
                } else {
                    VDU_STATUS_KEY_READY
                }
            }
            VDU_KEYBOARD => self.keyboard.pop().unwrap_or(0),
            VDU_BREAK => u8::from(std::mem::take(&mut self.break_requested)),
            VDU_CURSOR_COLUMN => self.screen.cursor_x() as u8,
            VDU_CURSOR_ROW => self.screen.cursor_y() as u8,
            TAPE_DATA => self.tape.read_data(),
            TAPE_STATUS => self.tape.status(),
            _ => OPEN_BUS,
        }
    }

    /// Write an I/O register.
    fn write_io(&mut self, addr: u16, value: u8) {
        if !Self::is_device(addr) {
            self.io_scratch[usize::from(addr - IO_PAGE)] = value;
            return;
        }
        match addr {
            VDU_DATA => self.screen.put_byte(value),
            VDU_CONTROL => {
                if value & VDU_CONTROL_CLEAR != 0 {
                    self.screen.clear();
                }
                if value & VDU_CONTROL_HOME != 0 {
                    self.screen.set_cursor(0, 0);
                }
            }
            VDU_CURSOR_COLUMN => self.screen.set_cursor(usize::from(value), self.screen.cursor_y()),
            VDU_CURSOR_ROW => self.screen.set_cursor(self.screen.cursor_x(), usize::from(value)),
            TAPE_COMMAND => self.tape.write_command(value),
            TAPE_DATA => self.tape.write_data(value),
            _ => {}
        }
    }

    /// Move bytes that reached the VDU through the serial line onto the screen.
    fn drain_serial_output(&mut self) {
        while let Some(byte) = self.serial.take_received().or_else(|| self.sio_received.pop_front()) {
            self.screen.put_byte(byte);
        }
    }
}

impl Bus for MachineBus {
    fn read(&mut self, addr: u16) -> u8 {
        if self.is_rom(addr) {
            return self.rom.get(usize::from(addr)).copied().unwrap_or(OPEN_BUS);
        }
        if Self::is_io(addr) {
            return self.read_io(addr);
        }
        if self.is_ram(addr) {
            return self.ram[(u32::from(addr) - self.ram_base) as usize];
        }
        OPEN_BUS
    }

    fn write(&mut self, addr: u16, value: u8) {
        if self.is_rom(addr) {
            return;
        }
        if Self::is_io(addr) {
            self.write_io(addr, value);
            return;
        }
        if self.is_ram(addr) {
            self.ram[(u32::from(addr) - self.ram_base) as usize] = value;
        }
    }

    fn sense(&mut self) -> u8 {
        let sense_b = if self.serial.sense_b(self.cycles) { FLAG_SENSE_B } else { 0 };
        sense_b | FLAG_SENSE_A
    }

    fn flags_written(&mut self, flags: u8) {
        self.serial.write_flag_zero(self.cycles, flags & FLAG_OUTPUTS & 1 != 0);
    }

    fn serial_out(&mut self, bit: u8) {
        self.serial.sio_out(bit);
    }

    fn serial_in(&mut self) -> u8 {
        self.serial.sio_in()
    }

    fn advance_cycles(&mut self, cycles: u32) {
        self.cycles += u64::from(cycles);
        self.serial.poll(self.cycles);
        self.drain_serial_output();
    }

    fn cycles(&self) -> u64 {
        self.cycles
    }
}

/// An SC/MP II with its memory and devices.
#[derive(Debug)]
pub struct Machine {
    cpu: Cpu,
    bus: MachineBus,
    instructions: u64,
}

impl Machine {
    /// Build a machine from `config` and reset it.
    pub fn new(config: &MachineConfig) -> Self {
        Self { cpu: Cpu::new(), bus: MachineBus::new(config), instructions: 0 }
    }

    /// Put the processor back into its reset state without clearing the RAM or
    /// the screen.
    pub fn reset(&mut self) {
        self.cpu.reset();
        self.bus.clear_break();
        self.instructions = 0;
    }

    /// Ask the ROM in the socket to stop the program it is running. The request
    /// is taken on the ROM's next poll of the break register, and is dropped by
    /// a reset.
    pub fn request_break(&mut self) {
        self.bus.request_break();
    }

    /// The processor registers.
    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    /// The processor registers, for a debugger to edit.
    pub fn cpu_mut(&mut self) -> &mut Cpu {
        &mut self.cpu
    }

    /// The terminal.
    pub fn screen(&self) -> &Screen {
        self.bus.screen()
    }

    /// The terminal and the keyboard queue together, for a UI that both paints
    /// the screen and types into it.
    pub fn screen_and_keyboard_mut(&mut self) -> (&Screen, &mut KeyboardBuffer) {
        (&self.bus.screen, &mut self.bus.keyboard)
    }

    /// The keyboard queue, for the UI to type into.
    pub fn keyboard_mut(&mut self) -> &mut KeyboardBuffer {
        self.bus.keyboard_mut()
    }

    /// The program store.
    pub fn tape(&self) -> &TapeDevice {
        self.bus.tape()
    }

    /// The program store, for the host to load and collect program files.
    pub fn tape_mut(&mut self) -> &mut TapeDevice {
        self.bus.tape_mut()
    }

    /// The serial line, for the host to set the bit period.
    pub fn serial_mut(&mut self) -> &mut SerialLine {
        self.bus.serial_mut()
    }

    /// Microcycles executed since the machine was built.
    pub fn cycles(&self) -> u64 {
        self.bus.cycles()
    }

    /// Instructions executed since the machine was built.
    pub fn instructions(&self) -> u64 {
        self.instructions
    }

    /// How much RAM is fitted, in bytes.
    pub fn ram_bytes(&self) -> usize {
        self.bus.ram_bytes()
    }

    /// The ROM image in the socket.
    pub fn rom(&self) -> &[u8] {
        self.bus.rom()
    }

    /// Whether the processor has executed `HALT`.
    pub fn halted(&self) -> bool {
        self.cpu.halted
    }

    /// Read one byte of the address space without side effects the program
    /// would not have caused. Reading a device register does consume it, so a
    /// debugger should prefer [`Machine::peek`].
    pub fn read(&mut self, addr: u16) -> u8 {
        self.bus.read(addr)
    }

    /// Read one byte of memory for a debugger: RAM and ROM only, no device
    /// side effects.
    pub fn peek(&self, addr: u16) -> u8 {
        if self.bus.is_rom(addr) {
            return self.bus.rom.get(usize::from(addr)).copied().unwrap_or(OPEN_BUS);
        }
        if MachineBus::is_io(addr) {
            if MachineBus::is_device(addr) {
                return OPEN_BUS;
            }
            return self.bus.io_scratch[usize::from(addr - IO_PAGE)];
        }
        if self.bus.is_ram(addr) {
            return self.bus.ram[(u32::from(addr) - self.bus.ram_base) as usize];
        }
        OPEN_BUS
    }

    /// Write one byte of memory from a debugger or a test.
    pub fn poke(&mut self, addr: u16, value: u8) {
        if MachineBus::is_io(addr) && !MachineBus::is_device(addr) {
            self.bus.io_scratch[usize::from(addr - IO_PAGE)] = value;
            return;
        }
        if self.bus.is_ram(addr) {
            self.bus.ram[(u32::from(addr) - self.bus.ram_base) as usize] = value;
        }
    }

    /// Execute one instruction and return the microcycles it took.
    pub fn step(&mut self) -> u32 {
        let cycles = self.cpu.step(&mut self.bus);
        if cycles > 0 {
            self.instructions += 1;
        }
        cycles
    }

    /// Run until at least `budget` microcycles have been used, the processor
    /// halts, or `max_instructions` instructions have run — the last bound keeps
    /// a runaway program from holding the UI thread. Returns the cycles used.
    pub fn run_for(&mut self, budget: u32, max_instructions: u32) -> u32 {
        let mut used = 0;
        let mut executed = 0;
        while used < budget && executed < max_instructions && !self.cpu.halted {
            let cycles = self.step();
            if cycles == 0 {
                break;
            }
            used += cycles;
            executed += 1;
        }
        used
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MachineConfig;

    fn machine_with(program: &[u8], ram_bytes: u32) -> Machine {
        let config = MachineConfig::new(ram_bytes, program.to_vec()).expect("valid configuration");
        Machine::new(&config)
    }

    #[test]
    fn the_rom_is_readable_and_ignores_writes() {
        let mut machine = machine_with(&[0x08, 0x08], 4_096);
        assert_eq!(machine.read(0), 0x08);
        machine.bus.write(0, 0x99);
        assert_eq!(machine.read(0), 0x08, "the ROM socket is read-only");
    }

    #[test]
    fn ram_starts_just_above_the_rom_and_stops_at_its_configured_size() {
        let mut machine = machine_with(&[0x08], 4_096);
        machine.poke(0x1000, 0x11);
        machine.poke(0x1FFF, 0x22);
        assert_eq!(machine.peek(0x1000), 0x11);
        assert_eq!(machine.peek(0x1FFF), 0x22);
        assert_eq!(machine.peek(0x2000), OPEN_BUS, "a 4 KiB machine has no RAM here");
    }

    #[test]
    fn sixty_four_kilobytes_configuration_fills_the_address_space() {
        let machine = machine_with(&[0x08], 65_536);
        assert_eq!(machine.ram_bytes(), 0x1_0000 - 4_096, "RAM fills everything above a 4 KiB ROM window");
    }

    #[test]
    fn a_character_written_to_the_vdu_register_reaches_the_screen() {
        let mut machine = machine_with(&[0x08], 4_096);
        machine.bus.write(VDU_DATA, b'H');
        machine.bus.write(VDU_DATA, b'i');
        assert_eq!(machine.screen().cell(0, 0), b'H');
        assert_eq!(machine.screen().cell(1, 0), b'i');
    }

    #[test]
    fn the_vdu_control_register_clears_and_homes_the_screen() {
        let mut machine = machine_with(&[0x08], 4_096);
        machine.bus.write(VDU_DATA, b'X');
        machine.bus.write(VDU_CONTROL, VDU_CONTROL_CLEAR | VDU_CONTROL_HOME);
        assert_eq!(machine.screen().cell(0, 0), b' ');
        assert_eq!(machine.screen().cursor_x(), 0);
    }

    #[test]
    fn the_vdu_keyboard_register_reports_and_pops_waiting_bytes() {
        let mut machine = machine_with(&[0x08], 4_096);
        assert_eq!(machine.bus.read(VDU_STATUS) & VDU_STATUS_KEY_READY, 0);
        machine.keyboard_mut().push(b'K');
        assert_ne!(machine.bus.read(VDU_STATUS) & VDU_STATUS_KEY_READY, 0);
        assert_eq!(machine.bus.read(VDU_KEYBOARD), b'K');
        assert_eq!(machine.bus.read(VDU_STATUS) & VDU_STATUS_KEY_READY, 0);
    }

    #[test]
    fn the_break_register_reads_once_and_clears() {
        let mut machine = machine_with(&[0x08], 4_096);
        assert_eq!(machine.bus.read(VDU_BREAK), 0);
        machine.request_break();
        assert_eq!(machine.bus.read(VDU_BREAK), 1, "the ROM sees the request");
        assert_eq!(machine.bus.read(VDU_BREAK), 0, "reading it takes the request");
    }

    #[test]
    fn a_reset_drops_a_break_request_that_was_never_taken() {
        let mut machine = machine_with(&[0x08], 4_096);
        machine.request_break();
        machine.reset();
        assert_eq!(machine.bus.read(VDU_BREAK), 0);
    }

    #[test]
    fn the_cursor_registers_move_the_cursor() {
        let mut machine = machine_with(&[0x08], 4_096);
        machine.bus.write(VDU_CURSOR_COLUMN, 5);
        machine.bus.write(VDU_CURSOR_ROW, 3);
        assert_eq!(machine.screen().cursor_x(), 5);
        assert_eq!(machine.screen().cursor_y(), 3);
        assert_eq!(machine.bus.read(VDU_CURSOR_COLUMN), 5);
        assert_eq!(machine.bus.read(VDU_CURSOR_ROW), 3);
    }

    #[test]
    fn a_program_that_prints_to_the_vdu_runs_on_the_emulated_processor() {
        // LDI 'O' ; ST 0xF000(P2) ; LDI 'K' ; ST 0xF000(P2) ; HALT
        // P2 holds 0xF000: the ST displacement is 0.
        let program = [0xC4, b'O', 0xCA, 0x00, 0xC4, b'K', 0xCA, 0x00, 0x00];
        let mut machine = machine_with(&program, 4_096);
        machine.cpu_mut().p[2] = 0xF000;
        for _ in 0..5 {
            machine.step();
        }
        assert_eq!(machine.screen().cell(0, 0), b'O');
        assert_eq!(machine.screen().cell(1, 0), b'K');
        assert!(machine.halted());
    }

    #[test]
    fn the_run_loop_stops_when_the_cycle_budget_is_spent() {
        let mut machine = machine_with(&[0x90, 0xFE], 4_096);
        let used = machine.run_for(100, 10_000);
        assert!(used >= 100);
        assert!(used < 100 + 20, "it stops as soon as the budget is covered");
    }

    #[test]
    fn the_run_loop_stops_when_the_program_halts() {
        let mut machine = machine_with(&[0x00], 4_096);
        machine.run_for(1_000, 10_000);
        assert!(machine.halted());
        assert_eq!(machine.instructions(), 1);
    }
}
