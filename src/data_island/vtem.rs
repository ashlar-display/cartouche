//! The video timing set: variable refresh rate (VRR) and quick media switching (QMS).

use super::emp_set::{DATA_SET_LENGTH, FIRST_DATA, ORGANIZATION_ID_RESERVED, PB0_RESERVED};
use super::{BODY_START, EmpPacket, EmpSetHeader};
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::{DecodeError, EncodeError};
use crate::warn::EmpWarning;

// The fields: torvalds/linux@4dce97c6c265
// drivers/gpu/drm/amd/display/modules/info_packet/info_packet.c:103-120 and 723-754;
// NVIDIA/open-gpu-kernel-modules@a4b95f6a2db0 src/common/modeset/timing/nvt_edidext_861.c:3070-3099;
// CoreELEC/common_drivers@44c281f03228 drivers/media/vout/hdmitx21/hdmi_tx_vrr.c:910-1034.
/// MD0 bit 0.
const VRR_ENABLE: u8 = 0x01;
/// MD0 bit 1.
const M_CONST: u8 = 0x02;
/// MD0 bit 2.
const QMS_ENABLE: u8 = 0x04;
/// MD0 bit 3, reserved.
const MD0_RESERVED: u8 = 0x08;
/// MD0 bits 4 to 7, after shifting: the FVA factor less one.
const FVA_SHIFT: u8 = 4;
/// MD2 bits 0 and 1: bits 8 and 9 of the base refresh rate.
const REFRESH_HIGH_MASK: u8 = 0x03;
/// MD2 bit 2.
const REDUCED_BLANKING: u8 = 0x04;
/// MD2 bits 3 to 7, after shifting.
const TRANSFER_RATE_SHIFT: u8 = 3;

/// The data bytes of a set with a feature on.
const DATA_LEN: usize = 4;
const MAX_FVA_FACTOR: u8 = 16;
const MAX_REFRESH_RATE: u16 = 0x03FF;
const MAX_TRANSFER_RATE: u8 = 0x1F;

/// A video timing set as its packet has it, from [`Vtem::decode_packet`].
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct VtemPacket {
    /// The set's header.
    pub header: EmpSetHeader,
    /// The fields in the data bytes, whatever the length says.
    pub vtem: Vtem,
    /// The length field: 0 says that nothing is on.
    pub length: u16,
}

/// When the set gives its length as 0, to say that nothing is on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum VtemEmptyWhen {
    /// VRR, QMS and FVA are all off.
    #[default]
    NoFeature,
    /// Every field is off or zero, the base timing included: Xilinx/embeddedsw@5aebf0defbcc
    /// XilinxProcessorIPLib/drivers/v_hdmitx1/src/xv_hdmitx1.c:3089-3095.
    AllZero,
}

/// How [`Vtem::into_packets_with`] writes what senders disagree on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct VtemEncodeOptions {
    /// When the set's length is 0.
    pub empty_when: VtemEmptyWhen,
}

/// The video timing set (organization ID 1, data set tag 1), one packet.
///
/// Which values to send, and when, is the caller's: senders differ on whether `m_const` is
/// set for VRR, and on when the base timing is filled. `m_const` clear in a VRR set, and
/// the base timing of the current mode, filled whatever the mode, is what most send.
///
/// The base timing is written into the packet even when the set's length is 0.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Vtem {
    /// Variable refresh rate is on.
    pub vrr_enable: bool,
    /// `M_CONST`.
    pub m_const: bool,
    /// Quick media switching is on.
    pub qms_enable: bool,
    /// The fast vactive factor, 1 to 16; 1 is off.
    pub fva_factor: u8,
    /// The base mode's vertical front porch, in lines.
    pub base_vertical_front_porch: u8,
    /// The base mode has reduced blanking. Senders leave it clear.
    pub reduced_blanking: bool,
    /// The base mode's refresh rate in hertz, 10 bits.
    pub base_refresh_rate: u16,
    /// The rate QMS goes to next, as a 5-bit code. What the codes stand for is known from
    /// one sender only, so it is not interpreted.
    pub next_transfer_rate: u8,
}

impl Default for Vtem {
    /// Everything off.
    fn default() -> Self {
        Self {
            vrr_enable: false,
            m_const: false,
            qms_enable: false,
            fva_factor: 1,
            base_vertical_front_porch: 0,
            reduced_blanking: false,
            base_refresh_rate: 0,
            next_transfer_rate: 0,
        }
    }
}

impl Vtem {
    /// The set's organization ID, for telling it from other sets.
    pub const ORGANIZATION_ID: u8 = 1;
    /// Its data set tag.
    pub const DATA_SET_TAG: u16 = 1;

