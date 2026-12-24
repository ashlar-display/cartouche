use super::ValueLimits;
use super::{
    MAX_METADATA_LEN, MasteringGamut, SlHdrGamutMapping, SlHdrGamutParams, SlHdrMetadata,
    SlHdrOptions, SlHdrRules, SlHdrSaturationMapping, SlHdrSaturationRatios,
};
use crate::error::{DecodeError, EncodeError, PayloadFault};
use crate::warn::DynamicHdrWarning;

// Packed by hand from the standard's syntax tables, not by the code under test. Each is a
// message with a BT.709 target and no source mastering display information.
#[cfg(any(feature = "alloc", feature = "std"))]
const PRESET_EXTENDED: [u8; 37] = [
    0xB5, 0x00, 0x3A, 0x00, 0x01, 0x00, 0xA8, 0x01, 0x00, 0x64, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x03, 0x00, 0x01, 0xAB,
];
const PRESET: [u8; 34] = [
    0xB5, 0x00, 0x3A, 0x00, 0x01, 0x00, 0xA0, 0x01, 0x00, 0x64, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x03,
];
const PER_COLOUR: [u8; 53] = [
    0xB5, 0x00, 0x3A, 0x00, 0x01, 0x00, 0xA0, 0x01, 0x00, 0x64, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x81, 0x45, 0x34, 0xE3, 0x96, 0x5D, 0x77, 0xCA, 0x72, 0xEF, 0x58, 0xD1, 0xFC, 0x71,
    0xC5, 0x4C, 0x5D, 0x8D, 0x88,
];
const GLOBAL: [u8; 37] = [
    0xB5, 0x00, 0x3A, 0x00, 0x01, 0x00, 0xA0, 0x01, 0x00, 0x64, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x6E, 0xE1, 0x40,
];
const PLAIN: [u8; 35] = [
    0xB5, 0x00, 0x3A, 0x00, 0x01, 0x00, 0xA0, 0x01, 0x00, 0x64, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x01, 0x00,
];

const NO_RULES: SlHdrRules = SlHdrRules {
    message_idc_1: false,
    mode_value_of_0_or_1: false,
    picture_and_display_info_required: false,
    target_of_100_and_0: false,
    curves_of_65_points: false,
};
const WIDE: SlHdrOptions = SlHdrOptions {
    mastering_gamut: Some(MasteringGamut::Wide),
    limits: ValueLimits::Standard,
    rules: NO_RULES,
    original_picture_info_follows_its_flag: false,
};
const ANY: SlHdrOptions = SlHdrOptions {
    mastering_gamut: Some(MasteringGamut::Wide),
    limits: ValueLimits::FieldWidths,
    rules: NO_RULES,
    original_picture_info_follows_its_flag: false,
};
const NARROW: SlHdrOptions = SlHdrOptions {
    mastering_gamut: Some(MasteringGamut::Bt709),
    limits: ValueLimits::Standard,
    rules: NO_RULES,
    original_picture_info_follows_its_flag: false,
};

fn decode(bytes: &[u8], options: SlHdrOptions) -> SlHdrMetadata {
    SlHdrMetadata::decode_with(bytes, options, &mut |w| panic!("{w:?}")).unwrap()
}

/// The warnings of a decode, up to two.
fn warnings(bytes: &[u8], options: SlHdrOptions) -> [Option<DynamicHdrWarning>; 2] {
    let mut seen = [None, None];
    let mut n = 0;
    SlHdrMetadata::decode_with(bytes, options, &mut |w| {
        seen[n] = Some(w);
        n += 1;
    })
    .unwrap();
    seen
}

fn block(metadata: &SlHdrMetadata) -> &Option<SlHdrGamutMapping> {
    &metadata.body.as_ref().unwrap().gamut_mapping
}

fn with_block(block: SlHdrGamutMapping) -> SlHdrMetadata {
    let mut metadata = decode(&PLAIN, WIDE);
    metadata.body.as_mut().unwrap().gamut_mapping = Some(block);
    metadata
}

