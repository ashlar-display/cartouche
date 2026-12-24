//! Raw bytes are written out here, so that a wrong offset or mask in the code shows.

use super::*;

fn cvtem() -> Cvtem {
    Cvtem {
        pps: core::array::from_fn(|i| i as u8 + 1),
        horizontal_front_porch: 0x0102,
        horizontal_sync_width: 0x0304,
        horizontal_back_porch: 0x0506,
        active_bytes: 0x0708,
    }
}

#[test]
fn six_packets_hold_the_pps_and_the_timing_low_byte_first() {
    let mut packets = cvtem().into_packets().unwrap().value;
    assert_eq!(packets.len(), 6);

    let first = packets.next().unwrap();
    // Sync and VFR; ID 1, tag 2, length 136.
    assert_eq!(&first[..10], [0x7F, 0x80, 0, 0x06, 0, 1, 0, 2, 0, 136]);
    assert_eq!(first[10..], cvtem().pps[..21]);

    for (index, flags) in [(1, 0), (2, 0), (3, 0), (4, 0)] {
        let packet = packets.next().unwrap();
        assert_eq!(&packet[..3], [0x7F, flags, index]);
    }

    // 21 + 4 × 28 = 133 bytes before the last packet: PPS bytes to 127, then the porch and
    // sync, and one byte of the back porch.
    let last = packets.next().unwrap();
    assert_eq!(&last[..3], [0x7F, 0x40, 5]);
    assert_eq!(&last[3..6], [0x05, 0x08, 0x07]);
    assert!(last[6..].iter().all(|&b| b == 0));
    assert_eq!(packets.next(), None);
}

#[test]
fn the_data_is_read_back() {
    let data = cvtem().to_bytes();
    assert_eq!(&data[128..], [2, 1, 4, 3, 6, 5, 8, 7]);
    let decoded = Cvtem::decode(&data).unwrap();
    assert_eq!(decoded.value, cvtem());
    assert!(decoded.iter_warnings().next().is_none());
}

#[test]
fn short_data_is_refused_and_long_data_warned() {
    assert_eq!(
        Cvtem::decode(&[0; 135]).err(),
        Some(DecodeError::LengthTooShort {
            length: 135,
            needed: 136
        })
    );
    let longer = Cvtem::decode(&[0; 137]).unwrap();
    assert!(
        longer
            .iter_warnings()
            .eq(&[EmpWarning::LongerThanContent { length: 137 }])
    );
}

#[test]
fn a_header_and_padding_of_the_callers_are_sent() {
    let mut header = Cvtem::header();
    header.new = true;
    header.organization_id = 0;
    header.data_set_tag = 0;
    let options = EmpEncodeOptions {
        padding: crate::data_island::EmpPadding::KeepPrevious,
    };
    let mut packets = cvtem().into_packets_with(header, options).unwrap().value;
    let first = packets.next().unwrap();
    assert_eq!(&first[3..10], [0x86, 0, 0, 0, 0, 0, 136]);
    let fifth = packets.nth(3).unwrap();
    let last = packets.next().unwrap();
    assert_eq!(last[6..], fifth[6..]);
}

#[cfg(feature = "serde")]
#[test]
fn serde_keeps_all_128_bytes() {
    let text = serde_json::to_string(&cvtem()).unwrap();
    assert_eq!(serde_json::from_str::<Cvtem>(&text).unwrap(), cvtem());
    let short = text.replacen("1,2,", "", 1);
    assert!(serde_json::from_str::<Cvtem>(&short).is_err());

    let text = r#"{"pps":true,"horizontal_front_porch":0,"horizontal_sync_width":0,
        "horizontal_back_porch":0,"active_bytes":0}"#;
    let error = serde_json::from_str::<Cvtem>(text).unwrap_err();
    let error = serde_json::json!(format_args!("{error}"));
    assert!(
        error
            .as_str()
            .is_some_and(|e| e.contains("expected 128 bytes")),
        "{error}"
    );
}

#[test]
fn the_default_is_all_zeros() {
    assert_eq!(Cvtem::default().to_bytes(), [0; 136]);
}
