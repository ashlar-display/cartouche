use display_types::ColorFormat;

use super::*;

use crate::encode::IntoPackets;
use crate::error::DecodeError;
use crate::warn::AviWarning;

fn full_frame() -> AviInfoFrame {
    AviInfoFrame {
        color_format: ColorFormat::YCbCr444,
        active_format_present: true,
        bar_info: BarInfo::BothPresent,
        scan_info: ScanInfo::Underscanned,
        colorimetry: Colorimetry::Extended,
        extended_colorimetry: ExtendedColorimetry::Bt2020YCC,
        picture_aspect_ratio: PictureAspectRatio::SixteenByNine,
        active_format_aspect_ratio: 0x08,
        it_content: true,
        rgb_quantization: RgbQuantization::FullRange,
        non_uniform_scaling: NonUniformScaling::None,
        vic: 16,
        ycc_quantization: YccQuantization::LimitedRange,
        it_content_type: ItContentType::Cinema,
        pixel_repetition: 0,
        top_bar: 0x1234,
        bottom_bar: 0x5678,
        left_bar: 0x9ABC,
        right_bar: 0xDEF0,
    }
}

#[test]
fn round_trip() {
    let frame = full_frame();
    let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(decoded.value, frame);
}

/// The flags `full_frame` sets decode as clear when they are, with their bytes' other bits
/// still set.
#[test]
fn clear_flags_round_trip() {
    let frame = AviInfoFrame {
        active_format_present: false,
        it_content: false,
        ..full_frame()
    };
    let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert_eq!(decoded.value, frame);
}

#[test]
fn checksum_mismatch_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[3] = packet[3].wrapping_add(1);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded
            .iter_warnings()
            .any(|w| matches!(w, AviWarning::ChecksumMismatch { .. }))
    );
    assert_eq!(decoded.value, full_frame());
}

#[test]
fn truncated_length_is_error() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[2] = 28;
    assert!(matches!(
        AviInfoFrame::decode(&packet),
        Err(DecodeError::Truncated { claimed: 28 })
    ));
}

#[test]
fn reserved_bit_warning() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[7] |= 0x80; // set reserved bit 7 of PB4
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded
            .iter_warnings()
            .any(|w| matches!(w, AviWarning::ReservedFieldNonZero { byte: 7, bit: 7 }))
    );
}

#[test]
fn color_format_variants_round_trip() {
    for fmt in [
        ColorFormat::Rgb444,
        ColorFormat::YCbCr422,
        ColorFormat::YCbCr420,
    ] {
        let frame = AviInfoFrame {
            color_format: fmt,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.color_format, fmt);
    }
}

#[test]
fn scan_info_and_colorimetry_variants_round_trip() {
    for (scan, c) in [
        (ScanInfo::NoData, Colorimetry::NoData),
        (ScanInfo::Overscanned, Colorimetry::Bt601),
        (ScanInfo::Underscanned, Colorimetry::Bt709),
        (ScanInfo::NoData, Colorimetry::Extended),
    ] {
        let frame = AviInfoFrame {
            scan_info: scan,
            colorimetry: c,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.scan_info, scan);
        assert_eq!(decoded.value.colorimetry, c);
    }
}

#[test]
fn bar_info_and_aspect_ratio_variants_round_trip() {
    for (bar, aspect) in [
        (BarInfo::NotPresent, PictureAspectRatio::NoData),
        (
            BarInfo::VerticalBarsPresent,
            PictureAspectRatio::FourByThree,
        ),
        (
            BarInfo::HorizontalBarsPresent,
            PictureAspectRatio::SixteenByNine,
        ),
        (BarInfo::BothPresent, PictureAspectRatio::SixteenByNine),
    ] {
        let frame = AviInfoFrame {
            bar_info: bar,
            picture_aspect_ratio: aspect,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.bar_info, bar);
        assert_eq!(decoded.value.picture_aspect_ratio, aspect);
    }
}

#[test]
fn quantization_and_scaling_variants_round_trip() {
    for (rgb_q, ycc_q, sc) in [
        (
            RgbQuantization::Default,
            YccQuantization::FullRange,
            NonUniformScaling::Horizontal,
        ),
        (
            RgbQuantization::LimitedRange,
            YccQuantization::LimitedRange,
            NonUniformScaling::Vertical,
        ),
        (
            RgbQuantization::FullRange,
            YccQuantization::LimitedRange,
            NonUniformScaling::Both,
        ),
    ] {
        let frame = AviInfoFrame {
            rgb_quantization: rgb_q,
            ycc_quantization: ycc_q,
            non_uniform_scaling: sc,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.rgb_quantization, rgb_q);
        assert_eq!(decoded.value.ycc_quantization, ycc_q);
        assert_eq!(decoded.value.non_uniform_scaling, sc);
    }
}

#[test]
fn it_content_type_variants_round_trip() {
    for cn in [
        ItContentType::Graphics,
        ItContentType::Photo,
        ItContentType::Cinema,
        ItContentType::Game,
    ] {
        let frame = AviInfoFrame {
            it_content: true,
            it_content_type: cn,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.it_content_type, cn);
    }
}

