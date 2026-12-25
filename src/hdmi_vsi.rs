use display_types::cea861::hdmi_vic_to_mode;

use crate::decode::MAX_LENGTH;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::{DecodeError, EncodeError};
use crate::warn::HdmiVsiWarning;

/// The HDMI OUI at PB1 to PB3 of the HDMI 1.4 Vendor-Specific InfoFrame.
pub(crate) const HDMI_OUI: [u8; 3] = [0x03, 0x0C, 0x00];

/// The length of the frame Dolby Vision is signalled with, under the same OUI. Two senders
/// agree on it; that the length alone tells it apart is a choice.
pub(crate) const DOLBY_VISION_LENGTH: u8 = 0x18;

/// The version of the frame.
const VERSION: u8 = 0x01;
/// PB1, where the length starts counting, as a packet byte.
const PB1: usize = 4;
/// PB4, the video format, and PB5 and PB6, as packet bytes.
const PB4: usize = 7;
const PB5: usize = 8;
const PB6: usize = 9;
/// The length of a frame whose last field is PB4, PB5 or PB6.
const LENGTH_TO_PB4: u8 = 4;
const LENGTH_TO_PB5: u8 = 5;
const LENGTH_TO_PB6: u8 = 6;

/// PB4 bits 5 to 7: the video format.
const FORMAT_SHIFT: u8 = 5;
const FORMAT_NONE: u8 = 0;
const FORMAT_EXTENDED_RESOLUTION: u8 = 1;
const FORMAT_3D: u8 = 2;
const LAST_FORMAT: u8 = 7;
/// PB4 bits 0 to 4, which have no meaning.
const PB4_RESERVED: u8 = 0x1F;
/// PB5 bits 4 to 7: the 3D structure.
const STRUCTURE_SHIFT: u8 = 4;
/// PB5 bit 3: 3D metadata follows.
const METADATA_PRESENT: u8 = 0x08;
/// PB5 bits 0 to 2, which have no meaning with a 3D structure.
const PB5_3D_RESERVED: u8 = 0x07;
/// Side by side (half). Structures from this code up have extended data.
const STRUCTURE_SIDE_BY_SIDE_HALF: u8 = 8;
/// The first code after it.
const FIRST_RESERVED_EXTENDED: u8 = 9;
/// PB6 bits 4 to 7: the extended data.
const EXT_DATA_SHIFT: u8 = 4;
/// PB6 bits 0 to 3, which have no meaning.
const PB6_RESERVED: u8 = 0x0F;
/// The largest value of a 4-bit field.
const NIBBLE_MAX: u8 = 0x0F;

/// The most bytes of 3D metadata a frame holds: what follows PB5.
pub const MAX_3D_METADATA: usize = 22;

/// A 3D structure.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Structure3d {
    /// Code 0.
    FramePacking,
    /// Code 1.
    FieldAlternative,
    /// Code 2.
    LineAlternative,
    /// Code 3.
    SideBySideFull,
    /// Code 4: left image and depth.
    LDepth,
    /// Code 5: left image, depth, graphics and graphics depth.
    LDepthGraphics,
    /// Code 6.
    TopAndBottom,
    /// Code 8.
    SideBySideHalf {
        /// `3D_Ext_Data`, 4 bits: 0 to 3 are horizontal subsampling, 4 to 7 quincunx.
        ext_data: u8,
    },
    /// A code under 8 with no meaning assigned here: 7.
    Reserved(u8),
    /// A code over 8 with no meaning assigned here. Like code 8 it has extended data.
    ReservedExtended {
        /// The structure code, 9 to 15.
        code: u8,
        /// `3D_Ext_Data`, 4 bits.
        ext_data: u8,
    },
}

impl Structure3d {
    /// The structure a 4-bit code stands for; `ext_data` is used from code 8 up.
    const fn from_code(code: u8, ext_data: u8) -> Self {
        match code {
            0 => Self::FramePacking,
            1 => Self::FieldAlternative,
            2 => Self::LineAlternative,
            3 => Self::SideBySideFull,
            4 => Self::LDepth,
            5 => Self::LDepthGraphics,
            6 => Self::TopAndBottom,
            STRUCTURE_SIDE_BY_SIDE_HALF => Self::SideBySideHalf { ext_data },
            code @ FIRST_RESERVED_EXTENDED.. => Self::ReservedExtended { code, ext_data },
            other => Self::Reserved(other),
        }
    }

