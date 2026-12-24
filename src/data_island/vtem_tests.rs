//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;

fn send(vtem: Vtem) -> [u8; 31] {
    vtem.into_packets().unwrap().value.next().unwrap()
}

/// A packet with these bytes from PB0, and zeros after them.
fn packet(body: [u8; 11]) -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x7F, 0xC0, 0]);
    packet[3..14].copy_from_slice(&body);
    packet
}

fn vrr() -> Vtem {
    Vtem {
        vrr_enable: true,
        base_vertical_front_porch: 8,
        base_refresh_rate: 120,
        ..Vtem::default()
    }
}

#[test]
fn a_vrr_set_is_one_packet() {
    // VFR; ID 1, tag 1, length 4; VRR on, porch 8, 120 Hz.
    assert_eq!(
        send(vrr()),
        packet([0x04, 0, 1, 0, 1, 0, 4, 0x01, 8, 0x00, 120])
    );
}

#[test]
fn a_qms_set_has_sync_and_each_field_has_its_bits() {
    let vtem = Vtem {
        m_const: true,
        qms_enable: true,
        reduced_blanking: true,
        base_vertical_front_porch: 0xAB,
        base_refresh_rate: 0x2CD,
        next_transfer_rate: 0x15,
        ..Vtem::default()
    };
    // MD2: rate 0x15 in bits 7 to 3, reduced blanking, rate bits 9 and 8.
    let expected = packet([0x06, 0, 1, 0, 1, 0, 4, 0x06, 0xAB, 0xAE, 0xCD]);
    assert_eq!(send(vtem), expected);
    let decoded = Vtem::decode(&expected[10..14]).unwrap();
    assert_eq!(decoded.value, vtem);
    assert!(decoded.iter_warnings().next().is_none());
}

#[test]
fn the_fva_factor_is_in_the_top_of_md0_less_one() {
    let vtem = Vtem {
        fva_factor: 16,
        ..Vtem::default()
    };
    let sent = send(vtem);
    // FVA is a feature, so the length is 4.
    assert_eq!(sent[9], 4);
    assert_eq!(sent[10], 0xF0);
    assert_eq!(Vtem::decode(&sent[10..14]).unwrap().value, vtem);
}

#[test]
fn a_set_with_nothing_on_has_length_0_and_keeps_the_base_timing() {
    let off = Vtem {
        vrr_enable: false,
        m_const: true,
        ..vrr()
    };
    let sent = send(off);
    assert_eq!(&sent[8..10], [0, 0]);
    assert_eq!(&sent[10..14], [0x02, 8, 0x00, 120]);
}

#[test]
fn length_0_can_wait_for_every_field_to_be_zero() {
    let options = VtemEncodeOptions {
        empty_when: VtemEmptyWhen::AllZero,
    };
    let length = |vtem: Vtem| {
        let mut packets = vtem
            .into_packets_with(vtem.header(), options)
            .unwrap()
            .value;
        packets.next().unwrap()[9]
    };
    assert_eq!(length(Vtem::default()), 0);
    let base_only = Vtem {
        base_refresh_rate: 60,
        ..Vtem::default()
    };
    assert_eq!(length(base_only), 4);
}

#[test]
fn a_header_of_the_callers_is_sent() {
    let vtem = vrr();
    let mut header = vtem.header();
    header.new = true;
    header.end = true;
    header.sync = true;
    let mut packets = vtem
        .into_packets_with(header, VtemEncodeOptions::default())
        .unwrap()
        .value;
    assert_eq!(packets.next().unwrap()[3], 0xC6);
}

#[test]
fn features_no_sender_joins_are_warned_both_ways() {
    let vtem = Vtem {
        vrr_enable: true,
        qms_enable: true,
        fva_factor: 2,
        ..Vtem::default()
    };
    let expected = [EmpWarning::VrrWithQms, EmpWarning::FvaWithQms];
    let sent = vtem.into_packets().unwrap();
    assert!(sent.iter_warnings().eq(&expected));
    let read = Vtem::decode(&[0x15, 0, 0, 0]).unwrap();
    assert_eq!(read.value, vtem);
    assert!(read.iter_warnings().eq(&expected));
}

#[test]
fn reading_takes_4_bytes_or_none() {
    assert_eq!(Vtem::decode(&[]).unwrap().value, Vtem::default());
    for len in 1..4u8 {
        assert_eq!(
            Vtem::decode(&[1, 2, 3][..usize::from(len)]).err(),
            Some(DecodeError::LengthTooShort {
                length: len,
                needed: 4
            })
        );
    }
    let longer = Vtem::decode(&[0x09, 0, 0, 0, 7]).unwrap();
    assert!(longer.value.vrr_enable);
    assert!(longer.iter_warnings().eq(&[
        EmpWarning::ReservedDataBitsSet {
            index: 0,
            bits: 0x08
        },
        EmpWarning::LongerThanContent { length: 5 },
    ]));
}

#[test]
fn a_value_its_field_cannot_hold_is_refused() {
    let refused = |vtem: Vtem, field| {
        assert_eq!(
            vtem.into_packets().map(|_| ()),
            Err(EncodeError::FieldOutOfRange { field })
        );
    };
    for fva_factor in [0, 17] {
        let vtem = Vtem {
            fva_factor,
            ..Vtem::default()
        };
        refused(vtem, "fva_factor");
    }
    refused(
        Vtem {
            base_refresh_rate: 1024,
            ..Vtem::default()
        },
        "base_refresh_rate",
    );
    refused(
        Vtem {
            next_transfer_rate: 32,
            ..Vtem::default()
        },
        "next_transfer_rate",
    );
}

