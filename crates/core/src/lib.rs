//! An emulator core for the National Semiconductor SC/MP II (INS8060) with a
//! virtual VDU and a host-backed program store.
//!
//! The crate is pure: it owns no filesystem handles and no window. A host (the
//! `scmp-emu` application, or a test) builds a [`machine::Machine`] from a
//! [`config::MachineConfig`], types into its [`vdu::KeyboardBuffer`], and reads
//! the [`vdu::Screen`] back out.
//!
//! * [`cpu`] - the SC/MP II processor.
//! * [`machine`] - the address map, the I/O page and the run loop.
//! * [`config`] - how much RAM is fitted and which ROM is in the socket.
//! * [`vdu`] - the character terminal.
//! * [`serial`] - the bit-banged serial line behind the terminal.
//! * [`tape`] - the program byte stream used to save and load BASIC programs.
//! * [`asm`] - the assembler that builds the built-in ROM from SC/MP source.

pub mod asm;
pub mod config;
pub mod cpu;
pub mod machine;
pub mod rom;
pub mod serial;
pub mod tape;
pub mod vdu;
