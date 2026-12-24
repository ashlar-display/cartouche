//! Reading an extended metadata set from its packets, one at a time.

use super::emp_set::{
    BODY_LEN, DATA_SET_LENGTH, FIRST_DATA, ORGANIZATION_ID_RESERVED, PB0_RESERVED,
};
use super::{BODY_START, EmpPacket, EmpSet, EmpSetHeader};
use crate::decoded::Decoded;
use crate::error::EmpAssemblyError;
use crate::warn::EmpWarning;

/// What to do with a set that has a packet out of order or missing.
///
/// One receiver rejects such a set: Realtek's, TCLOpenSource/rt2851a@f6d78b4eb18c
/// drivers/rtk_kdriver/tvscalercontrol/hdmirx/hdmi_emp.c:702-745. Another does not look:
/// Amlogic's, CoreELEC/common_drivers@44c281f03228
/// drivers/media/vin/tvin/hdmirx/hdmi_rx_pktinfo.c:2007-2032.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum BrokenSets {
    /// An error: data with a gap reads as other data.
    #[default]
    Reject,
    /// The data as it arrived, with a warning.
    Accept,
}

/// How an [`EmpAssembler`] reads what receivers disagree on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EmpAssemblerOptions {
    /// A set with a packet out of order or missing.
    pub broken_sets: BrokenSets,
}

#[derive(Debug, Clone, Copy)]
struct Open {
    header: EmpSetHeader,
    /// The length the first packet gave.
    length: u16,
    /// Data bytes in the buffer.
    received: u16,
    /// The sequence index the next packet should have.
    next: u16,
}

#[derive(Debug, Clone, Copy)]
enum State {
    /// Waiting for a first packet.
    Idle,
    Open(Open),
    /// The rest of a set already reported, up to its last packet.
    Skipping,
}

/// Puts extended metadata sets together, into a buffer the caller lends.
///
/// A set runs from the packet marked first to the one marked last. The assembler follows
/// one set at a time: a first packet drops a set still open, with a warning. Interleaved
/// sets need one assembler each, fed by a caller that has sorted the packets. Call
/// [`finish`](Self::finish) when there are no more packets.
///
/// ```rust
/// use cartouche::data_island::{EmpAssembler, EmpAssemblerOptions, EmpSet, EmpSetHeader};
/// use cartouche::encode::IntoPackets;
/// use cartouche::{data_island::DataIslandPacket, decode_packet};
///
/// let sent = EmpSet { header: EmpSetHeader::default(), data: &[7; 40] };
/// let mut buffer = [0; 64];
/// let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
/// let mut read = 0;
/// for packet in sent.into_packets().unwrap().value {
///     let DataIslandPacket::ExtendedMetadata(packet) = decode_packet(&packet).unwrap().value
///     else {
///         unreachable!()
///     };
///     if let Some(set) = assembler.push(&packet).unwrap() {
///         assert_eq!(set.value, sent);
///         read += 1;
///     }
/// }
/// assert_eq!(read, 1);
/// ```
#[derive(Debug)]
pub struct EmpAssembler<'b> {
    buffer: &'b mut [u8],
    options: EmpAssemblerOptions,
    state: State,
    /// The open set's warnings so far.
    warnings: Decoded<(), EmpWarning>,
}

impl<'b> EmpAssembler<'b> {
    /// An assembler that collects a set's data in `buffer`. A set longer than it is refused.
    pub fn new(buffer: &'b mut [u8], options: EmpAssemblerOptions) -> Self {
        Self {
            buffer,
            options,
            state: State::Idle,
            warnings: Decoded::new(()),
        }
    }

    /// Take the next packet, returning the set it completes.
    ///
    /// After an error, the rest of that set's packets are passed over without another.
    ///
    /// # Errors
    ///
    /// [`EmpAssemblyError::NoFirstPacket`] for a set whose first packet was not seen, and
    /// [`EmpAssemblyError::BufferTooSmall`] as soon as the first packet gives a length over
    /// the buffer's. With [`BrokenSets::Reject`], also
    /// [`EmpAssemblyError::OutOfOrder`] and [`EmpAssemblyError::Incomplete`].
    pub fn push(
        &mut self,
        packet: &EmpPacket,
    ) -> Result<Option<Decoded<EmpSet<'_>, EmpWarning>>, EmpAssemblyError> {
        let (mut open, data) = if packet.first {
            (self.start(packet)?, &packet.body[FIRST_DATA..])
        } else {
            match self.state {
                State::Open(open) => (open, &packet.body[..]),
                State::Idle => {
                    self.skip(packet);
                    return Err(EmpAssemblyError::NoFirstPacket {
                        sequence_index: packet.sequence_index,
                    });
                }
                State::Skipping => {
                    self.skip(packet);
                    return Ok(None);
                }
            }
        };

