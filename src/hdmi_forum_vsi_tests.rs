use super::*;
use crate::encode::IntoPackets;

/// A packet put together by hand: the header, the OUI, the version byte and what follows.
fn sent(length: u8, from_pb5: &[u8]) -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x81, 1, length]);
    packet[4..8].copy_from_slice(&[0xD8, 0x5D, 0xC4, 1]);
    packet[8..8 + from_pb5.len()].copy_from_slice(from_pb5);
    packet[3] = crate::checksum::expected_checksum(&packet);
    packet
}

fn decoded(packet: &[u8; 31]) -> Decoded<HdmiForumVsi, HdmiForumVsiWarning> {
    HdmiForumVsi::decode(packet).unwrap()
}

/// Whether decoding `packet` warns of exactly these, in order. No `Vec`: the tests run
/// without `alloc` too.
fn warns(packet: &[u8; 31], expected: &[HdmiForumVsiWarning]) -> bool {
    decoded(packet).iter_warnings().eq(expected.iter())
}

fn encoded(frame: HdmiForumVsi) -> [u8; 31] {
    frame.into_packets().unwrap().value.next().unwrap()
}

const PLAIN: HdmiForumVsi = HdmiForumVsi {
    allm: false,
    deep_color: None,
    three_d: None,
    padding: 0,
};

fn side_by_side() -> ThreeD {
    let mut data = [0; 21];
    data[0] = 0x40;
    ThreeD {
        structure: 8,
        flags: 0,
        data,
        data_len: 1,
    }
}

/// What NVIDIA, AMD, Amlogic and Rockchip send for ALLM.
#[test]
fn allm_as_senders_write_it() {
    let packet = sent(5, &[0x02]);
    assert!(warns(&packet, &[]));
    let frame = decoded(&packet).value;
    assert_eq!(
        frame,
        HdmiForumVsi {
            allm: true,
            ..PLAIN
        }
    );
    assert_eq!(encoded(frame), packet);
}

/// AMD's codes: 1, 3, 5 and 9 for 8, 10, 12 and 16 bits.
#[test]
fn deep_color_codes() {
    for (code, bits) in [(1, 8), (3, 10), (5, 12), (9, 16)] {
        let packet = sent(5, &[code << 4]);
        assert!(warns(&packet, &[]));
        let frame = decoded(&packet).value;
        assert_eq!(frame.deep_color, Some(bits));
        assert!(!frame.allm);
        assert_eq!(encoded(frame), packet);
    }
}

#[test]
fn a_deep_color_code_with_no_meaning_is_warned_of() {
    for code in [10, 15] {
        let packet = sent(5, &[code << 4]);
        assert_eq!(decoded(&packet).value.deep_color, None);
        let unknown = HdmiForumVsiWarning::UnknownEnumValue {
            field: "deep_color",
            raw: code,
        };
        assert!(warns(&packet, &[unknown]));
    }
}

#[test]
fn a_bit_depth_with_no_code_is_refused() {
    for bits in [0, 7, 17] {
        let frame = HdmiForumVsi {
            deep_color: Some(bits),
            ..PLAIN
        };
        let field = "deep_color";
        assert_eq!(
            frame.into_packets().err(),
            Some(EncodeError::FieldOutOfRange { field })
        );
    }
}

/// 3D: the structure in PB6's high nibble, what it announces from PB7.
#[test]
fn three_d_is_read_and_written() {
    let packet = sent(7, &[0x01, 0x80, 0x40]);
    assert!(warns(&packet, &[]));
    let frame = decoded(&packet).value;
    assert_eq!(frame.three_d, Some(side_by_side()));
    assert_eq!(encoded(frame), packet);

    // Frame packing, as AMD sends it: PB6 is all zero and still counted.
    let packet = sent(6, &[0x01]);
    assert!(warns(&packet, &[]));
    let frame = decoded(&packet).value;
    assert_eq!(frame.three_d.as_ref().unwrap().data_len, 0);
    assert_eq!(encoded(frame), packet);

    let three_d = decoded(&sent(6, &[0x01, 0x6A])).value.three_d.unwrap();
    assert_eq!((three_d.structure, three_d.flags), (6, 0x0A));
}

#[test]
fn every_byte_of_3d_data_is_kept() {
    let mut from_pb5 = [0xAB; 23];
    from_pb5[0] = 0x01;
    let packet = sent(27, &from_pb5);
    assert!(warns(&packet, &[]));
    let frame = decoded(&packet).value;
    assert_eq!(frame.three_d.as_ref().unwrap().data, [0xAB; 21]);
    assert_eq!(encoded(frame), packet);
}

