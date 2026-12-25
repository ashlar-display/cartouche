//! The frames are built from outside the crate: from `Default`, or `new`, then assigned.

use cartouche::audio::AudioInfoFrame;
use cartouche::avi::AviInfoFrame;
use cartouche::data_island::{GcpColorDepth, GeneralControl};
use cartouche::encode::IntoPackets;
use cartouche::hdmi_forum_vsi::HdmiForumVsi;
use cartouche::hdmi_vsi::HdmiVsi;
use cartouche::hdr_static::{Eotf, HdrStaticInfoFrame, StaticMetadata, StaticMetadataType1};
use cartouche::spd::SpdInfoFrame;

fn sent<F: IntoPackets>(frame: F) -> [u8; 31] {
    let encoded = frame.into_packets();
    let Ok(mut encoded) = encoded else {
        panic!("a default encodes");
    };
    encoded.value.next().unwrap()
}

#[test]
fn a_default_avi_or_audio_frame_has_every_data_byte_zero() {
    for packet in [
        sent(AviInfoFrame::default()),
        sent(AudioInfoFrame::default()),
    ] {
        assert_eq!(packet[4..], [0; 27]);
    }
}

#[test]
fn a_default_forum_vsif_is_the_oui_and_version_alone() {
    let packet = sent(HdmiForumVsi::default());
    assert_eq!(packet[2], 5);
    assert_eq!(packet[4..9], [0xD8, 0x5D, 0xC4, 0x01, 0x00]);
    assert_eq!(packet[9..], [0; 22]);
}

#[test]
fn a_new_hdr_static_frame_holds_what_it_was_given() {
    let metadata = StaticMetadata::Type1(StaticMetadataType1::default());
    let packet = sent(HdrStaticInfoFrame::new(Eotf::Pq, metadata));
    assert_eq!(packet[4], 2);
    assert_eq!(packet[5..], [0; 26]);
}

/// A frame can be built at compile time, for a table in flash.
static HDR: HdrStaticInfoFrame = {
    let mut metadata = StaticMetadataType1::new();
    metadata.max_cll = 1000;
    HdrStaticInfoFrame::new(Eotf::Hlg, StaticMetadata::Type1(metadata))
};
static AVI: AviInfoFrame = {
    let mut frame = AviInfoFrame::new();
    frame.vic = 16;
    frame
};
static AUDIO: AudioInfoFrame = AudioInfoFrame::new();
static FORUM: HdmiForumVsi = {
    let mut frame = HdmiForumVsi::new();
    frame.allm = true;
    frame
};

#[test]
fn frames_are_built_in_statics() {
    assert_eq!(sent(HDR.clone())[4], 3);
    assert_eq!(sent(HDR.clone())[26..28], 1000u16.to_le_bytes());
    assert_eq!(sent(AVI.clone())[7], 16);
    assert_eq!(AUDIO, AudioInfoFrame::default());
    assert_eq!(sent(FORUM.clone())[8], 0x02);
}

#[test]
fn a_default_spd_frame_and_general_control_packet_are_zero() {
    assert_eq!(sent(SpdInfoFrame::default())[4..], [0; 27]);
    assert_eq!(
        GeneralControl::default().color_depth,
        GcpColorDepth::NotIndicated
    );
}

#[test]
fn a_default_hdmi_vsif_is_the_oui_alone() {
    let packet = sent(HdmiVsi::default());
    assert_eq!(packet[2], 4);
    assert_eq!(packet[4..7], [0x03, 0x0C, 0x00]);
    assert_eq!(packet[7..], [0; 24]);
}
