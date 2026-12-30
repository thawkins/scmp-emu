//! The built-in ROM: clean-room SC/MP II source assembled into the 4 KiB ROM
//! image the machine boots from.
//!
//! The source lives in `rom/basic.asm` so it can be read as SC/MP assembly
//! rather than as a hexadecimal blob. It is assembled once, on first use, by
//! this crate's own [`crate::asm`] assembler.

use std::sync::OnceLock;

/// The SC/MP II source of the built-in ROM.
pub const BUILTIN_ROM_SOURCE: &str = include_str!("../rom/basic.asm");

/// The assembled built-in ROM image.
///
/// If the source does not assemble the image is empty, which leaves the
/// machine booting into an unprogrammed socket; [`builtin_rom_assembles`]
/// guards that in the test suite.
pub fn builtin_rom() -> &'static [u8] {
    static ROM: OnceLock<Vec<u8>> = OnceLock::new();
    ROM.get_or_init(|| match crate::asm::assemble(BUILTIN_ROM_SOURCE) {
        Ok(output) => output.bytes,
        Err(_) => Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asm::assemble;
    use crate::config::MAX_ROM_BYTES;

    #[test]
    fn builtin_rom_assembles() {
        let output = assemble(BUILTIN_ROM_SOURCE).expect("the built-in ROM source assembles");
        assert!(!output.bytes.is_empty());
        assert!(output.bytes.len() <= MAX_ROM_BYTES, "the ROM image is {} bytes and must fit a ROM window", output.bytes.len());
    }

    #[test]
    fn the_builtin_rom_starts_at_the_reset_vector() {
        let output = assemble(BUILTIN_ROM_SOURCE).expect("the built-in ROM source assembles");
        assert_eq!(output.symbols.get("reset"), Some(&0x0000), "the processor fetches from address zero after reset");
    }
}
