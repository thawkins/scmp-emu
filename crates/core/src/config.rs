//! Machine configuration: how much RAM is fitted and what lives in the ROM socket.

/// The SC/MP II has a 16-bit address bus, so a machine can never hold more than 64 KiB.
pub const MAX_RAM_BYTES: u32 = 65_536;
/// The smallest RAM the machine accepts (one 1 KiB page, enough for NIBL's page 1).
pub const MIN_RAM_BYTES: u32 = 1_024;
/// RAM is fitted in whole 1 KiB pages.
pub const RAM_GRANULARITY: u32 = 1_024;
/// The ROM socket is a 4 KiB page at address zero.
pub const ROM_BYTES: usize = 4_096;
/// The address where RAM starts, right above the ROM socket.
pub const RAM_BASE: u16 = ROM_BYTES as u16;
/// Every emulated machine this project knows of boots from the ROM at address zero.
pub const RESET_VECTOR: u16 = 0x0000;
/// Default RAM: 8 KiB, the size of the classic SC/MP II hobby machines.
pub const DEFAULT_RAM_BYTES: u32 = 8_192;

/// Where the ROM image came from; shown in the UI so the operator knows what is running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RomSource {
    /// The clean-room BASIC assembled into this build.
    BuiltIn,
    /// A ROM image file the operator supplied, with the path it came from.
    File(String),
}

/// How much RAM is fitted and which ROM is in the socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineConfig {
    ram_bytes: u32,
    rom: Vec<u8>,
    rom_source: RomSource,
}

/// What went wrong when a configuration value was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The requested RAM size is outside `MIN_RAM_BYTES ..= MAX_RAM_BYTES`.
    RamOutOfRange(u32),
    /// The requested RAM size is not a multiple of [`RAM_GRANULARITY`].
    RamNotAPageMultiple(u32),
    /// A ROM image was larger than the 4 KiB ROM socket.
    RomTooLarge(usize),
    /// A ROM image was empty.
    RomEmpty,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RamOutOfRange(bytes) => write!(f, "RAM size {bytes} bytes is outside {MIN_RAM_BYTES}..={MAX_RAM_BYTES}"),
            Self::RamNotAPageMultiple(bytes) => write!(f, "RAM size {bytes} bytes is not a multiple of {RAM_GRANULARITY}"),
            Self::RomTooLarge(len) => write!(f, "ROM image of {len} bytes does not fit the {ROM_BYTES}-byte socket"),
            Self::RomEmpty => write!(f, "ROM image is empty"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl MachineConfig {
    /// The default machine: 8 KiB of RAM and the built-in BASIC ROM.
    pub fn new(ram_bytes: u32, rom: impl Into<Vec<u8>>) -> Result<Self, ConfigError> {
        validate_ram(ram_bytes)?;
        let rom = rom.into();
        validate_rom(&rom)?;
        Ok(Self { ram_bytes, rom, rom_source: RomSource::BuiltIn })
    }

    /// Replace the ROM image, e.g. with a NIBL image the operator supplied.
    pub fn with_rom(mut self, rom: impl Into<Vec<u8>>, source: RomSource) -> Result<Self, ConfigError> {
        let rom = rom.into();
        validate_rom(&rom)?;
        self.rom = rom;
        self.rom_source = source;
        Ok(self)
    }

    /// RAM size in bytes.
    pub fn ram_bytes(&self) -> u32 {
        self.ram_bytes
    }

    /// The ROM image, at most [`ROM_BYTES`] long.
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// Where the ROM image came from.
    pub fn rom_source(&self) -> &RomSource {
        &self.rom_source
    }

    /// The highest address backed by RAM, exclusive.
    ///
    /// RAM is fitted from [`RAM_BASE`] upward and stops at the top of the
    /// address space; any part that falls in the I/O page is decoded as I/O
    /// rather than RAM.
    pub fn ram_end(&self) -> u32 {
        (RAM_BASE as u32).saturating_add(self.ram_bytes).min(MAX_RAM_BYTES)
    }
}

impl Default for MachineConfig {
    fn default() -> Self {
        Self { ram_bytes: DEFAULT_RAM_BYTES, rom: Vec::new(), rom_source: RomSource::BuiltIn }
    }
}

fn validate_ram(ram_bytes: u32) -> Result<(), ConfigError> {
    if !(MIN_RAM_BYTES..=MAX_RAM_BYTES).contains(&ram_bytes) {
        return Err(ConfigError::RamOutOfRange(ram_bytes));
    }
    if !ram_bytes.is_multiple_of(RAM_GRANULARITY) {
        return Err(ConfigError::RamNotAPageMultiple(ram_bytes));
    }
    Ok(())
}

fn validate_rom(rom: &[u8]) -> Result<(), ConfigError> {
    if rom.is_empty() {
        return Err(ConfigError::RomEmpty);
    }
    if rom.len() > ROM_BYTES {
        return Err(ConfigError::RomTooLarge(rom.len()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_is_accepted_in_page_steps_across_the_whole_range() {
        for pages in 1..=64u32 {
            let config = MachineConfig::new(pages * RAM_GRANULARITY, vec![0u8; 16]).expect("a whole number of pages is valid");
            assert_eq!(config.ram_bytes(), pages * RAM_GRANULARITY);
        }
    }

    #[test]
    fn a_ram_size_that_is_not_a_page_multiple_is_rejected() {
        assert_eq!(MachineConfig::new(3_000, vec![0u8; 16]), Err(ConfigError::RamNotAPageMultiple(3_000)));
    }

    #[test]
    fn ram_below_one_page_or_above_the_address_space_is_rejected() {
        assert_eq!(MachineConfig::new(512, vec![0u8; 16]), Err(ConfigError::RamOutOfRange(512)));
        assert_eq!(
            MachineConfig::new(MAX_RAM_BYTES + RAM_GRANULARITY, vec![0u8; 16]),
            Err(ConfigError::RamOutOfRange(MAX_RAM_BYTES + RAM_GRANULARITY))
        );
    }

    #[test]
    fn a_rom_image_must_fit_the_socket_and_not_be_empty() {
        assert_eq!(MachineConfig::new(4_096, Vec::new()), Err(ConfigError::RomEmpty));
        assert_eq!(MachineConfig::new(4_096, vec![0u8; ROM_BYTES + 1]), Err(ConfigError::RomTooLarge(ROM_BYTES + 1)));
    }

    #[test]
    fn ram_never_reaches_past_the_top_of_the_address_space() {
        let config = MachineConfig::new(MAX_RAM_BYTES, vec![0u8; 16]).expect("64 KiB is valid");
        assert_eq!(config.ram_end(), MAX_RAM_BYTES);
    }
}
