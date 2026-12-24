//! A caller outside the crate can name and build every HDR10+ type.
use cartouche::dynamic_hdr::{
    ActualPeakLuminance, BezierAnchors, Hdr10PlusLayout, Hdr10PlusMetadata, Hdr10PlusWindow,
    KneePoint, MAX_METADATA_LEN, SaturationWeightLayout, ToneMapping, WindowGeometry,
    WindowGeometryLayout,
};
use cartouche::dynamic_hdr::{
    MasteringGamut, SlHdrGamutMapping, SlHdrGamutParams, SlHdrOptions, SlHdrSaturationMapping,
    SlHdrSaturationRatios,
};

#[test]
fn hdr10plus_metadata_can_be_built() {
    let mut anchors = BezierAnchors::default();
    anchors.count = 1;
    anchors.anchors[0] = 300;
    let mut tone_mapping = ToneMapping::default();
    tone_mapping.knee_point = KneePoint::default();
    tone_mapping.bezier_curve_anchors = anchors;
    let mut window = Hdr10PlusWindow::default();
    window.geometry = Some(WindowGeometry::default());
    window.tone_mapping = Some(tone_mapping);
    let mut metadata = Hdr10PlusMetadata::default();
    metadata.targeted_system_display_maximum_luminance = 1000;
    metadata.mastering_display_actual_peak_luminance = Some(ActualPeakLuminance::default());
    metadata.windows.count = 2;
    metadata.windows.windows[1] = window;

    let mut layout = Hdr10PlusLayout::default();
    layout.window_geometry = WindowGeometryLayout::AfterFirstWindow;
    layout.saturation_weight = SaturationWeightLayout::PerWindow;

    let mut out = [0; MAX_METADATA_LEN];
    let len = metadata.encode_with(layout, &mut out).unwrap();
    let decoded = Hdr10PlusMetadata::decode_with(&out[..len], layout, &mut |_| {}).unwrap();
    assert_eq!(decoded, metadata);
}

#[test]
fn a_gamut_mapping_block_can_be_built() {
    let mut ratios = SlHdrSaturationRatios::default();
    ratios.one_segment = 1;
    let mut params = SlHdrGamutParams::default();
    params.saturation = SlHdrSaturationMapping::Global(ratios);
    let _block = SlHdrGamutMapping::Parameters(params);
    let mut options = SlHdrOptions::default();
    options.mastering_gamut = Some(MasteringGamut::Wide);
    assert_eq!(options.mastering_gamut, Some(MasteringGamut::Wide));
}
