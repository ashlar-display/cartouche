use crate::decode::MAX_LENGTH;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::{DecodeError, EncodeError};
use crate::warn::SpdWarning;

/// The version of the SPD InfoFrame.
const VERSION: u8 = 0x01;
/// Its length: PB1 to PB25.
const LENGTH: u8 = 25;
/// The vendor name, PB1 to PB8, as packet bytes.
const VENDOR_NAME: core::ops::Range<usize> = 4..12;
/// The product description, PB9 to PB24.
const PRODUCT_DESCRIPTION: core::ops::Range<usize> = 12..28;
/// The source information, PB25.
const SOURCE: usize = 28;
/// The bit a 7-bit character leaves clear.
const HIGH_BIT: u8 = 0x80;

/// The OUI at PB1 to PB3 of AMD's FreeSync data, which travels under this type code.
pub(crate) const AMD_FREESYNC_OUI: [u8; 3] = [0x1A, 0x00, 0x00];

/// What kind of device the source is.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SpdSource {
    /// Code 0: unknown.
    #[default]
    Unknown,
    /// Code 1: a digital set-top box.
    DigitalStb,
    /// Code 2: a DVD player.
    DvdPlayer,
    /// Code 3: D-VHS.
    DVhs,
    /// Code 4: a hard disk recorder.
    HddRecorder,
    /// Code 5: DVC.
    Dvc,
    /// Code 6: DSC.
    Dsc,
    /// Code 7: video CD.
    VideoCd,
    /// Code 8: a game console.
    Game,
    /// Code 9: a PC.
    Pc,
    /// Code 10: Blu-ray.
    BluRay,
    /// Code 11: Super Audio CD.
    Sacd,
    /// Code 12: HD DVD.
    HdDvd,
    /// Code 13: a portable media player.
    Pmp,
    /// A code with no meaning assigned here.
    Reserved(u8),
}

impl SpdSource {
    /// The source a code stands for.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Unknown,
            1 => Self::DigitalStb,
            2 => Self::DvdPlayer,
            3 => Self::DVhs,
            4 => Self::HddRecorder,
            5 => Self::Dvc,
            6 => Self::Dsc,
            7 => Self::VideoCd,
            8 => Self::Game,
            9 => Self::Pc,
            10 => Self::BluRay,
            11 => Self::Sacd,
            12 => Self::HdDvd,
            13 => Self::Pmp,
            other => Self::Reserved(other),
        }
    }

    /// The code sent for this source.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::DigitalStb => 1,
            Self::DvdPlayer => 2,
            Self::DVhs => 3,
            Self::HddRecorder => 4,
            Self::Dvc => 5,
            Self::Dsc => 6,
            Self::VideoCd => 7,
            Self::Game => 8,
            Self::Pc => 9,
            Self::BluRay => 10,
            Self::Sacd => 11,
            Self::HdDvd => 12,
            Self::Pmp => 13,
            Self::Reserved(code) => code,
        }
    }
}

/// A Source Product Description InfoFrame (type code 0x83).
///
/// The two names are bytes, not text: a short one is filled with zeros, one that fills its
/// field has no terminator, and whether bytes are limited to 7 bits is not settled.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SpdInfoFrame {
    /// The vendor's name.
    pub vendor_name: [u8; 8],
    /// The product's description.
    pub product_description: [u8; 16],
    /// What kind of device the source is.
    pub source: SpdSource,
}

impl SpdInfoFrame {
    /// Decode an SPD InfoFrame from a 31-byte wire packet.
    ///
    /// The caller is responsible for the type code being 0x83 and for PB1 to PB3 not being
    /// AMD's FreeSync OUI; [`decode`](crate::decode) does both.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Truncated`] if `packet[2] > 27`,
    /// [`DecodeError::UnsupportedVersion`] for a version other than 1 and
    /// [`DecodeError::LengthTooShort`] for a length under 25.
    pub fn decode(packet: &[u8; 31]) -> Result<Decoded<Self, SpdWarning>, DecodeError> {
        let length = packet[2];
        if length > MAX_LENGTH {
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

        let mut value = Self {
            source: SpdSource::from_code(packet[SOURCE]),
            ..Self::default()
        };
        value.vendor_name.copy_from_slice(&packet[VENDOR_NAME]);
        value
            .product_description
            .copy_from_slice(&packet[PRODUCT_DESCRIPTION]);

        let mut decoded = Decoded::new(value);
        check_checksum(packet, &mut decoded);
        if length > LENGTH {
            decoded.push_warning(SpdWarning::LongerThanContent {
                length,
                content: LENGTH,
            });
        }
        value.warn(&mut decoded);
        for (byte, &bits) in packet.iter().enumerate().skip(SOURCE + 1) {
            if bits != 0 {
                decoded.push_warning(SpdWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }
        Ok(decoded)
    }

    /// The warnings a value draws whether it is read or written.
    fn warn<T>(&self, out: &mut Decoded<T, SpdWarning>) {
        if let SpdSource::Reserved(raw) = self.source {
            out.push_warning(SpdWarning::UnknownEnumValue {
                field: "source",
                raw,
            });
        }
        for (field, bytes) in [
            ("vendor_name", &self.vendor_name[..]),
            ("product_description", &self.product_description[..]),
        ] {
            if bytes.iter().any(|b| b & HIGH_BIT != 0) {
                out.push_warning(SpdWarning::HighBitSet { field });
            }
        }
    }
}

/// Warn if `packet`'s 31 bytes do not sum to zero.
pub(crate) fn check_checksum<T>(packet: &[u8; 31], decoded: &mut Decoded<T, SpdWarning>) {
    let expected = crate::checksum::expected_checksum(packet);
    if expected != packet[3] {
        decoded.push_warning(SpdWarning::ChecksumMismatch {
            expected,
            found: packet[3],
        });
    }
}

impl IntoPackets for SpdInfoFrame {
    type Iter = SinglePacketIter;
    type Warning = SpdWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, SpdWarning>, EncodeError> {
        // A reserved code that has a variant of its own would not read back as given.
        if SpdSource::from_code(self.source.code()) != self.source {
            return Err(EncodeError::FieldOutOfRange { field: "source" });
        }
        let mut packet = [0u8; 31];
        packet[0] = crate::decode::type_code::SPD;
        packet[1] = VERSION;
        packet[2] = LENGTH;
        packet[VENDOR_NAME].copy_from_slice(&self.vendor_name);
        packet[PRODUCT_DESCRIPTION].copy_from_slice(&self.product_description);
        packet[SOURCE] = self.source.code();
        // These bytes would be read as AMD's FreeSync data.
        if packet[4..7] == AMD_FREESYNC_OUI {
            return Err(EncodeError::FieldOutOfRange {
                field: "vendor_name",
            });
        }
        packet[3] = crate::checksum::expected_checksum(&packet);

        let mut encoded = Decoded::new(SinglePacketIter::new(packet));
        self.warn(&mut encoded);
        Ok(encoded)
    }
}

#[cfg(test)]
#[path = "spd_tests.rs"]
mod tests;
