//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;
use crate::encode::IntoPackets;
use crate::error::EncodeError;
use crate::warn::{EmpWarning, GeneralControlWarning};

/// A packet with `header` and the same subpacket four times.
fn repeated(header: [u8; 3], subpacket: [u8; 7]) -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&header);
    for n in 0..4 {
        packet[3 + 7 * n..10 + 7 * n].copy_from_slice(&subpacket);
    }
    packet
}

fn send<F: IntoPackets>(frame: F) -> [u8; 31] {
    frame.into_packets().unwrap().value.next().unwrap()
}

fn gcp(packet: &[u8; 31]) -> (GeneralControl, Decoded<DataIslandPacket, Warning>) {
    let decoded = decode_packet(packet).unwrap();
    let DataIslandPacket::GeneralControl(value) = decoded.value else {
        panic!("expected a General Control Packet, got {:?}", decoded.value);
    };
    (value, decoded)
}

fn warned(decoded: &Decoded<DataIslandPacket, Warning>, warning: GeneralControlWarning) -> bool {
    decoded
        .iter_warnings()
        .any(|w| *w == Warning::GeneralControl(warning.clone()))
}

#[test]
fn general_control_fields_are_where_the_packet_has_them() {
    // Set_AVMUTE; 30 bits, phase 2; Default_Phase.
    let packet = repeated([0x03, 0, 0], [0x01, 0x25, 0x01, 0, 0, 0, 0]);
    let (value, decoded) = gcp(&packet);
    let expected = GeneralControl {
        set_avmute: true,
        clear_avmute: false,
        color_depth: GcpColorDepth::Bits30,
        packing_phase: 2,
        default_phase: true,
    };
    assert_eq!(value, expected);
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(expected), packet);
}

#[test]
fn general_control_clear_avmute_is_bit_4() {
    let packet = repeated([0x03, 0, 0], [0x10, 0, 0, 0, 0, 0, 0]);
    let (value, decoded) = gcp(&packet);
    assert!(value.clear_avmute && !value.set_avmute);
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(value), packet);
}

#[test]
fn every_color_depth_code_survives() {
    for code in 0..16u8 {
        let depth = GcpColorDepth::from_code(code);
        assert_eq!(depth.code(), code);
        let bits = match code {
            0 | 4 => Some(24),
            5 => Some(30),
            6 => Some(36),
            7 => Some(48),
            _ => None,
        };
        assert_eq!(depth.bits_per_pixel(), bits);
        let packet = repeated([0x03, 0, 0], [0, code, 0, 0, 0, 0, 0]);
        let (value, decoded) = gcp(&packet);
        assert_eq!(value.color_depth, depth);
        assert_eq!(
            warned(
                &decoded,
                GeneralControlWarning::UnknownEnumValue {
                    field: "color_depth",
                    raw: code,
                }
            ),
            bits.is_none()
        );
        assert_eq!(send(value), packet);
    }
}

#[test]
fn packing_phases_past_3_are_kept_and_warned() {
    for phase in 0..16u8 {
        let packet = repeated([0x03, 0, 0], [0, (phase << 4) | 5, 0, 0, 0, 0, 0]);
        let (value, decoded) = gcp(&packet);
        assert_eq!(value.packing_phase, phase);
        assert_eq!(
            warned(
                &decoded,
                GeneralControlWarning::UnknownEnumValue {
                    field: "packing_phase",
                    raw: phase,
                }
            ),
            phase > 3
        );
        assert_eq!(send(value), packet);
    }
}

#[test]
fn both_avmute_flags_are_warned_when_read_and_written() {
    let packet = repeated([0x03, 0, 0], [0x11, 0, 0, 0, 0, 0, 0]);
    let (value, decoded) = gcp(&packet);
    assert!(warned(&decoded, GeneralControlWarning::BothAvMuteFlags));
    let encoded = value.into_packets().unwrap();
    assert!(
        encoded
            .iter_warnings()
            .any(|w| *w == GeneralControlWarning::BothAvMuteFlags)
    );
}

