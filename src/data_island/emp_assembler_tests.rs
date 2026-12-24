//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;
use crate::data_island::DataSetType;

/// A packet of a set: `flags` is HB1, and the body is zeros after `bytes`.
fn packet(flags: u8, sequence_index: u8, bytes: &[u8]) -> EmpPacket {
    let mut body = [0u8; 28];
    body[..bytes.len()].copy_from_slice(bytes);
    EmpPacket {
        first: flags & 0x80 != 0,
        last: flags & 0x40 != 0,
        sequence_index,
        body,
    }
}

const FIRST: u8 = 0x80;
const MIDDLE: u8 = 0;
const LAST: u8 = 0x40;
const ONLY: u8 = 0xC0;

/// A first packet of a set of `length` bytes, whose data bytes are 1 to 21.
fn first(flags: u8, length: u8) -> EmpPacket {
    let mut bytes = [0u8; 28];
    bytes[..7].copy_from_slice(&[0, 0, 1, 0, 2, 0, length]);
    for i in 0..usize::from(length).min(21) {
        bytes[7 + i] = i as u8 + 1;
    }
    packet(flags, 0, &bytes)
}

fn options(broken_sets: BrokenSets) -> EmpAssemblerOptions {
    EmpAssemblerOptions { broken_sets }
}

/// Push `packets`, which complete no set before the last, and check what the last gives.
fn last_of<'a>(
    assembler: &'a mut EmpAssembler<'_>,
    packets: &[EmpPacket],
) -> Decoded<EmpSet<'a>, EmpWarning> {
    let (last, before) = packets.split_last().unwrap();
    for packet in before {
        assert!(assembler.push(packet).unwrap().is_none());
    }
    assembler.push(last).unwrap().unwrap()
}

fn warnings_are(decoded: &Decoded<EmpSet<'_>, EmpWarning>, expected: &[EmpWarning]) {
    assert!(
        decoded.iter_warnings().eq(expected),
        "{:?}",
        decoded.iter_warnings().next()
    );
}

#[test]
fn the_header_is_read_from_the_first_packet() {
    let mut buffer = [0; 8];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    // New, data set type 2, VFR, sync; ID 1, tag 0x0203, length 2.
    let only = packet(ONLY, 0, &[0xA6, 0, 1, 0x02, 0x03, 0, 2, 0xAA, 0xBB]);
    let decoded = assembler.push(&only).unwrap().unwrap();
    let header = EmpSetHeader {
        new: true,
        end: false,
        data_set_type: DataSetType::Unique,
        afr: false,
        vfr: true,
        sync: true,
        organization_id: 1,
        data_set_tag: 0x0203,
    };
    assert_eq!(decoded.value.header, header);
    assert_eq!(decoded.value.data, [0xAA, 0xBB]);
    warnings_are(&decoded, &[]);
}

#[test]
fn end_and_afr_are_read() {
    let mut buffer = [0; 1];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    let only = packet(ONLY, 0, &[0x48]);
    let header = assembler.push(&only).unwrap().unwrap().value.header;
    assert!(header.end && header.afr);
    assert!(!header.new && !header.vfr && !header.sync);
}

#[test]
fn a_set_of_three_packets_is_put_together() {
    let mut buffer = [0; 50];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    let packets = [
        first(FIRST, 50),
        packet(MIDDLE, 1, &[0x11; 28]),
        packet(LAST, 2, &[0x22]),
    ];
    let decoded = last_of(&mut assembler, &packets);
    assert_eq!(decoded.value.data.len(), 50);
    assert_eq!(decoded.value.data[..3], [1, 2, 3]);
    assert_eq!(decoded.value.data[20..23], [21, 0x11, 0x11]);
    assert_eq!(decoded.value.data[48..], [0x11, 0x22]);
    warnings_are(&decoded, &[]);
    assert_eq!(assembler.finish().map(|set| set.is_some()), Ok(false));
}

#[test]
fn reserved_bits_and_bytes_after_the_data_are_warned() {
    let mut buffer = [0; 8];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    let only = packet(ONLY, 0, &[0x01, 0x80, 0, 0, 0, 0, 1, 0xAA, 0, 0xBB]);
    let decoded = assembler.push(&only).unwrap().unwrap();
    assert_eq!(decoded.value.data, [0xAA]);
    warnings_are(
        &decoded,
        &[
            EmpWarning::DataAfterLength,
            EmpWarning::ReservedBitsSet { byte: 3, bits: 1 },
            EmpWarning::ReservedBitsSet {
                byte: 4,
                bits: 0x80,
            },
        ],
    );
}

