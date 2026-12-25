use super::hdr10plus::*;
use super::{MAX_DYNAMIC_HDR_PAYLOAD, MAX_METADATA_LEN, ValueLimits};
use crate::error::{DecodeError, EncodeError, PayloadFault};
use crate::warn::DynamicHdrWarning;

// Packed by hand from the field widths, not by the code under test.
const FULL: [u8; 71] = [
    0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04, 0x00, 0x80, 0x19, 0x40, 0x19, 0x80, 0x19, 0xC0, 0x1A, 0x00,
    0x1A, 0x40, 0x1A, 0x9A, 0xC0, 0x1B, 0x00, 0x1B, 0x40, 0x1B, 0xA0, 0x00, 0x0F, 0xA2, 0x21, 0x1A,
    0x2B, 0x00, 0x02, 0xC0, 0x01, 0x80, 0x00, 0xD0, 0x00, 0x71, 0x01, 0x00, 0x37, 0x0B, 0x00, 0x37,
    0x81, 0xE0, 0x01, 0x50, 0x00, 0xB0, 0x00, 0x5C, 0x00, 0x30, 0x00, 0xCC, 0x42, 0xF1, 0x27, 0x89,
    0x1A, 0x2B, 0x12, 0xAB, 0x55, 0x18, 0x40,
];
const MINIMAL: [u8; 49] = [
    0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04, 0x01, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x24, 0x08, 0x00, 0x00, 0x28, 0x00, 0x00, 0x50, 0x00, 0x00, 0xC8, 0x00, 0x01,
    0x90, 0x00, 0x02, 0x58, 0x00, 0x02, 0xD0, 0x00, 0x02, 0xF8, 0x00, 0x03, 0x18, 0x00, 0x00, 0x00,
    0x00,
];
const PER_MESSAGE: [u8; 79] = [
    0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04, 0x00, 0x80, 0x19, 0x40, 0x19, 0x80, 0x19, 0xC0, 0x1A, 0x00,
    0x1A, 0x40, 0x1A, 0x9A, 0xC0, 0x1B, 0x00, 0x1B, 0x40, 0x1B, 0xA0, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x12, 0x04, 0x00, 0x00, 0x14, 0x00, 0x00, 0x28, 0x00, 0x00,
    0x64, 0x00, 0x00, 0xC8, 0x00, 0x01, 0x2C, 0x00, 0x01, 0x68, 0x00, 0x01, 0x7C, 0x00, 0x01, 0x8C,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x08,
];
const PER_WINDOW: [u8; 79] = [
    0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04, 0x00, 0x80, 0x19, 0x40, 0x19, 0x80, 0x19, 0xC0, 0x1A, 0x00,
    0x1A, 0x40, 0x1A, 0x9A, 0xC0, 0x1B, 0x00, 0x1B, 0x40, 0x1B, 0xA0, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x12, 0x04, 0x00, 0x00, 0x14, 0x00, 0x00, 0x28, 0x00, 0x00,
    0x64, 0x00, 0x00, 0xC8, 0x00, 0x01, 0x2C, 0x00, 0x01, 0x68, 0x00, 0x01, 0x7C, 0x00, 0x01, 0x8C,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x10,
];
const EVERY_WINDOW: [u8; 68] = [
    0xB5, 0x00, 0x3C, 0x00, 0x01, 0x04, 0x00, 0x40, 0x19, 0x40, 0x19, 0x80, 0x19, 0xC0, 0x1A, 0x00,
    0x1A, 0x40, 0x1A, 0x9A, 0xC0, 0x1B, 0x00, 0x1B, 0x40, 0x1B, 0xA0, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x12, 0x04, 0x00, 0x00, 0x14, 0x00, 0x00, 0x28, 0x00, 0x00,
    0x64, 0x00, 0x00, 0xC8, 0x00, 0x01, 0x2C, 0x00, 0x01, 0x68, 0x00, 0x01, 0x7C, 0x00, 0x01, 0x8C,
    0x00, 0x00, 0x00, 0x00,
];

const NO_RULES: Hdr10PlusRules = Hdr10PlusRules {
    ten_percentiles_in_version_1: false,
    only_version_1: false,
    only_recommended_percentages: false,
    version_1_counts_in_every_version: false,
    zero_bright_fraction_in_version_1: false,
    tables_of_at_least_two: false,
    zero_luminance_exactly_without_tone_mapping: false,
};
const PER_MESSAGE_LAYOUT: Hdr10PlusOptions = Hdr10PlusOptions {
    window_geometry: WindowGeometryLayout::AfterFirstWindow,
    saturation_weight: SaturationWeightLayout::PerMessage,
    limits: ValueLimits::Standard,
    rules: NO_RULES,
};
const EVERY_WINDOW_LAYOUT: Hdr10PlusOptions = Hdr10PlusOptions {
    window_geometry: WindowGeometryLayout::EveryWindowInVersion0,
    saturation_weight: SaturationWeightLayout::PerWindow,
    limits: ValueLimits::Standard,
    rules: NO_RULES,
};
const ANY_VALUE: Hdr10PlusOptions = Hdr10PlusOptions {
    window_geometry: WindowGeometryLayout::AfterFirstWindow,
    saturation_weight: SaturationWeightLayout::PerWindow,
    limits: ValueLimits::FieldWidths,
    rules: NO_RULES,
};

