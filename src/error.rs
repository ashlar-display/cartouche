/// A value that cannot be written as given.
///
/// [`into_packets`](crate::encode::IntoPackets::into_packets) returns it in place of
/// packets, and the `encode` methods of the HDR10+ and SL-HDR metadata in place of bytes:
/// nothing is written rather than something other than the value.
// Serialize only, as the warning types: the field names are `&'static str`.
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// The value cannot be written: it is wider than its bit field or a count that exceeds
    /// its table, it is a code that has a variant of its own, this version has no code for it,
    /// or the message has no place for it, or lacks it where its layout needs it.
    FieldOutOfRange {
        /// Name of the field.
        field: &'static str,
    },
    /// HDR10+ or SL-HDR metadata that could be written, and that the format's standard or a
    /// rule in the options does not allow. `ValueLimits::FieldWidths` in the options
    /// writes it, unless something else is refused too.
    OutsideStandard {
        /// Name of the field.
        field: &'static str,
        /// The value refused, where it is a value that is.
        value: Option<u32>,
        /// The index in `windows` of the HDR10+ window holding it, where one does.
        window: Option<u8>,
    },
    /// A table holds something past its count, which would not be written.
    DataBeyondCount {
        /// Name of the table.
        field: &'static str,
    },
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
    #[non_exhaustive]
    Truncated {
        /// The value declared in the packet header's `length` field.
        claimed: u8,
    },
    /// The frame's version is not one that can be read.
    #[non_exhaustive]
    UnsupportedVersion {
        /// The version in the packet header.
        found: u8,
    },
    /// The frame's `length` is shorter than its content.
    #[non_exhaustive]
    LengthTooShort {
        /// The value declared in the packet header's `length` field.
        length: u8,
        /// The length the content needs.
        needed: u8,
    },
    /// The metadata cannot be parsed.
    #[non_exhaustive]
    MalformedPayload {
        /// What stopped the parse.
        fault: PayloadFault,
    },
}

/// Why an extended metadata set cannot be put together from its packets.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EmpAssemblyError {
    /// The set is longer than the buffer.
    #[non_exhaustive]
    BufferTooSmall {
        /// The bytes the set needs.
        needed: usize,
    },
    /// A packet of a set whose first packet was not seen.
    #[non_exhaustive]
    NoFirstPacket {
        /// The packet's sequence index.
        sequence_index: u8,
    },
    /// A packet was not the next of its set.
    #[non_exhaustive]
    OutOfOrder {
        /// The sequence index that was due.
        expected: u16,
        /// The one that came.
        found: u8,
    },
    /// The last packet came before all the data.
    #[non_exhaustive]
    Incomplete {
        /// The set's length field.
        length: u16,
        /// The data bytes that arrived.
        received: u16,
    },
    /// The packets ended with no last packet.
    #[non_exhaustive]
    Unfinished {
        /// The set's length field.
        length: u16,
        /// The data bytes that arrived.
        received: u16,
    },
    /// Sets still open when another began were dropped, and no set returned since has
    /// said so.
    #[non_exhaustive]
    DroppedSets {
        /// How many.
        count: u16,
    },
}

/// Why HDR10+ or SL-HDR metadata cannot be parsed.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PayloadFault {
    /// The bytes end before what they say they hold.
    TooShort,
    /// An HDR10+ window count of 0.
    NoWindows,
    /// An HDR10+ peak luminance table over 25 rows or columns.
    TableTooLarge,
}

impl core::fmt::Display for EncodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Self::FieldOutOfRange { field } => write!(f, "{field} cannot be written as given"),
            Self::OutsideStandard {
                field,
                value,
                window,
            } => {
                f.write_str(field)?;
                if let Some(value) = value {
                    write!(f, " {value}")?;
                }
                if let Some(window) = window {
                    write!(f, " in window {window}")?;
                }
                f.write_str(" is outside the standard or a rule of the options")
            }
            Self::DataBeyondCount { field } => write!(f, "{field} holds data past its count"),
            Self::BufferTooSmall { needed } => {
                write!(f, "the buffer is too short: {needed} bytes are needed")
            }
        }
    }
}

impl core::error::Error for EncodeError {}

impl core::fmt::Display for EmpAssemblyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::BufferTooSmall { needed } => write!(f, "the set needs {needed} bytes"),
            Self::NoFirstPacket { sequence_index } => {
                write!(f, "packet {sequence_index} of a set with no first packet")
            }
            Self::OutOfOrder { expected, found } => {
                write!(f, "packet {found} where {expected} was due")
            }
            Self::Incomplete { length, received } => {
                write!(f, "the last packet came after {received} of {length} bytes")
            }
            Self::Unfinished { length, received } => {
                write!(f, "no last packet, after {received} of {length} bytes")
            }
            Self::DroppedSets { count } => write!(f, "sets dropped: {count}"),
        }
    }
}

impl core::error::Error for EmpAssemblyError {}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Self::Truncated { claimed } => {
                write!(
                    f,
                    "the packet claims {claimed} payload bytes, more than it holds"
                )
            }
            Self::UnsupportedVersion { found } => write!(f, "version {found} cannot be read"),
            Self::LengthTooShort { length, needed } => {
                write!(f, "length {length} is shorter than the {needed} needed")
            }
            Self::MalformedPayload { fault } => f.write_str(match fault {
                PayloadFault::TooShort => "the metadata ends before what it says it holds",
                PayloadFault::NoWindows => "the metadata has a window count of 0",
                PayloadFault::TableTooLarge => "a peak luminance table is over 25 by 25",
            }),
        }
    }
}

impl core::error::Error for DecodeError {}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
