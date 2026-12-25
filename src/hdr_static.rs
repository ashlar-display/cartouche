/// The static metadata descriptor ID, 3 bits of PB2.
const MAX_DESCRIPTOR_ID: u8 = 0x07;

/// Electro-Optical Transfer Function (EOTF field, PB1 bits 2–0).
///
/// Identifies the transfer function applied to the content. This governs how
/// the sink maps signal values to display luminance.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Eotf {
    /// Traditional gamma, SDR luminance range (EOTF = 0).
    TraditionalGammaSdr,
    /// Traditional gamma, HDR luminance range (EOTF = 1).
    TraditionalGammaHdr,
    /// SMPTE ST 2084 (Perceptual Quantizer / PQ), used for HDR10 (EOTF = 2).
    Pq,
    /// Hybrid Log-Gamma (HLG), ITU-R BT.2100 (EOTF = 3).
    Hlg,
}

/// Type 1 static metadata (SMPTE ST 2086 mastering display metadata).
///
/// Carries the chromaticity coordinates of the mastering display primaries and
/// white point, the mastering display luminance range, and the content light
/// level metadata (MaxCLL / MaxFALL).
///
/// All chromaticity values are in units of 0.00002 (i.e. divide by 50 000 to
/// get CIE 1931 xy). The maximum mastering luminance, MaxCLL and MaxFALL
/// are in cd/m²; the minimum mastering luminance is in units of 0.0001 cd/m².
///
/// The three primaries are in the order of the wire and carry no colour names, because
/// senders disagree on it. Red, green, blue: gamescope 7b1e43e0
/// `src/Backends/DRMBackend.cpp:3653-3658`, `KWin` f9b25151
/// `src/backends/drm/drm_pipeline.cpp:761-765`, Mutter 9214ce77
/// `src/backends/meta-output.c:563-565`. Green, blue, red: `CoreELEC/common_drivers`
/// 44c281f0 `drivers/media/enhancement/amvecm/amcsc.c:977-981`. Which colour a point is
/// shows in its coordinates: [`rgb_primaries`](Self::rgb_primaries).
///
/// Build one from [`new`](Self::new) or `Default` and assign. Values left at zero are sent
/// as zero, with no warning.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StaticMetadataType1 {
    /// The mastering display's three primaries, (x, y) × 50 000 each, in wire order.
    pub display_primaries: [[u16; 2]; 3],
    /// Mastering display white point (x, y) × 50 000.
    pub white_point: [u16; 2],
    /// Maximum mastering display luminance in cd/m².
    pub max_mastering_luminance: u16,
    /// Minimum mastering display luminance in units of 0.0001 cd/m²: 50 is 0.005 cd/m².
    /// torvalds/linux 4dce97c6 `include/uapi/drm/drm_mode.h:1057-1063`, `KWin` f9b25151
    /// `src/backends/drm/drm_pipeline.cpp:769-770`.
    pub min_mastering_luminance: u16,
    /// Maximum Content Light Level (MaxCLL) in cd/m².
    pub max_cll: u16,
    /// Maximum Frame-Average Light Level (MaxFALL) in cd/m².
    pub max_fall: u16,
}

impl StaticMetadataType1 {
    /// Every value zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            display_primaries: [[0; 2]; 3],
            white_point: [0; 2],
            max_mastering_luminance: 0,
            min_mastering_luminance: 0,
            max_cll: 0,
            max_fall: 0,
        }
    }
}

impl Default for StaticMetadataType1 {
    /// The same as [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

/// The three primaries by colour, (x, y) × 50 000 each.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbPrimaries {
    /// The red primary.
    pub red: [u16; 2],
    /// The green primary.
    pub green: [u16; 2],
    /// The blue primary.
    pub blue: [u16; 2],
}

impl StaticMetadataType1 {
    /// Which of [`display_primaries`](Self::display_primaries) is which colour, told from
    /// their coordinates and not from their order: red has the largest x, green the largest
    /// y and blue is the third. This rule is chosen from one reader, `CoreELEC/common_drivers`
    /// 44c281f0 `drivers/media/enhancement/amdolby_vision/amdv.c:9340-9391`, which picks an
    /// index where two points tie and this does not.
    ///
    /// `None` when the coordinates do not say: two points share the largest x or the
    /// largest y, or one point has both, as with metadata left at zero.
    #[must_use]
    pub fn rgb_primaries(&self) -> Option<RgbPrimaries> {
        let points = self.display_primaries;
        // The one point whose coordinate `axis` is above both others.
        let largest = |axis: usize| {
            (0..3).find(|&i| (0..3).all(|j| i == j || points[i][axis] > points[j][axis]))
        };
        let (red, green) = (largest(0)?, largest(1)?);
        (red != green).then(|| RgbPrimaries {
            red: points[red],
            green: points[green],
            blue: points[3 - red - green],
        })
    }
}

