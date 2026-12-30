//! The headless side of the application: the running machine, the ROM in its
//! socket, and the program file on the host's disk.
//!
//! Everything here is testable without a window: [`Session::run`] advances the
//! emulated processor, [`Session::open_program`] and [`Session::poll_tape`]
//! move BASIC programs between the host's file and the emulated machine.

use std::path::Path;

use scmp_core::config::{MachineConfig, RomSource};
use scmp_core::machine::Machine;
use scmp_core::rom::builtin_rom;
use scmp_core::tape::TapeState;

/// The app's emulated machine plus the host-side file it saves programs to.
#[derive(Debug)]
pub struct Session {
    ram_bytes: u32,
    rom: Vec<u8>,
    rom_source: RomSource,
    machine: Machine,
    program_path: String,
    loading_offered: bool,
    message: String,
}

impl Session {
    /// A machine with the built-in ROM, `ram_bytes` of RAM and `program_path`
    /// as the file its `SAVE` and `LOAD` commands use.
    pub fn new(ram_bytes: u32, program_path: impl Into<String>) -> Self {
        let rom = builtin_rom().to_vec();
        let config = MachineConfig::new(ram_bytes, rom.clone()).unwrap_or_default();
        let machine = Machine::new(&config);
        Self {
            ram_bytes: config.ram_bytes(),
            rom,
            rom_source: RomSource::BuiltIn,
            machine,
            program_path: program_path.into(),
            loading_offered: false,
            message: String::new(),
        }
    }

    /// The machine being emulated.
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// The machine being emulated, for keyboard input and the debugger.
    pub fn machine_mut(&mut self) -> &mut Machine {
        &mut self.machine
    }

    /// How much RAM is fitted, in bytes.
    pub fn ram_bytes(&self) -> u32 {
        self.ram_bytes
    }

    /// Whether the ROM image is the built-in one or a file.
    pub fn rom_source(&self) -> &RomSource {
        &self.rom_source
    }

    /// The last thing the app wants to tell the operator.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Note something for the operator to read in the status bar.
    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    /// Change how much RAM is fitted. The machine is rebuilt from reset, because
    /// its address map changes.
    pub fn set_ram_bytes(&mut self, ram_bytes: u32) {
        let config = match MachineConfig::new(ram_bytes, self.rom.clone()) {
            Ok(config) => config,
            Err(error) => {
                self.message = error.to_string();
                return;
            }
        };
        self.ram_bytes = config.ram_bytes();
        self.machine = Machine::new(&config);
        self.loading_offered = false;
        self.message = format!("{} KiB of RAM fitted", self.ram_bytes / 1024);
    }

    /// Put a ROM image file in the socket, replacing whatever was there.
    ///
    /// # Errors
    ///
    /// Returns the reason the file could not be read or does not fit the 4 KiB
    /// ROM socket.
    pub fn load_rom(&mut self, path: &Path) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let config = MachineConfig::new(self.ram_bytes, self.rom.clone())
            .and_then(|config| config.with_rom(bytes, RomSource::File(path.display().to_string())))
            .map_err(|error| error.to_string())?;
        self.rom = config.rom().to_vec();
        self.rom_source = config.rom_source().clone();
        self.machine = Machine::new(&config);
        self.loading_offered = false;
        Ok(format!("ROM loaded from {}", path.display()))
    }

    /// Go back to the built-in ROM and the configured RAM size.
    pub fn load_builtin_rom(&mut self) {
        self.rom = builtin_rom().to_vec();
        self.rom_source = RomSource::BuiltIn;
        if let Ok(config) = MachineConfig::new(self.ram_bytes, self.rom.clone()) {
            self.machine = Machine::new(&config);
            self.loading_offered = false;
            self.message = "built-in ROM restored".to_string();
        }
    }

    /// Reset the processor, leaving RAM and the screen as they are.
    pub fn reset(&mut self) {
        self.machine.reset();
        self.loading_offered = false;
        self.message = "processor reset".to_string();
    }

    /// Advance the emulated processor by `budget` microcycles, running at most
    /// `max_instructions` instructions so a runaway program cannot hold the UI.
    pub fn run(&mut self, budget: u32, max_instructions: u32) {
        self.machine.run_for(budget, max_instructions);
    }

    /// Read `path` and offer its bytes to the machine's program store, so a
    /// `LOAD` command from the running BASIC finds them.
    ///
    /// # Errors
    ///
    /// Returns the reason the file could not be read.
    pub fn open_program(&mut self, path: &Path) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let length = bytes.len();
        self.machine.tape_mut().offer_load(bytes);
        self.program_path = path.display().to_string();
        self.loading_offered = true;
        Ok(format!("{length} bytes ready to LOAD from {}", path.display()))
    }

    /// Write whatever the machine last saved to the program file.
    ///
    /// # Errors
    ///
    /// Returns the reason the file could not be written.
    pub fn save_program(&mut self) -> Result<String, String> {
        let bytes = match self.machine.tape_mut().take_saved() {
            Some(bytes) => bytes,
            None => return Err("nothing has been saved yet: type SAVE in BASIC".to_string()),
        };
        let length = bytes.len();
        craft_atomic::atomic_write(Path::new(&self.program_path), &bytes).map_err(|error| format!("{}: {error}", self.program_path))?;
        Ok(format!("{length} bytes saved to {}", self.program_path))
    }

    /// Serve the host side of the machine's program store: offer the file's
    /// bytes when the BASIC asks to load, and write the file when it finishes a
    /// save. Call once per frame.
    pub fn poll_tape(&mut self) {
        if self.machine.tape().state() != TapeState::Loading {
            self.loading_offered = false;
            return;
        }
        if self.loading_offered {
            return;
        }
        self.loading_offered = true;
        match std::fs::read(&self.program_path) {
            Ok(bytes) => {
                self.message = format!("loading {} bytes from {}", bytes.len(), self.program_path);
                self.machine.tape_mut().offer_load(bytes);
            }
            Err(error) => {
                self.message = format!("{}: {error}", self.program_path);
                self.machine.tape_mut().fail(error.to_string());
            }
        }
        if let Some(bytes) = self.machine.tape_mut().take_saved() {
            match craft_atomic::atomic_write(Path::new(&self.program_path), &bytes) {
                Ok(()) => self.message = format!("saved {} bytes to {}", bytes.len(), self.program_path),
                Err(error) => self.message = format!("{}: {error}", self.program_path),
            }
        }
    }
}