        if u16::from(packet.sequence_index) != open.next {
            let (expected, found) = (open.next, packet.sequence_index);
            if self.options.broken_sets == BrokenSets::Reject {
                self.skip(packet);
                return Err(EmpAssemblyError::OutOfOrder { expected, found });
            }
            self.warnings
                .push_warning(EmpWarning::OutOfOrder { expected, found });
        }
        open.next = u16::from(packet.sequence_index) + 1;
        self.append(&mut open, data);

        if !packet.last {
            self.state = State::Open(open);
            return Ok(None);
        }
        self.state = State::Idle;
        if open.received < open.length {
            let (length, received) = (open.length, open.received);
            if self.options.broken_sets == BrokenSets::Reject {
                return Err(EmpAssemblyError::Incomplete { length, received });
            }
            self.warnings
                .push_warning(EmpWarning::Incomplete { length, received });
        }
        Ok(Some(self.complete(open)))
    }

    /// Say that there are no more packets. A set still open has lost its last packet.
    ///
    /// # Errors
    ///
    /// [`EmpAssemblyError::Unfinished`] for an open set, with [`BrokenSets::Reject`].
    pub fn finish(&mut self) -> Result<Option<Decoded<EmpSet<'_>, EmpWarning>>, EmpAssemblyError> {
        let State::Open(open) = core::mem::replace(&mut self.state, State::Idle) else {
            return Ok(None);
        };
        let (length, received) = (open.length, open.received);
        if self.options.broken_sets == BrokenSets::Reject {
            return Err(EmpAssemblyError::Unfinished { length, received });
        }
        self.warnings
            .push_warning(EmpWarning::Unfinished { length, received });
        Ok(Some(self.complete(open)))
    }

    /// Read a first packet's header.
    fn start(&mut self, packet: &EmpPacket) -> Result<Open, EmpAssemblyError> {
        let dropped = match self.state {
            State::Open(open) => Some(open.received),
            State::Idle | State::Skipping => None,
        };
        self.warnings = Decoded::new(());
        if let Some(received) = dropped {
            self.warnings
                .push_warning(EmpWarning::DroppedSet { received });
        }

        let mut bytes = [0u8; FIRST_DATA];
        bytes.copy_from_slice(&packet.body[..FIRST_DATA]);
        let length = u16::from_be_bytes([
            bytes[DATA_SET_LENGTH.start],
            bytes[DATA_SET_LENGTH.start + 1],
        ]);
        if usize::from(length) > self.buffer.len() {
            self.skip(packet);
            return Err(EmpAssemblyError::BufferTooSmall {
                needed: usize::from(length),
            });
        }
        for (index, mask) in [PB0_RESERVED, ORGANIZATION_ID_RESERVED] {
            let bits = bytes[index] & mask;
            if bits != 0 {
                self.warnings.push_warning(EmpWarning::ReservedBitsSet {
                    byte: (BODY_START + index) as u8,
                    bits,
                });
            }
        }
        Ok(Open {
            header: EmpSetHeader::from_bytes(bytes),
            length,
            received: 0,
            next: 0,
        })
    }

    /// Add one body's data bytes to the open set.
    fn append(&mut self, open: &mut Open, data: &[u8]) {
        debug_assert!(data.len() <= BODY_LEN);
        let at = usize::from(open.received);
        let count = data.len().min(usize::from(open.length) - at);
        self.buffer[at..at + count].copy_from_slice(&data[..count]);
        // At most a body's length, and `received` stays within `length`.
        open.received += count as u16;
        if data[count..].iter().any(|&byte| byte != 0) {
            self.warnings.push_warning(EmpWarning::DataAfterLength);
        }
    }

    /// Drop the set `packet` belongs to.
    fn skip(&mut self, packet: &EmpPacket) {
        self.state = if packet.last {
            State::Idle
        } else {
            State::Skipping
        };
    }

    fn complete(&mut self, open: Open) -> Decoded<EmpSet<'_>, EmpWarning> {
        let warnings = core::mem::replace(&mut self.warnings, Decoded::new(()));
        let data = &self.buffer[..usize::from(open.received)];
        warnings.wrap(
            |()| EmpSet {
                header: open.header,
                data,
            },
            |warning| warning,
        )
    }
}

#[cfg(test)]
#[path = "emp_assembler_tests.rs"]
mod tests;