    /// The code sent for this structure.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::FramePacking => 0,
            Self::FieldAlternative => 1,
            Self::LineAlternative => 2,
            Self::SideBySideFull => 3,
            Self::LDepth => 4,
            Self::LDepthGraphics => 5,
            Self::TopAndBottom => 6,
            Self::SideBySideHalf { .. } => STRUCTURE_SIDE_BY_SIDE_HALF,
            Self::Reserved(code) | Self::ReservedExtended { code, .. } => code,
        }
    }
}

/// The 3D metadata of a frame, carried as it is: public sources disagree on its header
/// byte.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Metadata3d {
    /// How many bytes of `bytes` are sent, at most [`MAX_3D_METADATA`].
    pub len: u8,
    /// The bytes after the structure's own fields.
    pub bytes: [u8; MAX_3D_METADATA],
}

/// What the video being sent is, in the terms of this frame.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum HdmiVideoFormat {
    /// No format of this frame's own.
    #[default]
    None,
    /// An extended resolution mode.
    ExtendedResolution {
        /// `HDMI_VIC`.
        hdmi_vic: u8,
    },
    /// A 3D format.
    Stereo {
        /// The 3D structure.
        structure: Structure3d,
        /// 3D metadata, if the frame has it.
        metadata: Option<Metadata3d>,
    },
    /// A format code with no meaning assigned here. Whatever follows it is not kept.
    Reserved(u8),
}

/// The HDMI 1.4 Vendor-Specific InfoFrame (type code 0x81, HDMI OUI): extended resolution
/// modes and 3D.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct HdmiVsi {
    /// The video format.
    pub video_format: HdmiVideoFormat,
}

