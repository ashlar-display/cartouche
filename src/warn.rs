/// Warnings produced while decoding an AVI InfoFrame.
///
/// A warning indicates an anomaly in the packet that does not prevent decoding.
/// The frame is returned alongside any warnings; the caller decides how to act
/// on them.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AviWarning {
    /// The packet checksum did not verify.
    ///
    /// `expected` is the checksum byte value that would have made the sum of
    /// all 31 bytes equal zero; `found` is the value actually present in the
    /// packet.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A reserved field was set to a non-zero value.
    ///
    /// `byte` is the zero-indexed byte position within the 31-byte packet;
    /// `bit` is the zero-indexed bit position within that byte.
    ReservedFieldNonZero {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// Zero-indexed bit position within the byte.
        bit: u8,
    },
    /// A field contained a value the standard does not define.
    ///
    /// `field` names the field (e.g. `"colorimetry"`); `raw` is the raw byte
    /// value that was not recognised.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
}

/// Warnings produced while decoding an Audio InfoFrame.
///
/// See [`AviWarning`] for variant documentation — the variants are identical
/// across all per-frame warning types.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A reserved field was set to a non-zero value.
    ReservedFieldNonZero {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// Zero-indexed bit position within the byte.
        bit: u8,
    },
    /// A field contained a value the standard does not define.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
}

/// Warnings produced while decoding an HDR Static Metadata InfoFrame.
///
/// See [`AviWarning`] for variant documentation — the variants are identical
/// across all per-frame warning types.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum HdrStaticWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A reserved field was set to a non-zero value.
    ReservedFieldNonZero {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// Zero-indexed bit position within the byte.
        bit: u8,
    },
    /// A field contained a value the standard does not define.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
}

/// Warnings produced while decoding an HDMI Forum Vendor-Specific InfoFrame.
///
/// See [`AviWarning`] for variant documentation — the variants are identical
/// across all per-frame warning types.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum HdmiForumVsiWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A reserved field was set to a non-zero value.
    ReservedFieldNonZero {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// Zero-indexed bit position within the byte.
        bit: u8,
    },
    /// A field contained a value the standard does not define.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
}

/// Warnings produced while decoding a Dynamic HDR InfoFrame.
///
/// See [`AviWarning`] for variant documentation of the first three variants.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DynamicHdrWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A reserved field was set to a non-zero value.
    ReservedFieldNonZero {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// Zero-indexed bit position within the byte.
        bit: u8,
    },
    /// A field contained a value the standard does not define.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
    /// The chunks of a sequence add up to less than its `total_bytes`, and
    /// [`ShortSequence::Accept`](crate::dynamic_hdr::ShortSequence::Accept) decoded what
    /// arrived.
    BytesShortOfTotal {
        /// The sequence's `total_bytes`.
        expected: u16,
        /// The bytes the chunks add up to.
        received: u16,
    },
    /// The chunks of a sequence add up to more than its `total_bytes`. By default all
    /// of them are given to the format's decoder, and only an `Unknown` frame, with `alloc`,
    /// keeps the extra bytes; see
    /// [`ExcessBytes`](crate::dynamic_hdr::ExcessBytes).
    BytesBeyondTotal {
        /// The sequence's `total_bytes`.
        expected: u16,
        /// The bytes the chunks add up to.
        received: u16,
    },
    /// Data was decoded past but not kept, because this build has no `alloc` to hold it.
    DataNotRetained {
        /// Name of the field.
        field: &'static str,
    },
    /// A packet's `seq_num` field did not equal its position in the slice.
    ///
    /// `index` is the packet's zero-based position in the `packets` slice passed to
    /// [`DynamicHdrInfoFrame::decode_sequence`](crate::dynamic_hdr::DynamicHdrInfoFrame::decode_sequence);
    /// `found` is the `seq_num` value actually present in the packet header.
    OutOfOrderPacket {
        /// Zero-based position of the packet in the sequence slice.
        index: u8,
        /// The `seq_num` value found in the packet header.
        found: u8,
    },
    /// A packet's `total_bytes` field differs from the sequence's: that of the first
    /// packet whose checksum verifies, or of the first packet if none does.
    ///
    /// `total_bytes` must be identical across all packets in a sequence.
    InconsistentTotalBytes {
        /// Zero-based index of the inconsistent packet.
        packet: u8,
        /// The sequence's value.
        expected: u16,
        /// The value found in this packet.
        found: u16,
    },
    /// A packet's `format_id` field differs from the sequence's, chosen as for
    /// `total_bytes`.
    ///
    /// `format_id` must be identical across all packets in a sequence.
    InconsistentFormatId {
        /// Zero-based index of the inconsistent packet.
        packet: u8,
        /// The sequence's value.
        expected: u8,
        /// The value found in this packet.
        found: u8,
    },
}

