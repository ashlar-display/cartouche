use super::*;
use crate::encode::IntoPackets;

fn type1_frame() -> HdrStaticInfoFrame {
    HdrStaticInfoFrame {
        eotf: Eotf::Pq,
        metadata: StaticMetadata::Type1(StaticMetadataType1 {
            display_primaries: [[0x3D13, 0x8000], [0x1DB5, 0x0452], [0x84D0, 0x3D13]],
            white_point: [0x3D13, 0x4042],
            max_mastering_luminance: 1000,
            min_mastering_luminance: 1,
            max_cll: 1000,
            max_fall: 400,
        }),
    }
}

#[test]
fn round_trip() {
    let frame = type1_frame();
    let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(decoded.value, frame);
}

#[test]
fn checksum_mismatch_warning() {
    let mut packet = type1_frame().into_packets().unwrap().value.next().unwrap();
    packet[3] = packet[3].wrapping_add(1);
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded
            .iter_warnings()
            .any(|w| matches!(w, HdrStaticWarning::ChecksumMismatch { .. }))
    );
    assert_eq!(decoded.value, type1_frame());
}

#[test]
fn truncated_length_is_error() {
    let mut packet = type1_frame().into_packets().unwrap().value.next().unwrap();
    packet[2] = 28;
    assert!(matches!(
        HdrStaticInfoFrame::decode(&packet),
        Err(DecodeError::Truncated { claimed: 28 })
    ));
}

#[test]
fn unknown_eotf_warns_and_falls_back() {
    let mut packet = type1_frame().into_packets().unwrap().value.next().unwrap();
    packet[4] = (packet[4] & !0x07) | 0x07; // set EOTF to 7 (reserved)
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdrStaticWarning::UnknownEnumValue {
            field: "eotf",
            raw: 7
        }
    )));
    assert_eq!(decoded.value.eotf, Eotf::TraditionalGammaSdr);
}

#[test]
fn eotf_variants_round_trip() {
    for eotf in [
        Eotf::TraditionalGammaSdr,
        Eotf::TraditionalGammaHdr,
        Eotf::Hlg,
    ] {
        let frame = HdrStaticInfoFrame {
            eotf,
            ..type1_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
        assert!(decoded.iter_warnings().next().is_none());
        assert_eq!(decoded.value.eotf, eotf);
    }
}

#[test]
fn unknown_metadata_round_trip() {
    let mut data = [0u8; 25];
    data[0] = 0xAB;
    data[24] = 0xCD;
    let frame = HdrStaticInfoFrame {
        eotf: Eotf::Pq,
        metadata: StaticMetadata::Unknown {
            descriptor_id: 3,
            length: 27,
            data,
        },
    };
    let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdrStaticWarning::UnknownEnumValue {
            field: "static_metadata_descriptor_id",
            raw: 3
        }
    )));
    if let StaticMetadata::Unknown {
        descriptor_id,
        length: 27,
        data: d,
    } = decoded.value.metadata
    {
        assert_eq!(descriptor_id, 3);
        assert_eq!(d[0], 0xAB);
        assert_eq!(d[24], 0xCD);
    } else {
        panic!("expected Unknown metadata variant");
    }
}

#[test]
fn reserved_pb1_bits_warning() {
    let mut packet = type1_frame().into_packets().unwrap().value.next().unwrap();
    packet[4] |= 0x40; // set reserved bit 6 of PB1
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdrStaticWarning::ReservedFieldNonZero { byte: 4, bit: 6 }
    )));
}

#[test]
fn unknown_descriptor_id_warns() {
    let mut packet = type1_frame().into_packets().unwrap().value.next().unwrap();
    packet[5] = 0x05; // set descriptor_id to 5
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdrStaticWarning::UnknownEnumValue {
            field: "static_metadata_descriptor_id",
            raw: 5
        }
    )));
    assert!(matches!(
        decoded.value.metadata,
        StaticMetadata::Unknown {
            descriptor_id: 5,
            ..
        }
    ));
}

#[cfg(feature = "serde")]
#[test]
fn hdr_static_info_frame_round_trip() {
    use super::*;
    let frame = HdrStaticInfoFrame {
        eotf: Eotf::Pq,
        metadata: StaticMetadata::Type1(StaticMetadataType1 {
            display_primaries: [[0x8500, 0x6600], [0x1D00, 0x0900], [0x8A00, 0x3E00]],
            white_point: [0x3D13, 0x4042],
            max_mastering_luminance: 1000,
            min_mastering_luminance: 1,
            max_cll: 1000,
            max_fall: 400,
        }),
    };
    let json = serde_json::to_string(&frame).unwrap();
    let back: HdrStaticInfoFrame = serde_json::from_str(&json).unwrap();
    assert_eq!(frame, back);
}

