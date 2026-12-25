//! The HDR10+ Vendor-Specific InfoFrame, laid out as public transmitting and receiving code
//! has it.

use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::{DecodeError, EncodeError};
use crate::warn::Hdr10PlusVsifWarning;

/// The HDR10+ OUI at PB1 to PB3.
pub(crate) const HDR10PLUS_OUI: [u8; 3] = [0x8B, 0x84, 0x90];

/// The version of the frame.
const VERSION: u8 = 0x01;
/// The length of the frame.
const LENGTH: u8 = 27;

// Packet bytes: PBn is byte 3 + n.
const OUI: core::ops::Range<usize> = 4..7;
/// PB4: application version and targeted maximum luminance.
const PB_VERSION_LUMINANCE: usize = 7;
/// PB5: average maxRGB.
const PB_AVERAGE: usize = 8;
/// PB6 to PB14: the distribution values.
const PB_DISTRIBUTION: core::ops::Range<usize> = 9..18;
/// PB15: anchor count and the top of knee x.
const PB_COUNT_KNEE_X: usize = 18;
/// PB16: the rest of knee x and the top of knee y.
const PB_KNEE_X_Y: usize = 19;
/// PB17: the rest of knee y.
const PB_KNEE_Y: usize = 20;
/// PB18 to PB26: the anchors.
const PB_ANCHORS: core::ops::Range<usize> = 21..30;
/// PB27: the flags.
const PB_FLAGS: usize = 30;

const VERSION_SHIFT: u8 = 6;
const LUMINANCE_SHIFT: u8 = 1;
const COUNT_SHIFT: u8 = 4;
/// Knee x is split 4 bits and 6, knee y 2 and 8: its 2 high bits share a byte with x.
const KNEE_Y_HIGH_BITS: u8 = 2;
const KNEE_X_HIGH_MASK: u8 = 0x0F;
const KNEE_Y_HIGH_MASK: u8 = 0x03;
const GRAPHICS_OVERLAY: u8 = 0x80;
const NO_DELAY: u8 = 0x40;
const PB4_RESERVED: u8 = 0x01;
const FLAGS_RESERVED: u8 = 0x3F;

const MAX_APPLICATION_VERSION: u8 = 3;
/// The last application version HDR10+ metadata defines.
const LAST_DEFINED_VERSION: u8 = 1;
const MAX_LUMINANCE_CODE: u8 = 0x1F;
const MAX_ANCHORS: u8 = 9;
const MAX_KNEE: u16 = 0x3FF;

/// The HDR10+ Vendor-Specific InfoFrame (type code 0x81, HDR10+ OUI): a cut of the HDR10+
/// metadata, coarser than [`Hdr10PlusMetadata`](crate::dynamic_hdr::Hdr10PlusMetadata).
///
/// The fields hold the values as sent. The luminance fields count in steps, and the curve
/// has fewer bits than the metadata's: two fewer for the knee point and the anchors.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hdr10PlusVsif {
    /// Application version (2 bits).
    pub application_version: u8,
    /// Targeted system display maximum luminance, in steps of 32 cd/m² (5 bits).
    pub targeted_max_luminance: u8,
    /// Average maxRGB, in steps of 16 cd/m².
    pub average_maxrgb: u8,
    /// Nine distribution values, in steps of 16 cd/m². In version 1 the third is not a
    /// luminance and is sent as it is.
    pub distribution: [u8; 9],
    /// Number of anchors in use, at most 9. All nine bytes are sent.
    pub anchor_count: u8,
    /// Knee point x (10 bits).
    pub knee_point_x: u16,
    /// Knee point y (10 bits).
    pub knee_point_y: u16,
    /// Bezier curve anchors.
    pub anchors: [u8; 9],
    /// Graphics overlay flag.
    pub graphics_overlay: bool,
    /// No delay flag.
    pub no_delay: bool,
}

impl Default for Hdr10PlusVsif {
    /// Version 1, with nothing measured and no flag set.
    fn default() -> Self {
        Self {
            application_version: LAST_DEFINED_VERSION,
            targeted_max_luminance: 0,
            average_maxrgb: 0,
            distribution: [0; 9],
            anchor_count: 0,
            knee_point_x: 0,
            knee_point_y: 0,
            anchors: [0; 9],
            graphics_overlay: false,
            no_delay: false,
        }
    }
}