fn geometry(k: u16) -> WindowGeometry {
    WindowGeometry {
        upper_left_corner_x: k + 1,
        upper_left_corner_y: k + 2,
        lower_right_corner_x: k + 3,
        lower_right_corner_y: k + 4,
        center_of_ellipse_x: k + 5,
        center_of_ellipse_y: k + 6,
        rotation_angle: (k + 7) as u8,
        semimajor_axis_internal_ellipse: k + 8,
        semimajor_axis_external_ellipse: k + 9,
        semiminor_axis_external_ellipse: k + 10,
        overlap_process_option: true,
    }
}

fn statistics(k: u32, count: u8) -> Hdr10PlusWindow {
    let mut window = Hdr10PlusWindow {
        maxscl: [k + 1, k + 2, k + 3],
        average_maxrgb: k + 4,
        fraction_bright_pixels: (k + 5) as u16,
        ..Default::default()
    };
    window.distribution_maxrgb.count = count;
    for i in 0..count {
        let n = usize::from(i);
        window.distribution_maxrgb.percentages[n] = 10 * i + 1;
        window.distribution_maxrgb.percentiles[n] = k + 100 + u32::from(i);
    }
    window
}

fn tone_mapping() -> ToneMapping {
    let mut anchors = [0; 15];
    anchors[..2].copy_from_slice(&[0x155, 0x2AA]);
    ToneMapping {
        knee_point: KneePoint { x: 0x123, y: 0x456 },
        bezier_curve_anchors: BezierAnchors { count: 2, anchors },
    }
}

fn table(rows: u8, cols: u8, values: &[u8]) -> ActualPeakLuminance {
    let mut table = ActualPeakLuminance {
        num_rows: rows,
        num_cols: cols,
        ..Default::default()
    };
    for (i, &value) in values.iter().enumerate() {
        table.entries[i / usize::from(cols)][i % usize::from(cols)] = value;
    }
    table
}

/// Two windows with everything a message can hold.
fn full() -> Hdr10PlusMetadata {
    let mut meta = Hdr10PlusMetadata {
        application_version: 0,
        targeted_system_display_maximum_luminance: 1000,
        targeted_system_display_actual_peak_luminance: Some(table(2, 2, &[3, 4, 5, 6])),
        mastering_display_actual_peak_luminance: Some(table(2, 2, &[15, 1, 2, 7])),
        ..Default::default()
    };
    meta.windows.count = 2;
    meta.windows.windows[0] = statistics(10, 2);
    meta.windows.windows[0].tone_mapping = Some(tone_mapping());
    meta.windows.windows[1] = statistics(20, 0);
    meta.windows.windows[1].geometry = Some(geometry(100));
    meta.windows.windows[1].color_saturation_weight = Some(33);
    meta
}

/// Two windows with nothing measured, the second with geometry, in version 0: version 1
/// has one window.
fn two_windows() -> Hdr10PlusMetadata {
    let mut meta = Hdr10PlusMetadata {
        application_version: 0,
        ..Default::default()
    };
    meta.windows.count = 2;
    meta.windows.windows[1].geometry = Some(geometry(100));
    meta
}

fn decode(bytes: &[u8], layout: Hdr10PlusOptions) -> Hdr10PlusMetadata {
    Hdr10PlusMetadata::decode_with(bytes, layout, &mut |w| panic!("{w:?}")).unwrap()
}

fn assert_bytes(meta: &Hdr10PlusMetadata, layout: Hdr10PlusOptions, bytes: &[u8]) {
    let mut out = [0xAA; MAX_METADATA_LEN];
    let len = meta.encode_with(layout, &mut out).unwrap();
    assert_eq!(&out[..len], bytes);
    assert_eq!(&decode(bytes, layout), meta);
}

fn encode(meta: &Hdr10PlusMetadata, layout: Hdr10PlusOptions) -> Result<usize, EncodeError> {
    bare(meta.encode_with(layout, &mut [0; MAX_METADATA_LEN]))
}

/// The refusal without its value and window, which their own test checks.
fn bare(result: Result<usize, EncodeError>) -> Result<usize, EncodeError> {
    result.map_err(|error| match error {
        EncodeError::OutsideStandard { field, .. } => outside_error(field),
        other => other,
    })
}

fn outside_error(field: &'static str) -> EncodeError {
    EncodeError::OutsideStandard {
        field,
        value: None,
        window: None,
    }
}

fn not_allowed(field: &'static str) -> Result<usize, EncodeError> {
    Err(outside_error(field))
}