fn encode(metadata: &SlHdrMetadata, options: SlHdrOptions) -> Result<usize, EncodeError> {
    bare(metadata.encode_with(options, &mut [0; MAX_METADATA_LEN]))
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

fn assert_bytes(metadata: &SlHdrMetadata, bytes: &[u8]) {
    let mut out = [0; MAX_METADATA_LEN];
    let len = metadata.encode_with(WIDE, &mut out).unwrap();
    assert_eq!(&out[..len], bytes);
}

fn ratios(one_segment: u8, two_segment_wcg: u8, two_segment_scg: u8) -> SlHdrSaturationRatios {
    SlHdrSaturationRatios {
        one_segment,
        two_segment_wcg,
        two_segment_scg,
    }
}

fn per_colour() -> SlHdrGamutParams {
    SlHdrGamutParams {
        saturation: SlHdrSaturationMapping::PerColour(core::array::from_fn(|c| {
            let c = c as u8;
            ratios(c, c + 1, c + 2)
        })),
        lightness_mapping_mode: 3,
        lm_weight_factor: Some([1, 2, 3, 4, 5, 6]),
        cropping_mode_scg: 3,
        cm_weight_factor: Some([6, 5, 4, 3, 2, 1]),
        cm_cropped_lm_enabled_flag: Some(true),
        hue_adjustment_mode: 3,
        hue_global_preservation_ratio: None,
        hue_preservation_ratio: Some([7, 0, 7, 0, 7, 0]),
        hue_alignment_correction: Some([2, 4, 6, 1, 3, 5]),
        chrom_adjustment_param: Some([0, 1, 2, 3, 0, 1]),
    }
}

#[test]
fn every_block_has_the_standards_layout() {
    let global = SlHdrGamutParams {
        saturation: SlHdrSaturationMapping::Global(ratios(5, 6, 7)),
        hue_adjustment_mode: 2,
        hue_global_preservation_ratio: Some(4),
        ..Default::default()
    };
    for (bytes, expected) in [
        (&PRESET[..], SlHdrGamutMapping::Mode(3)),
        (&PER_COLOUR, SlHdrGamutMapping::Parameters(per_colour())),
        (&GLOBAL, SlHdrGamutMapping::Parameters(global)),
        (&PLAIN, SlHdrGamutMapping::Parameters(Default::default())),
    ] {
        let metadata = decode(bytes, WIDE);
        assert_eq!(block(&metadata), &Some(expected));
        assert_bytes(&metadata, bytes);
    }
}

#[cfg(any(feature = "alloc", feature = "std"))]
#[test]
fn an_extension_follows_the_block() {
    let metadata = decode(&PRESET_EXTENDED, WIDE);
    assert_eq!(block(&metadata), &Some(SlHdrGamutMapping::Mode(3)));
    assert_bytes(&metadata, &PRESET_EXTENDED);
    assert_eq!(metadata.body.unwrap().extension.unwrap().data, [0xAB]);
}

#[test]
fn an_unstated_mastering_gamut_is_assumed_wide_and_warned() {
    assert_eq!(
        warnings(&GLOBAL, SlHdrOptions::default()),
        [Some(DynamicHdrWarning::MasteringGamutAssumed), None]
    );
    let assumed = SlHdrMetadata::decode(&GLOBAL, &mut |_| {}).unwrap();
    assert_eq!(assumed, decode(&GLOBAL, WIDE));
    // The assumption writes the same bytes.
    let mut out = [0; MAX_METADATA_LEN];
    let len = assumed.encode(&mut out).unwrap();
    assert_eq!(&out[..len], &GLOBAL);
}

#[test]
fn a_bt709_mastering_display_has_no_block() {
    let narrow = SlHdrMetadata::decode_with(&PLAIN, NARROW, &mut |_| {}).unwrap();
    assert_eq!(block(&narrow), &None);
    let mut metadata = decode(&PLAIN, WIDE);
    assert_eq!(encode(&metadata, NARROW), refused("gamut_mapping"));
    metadata.body.as_mut().unwrap().gamut_mapping = None;
    assert!(encode(&metadata, NARROW).is_ok());
    assert_eq!(encode(&metadata, WIDE), refused("gamut_mapping"));
}

#[test]
fn only_a_bt709_target_has_a_block() {
    for (primaries, warned) in [(Some(9), false), (None, false), (Some(2), true)] {
        let mut metadata = decode(&PLAIN, WIDE);
        let body = metadata.body.as_mut().unwrap();
        match primaries {
            Some(primaries) => body.target_picture_info.as_mut().unwrap().primaries = primaries,
            None => body.target_picture_info = None,
        }
        assert_eq!(encode(&metadata, ANY), refused("gamut_mapping"));
        metadata.body.as_mut().unwrap().gamut_mapping = None;
        let (bytes, len) = metadata.encode_buffer(ANY).unwrap();
        let expected = warned.then_some(DynamicHdrWarning::ValueOutOfRange {
            field: "target_picture_primaries",
            value: 2,
        });
        assert_eq!(warnings(&bytes[..len], WIDE), [expected, None]);
    }
}

/// The source mastering display values, where there are any, say the gamut.
#[test]
fn the_source_display_decides_over_the_caller() {
    use super::slhdr::SlHdrMdcvInfo;
    let display = |v: [u16; 8]| SlHdrMdcvInfo {
        primaries: [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]]],
        ref_white_x: v[6],
        ref_white_y: v[7],
        max_mastering_luminance: 1000,
        ..Default::default()
    };
    let cases = [
        // BT.709, exactly and roughly.
        (
            [15000, 30000, 7500, 3000, 32000, 16500, 15635, 16450],
            false,
        ),
        (
            [15100, 29900, 7400, 3100, 31900, 16400, 15635, 16450],
            false,
        ),
        // BT.2020.
        ([8500, 39850, 6550, 2300, 35400, 14600, 15635, 16450], true),
        // P3-D65.
        ([13250, 34500, 7500, 3000, 34000, 16000, 15635, 16450], true),
        // Halfway between BT.709 and P3-D65: not closer to BT.709.
        ([14125, 32250, 7500, 3000, 33000, 16250, 15635, 16450], true),
    ];
    for (values, wide) in cases {
        let mut metadata = decode(&PLAIN, WIDE);
        let body = metadata.body.as_mut().unwrap();
        body.src_mdcv_info = Some(display(values));
        if !wide {
            body.gamut_mapping = None;
        }
        // Whatever the caller says.
        for options in [WIDE, NARROW] {
            let (bytes, len) = metadata.encode_buffer(options).unwrap();
            assert_eq!(decode(&bytes[..len], SlHdrOptions::default()), metadata);
        }
    }
}

