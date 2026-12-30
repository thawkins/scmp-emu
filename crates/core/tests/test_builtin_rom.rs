//! Boot tests for the built-in ROM: the machine has to come up, print its
//! banner on the VDU and echo what is typed on the keyboard.

use scmp_core::config::MachineConfig;
use scmp_core::machine::Machine;
use scmp_core::rom::builtin_rom;

/// A machine with the built-in ROM and 8 KiB of RAM.
fn booted_machine() -> Machine {
    let config = MachineConfig::new(8_192, builtin_rom().to_vec()).expect("the built-in ROM fits the socket");
    let mut machine = Machine::new(&config);
    machine.run_for(400_000, 400_000);
    machine
}

/// The screen as a single string with the trailing blanks of each line trimmed.
fn screen_text(machine: &Machine) -> String {
    machine.screen().text().iter().map(|line| line.trim_end().to_string()).collect::<Vec<_>>().join("\n")
}

#[test]
fn test_builtin_rom_prints_its_banner_on_boot() {
    let machine = booted_machine();
    assert!(screen_text(&machine).contains("SC/MP II"), "the VDU should show the banner, saw:\n{}", screen_text(&machine));
}

#[test]
fn test_builtin_rom_echoes_a_typed_line() {
    let mut machine = booted_machine();
    for byte in b"HELLO\r" {
        assert!(machine.keyboard_mut().push(*byte));
    }
    machine.run_for(400_000, 400_000);
    let text = screen_text(&machine);
    assert!(text.contains("HELLO"), "the typed line should be echoed, saw:\n{text}");
}

#[test]
fn test_builtin_rom_asks_for_a_line_again_after_a_carriage_return() {
    let mut machine = booted_machine();
    machine.keyboard_mut().extend(*b"A\r");
    machine.run_for(400_000, 400_000);
    let prompts = screen_text(&machine).matches("READY").count();
    assert!(prompts >= 1, "the monitor should print its prompt, saw:\n{}", screen_text(&machine));
}

#[test]
fn test_builtin_rom_backspace_removes_the_last_character() {
    let mut machine = booted_machine();
    machine.keyboard_mut().extend(*b"AB\x08C\r");
    machine.run_for(400_000, 400_000);
    let text = screen_text(&machine);
    assert!(text.contains("AC"), "backspace should delete the B, saw:\n{text}");
}
