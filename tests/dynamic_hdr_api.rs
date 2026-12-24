//! A caller outside the crate can name and build every HDR10+ type.
use cartouche::dynamic_hdr::ValueLimits;
use cartouche::dynamic_hdr::{
    ActualPeakLuminance, BezierAnchors, Hdr10PlusMetadata, Hdr10PlusOptions, Hdr10PlusWindow,
    KneePoint, MAX_METADATA_LEN, SaturationWeightLayout, ToneMapping, WindowGeometry,
    WindowGeometryLayout,
};
use cartouche::dynamic_hdr::{
    MasteringGamut, SlHdrGamutMapping, SlHdrGamutParams, SlHdrOptions, SlHdrSaturationMapping,
    SlHdrSaturationRatios,
};
use cartouche::dynamic_hdr::{
    SlHdrBody, SlHdrMdcvInfo, SlHdrMetadata, SlHdrMode0, SlHdrMode1, SlHdrPayload,
    SlHdrPictureInfo, SlHdrTable15, SlHdrTable127,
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

    let mut layout = Hdr10PlusOptions::default();
    layout.window_geometry = WindowGeometryLayout::AfterFirstWindow;
    layout.saturation_weight = SaturationWeightLayout::PerWindow;
    layout.limits = ValueLimits::FieldWidths;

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

#[test]
fn slhdr_metadata_can_be_built() {
    let mut picture = SlHdrPictureInfo::default();
    picture.primaries = 9;
    let mut mastering = SlHdrMdcvInfo::default();
    mastering.max_mastering_luminance = 1000;
    let mut tables = SlHdrMode1::default();
    tables.luminance_mapping = SlHdrTable127::default();
    let mut body = SlHdrBody::default();
    body.target_picture_info = Some(picture);
    body.src_mdcv_info = Some(mastering);
    body.payload = SlHdrPayload::Mode1(tables);
    let mut points = SlHdrTable15::default();
    points.count = 0;
    let mut tone = SlHdrMode0::default();
    tone.saturation_gain = points;
    let _other_payload = SlHdrPayload::Mode0(tone);
    let mut metadata = SlHdrMetadata::default();
    metadata.body = Some(body);
    let mut out = [0; MAX_METADATA_LEN];
    let len = metadata.encode(&mut out).unwrap();
    let decoded = SlHdrMetadata::decode(&out[..len], &mut |w| panic!("{w:?}")).unwrap();
    assert_eq!(decoded, metadata);
}

#[cfg(any(feature = "alloc", feature = "std"))]
#[test]
fn an_slhdr_extension_can_be_built() {
    let mut extension = cartouche::dynamic_hdr::SlHdrExtension::default();
    extension.data = vec![1];
    let mut body = SlHdrBody::default();
    body.extension = Some(extension);
    let mut metadata = SlHdrMetadata::default();
    metadata.body = Some(body);
    let mut out = [0; MAX_METADATA_LEN];
    let len = metadata.encode(&mut out).unwrap();
    let decoded = SlHdrMetadata::decode(&out[..len], &mut |_| {}).unwrap();
    assert_eq!(decoded, metadata);
}

#[test]
fn an_hdr10plus_vsif_can_be_built() {
    let mut frame = cartouche::hdr10plus_vsif::Hdr10PlusVsif::default();
    frame.average_maxrgb = 1;
    let mut packets = cartouche::encode::IntoPackets::into_packets(frame)
        .unwrap()
        .value;
    let packet = packets.next().unwrap();
    let decoded = cartouche::hdr10plus_vsif::Hdr10PlusVsif::decode(&packet).unwrap();
    assert_eq!(decoded.value, frame);
}
