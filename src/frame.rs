use crate::audio::AudioInfoFrame;
use crate::avi::AviInfoFrame;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::hdmi_forum_vsi::HdmiForumVsi;
use crate::hdmi_vsi::HdmiVsi;
use crate::hdr_static::HdrStaticInfoFrame;
use crate::hdr10plus_vsif::Hdr10PlusVsif;
use crate::spd::SpdInfoFrame;
use crate::warn::Warning;

/// An InfoFrame ready for encoding.
///
/// The encode-path top-level type. Holds a fully assembled InfoFrame of any
/// known type, or raw bytes for an unknown type code. Implements
/// [`IntoPackets`] to yield the wire packet for transmission.
///
/// The `Unknown` variant holds a whole packet and sends it unmodified, allowing round-trip
/// handling of packets not recognised by this version of `cartouche`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InfoFrame {
    /// An AVI InfoFrame.
    Avi(AviInfoFrame),
    /// An Audio InfoFrame.
    Audio(AudioInfoFrame),
    /// A Source Product Description InfoFrame.
    Spd(SpdInfoFrame),
    /// An HDR Static Metadata InfoFrame.
    HdrStatic(HdrStaticInfoFrame),
    /// An HDMI Forum Vendor-Specific InfoFrame.
    HdmiForumVsi(HdmiForumVsi),
    /// An HDMI 1.4 Vendor-Specific InfoFrame.
    HdmiVsi(HdmiVsi),
    /// An HDR10+ Vendor-Specific InfoFrame.
    Hdr10PlusVsif(Hdr10PlusVsif),
    /// A packet that is not recognised.
    ///
    /// It is sent as it is: nothing is recomputed, so a checksum in it is the caller's.
    Unknown {
        /// The whole packet; byte 0 is the type code.
        packet: [u8; 31],
    },
}

/// The result of decoding a single wire packet without prior knowledge of its
/// type.
///
/// The decode-path top-level type, returned by [`decode`](crate::decode).
/// `AmdFreeSync` and `DolbyVisionVsif` name frames that are recognised and not read, and
/// hold the whole packet. The other variants hold the fully decoded frame.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InfoFramePacket {
    /// A decoded AVI InfoFrame.
    Avi(AviInfoFrame),
    /// A decoded Audio InfoFrame.
    Audio(AudioInfoFrame),
    /// A decoded Source Product Description InfoFrame.
    Spd(SpdInfoFrame),
    /// AMD's FreeSync data, which travels under the SPD type code. Its content is not
    /// read; [`InfoFrame::Unknown`] sends it again unchanged.
    AmdFreeSync {
        /// The whole packet.
        packet: [u8; 31],
    },
    /// A decoded HDR Static Metadata InfoFrame.
    HdrStatic(HdrStaticInfoFrame),
    /// A decoded HDMI Forum Vendor-Specific InfoFrame.
    HdmiForumVsi(HdmiForumVsi),
    /// A decoded HDMI 1.4 Vendor-Specific InfoFrame.
    HdmiVsi(HdmiVsi),
    /// An HDR10+ Vendor-Specific InfoFrame.
    Hdr10PlusVsif(Hdr10PlusVsif),
    /// Dolby Vision's Vendor-Specific InfoFrame, which has the HDMI OUI and a length of 24.
    /// Its content is not read; [`InfoFrame::Unknown`] sends it again unchanged.
    /// [`HdmiVsi::decode`] reads the video format it also carries.
    DolbyVisionVsif {
        /// The whole packet.
        packet: [u8; 31],
    },
    /// A packet that is not recognised: an unknown type code, or a Vendor-Specific
    /// InfoFrame with an unknown OUI.
    Unknown {
        /// The whole packet; byte 0 is the type code.
        packet: [u8; 31],
    },
}

/// Iterator returned by [`IntoPackets`] for [`InfoFrame`]. Yields a single 31-byte packet.
pub struct InfoFrameIter(SinglePacketIter);

impl Iterator for InfoFrameIter {
    type Item = [u8; 31];

    fn next(&mut self) -> Option<[u8; 31]> {
        self.0.next()
    }
}

impl IntoPackets for InfoFrame {
    type Iter = InfoFrameIter;
    type Warning = Warning;

    fn into_packets(self) -> Result<Decoded<InfoFrameIter, Warning>, EncodeError> {
        Ok(match self {
            InfoFrame::Avi(f) => f.into_packets()?.wrap(InfoFrameIter, Warning::Avi),
            InfoFrame::Audio(f) => f.into_packets()?.wrap(InfoFrameIter, Warning::Audio),
            InfoFrame::Spd(f) => f.into_packets()?.wrap(InfoFrameIter, Warning::Spd),
            InfoFrame::HdrStatic(f) => f.into_packets()?.wrap(InfoFrameIter, Warning::HdrStatic),
            InfoFrame::HdmiForumVsi(f) => {
                f.into_packets()?.wrap(InfoFrameIter, Warning::HdmiForumVsi)
            }
            InfoFrame::HdmiVsi(f) => f.into_packets()?.wrap(InfoFrameIter, Warning::HdmiVsi),
            InfoFrame::Hdr10PlusVsif(f) => f
                .into_packets()?
                .wrap(InfoFrameIter, Warning::Hdr10PlusVsif),
            InfoFrame::Unknown { packet } => {
                Decoded::new(InfoFrameIter(SinglePacketIter::new(packet)))
            }
        })
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
