use super::*;
use crate::encode::IntoPackets;

fn full_frame() -> HdmiForumVsi {
    HdmiForumVsi {
        allm: true,
        frl_rate: HdmiForumFrl::Rate10Gbps4Lanes,
        fapa_start_location: true,
        fva: false,
        vrr_en: true,
        m_const: false,
        qms_en: true,
        neg_mvrr: false,
        m_vrr: 0x0ABC,
        dsc_1p2: true,
        dsc_native_420: false,
        dsc_all_bpc: true,
        dsc_max_frl_rate: HdmiForumFrl::Rate6Gbps4Lanes,
        dsc_max_slices: HdmiDscMaxSlices::Slices8At400Mhz,
        dsc_10bpc: true,
        dsc_12bpc: false,
    }
}

#[test]
fn round_trip() {
    let frame = full_frame();
    let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(decoded.value, frame);
}

#[test]
fn oui_in_correct_positions() {
    let packet = full_frame().into_packets().unwrap().value.next().unwrap();
    assert_eq!(&packet[4..7], &HDMI_FORUM_OUI);
}

#[test]
fn checksum_mismatch_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[3] = packet[3].wrapping_add(1);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(
        decoded
            .iter_warnings()
            .any(|w| matches!(w, HdmiForumVsiWarning::ChecksumMismatch { .. }))
    );
    assert_eq!(decoded.value, full_frame());
}

#[test]
fn truncated_length_is_error() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[2] = 28;
    assert!(matches!(
        HdmiForumVsi::decode(&packet),
        Err(DecodeError::Truncated { claimed: 28 })
    ));
}

#[test]
fn unknown_frl_rate_warns_and_decodes() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    // frl_rate occupies PB4 bits [6:4]; set to 0x07 (7) which is out of range
    packet[7] = (packet[7] & 0x8F) | (0x07 << 4);
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::UnknownEnumValue {
            field: "frl_rate",
            raw: 7
        }
    )));
}

#[test]
fn reserved_bits_pb7_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[10] |= 0x08; // set reserved bit 3 of PB7 (byte 10)
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::ReservedFieldNonZero { byte: 10, bit: 3 }
    )));
}

#[test]
fn reserved_bits_pb8_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[11] |= 0x10; // set reserved bit 4 of PB8 (byte 11)
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::ReservedFieldNonZero { byte: 11, bit: 4 }
    )));
}

#[test]
fn unknown_dsc_max_frl_rate_warns() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    // dsc_max_frl_rate occupies PB7 bits [2:0]; set to 7 (out of range)
    packet[10] = (packet[10] & 0xF8) | 0x07;
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::UnknownEnumValue {
            field: "dsc_max_frl_rate",
            raw: 7
        }
    )));
}

#[test]
fn unknown_dsc_max_slices_warns() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    // dsc_max_slices occupies PB8 bits [3:0]; set to 0x0F (out of range)
    packet[11] = (packet[11] & 0xF0) | 0x0F;
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::UnknownEnumValue {
            field: "dsc_max_slices",
            raw: 15
        }
    )));
}

#[test]
fn reserved_bit_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[7] |= 0x01; // set reserved bit 0 of PB4
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        HdmiForumVsiWarning::ReservedFieldNonZero { byte: 7, bit: 0 }
    )));
}

#[cfg(feature = "serde")]
#[test]
fn hdmi_forum_vsi_round_trip() {
    use super::*;
    use display_types::HdmiForumFrl;
    use display_types::cea861::hdmi_forum::HdmiDscMaxSlices;
    let vsi = HdmiForumVsi {
        allm: true,
        frl_rate: HdmiForumFrl::Rate8Gbps4Lanes,
        fapa_start_location: true,
        fva: false,
        vrr_en: true,
        m_const: false,
        qms_en: true,
        neg_mvrr: false,
        m_vrr: 120,
        dsc_1p2: true,
        dsc_native_420: false,
        dsc_all_bpc: true,
        dsc_max_frl_rate: HdmiForumFrl::NotSupported,
        dsc_max_slices: HdmiDscMaxSlices::NotSupported,
        dsc_10bpc: true,
        dsc_12bpc: false,
    };
    let json = serde_json::to_string(&vsi).unwrap();
    let back: HdmiForumVsi = serde_json::from_str(&json).unwrap();
    assert_eq!(vsi, back);
}

#[test]
fn an_over_wide_m_vrr_is_refused() {
    let mut frame = full_frame();
    frame.m_vrr = 0x0FFF;
    assert!(frame.clone().into_packets().is_ok());
    frame.m_vrr = 0x1000;
    let field = "m_vrr";
    assert_eq!(
        frame.into_packets().err(),
        Some(crate::error::EncodeError::FieldOutOfRange { field })
    );
}

/// Each flag of PB5 on its own, and `M_VRR`'s high bits beside them.
#[test]
fn each_vrr_field_has_its_own_bits() {
    let pb5 = |frame: HdmiForumVsi| frame.into_packets().unwrap().value.next().unwrap()[8];
    let mut off = full_frame();
    (off.vrr_en, off.m_const, off.qms_en, off.neg_mvrr, off.m_vrr) =
        (false, false, false, false, 0);
    type Change = fn(&mut HdmiForumVsi);
    let cases: [(u8, Change); 5] = [
        (0x80, |f| f.vrr_en = true),
        (0x40, |f| f.m_const = true),
        (0x20, |f| f.qms_en = true),
        (0x10, |f| f.neg_mvrr = true),
        (0x0F, |f| f.m_vrr = 0x0F00),
    ];
    for (expected, change) in cases {
        let mut frame = off.clone();
        change(&mut frame);
        assert_eq!(pb5(frame), expected);
    }
}

/// A byte past what is read is warned of, and one that is read is not.
#[test]
fn a_byte_nobody_reads_is_warned_of() {
    let warned = |byte: usize| {
        let mut packet = [0u8; 31];
        packet[2] = 13;
        packet[byte] = 0xB0;
        HdmiForumVsi::decode(&packet)
            .unwrap()
            .iter_warnings()
            .any(|w| {
                matches!(
                    w,
                    crate::warn::HdmiForumVsiWarning::ReservedBitsSet { bits: 0xB0, .. }
                )
            })
    };
    assert!(warned(12));
    assert!(warned(30));
    assert!(!warned(12 - 1));
}
