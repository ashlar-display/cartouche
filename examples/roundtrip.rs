//! Round-trip example: construct one of each InfoFrame type, encode to wire
//! packets, decode from those packets, and assert field equality.
//!
//! Run with:
//!
//! ```text
//! cargo run --example roundtrip
//! ```

use cartouche::audio::{
    AudioCodingType, AudioInfoFrame, ChannelCount, LfePlaybackLevel, SampleFrequency, SampleSize,
};
use cartouche::avi::{
    AviInfoFrame, BarInfo, Colorimetry, ExtendedColorimetry, PictureAspectRatio, ScanInfo,
};
use cartouche::dynamic_hdr::{Hdr10PlusMetadata, MAX_METADATA_LEN};
use cartouche::encode::IntoPackets;
use cartouche::hdmi_forum_vsi::HdmiForumVsi;
use cartouche::hdr_static::{Eotf, HdrStaticInfoFrame, StaticMetadata, StaticMetadataType1};
use display_types::ColorFormat;

fn main() {
    avi_round_trip();
    audio_round_trip();
    hdr_static_round_trip();
    hdmi_forum_vsi_round_trip();
    hdr10plus_metadata_round_trip();

    println!("All round-trips passed.");
}

fn avi_round_trip() {
    let mut original = AviInfoFrame::default();
    original.color_format = ColorFormat::YCbCr444;
    original.active_format_present = true;
    original.bar_info = BarInfo::BothPresent;
    original.scan_info = ScanInfo::Underscanned;
    original.colorimetry = Colorimetry::Extended;
    original.extended_colorimetry = ExtendedColorimetry::Bt2020YCC;
    original.picture_aspect_ratio = PictureAspectRatio::SixteenByNine;
    original.active_format_aspect_ratio = 0x08;
    original.vic = 97;

    let packet = original
        .clone()
        .into_packets()
        .unwrap()
        .value
        .next()
        .unwrap();
    let decoded = AviInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded.iter_warnings().next().is_none(),
        "unexpected warnings"
    );
    assert_eq!(decoded.value, original);
    println!("  AVI:            ok  (type code 0x{:02X})", packet[0]);
}

fn audio_round_trip() {
    let mut original = AudioInfoFrame::default();
    original.coding_type = AudioCodingType::Lpcm;
    original.channel_count = ChannelCount::Count(8);
    original.sample_freq = SampleFrequency::Hz192000;
    original.sample_size = SampleSize::Bits24;
    original.channel_allocation = 0x13;
    original.lfe_playback_level = LfePlaybackLevel::Plus10Db;
    original.downmix_inhibit = true;

    let packet = original
        .clone()
        .into_packets()
        .unwrap()
        .value
        .next()
        .unwrap();
    let decoded = AudioInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded.iter_warnings().next().is_none(),
        "unexpected warnings"
    );
    assert_eq!(decoded.value, original);
    println!("  Audio:          ok  (type code 0x{:02X})", packet[0]);
}

fn hdr_static_round_trip() {
    let mut metadata = StaticMetadataType1::default();
    metadata.display_primaries = [[15000, 30000], [7500, 3000], [34000, 16000]];
    metadata.white_point = [15635, 16450];
    metadata.max_mastering_luminance = 1000;
    metadata.min_mastering_luminance = 1;
    metadata.max_cll = 1000;
    metadata.max_fall = 400;
    let original = HdrStaticInfoFrame::new(Eotf::Pq, StaticMetadata::Type1(metadata));

    let packet = original
        .clone()
        .into_packets()
        .unwrap()
        .value
        .next()
        .unwrap();
    let decoded = HdrStaticInfoFrame::decode(&packet).unwrap();
    assert!(
        decoded.iter_warnings().next().is_none(),
        "unexpected warnings"
    );
    assert_eq!(decoded.value, original);
    println!("  HDR Static:     ok  (type code 0x{:02X})", packet[0]);
}

fn hdmi_forum_vsi_round_trip() {
    let mut original = HdmiForumVsi::default();
    original.allm = true;

    let packet = original
        .clone()
        .into_packets()
        .unwrap()
        .value
        .next()
        .unwrap();
    let decoded = HdmiForumVsi::decode(&packet).unwrap();
    assert!(
        decoded.iter_warnings().next().is_none(),
        "unexpected warnings"
    );
    assert_eq!(decoded.value, original);
    println!("  HDMI Forum VSI: ok  (type code 0x{:02X})", packet[0]);
}

fn hdr10plus_metadata_round_trip() {
    let mut original = Hdr10PlusMetadata::default();
    original.targeted_system_display_maximum_luminance = 1000;

    let mut bytes = [0; MAX_METADATA_LEN];
    let len = original.encode(&mut bytes).unwrap();
    let decoded = Hdr10PlusMetadata::decode(&bytes[..len], &mut |w| panic!("{w:?}")).unwrap();
    assert_eq!(decoded, original);
    println!("  HDR10+ data:    ok  ({len} bytes)");
}
