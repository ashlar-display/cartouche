// The literals are grouped as the fields lie.
#![allow(clippy::unusual_byte_groupings)]

use super::*;
use crate::frame::{InfoFrame, InfoFramePacket};
use crate::warn::Warning;

/// Written by hand from the byte table, with every field different.
const PACKET: [u8; 31] = [
    0x81,
    0x01,
    0x1B,
    0,
    0x8B,
    0x84,
    0x90,         // header, checksum, OUI
    0b01_10101_0, // version 1, luminance code 21
    0x22,         // average
    1,
    2,
    3,
    4,
    5,
    6,
    7,
    8,
    9,           // distribution
    0b1001_1011, // 9 anchors, knee x 9..6 = 1011
    0b010110_10, // knee x 5..0 = 010110, knee y 9..8 = 10
    0x5A,        // knee y 7..0
    11,
    12,
    13,
    14,
    15,
    16,
    17,
    18,
    19,          // anchors
    0b1100_0000, // graphics overlay, no delay
];

fn frame() -> Hdr10PlusVsif {
    Hdr10PlusVsif {
        application_version: 1,
        targeted_max_luminance: 21,
        average_maxrgb: 0x22,
        distribution: [1, 2, 3, 4, 5, 6, 7, 8, 9],
        anchor_count: 9,
        knee_point_x: 0b1011_010110,
        knee_point_y: 0b10_0101_1010,
        anchors: [11, 12, 13, 14, 15, 16, 17, 18, 19],
        graphics_overlay: true,
        no_delay: true,
    }
}

/// `PACKET` with its checksum filled in.
fn packet() -> [u8; 31] {
    let mut packet = PACKET;
    let sum = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = 0u8.wrapping_sub(sum);
    packet
}

fn encode(frame: Hdr10PlusVsif) -> Result<[u8; 31], EncodeError> {
    Ok(frame.into_packets()?.value.next().unwrap())
}

#[test]
fn the_frame_has_the_surveyed_layout() {
    let decoded = Hdr10PlusVsif::decode(&packet()).unwrap();
    assert_eq!(decoded.value, frame());
    assert_eq!(decoded.iter_warnings().next(), None);
    assert_eq!(encode(frame()), Ok(packet()));
}

#[test]
fn the_top_level_types_carry_it() {
    let decoded = crate::decode(&packet()).unwrap();
    assert_eq!(decoded.value, InfoFramePacket::Hdr10PlusVsif(frame()));
    let mut packets = InfoFrame::Hdr10PlusVsif(frame()).into_packets().unwrap();
    assert_eq!(packets.value.next(), Some(packet()));

    let mut bad = packet();
    bad[3] ^= 1;
    let decoded = crate::decode(&bad).unwrap();
    assert_eq!(
        decoded.iter_warnings().next(),
        Some(&Warning::Hdr10PlusVsif(
            Hdr10PlusVsifWarning::ChecksumMismatch {
                expected: packet()[3],
                found: bad[3],
            }
        ))
    );
}

#[test]
fn another_version_or_length_is_an_error() {
    let with = |byte: usize, value| {
        let mut packet = packet();
        packet[byte] = value;
        Hdr10PlusVsif::decode(&packet).map(|_| ())
    };
    assert_eq!(
        with(1, 2),
        Err(DecodeError::UnsupportedVersion { found: 2 })
    );
    assert_eq!(
        with(2, 26),
        Err(DecodeError::LengthTooShort {
            length: 26,
            needed: 27
        })
    );
    assert_eq!(with(2, 28), Err(DecodeError::Truncated { claimed: 28 }));
}

#[test]
fn reserved_bits_are_warned() {
    for (byte, bit, at) in [(7, 0x01, 7), (30, 0x01, 30), (30, 0x20, 30)] {
        let mut packet = packet();
        packet[byte] |= bit;
        packet[3] = crate::checksum::expected_checksum(&packet);
        let decoded = Hdr10PlusVsif::decode(&packet).unwrap();
        assert_eq!(decoded.value, frame());
        assert!(
            decoded
                .iter_warnings()
                .eq([&Hdr10PlusVsifWarning::ReservedBitsSet {
                    byte: at,
                    bits: bit
                }])
        );
    }
}

#[test]
fn a_value_its_field_cannot_hold_is_refused() {
    type Change = fn(&mut Hdr10PlusVsif);
    let cases: [(&str, Change); 5] = [
        ("application_version", |f| f.application_version = 4),
        ("targeted_max_luminance", |f| f.targeted_max_luminance = 32),
        ("anchor_count", |f| f.anchor_count = 10),
        ("knee_point_x", |f| f.knee_point_x = 1024),
        ("knee_point_y", |f| f.knee_point_y = 1024),
    ];
    for (field, change) in cases {
        let mut frame = frame();
        change(&mut frame);
        assert_eq!(encode(frame), Err(EncodeError::FieldOutOfRange { field }));
    }
    let largest = Hdr10PlusVsif {
        application_version: 3,
        targeted_max_luminance: 31,
        knee_point_x: 1023,
        knee_point_y: 1023,
        ..frame()
    };
    let decoded = Hdr10PlusVsif::decode(&encode(largest).unwrap()).unwrap();
    assert_eq!(decoded.value, largest);
}

#[test]
fn an_undefined_version_and_too_many_anchors_are_warned() {
    let version = Hdr10PlusVsif {
        application_version: 2,
        ..Default::default()
    };
    let warning = Hdr10PlusVsifWarning::UnknownEnumValue {
        field: "application_version",
        raw: 2,
    };
    assert!(
        version
            .into_packets()
            .unwrap()
            .iter_warnings()
            .eq([&warning])
    );
    assert!(
        Hdr10PlusVsif::default()
            .into_packets()
            .unwrap()
            .iter_warnings()
            .next()
            .is_none()
    );

    let mut packet = packet();
    packet[18] = 0xA0 | packet[18] & 0x0F;
    packet[3] = crate::checksum::expected_checksum(&packet);
    let decoded = Hdr10PlusVsif::decode(&packet).unwrap();
    assert_eq!(decoded.value.anchor_count, 10);
    assert!(
        decoded
            .iter_warnings()
            .eq([&Hdr10PlusVsifWarning::ValueOutOfRange {
                field: "anchor_count",
                value: 10
            }])
    );
}

#[test]
fn each_flag_is_its_own_bit() {
    for (graphics_overlay, no_delay, byte) in [(true, false, 0x80), (false, true, 0x40)] {
        let frame = Hdr10PlusVsif {
            graphics_overlay,
            no_delay,
            ..frame()
        };
        let packet = encode(frame).unwrap();
        assert_eq!(packet[30], byte);
        assert_eq!(Hdr10PlusVsif::decode(&packet).unwrap().value, frame);
    }
}
