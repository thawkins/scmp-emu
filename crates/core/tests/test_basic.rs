//! Behaviour tests for the built-in BASIC: type lines at the keyboard, run the
//! emulated processor, and read what the VDU printed after the echoed line.

use scmp_core::config::MachineConfig;
use scmp_core::machine::Machine;
use scmp_core::rom::builtin_rom;

/// An emulated machine with the built-in ROM, booted and waiting at its prompt.
struct Harness {
    machine: Machine,
}

impl Harness {
    fn new() -> Self {
        let config = MachineConfig::new(8_192, builtin_rom().to_vec()).expect("the built-in ROM fits");
        let mut machine = Machine::new(&config);
        machine.run_for(400_000, 400_000);
        Self { machine }
    }

    /// Type one line and return only what the machine printed after echoing it.
    fn line(&mut self, text: &str) -> String {
        for byte in text.bytes() {
            self.machine.keyboard_mut().push(byte);
        }
        self.machine.keyboard_mut().push(b'\r');
        self.machine.run_for(8_000_000, 2_000_000);
        let screen = self.screen();
        let echo = text.to_ascii_uppercase();
        match screen.rfind(&echo) {
            Some(index) => screen[index + echo.len()..].split_whitespace().collect::<Vec<_>>().join(" "),
            None => String::new(),
        }
    }

    /// The whole screen as one string.
    fn screen(&self) -> String {
        self.machine.screen().text().join("\n")
    }

    /// Type a program and run it, returning the output of the run.
    fn run(&mut self, lines: &[&str]) -> String {
        for line in lines {
            self.line(line);
        }
        self.line("RUN")
    }
}

#[test]
fn test_basic_prints_the_result_of_an_expression() {
    let mut harness = Harness::new();
    let answer = harness.line("PRINT 2+3*4");
    assert!(answer.contains("14"), "saw: {answer}");
}

#[test]
fn test_basic_honours_parentheses_and_unary_minus() {
    let mut harness = Harness::new();
    assert!(harness.line("PRINT (2+3)*4").contains("20"));
    assert!(harness.line("PRINT -7+2").contains("-5"));
}

#[test]
fn test_basic_prints_a_string_literal() {
    let mut harness = Harness::new();
    assert!(harness.line("PRINT \"HELLO WORLD\"").contains("HELLO WORLD"));
}

#[test]
fn test_basic_stores_a_program_and_runs_it() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 PRINT \"HI\"", "20 END"]);
    assert!(answer.contains("HI"), "saw: {answer}");
}

#[test]
fn test_basic_lists_a_program() {
    let mut harness = Harness::new();
    harness.line("10 PRINT 1");
    harness.line("20 PRINT 2");
    let answer = harness.line("LIST");
    assert!(answer.contains("10 PRINT 1"), "saw: {answer}");
    assert!(answer.contains("20 PRINT 2"), "saw: {answer}");
}

#[test]
fn test_basic_remembers_a_variable_between_lines() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 LET A=6", "20 LET B=A*7", "30 PRINT B", "40 END"]);
    assert!(answer.contains("42"), "saw: {answer}");
}

#[test]
fn test_basic_takes_a_bare_assignment() {
    let mut harness = Harness::new();
    harness.line("Z=9");
    assert!(harness.line("PRINT Z").contains('9'));
}

#[test]
fn test_basic_jumps_with_goto() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 GOTO 30", "20 PRINT 111", "30 PRINT 222", "40 END"]);
    assert!(answer.contains("222"), "saw: {answer}");
    assert!(!answer.contains("111"), "the jump should skip line 20, saw: {answer}");
}

#[test]
fn test_basic_runs_a_for_loop() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 FOR I=1 TO 3", "20 PRINT I", "30 NEXT I", "40 END"]);
    assert!(answer.contains('1') && answer.contains('2') && answer.contains('3'), "saw: {answer}");
}

#[test]
fn test_basic_tests_a_condition() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 A=5", "20 IF A>3 THEN PRINT 1", "30 IF A<3 THEN PRINT 2", "40 END"]);
    assert!(answer.contains('1'), "saw: {answer}");
    assert!(!answer.contains('2'), "the false branch should not print, saw: {answer}");
}

#[test]
fn test_basic_calls_a_subroutine() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 GOSUB 100", "20 PRINT 2", "30 END", "100 PRINT 1", "110 RETURN"]);
    assert!(answer.contains('1'), "saw: {answer}");
    assert!(answer.contains('2'), "saw: {answer}");
}

