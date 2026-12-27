//! HDR10+ and SL-HDR dynamic metadata, as bytes.
//!
//! These codecs read and write the metadata itself. Carrying it to a sink is the job of a
//! packet, which this module does not build.

pub use crate::dynamic_hdr::hdr10plus::{
    ActualPeakLuminance, BezierAnchors, DistributionMaxrgb, HDR10PLUS_APPLICATION_IDENTIFIER,
    HDR10PLUS_COUNTRY_CODE, HDR10PLUS_PROVIDER_CODE, HDR10PLUS_PROVIDER_ORIENTED_CODE,
    Hdr10PlusMetadata, Hdr10PlusOptions, Hdr10PlusRules, Hdr10PlusWindow, Hdr10PlusWindows,
    KneePoint, SaturationWeightLayout, ToneMapping, WindowGeometry, WindowGeometryLayout,
};
pub use crate::dynamic_hdr::slhdr::{
    SLHDR_COUNTRY_CODE, SLHDR_MESSAGE_IDC, SLHDR_PROVIDER_CODE, SlHdrBody, SlHdrMdcvInfo,
    SlHdrMetadata, SlHdrMode0, SlHdrMode1, SlHdrPayload, SlHdrPictureInfo, SlHdrTable15,
    SlHdrTable127,
};
use crate::error::{DecodeError, EncodeError, PayloadFault};
use crate::warn::DynamicHdrWarning;

/// Maximum byte length of HDR10+ or SL-HDR metadata.
///
/// Sized for a worst-case SL-HDR mode-1 + max extension fields populated: approximately 2107 bytes.
pub(crate) const MAX_DYNAMIC_HDR_PAYLOAD: usize = 2200;

/// Bytes that hold any metadata this module writes.
pub const MAX_METADATA_LEN: usize = MAX_DYNAMIC_HDR_PAYLOAD;

/// Copies an encoded `(buffer, length)` to the start of `out`.
fn copy_metadata(
    (buf, len): ([u8; MAX_DYNAMIC_HDR_PAYLOAD], usize),
    out: &mut [u8],
) -> Result<usize, EncodeError> {
    out.get_mut(..len)
        .ok_or(EncodeError::BufferTooSmall { needed: len })?
        .copy_from_slice(&buf[..len]);
    Ok(len)
}

/// MSB-first bit-stream reader.
///
/// Used to parse HDR10+ and SL-HDR payloads, whose fields are bit-packed
/// with no byte alignment.
struct BitReader<'a> {
    data: &'a [u8],
    /// Index of the byte currently being read.
    byte_pos: usize,
    /// Next bit to read within `data[byte_pos]`, counting from the MSB.
    /// 0 = MSB (bit 7), 7 = LSB (bit 0). After bit 7 the reader advances to
    /// the next byte.
    bit_pos: u8,
}
impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Read `bits` bits (1–8) and return them right-aligned in a `u8`.
    fn read_u8(&mut self, bits: u8) -> Result<u8, DecodeError> {
        debug_assert!((1..=8).contains(&bits));
        Ok(self.read_bits(bits)? as u8)
    }

    /// Read `bits` bits (1–16) and return them right-aligned in a `u16`.
    fn read_u16(&mut self, bits: u8) -> Result<u16, DecodeError> {
        debug_assert!((1..=16).contains(&bits));
        Ok(self.read_bits(bits)? as u16)
    }

    /// Read `bits` bits (1–32) and return them right-aligned in a `u32`.
    fn read_u32(&mut self, bits: u8) -> Result<u32, DecodeError> {
        debug_assert!((1..=32).contains(&bits));
        self.read_bits(bits)
    }

    /// Read a single bit as a `bool`.
    fn read_bool(&mut self) -> Result<bool, DecodeError> {
        Ok(self.read_bits(1)? != 0)
    }

    /// Number of bits remaining in the buffer.
    fn remaining_bits(&self) -> usize {
        let remaining_bytes = self.data.len().saturating_sub(self.byte_pos);
        remaining_bytes * 8 - self.bit_pos as usize
    }

    /// Warn about what the metadata read so far leaves over: whole bytes, or set bits in
    /// the last byte's padding. Neither is kept.
    fn warn_unread(mut self, push_warning: &mut dyn FnMut(DynamicHdrWarning)) {
        let remaining = self.remaining_bits();
        // Under eight, so it reads.
        let padding = self.read_bits((remaining % 8) as u8).unwrap_or(0);
        let bytes = remaining / 8;
        if bytes != 0 || padding != 0 {
            push_warning(DynamicHdrWarning::DataNotRead {
                bytes: u16::try_from(bytes).unwrap_or(u16::MAX),
            });
        }
    }

    /// Core read: consumes `n` bits MSB-first and returns them in the low bits of a `u32`.
    fn read_bits(&mut self, mut n: u8) -> Result<u32, DecodeError> {
        if self.remaining_bits() < n as usize {
            return Err(DecodeError::MalformedPayload {
                fault: PayloadFault::TooShort,
            });
        }
        let mut result: u32 = 0;
        while n > 0 {
            // Bits available in the current byte.
            let avail = 8 - self.bit_pos;
            let take = n.min(avail);
            // Shift the current byte so the next `take` bits are at the top,
            // then mask them off.
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (self.data[self.byte_pos] >> shift) & mask;
            // The shift leaves the low `take` bits empty, so the new bits are added.
            result = (result << take) + bits as u32;
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.byte_pos += 1;
                self.bit_pos = 0;
            }
            n -= take;
        }
        Ok(result)
    }
}