#[test]
fn a_reserved_mode_is_warned_and_not_written() {
    for (mode, reserved) in [
        (0, false),
        (3, false),
        (4, true),
        (63, true),
        (64, false),
        (127, false),
        (128, true),
    ] {
        let mut bytes = PRESET;
        let metadata = decode(&PRESET, WIDE);
        let at = bytes.len() - 1;
        assert_eq!(block(&metadata), &Some(SlHdrGamutMapping::Mode(3)));
        assert_eq!(bytes[at], 3);
        bytes[at] = mode;
        let expected = reserved.then_some(DynamicHdrWarning::ValueOutOfRange {
            field: "gamut_mapping_mode",
            value: mode.into(),
        });
        assert_eq!(warnings(&bytes, WIDE), [expected, None], "{mode}");
        let written = encode(&with_block(SlHdrGamutMapping::Mode(mode)), WIDE);
        assert_eq!(written.is_err(), reserved, "{mode}");
    }
    // Mode 1 is the parameters.
    assert_eq!(
        encode(&with_block(SlHdrGamutMapping::Mode(1)), WIDE),
        refused("gamut_mapping_mode")
    );
}

#[test]
fn the_undefined_saturation_mode_is_warned_and_not_written() {
    let mut bytes = PLAIN;
    let at = bytes.len() - 1;
    assert_eq!(bytes[at], 0);
    bytes[at] = 0xC0;
    let expected = DynamicHdrWarning::UnknownEnumValue {
        field: "sat_mapping_mode",
        raw: 3,
    };
    assert_eq!(warnings(&bytes, WIDE), [Some(expected), None]);
    let params = SlHdrGamutParams {
        saturation: SlHdrSaturationMapping::Reserved,
        ..Default::default()
    };
    assert_eq!(
        encode(&with_block(SlHdrGamutMapping::Parameters(params)), WIDE),
        not_allowed("sat_mapping_mode")
    );
}

