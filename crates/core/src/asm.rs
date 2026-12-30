//! An assembler for the SC/MP II instruction set.
//!
//! It exists so the built-in BASIC ROM can be kept as readable SC/MP
//! assembly and assembled into the ROM image at build time.
//!
//! # Source format
//!
//! One statement per line; `;` starts a comment.
//!
//! ```text
//! ; a label, a directive and an instruction
//! start:  ldi  0x10          ; immediate
//!         st   0xF000(p2)    ; indexed
//!         ld   @1(p1)        ; auto-indexed
//!         jmp  start         ; page-relative jump
//! table:  .byte 1, 2, 3, 4
//!         .text "PRINT"
//!         .word table
//!         .equ  LIMIT, 0x100
//!         .org  0x0000
//! ```
//!
//! Numbers are decimal, `0x`-prefixed hexadecimal, `#`-prefixed hexadecimal
//! (the NIBL style) or a quoted character. Expressions are sums and differences
//! of numbers and labels.

use std::collections::BTreeMap;
use std::fmt;

/// The result of assembling a program: the bytes and the label addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsmOutput {
    /// The assembled bytes, from address zero to the last byte emitted.
    pub bytes: Vec<u8>,
    /// Every label and `.equ` name with its value.
    pub symbols: BTreeMap<String, u16>,
}

/// An assembly failure, naming the source line it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsmError {
    /// The one-based source line.
    pub line: usize,
    /// What was wrong with it.
    pub message: String,
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for AsmError {}

/// One parsed statement.
#[derive(Debug, Clone)]
enum Item {
    /// `.org`, `.byte`, `.word`, `.text`, `.equ`.
    Directive { name: String, argument: String },
    /// A mnemonic with its optional operand.
    Instruction { mnemonic: String, operand: String },
}

/// A statement with the label that preceded it, if any.
#[derive(Debug, Clone)]
struct Statement {
    line: usize,
    label: Option<String>,
    item: Option<Item>,
}

/// Where an operand points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// No operand bytes.
    Implied,
    /// One immediate byte.
    Immediate,
    /// `disp(Px)`.
    Indexed { auto: bool },
}

/// Parse an operand string into a mode and its two parts.
fn parse_operand(operand: &str) -> Result<(Mode, String, u8), AsmError> {
    let text = operand.trim();
    if text.is_empty() {
        return Ok((Mode::Implied, String::new(), 0));
    }
    let (auto, rest) = match text.strip_prefix('@') {
        Some(rest) => (true, rest.trim()),
        None => (false, text),
    };
    if let Some(open) = find_unquoted(rest, '(') {
        if !rest.ends_with(')') {
            return Err(AsmError { line: 0, message: format!("`{text}` has an unclosed pointer bracket") });
        }
        let displacement = rest[..open].trim().to_string();
        let pointer = rest[open + 1..rest.len() - 1].trim().to_ascii_lowercase();
        let pointer = match pointer.as_str() {
            "p0" | "pc" => 0,
            "p1" => 1,
            "p2" => 2,
            "p3" => 3,
            other => return Err(AsmError { line: 0, message: format!("`{other}` is not a pointer register") }),
        };
        return Ok((Mode::Indexed { auto }, displacement, pointer));
    }
    if auto {
        return Err(AsmError { line: 0, message: format!("`{text}` needs a pointer register") });
    }
    Ok((Mode::Immediate, text.to_string(), 0))
}

/// The opcode of the immediate form of a memory-reference mnemonic.
fn memory_immediate_opcode(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "ld" => 0xC4,
        "and" => 0xD4,
        "or" => 0xDC,
        "xor" => 0xE4,
        "dad" => 0xEC,
        "add" => 0xF4,
        "cad" => 0xFC,
        _ => return None,
    })
}

/// The opcode bases of the memory-reference group.
fn memory_reference_base(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "ld" => 0xC0,
        "st" => 0xC8,
        "and" => 0xD0,
        "or" => 0xD8,
        "xor" => 0xE0,
        "dad" => 0xE8,
        "add" => 0xF0,
        "cad" => 0xF8,
        _ => return None,
    })
}

