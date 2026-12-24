//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;
use crate::decode;
use crate::frame::{InfoFrame, InfoFramePacket};

/// A frame with the given length and the bytes from PB4, its checksum right.
fn frame(length: u8, from_pb4: &[u8]) -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x81, 0x01, length]);
    packet[4..7].copy_from_slice(&[0x03, 0x0C, 0x00]);
    packet[7..7 + from_pb4.len()].copy_from_slice(from_pb4);
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    packet
}

fn stereo(structure: Structure3d, metadata: Option<Metadata3d>) -> HdmiVsi {
    HdmiVsi {
        video_format: HdmiVideoFormat::Stereo {
            structure,
            metadata,
        },
    }
}

fn vic(hdmi_vic: u8) -> HdmiVsi {
    HdmiVsi {
        video_format: HdmiVideoFormat::ExtendedResolution { hdmi_vic },
    }
}

fn send<F: IntoPackets>(value: F) -> [u8; 31] {
    value.into_packets().unwrap().value.next().unwrap()
}

/// The value reads as `packet`, without warnings, and is written as `packet`.
fn both_ways(value: HdmiVsi, packet: [u8; 31]) {
    let decoded = decode(&packet).unwrap();
    assert_eq!(decoded.value, InfoFramePacket::HdmiVsi(value));
    assert!(decoded.iter_warnings().next().is_none(), "{value:?}");
    assert_eq!(send(value), packet);
    assert_eq!(send(InfoFrame::HdmiVsi(value)), packet);
}

fn warnings_of(packet: &[u8; 31]) -> Decoded<HdmiVsi, HdmiVsiWarning> {
    HdmiVsi::decode(packet).unwrap()
}

fn only(decoded: &Decoded<HdmiVsi, HdmiVsiWarning>, warning: HdmiVsiWarning) -> bool {
    decoded.iter_warnings().eq([warning].iter())
}

#[test]
fn each_format_is_where_the_frame_has_it() {
    both_ways(HdmiVsi::default(), frame(4, &[0x00]));
    both_ways(vic(1), frame(5, &[0x20, 1]));
    both_ways(vic(4), frame(5, &[0x20, 4]));
    for (structure, code) in [
        (Structure3d::FramePacking, 0u8),
        (Structure3d::FieldAlternative, 1),
        (Structure3d::LineAlternative, 2),
        (Structure3d::SideBySideFull, 3),
        (Structure3d::LDepth, 4),
        (Structure3d::LDepthGraphics, 5),
        (Structure3d::TopAndBottom, 6),
    ] {
        assert_eq!(structure.code(), code);
        both_ways(stereo(structure, None), frame(5, &[0x40, code << 4]));
    }
    both_ways(
        stereo(Structure3d::SideBySideHalf { ext_data: 5 }, None),
        frame(6, &[0x40, 0x80, 0x50]),
    );
}

#[test]
fn metadata_is_the_rest_of_the_frame() {
    let mut metadata = Metadata3d {
        len: 3,
        ..Metadata3d::default()
    };
    metadata.bytes[..3].copy_from_slice(&[0x08, 0xAA, 0xBB]);
    both_ways(
        stereo(Structure3d::FramePacking, Some(metadata)),
        frame(8, &[0x40, 0x08, 0x08, 0xAA, 0xBB]),
    );
    both_ways(
        stereo(Structure3d::SideBySideHalf { ext_data: 1 }, Some(metadata)),
        frame(9, &[0x40, 0x88, 0x10, 0x08, 0xAA, 0xBB]),
    );
    // The longest there can be.
    let longest = Metadata3d {
        len: 22,
        bytes: [0x5A; 22],
    };
    let mut bytes = [0x5A; 24];
    bytes[..2].copy_from_slice(&[0x40, 0x08]);
    both_ways(
        stereo(Structure3d::FramePacking, Some(longest)),
        frame(27, &bytes),
    );
}

