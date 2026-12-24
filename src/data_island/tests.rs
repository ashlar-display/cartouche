//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;
use crate::encode::IntoPackets;
use crate::error::EncodeError;
use crate::warn::GeneralControlWarning;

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
        let packet = repeated([0x03, 0, 0], [0, phase << 4, 0, 0, 0, 0, 0]);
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
    // An InfoFrame type from 0x80, and Dynamic HDR below it.
    for type_code in [0x80u8, 0x82, 0x20] {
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
