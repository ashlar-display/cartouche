use super::*;
use core::fmt::Write;

/// Fixed room for one message, so the test runs without `alloc`.
struct Message {
    bytes: [u8; 96],
    len: usize,
}

impl Write for Message {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(core::fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn says(warning: &dyn core::fmt::Display, expected: &str) {
    let mut message = Message {
        bytes: [0; 96],
        len: 0,
    };
    write!(message, "{warning}").unwrap();
    assert_eq!(
        core::str::from_utf8(&message.bytes[..message.len]),
        Ok(expected)
    );
}

#[test]
fn each_avi_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            AviWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            AviWarning::ReservedFieldNonZero { byte: 4, bit: 3 },
            "reserved bit 3 of byte 4 is set",
        ),
        (
            AviWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            AviWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
        (
            AviWarning::UnexpectedHeader {
                field: "field",
                found: 11,
            },
            "field 11 is one no sender writes",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_audio_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            AudioWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            AudioWarning::ReservedFieldNonZero { byte: 4, bit: 3 },
            "reserved bit 3 of byte 4 is set",
        ),
        (
            AudioWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            AudioWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
        (
            AudioWarning::UnexpectedHeader {
                field: "field",
                found: 11,
            },
            "field 11 is one no sender writes",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_hdr_static_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            HdrStaticWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            HdrStaticWarning::ReservedFieldNonZero { byte: 4, bit: 3 },
            "reserved bit 3 of byte 4 is set",
        ),
        (
            HdrStaticWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            HdrStaticWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
        (
            HdrStaticWarning::UnexpectedHeader {
                field: "field",
                found: 11,
            },
            "field 11 is one no sender writes",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_hdmi_forum_vsi_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            HdmiForumVsiWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            HdmiForumVsiWarning::ReservedFieldNonZero { byte: 4, bit: 3 },
            "reserved bit 3 of byte 4 is set",
        ),
        (
            HdmiForumVsiWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            HdmiForumVsiWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
        (
            HdmiForumVsiWarning::UnexpectedHeader {
                field: "field",
                found: 11,
            },
            "field 11 is one no sender writes",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_dynamic_hdr_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            DynamicHdrWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            DynamicHdrWarning::UnexpectedHeader {
                field: "field",
                found: 11,
            },
            "field 11 is not the format's",
        ),
        (
            DynamicHdrWarning::ValueOutOfRange {
                field: "field",
                value: 7,
            },
            "field 7 is out of range",
        ),
        (
            DynamicHdrWarning::Required { field: "field" },
            "field is required and not there",
        ),
        (
            DynamicHdrWarning::NotAllowedInVersion { field: "field" },
            "field is not allowed in this version",
        ),
        (
            DynamicHdrWarning::MasteringGamutAssumed,
            "no mastering gamut given, taken as wider than BT.709",
        ),
        (
            DynamicHdrWarning::DataNotRead { bytes: 13 },
            "data after the metadata was not read, 13 whole bytes",
        ),
        (
            DynamicHdrWarning::DataNotRetained { field: "field" },
            "field was not kept",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_general_control_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            GeneralControlWarning::BothAvMuteFlags,
            "both AVMUTE flags are set",
        ),
        (
            GeneralControlWarning::PhaseWithoutDepth { phase: 1 },
            "packing phase 1 with no colour depth",
        ),
        (
            GeneralControlWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            GeneralControlWarning::SubpacketsDiffer { subpacket: 2 },
            "subpacket 2 differs from the first",
        ),
        (
            GeneralControlWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_emp_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            EmpWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
        (EmpWarning::DroppedSets { count: 8 }, "sets dropped: 8"),
        (
            EmpWarning::OutOfOrder {
                expected: 10,
                found: 11,
                count: 8,
            },
            "packets out of order: 8, first 11 where 10 was due",
        ),
        (
            EmpWarning::Incomplete {
                length: 50,
                received: 21,
            },
            "the last packet came after 21 of 50 bytes",
        ),
        (
            EmpWarning::Unfinished {
                length: 50,
                received: 21,
            },
            "no last packet, after 21 of 50 bytes",
        ),
        (
            EmpWarning::DataAfterLength,
            "bytes after the data are not zero",
        ),
        (
            EmpWarning::ReservedDataBitsSet { index: 9, bits: 12 },
            "reserved bits 0x0c set in data byte 9",
        ),
        (
            EmpWarning::LongerThanContent { length: 50 },
            "50 data bytes, more than the layout reads",
        ),
        (EmpWarning::VrrWithQms, "VRR and QMS are both on"),
        (EmpWarning::FvaWithQms, "an FVA factor with QMS"),
        (
            EmpWarning::FeatureInEmptySet,
            "a set of length 0 has a feature on",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_audio_clock_regeneration_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            AudioClockRegenerationWarning::SubpacketsDiffer { subpacket: 2 },
            "subpacket 2 differs from the first",
        ),
        (
            AudioClockRegenerationWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_acp_warning_says_what_is_wrong() {
    says(
        &AcpWarning::ReservedBitsSet { byte: 4, bits: 12 },
        "reserved bits 0x0c set in byte 4",
    );
}

#[test]
fn each_isrc_warning_says_what_is_wrong() {
    says(
        &IsrcWarning::ReservedBitsSet { byte: 4, bits: 12 },
        "reserved bits 0x0c set in byte 4",
    );
}

#[test]
fn each_gamut_metadata_warning_says_what_is_wrong() {
    says(
        &GamutMetadataWarning::ReservedBitsSet { byte: 4, bits: 12 },
        "reserved bits 0x0c set in byte 4",
    );
}

#[test]
fn each_spd_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            SpdWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            SpdWarning::LongerThanContent {
                length: 50,
                content: 6,
            },
            "length 50 is over the 6 of the content",
        ),
        (
            SpdWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            SpdWarning::HighBitSet { field: "field" },
            "field has a byte with bit 7 set",
        ),
        (
            SpdWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_hdr10_plus_vsif_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            Hdr10PlusVsifWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            Hdr10PlusVsifWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            Hdr10PlusVsifWarning::ValueOutOfRange {
                field: "field",
                value: 7,
            },
            "field 7 is out of range",
        ),
        (
            Hdr10PlusVsifWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn each_hdmi_vsi_warning_says_what_is_wrong() {
    for (warning, expected) in [
        (
            HdmiVsiWarning::ChecksumMismatch {
                expected: 10,
                found: 11,
            },
            "checksum 0x0b, expected 0x0a",
        ),
        (
            HdmiVsiWarning::LongerThanContent {
                length: 50,
                content: 6,
            },
            "length 50 is over the 6 of the content",
        ),
        (
            HdmiVsiWarning::UnknownEnumValue {
                field: "field",
                raw: 5,
            },
            "field has an unknown value, 5",
        ),
        (
            HdmiVsiWarning::ReservedBitsSet { byte: 4, bits: 12 },
            "reserved bits 0x0c set in byte 4",
        ),
    ] {
        says(&warning, expected);
    }
}

#[test]
fn the_top_level_warning_says_what_the_wrapped_one_does() {
    for warning in [
        Warning::Avi(AviWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::Audio(AudioWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::Spd(SpdWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::HdrStatic(HdrStaticWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::HdmiForumVsi(HdmiForumVsiWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::HdmiVsi(HdmiVsiWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::Hdr10PlusVsif(Hdr10PlusVsifWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::GeneralControl(GeneralControlWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::AudioClockRegeneration(AudioClockRegenerationWarning::ReservedBitsSet {
            byte: 4,
            bits: 12,
        }),
        Warning::Emp(EmpWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::Acp(AcpWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::Isrc(IsrcWarning::ReservedBitsSet { byte: 4, bits: 12 }),
        Warning::GamutMetadata(GamutMetadataWarning::ReservedBitsSet { byte: 4, bits: 12 }),
    ] {
        says(&warning, "reserved bits 0x0c set in byte 4");
    }
}