#[test]
fn a_longer_frame_is_read_and_warned() {
    // As some senders do: a length past the content, zero filled.
    for (bytes, content) in [(&[0x00u8][..], 4u8), (&[0x20, 1], 5), (&[0x40, 0x80, 0], 6)] {
        let decoded = warnings_of(&frame(8, bytes));
        assert!(only(
            &decoded,
            HdmiVsiWarning::LongerThanContent { length: 8, content }
        ));
    }
}

#[test]
fn a_short_frame_or_another_version_is_refused() {
    for (length, bytes, needed) in [
        (3u8, &[0x00u8][..], 4u8),
        (4, &[0x20, 1], 5),
        (4, &[0x40, 0x00], 5),
        (5, &[0x40, 0x80, 0x10], 6),
    ] {
        assert_eq!(
            HdmiVsi::decode(&frame(length, bytes)).map(|_| ()),
            Err(DecodeError::LengthTooShort { length, needed })
        );
    }
    assert_eq!(
        HdmiVsi::decode(&frame(28, &[0])).map(|_| ()),
        Err(DecodeError::Truncated { claimed: 28 })
    );
    let mut packet = frame(4, &[0]);
    packet[1] = 2;
    assert_eq!(
        decode(&packet).map(|_| ()),
        Err(DecodeError::UnsupportedVersion { found: 2 })
    );
}

#[test]
fn reserved_bits_are_warned() {
    for (length, bytes, byte, bits) in [
        (4u8, &[0x01u8][..], 7u8, 0x01u8),
        (4, &[0x10], 7, 0x10),
        (5, &[0x40, 0x07], 8, 0x07),
        (6, &[0x40, 0x80, 0x0F], 9, 0x0F),
        (4, &[0x00, 0x09], 8, 0x09),
    ] {
        let decoded = warnings_of(&frame(length, bytes));
        assert!(
            only(&decoded, HdmiVsiWarning::ReservedBitsSet { byte, bits }),
            "byte {byte}"
        );
    }
    let mut packet = frame(4, &[0]);
    packet[30] = 0x22;
    packet[3] = packet[3].wrapping_sub(0x22);
    assert!(only(
        &warnings_of(&packet),
        HdmiVsiWarning::ReservedBitsSet {
            byte: 30,
            bits: 0x22
        }
    ));
}

#[test]
fn a_bad_checksum_is_warned() {
    let mut packet = frame(4, &[0]);
    let right = packet[3];
    packet[3] = right.wrapping_add(1);
    assert!(only(
        &warnings_of(&packet),
        HdmiVsiWarning::ChecksumMismatch {
            expected: right,
            found: packet[3]
        }
    ));
}

#[test]
fn values_with_no_meaning_are_warned_when_read_and_written() {
    for (value, packet, field, raw) in [
        (vic(0), frame(5, &[0x20, 0]), "hdmi_vic", 0u8),
        (vic(5), frame(5, &[0x20, 5]), "hdmi_vic", 5),
        (
            stereo(Structure3d::Reserved(7), None),
            frame(5, &[0x40, 0x70]),
            "3d_structure",
            7,
        ),
        (
            HdmiVsi {
                video_format: HdmiVideoFormat::Reserved(7),
            },
            frame(4, &[0xE0]),
            "video_format",
            7,
        ),
    ] {
        let warning = HdmiVsiWarning::UnknownEnumValue { field, raw };
        let decoded = warnings_of(&packet);
        assert_eq!(decoded.value, value);
        assert!(only(&decoded, warning.clone()), "{field} {raw}");
        let encoded = value.into_packets().unwrap();
        assert!(encoded.iter_warnings().eq([warning].iter()));
        assert_eq!(send(value), packet);
    }
}

