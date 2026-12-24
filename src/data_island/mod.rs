//! Data island packets: InfoFrames and the other packets that describe or control the
//! stream.
//!
//! A packet is 31 bytes: the three header bytes HB0 to HB2, then 28 body bytes, without
//! error correction. Below type 0x80 there is no version, length or checksum; the body is
//! four subpackets of seven bytes.

use crate::decoded::Decoded;
use crate::error::DecodeError;
use crate::frame::InfoFramePacket;
use crate::warn::Warning;

mod general_control;
pub use general_control::{GcpColorDepth, GeneralControl};

/// Types from here up are InfoFrames.
const FIRST_INFOFRAME_TYPE: u8 = 0x80;

/// Where the body starts: after HB0 to HB2.
const BODY_START: usize = 3;
/// Bytes in a subpacket.
const SUBPACKET_LEN: usize = 7;

/// A data island packet of any type, as returned by [`decode_packet`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DataIslandPacket {
    /// An InfoFrame, or one packet of a Dynamic HDR sequence.
    InfoFrame(InfoFramePacket),
    /// A General Control Packet.
    GeneralControl(GeneralControl),
    /// A packet of a type below 0x80 that is not recognised. Sending it with
    /// [`InfoFrame::Unknown`](crate::frame::InfoFrame::Unknown) gives the same bytes.
    Unknown {
        /// The whole packet; byte 0 is the type code.
        packet: [u8; 31],
    },
}

/// Decode a single 31-byte packet of any type.
///
/// Types from 0x80, and the Dynamic HDR type 0x20, are decoded as [`decode`](crate::decode)
/// does. Below 0x80 a packet has no length or checksum to check.
///
/// # Errors
///
/// Returns [`DecodeError::Truncated`] for an InfoFrame whose `packet[2]` is over 27.
pub fn decode_packet(packet: &[u8; 31]) -> Result<Decoded<DataIslandPacket, Warning>, DecodeError> {
    match packet[0] {
        general_control::TYPE_CODE => Ok(GeneralControl::decode(packet)
            .wrap(DataIslandPacket::GeneralControl, Warning::GeneralControl)),
        code if code >= FIRST_INFOFRAME_TYPE || code == crate::decode::type_code::DYNAMIC_HDR => {
            Ok(crate::decode(packet)?.wrap(DataIslandPacket::InfoFrame, |w| w))
        }
        _ => Ok(Decoded::new(DataIslandPacket::Unknown { packet: *packet })),
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