/// Static metadata payload, selected by the descriptor ID field (PB2 bits 2–0).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StaticMetadata {
    /// Type 1 descriptor (ID = 0): SMPTE ST 2086 + MaxCLL/MaxFALL.
    Type1(StaticMetadataType1),
    /// An unrecognised descriptor ID.
    ///
    /// `data` carries the raw payload bytes PB3–PB27 verbatim.
    Unknown {
        /// The raw descriptor ID value from PB2 bits 2–0.
        descriptor_id: u8,
        /// The `InfoFrame`'s length, counted from PB1: 2 and the bytes of `data` it covers.
        length: u8,
        /// Raw payload bytes after the descriptor ID (PB3–PB27).
        data: [u8; MAX_METADATA],
    },
}

/// An HDR Static Metadata InfoFrame (CTA-861, type code 0x87).
///
/// Carries the EOTF and the static HDR metadata for the content being
/// transmitted. Required for HDR10 and HLG content.
///
/// Build one with [`new`](Self::new).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HdrStaticInfoFrame {
    /// Electro-optical transfer function (EOTF, PB1 bits 2–0).
    pub eotf: Eotf,
    /// Static metadata payload, identified by the descriptor ID in PB2 bits 2–0.
    pub metadata: StaticMetadata,
}

use crate::decode::MAX_LENGTH;
use crate::decode::type_code;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::DecodeError;
use crate::warn::HdrStaticWarning;

// PB1 the EOTF, PB2 the descriptor ID, data from PB3: torvalds/linux 4dce97c6
// drivers/video/hdmi.c:777-785, Xilinx/embeddedsw 5aebf0de
// .../v_hdmi_common/src/xv_hdmic.c:1401-1409, NVIDIA/open-gpu-kernel-modules a4b95f6a
// src/common/modeset/timing/nvtiming.h:4345-4356.
/// The EOTF, 3 bits of PB1.
const EOTF_MASK: u8 = 0x07;
/// The first reserved bit of PB1 and of PB2, above the 3-bit field in each.
const FIRST_RESERVED_BIT: u8 = 3;
/// Where PB1 and PB2 are in the packet.
const PB1: usize = 4;
const PB2: usize = 5;
/// The bytes the length counts ahead of the metadata: PB1 and PB2.
const BEFORE_METADATA: usize = 2;
/// The bytes from PB3 to PB27.
const MAX_METADATA: usize = 25;
/// The first byte of the metadata, PB3.
const METADATA: usize = 6;
/// The first byte after type-1 metadata, PB27.
const AFTER_TYPE_1: usize = 30;
/// The version every surveyed sender writes.
const VERSION: u8 = 1;
/// The length every surveyed sender writes with a type-1 descriptor: PB1 to PB26.
const TYPE_1_LENGTH: u8 = 26;

impl HdrStaticInfoFrame {
    /// A frame for `eotf` with `metadata`. There is no `Default`: which transfer function
    /// the video has is the caller's to say.
    #[must_use]
    pub const fn new(eotf: Eotf, metadata: StaticMetadata) -> Self {
        Self { eotf, metadata }
    }