#[test]
fn values_that_cannot_be_written_are_refused() {
    let refused = |value: HdmiVsi, field| {
        assert_eq!(
            value.into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange { field }),
            "{value:?}"
        );
    };
    for format in [0u8, 2, 8] {
        let value = HdmiVsi {
            video_format: HdmiVideoFormat::Reserved(format),
        };
        refused(value, "video_format");
    }
    for code in [0u8, 8, 9, 16] {
        refused(stereo(Structure3d::Reserved(code), None), "3d_structure");
    }
    for code in [7u8, 8, 16] {
        let structure = Structure3d::ReservedExtended { code, ext_data: 0 };
        refused(stereo(structure, None), "3d_structure");
    }
    refused(
        stereo(Structure3d::SideBySideHalf { ext_data: 16 }, None),
        "ext_data",
    );
    let too_long = Metadata3d {
        len: 23,
        ..Metadata3d::default()
    };
    refused(
        stereo(Structure3d::FramePacking, Some(too_long)),
        "metadata",
    );
    // With extended data one byte less fits.
    let full = Metadata3d {
        len: 22,
        ..Metadata3d::default()
    };
    refused(
        stereo(Structure3d::SideBySideHalf { ext_data: 0 }, Some(full)),
        "metadata",
    );
    let mut beyond = Metadata3d::default();
    beyond.bytes[0] = 1;
    assert_eq!(
        stereo(Structure3d::FramePacking, Some(beyond))
            .into_packets()
            .map(|_| ()),
        Err(EncodeError::DataBeyondCount { field: "metadata" })
    );
}

#[test]
fn the_largest_structure_code_and_extended_data_are_written() {
    assert_eq!(
        send(stereo(
            Structure3d::ReservedExtended {
                code: 15,
                ext_data: 15
            },
            None
        )),
        frame(6, &[0x40, 0xF0, 0xF0])
    );
    assert_eq!(
        send(stereo(Structure3d::SideBySideHalf { ext_data: 15 }, None)),
        frame(6, &[0x40, 0x80, 0xF0])
    );
}

/// Dolby Vision's frame has this OUI and a length of 24, which re-encoding the HDMI 1.4
/// fields would lose.
#[test]
fn dolby_vision_is_kept_apart() {
    for bytes in [&[0x00u8][..], &[0x20, 1]] {
        let packet = frame(24, bytes);
        let decoded = decode(&packet).unwrap();
        assert_eq!(decoded.value, InfoFramePacket::DolbyVisionVsif { packet });
        assert!(decoded.iter_warnings().next().is_none());

        let mut bad = packet;
        bad[3] = bad[3].wrapping_add(1);
        let decoded = decode(&bad).unwrap();
        assert!(
            decoded.iter_warnings().eq([crate::warn::Warning::HdmiVsi(
                HdmiVsiWarning::ChecksumMismatch {
                    expected: packet[3],
                    found: bad[3]
                }
            )]
            .iter())
        );
    }
    // Any other length is the HDMI 1.4 frame.
    for length in [23u8, 25] {
        assert!(matches!(
            decode(&frame(length, &[0])).unwrap().value,
            InfoFramePacket::HdmiVsi(_)
        ));
    }
}

#[test]
fn metadata_that_would_make_dolby_visions_length_is_refused() {
    for (structure, len) in [
        (Structure3d::FramePacking, 19u8),
        (Structure3d::SideBySideHalf { ext_data: 0 }, 18),
    ] {
        let metadata = Metadata3d {
            len,
            ..Metadata3d::default()
        };
        assert_eq!(
            stereo(structure, Some(metadata)).into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange { field: "metadata" })
        );
    }
}

/// A structure over 8 has extended data too, so its metadata starts after it.
#[test]
fn reserved_structures_over_8_have_extended_data() {
    for code in 9..16u8 {
        let structure = Structure3d::ReservedExtended { code, ext_data: 1 };
        let mut metadata = Metadata3d {
            len: 1,
            ..Metadata3d::default()
        };
        metadata.bytes[0] = 0xAA;
        let value = stereo(structure, Some(metadata));
        let packet = frame(7, &[0x40, (code << 4) | 0x08, 0x10, 0xAA]);
        let decoded = warnings_of(&packet);
        assert_eq!(decoded.value, value);
        assert!(only(
            &decoded,
            HdmiVsiWarning::UnknownEnumValue {
                field: "3d_structure",
                raw: code
            }
        ));
        assert_eq!(send(value), packet);
        assert_eq!(
            HdmiVsi::decode(&frame(5, &[0x40, code << 4])).map(|_| ()),
            Err(DecodeError::LengthTooShort {
                length: 5,
                needed: 6
            })
        );
    }
}
