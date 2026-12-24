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
    // What is wrong with the set is kept as facts, and made into warnings when it is
    // returned: a long set can then neither grow without bound nor push the warnings that
    // matter out of the few that are kept without `alloc`.
    /// The first packet out of order: the index due and the one that came.
    first_gap: Option<(u16, u8)>,
    /// Packets out of order.
    gaps: u16,
    data_after_length: bool,
    /// The reserved bits of PB0 and PB1.
    reserved: [u8; 2],
}

#[derive(Debug, Clone, Copy)]
enum State {
    /// Waiting for a first packet.
    Idle,
    Open(Open),
    /// The rest of a set already reported, up to its last packet: the index passed over
    /// last, since one that does not advance belongs to another set.
    Skipping(u8),
}

/// Puts extended metadata sets together, into a buffer the caller lends.
///
/// A set runs from the packet marked first to the one marked last. The assembler follows
/// one set at a time: a first packet drops a set still open, which the next set returned,
/// or else [`finish`](Self::finish), reports. Interleaved
/// sets need one assembler each, fed by a caller that has sorted the packets. Call
/// [`finish`](Self::finish) when there are no more packets.
///
/// A packet names no set, only its place in one. When one set's last packets and the next
/// one's first are lost together, the two are reported as one out of order, or, if the
/// index happens to follow on, are joined into one set with no sign.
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
    /// Sets dropped and not yet reported. Kept apart from any one set, so that the set
    /// that replaced one failing too does not lose the report.
    dropped: u16,
}

impl<'b> EmpAssembler<'b> {
    /// An assembler that collects a set's data in `buffer`. A set longer than it is refused.
    pub fn new(buffer: &'b mut [u8], options: EmpAssemblerOptions) -> Self {
        Self {
            buffer,
            options,
            state: State::Idle,
            dropped: 0,
        }
    }

    /// Take the next packet, returning the set it completes.
    ///
    /// After an error, the rest of that set's packets are passed over without another, as
    /// long as their sequence index advances. One that does not is taken to be of another
    /// set whose first packet was lost, so a late or repeated packet is reported again.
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
                State::Skipping(passed) => {
                    self.skip(packet);
                    if packet.sequence_index > passed {
                        return Ok(None);
                    }
                    return Err(EmpAssemblyError::NoFirstPacket {
                        sequence_index: packet.sequence_index,
                    });
                }
            }
        };

        if u16::from(packet.sequence_index) != open.next {
            let (expected, found) = (open.next, packet.sequence_index);
            if self.options.broken_sets == BrokenSets::Reject {
                self.skip(packet);
                return Err(EmpAssemblyError::OutOfOrder { expected, found });
            }
            open.first_gap.get_or_insert((expected, found));
            open.gaps = open.gaps.saturating_add(1);
        }
        open.next = u16::from(packet.sequence_index) + 1;
        self.append(&mut open, data);

        if !packet.last {
            self.state = State::Open(open);
            return Ok(None);
        }
        self.state = State::Idle;
        let (length, received) = (open.length, open.received);
        let incomplete = (received < length).then_some(EmpWarning::Incomplete { length, received });
        if incomplete.is_some() && self.options.broken_sets == BrokenSets::Reject {
            return Err(EmpAssemblyError::Incomplete { length, received });
        }
        Ok(Some(self.complete(open, incomplete)))
    }

    /// Say that there are no more packets. A set still open has lost its last packet.
    /// After an error, call it again: there may be dropped sets to report as well.
    ///
    /// # Errors
    ///
    /// [`EmpAssemblyError::Unfinished`] for an open set, with [`BrokenSets::Reject`], and
    /// [`EmpAssemblyError::DroppedSets`] for sets dropped that no returned set has reported.
    pub fn finish(&mut self) -> Result<Option<Decoded<EmpSet<'_>, EmpWarning>>, EmpAssemblyError> {
        let State::Open(open) = core::mem::replace(&mut self.state, State::Idle) else {
            return match core::mem::take(&mut self.dropped) {
                0 => Ok(None),
                count => Err(EmpAssemblyError::DroppedSets { count }),
            };
        };
        let (length, received) = (open.length, open.received);
        if self.options.broken_sets == BrokenSets::Reject {
            return Err(EmpAssemblyError::Unfinished { length, received });
        }
        let unfinished = EmpWarning::Unfinished { length, received };
        Ok(Some(self.complete(open, Some(unfinished))))
    }

    /// Read a first packet's header.
    fn start(&mut self, packet: &EmpPacket) -> Result<Open, EmpAssemblyError> {
        if let State::Open(_) = self.state {
            self.dropped = self.dropped.saturating_add(1);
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
        Ok(Open {
            header: EmpSetHeader::from_bytes(bytes),
            length,
            received: 0,
            next: 0,
            first_gap: None,
            gaps: 0,
            data_after_length: false,
            reserved: [PB0_RESERVED, ORGANIZATION_ID_RESERVED].map(|(i, mask)| bytes[i] & mask),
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
        open.data_after_length |= data[count..].iter().any(|&byte| byte != 0);
    }

    /// Drop the set `packet` belongs to.
    fn skip(&mut self, packet: &EmpPacket) {
        self.state = if packet.last {
            State::Idle
        } else {
            State::Skipping(packet.sequence_index)
        };
    }

    /// The open set, with its warnings, `truncated` first: what was lost matters most.
    fn complete(
        &mut self,
        open: Open,
        truncated: Option<EmpWarning>,
    ) -> Decoded<EmpSet<'_>, EmpWarning> {
        let dropped = core::mem::take(&mut self.dropped);
        let data = &self.buffer[..usize::from(open.received)];
        let mut decoded = Decoded::new(EmpSet {
            header: open.header,
            data,
        });
        if let Some(warning) = truncated {
            decoded.push_warning(warning);
        }
        if dropped != 0 {
            decoded.push_warning(EmpWarning::DroppedSets { count: dropped });
        }
        if let Some((expected, found)) = open.first_gap {
            decoded.push_warning(EmpWarning::OutOfOrder {
                expected,
                found,
                count: open.gaps,
            });
        }
        if open.data_after_length {
            decoded.push_warning(EmpWarning::DataAfterLength);
        }
        let places = [PB0_RESERVED, ORGANIZATION_ID_RESERVED];
        for ((index, _), bits) in places.into_iter().zip(open.reserved) {
            if bits != 0 {
                decoded.push_warning(EmpWarning::ReservedBitsSet {
                    byte: (BODY_START + index) as u8,
                    bits,
                });
            }
        }
        decoded
    }
}

#[cfg(test)]
#[path = "emp_assembler_tests.rs"]
mod tests;