impl HdmiVsi {
    /// Decode the frame from a 31-byte wire packet.
    ///
    /// The caller is responsible for the type code being 0x81 and PB1 to PB3 the HDMI OUI;
    /// [`decode`](crate::decode) does both.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Truncated`] if `packet[2] > 27`,
    /// [`DecodeError::UnsupportedVersion`] for a version other than 1 and
    /// [`DecodeError::LengthTooShort`] for a length that ends before the format's fields.
    pub fn decode(packet: &[u8; 31]) -> Result<Decoded<Self, HdmiVsiWarning>, DecodeError> {
        let length = packet[2];
        if length > MAX_LENGTH {
            return Err(DecodeError::Truncated { claimed: length });
        }
        if packet[1] != VERSION {
            return Err(DecodeError::UnsupportedVersion { found: packet[1] });
        }
        let need = |needed: u8| {
            if length < needed {
                Err(DecodeError::LengthTooShort { length, needed })
            } else {
                Ok(())
            }
        };
        need(LENGTH_TO_PB4)?;

        let format = packet[PB4] >> FORMAT_SHIFT;
        // Each reserved place, and the length its fields need.
        let mut reserved = [(PB4, packet[PB4] & PB4_RESERVED), (PB5, 0), (PB6, 0)];
        let mut content = LENGTH_TO_PB4;
        let video_format = match format {
            FORMAT_NONE => HdmiVideoFormat::None,
            FORMAT_EXTENDED_RESOLUTION => {
                content = LENGTH_TO_PB5;
                need(content)?;
                HdmiVideoFormat::ExtendedResolution {
                    hdmi_vic: packet[PB5],
                }
            }
            FORMAT_3D => {
                content = LENGTH_TO_PB5;
                need(content)?;
                let pb5 = packet[PB5];
                reserved[1].1 = pb5 & PB5_3D_RESERVED;
                let code = pb5 >> STRUCTURE_SHIFT;
                let mut ext_data = 0;
                if code >= STRUCTURE_SIDE_BY_SIDE_HALF {
                    content = LENGTH_TO_PB6;
                    need(content)?;
                    ext_data = packet[PB6] >> EXT_DATA_SHIFT;
                    reserved[2].1 = packet[PB6] & PB6_RESERVED;
                }
                let metadata = (pb5 & METADATA_PRESENT != 0).then(|| {
                    // Everything from the first byte after the fields to the frame's end.
                    let from = PB1 + usize::from(content);
                    let to = PB1 + usize::from(length);
                    let mut metadata = Metadata3d {
                        len: length - content,
                        ..Metadata3d::default()
                    };
                    metadata.bytes[..to - from].copy_from_slice(&packet[from..to]);
                    metadata
                });
                HdmiVideoFormat::Stereo {
                    structure: Structure3d::from_code(code, ext_data),
                    metadata,
                }
            }
            other => HdmiVideoFormat::Reserved(other),
        };
        let value = Self { video_format };
        let mut decoded = Decoded::new(value);

        let expected = crate::checksum::expected_checksum(packet);
        if expected != packet[3] {
            decoded.push_warning(HdmiVsiWarning::ChecksumMismatch {
                expected,
                found: packet[3],
            });
        }
        // Metadata takes up the rest of the frame.
        let has_metadata = matches!(
            video_format,
            HdmiVideoFormat::Stereo {
                metadata: Some(_),
                ..
            }
        );
        if !has_metadata && length > content {
            decoded.push_warning(HdmiVsiWarning::LongerThanContent { length, content });
        }
        value.warn(&mut decoded);

        let used = if has_metadata { length } else { content };
        let after = (PB1 + usize::from(used)..31).map(|byte| (byte, packet[byte]));
        for (byte, bits) in reserved.into_iter().chain(after) {
            if bits != 0 {
                decoded.push_warning(HdmiVsiWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }
        Ok(decoded)
    }

    /// The warnings a value draws whether it is read or written.
    fn warn<T>(&self, out: &mut Decoded<T, HdmiVsiWarning>) {
        let unknown = match self.video_format {
            HdmiVideoFormat::ExtendedResolution { hdmi_vic }
                if hdmi_vic_to_mode(hdmi_vic).is_none() =>
            {
                Some(("hdmi_vic", hdmi_vic))
            }
            HdmiVideoFormat::Stereo {
                structure: Structure3d::Reserved(code) | Structure3d::ReservedExtended { code, .. },
                ..
            } => Some(("3d_structure", code)),
            HdmiVideoFormat::Reserved(format) => Some(("video_format", format)),
            _ => None,
        };
        if let Some((field, raw)) = unknown {
            out.push_warning(HdmiVsiWarning::UnknownEnumValue { field, raw });
        }
    }
}

impl IntoPackets for HdmiVsi {
    type Iter = SinglePacketIter;
    type Warning = HdmiVsiWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, HdmiVsiWarning>, EncodeError> {
        let out_of_range = |field| Err(EncodeError::FieldOutOfRange { field });
        let mut packet = [0u8; 31];
        packet[0] = crate::decode::type_code::VSIF;
        packet[1] = VERSION;
        packet[PB1..PB4].copy_from_slice(&HDMI_OUI);

        let mut length = LENGTH_TO_PB4;
        let format = match self.video_format {
            HdmiVideoFormat::None => FORMAT_NONE,
            HdmiVideoFormat::ExtendedResolution { hdmi_vic } => {
                length = LENGTH_TO_PB5;
                packet[PB5] = hdmi_vic;
                FORMAT_EXTENDED_RESOLUTION
            }
            HdmiVideoFormat::Stereo {
                structure,
                metadata,
            } => {
                length = LENGTH_TO_PB5;
                let code = structure.code();
                let ext_data = match structure {
                    Structure3d::SideBySideHalf { ext_data }
                    | Structure3d::ReservedExtended { ext_data, .. } => ext_data,
                    _ => 0,
                };
                // A reserved code that has a variant of its own would not read back as
                // given.
                if code > NIBBLE_MAX || Structure3d::from_code(code, ext_data) != structure {
                    return out_of_range("3d_structure");
                }
                packet[PB5] = code << STRUCTURE_SHIFT;
                if code >= STRUCTURE_SIDE_BY_SIDE_HALF {
                    if ext_data > NIBBLE_MAX {
                        return out_of_range("ext_data");
                    }
                    length = LENGTH_TO_PB6;
                    packet[PB6] = ext_data << EXT_DATA_SHIFT;
                }
                if let Some(metadata) = metadata {
                    let len = usize::from(metadata.len);
                    let from = PB1 + usize::from(length);
                    if len > MAX_3D_METADATA || usize::from(length) + len > usize::from(MAX_LENGTH)
                    {
                        return out_of_range("metadata");
                    }
                    if metadata.bytes[len..].iter().any(|&b| b != 0) {
                        return Err(EncodeError::DataBeyondCount { field: "metadata" });
                    }
                    packet[PB5] |= METADATA_PRESENT;
                    packet[from..from + len].copy_from_slice(&metadata.bytes[..len]);
                    length += metadata.len;
                }
                FORMAT_3D
            }
            HdmiVideoFormat::Reserved(format) => {
                if format <= FORMAT_3D || format > LAST_FORMAT {
                    return out_of_range("video_format");
                }
                format
            }
        };
        // A frame of this length is read as Dolby Vision's.
        if length == DOLBY_VISION_LENGTH {
            return out_of_range("metadata");
        }
        packet[2] = length;
        packet[PB4] = format << FORMAT_SHIFT;
        packet[3] = crate::checksum::expected_checksum(&packet);

        let mut encoded = Decoded::new(SinglePacketIter::new(packet));
        self.warn(&mut encoded);
        Ok(encoded)
    }
}

#[cfg(test)]
#[path = "hdmi_vsi_tests.rs"]
mod tests;
