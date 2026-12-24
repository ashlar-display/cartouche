//! Data island packets: InfoFrames and the other packets that describe or control the
//! stream.
//!
//! A packet is 31 bytes: the three header bytes HB0 to HB2, then 28 body bytes, without
//! error correction. Types from 0x80 are InfoFrames, with a version, a length and a
//! checksum. Packets below 0x80 have none of the three; their body is four subpackets of
//! seven bytes.

use crate::decoded::Decoded;
use crate::error::DecodeError;
use crate::frame::InfoFramePacket;
use crate::warn::Warning;

mod audio_clock;
pub use audio_clock::AudioClockRegeneration;

mod cvtem;
pub use cvtem::Cvtem;

mod content;
pub use content::{Acp, Isrc1, Isrc2, IsrcFlagOrder};

mod emp;
pub use emp::EmpPacket;

mod emp_assembler;
pub use emp_assembler::{BrokenSets, EmpAssembler, EmpAssemblerOptions};

mod emp_set;
pub use emp_set::{DataSetType, EmpEncodeOptions, EmpPadding, EmpSet, EmpSetHeader, EmpSetIter};

mod gamut;
pub use gamut::GamutMetadata;

mod general_control;
pub use general_control::{GcpColorDepth, GeneralControl};

mod vtem;
pub use vtem::{Vtem, VtemEmptyWhen, VtemEncodeOptions, VtemPacket};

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
    /// An InfoFrame, of a type recognised or not.
    InfoFrame(InfoFramePacket),
    /// A General Control Packet.
    GeneralControl(GeneralControl),
    /// An Audio Clock Regeneration packet.
    AudioClockRegeneration(AudioClockRegeneration),
    /// An ACP packet.
    Acp(Acp),
    /// An ISRC1 packet.
    Isrc1(Isrc1),
    /// An ISRC2 packet.
    Isrc2(Isrc2),
    /// A gamut metadata packet.
    GamutMetadata(GamutMetadata),
    /// One Extended Metadata Packet of a set.
    ExtendedMetadata(EmpPacket),
    /// A packet of a type below 0x80 that is not recognised. Sending it with
    /// [`InfoFrame::Unknown`](crate::frame::InfoFrame::Unknown) gives the same bytes.
    Unknown {
        /// The whole packet; byte 0 is the type code.
        packet: [u8; 31],
    },
}

/// How [`decode_packet_with`] reads what implementations disagree on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct PacketOptions {
    /// Where ISRC1's valid and continued flags are.
    pub isrc_flag_order: IsrcFlagOrder,
}

/// Decode a single 31-byte packet of any type.
///
/// Types from 0x80 are decoded as [`decode`](crate::decode) does. Below 0x80 a packet has no
/// length or checksum to check.
///
/// # Errors
///
/// Only an InfoFrame can fail, with the errors of [`decode`](crate::decode):
/// [`DecodeError::Truncated`] when `packet[2]` is over 27, and
/// [`DecodeError::UnsupportedVersion`] or [`DecodeError::LengthTooShort`] for an SPD or
/// HDMI 1.4 Vendor-Specific InfoFrame that cannot be read.
pub fn decode_packet(packet: &[u8; 31]) -> Result<Decoded<DataIslandPacket, Warning>, DecodeError> {
    decode_packet_with(packet, PacketOptions::default())
}

/// [`decode_packet`], with `options` for what implementations disagree on.
///
/// # Errors
///
/// As [`decode_packet`].
pub fn decode_packet_with(
    packet: &[u8; 31],
    options: PacketOptions,
) -> Result<Decoded<DataIslandPacket, Warning>, DecodeError> {
    match packet[0] {
        emp::TYPE_CODE => {
            Ok(EmpPacket::decode(packet).wrap(DataIslandPacket::ExtendedMetadata, Warning::Emp))
        }
        gamut::TYPE_CODE => Ok(GamutMetadata::decode(packet)
            .wrap(DataIslandPacket::GamutMetadata, Warning::GamutMetadata)),
        content::ACP_TYPE_CODE => Ok(Acp::decode(packet).wrap(DataIslandPacket::Acp, Warning::Acp)),
        content::ISRC1_TYPE_CODE => Ok(Isrc1::decode(packet, options.isrc_flag_order)
            .wrap(DataIslandPacket::Isrc1, Warning::Isrc)),
        content::ISRC2_TYPE_CODE => {
            Ok(Isrc2::decode(packet).wrap(DataIslandPacket::Isrc2, Warning::Isrc))
        }
        audio_clock::TYPE_CODE => Ok(AudioClockRegeneration::decode(packet).wrap(
            DataIslandPacket::AudioClockRegeneration,
            Warning::AudioClockRegeneration,
        )),
        general_control::TYPE_CODE => Ok(GeneralControl::decode(packet)
            .wrap(DataIslandPacket::GeneralControl, Warning::GeneralControl)),
        code if code >= FIRST_INFOFRAME_TYPE => {
            Ok(crate::decode(packet)?.wrap(DataIslandPacket::InfoFrame, |w| w))
        }
        _ => Ok(Decoded::new(DataIslandPacket::Unknown { packet: *packet })),
    }
}

/// The subpackets, 1 to 3, that differ from the first: for the packets that send one
/// subpacket four times.
fn differing_subpackets(packet: &[u8; 31]) -> impl Iterator<Item = u8> + '_ {
    let mut subpackets = packet[BODY_START..].chunks_exact(SUBPACKET_LEN);
    let first = subpackets.next();
    subpackets
        .zip(1u8..)
        .filter_map(move |(other, n)| (Some(other) != first).then_some(n))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
