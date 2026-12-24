//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;

/// Data whose bytes differ from their neighbours, so that a shifted copy shows.
fn counting<const N: usize>() -> [u8; N] {
    core::array::from_fn(|i| (i % 251) as u8 + 1)
}

fn set(data: &[u8]) -> EmpSet<'_> {
    EmpSet {
        header: EmpSetHeader {
            vfr: true,
            organization_id: 1,
            data_set_tag: 0x0203,
            ..EmpSetHeader::default()
        },
        data,
    }
}

fn keep_previous() -> EmpEncodeOptions {
    EmpEncodeOptions {
        padding: EmpPadding::KeepPrevious,
    }
}

#[test]
fn a_short_set_is_one_packet_with_the_header_and_the_data() {
    let mut packets = set(&[0xAA, 0xBB]).into_packets().unwrap().value;
    let mut expected = [0u8; 31];
    expected[..12].copy_from_slice(&[
        0x7F, 0xC0, 0, // First and last.
        0x04, 0, 1, 0x02, 0x03, 0x00, 0x02, // VFR, ID, tag, length.
        0xAA, 0xBB,
    ]);
    assert_eq!(packets.len(), 1);
    assert_eq!(packets.next(), Some(expected));
    assert_eq!(packets.len(), 0);
    assert_eq!(packets.next(), None);
}

#[test]
fn a_set_without_data_is_one_packet() {
    let mut packets = set(&[]).into_packets().unwrap().value;
    let packet = packets.next().unwrap();
    assert_eq!(packet[1], 0xC0);
    assert_eq!(&packet[8..10], [0, 0]);
    assert!(packet[10..].iter().all(|&b| b == 0));
    assert_eq!(packets.next(), None);
}

#[test]
fn each_flag_has_its_bit() {
    let flags = |header: EmpSetHeader| {
        let set = EmpSet { header, data: &[] };
        set.into_packets().unwrap().value.next().unwrap()[3]
    };
    let none = EmpSetHeader::default();
    assert_eq!(flags(none), 0);
    assert_eq!(flags(EmpSetHeader { new: true, ..none }), 0x80);
    assert_eq!(flags(EmpSetHeader { end: true, ..none }), 0x40);
    assert_eq!(flags(EmpSetHeader { afr: true, ..none }), 0x08);
    assert_eq!(flags(EmpSetHeader { vfr: true, ..none }), 0x04);
    assert_eq!(flags(EmpSetHeader { sync: true, ..none }), 0x02);
    for code in 0..4 {
        let data_set_type = DataSetType::from_code(code);
        assert_eq!(data_set_type.code(), code);
        let header = EmpSetHeader {
            data_set_type,
            ..none
        };
        assert_eq!(flags(header), code << 4);
    }
    assert_eq!(DataSetType::from_code(0xFD), DataSetType::PeriodicDynamic);
}

#[test]
fn data_runs_over_packets_of_21_then_28_bytes() {
    let data: [u8; 50] = counting();
    let mut packets = set(&data).into_packets().unwrap().value;
    assert_eq!(packets.len(), 3);

    let first = packets.next().unwrap();
    assert_eq!(&first[..3], [0x7F, 0x80, 0]);
    assert_eq!(&first[8..10], [0, 50]);
    assert_eq!(first[10..], data[..21]);

    let middle = packets.next().unwrap();
    assert_eq!(&middle[..3], [0x7F, 0x00, 1]);
    assert_eq!(middle[3..], data[21..49]);

    let last = packets.next().unwrap();
    assert_eq!(&last[..3], [0x7F, 0x40, 2]);
    assert_eq!(last[3], data[49]);
    assert!(last[4..].iter().all(|&b| b == 0));
    assert_eq!(packets.next(), None);
}

#[test]
fn a_set_that_fills_its_packets_has_no_empty_one() {
    for (len, count) in [(21, 1), (22, 2), (49, 2), (50, 3)] {
        let data: [u8; 50] = counting();
        let packets = set(&data[..len]).into_packets().unwrap().value;
        assert_eq!(packets.len(), count, "{len} bytes");
        assert_eq!(packets.count(), count, "{len} bytes");
    }
}

#[test]
fn keep_previous_pads_with_the_packet_before() {
    let data: [u8; 50] = counting();
    let mut packets = set(&data).into_packets_with(keep_previous()).unwrap().value;
    let _first = packets.next().unwrap();
    let middle = packets.next().unwrap();
    let last = packets.next().unwrap();
    assert_eq!(last[3], data[49]);
    assert_eq!(last[4..], middle[4..]);
}

#[test]
fn keep_previous_has_zeros_in_a_set_of_one_packet() {
    let packet = set(&[1])
        .into_packets_with(keep_previous())
        .unwrap()
        .value
        .next()
        .unwrap();
    assert!(packet[11..].iter().all(|&b| b == 0));
}

#[test]
fn a_set_holds_7161_bytes_and_no_more() {
    let data: [u8; 7162] = counting();
    let mut packets = set(&data[..7161]).into_packets().unwrap().value;
    assert_eq!(packets.len(), 256);
    let last = packets.nth(255).unwrap();
    assert_eq!(&last[1..3], [0x40, 255]);
    assert_eq!(last[3..], data[7161 - 28..7161]);
    assert_eq!(packets.next(), None);

    assert_eq!(
        set(&data).into_packets().map(|_| ()),
        Err(EncodeError::FieldOutOfRange { field: "data" })
    );
}