#[test]
fn a_length_over_the_buffer_is_refused_at_the_first_packet() {
    for broken_sets in [BrokenSets::Reject, BrokenSets::Accept] {
        let mut buffer = [0; 29];
        let mut assembler = EmpAssembler::new(&mut buffer, options(broken_sets));
        assert_eq!(
            assembler.push(&first(FIRST, 30)).err(),
            Some(EmpAssemblyError::BufferTooSmall { needed: 30 })
        );
        // The rest of the set is passed over, and the next set is read.
        assert!(assembler.push(&packet(LAST, 1, &[1])).unwrap().is_none());
        assert!(assembler.push(&first(ONLY, 2)).unwrap().is_some());
    }
}

#[test]
fn a_set_without_its_first_packet_is_reported_once() {
    for broken_sets in [BrokenSets::Reject, BrokenSets::Accept] {
        let mut buffer = [0; 64];
        let mut assembler = EmpAssembler::new(&mut buffer, options(broken_sets));
        let orphan = EmpAssemblyError::NoFirstPacket { sequence_index: 1 };
        assert_eq!(
            assembler.push(&packet(MIDDLE, 1, &[])).err(),
            Some(orphan.clone())
        );
        assert!(assembler.push(&packet(MIDDLE, 2, &[])).unwrap().is_none());
        assert!(assembler.push(&packet(LAST, 3, &[])).unwrap().is_none());
        // That set is over, so another without a first packet is reported again.
        assert_eq!(assembler.push(&packet(LAST, 1, &[])).err(), Some(orphan));
    }
}

#[test]
fn a_packet_out_of_order_is_rejected_by_default() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    assert_eq!(
        assembler.push(&packet(MIDDLE, 2, &[])).err(),
        Some(EmpAssemblyError::OutOfOrder {
            expected: 1,
            found: 2
        })
    );
    assert!(assembler.push(&packet(LAST, 3, &[])).unwrap().is_none());
    assert_eq!(assembler.finish().map(|set| set.is_some()), Ok(false));
}

#[test]
fn a_packet_out_of_order_can_be_accepted() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, options(BrokenSets::Accept));
    let packets = [first(FIRST, 50), packet(LAST, 2, &[0x22; 28])];
    let decoded = last_of(&mut assembler, &packets);
    assert_eq!(decoded.value.data.len(), 49);
    warnings_are(
        &decoded,
        &[
            EmpWarning::Incomplete {
                length: 50,
                received: 49,
            },
            EmpWarning::OutOfOrder {
                expected: 1,
                found: 2,
                count: 1,
            },
        ],
    );
}

#[test]
fn a_first_packet_with_a_sequence_index_is_out_of_order() {
    let mut buffer = [0; 8];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    let mut only = first(ONLY, 2);
    only.sequence_index = 4;
    assert_eq!(
        assembler.push(&only).err(),
        Some(EmpAssemblyError::OutOfOrder {
            expected: 0,
            found: 4
        })
    );
}

#[test]
fn a_last_packet_before_the_data_is_complete() {
    let packets = [first(FIRST, 50), packet(LAST, 1, &[0x22; 28])];
    let mut buffer = [0; 64];

    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    assert!(assembler.push(&packets[0]).unwrap().is_none());
    assert_eq!(
        assembler.push(&packets[1]).err(),
        Some(EmpAssemblyError::Incomplete {
            length: 50,
            received: 49
        })
    );

    let mut assembler = EmpAssembler::new(&mut buffer, options(BrokenSets::Accept));
    let decoded = last_of(&mut assembler, &packets);
    assert_eq!(decoded.value.data.len(), 49);
    warnings_are(
        &decoded,
        &[EmpWarning::Incomplete {
            length: 50,
            received: 49,
        }],
    );
}

#[test]
fn a_first_packet_drops_the_open_set_and_says_so() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    let packets = [first(FIRST, 50), first(ONLY, 2)];
    let decoded = last_of(&mut assembler, &packets);
    assert_eq!(decoded.value.data, [1, 2]);
    warnings_are(&decoded, &[EmpWarning::DroppedSets { count: 1 }]);
}

