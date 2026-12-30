//! The asynchronous serial line that joins the processor's pins to the VDU.
//!
//! Period NIBL software has no UART: it bit-bangs a 10-bit asynchronous frame
//! (one start bit, eight data bits least-significant first, one stop bit) on
//! the SC/MP's Flag 0 output and reads it back on Sense B. This module models
//! the far end of that wire at bit level, timed by the processor's microcycle
//! counter so a delay loop in the ROM sets the baud rate.

use std::collections::VecDeque;

/// Microcycles per bit at 110 baud with a 1 MHz microcycle clock (the shipping
/// NIBL rate). Callers may change it with [`SerialLine::set_bit_cycles`].
pub const DEFAULT_BIT_CYCLES: u32 = 9_090;
/// Bytes held for the CPU to read before new keyboard input is dropped.
const RX_QUEUE_LIMIT: usize = 256;

/// A receive frame being clocked out to the processor: one start bit, eight
/// data bits and a stop bit, one bit period each.
#[derive(Debug, Clone, Copy)]
struct Frame {
    byte: u8,
    start: u64,
}

/// The state of the transmit frame decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transmit {
    /// Waiting for a start bit.
    Idle,
    /// Collecting the eight data bits of a frame.
    Data { bits: u8, count: u8 },
}

/// The far end of the bit-banged serial wire.
#[derive(Debug)]
pub struct SerialLine {
    bit_cycles: u32,
    transmit: Transmit,
    last_flag_write: Option<(u64, bool)>,
    received: VecDeque<u8>,
    sending: Option<Frame>,
    pending: VecDeque<u8>,
    sio_output_bits: u8,
    sio_output_count: u8,
    sio_input: VecDeque<u8>,
}

impl Default for SerialLine {
    fn default() -> Self {
        Self::new()
    }
}

impl SerialLine {
    /// A silent line with no bytes waiting in either direction.
    pub fn new() -> Self {
        Self {
            bit_cycles: DEFAULT_BIT_CYCLES,
            transmit: Transmit::Idle,
            last_flag_write: None,
            received: VecDeque::new(),
            sending: None,
            pending: VecDeque::new(),
            sio_output_bits: 0,
            sio_output_count: 0,
            sio_input: VecDeque::new(),
        }
    }

    /// Set the length of one bit in microcycles, which is what a ROM's delay
    /// loop has to match for its 110 baud frames to be decoded.
    pub fn set_bit_cycles(&mut self, bit_cycles: u32) {
        self.bit_cycles = bit_cycles.max(1);
    }

    /// The length of one bit in microcycles.
    pub fn bit_cycles(&self) -> u32 {
        self.bit_cycles
    }

    /// The Flag 0 pin changed level at `cycle`; the pin holds that level until
    /// the next write, so a write that stands for at least half a bit period is
    /// one bit of a frame.
    pub fn write_flag_zero(&mut self, cycle: u64, level: bool) {
        if let Some((previous_cycle, previous_level)) = self.last_flag_write
            && cycle.saturating_sub(previous_cycle) >= u64::from(self.bit_cycles / 2)
        {
            self.transmit_bit(previous_level);
        }
        self.last_flag_write = Some((cycle, level));
    }

    /// Feed one bit into the frame decoder.
    fn transmit_bit(&mut self, level: bool) {
        match self.transmit {
            Transmit::Idle => {
                if !level {
                    self.transmit = Transmit::Data { bits: 0, count: 0 };
                }
            }
            Transmit::Data { bits, count } => {
                if count < 8 {
                    let bits = bits | (u8::from(level) << count);
                    self.transmit = Transmit::Data { bits, count: count + 1 };
                } else {
                    self.received.push_back(bits);
                    self.transmit = if level { Transmit::Idle } else { Transmit::Data { bits: 0, count: 0 } };
                }
            }
        }
    }

    /// Take the next byte the processor sent to the VDU.
    pub fn take_received(&mut self) -> Option<u8> {
        self.received.pop_front()
    }

    /// Queue a byte from the keyboard for the processor to read on Sense B.
    pub fn queue_input(&mut self, byte: u8) {
        if self.pending.len() < RX_QUEUE_LIMIT {
            self.pending.push_back(byte);
        }
    }

    /// Check whether the last flag write has stood for a whole bit period, and
    /// if so count it as a bit of the frame being received. The host calls this
    /// as the processor's cycles advance, so the last stop bit of a burst is not
    /// left waiting for a write that never comes.
    pub fn poll(&mut self, cycle: u64) {
        if let Some((written_at, level)) = self.last_flag_write
            && cycle.saturating_sub(written_at) >= u64::from(self.bit_cycles)
        {
            self.transmit_bit(level);
            self.last_flag_write = None;
        }
    }

    /// The level on Sense B at `cycle`: true is the idle (mark) level.
    pub fn sense_b(&mut self, cycle: u64) -> bool {
        let bit_cycles = u64::from(self.bit_cycles);
        loop {
            let frame = match self.sending {
                Some(frame) => frame,
                None => match self.pending.pop_front() {
                    Some(byte) => {
                        let frame = Frame { byte, start: cycle };
                        self.sending = Some(frame);
                        frame
                    }
                    None => return true,
                },
            };
            let index = cycle.saturating_sub(frame.start) / bit_cycles;
            if index >= 10 {
                // The frame is over; the next byte follows with no gap.
                let next_start = frame.start + 10 * bit_cycles;
                self.sending = None;
                match self.pending.pop_front() {
                    Some(byte) => {
                        self.sending = Some(Frame { byte, start: next_start });
                        continue;
                    }
                    None => return true,
                }
            }
            return match index {
                0 => false,
                1..=8 => (frame.byte >> (index - 1)) & 1 == 1,
                _ => true,
            };
        }
    }

