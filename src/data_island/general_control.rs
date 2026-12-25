use super::{BODY_START, SUBPACKET_LEN, differing_subpackets};
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::warn::GeneralControlWarning;

/// The General Control Packet's type code.
pub(super) const TYPE_CODE: u8 = 0x03;

/// SB0, bit 0.
const SET_AVMUTE: u8 = 0x01;
/// SB0, bit 4.
const CLEAR_AVMUTE: u8 = 0x10;
/// SB1, bits 0 to 3: the colour depth code.
const COLOR_DEPTH_MASK: u8 = 0x0F;
/// SB1, bits 4 to 7: the pixel packing phase.
const PACKING_PHASE_SHIFT: u8 = 4;
/// SB2, bit 0.
const DEFAULT_PHASE: u8 = 0x01;
/// The highest packing phase with a meaning.
const LAST_PACKING_PHASE: u8 = 3;
/// The largest value a 4-bit field holds.
const NIBBLE_MAX: u8 = 0x0F;

/// The colour depth code of a General Control Packet.
///
/// Senders use both "not indicated" and 24-bit for 24 bits per pixel, so the two are kept
/// apart here; [`bits_per_pixel`](Self::bits_per_pixel) reads both as 24.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum GcpColorDepth {
    /// Code 0.
    #[default]
    NotIndicated,
    /// Code 4: 24 bits per pixel.
    Bits24,
    /// Code 5: 30 bits per pixel.
    Bits30,
    /// Code 6: 36 bits per pixel.
    Bits36,
    /// Code 7: 48 bits per pixel.
    Bits48,
    /// A code with no meaning assigned here.
    Reserved(u8),
}

impl GcpColorDepth {
    /// The depth a 4-bit code stands for.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::NotIndicated,
            4 => Self::Bits24,
            5 => Self::Bits30,
            6 => Self::Bits36,
            7 => Self::Bits48,
            other => Self::Reserved(other),
        }
    }

    /// The code sent for this depth.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::NotIndicated => 0,
            Self::Bits24 => 4,
            Self::Bits30 => 5,
            Self::Bits36 => 6,
            Self::Bits48 => 7,
            Self::Reserved(code) => code,
        }
    }

    /// Bits per pixel, or `None` for a reserved code.
    #[must_use]
    pub const fn bits_per_pixel(self) -> Option<u8> {
        match self {
            Self::NotIndicated | Self::Bits24 => Some(24),
            Self::Bits30 => Some(30),
            Self::Bits36 => Some(36),
            Self::Bits48 => Some(48),
            Self::Reserved(_) => None,
        }
    }
}

/// A General Control Packet (type 0x03): AVMUTE and the deep colour state.
///
/// The one subpacket is sent four times; decoding reads the first.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct GeneralControl {
    /// `Set_AVMUTE`.
    pub set_avmute: bool,
    /// `Clear_AVMUTE`.
    pub clear_avmute: bool,
    /// The colour depth.
    pub color_depth: GcpColorDepth,
    /// The pixel packing phase, 4 bits: 0 is phase 4, and 1 to 3 are phases 1 to 3.
    pub packing_phase: u8,
    /// `Default_Phase`.
    pub default_phase: bool,
}

impl GeneralControl {
    /// Read a General Control Packet. The caller has checked that `packet[0]` is 0x03.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, GeneralControlWarning> {
        let subpacket = &packet[BODY_START..][..SUBPACKET_LEN];
        let (sb0, sb1, sb2) = (subpacket[0], subpacket[1], subpacket[2]);
        let value = Self {
            set_avmute: sb0 & SET_AVMUTE != 0,
            clear_avmute: sb0 & CLEAR_AVMUTE != 0,
            color_depth: GcpColorDepth::from_code(sb1 & COLOR_DEPTH_MASK),
            packing_phase: sb1 >> PACKING_PHASE_SHIFT,
            default_phase: sb2 & DEFAULT_PHASE != 0,
        };
        let mut decoded = Decoded::new(value);

        // The anomalies that matter most come first: without `alloc` only eight are kept.
        value.warn(&mut decoded);
        for subpacket in differing_subpackets(packet) {
            decoded.push_warning(GeneralControlWarning::SubpacketsDiffer { subpacket });
        }

        // HB1, HB2, the unused bits of SB0 and SB2, and SB3 to SB6 are zero.
        let reserved = [
            (1, packet[1]),
            (2, packet[2]),
            (BODY_START, sb0 & !SET_AVMUTE & !CLEAR_AVMUTE),
            (BODY_START + 2, sb2 & !DEFAULT_PHASE),
        ];
        let rest = (3..SUBPACKET_LEN).map(|k| (BODY_START + k, subpacket[k]));
        for (byte, bits) in reserved.into_iter().chain(rest) {
            if bits != 0 {
                decoded.push_warning(GeneralControlWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }
        decoded
    }

    /// The warnings a value draws whether it is read or written.
    fn warn<T>(&self, out: &mut Decoded<T, GeneralControlWarning>) {
        if self.set_avmute && self.clear_avmute {
            out.push_warning(GeneralControlWarning::BothAvMuteFlags);
        }
        if let GcpColorDepth::Reserved(raw) = self.color_depth {
            out.push_warning(GeneralControlWarning::UnknownEnumValue {
                field: "color_depth",
                raw,
            });
        }
        if self.color_depth == GcpColorDepth::NotIndicated && self.packing_phase != 0 {
            out.push_warning(GeneralControlWarning::PhaseWithoutDepth {
                phase: self.packing_phase,
            });
        }
        if self.packing_phase > LAST_PACKING_PHASE {
            out.push_warning(GeneralControlWarning::UnknownEnumValue {
                field: "packing_phase",
                raw: self.packing_phase,
            });
        }
    }
}

impl IntoPackets for GeneralControl {
    type Iter = SinglePacketIter;
    type Warning = GeneralControlWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, GeneralControlWarning>, EncodeError> {
        let code = self.color_depth.code();
        // A reserved code that has a variant of its own would not read back as given.
        if code > NIBBLE_MAX || GcpColorDepth::from_code(code) != self.color_depth {
            return Err(EncodeError::FieldOutOfRange {
                field: "color_depth",
            });
        }
        if self.packing_phase > NIBBLE_MAX {
            return Err(EncodeError::FieldOutOfRange {
                field: "packing_phase",
            });
        }

        let mut subpacket = [0u8; SUBPACKET_LEN];
        if self.set_avmute {
            subpacket[0] |= SET_AVMUTE;
        }
        if self.clear_avmute {
            subpacket[0] |= CLEAR_AVMUTE;
        }
        // The two fields do not overlap, and both were checked above.
        subpacket[1] = code + (self.packing_phase << PACKING_PHASE_SHIFT);
        if self.default_phase {
            subpacket[2] = DEFAULT_PHASE;
        }

        let mut packet = [0u8; 31];
        packet[0] = TYPE_CODE;
        for copy in packet[BODY_START..].chunks_exact_mut(SUBPACKET_LEN) {
            copy.copy_from_slice(&subpacket);
        }

        let mut encoded = Decoded::new(SinglePacketIter::new(packet));
        self.warn(&mut encoded);
        Ok(encoded)
    }
}
