//! The virtual VDU: a character terminal with the geometry of the Elektor
//! "Elekterminal" that period NIBL users ran their machines on.
//!
//! The terminal is fed by the machine's output devices (the bit-banged serial
//! line that the NIBL ROM drives, and the memory-mapped VDU port the built-in
//! BASIC ROM uses) and delivers keyboard input back to them.

/// Columns of the default screen geometry (Elekterminal: 16 lines x 64 chars).
pub const DEFAULT_COLS: usize = 64;
/// Rows of the default screen geometry.
pub const DEFAULT_ROWS: usize = 16;

const BELL: u8 = 0x07;
const BACKSPACE: u8 = 0x08;
const TAB: u8 = 0x09;
const LINE_FEED: u8 = 0x0A;
const FORM_FEED: u8 = 0x0C;
const CARRIAGE_RETURN: u8 = 0x0D;
const ESCAPE: u8 = 0x1B;
const TAB_WIDTH: usize = 8;

/// A character cell of the screen. `0x20` is a blank; the app maps the byte to
/// a glyph. Bit 7 is cleared on write, matching the 7-bit displays of the era.
pub type Cell = u8;

/// The screen state the UI paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
    cursor_x: usize,
    cursor_y: usize,
    cursor_visible: bool,
    revision: u64,
}