#[test]
fn a_field_must_be_there_exactly_when_its_mode_says() {
    type Change = fn(&mut SlHdrGamutParams);
    let cases: [(&str, Change); 16] = [
        ("lm_weight_factor", |p| p.lm_weight_factor = None),
        ("lm_weight_factor", |p| p.lightness_mapping_mode = 2),
        ("cm_weight_factor", |p| p.cm_weight_factor = None),
        ("cm_cropped_lm_enabled_flag", |p| {
            p.cm_cropped_lm_enabled_flag = None
        }),
        ("hue_preservation_ratio", |p| {
            p.hue_preservation_ratio = None
        }),
        ("hue_global_preservation_ratio", |p| {
            p.hue_global_preservation_ratio = Some(1)
        }),
        ("hue_alignment_correction", |p| {
            p.hue_adjustment_mode = 0;
            p.hue_preservation_ratio = None;
        }),
        ("chrom_adjustment_param", |p| {
            p.hue_adjustment_mode = 0;
            p.hue_preservation_ratio = None;
            p.hue_alignment_correction = None;
        }),
        ("lightness_mapping_mode", |p| {
            p.lightness_mapping_mode = 4;
            p.lm_weight_factor = None;
        }),
        ("cropping_mode_scg", |p| {
            p.cropping_mode_scg = 4;
            p.cm_weight_factor = None;
        }),
        ("hue_adjustment_mode", |p| {
            p.hue_adjustment_mode = 4;
            p.hue_preservation_ratio = None;
        }),
        ("lm_weight_factor", |p| p.lm_weight_factor = Some([8; 6])),
        ("chrom_adjustment_param", |p| {
            p.chrom_adjustment_param = Some([4; 6])
        }),
        ("sat_1seg_ratio", |p| {
            p.saturation = SlHdrSaturationMapping::Global(ratios(8, 0, 0))
        }),
        ("sat_2seg_ratio_wcg", |p| {
            p.saturation = SlHdrSaturationMapping::Global(ratios(0, 8, 0))
        }),
        ("sat_2seg_ratio_scg", |p| {
            p.saturation = SlHdrSaturationMapping::Global(ratios(0, 0, 8))
        }),
    ];
    for (field, change) in cases {
        let mut params = per_colour();
        change(&mut params);
        let metadata = with_block(SlHdrGamutMapping::Parameters(params));
        assert_eq!(encode(&metadata, WIDE), refused(field), "{field}");
    }
    let global_ratio_missing = SlHdrGamutParams {
        hue_adjustment_mode: 2,
        ..Default::default()
    };
    assert_eq!(
        encode(
            &with_block(SlHdrGamutMapping::Parameters(global_ratio_missing)),
            WIDE
        ),
        refused("hue_global_preservation_ratio")
    );
}

#[test]
fn a_message_cut_short_is_malformed() {
    for len in 0..PER_COLOUR.len() {
        assert_eq!(
            SlHdrMetadata::decode_with(&PER_COLOUR[..len], WIDE, &mut |_| {}),
            Err(DecodeError::MalformedPayload {
                fault: PayloadFault::TooShort
            }),
            "{len} bytes"
        );
    }
}

/// A block-less message, from a BT.709 mastering display the message does not describe.
#[test]
fn an_unstated_gamut_reads_no_block_where_the_message_ends() {
    let mut metadata = decode(&PLAIN, WIDE);
    metadata.body.as_mut().unwrap().gamut_mapping = None;
    let (bytes, len) = metadata.encode_buffer(NARROW).unwrap();
    assert_eq!(
        warnings(&bytes[..len], SlHdrOptions::default()),
        [Some(DynamicHdrWarning::MasteringGamutAssumed), None]
    );
    let decoded = SlHdrMetadata::decode(&bytes[..len], &mut |_| {}).unwrap();
    assert_eq!(decoded, metadata);
    let mut out = [0; MAX_METADATA_LEN];
    assert_eq!(decoded.encode(&mut out), Ok(len));
    assert_eq!(out[..len], bytes[..len]);
}

/// With an extension after it, a missing block could not be told from a present one.
#[cfg(any(feature = "alloc", feature = "std"))]
#[test]
fn an_unstated_gamut_refuses_an_extension_without_a_block() {
    let mut metadata = decode(&PRESET_EXTENDED, WIDE);
    metadata.body.as_mut().unwrap().gamut_mapping = None;
    assert_eq!(
        encode(&metadata, SlHdrOptions::default()),
        refused("gamut_mapping")
    );
    assert!(encode(&metadata, NARROW).is_ok());
}

