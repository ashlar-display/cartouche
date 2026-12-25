//! An extended metadata set: a header and data, over one or more Extended Metadata Packets.

use super::EmpPacket;
use crate::decoded::Decoded;
use crate::encode::IntoPackets;
use crate::error::EncodeError;
use crate::warn::EmpWarning;

// The first packet's body: NVIDIA/open-gpu-kernel-modules@a4b95f6a2db0
// src/common/modeset/timing/nvtiming.h:3895-3952, and CoreELEC/common_drivers@44c281f03228
// drivers/media/vout/hdmitx21/hdmi_tx_infoframe.c:532-544.
/// PB0 bit 7.
const NEW: u8 = 0x80;
/// PB0 bit 6.
const END: u8 = 0x40;
/// PB0 bits 4 and 5, after shifting: the data set type.
const DATA_SET_TYPE_MASK: u8 = 0x03;
const DATA_SET_TYPE_SHIFT: u8 = 4;
/// PB0 bit 3.
const AFR: u8 = 0x08;
/// PB0 bit 2.
const VFR: u8 = 0x04;
/// PB0 bit 1.
const SYNC: u8 = 0x02;
/// PB0 bit 0, reserved.
pub(super) const PB0_RESERVED: (usize, u8) = (0, 0x01);
/// PB1, reserved.
pub(super) const ORGANIZATION_ID_RESERVED: (usize, u8) = (1, 0xFF);
/// Where the flags are in the first body.
const FLAGS: usize = 0;
/// Where the organization ID is. PB1, before it, is zero.
const ORGANIZATION_ID: usize = 2;
/// Where the data set tag is, high byte first.
const DATA_SET_TAG: core::ops::Range<usize> = 3..5;
/// Where the data set length is, high byte first.
pub(super) const DATA_SET_LENGTH: core::ops::Range<usize> = 5..7;
/// Where the data starts in the first body.
pub(super) const FIRST_DATA: usize = 7;
/// Bytes in a packet's body.
pub(super) const BODY_LEN: usize = 28;
/// Data bytes in the first packet.
const FIRST_DATA_LEN: usize = BODY_LEN - FIRST_DATA;
/// The most packets a set has: the sequence index is one byte.
const MAX_PACKETS: usize = 256;
/// The most data bytes a set has.
const MAX_DATA_LEN: usize = FIRST_DATA_LEN + (MAX_PACKETS - 1) * BODY_LEN;

/// How often a data set is sent, and whether it changes.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum DataSetType {
    /// Code 0: periodic pseudo-static.
    #[default]
    PeriodicPseudoStatic,
    /// Code 1: periodic dynamic.
    PeriodicDynamic,
    /// Code 2: unique.
    Unique,
    /// Code 3, with no meaning assigned here.
    Reserved,
}

impl DataSetType {
    /// The type a 2-bit code stands for. Only the low two bits are read.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code & DATA_SET_TYPE_MASK {
            0 => Self::PeriodicPseudoStatic,
            1 => Self::PeriodicDynamic,
            2 => Self::Unique,
            _ => Self::Reserved,
        }
    }

    /// The code sent for this type.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::PeriodicPseudoStatic => 0,
            Self::PeriodicDynamic => 1,
            Self::Unique => 2,
            Self::Reserved => 3,
        }
    }
}

/// The header of an extended metadata set, in the first packet's body.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EmpSetHeader {
    /// `New`.
    pub new: bool,
    /// `End`.
    pub end: bool,
    /// The data set type.
    pub data_set_type: DataSetType,
    /// `AFR`.
    pub afr: bool,
    /// `VFR`.
    pub vfr: bool,
    /// `Sync`.
    pub sync: bool,
    /// Who defines the data set: 0 a vendor, 1 the HDMI specification, 2 CTA, 3 VESA.
    pub organization_id: u8,
    /// Which data set of that organization.
    pub data_set_tag: u16,
}

impl EmpSetHeader {
    /// The header in PB0 to PB6 of a first packet. The length there is not part of it.
    pub(super) fn from_bytes(bytes: [u8; FIRST_DATA]) -> Self {
        let flags = bytes[FLAGS];
        Self {
            new: flags & NEW != 0,
            end: flags & END != 0,
            data_set_type: DataSetType::from_code(flags >> DATA_SET_TYPE_SHIFT),
            afr: flags & AFR != 0,
            vfr: flags & VFR != 0,
            sync: flags & SYNC != 0,
            organization_id: bytes[ORGANIZATION_ID],
            data_set_tag: u16::from_be_bytes([
                bytes[DATA_SET_TAG.start],
                bytes[DATA_SET_TAG.start + 1],
            ]),
        }
    }

    /// PB0 to PB6 of the first packet, for data of `len` bytes.
    pub(super) fn to_bytes(self, len: u16) -> [u8; FIRST_DATA] {
        let mut bytes = [0u8; FIRST_DATA];
        bytes[FLAGS] = self.data_set_type.code() << DATA_SET_TYPE_SHIFT;
        for (set, bit) in [
            (self.new, NEW),
            (self.end, END),
            (self.afr, AFR),
            (self.vfr, VFR),
            (self.sync, SYNC),
        ] {
            if set {
                bytes[FLAGS] |= bit;
            }
        }
        bytes[ORGANIZATION_ID] = self.organization_id;
        bytes[DATA_SET_TAG].copy_from_slice(&self.data_set_tag.to_be_bytes());
        bytes[DATA_SET_LENGTH].copy_from_slice(&len.to_be_bytes());
        bytes
    }
}