    /// The header most senders give this set: VFR; sync for QMS only; new and end clear.
    ///
    /// Senders differ on new, end, and the sync of the set that turns VRR off: change the
    /// header and pass it to [`into_packets_with`](Self::into_packets_with).
    #[must_use]
    pub fn header(&self) -> EmpSetHeader {
        EmpSetHeader {
            vfr: true,
            sync: self.qms_enable,
            organization_id: Self::ORGANIZATION_ID,
            data_set_tag: Self::DATA_SET_TAG,
            ..EmpSetHeader::default()
        }
    }

    /// Read a set's data: 4 bytes, or none when nothing is on.
    ///
    /// A set of length 0 reads as [`Vtem::default`]. Most senders write the base timing into
    /// the packet of such a set all the same, past the length, where
    /// [`decode_packet`](Self::decode_packet) reads it. An
    /// [`EmpAssembler`](super::EmpAssembler) warns of those bytes and does not keep them.
    ///
    /// # Errors
    ///
    /// [`DecodeError::LengthTooShort`] for 1 to 3 bytes.
    pub fn decode(data: &[u8]) -> Result<Decoded<Self, EmpWarning>, DecodeError> {
        if data.is_empty() {
            return Ok(Decoded::new(Self::default()));
        }
        let Some(&[md0, porch, md2, md3]) = data.first_chunk::<DATA_LEN>() else {
            return Err(DecodeError::LengthTooShort {
                // Under `DATA_LEN`, so it fits.
                length: data.len() as u8,
                needed: DATA_LEN as u8,
            });
        };
        let value = Self {
            vrr_enable: md0 & VRR_ENABLE != 0,
            m_const: md0 & M_CONST != 0,
            qms_enable: md0 & QMS_ENABLE != 0,
            fva_factor: (md0 >> FVA_SHIFT) + 1,
            base_vertical_front_porch: porch,
            reduced_blanking: md2 & REDUCED_BLANKING != 0,
            base_refresh_rate: u16::from_be_bytes([md2 & REFRESH_HIGH_MASK, md3]),
            next_transfer_rate: md2 >> TRANSFER_RATE_SHIFT,
        };
        let mut decoded = Decoded::new(value);
        value.warn_of_combinations(&mut decoded);
        if md0 & MD0_RESERVED != 0 {
            decoded.push_warning(EmpWarning::ReservedDataBitsSet {
                index: 0,
                bits: MD0_RESERVED,
            });
        }
        if data.len() > DATA_LEN {
            decoded.push_warning(EmpWarning::LongerThanContent { length: data.len() });
        }
        Ok(decoded)
    }

    /// The set's 4 data bytes, for hardware that builds the packet itself. The length to
    /// give with them is [`data_len`](Self::data_len).
    ///
    /// # Errors
    ///
    /// [`EncodeError::FieldOutOfRange`] for an FVA factor outside 1 to 16, a base refresh
    /// rate over 1023 or a transfer rate code over 31.
    pub fn to_bytes(&self) -> Result<[u8; 4], EncodeError> {
        for (out_of_range, field) in [
            (
                !(1..=MAX_FVA_FACTOR).contains(&self.fva_factor),
                "fva_factor",
            ),
            (
                self.base_refresh_rate > MAX_REFRESH_RATE,
                "base_refresh_rate",
            ),
            (
                self.next_transfer_rate > MAX_TRANSFER_RATE,
                "next_transfer_rate",
            ),
        ] {
            if out_of_range {
                return Err(EncodeError::FieldOutOfRange { field });
            }
        }

        let [refresh_high, refresh_low] = self.base_refresh_rate.to_be_bytes();
        let mut md0 = (self.fva_factor - 1) << FVA_SHIFT;
        for (set, bit) in [
            (self.vrr_enable, VRR_ENABLE),
            (self.m_const, M_CONST),
            (self.qms_enable, QMS_ENABLE),
        ] {
            if set {
                md0 |= bit;
            }
        }
        // The two do not overlap, and both were checked above.
        let mut md2 = refresh_high + (self.next_transfer_rate << TRANSFER_RATE_SHIFT);
        if self.reduced_blanking {
            md2 |= REDUCED_BLANKING;
        }
        Ok([md0, self.base_vertical_front_porch, md2, refresh_low])
    }

    /// The set's length field: 4, or 0 to say that nothing is on.
    #[must_use]
    pub fn data_len(&self, options: VtemEncodeOptions) -> usize {
        let no_feature = !self.vrr_enable && !self.qms_enable && self.fva_factor == 1;
        let empty = match options.empty_when {
            VtemEmptyWhen::NoFeature => no_feature,
            VtemEmptyWhen::AllZero => {
                no_feature
                    && !self.m_const
                    && self.base_vertical_front_porch == 0
                    && !self.reduced_blanking
                    && self.base_refresh_rate == 0
                    && self.next_transfer_rate == 0
            }
        };
        if empty { 0 } else { DATA_LEN }
    }

