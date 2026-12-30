//! The program store: a byte-stream device the emulated CPU uses to save and
//! load BASIC programs on the host's disk.
//!
//! Period NIBL machines kept programs on paper tape (a `LIST` captured with the
//! punch running) or on cassette; this device keeps that model — an ASCII byte
//! stream — but the host writes it to a file. The core owns no filesystem: the
//! application fills [`TapeDevice::offer_load`] with the file's bytes and picks
//! up [`TapeDevice::take_saved`] when the machine has finished saving.

/// Register written by the CPU to tell the device what to do next.
pub const CMD_NONE: u8 = 0;
/// Start a save: the device clears its buffer and collects the bytes that follow.
pub const CMD_SAVE: u8 = 1;
/// Start a load: the device starts serving the bytes the host offered.
pub const CMD_LOAD: u8 = 2;
/// Finish the current operation (a save is handed to the host, a load is closed).
pub const CMD_END: u8 = 3;

/// Status bit: the device is ready for the next byte.
pub const STATUS_READY: u8 = 0x01;
/// Status bit: a load has reached the end of the offered bytes.
pub const STATUS_EOF: u8 = 0x02;
/// Status bit: the host could not supply the requested file.
pub const STATUS_ERROR: u8 = 0x04;

/// What the device is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeState {
    /// Nothing in progress.
    Idle,
    /// Collecting bytes from the CPU for a save.
    Saving,
    /// Serving bytes to the CPU for a load.
    Loading,
    /// The last operation failed (`error` says why).
    Failed,
}

/// The program byte stream attached to the machine's I/O page.
#[derive(Debug)]
pub struct TapeDevice {
    state: TapeState,
    load_bytes: Vec<u8>,
    load_position: usize,
    save_bytes: Vec<u8>,
    saved: Option<Vec<u8>>,
    error: Option<String>,
}

impl Default for TapeDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl TapeDevice {
    /// A device with nothing in progress.
    pub fn new() -> Self {
        Self { state: TapeState::Idle, load_bytes: Vec::new(), load_position: 0, save_bytes: Vec::new(), saved: None, error: None }
    }

    /// What the device is doing.
    pub fn state(&self) -> TapeState {
        self.state
    }

    /// The last failure, if the device is in [`TapeState::Failed`].
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Hand the machine the bytes of a program file to load.
    ///
    /// The host calls this before the emulated program issues a load, or while
    /// a load is pending; a running load restarts from the first byte.
    pub fn offer_load(&mut self, bytes: impl Into<Vec<u8>>) {
        self.load_bytes = bytes.into();
        self.load_position = 0;
    }

    /// Take the bytes of a finished save, if there are any.
    pub fn take_saved(&mut self) -> Option<Vec<u8>> {
        self.saved.take()
    }

    /// Mark the device as failed, e.g. when the host could not open the file.
    pub fn fail(&mut self, reason: impl Into<String>) {
        self.error = Some(reason.into());
        self.state = TapeState::Failed;
    }

    /// A byte written to the command register.
    pub fn write_command(&mut self, command: u8) {
        match command {
            CMD_SAVE => {
                self.save_bytes.clear();
                self.error = None;
                self.state = TapeState::Saving;
            }
            CMD_LOAD => {
                self.load_position = 0;
                self.error = None;
                self.state = TapeState::Loading;
            }
            CMD_END => {
                if self.state == TapeState::Saving {
                    self.saved = Some(std::mem::take(&mut self.save_bytes));
                }
                self.state = TapeState::Idle;
            }
            _ => {}
        }
    }

    /// A byte written to the data register.
    pub fn write_data(&mut self, byte: u8) {
        if self.state == TapeState::Saving {
            self.save_bytes.push(byte);
        }
    }

    /// A byte read from the data register: the next byte of the offered file,
    /// or `0x1A` (the period end-of-file mark) when there is none.
    pub fn read_data(&mut self) -> u8 {
        if self.state != TapeState::Loading {
            return 0x1A;
        }
        match self.load_bytes.get(self.load_position) {
            Some(byte) => {
                self.load_position += 1;
                *byte
            }
            None => 0x1A,
        }
    }

    /// The status register.
    pub fn status(&self) -> u8 {
        let mut status = 0;
        if self.state != TapeState::Failed {
            status |= STATUS_READY;
        }
        if self.state == TapeState::Loading && self.load_position >= self.load_bytes.len() {
            status |= STATUS_EOF;
        }
        if self.state == TapeState::Failed {
            status |= STATUS_ERROR;
        }
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_collects_bytes_until_it_ends_and_then_hands_them_over() {
        let mut tape = TapeDevice::new();
        tape.write_command(CMD_SAVE);
        assert_eq!(tape.state(), TapeState::Saving);
        tape.write_data(b'A');
        tape.write_data(b'B');
        assert_eq!(tape.take_saved(), None, "nothing is handed over before the save ends");
        tape.write_command(CMD_END);
        assert_eq!(tape.take_saved().as_deref(), Some(&b"AB"[..]));
        assert_eq!(tape.take_saved(), None, "a save is handed over once");
    }

    #[test]
    fn a_load_serves_the_offered_bytes_and_then_reports_the_end() {
        let mut tape = TapeDevice::new();
        tape.offer_load(b"10 PRINT".to_vec());
        tape.write_command(CMD_LOAD);
        assert_eq!(tape.read_data(), b'1');
        assert_eq!(tape.read_data(), b'0');
        assert_eq!(tape.status() & STATUS_EOF, 0);
        for _ in 2..8 {
            tape.read_data();
        }
        assert_ne!(tape.status() & STATUS_EOF, 0, "the end is reported once every byte was served");
        assert_eq!(tape.read_data(), 0x1A);
    }

    #[test]
    fn bytes_written_while_not_saving_are_dropped() {
        let mut tape = TapeDevice::new();
        tape.write_data(b'X');
        tape.write_command(CMD_END);
        assert_eq!(tape.take_saved(), None);
    }

    #[test]
    fn a_failed_device_reports_the_error_bit_and_no_ready_bit() {
        let mut tape = TapeDevice::new();
        tape.fail("no such file");
        assert_eq!(tape.status() & STATUS_ERROR, STATUS_ERROR);
        assert_eq!(tape.status() & STATUS_READY, 0);
        assert_eq!(tape.error(), Some("no such file"));
    }
}
