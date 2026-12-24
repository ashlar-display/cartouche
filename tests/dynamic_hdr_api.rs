//! A caller outside the crate can name and build every Dynamic HDR metadata type.
#![cfg(any(feature = "alloc", feature = "std"))]

use cartouche::dynamic_hdr::{
    ApplicationMode, BezierAnchors, DynamicHdrInfoFrame, Hdr10PlusMetadata, Hdr10PlusWindow,
    Hdr10PlusWindows, KneePoint, ToneMapping,
};
use cartouche::encode::IntoPackets;

fn round_trip(frame: DynamicHdrInfoFrame) {
    let packets: Vec<[u8; 31]> = frame
        .clone()
        .into_packets()
        .unwrap()
        .value
        .take(100)
        .collect();
    let decoded = DynamicHdrInfoFrame::decode_sequence(&packets).unwrap();
    assert_eq!(decoded.value, frame);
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
    round_trip(DynamicHdrInfoFrame::Hdr10Plus(Hdr10PlusMetadata {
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
    }));
}