#[test]
fn an_over_wide_descriptor_id_is_refused() {
    let mut frame = type1_frame();
    let data = [0; 25];
    frame.metadata = StaticMetadata::Unknown {
        descriptor_id: 7,
        length: 27,
        data,
    };
    assert!(frame.clone().into_packets().is_ok());
    frame.metadata = StaticMetadata::Unknown {
        descriptor_id: 8,
        length: 27,
        data,
    };
    let field = "descriptor_id";
    assert_eq!(
        frame.into_packets().err(),
        Some(crate::error::EncodeError::FieldOutOfRange { field })
    );
}

/// Written as `Unknown`, the bytes would read back as Type 1 values.
#[test]
fn an_unknown_descriptor_of_0_is_refused() {
    let frame = HdrStaticInfoFrame {
        eotf: Eotf::Pq,
        metadata: StaticMetadata::Unknown {
            descriptor_id: 0,
            length: 27,
            data: [0xAA; 25],
        },
    };
    let error = frame.into_packets().map(|_| ()).unwrap_err();
    assert_eq!(
        error,
        crate::error::EncodeError::FieldOutOfRange {
            field: "descriptor_id"
        }
    );
}

/// A byte past what is read is warned of, and one that is read is not.
#[test]
fn a_byte_nobody_reads_is_warned_of() {
    let warned = |byte: usize| {
        let mut packet = [0u8; 31];
        packet[2] = 13;
        packet[byte] = 0xB0;
        HdrStaticInfoFrame::decode(&packet)
            .unwrap()
            .iter_warnings()
            .any(|w| {
                matches!(
                    w,
                    crate::warn::HdrStaticWarning::ReservedBitsSet { bits: 0xB0, .. }
                )
            })
    };
    assert!(!warned(29));
    assert!(warned(30));
}

/// An unknown descriptor keeps every byte its length covers, so none of them is warned of.
#[test]
fn the_bytes_of_an_unknown_descriptor_are_not_dropped() {
    let mut packet = [0u8; 31];
    packet[2] = 27;
    packet[5] = 1;
    packet[30] = 0xB0;
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(
        !decoded
            .iter_warnings()
            .any(|w| matches!(w, crate::warn::HdrStaticWarning::ReservedBitsSet { .. }))
    );
}

/// A header that a sender writes is not warned of, and another is.
#[test]
fn a_header_no_sender_writes_is_warned_of() {
    let warned = |version, length| {
        let mut packet = [0u8; 31];
        packet[1] = version;
        packet[2] = length;
        HdrStaticInfoFrame::decode(&packet)
            .unwrap()
            .iter_warnings()
            .find_map(|w| match *w {
                crate::warn::HdrStaticWarning::UnexpectedHeader { field, found } => {
                    Some((field, found))
                }
                _ => None,
            })
    };
    {
        let (version, length) = (1, 26);
        assert_eq!(warned(version, length), None, "{version} {length}");
    }
    for (version, length, field) in [(2, 26, "version"), (1, 3, "length"), (1, 27, "length")] {
        let found = if field == "version" { version } else { length };
        assert_eq!(
            warned(version, length),
            Some((field, found)),
            "{version} {length}"
        );
    }
}

/// An unknown descriptor's length is not known, so none is warned of.
#[test]
fn an_unknown_descriptor_may_have_any_length() {
    let mut packet = [0u8; 31];
    packet[1] = 1;
    packet[2] = 5;
    packet[5] = 1;
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(
        !decoded
            .iter_warnings()
            .any(|w| matches!(w, crate::warn::HdrStaticWarning::UnexpectedHeader { .. }))
    );
}

/// A packet put together by hand from what senders write: the EOTF in PB1, the descriptor
/// ID in PB2, and the metadata from PB3, low byte first.
#[test]
fn a_sender_s_packet_is_read_and_written() {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x87, 1, 26]);
    packet[4] = 2; // PQ
    let words: [u16; 12] = [
        0x1234, 0x2345, 0x3456, 0x4567, 0x5678, 0x6789, 0x789A, 0x89AB, 1000, 5, 900, 400,
    ];
    for (i, word) in words.iter().enumerate() {
        packet[6 + 2 * i..8 + 2 * i].copy_from_slice(&word.to_le_bytes());
    }
    packet[3] = crate::checksum::expected_checksum(&packet);

    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert_eq!(decoded.iter_warnings().count(), 0);
    let frame = decoded.value.clone();
    assert_eq!(frame.eotf, Eotf::Pq);
    let StaticMetadata::Type1(md) = &frame.metadata else {
        panic!("not type 1");
    };
    assert_eq!(
        md.display_primaries,
        [[0x1234, 0x2345], [0x3456, 0x4567], [0x5678, 0x6789]]
    );
    assert_eq!(md.white_point, [0x789A, 0x89AB]);
    assert_eq!(md.max_mastering_luminance, 1000);
    assert_eq!(md.min_mastering_luminance, 5);
    assert_eq!((md.max_cll, md.max_fall), (900, 400));
    assert_eq!(frame.into_packets().unwrap().value.next().unwrap(), packet);
}