    /// Shift one bit out through the `SOUT` pin; every eight bits form a byte
    /// for the VDU.
    pub fn sio_out(&mut self, bit: u8) {
        self.sio_output_bits |= (bit & 1) << self.sio_output_count;
        self.sio_output_count += 1;
        if self.sio_output_count == 8 {
            self.received.push_back(self.sio_output_bits);
            self.sio_output_bits = 0;
            self.sio_output_count = 0;
        }
    }

    /// The bit currently on the `SIN` pin.
    pub fn sio_in(&mut self) -> u8 {
        if self.sio_input.is_empty() {
            if let Some(byte) = self.pending.pop_front() {
                self.sio_input = (0..8).map(|bit| (byte >> bit) & 1).collect();
            } else {
                return 1;
            }
        }
        self.sio_input.pop_front().unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Send a byte the way a bit-banging ROM does: one flag write per bit,
    /// spaced by a whole bit period, including the start and stop bits.
    fn send_byte(line: &mut SerialLine, byte: u8, cycle: &mut u64) {
        let period = u64::from(line.bit_cycles());
        for level in std::iter::once(false).chain((0..8).map(|bit| (byte >> bit) & 1 == 1)).chain(std::iter::once(true)) {
            line.write_flag_zero(*cycle, level);
            *cycle += period;
        }
    }

    #[test]
    fn a_bit_banged_frame_arrives_as_a_byte() {
        let mut line = SerialLine::new();
        let mut cycle = 0;
        send_byte(&mut line, b'A', &mut cycle);
        send_byte(&mut line, b'\r', &mut cycle);
        line.poll(cycle);
        assert_eq!(line.take_received(), Some(b'A'));
        assert_eq!(line.take_received(), Some(b'\r'));
        assert_eq!(line.take_received(), None);
    }

    #[test]
    fn a_frame_is_complete_as_soon_as_its_stop_bit_has_stood_for_a_bit_period() {
        let mut line = SerialLine::new();
        let mut cycle = 0;
        send_byte(&mut line, b'A', &mut cycle);
        line.poll(cycle);
        assert_eq!(line.take_received(), Some(b'A'), "the stop bit is counted even with no further write");
    }

    #[test]
    fn flag_writes_closer_than_half_a_bit_are_not_bits_of_their_own() {
        let mut line = SerialLine::new();
        let mut cycle = 0;
        let period = u64::from(line.bit_cycles());
        line.write_flag_zero(cycle, false);
        cycle += period / 8;
        line.write_flag_zero(cycle, false);
        cycle += period;
        line.write_flag_zero(cycle, true);
        assert_eq!(line.take_received(), None, "the whole frame has not arrived yet");
        cycle += period;
        line.write_flag_zero(cycle, false);
        assert_eq!(line.take_received(), None, "one stray bit is not a byte");
    }

    #[test]
    fn the_idle_line_reads_high() {
        let mut line = SerialLine::new();
        assert!(line.sense_b(0), "an idle Sense B is the mark level");
    }

    #[test]
    fn a_queued_byte_is_clocked_out_one_bit_per_period() {
        let mut line = SerialLine::new();
        line.set_bit_cycles(100);
        line.queue_input(b'A');
        assert!(!line.sense_b(0), "the first bit period is the low start bit");
        for bit in 1..=8u64 {
            let cycle = bit * 100 + 50;
            assert_eq!(line.sense_b(cycle), (b'A' >> (bit - 1)) & 1 == 1, "data bit {} at cycle {cycle}", bit - 1);
        }
        assert!(line.sense_b(950), "the stop bit is high");
        assert!(line.sense_b(1050), "and the line stays high once the frame is over");
    }

    #[test]
    fn bytes_queue_up_for_the_processor_in_order() {
        let mut line = SerialLine::new();
        line.set_bit_cycles(10);
        line.queue_input(b'1');
        line.queue_input(b'2');
        let read_byte = |line: &mut SerialLine, cycle: &mut u64| -> u8 {
            while line.sense_b(*cycle) {
                *cycle += 10;
            }
            let start = *cycle;
            let mut value = 0u8;
            for bit in 1..=8u64 {
                if line.sense_b(start + bit * 10 + 5) {
                    value |= 1 << (bit - 1);
                }
            }
            *cycle = start + 100;
            value
        };
        let mut cycle = 0;
        assert_eq!(read_byte(&mut line, &mut cycle), b'1');
        assert_eq!(read_byte(&mut line, &mut cycle), b'2');
    }

    #[test]
    fn sio_shifts_eight_bits_into_a_byte() {
        let mut line = SerialLine::new();
        for bit in 0..8 {
            line.sio_out((b'Z' >> bit) & 1);
        }
        assert_eq!(line.take_received(), Some(b'Z'));
    }
}