#[test]
fn what_3d_cannot_hold_is_refused() {
    let refused = |change: fn(&mut ThreeD)| {
        let mut three_d = side_by_side();
        change(&mut three_d);
        let frame = HdmiForumVsi {
            three_d: Some(three_d),
            padding: 0,
            ..PLAIN
        };
        frame.into_packets().map(|_| ()).err()
    };
    let out = |field| Some(EncodeError::FieldOutOfRange { field });
    assert_eq!(refused(|d| d.structure = 16), out("3d_structure"));
    assert_eq!(refused(|d| d.flags = 16), out("3d_flags"));
    assert_eq!(refused(|d| d.data_len = 22), out("data_len"));
    assert_eq!(
        refused(|d| d.data_len = 0),
        Some(EncodeError::DataBeyondCount { field: "data" })
    );
    assert_eq!(refused(|d| (d.structure, d.flags) = (15, 15)), None);
    assert_eq!(refused(|d| d.data_len = 21), None);
}

#[test]
fn a_header_no_sender_writes_is_warned_of() {
    let header = |packet: &[u8; 31], field, found| {
        decoded(packet)
            .iter_warnings()
            .filter(|w| matches!(w, HdmiForumVsiWarning::UnexpectedHeader { .. }))
            .eq([HdmiForumVsiWarning::UnexpectedHeader { field, found }].iter())
    };
    let mut packet = sent(5, &[0]);
    packet[1] = 2;
    assert!(header(&packet, "version", 2));
    packet[1] = 1;
    packet[7] = 0;
    assert!(header(&packet, "data_version", 0));
    // Without 3D the length is 5 or 6; with it, 6 or more.
    assert!(header(&sent(4, &[0]), "length", 4));
    assert!(header(&sent(7, &[0]), "length", 7));
    assert!(header(&sent(5, &[0x01]), "length", 5));
}

#[test]
fn reserved_bits_and_unread_bytes_are_warned_of() {
    for bit in [2, 3] {
        let reserved = HdmiForumVsiWarning::ReservedFieldNonZero { byte: 8, bit };
        assert!(warns(&sent(5, &[1 << bit]), &[reserved]));
    }
    let dropped = |byte| HdmiForumVsiWarning::ReservedBitsSet { byte, bits: 0xB0 };
    // Without 3D, PB6 is the first byte nobody reads.
    assert!(warns(&sent(5, &[0, 0xB0]), &[dropped(9)]));
    // With it, the first byte past the length is.
    assert!(warns(&sent(7, &[0x01, 0, 0, 0xB0]), &[dropped(11)]));
}

#[test]
fn checksum_mismatch_warning() {
    let mut packet = sent(5, &[0x02]);
    let expected = packet[3];
    packet[3] = expected.wrapping_add(1);
    let mismatch = HdmiForumVsiWarning::ChecksumMismatch {
        expected,
        found: packet[3],
    };
    assert!(warns(&packet, &[mismatch]));
}

#[test]
fn truncated_length_is_error() {
    let mut packet = sent(5, &[0]);
    packet[2] = 28;
    assert!(matches!(
        HdmiForumVsi::decode(&packet),
        Err(DecodeError::Truncated { claimed: 28 })
    ));
}

/// A 2D frame's length is kept: 5 from most senders, 6 from Xilinx's, and longer for a
/// receiver that asks for it.
#[test]
fn a_2d_frame_keeps_its_length() {
    for (length, padding) in [(5, 0), (6, 1), (7, 2), (27, 22)] {
        let packet = sent(length, &[0x02]);
        let frame = decoded(&packet).value;
        assert_eq!(frame.padding, padding);
        assert_eq!(encoded(frame), packet);
    }
    assert!(warns(&sent(6, &[0x02]), &[]));
}

#[test]
fn padding_that_does_not_fit_is_refused() {
    let refused = |padding, three_d| {
        let frame = HdmiForumVsi {
            padding,
            three_d,
            ..PLAIN
        };
        frame.into_packets().map(|_| ()).err()
    };
    let out = Some(EncodeError::FieldOutOfRange { field: "padding" });
    assert_eq!(refused(23, None), out);
    assert_eq!(refused(22, None), None);
    assert_eq!(refused(1, Some(side_by_side())), out);
}

#[cfg(feature = "serde")]
#[test]
fn hdmi_forum_vsi_round_trip() {
    let vsi = HdmiForumVsi {
        allm: true,
        deep_color: Some(10),
        three_d: Some(side_by_side()),
        padding: 0,
    };
    let json = serde_json::to_string(&vsi).unwrap();
    let back: HdmiForumVsi = serde_json::from_str(&json).unwrap();
    assert_eq!(vsi, back);
}

/// A length short of PB5 is no padding, not a padding that wrapped.
#[test]
fn a_2d_frame_shorter_than_pb5_has_no_padding() {
    for length in 0..5 {
        let frame = decoded(&sent(length, &[0x02])).value;
        assert_eq!(frame.padding, 0);
        assert_eq!(encoded(frame), sent(5, &[0x02]));
    }
}