#[test]
fn extended_colorimetry_variants_round_trip() {
    for ec in [
        ExtendedColorimetry::XvYCC601,
        ExtendedColorimetry::XvYCC709,
        ExtendedColorimetry::SyCC601,
        ExtendedColorimetry::OpYCC601,
        ExtendedColorimetry::OpRgb,
        ExtendedColorimetry::Bt2020cYCC,
        ExtendedColorimetry::Bt2020YCC,
        ExtendedColorimetry::AdditionalColorimetryExtension,
    ] {
        let frame = AviInfoFrame {
            colorimetry: Colorimetry::Extended,
            extended_colorimetry: ec,
            ..full_frame()
        };
        let packet = frame.clone().into_packets().unwrap().value.next().unwrap();
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.extended_colorimetry, ec);
    }
}

#[test]
fn unknown_scan_info_warns() {
    // S = 0b11 is reserved; decode should warn and fall back to NoData.
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[4] = (packet[4] & !0x03) | 0x03; // set S[1:0] = 0b11
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::UnknownEnumValue {
            field: "scan_info",
            raw: 3
        }
    )));
    assert_eq!(decoded.value.scan_info, ScanInfo::NoData);
}

#[test]
fn unknown_color_format_warns() {
    // Y[2:0] = 0b101 (5) is not a defined ColorFormat.
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[4] = (packet[4] & !0xE0) | (5u8 << 5);
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::UnknownEnumValue {
            field: "color_format",
            raw: 5
        }
    )));
    assert_eq!(decoded.value.color_format, ColorFormat::Rgb444);
}

#[test]
fn unknown_rgb_quantization_warns() {
    // Q[1:0] = 0b11 is reserved.
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[6] = (packet[6] & !0x0C) | 0x0C; // set Q[1:0] = 0b11
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::UnknownEnumValue {
            field: "rgb_quantization",
            raw: 3
        }
    )));
    assert_eq!(decoded.value.rgb_quantization, RgbQuantization::Default);
}

#[test]
fn unknown_ycc_quantization_warns() {
    // YQ[1:0] = 0b10 is reserved.
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[8] = (packet[8] & !0xC0) | 0x80; // set YQ[1:0] = 0b10
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::UnknownEnumValue {
            field: "ycc_quantization",
            raw: 2
        }
    )));
    assert_eq!(
        decoded.value.ycc_quantization,
        YccQuantization::LimitedRange
    );
}

#[test]
fn unknown_picture_aspect_ratio_warns() {
    // M[1:0] = 0b11 is reserved; decode should warn and fall back to NoData.
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[5] = (packet[5] & !0x30) | 0x30; // set M[1:0] = 0b11
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::UnknownEnumValue {
            field: "picture_aspect_ratio",
            raw: 3
        }
    )));
    assert_eq!(
        decoded.value.picture_aspect_ratio,
        PictureAspectRatio::NoData
    );
}

/// A value too wide for its field is refused, not cut to fit.
#[test]
fn over_wide_values_are_refused() {
    type Change = fn(&mut AviInfoFrame, u8);
    // (field, the widest value, its setter)
    let cases: [(&str, u8, Change); 2] = [
        ("active_format_aspect_ratio", 15, |f, v| {
            f.active_format_aspect_ratio = v
        }),
        ("pixel_repetition", 15, |f, v| f.pixel_repetition = v),
    ];
    for (field, widest, set) in cases {
        let mut frame = full_frame();
        set(&mut frame, widest);
        assert!(frame.clone().into_packets().is_ok(), "{field}");
        set(&mut frame, widest + 1);
        assert_eq!(
            frame.into_packets().err(),
            Some(crate::error::EncodeError::FieldOutOfRange { field })
        );
    }
}

#[test]
fn short_packet_leaves_bar_data_zeroed() {
    // Encode a minimal packet with length=5 (no bar data).
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[2] = 5;
    // Recompute checksum.
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert_eq!(decoded.value.top_bar, 0);
    assert_eq!(decoded.value.bottom_bar, 0);
    assert_eq!(decoded.value.left_bar, 0);
    assert_eq!(decoded.value.right_bar, 0);
}

#[cfg(feature = "serde")]
#[test]
fn avi_info_frame_round_trip() {
    use crate::avi::{
        BarInfo, Colorimetry, ExtendedColorimetry, ItContentType, NonUniformScaling,
        PictureAspectRatio, RgbQuantization, ScanInfo, YccQuantization,
    };
    let frame = AviInfoFrame {
        color_format: ColorFormat::Rgb444,
        active_format_present: true,
        bar_info: BarInfo::BothPresent,
        scan_info: ScanInfo::Underscanned,
        colorimetry: Colorimetry::Bt709,
        extended_colorimetry: ExtendedColorimetry::Bt2020YCC,
        picture_aspect_ratio: PictureAspectRatio::SixteenByNine,
        active_format_aspect_ratio: 8,
        it_content: true,
        rgb_quantization: RgbQuantization::FullRange,
        non_uniform_scaling: NonUniformScaling::Both,
        vic: 16,
        ycc_quantization: YccQuantization::LimitedRange,
        it_content_type: ItContentType::Game,
        pixel_repetition: 0,
        top_bar: 10,
        bottom_bar: 20,
        left_bar: 30,
        right_bar: 40,
    };
    let json = serde_json::to_string(&frame).unwrap();
    let back: AviInfoFrame = serde_json::from_str(&json).unwrap();
    assert_eq!(frame, back);
}