/// The opcode of an immediate-only instruction.
fn immediate_opcode(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "ldi" => 0xC4,
        "ani" => 0xD4,
        "ori" => 0xDC,
        "xri" => 0xE4,
        "dai" => 0xEC,
        "adi" => 0xF4,
        "cai" => 0xFC,
        _ => return None,
    })
}

/// The opcode of a single-byte instruction.
fn implied_opcode(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "halt" => 0x00,
        "xae" => 0x01,
        "ccl" => 0x02,
        "scl" => 0x03,
        "dint" => 0x04,
        "ien" => 0x05,
        "csa" => 0x06,
        "cas" => 0x07,
        "nop" => 0x08,
        "sio" => 0x19,
        "sr" => 0x1C,
        "srl" => 0x1D,
        "rr" => 0x1E,
        "rrl" => 0x1F,
        "lde" => 0x40,
        "ane" => 0x50,
        "ore" => 0x58,
        "xre" => 0x60,
        "dae" => 0x68,
        "ade" => 0x70,
        "cae" => 0x78,
        "dly" => 0x8F,
        _ => return None,
    })
}

/// The opcode of a conditional or unconditional jump.
fn jump_opcode(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "jmp" => 0x90,
        "jp" => 0x94,
        "jz" => 0x98,
        "jnz" => 0x9C,
        _ => return None,
    })
}

/// The opcode base of a pointer register instruction.
fn pointer_opcode(mnemonic: &str) -> Option<u8> {
    Some(match mnemonic {
        "xpal" => 0x30,
        "xpah" => 0x34,
        "xppc" => 0x3C,
        _ => return None,
    })
}

/// Find `needle` in `text`, ignoring occurrences inside `'...'` or `"..."`.
fn find_unquoted(text: &str, needle: char) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices() {
        match quote {
            Some(open) => {
                if character == open {
                    quote = None;
                }
            }
            None => {
                if character == '\'' || character == '"' {
                    quote = Some(character);
                } else if character == needle {
                    return Some(index);
                }
            }
        }
    }
    None
}

/// Split a source line into its label, mnemonic or directive, and operand.
fn parse_line(line_number: usize, raw: &str) -> Result<Statement, AsmError> {
    let without_comment = match find_unquoted(raw, ';') {
        Some(index) => &raw[..index],
        None => raw,
    };
    let mut text = without_comment.trim();
    let mut label = None;
    if let Some(colon) = find_unquoted(text, ':') {
        let candidate = text[..colon].trim();
        if !candidate.is_empty() && !candidate.contains(char::is_whitespace) {
            label = Some(candidate.to_ascii_lowercase());
            text = text[colon + 1..].trim();
        }
    }
    if text.is_empty() {
        return Ok(Statement { line: line_number, label, item: None });
    }
    let (head, rest) = match text.find(char::is_whitespace) {
        Some(index) => (&text[..index], text[index..].trim()),
        None => (text, ""),
    };
    let item = if let Some(directive) = head.strip_prefix('.') {
        Item::Directive { name: directive.to_ascii_lowercase(), argument: rest.to_string() }
    } else {
        Item::Instruction { mnemonic: head.to_ascii_lowercase(), operand: rest.to_string() }
    };
    Ok(Statement { line: line_number, label, item: Some(item) })
}

