use crate::audio::AudioInfoFrame;
use crate::avi::AviInfoFrame;
use crate::decoded::Decoded;
use crate::error::DecodeError;
use crate::frame::InfoFramePacket;
use crate::hdmi_forum_vsi::{HDMI_FORUM_OUI, HdmiForumVsi};
use crate::hdmi_vsi::{DOLBY_VISION_LENGTH, HDMI_OUI, HdmiVsi};
use crate::hdr_static::HdrStaticInfoFrame;
use crate::hdr10plus_vsif::{HDR10PLUS_OUI, Hdr10PlusVsif};
use crate::spd::{AMD_FREESYNC_OUI, SpdInfoFrame};
use crate::warn::{HdmiVsiWarning, Warning};

/// The longest an `InfoFrame` can be, PB1 to PB27.
pub(crate) const MAX_LENGTH: u8 = 27;

/// Type code constants for known InfoFrame types.
///
/// These are the values of byte 0 in the 31-byte wire packet header.
pub(crate) mod type_code {
    /// Vendor-Specific InfoFrame (includes HDMI Forum VSI).
    pub(crate) const VSIF: u8 = 0x81;
    /// AVI InfoFrame.
    pub(crate) const AVI: u8 = 0x82;
    /// Source Product Description InfoFrame.
    pub(crate) const SPD: u8 = 0x83;
    /// Audio InfoFrame.
    pub(crate) const AUDIO: u8 = 0x84;
    /// HDR Static Metadata InfoFrame.
    pub(crate) const HDR_STATIC: u8 = 0x87;
}

/// Decode a single 31-byte wire packet into an [`InfoFramePacket`].
///
/// For InfoFrames only; [`decode_packet`](crate::decode_packet) takes any data island
/// packet.
///
/// This is the top-level decode entry point. It dispatches on the type code
/// in byte 0 of the packet and returns the appropriate [`InfoFramePacket`]
/// variant.
///
/// # Wire-level checks
///
/// - **Length**: byte 2 (`length`) declares the number of payload bytes. If
///   `length > 27` (the maximum payload capacity of a 31-byte packet) the
///   packet cannot be decoded and [`DecodeError::Truncated`] is returned.
/// - **Checksum**: verified by each per-type decoder; a mismatch is recorded
///   as a [`Warning`] on the returned result without preventing decode.
///
/// # Unknown type codes
///
/// Packets whose type code does not match any known InfoFrame type decode to
/// [`InfoFramePacket::Unknown`], which holds the whole packet.
///
/// # VSIF dispatch
///
/// VSIF packets (type code 0x81) are further dispatched on the OUI in
/// PB1–PB3. Packets carrying the HDMI Forum OUI (0xD8, 0x5D, 0xC4) decode
/// to [`InfoFramePacket::HdmiForumVsi`], those with the HDMI OUI (0x03, 0x0C, 0x00) to
/// [`InfoFramePacket::HdmiVsi`], or to [`InfoFramePacket::DolbyVisionVsif`] with a length
/// of 24, and all others to `InfoFramePacket::Unknown`.
///
/// # Errors
///
/// Returns [`DecodeError::Truncated`] if `packet[2] > 27`. An SPD InfoFrame of another
/// version or a length under 25, or an HDMI 1.4 Vendor-Specific InfoFrame of another
/// version or too short for its format, is [`DecodeError::UnsupportedVersion`] or
/// [`DecodeError::LengthTooShort`].
pub fn decode(packet: &[u8; 31]) -> Result<Decoded<InfoFramePacket, Warning>, DecodeError> {
    let length = packet[2];
    if length > MAX_LENGTH {
        return Err(DecodeError::Truncated { claimed: length });
    }

    let type_code = packet[0];

    match type_code {
        type_code::AVI => {
            Ok(AviInfoFrame::decode(packet)?.wrap(InfoFramePacket::Avi, Warning::Avi))
        }
        type_code::AUDIO => {
            Ok(AudioInfoFrame::decode(packet)?.wrap(InfoFramePacket::Audio, Warning::Audio))
        }
        type_code::SPD => {
            // AMD's FreeSync data uses this type with its own version and length.
            if packet[4..7] == AMD_FREESYNC_OUI {
                let mut decoded = Decoded::new(InfoFramePacket::AmdFreeSync { packet: *packet });
                let mut checksum = Decoded::new(());
                crate::spd::check_checksum(packet, &mut checksum);
                for warning in checksum.iter_warnings() {
                    decoded.push_warning(Warning::Spd(warning.clone()));
                }
                Ok(decoded)
            } else {
                Ok(SpdInfoFrame::decode(packet)?.wrap(InfoFramePacket::Spd, Warning::Spd))
            }
        }
        type_code::HDR_STATIC => Ok(HdrStaticInfoFrame::decode(packet)?
            .wrap(InfoFramePacket::HdrStatic, Warning::HdrStatic)),
        type_code::VSIF => {
            if packet[4..7] == HDMI_FORUM_OUI {
                Ok(HdmiForumVsi::decode(packet)?
                    .wrap(InfoFramePacket::HdmiForumVsi, Warning::HdmiForumVsi))
            } else if packet[4..7] == HDR10PLUS_OUI {
                Ok(Hdr10PlusVsif::decode(packet)?
                    .wrap(InfoFramePacket::Hdr10PlusVsif, Warning::Hdr10PlusVsif))
            } else if packet[4..7] == HDMI_OUI && length == DOLBY_VISION_LENGTH {
                // Dolby Vision uses this OUI too, and its length is the signal.
                let mut decoded =
                    Decoded::new(InfoFramePacket::DolbyVisionVsif { packet: *packet });
                let expected = crate::checksum::expected_checksum(packet);
                if expected != packet[3] {
                    decoded.push_warning(Warning::HdmiVsi(HdmiVsiWarning::ChecksumMismatch {
                        expected,
                        found: packet[3],
                    }));
                }
                Ok(decoded)
            } else if packet[4..7] == HDMI_OUI {
                Ok(HdmiVsi::decode(packet)?.wrap(InfoFramePacket::HdmiVsi, Warning::HdmiVsi))
            } else {
                Ok(Decoded::new(InfoFramePacket::Unknown { packet: *packet }))
            }
        }
        _ => Ok(Decoded::new(InfoFramePacket::Unknown { packet: *packet })),
    }
}

#[cfg(test)]
#[path = "decode_tests.rs"]
mod tests;