#[test]
fn test_basic_saves_the_program_to_the_program_store() {
    let mut harness = Harness::new();
    harness.line("10 PRINT 1");
    harness.line("20 END");
    harness.line("SAVE");
    let saved = harness.machine.tape_mut().take_saved().expect("the program was saved");
    let text = String::from_utf8_lossy(&saved).into_owned();
    assert!(text.contains("PRINT 1"), "the saved bytes are the program text, saw: {text:?}");
}

#[test]
fn test_basic_loads_a_program_from_the_program_store() {
    let mut harness = Harness::new();
    // A program as it would come off the host's disk: [length, number high, number low, text]
    // records of [length, number high, number low, text], ended by a zero length
    let program = b"\x08\x00\x0APRINT 7\x03\x00\x14END\x00";
    harness.machine.tape_mut().offer_load(program.to_vec());
    harness.line("LOAD");
    let answer = harness.line("LIST");
    assert!(answer.contains("PRINT 7"), "the loaded program should list, saw: {answer}");
}

#[test]
fn test_basic_reports_a_syntax_error_instead_of_hanging() {
    let mut harness = Harness::new();
    assert!(harness.line("PRINT )").contains("SNTX"));
    assert!(harness.line("PRINT 5").contains('5'), "the interpreter still answers afterwards");
}

#[test]
fn test_basic_stops_a_runaway_program_when_the_host_asks() {
    let mut harness = Harness::new();
    harness.line("10 GOTO 10");
    harness.line("RUN");
    harness.machine.request_break();
    harness.machine.run_for(8_000_000, 2_000_000);
    assert!(harness.screen().contains("BREAK"), "the break should be reported, saw:\n{}", harness.screen());
    assert!(harness.line("PRINT 5").contains('5'), "the interpreter answers again after a break");
}

#[test]
fn test_basic_stops_waiting_for_input_when_the_host_asks() {
    let mut harness = Harness::new();
    harness.run(&["10 INPUT A", "20 END"]);
    harness.machine.request_break();
    harness.machine.run_for(8_000_000, 2_000_000);
    assert!(harness.screen().contains("BREAK"), "a break ends the INPUT prompt, saw:\n{}", harness.screen());
    assert!(harness.line("PRINT 5").contains('5'), "the interpreter answers again after a break");
}

#[test]
fn test_basic_new_empties_the_program() {
    let mut harness = Harness::new();
    harness.line("10 PRINT 1");
    harness.line("NEW");
    let answer = harness.line("LIST");
    assert!(!answer.contains("PRINT 1"), "NEW should erase the program, saw: {answer}");
}

#[test]
fn test_basic_input_reads_a_number_from_the_keyboard() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 INPUT A", "20 PRINT A", "30 END"]);
    assert!(answer.contains('?'), "INPUT should prompt, saw: {answer}");
    harness.line("42");
    let screen = harness.screen();
    assert!(screen.matches("42").count() >= 2, "the echoed value and the printed value should both show, saw: {screen}");
}

#[test]
fn test_basic_reports_division_by_zero() {
    let mut harness = Harness::new();
    assert!(harness.line("PRINT 1/0").contains("DIV0"));
}

#[test]
fn test_basic_reports_a_missing_line_number() {
    let mut harness = Harness::new();
    assert!(harness.line("GOTO 999").contains("NOGO"));
}

#[test]
fn test_basic_clears_the_screen() {
    let mut harness = Harness::new();
    harness.line("PRINT \"GONE\"");
    harness.line("CLS");
    assert!(!harness.screen().contains("GONE"), "CLS should blank the display, saw: {}", harness.screen());
}

#[test]
fn test_basic_counts_down_with_a_negative_step() {
    let mut harness = Harness::new();
    let answer = harness.run(&["10 FOR I=3 TO 1 STEP -1", "20 PRINT I", "30 NEXT I", "40 END"]);
    for expected in ['3', '2', '1'] {
        assert!(answer.contains(expected), "the loop should print {expected}, saw: {answer}");
    }
}

#[test]
fn test_basic_rem_does_nothing() {
    let mut harness = Harness::new();
    harness.line("10 REM this is a comment");
    harness.line("20 PRINT 9");
    let answer = harness.line("RUN");
    assert!(answer.contains('9'), "saw: {answer}");
}
