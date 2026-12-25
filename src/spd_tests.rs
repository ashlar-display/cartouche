//! Raw bytes are written out here, so that a wrong offset in the code shows.

use super::*;
use crate::decode;
use crate::frame::{InfoFrame, InfoFramePacket};
use crate::warn::Warning;

/// `packet` with the checksum that verifies.
fn summed(mut packet: [u8; 31]) -> [u8; 31] {
    let sum: u8 = packet.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    packet[3] = packet[3].wrapping_sub(sum);
    packet
}

/// "ACME" making a "Player", a DVD player.
fn acme_packet() -> [u8; 31] {
    let mut packet = [0u8; 31];
    packet[..3].copy_from_slice(&[0x83, 0x01, 25]);
    packet[4..8].copy_from_slice(b"ACME");
    packet[12..18].copy_from_slice(b"Player");
    packet[28] = 2;
    summed(packet)
}

fn acme() -> SpdInfoFrame {
    SpdInfoFrame {
        vendor_name: *b"ACME\0\0\0\0",
        product_description: *b"Player\0\0\0\0\0\0\0\0\0\0",
        source: SpdSource::DvdPlayer,
    }
}

fn send<F: IntoPackets>(frame: F) -> [u8; 31] {
    frame.into_packets().unwrap().value.next().unwrap()
}

#[test]
fn fields_are_where_the_frame_has_them() {
    let decoded = decode(&acme_packet()).unwrap();
    assert_eq!(decoded.value, InfoFramePacket::Spd(acme()));
    assert!(decoded.iter_warnings().next().is_none());
    assert_eq!(send(acme()), acme_packet());
    assert_eq!(send(InfoFrame::Spd(acme())), acme_packet());
}

#[test]
fn every_source_code_survives() {
    for code in 0..=255u8 {
        assert_eq!(SpdSource::from_code(code).code(), code);
    }
    assert_eq!(SpdSource::from_code(13), SpdSource::Pmp);
    assert_eq!(SpdSource::from_code(14), SpdSource::Reserved(14));
}

#[test]
fn another_version_or_a_short_length_is_refused() {
    let mut packet = acme_packet();
    packet[1] = 2;
    assert_eq!(
        decode(&packet).map(|_| ()),
        Err(DecodeError::UnsupportedVersion { found: 2 })
    );
    let mut packet = acme_packet();
    packet[2] = 24;
    assert_eq!(
        decode(&packet).map(|_| ()),
        Err(DecodeError::LengthTooShort {
            length: 24,
            needed: 25
        })
    );
    packet[2] = 28;
    assert_eq!(
        SpdInfoFrame::decode(&packet).map(|_| ()),
        Err(DecodeError::Truncated { claimed: 28 })
    );
}

#[test]
fn a_longer_frame_is_read_and_warned() {
    for length in [26u8, 27] {
        let mut packet = acme_packet();
        packet[2] = length;
        let decoded = SpdInfoFrame::decode(&summed(packet)).unwrap();
        assert_eq!(decoded.value, acme());
        assert_eq!(decoded.iter_warnings().count(), 1);
        assert!(decoded.iter_warnings().all(|w| *w
            == SpdWarning::LongerThanContent {
                length,
                content: 25
            }));
    }
}

#[test]
fn bytes_after_the_content_are_warned() {
    for byte in [29usize, 30] {
        let mut packet = acme_packet();
        packet[byte] = 0x11;
        let decoded = SpdInfoFrame::decode(&summed(packet)).unwrap();
        assert_eq!(decoded.iter_warnings().count(), 1);
        assert!(decoded.iter_warnings().all(|w| *w
            == SpdWarning::ReservedBitsSet {
                byte: byte as u8,
                bits: 0x11
            }));
    }
}

#[test]
fn a_bad_checksum_is_warned() {
    let mut packet = acme_packet();
    let right = packet[3];
    packet[3] = right.wrapping_add(1);
    let decoded = decode(&packet).unwrap();
    assert!(decoded.iter_warnings().all(|w| *w
        == Warning::Spd(SpdWarning::ChecksumMismatch {
            expected: right,
            found: packet[3]
        })));
    assert_eq!(decoded.iter_warnings().count(), 1);
}

#[test]
fn reserved_source_and_high_bits_are_warned_when_read_and_written() {
    let value = SpdInfoFrame {
        vendor_name: [0xC0; 8],
        product_description: [0x80; 16],
        source: SpdSource::Reserved(0x40),
    };
    let expected = [
        SpdWarning::UnknownEnumValue {
            field: "source",
            raw: 0x40,
        },
        SpdWarning::HighBitSet {
            field: "vendor_name",
        },
        SpdWarning::HighBitSet {
            field: "product_description",
        },
    ];
    let encoded = value.into_packets().unwrap();
    assert!(encoded.iter_warnings().eq(expected.iter()));
    let packet = send(value);
    let decoded = SpdInfoFrame::decode(&packet).unwrap();
    assert_eq!(decoded.value, value);
    assert!(decoded.iter_warnings().eq(expected.iter()));
}

#[test]
fn values_that_would_not_read_back_are_refused() {
    let shadowed = SpdInfoFrame {
        source: SpdSource::Reserved(2),
        ..acme()
    };
    assert_eq!(
        shadowed.into_packets().map(|_| ()),
        Err(EncodeError::FieldOutOfRange { field: "source" })
    );
    let freesync = SpdInfoFrame {
        vendor_name: [0x1A, 0, 0, 0, 0, 0, 0, 0],
        ..acme()
    };
    assert_eq!(
        freesync.into_packets().map(|_| ()),
        Err(EncodeError::FieldOutOfRange {
            field: "vendor_name"
        })
    );
}

/// AMD's frame has its own version and length, and is not a product description.
#[test]
fn amd_freesync_is_kept_apart() {
    for (version, length) in [(1u8, 8u8), (2, 9), (3, 16)] {
        let mut packet = [0u8; 31];
        packet[..3].copy_from_slice(&[0x83, version, length]);
        packet[4] = 0x1A;
        packet[9] = 0x30;
        let packet = summed(packet);
        let decoded = decode(&packet).unwrap();
        assert_eq!(decoded.value, InfoFramePacket::AmdFreeSync { packet });
        assert!(decoded.iter_warnings().next().is_none());

        let mut bad = packet;
        bad[3] = bad[3].wrapping_add(1);
        let decoded = decode(&bad).unwrap();
        assert!(
            decoded
                .iter_warnings()
                .all(|w| matches!(w, Warning::Spd(SpdWarning::ChecksumMismatch { .. })))
        );
        assert_eq!(decoded.iter_warnings().count(), 1);
    }
}