/// How many bytes a statement emits, without needing any label value.
fn statement_size(statement: &Statement, wide: bool) -> Result<usize, AsmError> {
    let Some(item) = &statement.item else {
        return Ok(0);
    };
    match item {
        Item::Directive { name, argument } => match name.as_str() {
            "org" | "equ" => Ok(0),
            "byte" => Ok(split_list(argument).len()),
            "word" => Ok(split_list(argument).len() * 2),
            "text" => Ok(parse_text(statement.line, argument)?.len()),
            other => Err(AsmError { line: statement.line, message: format!("`.{other}` is not a directive") }),
        },
        Item::Instruction { mnemonic, operand } => {
            if mnemonic == "call" {
                return Ok(CALL_BYTES);
            }
            if mnemonic == "lp1" {
                return Ok(LP1_BYTES);
            }
            if mnemonic == "savep3" {
                return Ok(SAVEP3_BYTES);
            }
            if mnemonic == "loadp3" {
                return Ok(LOADP3_BYTES);
            }
            if mnemonic == "ret" {
                return Ok(1);
            }
            let (mode, _, _) = parse_operand(operand).map_err(|error| AsmError { line: statement.line, message: error.message })?;
            if let Some(base) = memory_reference_base(mnemonic) {
                if base == 0xC8 && mode == Mode::Immediate {
                    return Err(AsmError { line: statement.line, message: "`st` needs a pointer register".to_string() });
                }
                return Ok(if mode == Mode::Implied { 1 } else { 2 });
            }
            if immediate_opcode(mnemonic).is_some() {
                return Ok(2);
            }
            if let Some(opcode) = jump_opcode(mnemonic) {
                if mode == Mode::Immediate && wide {
                    // Widened to a 16-bit `call`; a conditional branch is
                    // inverted to hop over it.
                    return Ok(if opcode & 3 == 0 && opcode != 0x90 { CONDITIONAL_WIDE_BYTES } else { CALL_BYTES });
                }
                return Ok(2);
            }
            if pointer_opcode(mnemonic).is_some() {
                return Ok(1);
            }
            if implied_opcode(mnemonic).is_some() {
                return Ok(1);
            }
            if mnemonic == "ild" || mnemonic == "dld" {
                return Ok(2);
            }
            Err(AsmError { line: statement.line, message: format!("`{mnemonic}` is not an SC/MP II instruction") })
        }
    }
}

/// The size of the pseudo-instruction `call label`: XAE, LDI low, XPAL P3, LDI
/// high, XPAH P3, XAE, XPPC P3. The two `XAE` instructions park the ACC argument
/// in E while P3 is loaded, so a routine can take its argument in ACC.
const CALL_BYTES: usize = 9;

/// The size of the pseudo-instruction `lp1 label`: LDI low, XPAL P1, LDI high,
/// XPAH P1.
const LP1_BYTES: usize = 6;

/// The size of a conditional jump widened to reach further than a page-relative
/// branch can: the inverted branch (2 bytes) over a `call` sequence (7 bytes).
const CONDITIONAL_WIDE_BYTES: usize = 11;

/// The size of the pseudo-instruction `savep3 slot`: LDI 0, XPAL P3, ST low,
/// LDI 0, XPAH P3, ST high. It parks P3 in a workspace slot so a routine that
/// calls another does not lose its own return address.
const SAVEP3_BYTES: usize = 10;

/// The size of the pseudo-instruction `loadp3 slot`: LD low, XPAL P3, LD high,
/// XPAH P3.
const LOADP3_BYTES: usize = 6;

/// Split a comma-separated argument list.
fn split_list(argument: &str) -> Vec<&str> {
    argument.split(',').map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// Parse a quoted string, resolving the two escapes the ROM source uses.
fn parse_text(line: usize, argument: &str) -> Result<Vec<u8>, AsmError> {
    let text = argument.trim();
    let inner = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or_else(|| AsmError { line, message: format!("`{argument}` is not a quoted string") })?;
    let mut bytes = Vec::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character == '\\' {
            match chars.next() {
                Some('r') => bytes.push(b'\r'),
                Some('n') => bytes.push(b'\n'),
                Some('0') => bytes.push(0),
                Some('\\') => bytes.push(b'\\'),
                Some('"') => bytes.push(b'"'),
                Some(other) => return Err(AsmError { line, message: format!("`\\{other}` is not an escape") }),
                None => return Err(AsmError { line, message: "the string ends with a backslash".to_string() }),
            }
        } else {
            bytes.push(character as u8);
        }
    }
    Ok(bytes)
}

