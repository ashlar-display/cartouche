#![no_main]

use cartouche::dynamic_hdr::{
    Hdr10PlusOptions, Hdr10PlusMetadata, MAX_METADATA_LEN, MasteringGamut, SaturationWeightLayout,
    SlHdrMetadata, SlHdrOptions, ValueLimits, WindowGeometryLayout,
};
use libfuzzer_sys::fuzz_target;

// Decode arbitrary bytes; whatever decodes without a warning must encode, and whatever
// encodes must decode to the same value.
fuzz_target!(|data: &[u8]| {
    let mut out = [0u8; MAX_METADATA_LEN];
    for window_geometry in [
        WindowGeometryLayout::AfterFirstWindow,
        WindowGeometryLayout::EveryWindowInVersion0,
    ] {
        for saturation_weight in [
            SaturationWeightLayout::PerWindow,
            SaturationWeightLayout::PerMessage,
        ] {
            let mut layout = Hdr10PlusOptions::default();
            layout.window_geometry = window_geometry;
            layout.saturation_weight = saturation_weight;
            layout.limits = if data.len() % 2 == 0 {
                ValueLimits::Standard
            } else {
                ValueLimits::FieldWidths
            };
            let mut warned = false;
            let Ok(first) = Hdr10PlusMetadata::decode_with(data, layout, &mut |_| warned = true)
            else {
                continue;
            };
            match first.encode_with(layout, &mut out) {
                Ok(len) => {
                    let second = Hdr10PlusMetadata::decode_with(&out[..len], layout, &mut |_| {})
                        .expect("it decodes");
                    assert_eq!(first, second, "round-trip mismatch");
                }
                Err(error) => assert!(warned, "a clean value does not encode: {error:?}"),
            }
        }
    }
    for mastering_gamut in [None, Some(MasteringGamut::Bt709), Some(MasteringGamut::Wide)] {
        let mut options = SlHdrOptions::default();
        options.mastering_gamut = mastering_gamut;
        if data.len() % 2 != 0 {
            options.limits = ValueLimits::FieldWidths;
        }
        let mut warned = false;
        let Ok(first) = SlHdrMetadata::decode_with(data, options, &mut |_| warned = true) else {
            continue;
        };
        match first.encode_with(options, &mut out) {
            Ok(len) => {
                let second = SlHdrMetadata::decode_with(&out[..len], options, &mut |_| {})
                    .expect("it decodes");
                assert_eq!(first, second, "round-trip mismatch");
            }
            Err(error) => assert!(warned, "a clean value does not encode: {error:?}"),
        }
    }
});