/// Warnings produced while decoding or encoding a General Control Packet.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GeneralControlWarning {
    /// Both `Set_AVMUTE` and `Clear_AVMUTE` are set.
    BothAvMuteFlags,
    /// A packing phase is given while the colour depth is not indicated, with which
    /// senders give 0.
    PhaseWithoutDepth {
        /// The packing phase.
        phase: u8,
    },
    /// A field contained a value with no meaning assigned here.
    UnknownEnumValue {
        /// Name of the field.
        field: &'static str,
        /// The value.
        raw: u8,
    },
    /// A subpacket differs from the first, which is the one read.
    SubpacketsDiffer {
        /// The subpacket, 1 to 3.
        subpacket: u8,
    },
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet; in the first subpacket for a
        /// body byte.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding an Audio Clock Regeneration packet.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioClockRegenerationWarning {
    /// A subpacket differs from the first, which is the one read.
    SubpacketsDiffer {
        /// The subpacket, 1 to 3.
        subpacket: u8,
    },
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet; in the first subpacket for a
        /// body byte.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding an ACP packet.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AcpWarning {
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding an ISRC1 or ISRC2 packet.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum IsrcWarning {
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding a gamut metadata packet.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GamutMetadataWarning {
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding or encoding a Source Product Description InfoFrame.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpdWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// The frame is longer than its content.
    LongerThanContent {
        /// The value of the `length` field.
        length: u8,
        /// The length the content needs.
        content: u8,
    },
    /// A field contained a value with no meaning assigned here.
    UnknownEnumValue {
        /// Name of the field.
        field: &'static str,
        /// The value.
        raw: u8,
    },
    /// A name has a byte with bit 7 set, which not every reader keeps.
    HighBitSet {
        /// Name of the field.
        field: &'static str,
    },
    /// Bytes after the content were not zero.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits that were set.
        bits: u8,
    },
}

/// Warnings produced while decoding or encoding an HDMI 1.4 Vendor-Specific InfoFrame.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum HdmiVsiWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// The frame is longer than its content.
    LongerThanContent {
        /// The value of the `length` field.
        length: u8,
        /// The length the content needs.
        content: u8,
    },
    /// A field contained a value with no meaning assigned here.
    UnknownEnumValue {
        /// Name of the field.
        field: &'static str,
        /// The value.
        raw: u8,
    },
    /// Reserved bits, or bytes after the content, were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits that were set.
        bits: u8,
    },
}

/// A warning produced by the top-level [`decode`](crate::decode) function.
///
/// When decoding a single packet without knowing its type in advance, the
/// top-level dispatch returns this unified warning type. Each variant wraps
/// the corresponding per-frame warning; match on the variant to obtain the
/// inner type.
///
/// Callers that decode a specific InfoFrame type directly (e.g.
/// [`AviInfoFrame::decode`](crate::avi::AviInfoFrame::decode)) receive the
/// per-frame warning type and do not need this wrapper.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// A warning from decoding an AVI InfoFrame.
    Avi(AviWarning),
    /// A warning from decoding an Audio InfoFrame.
    Audio(AudioWarning),
    /// A warning from decoding a Source Product Description InfoFrame.
    Spd(SpdWarning),
    /// A warning from decoding an HDR Static Metadata InfoFrame.
    HdrStatic(HdrStaticWarning),
    /// A warning from decoding an HDMI Forum Vendor-Specific InfoFrame.
    HdmiForumVsi(HdmiForumVsiWarning),
    /// A warning from decoding an HDMI 1.4 Vendor-Specific InfoFrame.
    HdmiVsi(HdmiVsiWarning),
    /// A warning from decoding a Dynamic HDR InfoFrame.
    DynamicHdr(DynamicHdrWarning),
    /// A warning from decoding a General Control Packet.
    GeneralControl(GeneralControlWarning),
    /// A warning from decoding an Audio Clock Regeneration packet.
    AudioClockRegeneration(AudioClockRegenerationWarning),
    /// A warning from decoding an ACP packet.
    Acp(AcpWarning),
    /// A warning from decoding an ISRC1 or ISRC2 packet.
    Isrc(IsrcWarning),
    /// A warning from decoding a gamut metadata packet.
    GamutMetadata(GamutMetadataWarning),
}