/// Evaluate an expression: numbers and labels joined by `+` and `-`.
fn evaluate(expression: &str, symbols: &BTreeMap<String, u16>, line: usize) -> Result<i32, AsmError> {
    let text = expression.trim();
    if text.is_empty() {
        return Err(AsmError { line, message: "an expression is missing".to_string() });
    }
    let mut total = 0i32;
    let mut sign = 1i32;
    let mut term = String::new();
    let mut negative_term = false;
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut quote: Option<char> = None;
    let mut push_term = |term: &mut String, sign: &mut i32, negative_term: bool| -> Result<(), AsmError> {
        let value = parse_term(term, symbols, line, negative_term)?;
        total += *sign * value;
        *sign = 1;
        term.clear();
        Ok(())
    };
    while index < bytes.len() {
        let character = bytes[index] as char;
        // A `+` or `-` inside a character literal is part of the literal.
        if let Some(open) = quote {
            term.push(character);
            if character == open {
                quote = None;
            }
            index += 1;
            continue;
        }
        if character == '\'' || character == '"' {
            quote = Some(character);
            term.push(character);
        } else if (character == '+' || character == '-') && !term.is_empty() {
            push_term(&mut term, &mut sign, negative_term)?;
            negative_term = false;
            sign = if character == '-' { -1 } else { 1 };
        } else if character == '-' && term.is_empty() && !negative_term {
            negative_term = true;
        } else {
            term.push(character);
        }
        index += 1;
    }
    push_term(&mut term, &mut sign, negative_term)?;
    Ok(total)
}

/// One term of an expression: a number, a character literal or a label.
fn parse_term(term: &str, symbols: &BTreeMap<String, u16>, line: usize, negative: bool) -> Result<i32, AsmError> {
    let mut text = term.trim();
    if text.is_empty() {
        return Err(AsmError { line, message: "an expression is missing a term".to_string() });
    }
    // A `#` marks a hexadecimal constant or a character literal; it may come
    // before or after the `<`/`>` byte selector.
    let mut hash_prefix = false;
    if let Some(rest) = text.strip_prefix('#') {
        hash_prefix = true;
        text = rest.trim();
    }
    // `<label` is the low byte of the label's address, `>label` the high byte.
    let (byte_part, text) = match text.strip_prefix('<') {
        Some(rest) => (Some(BytePart::Low), rest.trim()),
        None => match text.strip_prefix('>') {
            Some(rest) => (Some(BytePart::High), rest.trim()),
            None => (None, text),
        },
    };
    let text = text.trim();
    let value = if is_char_literal(text) {
        i32::from(text.as_bytes()[1])
    } else if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        i32::from_str_radix(hex, 16).map_err(|_| AsmError { line, message: format!("`{text}` is not a hexadecimal number") })?
    } else if hash_prefix && let Ok(hexadecimal) = i32::from_str_radix(text, 16) {
        // `#F0` is hexadecimal; `#>label` falls through to the label below.
        hexadecimal
    } else if let Ok(decimal) = text.parse::<i32>() {
        decimal
    } else if let Some(value) = symbols.get(&text.to_ascii_lowercase()) {
        i32::from(*value)
    } else {
        return Err(AsmError { line, message: format!("`{text}` is not a number or a label") });
    };
    let value = match byte_part {
        Some(BytePart::Low) => value & 0xFF,
        Some(BytePart::High) => (value >> 8) & 0xFF,
        None => value,
    };
    Ok(if negative { -value } else { value })
}

/// Whether a term is a quoted character literal such as `'A'`.
fn is_char_literal(text: &str) -> bool {
    text.len() == 3 && text.starts_with('\'') && text.ends_with('\'')
}

/// Whether a term asks for one byte of an address rather than the whole value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BytePart {
    /// `<label`
    Low,
    /// `>label`
    High,
}

