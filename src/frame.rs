use crate::audio::AudioInfoFrame;
use crate::avi::AviInfoFrame;
use crate::decoded::Decoded;
use crate::dynamic_hdr::{DynamicHdrFragment, DynamicHdrInfoFrame, DynamicHdrIter};
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::hdmi_forum_vsi::HdmiForumVsi;
use crate::hdmi_vsi::HdmiVsi;
use crate::hdr_static::HdrStaticInfoFrame;
use crate::spd::SpdInfoFrame;
use crate::warn::Warning;

/// An InfoFrame ready for encoding.
///
/// The encode-path top-level type. Holds a fully assembled InfoFrame of any
/// known type, or raw bytes for an unknown type code. Implements
/// [`IntoPackets`] to yield the wire packet
/// sequence for transmission.
///
/// For Dynamic HDR the variant holds a complete [`DynamicHdrInfoFrame`] whose
/// payload may span multiple packets. For all other types a single 31-byte
/// packet is produced.
///
/// The `Unknown` variant holds a whole packet and sends it unmodified, allowing round-trip
/// handling of packets not recognised by this version of `cartouche`.
///
/// # Stack size
///
/// The `DynamicHdr` variant holds a [`DynamicHdrInfoFrame`] inline, which is
/// approximately 1,700 bytes. Boxing would require `alloc` and would prevent
/// use in no_std environments; callers who need a pointer-sized handle can
/// box the whole `InfoFrame` at the call site.
#[allow(clippy::large_enum_variant)]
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
    /// A Dynamic HDR InfoFrame (multi-packet).
    DynamicHdr(DynamicHdrInfoFrame),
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
/// hold the whole packet. The other single-packet variants hold the fully decoded frame.
/// For Dynamic HDR — whose payload spans multiple packets — the variant holds a
/// [`DynamicHdrFragment`] carrying this packet's contribution to the sequence.
///
/// Once a complete sequence of Dynamic HDR fragments has been collected, pass
/// the raw packets to `DynamicHdrInfoFrame::decode_sequence` to assemble the
/// full frame.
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
    /// Dolby Vision's Vendor-Specific InfoFrame, which has the HDMI OUI and a length of 24.
    /// Its content is not read; [`InfoFrame::Unknown`] sends it again unchanged.
    /// [`HdmiVsi::decode`] reads the video format it also carries.
    DolbyVisionVsif {
        /// The whole packet.
        packet: [u8; 31],
    },
    /// One packet from a Dynamic HDR sequence.
    DynamicHdrFragment(DynamicHdrFragment),
    /// A packet that is not recognised: an unknown type code, or a Vendor-Specific
    /// InfoFrame with an unknown OUI.
    Unknown {
        /// The whole packet; byte 0 is the type code.
        packet: [u8; 31],
    },
}

/// Iterator returned by [`IntoPackets`] for [`InfoFrame`].
///
/// Yields a single 31-byte packet for all traditional InfoFrame types.
/// [`InfoFrame::DynamicHdr`] yields as many packets as the metadata payload
/// requires (one per 23-byte chunk).
pub struct InfoFrameIter(InfoFrameIterInner);

// `DynamicHdrIter` carries a [u8; MAX_DYNAMIC_HDR_PAYLOAD] buffer in bare
// no_std builds; boxing would require alloc. The iterator is short-lived so
// the size difference is not a concern in practice.
#[allow(clippy::large_enum_variant)]
enum InfoFrameIterInner {
    Single(Option<SinglePacketIter>),
    Dynamic(DynamicHdrIter),
}

impl Iterator for InfoFrameIter {
    type Item = [u8; 31];

    fn next(&mut self) -> Option<[u8; 31]> {
        match &mut self.0 {
            InfoFrameIterInner::Single(s) => s.as_mut()?.next(),
            InfoFrameIterInner::Dynamic(d) => d.next(),
        }
    }
}

impl IntoPackets for InfoFrame {
    type Iter = InfoFrameIter;
    type Warning = Warning;

    fn into_packets(self) -> Result<Decoded<InfoFrameIter, Warning>, EncodeError> {
        Ok(match self {
            InfoFrame::Avi(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::Avi,
            ),
            InfoFrame::Audio(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::Audio,
            ),
            InfoFrame::Spd(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::Spd,
            ),
            InfoFrame::HdrStatic(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::HdrStatic,
            ),
            InfoFrame::HdmiForumVsi(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::HdmiForumVsi,
            ),
            InfoFrame::HdmiVsi(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Single(Some(iter))),
                Warning::HdmiVsi,
            ),
            InfoFrame::DynamicHdr(f) => f.into_packets()?.wrap(
                |iter| InfoFrameIter(InfoFrameIterInner::Dynamic(iter)),
                Warning::DynamicHdr,
            ),
            InfoFrame::Unknown { packet } => Decoded::new(InfoFrameIter(
                InfoFrameIterInner::Single(Some(SinglePacketIter::new(packet))),
            )),
        })
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