impl Screen {
    /// A blank screen of `cols` x `rows`.
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Self { cols, rows, cells: vec![b' '; cols * rows], cursor_x: 0, cursor_y: 0, cursor_visible: true, revision: 0 }
    }

    /// The default 64 x 16 Elekterminal geometry.
    pub fn standard() -> Self {
        Self::new(DEFAULT_COLS, DEFAULT_ROWS)
    }

    /// Screen width in characters.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Screen height in characters.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Cursor column (0-based).
    pub fn cursor_x(&self) -> usize {
        self.cursor_x
    }

    /// Cursor row (0-based).
    pub fn cursor_y(&self) -> usize {
        self.cursor_y
    }

    /// Whether the cursor is currently shown.
    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// A counter that changes whenever the picture changes, so a UI can avoid
    /// repainting an idle screen.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The character at `(x, y)`, or a blank outside the screen.
    pub fn cell(&self, x: usize, y: usize) -> Cell {
        if x >= self.cols || y >= self.rows {
            return b' ';
        }
        self.cells[y * self.cols + x]
    }

    /// The screen as rows of text, trailing blanks kept.
    pub fn text(&self) -> Vec<String> {
        (0..self.rows).map(|y| (0..self.cols).map(|x| self.cell(x, y) as char).collect()).collect()
    }

    /// Blank the screen and home the cursor.
    pub fn clear(&mut self) {
        self.cells.fill(b' ');
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.revision = self.revision.wrapping_add(1);
    }

    /// Move the cursor to `(x, y)`, clamped to the screen.
    pub fn set_cursor(&mut self, x: usize, y: usize) {
        self.cursor_x = x.min(self.cols - 1);
        self.cursor_y = y.min(self.rows - 1);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Show or hide the cursor.
    pub fn set_cursor_visible(&mut self, visible: bool) {
        if self.cursor_visible != visible {
            self.cursor_visible = visible;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Feed one byte from the machine to the terminal.
    ///
    /// Printable bytes are stored in the current cell and advance the cursor;
    /// the control codes of the period terminal (CR, LF, BS, TAB, FF, BEL) are
    /// interpreted. Any other control code is shown as `?`-free blank-free
    /// placeholder text is deliberately avoided: unknown controls are ignored.
    pub fn put_byte(&mut self, byte: u8) {
        match byte {
            BELL => {}
            BACKSPACE => {
                self.cursor_x = self.cursor_x.saturating_sub(1);
                self.revision = self.revision.wrapping_add(1);
            }
            TAB => {
                let next = ((self.cursor_x / TAB_WIDTH) + 1) * TAB_WIDTH;
                self.cursor_x = next.min(self.cols - 1);
                self.revision = self.revision.wrapping_add(1);
            }
            LINE_FEED => self.newline(),
            FORM_FEED => self.clear(),
            CARRIAGE_RETURN => {
                self.cursor_x = 0;
                self.revision = self.revision.wrapping_add(1);
            }
            ESCAPE => {}
            byte if byte < 0x20 => {}
            byte => {
                self.cells[self.cursor_y * self.cols + self.cursor_x] = byte & 0x7F;
                self.advance();
            }
        }
    }

    /// Feed a whole string, as the built-in ROM's `PRINT` does.
    ///
    /// A carriage return moves the cursor to column zero; the following line
    /// feed (when the string has one) moves it down a row.
    pub fn put_str(&mut self, text: &str) {
        for byte in text.bytes() {
            self.put_byte(byte);
        }
    }

    fn advance(&mut self) {
        self.cursor_x += 1;
        if self.cursor_x >= self.cols {
            self.newline();
        } else {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn newline(&mut self) {
        self.cursor_x = 0;
        if self.cursor_y + 1 < self.rows {
            self.cursor_y += 1;
        } else {
            self.scroll();
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn scroll(&mut self) {
        let row = self.cols;
        self.cells.copy_within(row.., 0);
        let last = self.cells.len() - row;
        self.cells[last..].fill(b' ');
    }
}

/// A first-in first-out queue of bytes waiting to be read by the machine.
#[derive(Debug, Default)]
pub struct KeyboardBuffer {
    bytes: std::collections::VecDeque<u8>,
    limit: usize,
}

impl KeyboardBuffer {
    /// A buffer that holds at most `limit` unread bytes.
    pub fn with_limit(limit: usize) -> Self {
        Self { bytes: std::collections::VecDeque::new(), limit: limit.max(1) }
    }

    /// Queue a byte from the UI. Returns `false` when the buffer is full, so a
    /// paste of a long file cannot grow without bound.
    pub fn push(&mut self, byte: u8) -> bool {
        if self.bytes.len() >= self.limit {
            return false;
        }
        self.bytes.push_back(byte);
        true
    }

    /// Queue a string, stopping at `limit`.
    pub fn extend(&mut self, bytes: impl IntoIterator<Item = u8>) {
        for byte in bytes {
            if !self.push(byte) {
                break;
            }
        }
    }

    /// Take the next byte, if one is waiting.
    pub fn pop(&mut self) -> Option<u8> {
        self.bytes.pop_front()
    }

    /// Look at the next byte without consuming it.
    pub fn peek(&self) -> Option<u8> {
        self.bytes.front().copied()
    }

    /// Whether a byte is waiting.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Drop everything waiting.
    pub fn clear(&mut self) {
        self.bytes.clear();
    }

    /// Number of bytes waiting.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printing_advances_and_wraps() {
        let mut screen = Screen::new(4, 2);
        screen.put_byte(b'A');
        screen.put_byte(b'B');
        assert_eq!(screen.cell(0, 0), b'A');
        assert_eq!(screen.cursor_x(), 2);
        screen.put_byte(b'C');
        screen.put_byte(b'D');
        assert_eq!(screen.cursor_y(), 1, "reaching the last column wraps to the next line");
        assert_eq!(screen.cursor_x(), 0);
    }

    #[test]
    fn newline_at_the_bottom_scrolls_the_picture_up() {
        let mut screen = Screen::new(4, 2);
        screen.put_str("aa\r\nbb\r\ncc");
        assert_eq!(screen.text(), vec!["bb  ".to_string(), "cc  ".to_string()], "the top line scrolled away");
        assert_eq!(screen.cell(0, 0), b'b');
    }

    #[test]
    fn carriage_return_alone_returns_to_column_zero() {
        let mut screen = Screen::new(8, 1);
        screen.put_str("abc\rX");
        assert_eq!(screen.cell(0, 0), b'X');
        assert_eq!(screen.cursor_x(), 1);
    }

    #[test]
    fn backspace_moves_the_cursor_back_without_erasing() {
        let mut screen = Screen::new(8, 1);
        screen.put_str("ab");
        screen.put_byte(BACKSPACE);
        assert_eq!(screen.cursor_x(), 1);
        assert_eq!(screen.cell(1, 0), b'b');
    }

    #[test]
    fn clearing_blanks_the_screen_and_homes_the_cursor() {
        let mut screen = Screen::new(4, 2);
        screen.put_str("text");
        screen.clear();
        assert!(screen.text().iter().all(|row| row.trim().is_empty()));
        assert_eq!((screen.cursor_x(), screen.cursor_y()), (0, 0));
    }

    #[test]
    fn the_revision_changes_when_the_picture_changes() {
        let mut screen = Screen::standard();
        let before = screen.revision();
        screen.put_byte(b'x');
        assert_ne!(screen.revision(), before);
    }

    #[test]
    fn the_keyboard_buffer_is_bounded_and_ordered() {
        let mut keyboard = KeyboardBuffer::with_limit(2);
        assert!(keyboard.push(b'a'));
        assert!(keyboard.push(b'b'));
        assert!(!keyboard.push(b'c'), "a full buffer refuses more input");
        assert_eq!(keyboard.pop(), Some(b'a'));
        assert_eq!(keyboard.peek(), Some(b'b'));
        assert_eq!(keyboard.len(), 1);
    }
}