/// MSB-first bit-stream writer.
///
/// Packs fields into a fixed-size stack buffer for encoding HDR10+ and SL-HDR
/// payloads. Something that cannot be written is recorded in `error` for the caller
/// to report. Panics on buffer overflow, which values within range cannot reach.
struct BitWriter {
    buf: [u8; MAX_DYNAMIC_HDR_PAYLOAD],
    /// Index of the byte currently being written.
    byte_pos: usize,
    /// Next bit to write within `buf[byte_pos]`, counting from the MSB.
    /// 0 = MSB (bit 7), 7 = LSB (bit 0).
    bit_pos: u8,
    /// The first reason the value being written cannot be.
    error: Option<EncodeError>,
    /// The first thing in it that the standard or a rule does not allow. Kept apart, so that
    /// what cannot be written at all is reported first, wherever each is found.
    outside: Option<EncodeError>,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            buf: [0u8; MAX_DYNAMIC_HDR_PAYLOAD],
            byte_pos: 0,
            bit_pos: 0,
            error: None,
            outside: None,
        }
    }

    /// Record that `field` cannot be written as given.
    fn reject(&mut self, field: &'static str) {
        self.error
            .get_or_insert(EncodeError::FieldOutOfRange { field });
    }

    /// Record that `field` can be written, and that the standard or a rule does not allow
    /// what it holds.
    fn refuse_outside(&mut self, field: &'static str, value: Option<u32>, window: Option<u8>) {
        self.outside.get_or_insert(EncodeError::OutsideStandard {
            field,
            value,
            window,
        });
    }

    /// Why the value is not written, if it is not.
    fn refusal(&mut self) -> Option<EncodeError> {
        self.error.take().or_else(|| self.outside.take())
    }

    /// Reject a table with anything but default entries in `rest`, the part its count
    /// leaves unwritten.
    fn require_empty<T: Default + PartialEq>(&mut self, field: &'static str, rest: &[T]) {
        if rest.iter().any(|entry| *entry != T::default()) {
            self.error
                .get_or_insert(EncodeError::DataBeyondCount { field });
        }
    }

    /// Write a field narrower than its Rust type, rejecting a value wider than `bits`.
    fn write_field(&mut self, field: &'static str, value: u32, bits: u8) {
        if value >> bits != 0 {
            self.reject(field);
        }
        self.write_bits(value, bits);
    }

    /// Write the count of a table of `capacity` entries and return how many to write.
    fn write_count(&mut self, field: &'static str, count: u8, bits: u8, capacity: usize) -> usize {
        if usize::from(count) > capacity {
            self.reject(field);
        }
        self.write_field(field, u32::from(count), bits);
        usize::from(count).min(capacity)
    }

    /// Write `bits` bits (1–8) from the low bits of `value`.
    fn write_u8(&mut self, value: u8, bits: u8) {
        debug_assert!((1..=8).contains(&bits));
        self.write_bits(value as u32, bits);
    }

    /// Write `bits` bits (1–16) from the low bits of `value`.
    fn write_u16(&mut self, value: u16, bits: u8) {
        debug_assert!((1..=16).contains(&bits));
        self.write_bits(value as u32, bits);
    }

    /// Write `bits` bits (1–32) from the low bits of `value`.
    #[cfg(test)]
    fn write_u32(&mut self, value: u32, bits: u8) {
        debug_assert!((1..=32).contains(&bits));
        self.write_bits(value, bits);
    }

    /// Write a single bit.
    fn write_bool(&mut self, value: bool) {
        self.write_bits(value as u32, 1);
    }

    /// Returns the populated slice of the buffer.
    fn finish(self) -> ([u8; MAX_DYNAMIC_HDR_PAYLOAD], usize) {
        let len = if self.bit_pos == 0 {
            self.byte_pos
        } else {
            self.byte_pos + 1
        };
        (self.buf, len)
    }

    /// Core write: places the low `n` bits of `value` into the buffer MSB-first.
    fn write_bits(&mut self, value: u32, mut n: u8) {
        while n > 0 {
            assert!(
                self.byte_pos < MAX_DYNAMIC_HDR_PAYLOAD,
                "BitWriter overflow"
            );
            let avail = 8 - self.bit_pos;
            let take = n.min(avail);
            // Extract the top `take` bits from the remaining `n` bits of value.
            let shift = n - take;
            let bits = ((value >> shift) as u8) & (((1u16 << take) - 1) as u8);
            // Place them at the correct position within the current byte.
            self.buf[self.byte_pos] |= bits << (avail - take);
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.byte_pos += 1;
                self.bit_pos = 0;
            }
            n -= take;
        }
    }
}

mod hdr10plus;
mod slhdr_gamut;
#[cfg(any(feature = "alloc", feature = "std"))]
pub use crate::dynamic_hdr::slhdr::SlHdrExtension;
/// Which values `encode` refuses, beyond what a field's width holds. `decode` warns about
/// the standard's ranges either way.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ValueLimits {
    /// What the format's standard allows and, for HDR10+, a targeted maximum luminance of
    /// at most 10000 cd/m², which is `hdr10plus_tool`'s limit.
    #[default]
    Standard,
    /// Anything its field holds: for passing on content that breaks the standard's ranges,
    /// as some senders' does.
    FieldWidths,
}

pub use crate::dynamic_hdr::slhdr_gamut::{
    MasteringGamut, SlHdrGamutMapping, SlHdrGamutParams, SlHdrOptions, SlHdrRules,
    SlHdrSaturationMapping, SlHdrSaturationRatios,
};

#[cfg(test)]
mod hdr10plus_tests;
mod slhdr;
#[cfg(test)]
mod slhdr_gamut_tests;
#[cfg(test)]
mod tests;