fn refused(field: &'static str) -> Result<usize, EncodeError> {
    Err(EncodeError::FieldOutOfRange { field })
}

/// Whether decoding `meta`'s bytes gives exactly this warning.
fn warns(meta: &Hdr10PlusMetadata, expected: DynamicHdrWarning) -> bool {
    let (bytes, len) = meta.encode_buffer(ANY_VALUE).unwrap();
    let mut seen = [false; 2];
    let decoded = Hdr10PlusMetadata::decode(&bytes[..len], &mut |w| {
        seen[usize::from(w != expected)] = true;
    })
    .unwrap();
    assert_eq!(&decoded, meta);
    seen == [true, false]
}

#[test]
fn a_full_message_has_the_surveyed_layout() {
    assert_bytes(&full(), Hdr10PlusOptions::default(), &FULL);
    let mut out = [0; MAX_METADATA_LEN];
    let len = full().encode(&mut out).unwrap();
    assert_eq!(&out[..len], &FULL);
    assert_eq!(
        Hdr10PlusMetadata::decode(&FULL, &mut |w| panic!("{w:?}")),
        Ok(full())
    );
}

#[test]
fn the_default_is_a_version_1_message_with_one_window() {
    assert_bytes(
        &Hdr10PlusMetadata::default(),
        Hdr10PlusOptions::default(),
        &MINIMAL,
    );
}

#[test]
fn one_saturation_weight_per_message_is_a_setting() {
    let mut per_message = two_windows();
    per_message.windows.windows[0].color_saturation_weight = Some(33);
    assert_bytes(&per_message, PER_MESSAGE_LAYOUT, &PER_MESSAGE);
    let mut per_window = two_windows();
    per_window.windows.windows[0].color_saturation_weight = Some(33);
    assert_bytes(&per_window, Hdr10PlusOptions::default(), &PER_WINDOW);
    // A weight for a later window has no place in one per message.
    per_window.windows.windows[1].color_saturation_weight = Some(1);
    assert_eq!(
        encode(&per_window, PER_MESSAGE_LAYOUT),
        refused("windows.color_saturation_weight")
    );
    assert!(encode(&per_window, Hdr10PlusOptions::default()).is_ok());
}

#[test]
fn geometry_for_every_window_in_version_0_is_a_setting() {
    let mut meta = Hdr10PlusMetadata {
        application_version: 0,
        ..Default::default()
    };
    meta.windows.windows[0].geometry = Some(geometry(100));
    assert_bytes(&meta, EVERY_WINDOW_LAYOUT, &EVERY_WINDOW);
    assert_eq!(
        encode(&meta, Hdr10PlusOptions::default()),
        refused("windows.geometry")
    );
    // In version 1 it places geometry as the default does.
    meta.application_version = 1;
    assert_eq!(
        encode(&meta, EVERY_WINDOW_LAYOUT),
        refused("windows.geometry")
    );
    assert_bytes(&Hdr10PlusMetadata::default(), EVERY_WINDOW_LAYOUT, &MINIMAL);
}

#[test]
fn a_later_window_needs_geometry() {
    let mut meta = two_windows();
    meta.windows.windows[1].geometry = None;
    assert_eq!(
        encode(&meta, Hdr10PlusOptions::default()),
        refused("windows.geometry")
    );
}

#[test]
fn a_header_that_is_not_hdr10plus_is_warned() {
    type Change = fn(&mut Hdr10PlusMetadata);
    let cases: [(&str, u16, Change); 4] = [
        ("itu_t_t35_country_code", 0xB4, |m| {
            m.itu_t_t35_country_code = 0xB4
        }),
        ("terminal_provider_code", 0x003B, |m| {
            m.terminal_provider_code = 0x003B
        }),
        ("terminal_provider_oriented_code", 2, |m| {
            m.terminal_provider_oriented_code = 2
        }),
        ("application_identifier", 1, |m| {
            m.application_identifier = 1
        }),
    ];
    for (field, found, change) in cases {
        let mut meta = Hdr10PlusMetadata::default();
        change(&mut meta);
        assert!(
            warns(&meta, DynamicHdrWarning::UnexpectedHeader { field, found }),
            "{field}"
        );
    }
}

#[test]
fn an_undefined_version_is_warned() {
    let meta = Hdr10PlusMetadata {
        application_version: 2,
        ..Default::default()
    };
    let warning = DynamicHdrWarning::UnknownEnumValue {
        field: "application_version",
        raw: 2,
    };
    assert!(warns(&meta, warning));
}