    /// Read a video timing set from its one packet, with its header and length: the way to
    /// have the base timing of a set of length 0.
    ///
    /// `None` when the packet is not a video timing set: not both first and last, or of
    /// another organization ID or data set tag.
    ///
    /// # Errors
    ///
    /// [`DecodeError::LengthTooShort`] for a length of 1 to 3.
    pub fn decode_packet(
        packet: &EmpPacket,
    ) -> Result<Option<Decoded<VtemPacket, EmpWarning>>, DecodeError> {
        let mut bytes = [0u8; FIRST_DATA];
        bytes.copy_from_slice(&packet.body[..FIRST_DATA]);
        let header = EmpSetHeader::from_bytes(bytes);
        if !packet.first
            || !packet.last
            || header.organization_id != Self::ORGANIZATION_ID
            || header.data_set_tag != Self::DATA_SET_TAG
        {
            return Ok(None);
        }
        let length = usize::from(u16::from_be_bytes([
            bytes[DATA_SET_LENGTH.start],
            bytes[DATA_SET_LENGTH.start + 1],
        ]));
        // The four bytes are read whatever a length of 0 says.
        let data = &packet.body[FIRST_DATA..];
        let read = if length == 0 {
            DATA_LEN
        } else {
            length.min(DATA_LEN)
        };
        let decoded = Self::decode(&data[..read])?;
        // Read from two bytes, so it fits.
        let field = length as u16;
        let mut decoded = decoded.wrap(
            |vtem| VtemPacket {
                header,
                vtem,
                length: field,
            },
            |warning| warning,
        );
        let value = decoded.value.vtem;
        if length == 0 && (value.vrr_enable || value.qms_enable || value.fva_factor > 1) {
            decoded.push_warning(EmpWarning::FeatureInEmptySet);
        }
        if length > DATA_LEN {
            decoded.push_warning(EmpWarning::LongerThanContent { length });
        }
        // What an assembler would refuse: more data than one packet holds, or an index.
        if length > data.len() {
            decoded.push_warning(EmpWarning::Incomplete {
                length: field,
                received: data.len() as u16,
            });
        }
        if packet.sequence_index != 0 {
            decoded.push_warning(EmpWarning::OutOfOrder {
                expected: 0,
                found: packet.sequence_index,
                count: 1,
            });
        }
        // The base timing is expected past a length of 0; nothing else is.
        if data
            .iter()
            .skip(length.max(DATA_LEN))
            .any(|&byte| byte != 0)
        {
            decoded.push_warning(EmpWarning::DataAfterLength);
        }
        for (index, mask) in [PB0_RESERVED, ORGANIZATION_ID_RESERVED] {
            let bits = bytes[index] & mask;
            if bits != 0 {
                decoded.push_warning(EmpWarning::ReservedBitsSet {
                    byte: (BODY_START + index) as u8,
                    bits,
                });
            }
        }
        Ok(Some(decoded))
    }

    /// [`into_packets`](IntoPackets::into_packets), with a header of the caller's and
    /// `options` for what senders disagree on.
    ///
    /// # Errors
    ///
    /// [`EncodeError::FieldOutOfRange`] for an FVA factor outside 1 to 16, a base refresh
    /// rate over 1023 or a transfer rate code over 31.
    pub fn into_packets_with(
        self,
        header: EmpSetHeader,
        options: VtemEncodeOptions,
    ) -> Result<Decoded<SinglePacketIter, EmpWarning>, EncodeError> {
        let data = self.to_bytes()?;
        // 0 or 4.
        let length = self.data_len(options) as u16;

        let mut body = [0u8; 28];
        body[..FIRST_DATA].copy_from_slice(&header.to_bytes(length));
        body[FIRST_DATA..][..DATA_LEN].copy_from_slice(&data);
        let packet = EmpPacket {
            first: true,
            last: true,
            sequence_index: 0,
            body,
        };
        let mut decoded = Decoded::new(SinglePacketIter::new(packet.to_bytes()));
        self.warn_of_combinations(&mut decoded);
        Ok(decoded)
    }

    /// Warn of features no sender turns on together.
    fn warn_of_combinations<T>(&self, decoded: &mut Decoded<T, EmpWarning>) {
        if self.qms_enable && self.vrr_enable {
            decoded.push_warning(EmpWarning::VrrWithQms);
        }
        if self.qms_enable && self.fva_factor > 1 {
            decoded.push_warning(EmpWarning::FvaWithQms);
        }
    }
}

impl IntoPackets for Vtem {
    type Iter = SinglePacketIter;
    type Warning = EmpWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, EmpWarning>, EncodeError> {
        self.into_packets_with(self.header(), VtemEncodeOptions::default())
    }
}

#[cfg(test)]
#[path = "vtem_tests.rs"]
mod tests;
