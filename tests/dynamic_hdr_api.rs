//! A caller outside the crate can name and build every Dynamic HDR metadata type.
#![cfg(any(feature = "alloc", feature = "std"))]

use cartouche::dynamic_hdr::{
    ApplicationMode, BezierAnchors, Hdr10PlusMetadata, Hdr10PlusWindow, Hdr10PlusWindows,
    KneePoint, MAX_METADATA_LEN, ToneMapping,
};

fn round_trip(metadata: Hdr10PlusMetadata) {
    let mut out = [0; MAX_METADATA_LEN];
    let len = metadata.encode(&mut out).unwrap();
    let decoded = Hdr10PlusMetadata::decode(&out[..len], &mut |_| {}).unwrap();
    assert_eq!(decoded, metadata);
}

#[test]
fn hdr10plus_with_tone_mapping_can_be_built() {
    let window = Hdr10PlusWindow {
        tone_mapping: Some(ToneMapping {
            knee_point: KneePoint { x: 100, y: 200 },
            bezier_curve_anchors: BezierAnchors {
                count: 1,
                anchors: [300, 0, 0, 0, 0, 0, 0, 0, 0],
            },
        }),
        ..Default::default()
    };
    round_trip(Hdr10PlusMetadata {
        application_identifier: 4,
        application_mode: ApplicationMode::SceneBased,
        targeted_system_display_maximum_luminance: 1000,
        targeted_system_display_actual_peak_luminance: None,
        windows: Hdr10PlusWindows {
            count: 1,
            windows: [window, Default::default(), Default::default()],
        },
        mastering_display_actual_peak_luminance: None,
        color_saturation_weight: None,
    });
}