/// Version 0 allows 15 anchors and version 1 nine: more are read with a warning and not
/// written.
#[test]
fn the_anchors_a_version_allows_are_enforced() {
    let with = |version, count| {
        let mut meta = Hdr10PlusMetadata {
            application_version: version,
            ..Default::default()
        };
        let mut tone = ToneMapping::default();
        tone.bezier_curve_anchors.count = count;
        meta.windows.windows[0].tone_mapping = Some(tone);
        meta
    };
    let layout = Hdr10PlusOptions::default();
    assert!(encode(&with(0, 15), layout).is_ok());
    assert!(encode(&with(1, 9), layout).is_ok());
    // Nine in version 1 are within range: nothing is warned.
    let mut out = [0; MAX_METADATA_LEN];
    let len = with(1, 9).encode(&mut out).unwrap();
    assert_eq!(decode(&out[..len], layout), with(1, 9));
    assert_eq!(
        encode(&with(1, 10), layout),
        not_allowed("bezier_curve_anchors.count")
    );
    assert_eq!(
        encode(&with(0, 16), layout),
        refused("bezier_curve_anchors.count")
    );

    // Version 0's bytes, relabelled as version 1.
    let (mut bytes, len) = with(0, 10).encode_buffer(layout).unwrap();
    bytes[6] = 1;
    let mut warned = false;
    let decoded = Hdr10PlusMetadata::decode(&bytes[..len], &mut |w| {
        warned |= w
            == DynamicHdrWarning::ValueOutOfRange {
                field: "bezier_curve_anchors.count",
                value: 10,
            };
    })
    .unwrap();
    assert!(warned);
    assert_eq!(decoded, with(1, 10));
}

#[test]
fn what_cannot_be_parsed_is_malformed() {
    let malformed = |bytes: &[u8], fault| {
        Hdr10PlusMetadata::decode(bytes, &mut |_| {})
            == Err(DecodeError::MalformedPayload { fault })
    };
    for len in 0..FULL.len() {
        assert!(
            malformed(&FULL[..len], PayloadFault::TooShort),
            "{len} bytes"
        );
    }
    // No window.
    let mut none = MINIMAL;
    none[7] &= 0x3F;
    assert!(malformed(&none, PayloadFault::NoWindows));
    // A table over 25 rows or columns, which the 5 bits can say.
    for (rows, cols) in [(26u8, 1u8), (1, 26)] {
        let meta = Hdr10PlusMetadata {
            mastering_display_actual_peak_luminance: Some(table(1, 1, &[0])),
            ..Default::default()
        };
        let (mut bytes, _) = meta.encode_buffer(ANY_VALUE).unwrap();
        // The sizes follow the header, the count, 28 bits of targeted display, 298 of
        // statistics and the table's flag.
        for (i, bit) in (385..395).enumerate() {
            let size = u16::from(rows) << 5 | u16::from(cols);
            let mask = 0x80u8 >> (bit % 8);
            bytes[bit / 8] &= !mask;
            if size & (0x200 >> i) != 0 {
                bytes[bit / 8] |= mask;
            }
        }
        assert!(
            malformed(&bytes[..200], PayloadFault::TableTooLarge),
            "{rows} by {cols}"
        );
    }
}

#[test]
fn a_value_its_field_cannot_hold_is_refused() {
    type Change = fn(&mut Hdr10PlusMetadata);
    fn window(m: &mut Hdr10PlusMetadata) -> &mut Hdr10PlusWindow {
        &mut m.windows.windows[0]
    }
    fn tone(m: &mut Hdr10PlusMetadata) -> &mut ToneMapping {
        window(m).tone_mapping.as_mut().unwrap()
    }
    fn peak(m: &mut Hdr10PlusMetadata) -> &mut ActualPeakLuminance {
        m.mastering_display_actual_peak_luminance.as_mut().unwrap()
    }
    let cases: [(&str, Change); 16] = [
        ("windows.count", |m| m.windows.count = 0),
        ("windows.count", |m| m.windows.count = 4),
        ("targeted_system_display_maximum_luminance", |m| {
            m.targeted_system_display_maximum_luminance = 1 << 27
        }),
        ("actual_peak_luminance.entries", |m| {
            peak(m).entries[0][0] = 16
        }),
        ("actual_peak_luminance.num_rows", |m| peak(m).num_rows = 26),
        ("actual_peak_luminance.num_cols", |m| peak(m).num_cols = 26),
        ("maxscl", |m| window(m).maxscl[2] = 1 << 17),
        ("average_maxrgb", |m| window(m).average_maxrgb = 1 << 17),
        ("distribution_maxrgb.count", |m| {
            window(m).distribution_maxrgb.count = 16
        }),
        ("distribution_maxrgb.percentages", |m| {
            window(m).distribution_maxrgb.percentages[0] = 128
        }),
        ("distribution_maxrgb.percentiles", |m| {
            window(m).distribution_maxrgb.percentiles[0] = 1 << 17
        }),
        ("fraction_bright_pixels", |m| {
            window(m).fraction_bright_pixels = 1024
        }),
        ("knee_point.x", |m| tone(m).knee_point.x = 4096),
        ("knee_point.y", |m| tone(m).knee_point.y = 4096),
        ("bezier_curve_anchors.anchors", |m| {
            tone(m).bezier_curve_anchors.anchors[0] = 1024
        }),
        ("color_saturation_weight", |m| {
            window(m).color_saturation_weight = Some(64)
        }),
    ];
    for (field, change) in cases {
        let mut meta = full();
        change(&mut meta);
        assert_eq!(encode(&meta, ANY_VALUE), refused(field));
    }
}