#[test]
fn differing_subpackets_are_warned_and_the_first_is_read() {
    let mut packet = repeated([0x03, 0, 0], [0x01, 0, 0, 0, 0, 0, 0]);
    packet[3 + 7 * 2] = 0x10; // SB0 of the third subpacket
    let (value, decoded) = gcp(&packet);
    assert!(value.set_avmute && !value.clear_avmute);
    assert_eq!(decoded.iter_warnings().count(), 1);
    assert!(warned(
        &decoded,
        GeneralControlWarning::SubpacketsDiffer { subpacket: 2 }
    ));
}

#[test]
fn reserved_bytes_are_warned() {
    // Every reserved place, one at a time: its packet byte and the bits set there.
    let cases = [
        (1usize, 0x80u8),
        (2, 0x01),
        (3, 0xEE),
        (5, 0xFE),
        (6, 0x01),
        (7, 0x02),
        (8, 0x04),
        (9, 0x08),
    ];
    for (byte, bits) in cases {
        let mut packet = repeated([0x03, 0, 0], [0; 7]);
        if byte < 3 {
            packet[byte] = bits;
        } else {
            for n in 0..4 {
                packet[byte + 7 * n] = bits;
            }
        }
        let (_, decoded) = gcp(&packet);
        assert!(
            warned(
                &decoded,
                GeneralControlWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits
                }
            ),
            "byte {byte}"
        );
        assert_eq!(decoded.iter_warnings().count(), 1, "byte {byte}");
    }
}

#[test]
fn general_control_values_that_cannot_be_written_are_refused() {
    for depth in [GcpColorDepth::Reserved(16), GcpColorDepth::Reserved(4)] {
        let value = GeneralControl {
            color_depth: depth,
            ..GeneralControl::default()
        };
        assert_eq!(
            value.into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange {
                field: "color_depth"
            })
        );
    }
    let value = GeneralControl {
        packing_phase: 16,
        ..GeneralControl::default()
    };
    assert_eq!(
        value.into_packets().map(|_| ()),
        Err(EncodeError::FieldOutOfRange {
            field: "packing_phase"
        })
    );
}

#[test]
fn infoframe_types_go_to_the_infoframe_decoder() {
    for type_code in [0x80u8, 0x82] {
        let mut packet = [0u8; 31];
        packet[0] = type_code;
        assert!(matches!(
            decode_packet(&packet).unwrap().value,
            DataIslandPacket::InfoFrame(_)
        ));
        packet[2] = 28;
        assert_eq!(
            decode_packet(&packet).map(|_| ()),
            Err(DecodeError::Truncated { claimed: 28 })
        );
    }
}

#[test]
fn an_unknown_packet_below_0x80_is_kept_whole() {
    // Byte 2 over 27 is not a length here.
    let mut packet = [0xEEu8; 31];
    packet[0] = 0x7D;
    let decoded = decode_packet(&packet).unwrap();
    assert_eq!(decoded.value, DataIslandPacket::Unknown { packet });
    assert!(decoded.iter_warnings().next().is_none());
}

#[test]
fn audio_clock_values_are_where_the_packet_has_them() {
    let packet = repeated([0x01, 0, 0], [0, 0x01, 0x23, 0x45, 0x0A, 0xBC, 0xDE]);
    let decoded = decode_packet(&packet).unwrap();
    let expected = AudioClockRegeneration {
        cts: 0x1_2345,
        n: 0xA_BCDE,
    };
    assert_eq!(
        decoded.value,
        DataIslandPacket::AudioClockRegeneration(expected)
    );
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(expected), packet);
}