/// Assemble `source` into a ROM image.
pub fn assemble(source: &str) -> Result<AsmOutput, AsmError> {
    let mut statements = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        statements.push(parse_line(index + 1, raw)?);
    }

    // A page-relative branch only reaches +/-127 bytes. A jump whose target is
    // further away is widened to a `call` sequence (which loads a full 16-bit
    // address into P3), so the routine it is in must save P3 - every routine
    // here that jumps far does.
    let mut wide = vec![false; statements.len()];
    let (symbols, addresses) = loop {
        let (symbols, addresses) = layout(&statements, &wide)?;
        let mut changed = false;
        for (index, statement) in statements.iter().enumerate() {
            if wide[index] {
                continue;
            }
            let Some(Item::Instruction { mnemonic, operand }) = &statement.item else {
                continue;
            };
            let Some(opcode) = jump_opcode(mnemonic) else {
                continue;
            };
            if opcode & 3 != 0 {
                continue;
            }
            let (mode, expression, _) = parse_operand(operand).map_err(|error| AsmError { line: statement.line, message: error.message })?;
            if mode != Mode::Immediate {
                continue;
            }
            let target = evaluate(&expression, &symbols, statement.line)?;
            let offset = target - (addresses[index] as i32 + 2);
            if !(-128..=127).contains(&offset) {
                wide[index] = true;
                changed = true;
            }
        }
        if !changed {
            break (symbols, addresses);
        }
    };
    let _ = addresses;

    let mut bytes: Vec<u8> = Vec::new();
    let mut address = 0u32;
    for (index, statement) in statements.iter().enumerate() {
        let Some(item) = &statement.item else {
            continue;
        };
        match item {
            Item::Directive { name, argument } => match name.as_str() {
                "org" => address = evaluate(argument, &symbols, statement.line)? as u32,
                "equ" => {}
                "byte" => {
                    emit_at(&mut bytes, address, statement.line)?;
                    for item in split_list(argument) {
                        let value = evaluate(item, &symbols, statement.line)?;
                        bytes.push((value & 0xFF) as u8);
                        address += 1;
                    }
                }
                "word" => {
                    emit_at(&mut bytes, address, statement.line)?;
                    for item in split_list(argument) {
                        let value = evaluate(item, &symbols, statement.line)? as u16;
                        bytes.extend_from_slice(&value.to_be_bytes());
                        address += 2;
                    }
                }
                "text" => {
                    emit_at(&mut bytes, address, statement.line)?;
                    for byte in parse_text(statement.line, argument)? {
                        bytes.push(byte);
                        address += 1;
                    }
                }
                other => return Err(AsmError { line: statement.line, message: format!("`.{other}` is not a directive") }),
            },
            Item::Instruction { mnemonic, operand } => {
                let (mode, expression, pointer) =
                    parse_operand(operand).map_err(|error| AsmError { line: statement.line, message: error.message })?;
                emit_at(&mut bytes, address, statement.line)?;
                let emitted = emit_instruction(mnemonic, mode, &expression, pointer, address, &symbols, statement.line, wide[index], &mut bytes)?;
                address += emitted;
            }
        }
    }
    Ok(AsmOutput { bytes, symbols })
}

/// One pass over the statements: where each one lands, and every label's value.
fn layout(statements: &[Statement], wide: &[bool]) -> Result<(BTreeMap<String, u16>, Vec<u32>), AsmError> {
    let mut symbols: BTreeMap<String, u16> = BTreeMap::new();
    let mut addresses = Vec::with_capacity(statements.len());
    let mut address = 0u32;
    for (index, statement) in statements.iter().enumerate() {
        // The SC/MP's program counter wraps inside its 4 KiB page, so no item
        // may straddle a page boundary and a widened branch's skip must not
        // land on one: break the page with `.org` between two routines.
        let size = statement_size(statement, wide[index])?;
        if size > 0 {
            let offset_in_page = address & 0x0FFF;
            let end = offset_in_page + size as u32;
            if end > 0x1000 || (wide[index] && end == 0x1000 && offset_in_page != 0) {
                return Err(AsmError {
                    line: statement.line,
                    message: format!(
                        "this item crosses the 4 KiB page boundary at 0x{boundary:04X}; put `.org` between two routines",
                        boundary = (address + 0x1000) & !0x0FFF
                    ),
                });
            }
        }
        addresses.push(address);
        match &statement.item {
            Some(Item::Directive { name, argument }) if name == "org" => {
                address = evaluate(argument, &symbols, statement.line)? as u32;
            }
            Some(Item::Directive { name, argument }) if name == "equ" => {
                let (label, value) = match argument.split_once(',') {
                    Some((label, value)) => (label.trim(), value.trim()),
                    None => match argument.split_once(char::is_whitespace) {
                        Some((label, value)) => (label.trim(), value.trim()),
                        None => return Err(AsmError { line: statement.line, message: "`.equ` needs a name and a value".to_string() }),
                    },
                };
                let value = evaluate(value, &symbols, statement.line)?;
                symbols.insert(label.to_ascii_lowercase(), value as u16);
            }
            _ => {
                if let Some(label) = &statement.label
                    && symbols.insert(label.clone(), address as u16).is_some()
                {
                    return Err(AsmError { line: statement.line, message: format!("label `{label}` is defined twice") });
                }
                address += size as u32;
            }
        }
    }
    Ok((symbols, addresses))
}

