//! Reports the size of the built-in ROM image.

use scmp_core::asm::assemble;
use scmp_core::rom::BUILTIN_ROM_SOURCE;

#[test]
fn builtin_rom_fits_its_window() {
    let output = assemble(BUILTIN_ROM_SOURCE).expect("the built-in ROM source assembles");
    println!("built-in ROM: {} bytes", output.bytes.len());
    assert!(output.bytes.len() <= 8_192, "the built-in ROM fits an 8 KiB window");
}
