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
    /// A byte the decoder does not read was not zero, so what it holds is not in the
    /// decoded frame.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits set.
        bits: u8,
    },
    /// The version or length is one that no surveyed sender writes. The frame is decoded
    /// all the same.
    UnexpectedHeader {
        /// `"version"` or `"length"`.
        field: &'static str,
        /// The byte found.
        found: u8,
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
    /// A byte the decoder does not read was not zero, so what it holds is not in the
    /// decoded frame.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits set.
        bits: u8,
    },
    /// The version or length is one that no surveyed sender writes. The frame is decoded
    /// all the same.
    UnexpectedHeader {
        /// `"version"` or `"length"`.
        field: &'static str,
        /// The byte found.
        found: u8,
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
    /// A byte the decoder does not read was not zero, so what it holds is not in the
    /// decoded frame.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits set.
        bits: u8,
    },
    /// The version or length is one that no surveyed sender writes. The frame is decoded
    /// all the same.
    UnexpectedHeader {
        /// `"version"` or `"length"`.
        field: &'static str,
        /// The byte found.
        found: u8,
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
    /// A byte the decoder does not read was not zero, so what it holds is not in the
    /// decoded frame.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The bits set.
        bits: u8,
    },
    /// The header version, the version byte or the length is one that no surveyed sender
    /// writes. The frame is decoded all the same.
    UnexpectedHeader {
        /// `"version"`, `"data_version"` or `"length"`.
        field: &'static str,
        /// The byte found.
        found: u8,
    },
}

/// Warnings produced while decoding HDR10+ or SL-HDR metadata.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DynamicHdrWarning {
    /// A field contained a value the standard does not define.
    UnknownEnumValue {
        /// Name of the field that contained the unrecognised value.
        field: &'static str,
        /// The raw byte value that was not recognised.
        raw: u8,
    },
    /// An identifying header field does not hold the value its format gives it.
    UnexpectedHeader {
        /// Name of the field.
        field: &'static str,
        /// The value found.
        found: u16,
    },
    /// A value is outside the range its standard allows. It is kept as read.
    ValueOutOfRange {
        /// Name of the field.
        field: &'static str,
        /// The value found.
        value: u32,
    },
    /// Data a rule in the options requires is not there.
    Required {
        /// Name of the field.
        field: &'static str,
    },
    /// Data is there that the message's version does not allow.
    NotAllowedInVersion {
        /// Name of the field.
        field: &'static str,
    },
    /// An SL-HDR message did not say the mastering display's gamut, and the caller did not
    /// either: it was taken as wider than BT.709, and a gamut mapping block was read if the
    /// message had an extension or bytes left for one.
    MasteringGamutAssumed,
    /// The data goes on after the metadata, or the padding of its last byte is not zero.
    /// What is left over is not kept.
    DataNotRead {
        /// The whole bytes left over; 0 when only padding bits are set.
        bytes: u16,
    },
    /// Data was not kept: this build has no `alloc` to hold it, or it follows something
    /// whose length is unknown.
    DataNotRetained {
        /// Name of the field.
        field: &'static str,
    },
}

impl DynamicHdrWarning {
    /// The field a warning about a value names.
    pub(crate) fn field(&self) -> &'static str {
        match self {
            Self::UnknownEnumValue { field, .. }
            | Self::UnexpectedHeader { field, .. }
            | Self::ValueOutOfRange { field, .. }
            | Self::NotAllowedInVersion { field }
            | Self::Required { field }
            | Self::DataNotRetained { field } => field,
            Self::DataNotRead { .. } => "data",
            Self::MasteringGamutAssumed => "gamut_mapping",
        }
    }

    /// The value a warning is about, where it is about one.
    pub(crate) fn value(&self) -> Option<u32> {
        match *self {
            Self::ValueOutOfRange { value, .. } => Some(value),
            Self::UnexpectedHeader { found, .. } => Some(found.into()),
            Self::UnknownEnumValue { raw, .. } => Some(raw.into()),
            _ => None,
        }
    }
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

/// Warnings about Extended Metadata Packets and the sets in them.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EmpWarning {
    /// Reserved bits were set.
    ReservedBitsSet {
        /// Zero-indexed byte position within the packet.
        byte: u8,
        /// The reserved bits that were set.
        bits: u8,
    },
    /// Sets still open when another began were dropped, since the last set returned.
    DroppedSets {
        /// How many.
        count: u16,
    },
    /// Packets were not the next of their set.
    OutOfOrder {
        /// The sequence index that was due, the first time.
        expected: u16,
        /// The one that came instead.
        found: u8,
        /// How many packets were out of order.
        count: u16,
    },
    /// The last packet came before all the data.
    Incomplete {
        /// The set's length field.
        length: u16,
        /// The data bytes that arrived.
        received: u16,
    },
    /// The packets ended with no last packet.
    Unfinished {
        /// The set's length field.
        length: u16,
        /// The data bytes that arrived.
        received: u16,
    },
    /// Bytes after the data were not zero.
    DataAfterLength,
    /// Reserved bits of a set's data were set.
    ReservedDataBitsSet {
        /// Zero-indexed byte position within the data.
        index: u16,
        /// The reserved bits that were set.
        bits: u8,
    },
    /// A set's data was longer than its layout; the rest is not read.
    LongerThanContent {
        /// The data's length.
        length: usize,
    },
    /// Variable refresh rate and quick media switching were both on.
    VrrWithQms,
    /// A fast vactive factor was given with quick media switching.
    FvaWithQms,
    /// A video timing set of length 0, which says that nothing is on, has a feature on in
    /// its bytes.
    FeatureInEmptySet,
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

/// Warnings produced while decoding or encoding an HDR10+ Vendor-Specific InfoFrame.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Hdr10PlusVsifWarning {
    /// The packet checksum did not verify.
    ChecksumMismatch {
        /// The checksum value that would have verified correctly.
        expected: u8,
        /// The checksum value found in the packet.
        found: u8,
    },
    /// A field contained a value with no meaning assigned here.
    UnknownEnumValue {
        /// Name of the field.
        field: &'static str,
        /// The value.
        raw: u8,
    },
    /// A value is outside its range. It is kept as read.
    ValueOutOfRange {
        /// Name of the field.
        field: &'static str,
        /// The value found.
        value: u8,
    },
    /// Reserved bits were set.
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
    /// A warning from decoding an HDR10+ Vendor-Specific InfoFrame.
    Hdr10PlusVsif(Hdr10PlusVsifWarning),
    /// A warning from decoding a General Control Packet.
    GeneralControl(GeneralControlWarning),
    /// A warning from decoding an Audio Clock Regeneration packet.
    AudioClockRegeneration(AudioClockRegenerationWarning),
    /// A warning from decoding an Extended Metadata Packet.
    Emp(EmpWarning),
    /// A warning from decoding an ACP packet.
    Acp(AcpWarning),
    /// A warning from decoding an ISRC1 or ISRC2 packet.
    Isrc(IsrcWarning),
    /// A warning from decoding a gamut metadata packet.
    GamutMetadata(GamutMetadataWarning),
}
