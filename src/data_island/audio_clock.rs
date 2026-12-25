use super::{BODY_START, SUBPACKET_LEN, differing_subpackets};
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::warn::AudioClockRegenerationWarning;

/// The Audio Clock Regeneration packet's type code.
pub(super) const TYPE_CODE: u8 = 0x01;

/// The largest value CTS and N hold: 20 bits.
const MAX_20_BITS: u32 = 0x000F_FFFF;
/// The bits of SB1 and SB4 that hold bits 16 to 19 of CTS and N.
const TOP_NIBBLE_MASK: u8 = 0x0F;

/// An Audio Clock Regeneration packet (type 0x01).
///
/// The one subpacket is sent four times; decoding reads the first.
///
/// Build one from its `Default` and assign both values: zeros are sent as
/// they are, with no warning.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AudioClockRegeneration {
    /// N, 20 bits.
    pub n: u32,
    /// Cycle Time Stamp, 20 bits.
    pub cts: u32,
}

/// The value of three bytes, high first, of which the first holds only its low nibble.
fn read_20_bits(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([0, bytes[0] & TOP_NIBBLE_MASK, bytes[1], bytes[2]])
}

impl AudioClockRegeneration {
    /// Read an Audio Clock Regeneration packet. The caller has checked that `packet[0]` is
    /// 0x01.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, AudioClockRegenerationWarning> {
        let subpacket = &packet[BODY_START..][..SUBPACKET_LEN];
        let mut decoded = Decoded::new(Self {
            cts: read_20_bits(&subpacket[1..4]),
            n: read_20_bits(&subpacket[4..7]),
        });
        for subpacket in differing_subpackets(packet) {
            decoded.push_warning(AudioClockRegenerationWarning::SubpacketsDiffer { subpacket });
        }
        // HB1, HB2, SB0 and the high nibbles of SB1 and SB4 are zero.
        let reserved = [
            (1, packet[1]),
            (2, packet[2]),
            (BODY_START, subpacket[0]),
            (BODY_START + 1, subpacket[1] & !TOP_NIBBLE_MASK),
            (BODY_START + 4, subpacket[4] & !TOP_NIBBLE_MASK),
        ];
        for (byte, bits) in reserved {
            if bits != 0 {
                decoded.push_warning(AudioClockRegenerationWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }
        decoded
    }
}

impl IntoPackets for AudioClockRegeneration {
    type Iter = SinglePacketIter;
    type Warning = AudioClockRegenerationWarning;

    fn into_packets(
        self,
    ) -> Result<Decoded<SinglePacketIter, AudioClockRegenerationWarning>, EncodeError> {
        if self.cts > MAX_20_BITS {
            return Err(EncodeError::FieldOutOfRange { field: "cts" });
        }
        if self.n > MAX_20_BITS {
            return Err(EncodeError::FieldOutOfRange { field: "n" });
        }

        let mut subpacket = [0u8; SUBPACKET_LEN];
        subpacket[1..4].copy_from_slice(&self.cts.to_be_bytes()[1..]);
        subpacket[4..7].copy_from_slice(&self.n.to_be_bytes()[1..]);

        let mut packet = [0u8; 31];
        packet[0] = TYPE_CODE;
        for copy in packet[BODY_START..].chunks_exact_mut(SUBPACKET_LEN) {
            copy.copy_from_slice(&subpacket);
        }
        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}