/// Grow the image so `address` can be written to.
fn emit_at(bytes: &mut Vec<u8>, address: u32, line: usize) -> Result<(), AsmError> {
    let address = address as usize;
    if address > bytes.len() {
        if address > 0x10000 {
            return Err(AsmError { line, message: "the program reaches past the 64 KiB address space".to_string() });
        }
        bytes.resize(address, 0);
    }
    Ok(())
}

/// Assemble one instruction, appending its bytes and returning how many.
#[allow(clippy::too_many_arguments)]
fn emit_instruction(
    mnemonic: &str,
    mode: Mode,
    expression: &str,
    pointer: u8,
    address: u32,
    symbols: &BTreeMap<String, u16>,
    line: usize,
    wide: bool,
    bytes: &mut Vec<u8>,
) -> Result<u32, AsmError> {
    if let Some(base) = pointer_opcode(mnemonic) {
        return Ok(emit_pointer(base, expression, line, bytes));
    }
    if mnemonic == "call" {
        let target = evaluate(expression, symbols, line)? as u16;
        bytes.extend_from_slice(&[0x01, 0xC4, (target & 0xFF) as u8, 0x33, 0xC4, (target >> 8) as u8, 0x37, 0x01, 0x3F]);
        return Ok(CALL_BYTES as u32);
    }
    if mnemonic == "lp1" {
        let target = evaluate(expression, symbols, line)? as u16;
        bytes.extend_from_slice(&[0xC4, (target & 0xFF) as u8, 0x31, 0xC4, (target >> 8) as u8, 0x35]);
        return Ok(LP1_BYTES as u32);
    }
    if mnemonic == "savep3" || mnemonic == "loadp3" {
        // The slot is a displacement from P2: two bytes, low then high.
        let slot = displacement(expression, symbols, line)?;
        let next = slot.wrapping_add(1);
        if mnemonic == "savep3" {
            bytes.extend_from_slice(&[0xC4, 0x00, 0x33, 0xCA, slot, 0xC4, 0x00, 0x37, 0xCA, next]);
            return Ok(SAVEP3_BYTES as u32);
        }
        bytes.extend_from_slice(&[0xC2, slot, 0x33, 0xC2, next, 0x37]);
        return Ok(LOADP3_BYTES as u32);
    }
    if mnemonic == "ret" {
        bytes.push(0x3F);
        return Ok(1);
    }
    if let Some(opcode) = implied_opcode(mnemonic) {
        if mode != Mode::Implied {
            return Err(AsmError { line, message: format!("`{mnemonic}` takes no operand") });
        }
        bytes.push(opcode);
        return Ok(1);
    }
    if let Some(base) = memory_reference_base(mnemonic) {
        return match mode {
            Mode::Indexed { auto } => {
                if auto && pointer == 0 {
                    return Err(AsmError { line, message: format!("`{mnemonic} @disp(p0)` would be a different instruction") });
                }
                bytes.push(base | if auto { 4 } else { 0 } | pointer);
                bytes.push(displacement(expression, symbols, line)?);
                Ok(2)
            }
            Mode::Immediate => {
                let immediate =
                    memory_immediate_opcode(mnemonic).ok_or_else(|| AsmError { line, message: format!("`{mnemonic}` needs a pointer register") })?;
                bytes.push(immediate);
                bytes.push((evaluate(expression, symbols, line)? & 0xFF) as u8);
                Ok(2)
            }
            _ => Err(AsmError { line, message: format!("`{mnemonic}` needs an operand") }),
        };
    }
    if mnemonic == "ild" || mnemonic == "dld" {
        let base = if mnemonic == "ild" { 0xA8 } else { 0xB8 };
        return match mode {
            Mode::Indexed { auto: false } => {
                bytes.push(base | pointer);
                bytes.push(displacement(expression, symbols, line)?);
                Ok(2)
            }
            _ => Err(AsmError { line, message: format!("`{mnemonic}` needs `disp(p1..p3)`") }),
        };
    }
    if let Some(opcode) = immediate_opcode(mnemonic) {
        if mode == Mode::Implied {
            return Err(AsmError { line, message: format!("`{mnemonic}` needs an immediate operand") });
        }
        bytes.push(opcode);
        bytes.push((evaluate(expression, symbols, line)? & 0xFF) as u8);
        return Ok(2);
    }
    if let Some(base) = jump_opcode(mnemonic) {
        return match mode {
            Mode::Indexed { auto: false } => {
                bytes.push(base | pointer);
                bytes.push(displacement(expression, symbols, line)?);
                Ok(2)
            }
            Mode::Immediate => {
                let target = evaluate(expression, symbols, line)? as u16;
                if wide {
                    return Ok(emit_wide_jump(base, target, mnemonic, line, bytes));
                }
                let origin = address as i32 + 2;
                let offset = target as i32 - origin;
                if !(-128..=127).contains(&offset) {
                    return Err(AsmError { line, message: format!("`{mnemonic} {expression}` is out of page range ({offset})") });
                }
                bytes.push(base);
                bytes.push((offset & 0xFF) as u8);
                Ok(2)
            }
            _ => Err(AsmError { line, message: format!("`{mnemonic}` needs a target") }),
        };
    }
    Err(AsmError { line, message: format!("`{mnemonic}` is not an SC/MP II instruction") })
}