/// Data a count leaves out is refused rather than left out.
#[test]
fn data_beyond_a_count_is_refused() {
    type Change = fn(&mut Hdr10PlusMetadata);
    let cases: [(&str, Change); 6] = [
        ("windows", |m| m.windows.windows[2].maxscl = [7; 3]),
        ("actual_peak_luminance.entries", |m| {
            m.mastering_display_actual_peak_luminance
                .as_mut()
                .unwrap()
                .entries[0][2] = 1
        }),
        ("actual_peak_luminance.entries", |m| {
            m.mastering_display_actual_peak_luminance
                .as_mut()
                .unwrap()
                .entries[2][0] = 1
        }),
        ("distribution_maxrgb.percentages", |m| {
            m.windows.windows[0].distribution_maxrgb.percentages[2] = 1
        }),
        ("distribution_maxrgb.percentiles", |m| {
            m.windows.windows[0].distribution_maxrgb.percentiles[2] = 1
        }),
        ("bezier_curve_anchors.anchors", |m| {
            m.windows.windows[0]
                .tone_mapping
                .as_mut()
                .unwrap()
                .bezier_curve_anchors
                .anchors[2] = 1
        }),
    ];
    for (field, change) in cases {
        let mut meta = full();
        change(&mut meta);
        assert_eq!(
            encode(&meta, Hdr10PlusOptions::default()),
            Err(EncodeError::DataBeyondCount { field })
        );
    }
}

/// The largest message is accepted, and fits.
#[test]
fn the_largest_message_round_trips() {
    let mut meta = Hdr10PlusMetadata {
        application_version: 0,
        targeted_system_display_maximum_luminance: (1 << 27) - 1,
        targeted_system_display_actual_peak_luminance: Some(table(25, 25, &[15; 625])),
        mastering_display_actual_peak_luminance: Some(table(25, 25, &[15; 625])),
        ..Default::default()
    };
    meta.windows.count = 3;
    for (i, window) in meta.windows.windows.iter_mut().enumerate() {
        *window = statistics(100, 0);
        window.distribution_maxrgb.count = 15;
        window.distribution_maxrgb.percentages = [127; 15];
        window.distribution_maxrgb.percentiles = [(1 << 17) - 1; 15];
        window.geometry = (i > 0).then(|| geometry(1));
        let mut tone = tone_mapping();
        tone.bezier_curve_anchors = BezierAnchors {
            count: 15,
            anchors: [1023; 15],
        };
        window.tone_mapping = Some(tone);
        window.color_saturation_weight = Some(63);
    }
    let mut out = [0; MAX_METADATA_LEN];
    let len = meta.encode_with(ANY_VALUE, &mut out).unwrap();
    assert!(len < MAX_DYNAMIC_HDR_PAYLOAD);
    let decoded = Hdr10PlusMetadata::decode(&out[..len], &mut |_| {}).unwrap();
    assert_eq!(decoded, meta);
}

