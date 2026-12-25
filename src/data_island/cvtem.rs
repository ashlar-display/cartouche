//! The compressed video transport set: the picture parameter set of Display Stream
//! Compression (DSC) and the timing the compressed stream stands for.

use super::emp_set::EmpSetIter;
use super::{EmpEncodeOptions, EmpSetHeader};
use crate::decoded::Decoded;
use crate::encode::IntoPackets;
use crate::error::{DecodeError, EncodeError};
use crate::warn::EmpWarning;

// The layout: torvalds/linux@4dce97c6c265
// drivers/gpu/drm/amd/display/dc/hpo/dcn401/dcn401_hpo_frl_stream_encoder.c:543-591, and
// CoreELEC/common_drivers@44c281f03228
// drivers/media/vout/hdmitx21/hw/hdmi_tx_pktmgmt.c:289-296.
/// Bytes in a picture parameter set.
const PPS_LEN: usize = 128;
/// The data bytes of the set: the PPS and four 16-bit values.
const DATA_LEN: usize = PPS_LEN + 8;
/// Where each value starts, low byte first.
const HFRONT: usize = PPS_LEN;
const HSYNC: usize = PPS_LEN + 2;
const HBACK: usize = PPS_LEN + 4;
const ACTIVE_BYTES: usize = PPS_LEN + 6;

/// The compressed video transport set (organization ID 1, data set tag 2), six packets.
///
/// The PPS and the number of active bytes are the caller's: resolving compression is not
/// this crate's.
///
/// Build one from its `Default` and assign. The default's PPS is all zeros, and is
/// sent as it is, with no warning.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cvtem {
    /// The picture parameter set.
    #[cfg_attr(feature = "serde", serde(with = "pps_bytes"))]
    pub pps: [u8; 128],
    /// The uncompressed timing's horizontal front porch, in pixels.
    pub horizontal_front_porch: u16,
    /// Its horizontal sync width.
    pub horizontal_sync_width: u16,
    /// Its horizontal back porch.
    pub horizontal_back_porch: u16,
    /// The bytes of compressed video in a line.
    pub active_bytes: u16,
}

impl Default for Cvtem {
    fn default() -> Self {
        Self {
            pps: [0; PPS_LEN],
            horizontal_front_porch: 0,
            horizontal_sync_width: 0,
            horizontal_back_porch: 0,
            active_bytes: 0,
        }
    }
}

impl Cvtem {
    /// The set's organization ID, for telling it from other sets.
    pub const ORGANIZATION_ID: u8 = 1;
    /// Its data set tag.
    pub const DATA_SET_TAG: u16 = 2;

    /// The header most senders give this set: sync and VFR; new and end clear.
    ///
    /// One sender gives organization ID 0, data set tag 0 and new: change the header and
    /// pass it to [`into_packets_with`](Self::into_packets_with).
    #[must_use]
    pub fn header() -> EmpSetHeader {
        EmpSetHeader {
            sync: true,
            vfr: true,
            organization_id: Self::ORGANIZATION_ID,
            data_set_tag: Self::DATA_SET_TAG,
            ..EmpSetHeader::default()
        }
    }

    /// The set's data.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 136] {
        let mut data = [0u8; DATA_LEN];
        data[..PPS_LEN].copy_from_slice(&self.pps);
        for (at, value) in [
            (HFRONT, self.horizontal_front_porch),
            (HSYNC, self.horizontal_sync_width),
            (HBACK, self.horizontal_back_porch),
            (ACTIVE_BYTES, self.active_bytes),
        ] {
            data[at..at + 2].copy_from_slice(&value.to_le_bytes());
        }
        data
    }

    /// Read a set's data.
    ///
    /// # Errors
    ///
    /// [`DecodeError::LengthTooShort`] for fewer than 136 bytes.
    pub fn decode(data: &[u8]) -> Result<Decoded<Self, EmpWarning>, DecodeError> {
        let Some(bytes) = data.first_chunk::<DATA_LEN>() else {
            return Err(DecodeError::LengthTooShort {
                // Under `DATA_LEN`, so it fits.
                length: data.len() as u8,
                needed: DATA_LEN as u8,
            });
        };
        let value = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let mut pps = [0u8; PPS_LEN];
        pps.copy_from_slice(&bytes[..PPS_LEN]);
        let mut decoded = Decoded::new(Self {
            pps,
            horizontal_front_porch: value(HFRONT),
            horizontal_sync_width: value(HSYNC),
            horizontal_back_porch: value(HBACK),
            active_bytes: value(ACTIVE_BYTES),
        });
        if data.len() > DATA_LEN {
            decoded.push_warning(EmpWarning::LongerThanContent { length: data.len() });
        }
        Ok(decoded)
    }

    /// [`into_packets`](IntoPackets::into_packets), with a header of the caller's and
    /// `options` for what senders disagree on.
    ///
    /// # Errors
    ///
    /// None: every value can be written.
    pub fn into_packets_with(
        self,
        header: EmpSetHeader,
        options: EmpEncodeOptions,
    ) -> Result<Decoded<EmpSetIter<[u8; 136]>, EmpWarning>, EncodeError> {
        EmpSetIter::new(header, self.to_bytes(), options).map(Decoded::new)
    }
}

impl IntoPackets for Cvtem {
    type Iter = EmpSetIter<[u8; 136]>;
    type Warning = EmpWarning;

    fn into_packets(self) -> Result<Decoded<Self::Iter, EmpWarning>, EncodeError> {
        self.into_packets_with(Self::header(), EmpEncodeOptions::default())
    }
}

/// Serde has no implementation for an array this long.
#[cfg(feature = "serde")]
mod pps_bytes {
    use super::PPS_LEN;
    use serde::de::{Error, SeqAccess, Visitor};
    use serde::ser::SerializeTuple;
    use serde::{Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(
        pps: &[u8; PPS_LEN],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(PPS_LEN)?;
        for byte in pps {
            tuple.serialize_element(byte)?;
        }
        tuple.end()
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<[u8; PPS_LEN], D::Error> {
        struct Bytes;

        impl<'de> Visitor<'de> for Bytes {
            type Value = [u8; PPS_LEN];

            fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.write_str("128 bytes")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut pps = [0u8; PPS_LEN];
                for (index, byte) in pps.iter_mut().enumerate() {
                    *byte = seq
                        .next_element()?
                        .ok_or_else(|| A::Error::invalid_length(index, &self))?;
                }
                Ok(pps)
            }
        }

        deserializer.deserialize_tuple(PPS_LEN, Bytes)
    }
}

#[cfg(test)]
#[path = "cvtem_tests.rs"]
mod tests;