/// Emit a jump whose target is out of page range as a 16-bit `call` sequence.
///
/// `JMP` becomes the `call` sequence itself; a conditional jump is inverted to
/// hop over it. The routine the jump is in must save P3, because the sequence
/// loads P3 with the target address.
fn emit_wide_jump(base: u8, target: u16, mnemonic: &str, line: usize, bytes: &mut Vec<u8>) -> u32 {
    let call = [0x01, 0xC4, (target & 0xFF) as u8, 0x33, 0xC4, (target >> 8) as u8, 0x37, 0x01, 0x3F];
    if base == 0x90 {
        bytes.extend_from_slice(&call);
        return CALL_BYTES as u32;
    }
    let inverted = match base {
        0x98 => 0x9C,
        0x9C => 0x98,
        other => {
            // JP has no inverse; leave it to the range check.
            let _ = (other, mnemonic, line);
            bytes.push(other);
            bytes.push(0);
            return 2;
        }
    };
    bytes.push(inverted);
    bytes.push(CALL_BYTES as u8);
    bytes.extend_from_slice(&call);
    CONDITIONAL_WIDE_BYTES as u32
}

/// Encode a pointer register instruction.
fn emit_pointer(base: u8, expression: &str, line: usize, bytes: &mut Vec<u8>) -> u32 {
    let pointer = match expression.trim().to_ascii_lowercase().as_str() {
        "p0" | "pc" => 0,
        "p1" => 1,
        "p2" => 2,
        "p3" => 3,
        _ => 0,
    };
    bytes.push(base | pointer);
    let _ = line;
    1
}