#[test]
fn the_data_bytes_and_length_are_had_without_a_packet() {
    let options = VtemEncodeOptions::default();
    assert_eq!(vrr().to_bytes(), Ok([0x01, 8, 0x00, 120]));
    assert_eq!(vrr().data_len(options), 4);
    assert_eq!(Vtem::default().data_len(options), 0);
}

#[test]
fn a_packet_gives_the_base_timing_of_a_set_of_length_0() {
    let off = Vtem {
        vrr_enable: false,
        ..vrr()
    };
    let mut body = [0u8; 28];
    body[..11].copy_from_slice(&[0x04, 0, 1, 0, 1, 0, 0, 0x00, 8, 0x00, 120]);
    let packet = EmpPacket {
        first: true,
        last: true,
        sequence_index: 0,
        body,
    };
    let decoded = Vtem::decode_packet(&packet).unwrap().unwrap();
    assert_eq!(decoded.value.header, off.header());
    assert_eq!(decoded.value.vtem, off);
    assert_eq!(decoded.value.length, 0);
    assert!(decoded.iter_warnings().next().is_none());

    for (first, last, index, value) in [
        (false, true, 2, 1),
        (true, false, 2, 1),
        (true, true, 2, 9),
        (true, true, 4, 2),
    ] {
        let mut other = EmpPacket {
            first,
            last,
            ..packet
        };
        other.body[index] = value;
        assert!(Vtem::decode_packet(&other).unwrap().is_none());
    }

    let mut on = packet;
    on.body[6] = 4;
    let decoded = Vtem::decode_packet(&on).unwrap().unwrap();
    assert!(decoded.iter_warnings().next().is_none());

    let mut short = packet;
    short.body[6] = 3;
    assert!(Vtem::decode_packet(&short).is_err());
    let mut long = packet;
    long.body[6] = 5;
    let decoded = Vtem::decode_packet(&long).unwrap().unwrap();
    assert!(
        decoded
            .iter_warnings()
            .eq(&[EmpWarning::LongerThanContent { length: 5 }])
    );
}

#[test]
fn the_largest_value_of_each_field_is_sent() {
    let vtem = Vtem {
        base_refresh_rate: 1023,
        next_transfer_rate: 31,
        ..Vtem::default()
    };
    assert_eq!(vtem.to_bytes(), Ok([0x00, 0, 0xFB, 0xFF]));
}

/// A video timing packet on its own, with these bytes from PB0.
fn lone(bytes: &[u8]) -> EmpPacket {
    let mut body = [0u8; 28];
    body[..bytes.len()].copy_from_slice(bytes);
    EmpPacket {
        first: true,
        last: true,
        sequence_index: 0,
        body,
    }
}

fn packet_warnings(packet: &EmpPacket, expected: &[EmpWarning]) {
    let decoded = Vtem::decode_packet(packet).unwrap().unwrap();
    assert!(
        decoded.iter_warnings().eq(expected),
        "{:?}",
        decoded.iter_warnings().next()
    );
}

#[test]
fn a_packets_reserved_bits_and_trailing_bytes_are_warned() {
    let packet = lone(&[0x05, 0xFF, 1, 0, 1, 0, 4, 0x01, 8, 0, 120, 0xAA]);
    packet_warnings(
        &packet,
        &[
            EmpWarning::DataAfterLength,
            EmpWarning::ReservedBitsSet { byte: 3, bits: 1 },
            EmpWarning::ReservedBitsSet {
                byte: 4,
                bits: 0xFF,
            },
        ],
    );
    // With a longer length the bytes are data.
    let longer = lone(&[0x04, 0, 1, 0, 1, 0, 5, 0x01, 8, 0, 120, 0xAA]);
    packet_warnings(&longer, &[EmpWarning::LongerThanContent { length: 5 }]);
}

#[test]
fn a_packet_that_contradicts_its_length_of_0_is_warned() {
    for md0 in [0x01, 0x04, 0x10] {
        let packet = lone(&[0x04, 0, 1, 0, 1, 0, 0, md0]);
        packet_warnings(&packet, &[EmpWarning::FeatureInEmptySet]);
    }
    // M_CONST is not a feature.
    packet_warnings(&lone(&[0x04, 0, 1, 0, 1, 0, 0, 0x02]), &[]);
    let on = lone(&[0x04, 0, 1, 0, 1, 0, 4, 0x01]);
    assert_eq!(Vtem::decode_packet(&on).unwrap().unwrap().value.length, 4);
    packet_warnings(&on, &[]);
}

#[test]
fn a_packet_an_assembler_would_refuse_is_warned() {
    let mut packet = lone(&[0x04, 0, 1, 0, 1, 0, 21]);
    packet_warnings(&packet, &[EmpWarning::LongerThanContent { length: 21 }]);
    packet.body[6] = 22;
    packet.sequence_index = 7;
    packet_warnings(
        &packet,
        &[
            EmpWarning::LongerThanContent { length: 22 },
            EmpWarning::Incomplete {
                length: 22,
                received: 21,
            },
            EmpWarning::OutOfOrder {
                expected: 0,
                found: 7,
                count: 1,
            },
        ],
    );
}
