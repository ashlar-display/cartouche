use super::BODY_START;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::EncodeError;
use crate::warn::EmpWarning;

/// The Extended Metadata Packet's type code.
pub(super) const TYPE_CODE: u8 = 0x7F;

// HB1's two flags: torvalds/linux@4dce97c6c265
// drivers/gpu/drm/amd/display/modules/info_packet/info_packet.c:729-731, and
// NVIDIA/open-gpu-kernel-modules@a4b95f6a2db0 src/common/modeset/timing/nvtiming.h:3143-3152.
/// HB1 bit 7: the first packet of a set.
const FIRST: u8 = 0x80;
/// HB1 bit 6: the last packet of a set.
const LAST: u8 = 0x40;
/// HB1 bits 0 to 5, reserved.
const HB1_RESERVED: u8 = 0x3F;

/// One Extended Metadata Packet (type 0x7F).
///
/// An extended metadata set runs over one or more of these, from the packet marked
/// [`first`](Self::first) to the one marked [`last`](Self::last). This is a single packet:
/// its body is carried as it is. It has no length or checksum.
///
/// Build one from its `Default` and assign. The default is marked neither first nor
/// last.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EmpPacket {
    /// The first packet of its set.
    pub first: bool,
    /// The last packet of its set.
    pub last: bool,
    /// HB2: the packet's place in its set, from 0.
    pub sequence_index: u8,
    /// The body.
    pub body: [u8; 28],
}

impl EmpPacket {
    /// Read an Extended Metadata Packet. The caller has checked that `packet[0]` is 0x7F.
    pub(super) fn decode(packet: &[u8; 31]) -> Decoded<Self, EmpWarning> {
        let hb1 = packet[1];
        let mut body = [0u8; 28];
        body.copy_from_slice(&packet[BODY_START..]);
        let mut decoded = Decoded::new(Self {
            first: hb1 & FIRST != 0,
            last: hb1 & LAST != 0,
            sequence_index: packet[2],
            body,
        });
        let reserved = hb1 & HB1_RESERVED;
        if reserved != 0 {
            decoded.push_warning(EmpWarning::ReservedBitsSet {
                byte: 1,
                bits: reserved,
            });
        }
        decoded
    }

    /// The 31 bytes sent for this packet.
    pub(super) fn to_bytes(self) -> [u8; 31] {
        let mut packet = [0u8; 31];
        packet[0] = TYPE_CODE;
        if self.first {
            packet[1] |= FIRST;
        }
        if self.last {
            packet[1] |= LAST;
        }
        packet[2] = self.sequence_index;
        packet[BODY_START..].copy_from_slice(&self.body);
        packet
    }
}

impl IntoPackets for EmpPacket {
    type Iter = SinglePacketIter;
    type Warning = EmpWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, EmpWarning>, EncodeError> {
        Ok(Decoded::new(SinglePacketIter::new(self.to_bytes())))
    }
}