/// What the last packet of a set holds after the data.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum EmpPadding {
    /// Zeros, as most senders write.
    #[default]
    Zero,
    /// The bytes at the same places of the packet before, as amdgpu's CVTEM builders leave
    /// them: torvalds/linux@4dce97c6c265
    /// drivers/gpu/drm/amd/display/dc/hpo/dcn401/dcn401_hpo_frl_stream_encoder.c:543-591.
    /// A set of one packet has none before it and is padded with zeros.
    KeepPrevious,
}

/// How [`EmpSet::into_packets_with`] writes what senders disagree on.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct EmpEncodeOptions {
    /// What follows the data in the last packet.
    pub padding: EmpPadding,
}

/// An extended metadata set: its header and its data, which is borrowed.
///
/// The first packet carries the header and 21 data bytes, each later one 28. A set holds up
/// to 7161 bytes; how larger metadata is split is not known from public sources.
///
/// Build one with [`new`](Self::new).
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmpSet<'a> {
    /// The header.
    pub header: EmpSetHeader,
    /// The data. Its length is the set's length field.
    pub data: &'a [u8],
}

impl<'a> EmpSet<'a> {
    /// A set of `data` under `header`.
    #[must_use]
    pub const fn new(header: EmpSetHeader, data: &'a [u8]) -> Self {
        Self { header, data }
    }

    /// [`into_packets`](IntoPackets::into_packets), with `options` for what senders disagree
    /// on.
    ///
    /// # Errors
    ///
    /// [`EncodeError::FieldOutOfRange`] for more than 7161 data bytes.
    pub fn into_packets_with(
        self,
        options: EmpEncodeOptions,
    ) -> Result<Decoded<EmpSetIter<&'a [u8]>, EmpWarning>, EncodeError> {
        EmpSetIter::new(self.header, self.data, options).map(Decoded::new)
    }
}

impl<'a> IntoPackets for EmpSet<'a> {
    type Iter = EmpSetIter<&'a [u8]>;
    type Warning = EmpWarning;

    fn into_packets(self) -> Result<Decoded<Self::Iter, EmpWarning>, EncodeError> {
        self.into_packets_with(EmpEncodeOptions::default())
    }
}

/// The packets of one extended metadata set.
///
/// `D` holds the data: a borrowed slice, or an array for a set of a fixed size.
#[derive(Debug, Clone)]
pub struct EmpSetIter<D> {
    header: [u8; FIRST_DATA],
    data: D,
    padding: EmpPadding,
    /// The next packet's sequence index.
    next: usize,
    packets: usize,
    /// The body of the packet before, which `KeepPrevious` pads with.
    body: [u8; BODY_LEN],
}

impl<D: AsRef<[u8]>> EmpSetIter<D> {
    pub(super) fn new(
        header: EmpSetHeader,
        data: D,
        options: EmpEncodeOptions,
    ) -> Result<Self, EncodeError> {
        let len = data.as_ref().len();
        let too_long = EncodeError::FieldOutOfRange { field: "data" };
        if len > MAX_DATA_LEN {
            return Err(too_long);
        }
        Ok(Self {
            header: header.to_bytes(u16::try_from(len).map_err(|_| too_long)?),
            data,
            padding: options.padding,
            next: 0,
            packets: 1 + len.saturating_sub(FIRST_DATA_LEN).div_ceil(BODY_LEN),
            body: [0; BODY_LEN],
        })
    }
}

impl<D: AsRef<[u8]>> Iterator for EmpSetIter<D> {
    type Item = [u8; 31];

    fn next(&mut self) -> Option<[u8; 31]> {
        if self.next == self.packets {
            return None;
        }
        // Below `MAX_PACKETS`, so it fits.
        let sequence_index = self.next as u8;
        if self.padding == EmpPadding::Zero {
            self.body = [0; BODY_LEN];
        }
        let data = self.data.as_ref();
        let (start, room) = if self.next == 0 {
            self.body[..FIRST_DATA].copy_from_slice(&self.header);
            (0, FIRST_DATA)
        } else {
            (FIRST_DATA_LEN + (self.next - 1) * BODY_LEN, 0)
        };
        let count = data.len().saturating_sub(start).min(BODY_LEN - room);
        self.body[room..room + count].copy_from_slice(&data[start..start + count]);

        self.next += 1;
        let packet = EmpPacket {
            first: sequence_index == 0,
            last: self.next == self.packets,
            sequence_index,
            body: self.body,
        };
        Some(packet.to_bytes())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.packets - self.next;
        (left, Some(left))
    }
}

impl<D: AsRef<[u8]>> ExactSizeIterator for EmpSetIter<D> {}

#[cfg(test)]
#[path = "emp_set_tests.rs"]
mod tests;
