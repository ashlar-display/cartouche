//! The frames are built from outside the crate: from `Default`, or `new`, then assigned.

use cartouche::audio::AudioInfoFrame;
use cartouche::avi::AviInfoFrame;
use cartouche::encode::IntoPackets;
use cartouche::hdmi_forum_vsi::HdmiForumVsi;
use cartouche::hdr_static::{Eotf, HdrStaticInfoFrame, StaticMetadata, StaticMetadataType1};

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