/// PB5's three fields side by side.
#[test]
fn the_fields_of_pb5_keep_their_bits() {
    let frame = AviInfoFrame {
        ycc_quantization: YccQuantization::FullRange,
        it_content_type: ItContentType::Game,
        pixel_repetition: 5,
        ..full_frame()
    };
    let packet = frame.into_packets().unwrap().value.next().unwrap();
    assert_eq!(packet[8], 0b0111_0101);
}

/// A byte past what is read is warned of, and one that is read is not.
#[test]
fn a_byte_nobody_reads_is_warned_of() {
    let warned = |byte: usize| {
        let mut packet = [0u8; 31];
        packet[2] = 13;
        packet[byte] = 0xB0;
        AviInfoFrame::decode(&packet)
            .unwrap()
            .iter_warnings()
            .any(|w| {
                matches!(
                    w,
                    crate::warn::AviWarning::ReservedBitsSet { bits: 0xB0, .. }
                )
            })
    };
    assert!(warned(17));
    assert!(warned(30));
    assert!(!warned(17 - 1));
}

/// A VIC over 127 takes all of PB4 and version 3, and reads back.
#[test]
fn a_vic_over_127_takes_version_3() {
    for (vic, version) in [(127, 2), (128, 3), (193, 3), (255, 3)] {
        let frame = AviInfoFrame {
            vic,
            ..full_frame()
        };
        let packet = frame.into_packets().unwrap().value.next().unwrap();
        assert_eq!((packet[1], packet[7]), (version, vic));
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert_eq!(decoded.value.vic, vic);
        assert_eq!(decoded.iter_warnings().count(), 0);
    }
}

/// Version 2 has 7 bits of VIC: the eighth is read, and warned of.
#[test]
fn the_eighth_bit_of_a_version_2_vic_is_reserved() {
    let mut packet = full_frame().into_packets().unwrap().value.next().unwrap();
    packet[3] = packet[3].wrapping_sub(0xC1_u8.wrapping_sub(packet[7]));
    packet[7] = 0xC1;
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert_eq!(decoded.value.vic, 193);
    assert!(
        decoded
            .iter_warnings()
            .eq([&AviWarning::ReservedFieldNonZero { byte: 7, bit: 7 }])
    );
}

/// A length that covers one bar leaves the next one unread.
#[test]
fn a_bar_past_the_length_is_warned_of() {
    let mut packet = [0u8; 31];
    packet[2] = 7;
    packet[11] = 0xB0;
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(decoded.iter_warnings().any(|w| matches!(
        w,
        AviWarning::ReservedBitsSet {
            byte: 11,
            bits: 0xB0
        }
    )));
}

/// A length of 6 covers half a bar, which is not read; a length past the four bars reads no
/// further.
#[test]
fn the_unread_bytes_start_where_the_whole_bars_end() {
    for (length, byte) in [(6, 9), (15, 17), (27, 18)] {
        let mut packet = [0u8; 31];
        packet[2] = length;
        packet[byte] = 0xB0;
        let decoded = AviInfoFrame::decode(&packet).unwrap();
        assert!(
            decoded.iter_warnings().any(|w| *w
                == AviWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits: 0xB0
                }),
            "length {length}"
        );
    }
}

/// A header that a sender writes is not warned of, and another is.
#[test]
fn a_header_no_sender_writes_is_warned_of() {
    let warned = |version, length| {
        let mut packet = [0u8; 31];
        packet[1] = version;
        packet[2] = length;
        AviInfoFrame::decode(&packet)
            .unwrap()
            .iter_warnings()
            .find_map(|w| match *w {
                crate::warn::AviWarning::UnexpectedHeader { field, found } => Some((field, found)),
                _ => None,
            })
    };
    for (version, length) in [(1, 13), (2, 13), (3, 13), (4, 13), (4, 14), (4, 15)] {
        assert_eq!(warned(version, length), None, "{version} {length}");
    }
    for (version, length, field) in [
        (0, 13, "version"),
        (5, 13, "version"),
        (2, 12, "length"),
        (2, 14, "length"),
        (1, 14, "length"),
        (4, 12, "length"),
        (4, 16, "length"),
    ] {
        let found = if field == "version" { version } else { length };
        assert_eq!(
            warned(version, length),
            Some((field, found)),
            "{version} {length}"
        );
    }
}