/// What is left over is reported: a wrong gamut would otherwise drop a block unseen.
#[cfg(any(feature = "alloc", feature = "std"))]
#[test]
fn what_is_left_unread_is_warned() {
    // Told the display is BT.709, the decoder leaves the block's two bytes.
    let unread = DynamicHdrWarning::DataNotRead { bytes: 2 };
    assert_eq!(warnings(&PLAIN, NARROW), [Some(unread), None]);
    for extra in [0x00, 0xAD] {
        let mut bytes = PLAIN.to_vec();
        bytes.push(extra);
        let one = DynamicHdrWarning::DataNotRead { bytes: 1 };
        assert_eq!(warnings(&bytes, WIDE), [Some(one), None]);
    }
}

/// Mastering values of all zero are no display: the caller, or the assumption, decides.
#[test]
fn an_all_zero_source_display_says_nothing() {
    let mut metadata = decode(&PLAIN, WIDE);
    metadata.body.as_mut().unwrap().src_mdcv_info = Some(super::slhdr::SlHdrMdcvInfo {
        max_mastering_luminance: 1000,
        ..Default::default()
    });
    let (bytes, len) = metadata.encode_buffer(WIDE).unwrap();
    assert_eq!(decode(&bytes[..len], WIDE), metadata);
    assert_eq!(
        warnings(&bytes[..len], SlHdrOptions::default()),
        [Some(DynamicHdrWarning::MasteringGamutAssumed), None]
    );
    assert_eq!(encode(&metadata, NARROW), refused("gamut_mapping"));
}

/// One reader taken through what no single message holds: a foreign header, an assumed
/// gamut, a reserved saturation mode, cropping, and a payload mode that is not defined.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn one_reader_reports_each_thing_it_cannot_take_at_its_word() {
    let mut metadata = with_block(SlHdrGamutMapping::Parameters(SlHdrGamutParams {
        saturation: SlHdrSaturationMapping::Reserved,
        cropping_mode_scg: 1,
        cm_cropped_lm_enabled_flag: Some(true),
        ..Default::default()
    }));
    assert_eq!(encode(&metadata, WIDE), not_allowed("sat_mapping_mode"));
    metadata.terminal_provider_code = 1;
    let (reserved, reserved_len) = metadata.encode_buffer(ANY).unwrap();
    let mut unknown = PLAIN;
    // The payload mode, the last three bits of the flags byte.
    unknown[6] |= 7;

    let mut seen = alloc::vec::Vec::new();
    let mut push = |w: DynamicHdrWarning| seen.push(w.field());
    let read = SlHdrMetadata::decode_with(
        &reserved[..reserved_len],
        SlHdrOptions::default(),
        &mut push,
    )
    .unwrap();
    assert_eq!(read, metadata);
    SlHdrMetadata::decode_with(&unknown, SlHdrOptions::default(), &mut push).unwrap();
    // A byte past the gamut mapping block.
    let mut long = [0xFF; PLAIN.len() + 1];
    long[..PLAIN.len()].copy_from_slice(&PLAIN);
    SlHdrMetadata::decode_with(&long, SlHdrOptions::default(), &mut push).unwrap();
    assert_eq!(
        seen,
        [
            "terminal_provider_code",
            "gamut_mapping",
            "sat_mapping_mode",
            "sl_hdr_payload_mode",
            "payload",
            "gamut_mapping",
            "data",
        ]
    );
}

/// What cannot be written is reported first, though the mode is written before it.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn a_field_too_wide_is_reported_before_an_undefined_mode() {
    let mut metadata = with_block(SlHdrGamutMapping::Mode(10));
    let body = metadata.body.as_mut().unwrap();
    body.extension = Some(crate::dynamic_hdr::SlHdrExtension {
        extension_6bits: 0xFF,
        data: Default::default(),
    });
    assert_eq!(
        metadata.encode(&mut [0; MAX_METADATA_LEN]),
        Err(EncodeError::FieldOutOfRange {
            field: "extension_6bits"
        })
    );
}
