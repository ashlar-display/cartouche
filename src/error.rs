/// A value that cannot be written as given.
///
/// [`into_packets`](crate::encode::IntoPackets::into_packets) returns it in place of
/// packets: nothing is sent rather than something other than the value.
// Serialize only, as the warning types: the field names are `&'static str`.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// A value wider than its bit field, a count that exceeds its table, a mode that names
    /// a variant with its own representation, or an unknown format's payload longer than the
    /// 2200 bytes a sequence decodes into.
    FieldOutOfRange {
        /// Name of the field.
        field: &'static str,
    },
    /// A table holds something past its count, which would not be written.
    DataBeyondCount {
        /// Name of the table.
        field: &'static str,
    },
    /// An [`Unknown`](crate::dynamic_hdr::DynamicHdrInfoFrame::Unknown) Dynamic HDR frame
    /// in a build without `alloc`, which holds no payload to send.
    PayloadNotRetained,
    /// The buffer given to encode into is too short.
    BufferTooSmall {
        /// The bytes the value takes.
        needed: usize,
    },
}

/// A hard decode failure.
///
/// Most anomalies encountered while decoding — bad checksum, reserved fields set,
/// unrecognised enum values — are reported as warnings on the returned frame rather
/// than errors. `DecodeError` is returned only when the packet cannot be decoded at
/// all.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The `length` field in the packet header exceeds the available payload capacity.
    ///
    /// A 31-byte packet can hold at most 27 payload bytes (bytes 4–30). If the header
    /// `length` field declares more than 27, the packet cannot be decoded.
    ///
    /// `claimed` is the value of the `length` field. The available payload
    /// capacity of a 31-byte HDMI packet is always 27 bytes (bytes 4–30).
    Truncated {
        /// The value declared in the packet header's `length` field.
        claimed: u8,
    },
    /// The frame's version is not one that can be read.
    UnsupportedVersion {
        /// The version in the packet header.
        found: u8,
    },
    /// The frame's `length` is shorter than its content.
    LengthTooShort {
        /// The value declared in the packet header's `length` field.
        length: u8,
        /// The length the content needs.
        needed: u8,
    },
    /// [`DynamicHdrInfoFrame::decode_sequence`](crate::dynamic_hdr::DynamicHdrInfoFrame::decode_sequence)
    /// was called with an empty packet slice.
    ///
    /// A Dynamic HDR sequence always contains at least one packet. An empty slice
    /// indicates a caller error: the sequence has not been fully collected yet, or
    /// no packets were received.
    EmptySequence,
    /// The assembled metadata payload is too short to contain the fields
    /// required by its declared format.
    ///
    /// Distinct from [`Truncated`](DecodeError::Truncated), which fires when an
    /// individual packet's `length` header field is out of range. This variant
    /// fires when all packets are individually well-formed but the concatenated
    /// payload bytes run out before all mandatory fields have been read.
    MalformedPayload,
    /// The chunks of a Dynamic HDR sequence add up to more than the 2200 bytes a
    /// sequence decodes into.
    PayloadTooLong,
    /// The chunks of a Dynamic HDR sequence add up to less than its `total_bytes`: a packet
    /// is missing or short, or the header `total_bytes` was read from is wrong.
    IncompleteSequence {
        /// The sequence's `total_bytes`.
        expected: u16,
        /// The bytes the chunks add up to.
        received: u16,
    },
}