impl Hdr10PlusVsif {
    /// Decode the frame from a 31-byte wire packet.
    ///
    /// The caller is responsible for the type code being 0x81 and PB1 to PB3 the HDR10+
    /// OUI; [`decode`](crate::decode) does both.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Truncated`] if `packet[2] > 27`,
    /// [`DecodeError::UnsupportedVersion`] for a version other than 1 and
    /// [`DecodeError::LengthTooShort`] for a length under 27.
    pub fn decode(packet: &[u8; 31]) -> Result<Decoded<Self, Hdr10PlusVsifWarning>, DecodeError> {
        let length = packet[2];
        if length > LENGTH {
            return Err(DecodeError::Truncated { claimed: length });
        }
        if packet[1] != VERSION {
            return Err(DecodeError::UnsupportedVersion { found: packet[1] });
        }
        if length < LENGTH {
            return Err(DecodeError::LengthTooShort {
                length,
                needed: LENGTH,
            });
        }

        let pb4 = packet[PB_VERSION_LUMINANCE];
        let count_knee = packet[PB_COUNT_KNEE_X];
        let knee = packet[PB_KNEE_X_Y];
        let flags = packet[PB_FLAGS];
        let mut distribution = [0; 9];
        distribution.copy_from_slice(&packet[PB_DISTRIBUTION]);
        let mut anchors = [0; 9];
        anchors.copy_from_slice(&packet[PB_ANCHORS]);
        let value = Self {
            application_version: pb4 >> VERSION_SHIFT,
            targeted_max_luminance: pb4 >> LUMINANCE_SHIFT & MAX_LUMINANCE_CODE,
            average_maxrgb: packet[PB_AVERAGE],
            distribution,
            anchor_count: count_knee >> COUNT_SHIFT,
            knee_point_x: u16::from_be_bytes([count_knee & KNEE_X_HIGH_MASK, knee])
                >> KNEE_Y_HIGH_BITS,
            knee_point_y: u16::from_be_bytes([knee & KNEE_Y_HIGH_MASK, packet[PB_KNEE_Y]]),
            anchors,
            graphics_overlay: flags & GRAPHICS_OVERLAY != 0,
            no_delay: flags & NO_DELAY != 0,
        };
        let mut decoded = Decoded::new(value);

        let expected = crate::checksum::expected_checksum(packet);
        if expected != packet[3] {
            decoded.push_warning(Hdr10PlusVsifWarning::ChecksumMismatch {
                expected,
                found: packet[3],
            });
        }
        value.warn(&mut decoded);
        for (byte, bits) in [
            (PB_VERSION_LUMINANCE, pb4 & PB4_RESERVED),
            (PB_FLAGS, flags & FLAGS_RESERVED),
        ] {
            if bits != 0 {
                decoded.push_warning(Hdr10PlusVsifWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }
        Ok(decoded)
    }

    /// The warnings a value draws whether it is read or written.
    fn warn<T>(&self, out: &mut Decoded<T, Hdr10PlusVsifWarning>) {
        if self.application_version > LAST_DEFINED_VERSION {
            out.push_warning(Hdr10PlusVsifWarning::UnknownEnumValue {
                field: "application_version",
                raw: self.application_version,
            });
        }
        // Only a decoded frame gets here with more: encoding refuses it.
        if self.anchor_count > MAX_ANCHORS {
            out.push_warning(Hdr10PlusVsifWarning::ValueOutOfRange {
                field: "anchor_count",
                value: self.anchor_count,
            });
        }
    }
}

impl IntoPackets for Hdr10PlusVsif {
    type Iter = SinglePacketIter;
    type Warning = Hdr10PlusVsifWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, Hdr10PlusVsifWarning>, EncodeError> {
        let check = |ok: bool, field| {
            if ok {
                Ok(())
            } else {
                Err(EncodeError::FieldOutOfRange { field })
            }
        };
        check(
            self.application_version <= MAX_APPLICATION_VERSION,
            "application_version",
        )?;
        check(
            self.targeted_max_luminance <= MAX_LUMINANCE_CODE,
            "targeted_max_luminance",
        )?;
        check(self.anchor_count <= MAX_ANCHORS, "anchor_count")?;
        check(self.knee_point_x <= MAX_KNEE, "knee_point_x")?;
        check(self.knee_point_y <= MAX_KNEE, "knee_point_y")?;

        let mut packet = [0u8; 31];
        packet[0] = crate::decode::type_code::VSIF;
        packet[1] = VERSION;
        packet[2] = LENGTH;
        packet[OUI].copy_from_slice(&HDR10PLUS_OUI);
        // The fields of a byte do not overlap, so they are added.
        packet[PB_VERSION_LUMINANCE] = (self.application_version << VERSION_SHIFT)
            + (self.targeted_max_luminance << LUMINANCE_SHIFT);
        packet[PB_AVERAGE] = self.average_maxrgb;
        packet[PB_DISTRIBUTION].copy_from_slice(&self.distribution);
        // Knee x starts 4 bits into PB15, and knee y right after it, in PB16.
        let [x_high, x_low] = (self.knee_point_x << KNEE_Y_HIGH_BITS).to_be_bytes();
        let [y_high, y_low] = self.knee_point_y.to_be_bytes();
        packet[PB_COUNT_KNEE_X] = (self.anchor_count << COUNT_SHIFT) + x_high;
        packet[PB_KNEE_X_Y] = x_low + y_high;
        packet[PB_KNEE_Y] = y_low;
        packet[PB_ANCHORS].copy_from_slice(&self.anchors);
        if self.graphics_overlay {
            packet[PB_FLAGS] |= GRAPHICS_OVERLAY;
        }
        if self.no_delay {
            packet[PB_FLAGS] |= NO_DELAY;
        }
        packet[3] = crate::checksum::expected_checksum(&packet);

        let mut encoded = Decoded::new(SinglePacketIter::new(packet));
        self.warn(&mut encoded);
        Ok(encoded)
    }
}

#[cfg(test)]
#[path = "hdr10plus_vsif_tests.rs"]
mod tests;