    /// Decode an HDR Static Metadata InfoFrame from a 31-byte wire packet.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::Truncated`] if `packet[2] > 27`.
    ///
    /// # Warnings
    ///
    /// The returned [`Decoded`] may carry any of:
    /// - [`HdrStaticWarning::ChecksumMismatch`]
    /// - [`HdrStaticWarning::ReservedFieldNonZero`]
    /// - [`HdrStaticWarning::UnknownEnumValue`]
    /// - [`HdrStaticWarning::UnexpectedHeader`]: a version or length no surveyed sender writes.
    /// - [`HdrStaticWarning::ReservedBitsSet`]: a byte that is not read was not zero.
    pub fn decode(
        packet: &[u8; 31],
    ) -> Result<Decoded<HdrStaticInfoFrame, HdrStaticWarning>, DecodeError> {
        let length = packet[2];
        if length > MAX_LENGTH {
            return Err(DecodeError::Truncated { claimed: length });
        }

        let mut decoded = Decoded::new(HdrStaticInfoFrame {
            eotf: Eotf::TraditionalGammaSdr,
            metadata: StaticMetadata::Unknown {
                descriptor_id: 0,
                length: 0,
                data: [0u8; MAX_METADATA],
            },
        });

        // Checksum verification.
        let total: u8 = packet.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        if total != 0x00 {
            let expected = crate::checksum::expected_checksum(packet);
            decoded.push_warning(HdrStaticWarning::ChecksumMismatch {
                expected,
                found: packet[3],
            });
        }

        // PB1 (byte 4): bits[2:0] = EOTF. PB2 (byte 5): bits[2:0] = descriptor ID.
        for byte in [PB1, PB2] {
            for bit in FIRST_RESERVED_BIT..8 {
                if packet[byte] & (1 << bit) != 0 {
                    decoded.push_warning(HdrStaticWarning::ReservedFieldNonZero {
                        byte: byte as u8,
                        bit,
                    });
                }
            }
        }
        let eotf_raw = packet[PB1] & EOTF_MASK;
        let descriptor_id = packet[PB2] & MAX_DESCRIPTOR_ID;

        decoded.value.eotf = match eotf_raw {
            0 => Eotf::TraditionalGammaSdr,
            1 => Eotf::TraditionalGammaHdr,
            2 => Eotf::Pq,
            3 => Eotf::Hlg,
            _ => {
                decoded.push_warning(HdrStaticWarning::UnknownEnumValue {
                    field: "eotf",
                    raw: eotf_raw,
                });
                Eotf::TraditionalGammaSdr
            }
        };

        // Where the bytes nobody reads start: an unknown descriptor keeps them all.
        let unread = if descriptor_id == 0 {
            AFTER_TYPE_1
        } else {
            PB1 + usize::from(length).max(BEFORE_METADATA)
        };

        // An unknown descriptor's length is not known.
        for (field, found, expected) in [
            ("version", packet[1], packet[1] == VERSION),
            (
                "length",
                length,
                descriptor_id != 0 || length == TYPE_1_LENGTH,
            ),
        ] {
            if !expected {
                decoded.push_warning(HdrStaticWarning::UnexpectedHeader { field, found });
            }
        }

        decoded.value.metadata = match descriptor_id {
            0 => {
                let word = |index: usize| {
                    let at = METADATA + 2 * index;
                    u16::from_le_bytes([packet[at], packet[at + 1]])
                };
                let md = StaticMetadataType1 {
                    display_primaries: [[word(0), word(1)], [word(2), word(3)], [word(4), word(5)]],
                    white_point: [word(6), word(7)],
                    max_mastering_luminance: word(8),
                    min_mastering_luminance: word(9),
                    max_cll: word(10),
                    max_fall: word(11),
                };
                StaticMetadata::Type1(md)
            }
            id => {
                decoded.push_warning(HdrStaticWarning::UnknownEnumValue {
                    field: "static_metadata_descriptor_id",
                    raw: id,
                });
                let mut data = [0u8; MAX_METADATA];
                let covered = usize::from(length).saturating_sub(BEFORE_METADATA);
                data[..covered.min(MAX_METADATA)]
                    .copy_from_slice(&packet[METADATA..][..covered.min(MAX_METADATA)]);
                StaticMetadata::Unknown {
                    descriptor_id: id,
                    length,
                    data,
                }
            }
        };

        // Last, so that they are the first to go where there is room for only a few.
        for (byte, &bits) in packet.iter().enumerate().skip(unread) {
            if bits != 0 {
                decoded.push_warning(HdrStaticWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }

        Ok(decoded)
    }
}

impl IntoPackets for HdrStaticInfoFrame {
    type Iter = SinglePacketIter;
    type Warning = HdrStaticWarning;

    fn into_packets(
        self,
    ) -> Result<
        crate::decoded::Decoded<SinglePacketIter, HdrStaticWarning>,
        crate::error::EncodeError,
    > {
        let eotf_raw: u8 = match self.eotf {
            Eotf::TraditionalGammaSdr => 0,
            Eotf::TraditionalGammaHdr => 1,
            Eotf::Pq => 2,
            Eotf::Hlg => 3,
        };

        let mut packet = [0u8; 31];
        packet[0] = type_code::HDR_STATIC;
        packet[1] = VERSION;
        packet[2] = TYPE_1_LENGTH;
        packet[PB1] = eotf_raw;

        match self.metadata {
            StaticMetadata::Type1(md) => {
                // PB2 is 0, the type-1 descriptor ID.
                let words = [
                    md.display_primaries[0][0],
                    md.display_primaries[0][1],
                    md.display_primaries[1][0],
                    md.display_primaries[1][1],
                    md.display_primaries[2][0],
                    md.display_primaries[2][1],
                    md.white_point[0],
                    md.white_point[1],
                    md.max_mastering_luminance,
                    md.min_mastering_luminance,
                    md.max_cll,
                    md.max_fall,
                ];
                for (bytes, word) in packet[METADATA..].chunks_exact_mut(2).zip(words) {
                    bytes.copy_from_slice(&word.to_le_bytes());
                }
            }
            StaticMetadata::Unknown {
                descriptor_id,
                length,
                data,
            } => {
                // 0 is Type 1, which has a variant of its own.
                if descriptor_id == 0 || descriptor_id > MAX_DESCRIPTOR_ID {
                    return Err(crate::error::EncodeError::FieldOutOfRange {
                        field: "descriptor_id",
                    });
                }
                if length > MAX_LENGTH {
                    return Err(crate::error::EncodeError::FieldOutOfRange { field: "length" });
                }
                let covered = usize::from(length).saturating_sub(BEFORE_METADATA);
                if data.iter().skip(covered).any(|&byte| byte != 0) {
                    return Err(crate::error::EncodeError::DataBeyondCount { field: "data" });
                }
                packet[2] = length;
                packet[PB2] = descriptor_id;
                packet[METADATA..].copy_from_slice(&data);
            }
        }

        packet[3] = crate::checksum::expected_checksum(&packet);

        Ok(crate::decoded::Decoded::new(SinglePacketIter::new(packet)))
    }
}

#[cfg(test)]
#[path = "hdr_static_tests.rs"]
mod tests;
