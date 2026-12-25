//! ACP, ISRC1 and ISRC2: packets that describe the content being sent.

use super::BODY_START;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::warn::{AcpWarning, IsrcWarning};

/// The ACP packet's type code.
pub(super) const ACP_TYPE_CODE: u8 = 0x04;
/// The ISRC1 packet's type code.
pub(super) const ISRC1_TYPE_CODE: u8 = 0x05;
/// The ISRC2 packet's type code.
pub(super) const ISRC2_TYPE_CODE: u8 = 0x06;

/// ISRC1's HB1, bits 0 to 2.
const ISRC_STATUS_MASK: u8 = 0x07;
/// ISRC1's HB1, bit 6.
const ISRC_BIT_6: u8 = 0x40;
/// ISRC1's HB1, bit 7.
const ISRC_BIT_7: u8 = 0x80;
/// The code bytes an ISRC packet carries, at the start of its body.
const ISRC_CODE_LEN: usize = 16;

/// Warn for the bytes of `packet` from `from` to the end that are not zero.
fn warn_nonzero<T, W>(
    decoded: &mut Decoded<T, W>,
    packet: &[u8; 31],
    from: usize,
    warning: impl Fn(u8, u8) -> W,
) {
    for (byte, &bits) in packet.iter().enumerate().skip(from) {
        if bits != 0 {
            decoded.push_warning(warning(byte as u8, bits));
        }
    }
}

/// An ACP packet (type 0x04).
///
/// What the type values mean and what each body holds are not known from public sources,
/// so both are carried as they are.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Acp {
    /// The ACP type (HB1).
    pub acp_type: u8,
    /// The body.
    pub data: [u8; 28],
}

impl Acp {
    /// Read an ACP packet. The caller has checked that `packet[0]` is 0x04.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, AcpWarning> {
        let mut data = [0u8; 28];
        data.copy_from_slice(&packet[BODY_START..]);
        let mut decoded = Decoded::new(Self {
            acp_type: packet[1],
            data,
        });
        if packet[2] != 0 {
            decoded.push_warning(AcpWarning::ReservedBitsSet {
                byte: 2,
                bits: packet[2],
            });
        }
        decoded
    }
}

impl IntoPackets for Acp {
    type Iter = SinglePacketIter;
    type Warning = AcpWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, AcpWarning>, EncodeError> {
        let mut packet = [0u8; 31];
        packet[0] = ACP_TYPE_CODE;
        packet[1] = self.acp_type;
        packet[BODY_START..].copy_from_slice(&self.data);
        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}

/// Which bits of ISRC1's HB1 are the valid and continued flags.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum IsrcFlagOrder {
    /// Valid is bit 6 and continued is bit 7, as two public implementations have it.
    #[default]
    ValidBit6,
    /// Continued is bit 6 and valid is bit 7, as one register map has it.
    ValidBit7,
}

impl IsrcFlagOrder {
    /// The masks of the valid and continued flags.
    const fn masks(self) -> (u8, u8) {
        match self {
            Self::ValidBit6 => (ISRC_BIT_6, ISRC_BIT_7),
            Self::ValidBit7 => (ISRC_BIT_7, ISRC_BIT_6),
        }
    }
}

/// An ISRC1 packet (type 0x05): the first half of a UPC, EAN or ISRC code.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Isrc1 {
    /// The status, 3 bits.
    pub status: u8,
    /// The code is valid.
    pub valid: bool,
    /// The code continues in an ISRC2 packet.
    pub continued: bool,
    /// The first 16 bytes of the code.
    pub code: [u8; 16],
    /// Where `valid` and `continued` are in the packet: used when it is read and written.
    pub flag_order: IsrcFlagOrder,
}

impl Isrc1 {
    /// Read an ISRC1 packet with the flags in the given order. The caller has checked that
    /// `packet[0]` is 0x05.
    pub(super) fn decode(
        packet: &[u8; 31],
        flag_order: IsrcFlagOrder,
    ) -> Decoded<Self, IsrcWarning> {
        let hb1 = packet[1];
        let (valid, continued) = flag_order.masks();
        let mut code = [0u8; ISRC_CODE_LEN];
        code.copy_from_slice(&packet[BODY_START..BODY_START + ISRC_CODE_LEN]);
        let mut decoded = Decoded::new(Self {
            status: hb1 & ISRC_STATUS_MASK,
            valid: hb1 & valid != 0,
            continued: hb1 & continued != 0,
            code,
            flag_order,
        });
        let reserved = [
            (1u8, hb1 & !ISRC_STATUS_MASK & !ISRC_BIT_6 & !ISRC_BIT_7),
            (2, packet[2]),
        ];
        for (byte, bits) in reserved {
            if bits != 0 {
                decoded.push_warning(IsrcWarning::ReservedBitsSet { byte, bits });
            }
        }
        warn_nonzero(
            &mut decoded,
            packet,
            BODY_START + ISRC_CODE_LEN,
            |byte, bits| IsrcWarning::ReservedBitsSet { byte, bits },
        );
        decoded
    }
}

impl IntoPackets for Isrc1 {
    type Iter = SinglePacketIter;
    type Warning = IsrcWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, IsrcWarning>, EncodeError> {
        if self.status > ISRC_STATUS_MASK {
            return Err(EncodeError::FieldOutOfRange { field: "status" });
        }
        let (valid, continued) = self.flag_order.masks();
        let mut packet = [0u8; 31];
        packet[0] = ISRC1_TYPE_CODE;
        packet[1] = self.status;
        if self.valid {
            packet[1] |= valid;
        }
        if self.continued {
            packet[1] |= continued;
        }
        packet[BODY_START..BODY_START + ISRC_CODE_LEN].copy_from_slice(&self.code);
        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}

/// An ISRC2 packet (type 0x06): the second half of the code of an [`Isrc1`] packet whose
/// `continued` flag is set.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Isrc2 {
    /// Bytes 16 to 31 of the code.
    pub code: [u8; 16],
}

impl Isrc2 {
    /// Read an ISRC2 packet. The caller has checked that `packet[0]` is 0x06.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, IsrcWarning> {
        let mut code = [0u8; ISRC_CODE_LEN];
        code.copy_from_slice(&packet[BODY_START..BODY_START + ISRC_CODE_LEN]);
        let mut decoded = Decoded::new(Self { code });
        for byte in [1usize, 2] {
            if packet[byte] != 0 {
                decoded.push_warning(IsrcWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits: packet[byte],
                });
            }
        }
        warn_nonzero(
            &mut decoded,
            packet,
            BODY_START + ISRC_CODE_LEN,
            |byte, bits| IsrcWarning::ReservedBitsSet { byte, bits },
        );
        decoded
    }
}

impl IntoPackets for Isrc2 {
    type Iter = SinglePacketIter;
    type Warning = IsrcWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, IsrcWarning>, EncodeError> {
        let mut packet = [0u8; 31];
        packet[0] = ISRC2_TYPE_CODE;
        packet[BODY_START..BODY_START + ISRC_CODE_LEN].copy_from_slice(&self.code);
        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}