#[cfg(feature = "serde")]
#[test]
fn serde_round_trips_and_refuses_unknown_fields() {
    let json = serde_json::to_string(&full()).unwrap();
    assert_eq!(
        serde_json::from_str::<Hdr10PlusMetadata>(&json).unwrap(),
        full()
    );
    // A removed field is refused: reading past it would drop what it said.
    let mut window = serde_json::to_value(Hdr10PlusWindow::default()).unwrap();
    window["tone_mapping_flag"] = false.into();
    assert!(serde_json::from_value::<Hdr10PlusWindow>(window).is_err());
    let mut meta = serde_json::to_value(full()).unwrap();
    meta["application_mode"] = 0.into();
    assert!(serde_json::from_value::<Hdr10PlusMetadata>(meta).is_err());
    let layout: Hdr10PlusOptions =
        serde_json::from_str(r#"{"saturation_weight":"PerMessage"}"#).unwrap();
    assert_eq!(layout, PER_MESSAGE_LAYOUT);
}

#[test]
fn bytes_and_padding_left_over_are_warned() {
    let warned = |bytes: &[u8]| {
        let mut seen = None;
        Hdr10PlusMetadata::decode(bytes, &mut |w| seen = Some(w)).unwrap();
        seen
    };
    let mut bytes = [0; FULL.len() + 2];
    bytes[..FULL.len()].copy_from_slice(&FULL);
    assert_eq!(warned(&bytes[..FULL.len()]), None);
    assert_eq!(
        warned(&bytes),
        Some(DynamicHdrWarning::DataNotRead { bytes: 2 })
    );
    // The default message ends in padding; its lowest bit is the last.
    let mut padded = MINIMAL;
    *padded.last_mut().unwrap() |= 1;
    assert_eq!(
        warned(&padded),
        Some(DynamicHdrWarning::DataNotRead { bytes: 0 })
    );
}

/// Each limit of the standard: at it, written and silent; past it, warned, refused, and
/// written only when the options allow any value.
#[test]
fn values_outside_the_standard_are_warned_and_refused() {
    type Change = fn(&mut Hdr10PlusMetadata, u32);
    fn window(m: &mut Hdr10PlusMetadata) -> &mut Hdr10PlusWindow {
        &mut m.windows.windows[0]
    }
    fn second(m: &mut Hdr10PlusMetadata) -> &mut WindowGeometry {
        m.windows.windows[1].geometry.as_mut().unwrap()
    }
    // (field, the last value allowed, the first refused)
    let cases: [(&str, u32, u32, Change); 11] = [
        (
            "targeted_system_display_maximum_luminance",
            10_000,
            10_001,
            |m, v| m.targeted_system_display_maximum_luminance = v,
        ),
        ("maxscl", 100_000, 100_001, |m, v| window(m).maxscl[2] = v),
        ("average_maxrgb", 100_000, 100_001, |m, v| {
            window(m).average_maxrgb = v
        }),
        ("distribution_maxrgb.percentages", 100, 101, |m, v| {
            window(m).distribution_maxrgb.percentages[1] = v as u8
        }),
        (
            "distribution_maxrgb.percentiles",
            100_000,
            100_001,
            |m, v| window(m).distribution_maxrgb.percentiles[1] = v,
        ),
        ("fraction_bright_pixels", 1000, 1001, |m, v| {
            window(m).fraction_bright_pixels = v as u16
        }),
        ("rotation_angle", 180, 181, |m, v| {
            second(m).rotation_angle = v as u8
        }),
        ("semimajor_axis_internal_ellipse", 1, 0, |m, v| {
            second(m).semimajor_axis_internal_ellipse = v as u16
        }),
        // Not below the internal one, which is 108.
        ("semimajor_axis_external_ellipse", 108, 107, |m, v| {
            second(m).semimajor_axis_external_ellipse = v as u16
        }),
        ("semiminor_axis_external_ellipse", 1, 0, |m, v| {
            second(m).semiminor_axis_external_ellipse = v as u16
        }),
        // Ascending: the first percentage is 1 and the third 21.
        ("distribution_maxrgb.percentages", 20, 1, |m, v| {
            window(m).distribution_maxrgb.percentages = [0; 15];
            window(m).distribution_maxrgb.count = 2;
            window(m).distribution_maxrgb.percentages[..2].copy_from_slice(&[1, v as u8]);
            window(m).distribution_maxrgb.percentiles = [0; 15];
        }),
    ];
    for (field, allowed, outside, change) in cases {
        let mut meta = full();
        change(&mut meta, allowed);
        let layout = Hdr10PlusOptions::default();
        assert!(encode(&meta, layout).is_ok(), "{field} {allowed}");
        change(&mut meta, outside);
        assert_eq!(
            encode(&meta, layout),
            not_allowed(field),
            "{field} {outside}"
        );
        let value = outside;
        assert!(
            warns(&meta, DynamicHdrWarning::ValueOutOfRange { field, value }),
            "{field} {outside}"
        );
        assert!(encode(&meta, ANY_VALUE).is_ok());
    }
}

#[test]
fn what_version_1_does_not_allow_is_warned_and_refused() {
    type Change = fn(&mut Hdr10PlusMetadata);
    let cases: [(&str, Change); 4] = [
        ("windows.count", |m| {
            m.windows.count = 2;
            m.windows.windows[1] = m.windows.windows[0].clone();
            m.windows.windows[1].geometry = Some(geometry(100));
        }),
        ("targeted_system_display_actual_peak_luminance", |m| {
            m.targeted_system_display_actual_peak_luminance = Some(table(2, 2, &[1; 4]))
        }),
        ("mastering_display_actual_peak_luminance", |m| {
            m.mastering_display_actual_peak_luminance = Some(table(2, 2, &[1; 4]))
        }),
        ("color_saturation_weight", |m| {
            m.windows.windows[0].color_saturation_weight = Some(8)
        }),
    ];
    for (field, change) in cases {
        let mut meta = Hdr10PlusMetadata::default();
        change(&mut meta);
        assert_eq!(
            encode(&meta, Hdr10PlusOptions::default()),
            not_allowed(field)
        );
        assert!(warns(
            &meta,
            DynamicHdrWarning::NotAllowedInVersion { field }
        ));
        assert!(encode(&meta, ANY_VALUE).is_ok());
        // Version 0 may hold each.
        meta.application_version = 0;
        assert!(encode(&meta, Hdr10PlusOptions::default()).is_ok());
    }
    // Version 1 has exactly nine percentiles.
    for count in [8, 10] {
        let mut meta = Hdr10PlusMetadata::default();
        let distribution = &mut meta.windows.windows[0].distribution_maxrgb;
        distribution.count = count;
        distribution.percentages =
            core::array::from_fn(|i| if i < count.into() { i as u8 } else { 0 });
        let field = "distribution_maxrgb.count";
        assert_eq!(
            encode(&meta, Hdr10PlusOptions::default()),
            not_allowed(field)
        );
        let value = count.into();
        assert!(warns(
            &meta,
            DynamicHdrWarning::ValueOutOfRange { field, value }
        ));
    }
}

/// What is warned about the header and version is refused too.
#[test]
fn an_unknown_header_or_version_is_not_written_by_default() {
    for (field, change) in [("terminal_provider_code", 0), ("application_version", 1)] {
        let mut meta = Hdr10PlusMetadata::default();
        if change == 0 {
            meta.terminal_provider_code = 1;
        } else {
            meta.application_version = 2;
        }
        assert_eq!(
            encode(&meta, Hdr10PlusOptions::default()),
            not_allowed(field)
        );
        assert!(encode(&meta, ANY_VALUE).is_ok());
    }
}

/// Whether decoding `meta`'s bytes gives this warning among others.
fn hears(meta: &Hdr10PlusMetadata, expected: DynamicHdrWarning) -> bool {
    let (bytes, len) = meta.encode_buffer(ANY_VALUE).unwrap();
    let mut heard = false;
    Hdr10PlusMetadata::decode(&bytes[..len], &mut |w| heard |= w == expected).unwrap();
    heard
}

/// The checks reach past the first entry and the first window.
#[test]
fn later_entries_and_windows_are_checked() {
    let refused_as = |meta: &Hdr10PlusMetadata, field| {
        assert_eq!(
            encode(meta, Hdr10PlusOptions::default()),
            not_allowed(field)
        );
    };
    let mut meta = Hdr10PlusMetadata::default();
    let distribution = &mut meta.windows.windows[0].distribution_maxrgb;
    distribution.percentages[8] = 101;
    refused_as(&meta, "distribution_maxrgb.percentages");

    let mut meta = Hdr10PlusMetadata::default();
    meta.windows.windows[0].distribution_maxrgb.percentiles[8] = 100_001;
    refused_as(&meta, "distribution_maxrgb.percentiles");

    let mut meta = two_windows();
    meta.application_version = 1;
    meta.windows.windows[1].color_saturation_weight = Some(8);
    // The second window draws its own warning too.
    let field = "color_saturation_weight";
    assert!(hears(
        &meta,
        DynamicHdrWarning::NotAllowedInVersion { field }
    ));

    // Both semi-major axes 0: each is warned.
    let mut meta = two_windows();
    let geometry = meta.windows.windows[1].geometry.as_mut().unwrap();
    geometry.semimajor_axis_internal_ellipse = 0;
    geometry.semimajor_axis_external_ellipse = 0;
    for field in [
        "semimajor_axis_internal_ellipse",
        "semimajor_axis_external_ellipse",
    ] {
        assert!(hears(
            &meta,
            DynamicHdrWarning::ValueOutOfRange { field, value: 0 }
        ));
    }
}

/// Each rule of a single implementation: off, the value passes as the standard has it; on,
/// it is warned and refused, or for the looser one, the reverse.
#[test]
fn each_implementation_rule_is_a_setting() {
    type Change = fn(&mut Hdr10PlusMetadata);
    type Rule = fn(&mut Hdr10PlusRules);
    fn ten(m: &mut Hdr10PlusMetadata) {
        let distribution = &mut m.windows.windows[0].distribution_maxrgb;
        distribution.count = 10;
        distribution.percentages[..10].copy_from_slice(&[1, 5, 10, 25, 50, 75, 90, 95, 98, 99]);
    }
    let strict: [(&str, Change, Rule); 9] = [
        (
            "application_version",
            |m| m.application_version = 0,
            |r| r.only_version_1 = true,
        ),
        (
            "distribution_maxrgb.percentages",
            |m| m.windows.windows[0].distribution_maxrgb.percentages[8] = 100,
            |r| r.only_recommended_percentages = true,
        ),
        (
            "distribution_maxrgb.count",
            |m| {
                m.application_version = 0;
                m.windows.windows[0].distribution_maxrgb = Default::default();
            },
            |r| r.version_1_counts_in_every_version = true,
        ),
        (
            "bezier_curve_anchors.count",
            |m| {
                m.application_version = 0;
                let mut tone_mapping = ToneMapping::default();
                tone_mapping.bezier_curve_anchors.count = 10;
                m.windows.windows[0].tone_mapping = Some(tone_mapping);
            },
            |r| r.version_1_counts_in_every_version = true,
        ),
        (
            "fraction_bright_pixels",
            |m| m.windows.windows[0].fraction_bright_pixels = 1,
            |r| r.zero_bright_fraction_in_version_1 = true,
        ),
        (
            "targeted_system_display_actual_peak_luminance.num_rows",
            |m| {
                m.application_version = 0;
                m.targeted_system_display_actual_peak_luminance = Some(table(1, 2, &[0; 2]));
            },
            |r| r.tables_of_at_least_two = true,
        ),
        (
            "mastering_display_actual_peak_luminance.num_cols",
            |m| {
                m.application_version = 0;
                m.mastering_display_actual_peak_luminance = Some(table(2, 1, &[0; 2]));
            },
            |r| r.tables_of_at_least_two = true,
        ),
        (
            "targeted_system_display_maximum_luminance",
            |m| m.targeted_system_display_maximum_luminance = 400,
            |r| r.zero_luminance_exactly_without_tone_mapping = true,
        ),
        (
            "targeted_system_display_maximum_luminance",
            |m| m.windows.windows[0].tone_mapping = Some(ToneMapping::default()),
            |r| r.zero_luminance_exactly_without_tone_mapping = true,
        ),
    ];
    let warned = |meta: &Hdr10PlusMetadata, options, field| {
        let (bytes, len) = meta.encode_buffer(ANY_VALUE).unwrap();
        let mut heard = false;
        Hdr10PlusMetadata::decode_with(&bytes[..len], options, &mut |w| {
            heard |= matches!(w, DynamicHdrWarning::ValueOutOfRange { field: f, .. } if f == field);
        })
        .unwrap();
        heard
    };
    for (field, change, rule) in strict {
        let mut meta = Hdr10PlusMetadata::default();
        change(&mut meta);
        let mut options = Hdr10PlusOptions::default();
        assert!(encode(&meta, options).is_ok(), "{field}");
        assert!(!warned(&meta, options, field), "{field}");
        rule(&mut options.rules);
        assert_eq!(encode(&meta, options), not_allowed(field));
        assert!(warned(&meta, options, field), "{field}");
        // The default message passes every stricter rule.
        assert!(
            encode(&Hdr10PlusMetadata::default(), options).is_ok(),
            "{field}"
        );
    }

    // Ten percentiles: refused unless the rule allows them, and then only ten.
    let mut meta = Hdr10PlusMetadata::default();
    ten(&mut meta);
    let mut options = Hdr10PlusOptions::default();
    let field = "distribution_maxrgb.count";
    assert_eq!(encode(&meta, options), not_allowed(field));
    options.rules.ten_percentiles_in_version_1 = true;
    options.rules.only_recommended_percentages = true;
    assert!(encode(&meta, options).is_ok());
    assert!(!warned(&meta, options, field));
    meta.windows.windows[0].distribution_maxrgb.count = 8;
    meta.windows.windows[0].distribution_maxrgb.percentages[8..].fill(0);
    meta.windows.windows[0].distribution_maxrgb.percentiles[8..].fill(0);
    assert_eq!(encode(&meta, options), not_allowed(field));
}

/// A refusal says which value, and in which window.
#[test]
fn a_refusal_names_the_value_and_the_window() {
    let mut meta = two_windows();
    meta.windows.windows[1].average_maxrgb = 100_001;
    let error = meta.encode(&mut [0; MAX_METADATA_LEN]);
    let expected = EncodeError::OutsideStandard {
        field: "average_maxrgb",
        value: Some(100_001),
        window: Some(1),
    };
    assert_eq!(error, Err(expected));

    let mut meta = Hdr10PlusMetadata::default();
    meta.windows.windows[0].color_saturation_weight = Some(8);
    let expected = EncodeError::OutsideStandard {
        field: "color_saturation_weight",
        value: None,
        window: Some(0),
    };
    assert_eq!(meta.encode(&mut [0; MAX_METADATA_LEN]), Err(expected));
}

/// An undefined version is refused with the value found.
#[test]
fn an_undefined_version_is_refused_with_its_value() {
    let meta = Hdr10PlusMetadata {
        application_version: 2,
        ..Default::default()
    };
    let expected = EncodeError::OutsideStandard {
        field: "application_version",
        value: Some(2),
        window: None,
    };
    assert_eq!(meta.encode(&mut [0; MAX_METADATA_LEN]), Err(expected));
}

/// The rule takes no short list, though its percentages are the recommended ones.
#[test]
fn the_recommended_percentages_rule_takes_no_short_list() {
    let mut meta = Hdr10PlusMetadata::default();
    let distribution = &mut meta.windows.windows[0].distribution_maxrgb;
    distribution.count = 3;
    distribution.percentages[..3].copy_from_slice(&[1, 5, 10]);
    distribution.percentages[3..].fill(0);
    let mut options = Hdr10PlusOptions::default();
    options.rules.only_recommended_percentages = true;
    let expected = EncodeError::OutsideStandard {
        field: "distribution_maxrgb.count",
        value: Some(3),
        window: Some(0),
    };
    let mut out = [0; MAX_METADATA_LEN];
    assert_eq!(meta.encode_with(options, &mut out), Err(expected));
}