#[test]
fn audio_clock_reserved_bits_and_differing_subpackets_are_warned() {
    use crate::warn::AudioClockRegenerationWarning as W;

    for (byte, bits) in [(1usize, 0x01u8), (2, 0x80), (3, 0xFF), (4, 0xF0), (7, 0x10)] {
        let mut packet = repeated([0x01, 0, 0], [0; 7]);
        if byte < 3 {
            packet[byte] = bits;
        } else {
            for n in 0..4 {
                packet[byte + 7 * n] = bits;
            }
        }
        let decoded = decode_packet(&packet).unwrap();
        let expected = Warning::AudioClockRegeneration(W::ReservedBitsSet {
            byte: byte as u8,
            bits,
        });
        assert_eq!(decoded.iter_warnings().count(), 1, "byte {byte}");
        assert!(
            decoded.iter_warnings().all(|w| *w == expected),
            "byte {byte}"
        );
    }

    let mut packet = repeated([0x01, 0, 0], [0; 7]);
    packet[30] = 1; // the last byte of the fourth subpacket
    let decoded = decode_packet(&packet).unwrap();
    let expected = Warning::AudioClockRegeneration(W::SubpacketsDiffer { subpacket: 3 });
    assert_eq!(decoded.iter_warnings().count(), 1);
    assert!(decoded.iter_warnings().all(|w| *w == expected));
}

#[test]
fn audio_clock_values_over_20_bits_are_refused() {
    let largest = AudioClockRegeneration {
        n: 0xF_FFFF,
        cts: 0xF_FFFF,
    };
    assert!(largest.into_packets().is_ok());
    for (value, field) in [
        (
            AudioClockRegeneration {
                cts: 0x10_0000,
                ..largest
            },
            "cts",
        ),
        (
            AudioClockRegeneration {
                n: 0x10_0000,
                ..largest
            },
            "n",
        ),
    ] {
        assert_eq!(
            value.into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange { field })
        );
    }
}

/// A packet with a header and nothing but `body` at the start of its body.
fn plain(header: [u8; 3], body: &[u8]) -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&header);
    packet[3..3 + body.len()].copy_from_slice(body);
    packet
}

/// Sixteen different code bytes.
const CODE: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

#[test]
fn acp_is_its_type_and_28_bytes() {
    let data: [u8; 28] = core::array::from_fn(|i| 0x40 + i as u8);
    let packet = plain([0x04, 0x07, 0], &data);
    let decoded = decode_packet(&packet).unwrap();
    let expected = Acp { acp_type: 7, data };
    assert_eq!(decoded.value, DataIslandPacket::Acp(expected));
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(expected), packet);

    let decoded = decode_packet(&plain([0x04, 0, 0x20], &[])).unwrap();
    assert!(decoded.iter_warnings().all(|w| *w
        == Warning::Acp(crate::warn::AcpWarning::ReservedBitsSet {
            byte: 2,
            bits: 0x20
        })));
    assert_eq!(decoded.iter_warnings().count(), 1);
}

#[test]
fn isrc1_flags_follow_the_order_chosen() {
    for (hb1, order, valid, continued) in [
        (0x42, IsrcFlagOrder::ValidBit6, true, false),
        (0x82, IsrcFlagOrder::ValidBit6, false, true),
        (0x42, IsrcFlagOrder::ValidBit7, false, true),
        (0x82, IsrcFlagOrder::ValidBit7, true, false),
    ] {
        let packet = plain([0x05, hb1, 0], &CODE);
        let options = PacketOptions {
            isrc_flag_order: order,
        };
        let decoded = decode_packet_with(&packet, options).unwrap();
        let expected = Isrc1 {
            status: 2,
            valid,
            continued,
            code: CODE,
            flag_order: order,
        };
        assert_eq!(decoded.value, DataIslandPacket::Isrc1(expected));
        assert!(decoded.iter_warnings().next().is_none());
        assert_eq!(send(expected), packet);
    }
    // Without options, valid is bit 6.
    let decoded = decode_packet(&plain([0x05, 0x40, 0], &CODE)).unwrap();
    assert!(matches!(
        decoded.value,
        DataIslandPacket::Isrc1(Isrc1 {
            valid: true,
            continued: false,
            ..
        })
    ));
}