#[test]
fn a_set_without_its_last_packet_is_reported_at_the_end() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    assert_eq!(
        assembler.finish().err(),
        Some(EmpAssemblyError::Unfinished {
            length: 50,
            received: 21
        })
    );
    assert_eq!(assembler.finish().map(|set| set.is_some()), Ok(false));

    let mut assembler = EmpAssembler::new(&mut buffer, options(BrokenSets::Accept));
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    let decoded = assembler.finish().unwrap().unwrap();
    assert_eq!(decoded.value.data.len(), 21);
    warnings_are(
        &decoded,
        &[EmpWarning::Unfinished {
            length: 50,
            received: 21,
        }],
    );
}

#[test]
fn many_gaps_are_one_warning_after_the_one_for_the_lost_data() {
    // Without `alloc` eight warnings are kept: the truncation must be among them.
    let mut buffer = [0; 600];
    let mut assembler = EmpAssembler::new(&mut buffer, options(BrokenSets::Accept));
    let mut bytes = [0u8; 28];
    bytes[..7].copy_from_slice(&[0x01, 0x01, 1, 0, 2, 0x02, 0x58]);
    assert!(assembler.push(&packet(FIRST, 0, &bytes)).unwrap().is_none());
    for index in (2..22).step_by(2) {
        assert!(
            assembler
                .push(&packet(MIDDLE, index, &[]))
                .unwrap()
                .is_none()
        );
    }
    let decoded = assembler.finish().unwrap().unwrap();
    warnings_are(
        &decoded,
        &[
            EmpWarning::Unfinished {
                length: 600,
                received: 301,
            },
            EmpWarning::OutOfOrder {
                expected: 1,
                found: 2,
                count: 10,
            },
            EmpWarning::ReservedBitsSet {
                byte: 3,
                bits: 0x01,
            },
            EmpWarning::ReservedBitsSet {
                byte: 4,
                bits: 0x01,
            },
        ],
    );
    assert_eq!(decoded.warnings_dropped(), 0);
}

#[test]
fn a_dropped_set_is_reported_though_the_one_after_it_fails() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    // The set that drops it is longer than the buffer.
    assert!(assembler.push(&first(FIRST, 65)).is_err());
    let next = assembler.push(&first(ONLY, 2)).unwrap().unwrap();
    warnings_are(&next, &[EmpWarning::DroppedSets { count: 1 }]);
    // Reported once.
    let after = assembler.push(&first(ONLY, 2)).unwrap().unwrap();
    warnings_are(&after, &[]);
}

#[test]
fn two_dropped_sets_are_counted_and_finish_reports_them() {
    for broken_sets in [BrokenSets::Reject, BrokenSets::Accept] {
        let mut buffer = [0; 64];
        let mut assembler = EmpAssembler::new(&mut buffer, options(broken_sets));
        assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
        assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
        assert!(assembler.push(&first(FIRST, 65)).is_err());
        assert_eq!(
            assembler.finish().err(),
            Some(EmpAssemblyError::DroppedSets { count: 2 })
        );
        assert_eq!(assembler.finish().map(|set| set.is_some()), Ok(false));
    }
}

#[test]
fn finish_reports_an_unfinished_set_and_then_the_dropped_one() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    assert!(assembler.push(&first(FIRST, 50)).unwrap().is_none());
    assert!(matches!(
        assembler.finish().err(),
        Some(EmpAssemblyError::Unfinished { .. })
    ));
    assert_eq!(
        assembler.finish().err(),
        Some(EmpAssemblyError::DroppedSets { count: 1 })
    );
}

#[test]
fn a_set_with_no_first_packet_is_reported_while_skipping_another() {
    let mut buffer = [0; 64];
    let mut assembler = EmpAssembler::new(&mut buffer, EmpAssemblerOptions::default());
    // A set with a gap, whose last packet is lost.
    assert!(assembler.push(&first(FIRST, 64)).unwrap().is_none());
    assert!(assembler.push(&packet(MIDDLE, 2, &[])).is_err());
    assert!(assembler.push(&packet(MIDDLE, 3, &[])).unwrap().is_none());
    // The same index again does not advance either.
    assert!(assembler.push(&packet(MIDDLE, 3, &[])).is_err());
    // The next set's first packet is lost: its index does not advance.
    assert_eq!(
        assembler.push(&packet(MIDDLE, 1, &[])).err(),
        Some(EmpAssemblyError::NoFirstPacket { sequence_index: 1 })
    );
    assert!(assembler.push(&packet(LAST, 2, &[])).unwrap().is_none());
}
