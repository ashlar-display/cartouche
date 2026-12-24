#![no_main]

use cartouche::dynamic_hdr::{
    Hdr10PlusOptions, Hdr10PlusMetadata, MAX_METADATA_LEN, MasteringGamut, SaturationWeightLayout,
    SlHdrMetadata, SlHdrOptions, SlHdrPayload, ValueLimits, WindowGeometryLayout,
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
            let mut warned = false;
            let Ok(first) = Hdr10PlusMetadata::decode_with(data, layout, &mut |_| warned = true)
            else {
                continue;
            };
            // What is read is written when any value is allowed, and by default if it drew
            // no warning.
            for limits in [ValueLimits::Standard, ValueLimits::FieldWidths] {
                layout.limits = limits;
                match first.encode_with(layout, &mut out) {
                    Ok(len) => {
                        let second =
                            Hdr10PlusMetadata::decode_with(&out[..len], layout, &mut |_| {})
                                .expect("it decodes");
                        assert_eq!(first, second, "round-trip mismatch");
                    }
                    Err(error) => assert!(
                        warned && limits == ValueLimits::Standard,
                        "a decoded value does not encode: {error:?}"
                    ),
                }
            }
        }
    }
    for mastering_gamut in [None, Some(MasteringGamut::Bt709), Some(MasteringGamut::Wide)] {
        let mut options = SlHdrOptions::default();
        options.mastering_gamut = mastering_gamut;
        let mut warned = false;
        let Ok(first) = SlHdrMetadata::decode_with(data, options, &mut |_| warned = true) else {
            continue;
        };
        // An unknown payload is not retained, so it is not written back.
        let unknown = first
            .body
            .as_ref()
            .is_some_and(|body| matches!(body.payload, SlHdrPayload::Unknown(_)));
        for limits in [ValueLimits::Standard, ValueLimits::FieldWidths] {
            options.limits = limits;
            match first.encode_with(options, &mut out) {
                Ok(len) => {
                    let second = SlHdrMetadata::decode_with(&out[..len], options, &mut |_| {})
                        .expect("it decodes");
                    assert_eq!(first, second, "round-trip mismatch");
                }
                Err(error) => assert!(
                    unknown || (warned && limits == ValueLimits::Standard),
                    "a decoded value does not encode: {error:?}"
                ),
            }
        }
    }
});