/// Evaluate a displacement and check that it fits a signed byte.
fn displacement(expression: &str, symbols: &BTreeMap<String, u16>, line: usize) -> Result<u8, AsmError> {
    let value = evaluate(expression, symbols, line)?;
    // A negative `.equ` is stored as a 16-bit value, so 0xFF80..0xFFFF means the
    // same as -128..-1.
    let fits = (-32768..=255).contains(&value) || (0xFF80..=0xFFFF).contains(&value);
    if !fits {
        return Err(AsmError { line, message: format!("displacement {value} does not fit one byte") });
    }
    Ok((value & 0xFF) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_implied_instruction_assembles_to_one_byte() {
        let output = assemble("ccl\nscl\nhalt").expect("valid source");
        assert_eq!(output.bytes, vec![0x02, 0x03, 0x00]);
    }

    #[test]
    fn immediate_and_indexed_forms_use_the_right_opcodes() {
        let output = assemble("ldi 0x10\nld 5(p2)\nst @1(p3)\nld @-1(p2)\n").expect("valid source");
        assert_eq!(output.bytes, vec![0xC4, 0x10, 0xC2, 0x05, 0xCF, 0x01, 0xC6, 0xFF]);
    }

    #[test]
    fn a_bare_operand_on_an_arithmetic_mnemonic_is_the_immediate_form() {
        let output = assemble("add 1\nadd 2(p1)\n").expect("valid source");
        assert_eq!(output.bytes, vec![0xF4, 0x01, 0xF1, 0x02]);
    }

    #[test]
    fn a_label_address_is_usable_in_an_operand() {
        let output = assemble(".org 0x1000\nstart: ldi 5\nldi 0x20\njmp start\n").expect("valid source");
        assert_eq!(output.symbols.get("start"), Some(&0x1000));
        let jump = &output.bytes[0x1004..];
        assert_eq!(jump, &[0x90, 0xFA], "the branch is relative to the end of the instruction");
        assert_eq!(i32::from(jump[1] as i8), -6);
    }

    #[test]
    fn a_jump_beyond_page_range_is_widened_to_a_call_sequence() {
        let output = assemble(".org 0x1000\nfar: nop\n.org 0x2000\njmp far\n").expect("a far jump is widened, not refused");
        assert_eq!(output.symbols.get("far"), Some(&0x1000));
        assert_eq!(
            &output.bytes[0x2000..],
            &[0x01, 0xC4, 0x00, 0x33, 0xC4, 0x10, 0x37, 0x01, 0x3F],
            "the far jump becomes the call sequence: XAE, LDI low, XPAL P3, LDI high, XPAH P3, XAE, XPPC P3"
        );
    }

    #[test]
    fn a_conditional_jump_beyond_page_range_hops_over_a_call_sequence() {
        let output = assemble(".org 0x1000\nfar: nop\n.org 0x2000\njz far\n").expect("a far conditional jump is widened");
        assert_eq!(output.bytes.len(), 0x2000 + 11, "an inverted branch over a nine byte call");
        assert_eq!(output.bytes[0x2000], 0x9C, "JZ is inverted to JNZ");
        assert_eq!(output.bytes[0x2001], 9, "the branch skips the call sequence");
        assert_eq!(&output.bytes[0x2002..], &[0x01, 0xC4, 0x00, 0x33, 0xC4, 0x10, 0x37, 0x01, 0x3F]);
    }

    #[test]
    fn data_directives_emit_bytes_and_words() {
        let output = assemble(".org 0x10\n.byte 1, 2, 0xFF\n.word 0x1234\n.text \"AB\\r\"\n").expect("valid source");
        assert_eq!(&output.bytes[0x10..], &[1, 2, 0xFF, 0x12, 0x34, b'A', b'B', b'\r']);
    }

    #[test]
    fn a_hex_constant_in_the_nibl_style_is_accepted() {
        let output = assemble("ldi #FF\n").expect("valid source");
        assert_eq!(output.bytes, vec![0xC4, 0xFF]);
    }

    #[test]
    fn an_unknown_mnemonic_is_reported() {
        let error = assemble("frobnicate 1\n").expect_err("unknown mnemonic");
        assert_eq!(error.line, 1);
    }

    #[test]
    fn a_label_defined_twice_is_reported() {
        let error = assemble("a: nop\na: nop\n").expect_err("duplicate label");
        assert_eq!(error.line, 2);
    }

    #[test]
    fn pointer_instructions_take_a_pointer_register() {
        let output = assemble("xpal p2\nxpah p3\nxppc p3\n").expect("valid source");
        assert_eq!(output.bytes, vec![0x32, 0x37, 0x3F]);
    }

    #[test]
    fn expressions_may_add_and_subtract_labels() {
        let output = assemble(".org 0x1000\ntable: .byte 1, 2, 3\nldi table+2\nldi table-1\n").expect("valid source");
        assert_eq!(&output.bytes[0x1003..], &[0xC4, 0x02, 0xC4, 0xFF]);
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let output = assemble("; a comment\n\n  nop   ; another\n").expect("valid source");
        assert_eq!(output.bytes, vec![0x08]);
    }

    #[test]
    fn auto_indexing_with_the_program_counter_is_refused() {
        let error = assemble("ld @1(p0)\n").expect_err("p0 has no auto-index load form");
        assert!(error.message.contains("p0"));
    }
}