#[test]
fn isrc2_is_the_rest_of_the_code() {
    let packet = plain([0x06, 0, 0], &CODE);
    let decoded = decode_packet(&packet).unwrap();
    let expected = Isrc2 { code: CODE };
    assert_eq!(decoded.value, DataIslandPacket::Isrc2(expected));
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(expected), packet);
}

#[test]
fn isrc_reserved_bytes_are_warned() {
    use crate::warn::IsrcWarning;

    // (type, byte, bits): HB1's unused bits, HB2, and the body after the code.
    for (type_code, byte, bits) in [
        (0x05u8, 1usize, 0x38u8),
        (0x05, 2, 0x01),
        (0x05, 19, 0x01),
        (0x05, 30, 0x80),
        (0x06, 1, 0x01),
        (0x06, 2, 0x02),
        (0x06, 19, 0x03),
        (0x06, 30, 0x04),
    ] {
        let mut packet = plain([type_code, 0, 0], &CODE);
        packet[byte] = bits;
        let decoded = decode_packet(&packet).unwrap();
        let expected = Warning::Isrc(IsrcWarning::ReservedBitsSet {
            byte: byte as u8,
            bits,
        });
        assert_eq!(decoded.iter_warnings().count(), 1, "{type_code} {byte}");
        assert!(decoded.iter_warnings().all(|w| *w == expected));
    }
}

#[test]
fn isrc1_status_over_3_bits_is_refused() {
    let largest = Isrc1 {
        status: 7,
        ..Isrc1::default()
    };
    assert!(largest.into_packets().is_ok());
    let value = Isrc1 {
        status: 8,
        ..largest
    };
    assert_eq!(
        value.into_packets().map(|_| ()),
        Err(EncodeError::FieldOutOfRange { field: "status" })
    );
}

#[test]
fn gamut_header_fields_are_where_the_packet_has_them() {
    let data: [u8; 28] = core::array::from_fn(|i| 0x20 + i as u8);
    // HB1: next field, profile 5, affected 9. HB2: no current GBD, sequence 2, current 6.
    let packet = plain([0x0A, 0x80 | 0x50 | 0x09, 0x80 | 0x20 | 0x06], &data);
    let decoded = decode_packet(&packet).unwrap();
    let expected = GamutMetadata {
        affected_gamut_seq_num: 9,
        gbd_profile: 5,
        next_field: true,
        current_gamut_seq_num: 6,
        packet_sequence: 2,
        no_current_gbd: true,
        data,
    };
    assert_eq!(decoded.value, DataIslandPacket::GamutMetadata(expected));
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(expected), packet);
    // The flags off.
    assert_eq!(send(GamutMetadata::default()), plain([0x0A, 0, 0], &[]));
}

#[test]
fn gamut_reserved_bit_is_warned() {
    let decoded = decode_packet(&plain([0x0A, 0, 0x40], &[])).unwrap();
    let expected = Warning::GamutMetadata(crate::warn::GamutMetadataWarning::ReservedBitsSet {
        byte: 2,
        bits: 0x40,
    });
    assert_eq!(decoded.iter_warnings().count(), 1);
    assert!(decoded.iter_warnings().all(|w| *w == expected));
}

#[test]
fn gamut_fields_too_wide_are_refused() {
    let largest = GamutMetadata {
        affected_gamut_seq_num: 15,
        gbd_profile: 7,
        current_gamut_seq_num: 15,
        packet_sequence: 3,
        ..GamutMetadata::default()
    };
    assert!(largest.into_packets().is_ok());
    for (value, field) in [
        (
            GamutMetadata {
                affected_gamut_seq_num: 16,
                ..largest
            },
            "affected_gamut_seq_num",
        ),
        (
            GamutMetadata {
                gbd_profile: 8,
                ..largest
            },
            "gbd_profile",
        ),
        (
            GamutMetadata {
                current_gamut_seq_num: 16,
                ..largest
            },
            "current_gamut_seq_num",
        ),
        (
            GamutMetadata {
                packet_sequence: 4,
                ..largest
            },
            "packet_sequence",
        ),
    ] {
        assert_eq!(
            value.into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange { field })
        );
    }
}