/// The bits above the two 3-bit fields are reserved, and PB27 is past the metadata.
#[test]
fn each_reserved_bit_is_warned_of() {
    for byte in [4u8, 5] {
        for bit in 3..8 {
            let mut packet = [0u8; 31];
            packet[usize::from(byte)] = 1 << bit;
            let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
            assert!(
                decoded.iter_warnings().any(
                    |w| *w == crate::warn::HdrStaticWarning::ReservedFieldNonZero { byte, bit }
                ),
                "{byte} {bit}"
            );
        }
    }
}

/// An unknown descriptor keeps the length it came with, and what lies past it is warned of
/// and not kept.
#[test]
fn an_unknown_descriptor_keeps_its_length() {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x87, 1, 5]);
    packet[5] = 1; // descriptor ID
    packet[6..9].copy_from_slice(&[0x11, 0x22, 0x33]);
    packet[3] = crate::checksum::expected_checksum(&packet);
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    let frame = decoded.value.clone();
    assert_eq!(frame.into_packets().unwrap().value.next().unwrap(), packet);

    let mut longer = packet;
    longer[9] = 0x44; // PB6, past a length of 5
    let decoded = HdrStaticInfoFrame::decode(&longer).unwrap();
    assert!(decoded.iter_warnings().any(|w| *w
        == crate::warn::HdrStaticWarning::ReservedBitsSet {
            byte: 9,
            bits: 0x44
        }));
    let StaticMetadata::Unknown { data, .. } = &decoded.value.metadata else {
        panic!("not unknown");
    };
    assert_eq!(data[3], 0);
}

#[test]
fn an_unknown_descriptor_refuses_what_it_would_not_send() {
    let refused = |length, last| {
        let mut data = [0; 25];
        data[3] = last;
        let frame = HdrStaticInfoFrame {
            eotf: Eotf::Pq,
            metadata: StaticMetadata::Unknown {
                descriptor_id: 1,
                length,
                data,
            },
        };
        frame.into_packets().map(|_| ()).err()
    };
    use crate::error::EncodeError::{DataBeyondCount, FieldOutOfRange};
    assert_eq!(refused(28, 0), Some(FieldOutOfRange { field: "length" }));
    assert_eq!(refused(5, 1), Some(DataBeyondCount { field: "data" }));
    assert_eq!(refused(6, 1), None);
    assert_eq!(refused(27, 1), None);
}

/// BT.2020's points in each order they can arrive in.
#[test]
fn the_primaries_are_told_from_their_coordinates() {
    let (red, green, blue) = ([35400, 14600], [8500, 39850], [6550, 2300]);
    for display_primaries in [
        [red, green, blue],
        [red, blue, green],
        [green, red, blue],
        [green, blue, red],
        [blue, red, green],
        [blue, green, red],
    ] {
        let md = with_primaries(display_primaries);
        assert_eq!(md.rgb_primaries(), Some(RgbPrimaries { red, green, blue }));
    }
}

#[test]
fn primaries_that_do_not_tell_are_not_guessed() {
    for points in [
        [[0, 0]; 3],
        [[9, 1], [9, 5], [1, 1]], // two share the largest x
        [[9, 5], [1, 9], [1, 9]], // two share the largest y
        [[9, 9], [1, 1], [2, 2]], // one has both
    ] {
        assert_eq!(with_primaries(points).rgb_primaries(), None, "{points:?}");
    }
}

fn with_primaries(display_primaries: [[u16; 2]; 3]) -> StaticMetadataType1 {
    let StaticMetadata::Type1(md) = type1_frame().metadata else {
        panic!("not type 1");
    };
    StaticMetadataType1 {
        display_primaries,
        ..md
    }
}

/// An unknown descriptor whose length stops short of PB2 still has PB1 and PB2 read, so
/// neither is warned of as dropped.
#[test]
fn a_short_unknown_descriptor_does_not_warn_of_what_is_read() {
    for length in [0, 1] {
        let mut packet = [0u8; 31];
        packet[2] = length;
        packet[4] = 2;
        packet[5] = 1;
        let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
        assert!(
            !decoded
                .iter_warnings()
                .any(|w| matches!(w, crate::warn::HdrStaticWarning::ReservedBitsSet { .. }))
        );
    }
}
