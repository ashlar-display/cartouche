use super::BODY_START;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::warn::GamutMetadataWarning;

/// The gamut metadata packet's type code.
pub(super) const TYPE_CODE: u8 = 0x0A;

/// HB1 bits 0 to 3 and HB2 bits 0 to 3: a sequence number.
const SEQ_NUM_MASK: u8 = 0x0F;
/// HB1 bits 4 to 6, after shifting.
const PROFILE_MASK: u8 = 0x07;
const PROFILE_SHIFT: u8 = 4;
/// HB1 bit 7.
const NEXT_FIELD: u8 = 0x80;
/// HB2 bits 4 and 5, after shifting.
const PACKET_SEQUENCE_MASK: u8 = 0x03;
const PACKET_SEQUENCE_SHIFT: u8 = 4;
/// HB2 bit 6, which has no meaning.
const HB2_RESERVED: u8 = 0x40;
/// HB2 bit 7.
const NO_CURRENT_GBD: u8 = 0x80;

/// A gamut metadata packet (type 0x0A).
///
/// The header's fields are typed. The body is carried as it is: which profiles give it a
/// length and checksum, and how the boundary data is laid out, are not known from two
/// public sources.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct GamutMetadata {
    /// The gamut sequence number the metadata applies to, 4 bits.
    pub affected_gamut_seq_num: u8,
    /// The gamut boundary description profile, 3 bits.
    pub gbd_profile: u8,
    /// `Next_Field`.
    pub next_field: bool,
    /// The gamut sequence number of the current field, 4 bits.
    pub current_gamut_seq_num: u8,
    /// Where this packet is in a metadata spread over several, 2 bits.
    pub packet_sequence: u8,
    /// `No_Current_GBD`.
    pub no_current_gbd: bool,
    /// The body.
    pub data: [u8; 28],
}

impl GamutMetadata {
    /// Read a gamut metadata packet. The caller has checked that `packet[0]` is 0x0A.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, GamutMetadataWarning> {
        let (hb1, hb2) = (packet[1], packet[2]);
        let mut data = [0u8; 28];
        data.copy_from_slice(&packet[BODY_START..]);
        let mut decoded = Decoded::new(Self {
            affected_gamut_seq_num: hb1 & SEQ_NUM_MASK,
            gbd_profile: (hb1 >> PROFILE_SHIFT) & PROFILE_MASK,
            next_field: hb1 & NEXT_FIELD != 0,
            current_gamut_seq_num: hb2 & SEQ_NUM_MASK,
            packet_sequence: (hb2 >> PACKET_SEQUENCE_SHIFT) & PACKET_SEQUENCE_MASK,
            no_current_gbd: hb2 & NO_CURRENT_GBD != 0,
            data,
        });
        if hb2 & HB2_RESERVED != 0 {
            decoded.push_warning(GamutMetadataWarning::ReservedBitsSet {
                byte: 2,
                bits: HB2_RESERVED,
            });
        }
        decoded
    }
}

impl IntoPackets for GamutMetadata {
    type Iter = SinglePacketIter;
    type Warning = GamutMetadataWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, GamutMetadataWarning>, EncodeError> {
        for (value, max, field) in [
            (
                self.affected_gamut_seq_num,
                SEQ_NUM_MASK,
                "affected_gamut_seq_num",
            ),
            (self.gbd_profile, PROFILE_MASK, "gbd_profile"),
            (
                self.current_gamut_seq_num,
                SEQ_NUM_MASK,
                "current_gamut_seq_num",
            ),
            (
                self.packet_sequence,
                PACKET_SEQUENCE_MASK,
                "packet_sequence",
            ),
        ] {
            if value > max {
                return Err(EncodeError::FieldOutOfRange { field });
            }
        }

        let mut packet = [0u8; 31];
        packet[0] = TYPE_CODE;
        // The fields of each byte do not overlap, and all were checked above.
        packet[1] = self.affected_gamut_seq_num + (self.gbd_profile << PROFILE_SHIFT);
        if self.next_field {
            packet[1] |= NEXT_FIELD;
        }
        packet[2] = self.current_gamut_seq_num + (self.packet_sequence << PACKET_SEQUENCE_SHIFT);
        if self.no_current_gbd {
            packet[2] |= NO_CURRENT_GBD;
        }
        packet[BODY_START..].copy_from_slice(&self.data);
        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}