#[test]
fn gamut_flags_are_off_when_only_their_bits_are_clear() {
    let decoded = decode_packet(&plain([0x0A, 0x7F, 0x3F], &[])).unwrap();
    let DataIslandPacket::GamutMetadata(value) = decoded.value else {
        panic!("expected gamut metadata, got {:?}", decoded.value);
    };
    assert!(!value.next_field && !value.no_current_gbd);
}

#[test]
fn a_phase_without_a_depth_is_warned_when_read_and_written() {
    let warning = GeneralControlWarning::PhaseWithoutDepth { phase: 2 };
    let packet = repeated([0x03, 0, 0], [0, 0x20, 0, 0, 0, 0, 0]);
    let (value, decoded) = gcp(&packet);
    assert!(warned(&decoded, warning.clone()));
    assert_eq!(decoded.iter_warnings().count(), 1);
    let encoded = value.into_packets().unwrap();
    assert!(encoded.iter_warnings().eq([warning].iter()));
    // With a depth, or without a phase, there is nothing to say.
    for sb1 in [0x24u8, 0x00] {
        let (_, decoded) = gcp(&repeated([0x03, 0, 0], [0, sb1, 0, 0, 0, 0, 0]));
        assert!(decoded.iter_warnings().next().is_none());
    }
}

/// Type 0x20 is a packet this crate does not read.
#[test]
fn type_0x20_is_unknown() {
    let mut packet = [0u8; 31];
    packet[0] = 0x20;
    packet[2] = 28;
    assert_eq!(
        decode_packet(&packet).unwrap().value,
        DataIslandPacket::Unknown { packet }
    );
}

/// A body whose bytes differ, so that a shifted copy shows.
fn counting_body() -> [u8; 28] {
    core::array::from_fn(|i| i as u8 + 1)
}

fn emp(header: [u8; 3]) -> (EmpPacket, Decoded<DataIslandPacket, Warning>, [u8; 31]) {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&header);
    packet[3..].copy_from_slice(&counting_body());
    let decoded = decode_packet(&packet).unwrap();
    let DataIslandPacket::ExtendedMetadata(value) = decoded.value else {
        panic!(
            "expected an Extended Metadata Packet, got {:?}",
            decoded.value
        );
    };
    (value, decoded, packet)
}

#[test]
fn extended_metadata_packet_fields_are_in_the_header() {
    for (hb1, first, last) in [
        (0x00, false, false),
        (0x80, true, false),
        (0x40, false, true),
        (0xC0, true, true),
    ] {
        // HB2 is over 27, which in an InfoFrame would be a truncated length.
        let (value, decoded, packet) = emp([0x7F, hb1, 0xFF]);
        let expected = EmpPacket {
            first,
            last,
            sequence_index: 0xFF,
            body: counting_body(),
        };
        assert_eq!(value, expected, "HB1 {hb1:#04x}");
        assert!(decoded.iter_warnings().next().is_none());
        assert_eq!(send(expected), packet);
    }
}

#[test]
fn extended_metadata_reserved_bits_are_warned_and_not_sent_back() {
    let (value, decoded, _) = emp([0x7F, 0xBF, 3]);
    assert!(value.first && !value.last);
    assert_eq!(value.sequence_index, 3);
    let mut warnings = decoded.iter_warnings();
    let expected = Warning::Emp(EmpWarning::ReservedBitsSet {
        byte: 1,
        bits: 0x3F,
    });
    assert_eq!(warnings.next(), Some(&expected));
    assert_eq!(warnings.next(), None);
    assert_eq!(send(value)[1], 0x80);
}
