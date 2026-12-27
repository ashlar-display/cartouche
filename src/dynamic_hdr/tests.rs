use super::*;
#[cfg(any(feature = "alloc", feature = "std"))]
use crate::dynamic_hdr::slhdr::SlHdrExtension;
#[cfg(any(feature = "alloc", feature = "std"))]
use crate::dynamic_hdr::slhdr::{
    SlHdrBody, SlHdrMdcvInfo, SlHdrMetadata, SlHdrMode0, SlHdrMode1, SlHdrPayload,
    SlHdrPictureInfo, SlHdrTable15, SlHdrTable127,
};
use crate::warn::DynamicHdrWarning;
#[cfg(any(feature = "alloc", feature = "std"))]
// --- BitReader tests ---
#[test]
fn bit_reader_single_byte_full() {
    let mut r = BitReader::new(&[0b1010_1010]);
    assert_eq!(r.read_u8(8).unwrap(), 0b1010_1010);
    assert_eq!(r.remaining_bits(), 0);
}

#[test]
fn bit_reader_msb_first_ordering() {
    // Read 4 bits then 4 bits from 0b1100_0011.
    let mut r = BitReader::new(&[0b1100_0011]);
    assert_eq!(r.read_u8(4).unwrap(), 0b1100);
    assert_eq!(r.read_u8(4).unwrap(), 0b0011);
}

#[test]
fn bit_reader_spans_byte_boundary() {
    // Read 3 bits from byte 0 and 5 bits that straddle into byte 1.
    // data = [0b101_00000, 0b11111_000]
    // read_u8(8) starting at bit 5 of byte 0 should give bits 5,6,7 of
    // byte 0 and bits 0,1,2,3,4 of byte 1.
    let mut r = BitReader::new(&[0b10100000, 0b11111000]);
    let _ = r.read_u8(5).unwrap(); // consume first 5 bits
    assert_eq!(r.read_u8(8).unwrap(), 0b000_11111);
}

#[test]
fn bit_reader_read_bool() {
    let mut r = BitReader::new(&[0b1000_0000]);
    assert!(r.read_bool().unwrap());
    assert!(!r.read_bool().unwrap());
}

#[test]
fn bit_reader_read_u32_wide() {
    // Pack 0xDEAD_BEEF into 4 bytes and read it back as 32 bits.
    let data = 0xDEAD_BEEFu32.to_be_bytes();
    let mut r = BitReader::new(&data);
    assert_eq!(r.read_u32(32).unwrap(), 0xDEAD_BEEF);
}

#[test]
fn bit_reader_short_read_is_error() {
    let mut r = BitReader::new(&[0xFFu8]);
    let _ = r.read_u8(8).unwrap();
    assert!(matches!(
        r.read_u8(1),
        Err(DecodeError::MalformedPayload { .. })
    ));
}

// --- BitWriter tests ---

#[test]
fn bit_writer_single_byte_full() {
    let mut w = BitWriter::new();
    w.write_u8(0b1010_1010, 8);
    let (buf, len) = w.finish();
    assert_eq!(len, 1);
    assert_eq!(buf[0], 0b1010_1010);
}

#[test]
fn bit_writer_msb_first_ordering() {
    let mut w = BitWriter::new();
    w.write_u8(0b1100, 4);
    w.write_u8(0b0011, 4);
    let (buf, len) = w.finish();
    assert_eq!(len, 1);
    assert_eq!(buf[0], 0b1100_0011);
}

#[test]
#[expect(
    clippy::unusual_byte_groupings,
    reason = "the groups mark the bit fields written"
)]
fn bit_writer_spans_byte_boundary() {
    let mut w = BitWriter::new();
    w.write_u8(0b10111, 5); // top 5 bits of byte 0
    w.write_u8(0b110, 3); // remaining 3 bits of byte 0
    w.write_u8(0b01010101, 8); // byte 1
    let (buf, len) = w.finish();
    assert_eq!(len, 2);
    assert_eq!(buf[0], 0b10111_110);
    assert_eq!(buf[1], 0b01010101);
}

#[test]
fn bit_writer_write_bool() {
    let mut w = BitWriter::new();
    w.write_bool(true);
    w.write_bool(false);
    w.write_bool(true);
    // Remaining 5 bits are zero → byte = 0b101_00000
    let (buf, len) = w.finish();
    assert_eq!(len, 1);
    assert_eq!(buf[0], 0b1010_0000);
}

#[test]
fn bit_writer_round_trip_with_reader() {
    let mut w = BitWriter::new();
    w.write_u32(0xDEAD_BEEF, 32);
    w.write_u8(0b101, 3);
    w.write_u16(0x1234, 13);
    let (buf, len) = w.finish();

    let mut r = BitReader::new(&buf[..len]);
    assert_eq!(r.read_u32(32).unwrap(), 0xDEAD_BEEF);
    assert_eq!(r.read_u8(3).unwrap(), 0b101);
    assert_eq!(r.read_u16(13).unwrap(), 0x1234);
    assert_eq!(r.remaining_bits(), 0);
}

#[test]
fn bit_writer_partial_final_byte() {
    // Writing 9 bits should consume exactly 2 bytes (1 full + 1 partial).
    let mut w = BitWriter::new();
    w.write_u16(0b1_1111_1111, 9);
    let (buf, len) = w.finish();
    assert_eq!(len, 2);
    assert_eq!(buf[0], 0b1111_1111);
    assert_eq!(buf[1] >> 7, 1); // top bit of second byte
}

#[test]
fn bit_reader_remaining_bits() {
    let mut r = BitReader::new(&[0xFF, 0xFF]);
    assert_eq!(r.remaining_bits(), 16);
    let _ = r.read_u8(3).unwrap();
    assert_eq!(r.remaining_bits(), 13);
}

// --- Hdr10PlusMetadata::decode tests ---

/// The same for SL-HDR.
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_round_trips(original: &SlHdrMetadata) {
    let mut out = [0; MAX_METADATA_LEN];
    let len = original.encode(&mut out).unwrap();
    let decoded = SlHdrMetadata::decode(&out[..len], &mut |_| {}).unwrap();
    assert_eq!(&decoded, original);
}

// --- SlHdrMetadata::decode tests ---

/// Build an SL-HDR mode-0 payload with all optional body fields present:
/// original_picture_info, target_picture_info, src_mdcv_info, and mode-0
/// fine-tuning (2 entries) and saturation-gain (1 entry) tables.
#[cfg(any(feature = "alloc", feature = "std"))]
fn make_slhdr_full_body_payload() -> (alloc::vec::Vec<u8>, SlHdrMetadata) {
    let mut w = BitWriter::new();
    // Header
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4); // sl_hdr_mode_value_minus1
    w.write_u8(1, 4); // sl_hdr_spec_major_version_idc
    w.write_u8(0, 7); // sl_hdr_spec_minor_version_idc
    w.write_bool(false); // sl_hdr_cancel_flag
    // Body flags — all optional blocks present, mode 0
    w.write_bool(true); // sl_hdr_persistence_flag
    w.write_bool(true); // original_picture_info_present_flag
    w.write_bool(true); // target_picture_info_present_flag
    w.write_bool(true); // src_mdcv_info_present_flag
    w.write_bool(false); // sl_hdr_extension_present_flag
    w.write_u8(0, 3); // sl_hdr_payload_mode = 0
    // original_picture_info
    w.write_u8(1, 8);
    w.write_u16(1000, 16);
    w.write_u16(5, 16);
    // target_picture_info
    w.write_u8(9, 8);
    w.write_u16(400, 16);
    w.write_u16(1, 16);
    // src_mdcv_info: primaries (3 × x,y), ref_white, mastering luminance
    w.write_u16(100, 16);
    w.write_u16(200, 16); // primaries[0]
    w.write_u16(300, 16);
    w.write_u16(400, 16); // primaries[1]
    w.write_u16(500, 16);
    w.write_u16(600, 16); // primaries[2]
    w.write_u16(700, 16);
    w.write_u16(800, 16); // ref_white_x, ref_white_y
    w.write_u16(900, 16);
    w.write_u16(10, 16); // max/min mastering luminance
    // matrix_coefficient_values (4 × 16)
    for v in [1u16, 2, 3, 4] {
        w.write_u16(v, 16);
    }
    // chroma_to_luma_injection (2 × 16)
    for v in [5u16, 6] {
        w.write_u16(v, 16);
    }
    // k_coefficient_values (3 × 8)
    for v in [7u8, 8, 9] {
        w.write_u8(v, 8);
    }
    // Mode 0: five scalars, then ftm_count(4), sg_count(4), ftm entries, sg entries
    w.write_u8(10, 8); // black_level_offset
    w.write_u8(20, 8); // white_level_offset
    w.write_u8(30, 8); // shadow_gain_control
    w.write_u8(40, 8); // highlight_gain_control
    w.write_u8(50, 8); // mid_tone_width_adjustment_factor
    w.write_u8(2, 4); // tone_mapping_output_fine_tuning count = 2
    w.write_u8(1, 4); // saturation_gain count = 1
    w.write_u8(11, 8);
    w.write_u8(22, 8); // ftm[0]: x, y
    w.write_u8(33, 8);
    w.write_u8(44, 8); // ftm[1]: x, y
    w.write_u8(55, 8);
    w.write_u8(66, 8); // sg[0]: x, y
    let (buf, len) = w.finish();
    let payload = buf[..len].to_vec();

    let mut ftm = SlHdrTable15 {
        count: 2,
        ..Default::default()
    };
    ftm.x[0] = 11;
    ftm.y[0] = 22;
    ftm.x[1] = 33;
    ftm.y[1] = 44;
    let mut sg = SlHdrTable15 {
        count: 1,
        ..Default::default()
    };
    sg.x[0] = 55;
    sg.y[0] = 66;

    let expected = SlHdrMetadata {
        itu_t_t35_country_code: 0xB5,
        terminal_provider_code: 0x003A,
        terminal_provider_oriented_code_message_idc: 0x00,
        sl_hdr_mode_value_minus1: 0,
        sl_hdr_spec_major_version_idc: 1,
        sl_hdr_spec_minor_version_idc: 0,
        body: Some(SlHdrBody {
            extension_not_retained: false,
            sl_hdr_persistence_flag: true,
            repetition_period: 0,
            original_picture_info: Some(SlHdrPictureInfo {
                primaries: 1,
                max_luminance: 1000,
                min_luminance: 5,
            }),
            target_picture_info: Some(SlHdrPictureInfo {
                primaries: 9,
                max_luminance: 400,
                min_luminance: 1,
            }),
            src_mdcv_info: Some(SlHdrMdcvInfo {
                primaries: [[100, 200], [300, 400], [500, 600]],
                ref_white_x: 700,
                ref_white_y: 800,
                max_mastering_luminance: 900,
                min_mastering_luminance: 10,
            }),
            matrix_coefficient_values: [1, 2, 3, 4],
            chroma_to_luma_injection: [5, 6],
            k_coefficient_values: [7, 8, 9],
            gamut_mapping: None,
            payload: SlHdrPayload::Mode0(SlHdrMode0 {
                tone_mapping_input_signal_black_level_offset: 10,
                tone_mapping_input_signal_white_level_offset: 20,
                shadow_gain_control: 30,
                highlight_gain_control: 40,
                mid_tone_width_adjustment_factor: 50,
                tone_mapping_output_fine_tuning: ftm,
                saturation_gain: sg,
            }),
            extension: None,
        }),
    };
    (payload, expected)
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_full_body_decode() {
    let (payload, expected) = make_slhdr_full_body_payload();
    let got = SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap();
    assert_eq!(got, expected);
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_full_body_round_trip() {
    slhdr_round_trips(&make_slhdr_full_body_payload().1);
}

/// Build a minimal SL-HDR payload with `sl_hdr_cancel_flag = true`.
#[cfg(any(feature = "alloc", feature = "std"))]
fn make_slhdr_cancelled_payload() -> alloc::vec::Vec<u8> {
    let mut w = BitWriter::new();
    w.write_u8(0xB5, 8); // itu_t_t35_country_code
    w.write_u16(0x003A, 16); // terminal_provider_code
    w.write_u8(0x00, 8); // terminal_provider_oriented_code_message_idc
    w.write_u8(0, 4); // sl_hdr_mode_value_minus1
    w.write_u8(1, 4); // sl_hdr_spec_major_version_idc
    w.write_u8(0, 7); // sl_hdr_spec_minor_version_idc
    w.write_bool(true); // sl_hdr_cancel_flag = true → no body
    let (buf, len) = w.finish();
    buf[..len].to_vec()
}

/// Build a minimal SL-HDR mode-0 payload (no optional info blocks,
/// no extension, empty fine-tuning and saturation-gain tables).
#[cfg(any(feature = "alloc", feature = "std"))]
fn make_slhdr_mode0_payload() -> alloc::vec::Vec<u8> {
    let mut w = BitWriter::new();
    // Header
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4); // sl_hdr_mode_value_minus1
    w.write_u8(1, 4); // sl_hdr_spec_major_version_idc
    w.write_u8(0, 7); // sl_hdr_spec_minor_version_idc
    w.write_bool(false); // sl_hdr_cancel_flag = false
    // Body flags
    w.write_bool(true); // sl_hdr_persistence_flag
    w.write_bool(false); // original_picture_info_present_flag
    w.write_bool(false); // target_picture_info_present_flag
    w.write_bool(false); // src_mdcv_info_present_flag
    w.write_bool(false); // sl_hdr_extension_present_flag
    w.write_u8(0, 3); // sl_hdr_payload_mode = 0
    // matrix_coefficient_values (4 × 16)
    for _ in 0..4 {
        w.write_u16(0, 16);
    }
    // chroma_to_luma_injection (2 × 16)
    for _ in 0..2 {
        w.write_u16(0, 16);
    }
    // k_coefficient_values (3 × 8)
    for _ in 0..3 {
        w.write_u8(0, 8);
    }
    // Mode 0 fields
    w.write_u8(10, 8); // black_level_offset
    w.write_u8(20, 8); // white_level_offset
    w.write_u8(30, 8); // shadow_gain_control
    w.write_u8(40, 8); // highlight_gain_control
    w.write_u8(50, 8); // mid_tone_width_adjustment_factor
    w.write_u8(0, 4); // tone_mapping_output_fine_tuning_num_val = 0
    w.write_u8(0, 4); // saturation_gain_num_val = 0
    let (buf, len) = w.finish();
    buf[..len].to_vec()
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_cancel_flag_produces_no_body() {
    let payload = make_slhdr_cancelled_payload();
    let meta = SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap();
    assert!(meta.body.is_none());
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_cancelled_round_trip() {
    let payload = make_slhdr_cancelled_payload();
    slhdr_round_trips(&SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap());
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_unknown_payload_mode_warning() {
    // Build a minimal SL-HDR body with sl_hdr_payload_mode = 7 (unknown).
    let mut w = BitWriter::new();
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4);
    w.write_u8(1, 4);
    w.write_u8(0, 7);
    w.write_bool(false); // sl_hdr_cancel_flag
    w.write_bool(false); // sl_hdr_persistence_flag
    w.write_bool(false); // original_picture_info_present_flag
    w.write_bool(false); // target_picture_info_present_flag
    w.write_bool(false); // src_mdcv_info_present_flag
    w.write_bool(false); // sl_hdr_extension_present_flag
    w.write_u8(7, 3); // sl_hdr_payload_mode = 7 (unknown)
    // matrix, chroma, k all zero
    for _ in 0..4 {
        w.write_u16(0, 16);
    }
    for _ in 0..2 {
        w.write_u16(0, 16);
    }
    for _ in 0..3 {
        w.write_u8(0, 8);
    }
    // No mode-specific bits for unknown mode.
    let (buf, len) = w.finish();
    let payload = &buf[..len];

    let mut warnings = alloc::vec::Vec::new();
    let meta = SlHdrMetadata::decode(payload, &mut |w| warnings.push(w)).unwrap();
    assert!(warnings.iter().any(|w| matches!(
        w,
        DynamicHdrWarning::UnknownEnumValue {
            field: "sl_hdr_payload_mode",
            raw: 7
        }
    )));
    let body = meta.body.as_ref().unwrap();
    assert!(matches!(body.payload, SlHdrPayload::Unknown(7)));

    assert!(warnings.contains(&DynamicHdrWarning::DataNotRetained { field: "payload" }));
    assert_eq!(
        meta.encode(&mut [0; MAX_METADATA_LEN]),
        Err(EncodeError::FieldOutOfRange {
            field: "sl_hdr_payload_mode"
        })
    );
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_extension_round_trip() {
    // Build mode-0 payload with extension_present=true, 2 extension bytes.
    let mut w = BitWriter::new();
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4);
    w.write_u8(1, 4);
    w.write_u8(0, 7);
    w.write_bool(false); // sl_hdr_cancel_flag
    w.write_bool(false); // sl_hdr_persistence_flag
    w.write_bool(false); // original_picture_info_present_flag
    w.write_bool(false); // target_picture_info_present_flag
    w.write_bool(false); // src_mdcv_info_present_flag
    w.write_bool(true); // sl_hdr_extension_present_flag
    w.write_u8(0, 3); // sl_hdr_payload_mode = 0
    for _ in 0..4 {
        w.write_u16(0, 16);
    } // matrix
    for _ in 0..2 {
        w.write_u16(0, 16);
    } // chroma
    for _ in 0..3 {
        w.write_u8(0, 8);
    } // k
    // Mode 0: all zero, empty tables
    w.write_u8(0, 8);
    w.write_u8(0, 8);
    w.write_u8(0, 8);
    w.write_u8(0, 8);
    w.write_u8(0, 8);
    w.write_u8(0, 4);
    w.write_u8(0, 4); // ftm_count=0, sg_count=0
    // Extension block
    w.write_u8(0x3F, 6); // extension_6bits
    w.write_u16(2, 10); // length = 2
    w.write_u8(0xAB, 8); // data[0]
    w.write_u8(0xCD, 8); // data[1]
    let (buf, len) = w.finish();
    let payload = buf[..len].to_vec();

    let original = SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap();
    let ext = original.body.as_ref().unwrap().extension.as_ref().unwrap();
    assert_eq!(ext.extension_6bits, 0x3F);
    assert_eq!(ext.data, alloc::vec![0xAB, 0xCD]);

    slhdr_round_trips(&original);
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_mode0_decode() {
    let payload = make_slhdr_mode0_payload();
    let meta = SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap();
    let body = meta.body.as_ref().unwrap();
    match &body.payload {
        SlHdrPayload::Mode0(m) => {
            assert_eq!(m.tone_mapping_input_signal_black_level_offset, 10);
            assert_eq!(m.tone_mapping_input_signal_white_level_offset, 20);
            assert_eq!(m.shadow_gain_control, 30);
            assert_eq!(m.highlight_gain_control, 40);
            assert_eq!(m.mid_tone_width_adjustment_factor, 50);
            assert_eq!(m.tone_mapping_output_fine_tuning.count, 0);
            assert_eq!(m.saturation_gain.count, 0);
        }
        other => panic!("expected Mode0, got {other:?}"),
    }
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_malformed_short_payload_is_error() {
    assert!(matches!(
        SlHdrMetadata::decode(&[], &mut |_| {}),
        Err(DecodeError::MalformedPayload { .. })
    ));
}

/// Build an SL-HDR mode-1 payload with the opposite sampling flags to
/// `make_slhdr_mode1_payload`: luminance-mapping is *uniform* (no x values)
/// and colour-correction is *non-uniform* (x values present).
#[cfg(any(feature = "alloc", feature = "std"))]
fn make_slhdr_mode1_alt_sampling_payload() -> alloc::vec::Vec<u8> {
    let mut w = BitWriter::new();
    // Header
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4);
    w.write_u8(1, 4);
    w.write_u8(0, 7);
    w.write_bool(false); // sl_hdr_cancel_flag
    w.write_bool(true); // sl_hdr_persistence_flag
    w.write_bool(false);
    w.write_bool(false);
    w.write_bool(false); // optional info absent
    w.write_bool(false); // no extension
    w.write_u8(1, 3); // sl_hdr_payload_mode = 1
    for _ in 0..4 {
        w.write_u16(0, 16);
    } // matrix
    for _ in 0..2 {
        w.write_u16(0, 16);
    } // chroma
    for _ in 0..3 {
        w.write_u8(0, 8);
    } // k
    // Mode 1: luminance_mapping uniform (no x), 2 entries
    w.write_bool(true); // lm_uniform_sampling_flag = true
    w.write_u8(2, 7); // lm_count = 2
    w.write_u16(100, 16); // y[0]
    w.write_u16(200, 16); // y[1]
    // colour_correction non-uniform (x present), 1 entry
    w.write_bool(false); // cc_uniform_sampling_flag = false
    w.write_u8(1, 7); // cc_count = 1
    w.write_u16(300, 16); // x[0]
    w.write_u16(400, 16); // y[0]
    let (buf, len) = w.finish();
    buf[..len].to_vec()
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_mode1_alt_sampling_round_trip() {
    let payload = make_slhdr_mode1_alt_sampling_payload();
    let original = SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap();

    let body = original.body.as_ref().unwrap();
    match &body.payload {
        SlHdrPayload::Mode1(m) => {
            assert!(m.luminance_mapping.x.is_none());
            assert_eq!(m.luminance_mapping.count, 2);
            assert_eq!(m.luminance_mapping.y[0], 100);
            assert_eq!(m.luminance_mapping.y[1], 200);
            assert_eq!(m.colour_correction.count, 1);
            assert_eq!(m.colour_correction.x.unwrap()[0], 300);
            assert_eq!(m.colour_correction.y[0], 400);
        }
        other => panic!("expected Mode1, got {other:?}"),
    }

    slhdr_round_trips(&original);
}

/// Build a minimal SL-HDR mode-1 payload: 2 luminance-mapping entries
/// (non-uniform) and 1 colour-correction entry (uniform, so no x values).
#[cfg(any(feature = "alloc", feature = "std"))]
fn make_slhdr_mode1_payload() -> alloc::vec::Vec<u8> {
    let mut w = BitWriter::new();
    // Header
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0x00, 8);
    w.write_u8(0, 4); // sl_hdr_mode_value_minus1
    w.write_u8(1, 4); // sl_hdr_spec_major_version_idc
    w.write_u8(0, 7); // sl_hdr_spec_minor_version_idc
    w.write_bool(false); // sl_hdr_cancel_flag = false
    // Body flags
    w.write_bool(true); // sl_hdr_persistence_flag
    w.write_bool(false); // original_picture_info_present_flag
    w.write_bool(false); // target_picture_info_present_flag
    w.write_bool(false); // src_mdcv_info_present_flag
    w.write_bool(false); // sl_hdr_extension_present_flag
    w.write_u8(1, 3); // sl_hdr_payload_mode = 1
    // matrix_coefficient_values (4 × 16)
    for _ in 0..4 {
        w.write_u16(0, 16);
    }
    // chroma_to_luma_injection (2 × 16)
    for _ in 0..2 {
        w.write_u16(0, 16);
    }
    // k_coefficient_values (3 × 8)
    for _ in 0..3 {
        w.write_u8(0, 8);
    }
    // Mode 1: luminance_mapping — non-uniform, 2 entries
    w.write_bool(false); // lm_uniform_sampling_flag = false
    w.write_u8(2, 7); // lm_count = 2
    w.write_u16(100, 16); // x[0]
    w.write_u16(200, 16); // y[0]
    w.write_u16(300, 16); // x[1]
    w.write_u16(400, 16); // y[1]
    // Mode 1: colour_correction — uniform, 1 entry
    w.write_bool(true); // cc_uniform_sampling_flag = true
    w.write_u8(1, 7); // cc_count = 1
    w.write_u16(500, 16); // y[0] only (no x for uniform)
    let (buf, len) = w.finish();
    buf[..len].to_vec()
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_mode1_round_trip() {
    let payload = make_slhdr_mode1_payload();
    slhdr_round_trips(&SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap());
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_mode0_round_trip() {
    let payload = make_slhdr_mode0_payload();
    slhdr_round_trips(&SlHdrMetadata::decode(&payload, &mut |_| {}).unwrap());
}

// --- BitWriter overflow regression tests ---

/// Regression for fuzz crash: encode a maximally-populated SL-HDR mode-1 frame
/// with a maximum-length extension and verify that encoding does not panic
/// (requires MAX_DYNAMIC_HDR_PAYLOAD to be at least the 2107-byte worst-case).
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_max_size_encode_no_panic() {
    // Full mode-1 tables, both non-uniform (x + y per entry).
    let make_table = || {
        let mut values = [0; 127];
        values[..65].fill(0xFFFF);
        SlHdrTable127 {
            count: 65,
            x: Some(values),
            y: values,
        }
    };

    let body = SlHdrBody {
        extension_not_retained: false,
        sl_hdr_persistence_flag: true,
        repetition_period: 0,
        original_picture_info: Some(SlHdrPictureInfo {
            primaries: 0xFF,
            max_luminance: 0xFFFF,
            min_luminance: 0xFFFF,
        }),
        target_picture_info: Some(SlHdrPictureInfo {
            primaries: 0xFF,
            max_luminance: 0xFFFF,
            min_luminance: 0xFFFF,
        }),
        src_mdcv_info: Some(SlHdrMdcvInfo {
            primaries: [[0xFFFF; 2]; 3],
            ref_white_x: 0xFFFF,
            ref_white_y: 0xFFFF,
            max_mastering_luminance: 0xFFFF,
            min_mastering_luminance: 0xFFFF,
        }),
        extension: Some(SlHdrExtension {
            extension_6bits: 0x3F,
            data: alloc::vec![0xAB; 1023],
        }),
        matrix_coefficient_values: [0xFFFF; 4],
        chroma_to_luma_injection: [0xFFFF; 2],
        k_coefficient_values: [0xFF; 3],
        gamut_mapping: None,
        payload: SlHdrPayload::Mode1(SlHdrMode1 {
            luminance_mapping: make_table(),
            colour_correction: make_table(),
        }),
    };

    let meta = SlHdrMetadata {
        itu_t_t35_country_code: 0xB5,
        terminal_provider_code: 0x003A,
        terminal_provider_oriented_code_message_idc: 0x00,
        sl_hdr_mode_value_minus1: 0,
        sl_hdr_spec_major_version_idc: 0,
        sl_hdr_spec_minor_version_idc: 0,
        body: Some(body),
    };

    let options = crate::dynamic_hdr::SlHdrOptions {
        limits: crate::dynamic_hdr::ValueLimits::FieldWidths,
        ..Default::default()
    };
    meta.encode_with(options, &mut [0; MAX_METADATA_LEN])
        .unwrap();
}

// ---------------------------------------------------------------------------
// Serde round-trip tests
// ---------------------------------------------------------------------------

// The tests build their values with helpers that need a heap.
#[cfg(all(feature = "serde", any(feature = "alloc", feature = "std")))]
mod serde_tests {
    use super::*;

    // -- Data written by an earlier release ----------------------------------

    /// A removed field is refused: reading past it would drop what it said.
    #[test]
    fn a_field_the_type_no_longer_has_is_refused() {
        let meta = SlHdrMetadata {
            itu_t_t35_country_code: 0xB5,
            terminal_provider_code: 0x003A,
            terminal_provider_oriented_code_message_idc: 0x00,
            sl_hdr_mode_value_minus1: 0,
            sl_hdr_spec_major_version_idc: 1,
            sl_hdr_spec_minor_version_idc: 0,
            body: None,
        };
        let mut old = serde_json::to_value(&meta).unwrap();
        old["sl_hdr_cancel_flag"] = true.into();
        assert!(serde_json::from_value::<SlHdrMetadata>(old).is_err());
    }

    // -- SlHdrTable127 (manual impl) ----------------------------------------

    /// A positional format hands the fields over as a sequence.
    #[test]
    fn slhdr_table127_reads_from_a_sequence() {
        let table: SlHdrTable127 = serde_json::from_str("[1,[5],[6]]").unwrap();
        assert_eq!((table.count, table.x.unwrap()[0], table.y[0]), (1, 5, 6));
        let uniform: SlHdrTable127 = serde_json::from_str("[1,null,[6]]").unwrap();
        assert!(uniform.x.is_none());
        for short in ["[]", "[1]", "[1,null]"] {
            assert!(serde_json::from_str::<SlHdrTable127>(short).is_err());
        }
    }

    /// The error says what was expected, or how long the refused table was.
    #[test]
    fn slhdr_table127_says_why_it_does_not_read() {
        use alloc::{format, string::ToString};

        let error = |json: &str| {
            serde_json::from_str::<SlHdrTable127>(json)
                .unwrap_err()
                .to_string()
        };
        let table = error("5");
        assert!(table.contains("struct SlHdrTable127"), "{table}");
        let values = error("[1,null,5]");
        assert!(
            values.contains("a sequence of up to 127 u16 values"),
            "{values}"
        );
        let long = error(&format!("[1,null,{:?}]", [0u16; 128]));
        assert!(long.contains("invalid length 128"), "{long}");
    }

    #[test]
    fn slhdr_table127_that_would_lose_data_does_not_serialize() {
        let full = SlHdrTable127 {
            count: 127,
            ..Default::default()
        };
        assert!(serde_json::to_string(&full).is_ok());

        let mut too_many = SlHdrTable127 {
            count: 200,
            ..Default::default()
        };
        assert!(serde_json::to_string(&too_many).is_err());
        too_many.count = 1;
        too_many.y[1] = 9;
        assert!(serde_json::to_string(&too_many).is_err());
    }

    #[test]
    fn slhdr_table127_round_trip() {
        let mut table = SlHdrTable127 {
            count: 3,
            ..SlHdrTable127::default()
        };
        let mut x = [0u16; 127];
        x[..3].copy_from_slice(&[100, 200, 300]);
        table.x = Some(x);
        table.y[0] = 10;
        table.y[1] = 20;
        table.y[2] = 30;

        let json = serde_json::to_string(&table).unwrap();
        let back: SlHdrTable127 = serde_json::from_str(&json).unwrap();
        assert_eq!(back.count, 3);
        assert_eq!(back.x.unwrap()[..3], [100, 200, 300]);
        assert_eq!(back.y[..3], [10, 20, 30]);
    }

    #[test]
    fn slhdr_table127_zero_entries() {
        let table = SlHdrTable127::default();
        let json = serde_json::to_string(&table).unwrap();
        let back: SlHdrTable127 = serde_json::from_str(&json).unwrap();
        assert_eq!(back.count, 0);
    }

    #[test]
    fn slhdr_table127_missing_field_is_error() {
        let err = serde_json::from_str::<SlHdrTable127>(r#"{"count":1,"x":[10]}"#);
        assert!(err.is_err());
    }

    #[test]
    fn slhdr_table127_too_many_elements_is_error() {
        // 128 elements in x — one over the limit
        let xs: alloc::vec::Vec<u16> = (0u16..128).collect();
        let json = serde_json::json!({ "count": 0, "x": xs, "y": [] });
        let err = serde_json::from_value::<SlHdrTable127>(json);
        assert!(err.is_err());
    }

    #[test]
    fn slhdr_table127_wrong_outer_type_is_error() {
        // Triggers T127Visitor::expecting — outer value is not a struct.
        let err = serde_json::from_str::<SlHdrTable127>("42");
        assert!(err.is_err());
    }

    #[test]
    fn slhdr_table127_wrong_array_type_is_error() {
        // Triggers Seq127Visitor::expecting — x field is not a sequence.
        let err = serde_json::from_str::<SlHdrTable127>(r#"{"count":0,"x":42,"y":[]}"#);
        assert!(err.is_err());
    }

    // -- SlHdrMetadata round-trip -------------------------------------------

    #[test]
    #[cfg(any(feature = "alloc", feature = "std"))]
    fn slhdr_metadata_round_trip() {
        let (_, meta) = make_slhdr_full_body_payload();
        let json = serde_json::to_string(&meta).unwrap();
        let back: SlHdrMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(meta, back);
    }

    #[test]
    fn slhdr_cancelled_round_trip() {
        let meta = SlHdrMetadata {
            itu_t_t35_country_code: 0xB5,
            terminal_provider_code: 0x003A,
            terminal_provider_oriented_code_message_idc: 0x00,
            sl_hdr_mode_value_minus1: 0,
            sl_hdr_spec_major_version_idc: 1,
            sl_hdr_spec_minor_version_idc: 0,
            body: None,
        };
        let json = serde_json::to_string(&meta).unwrap();
        let back: SlHdrMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(meta, back);
    }

    // -- Hdr10PlusMetadata round-trip ---------------------------------------
}

// --- Values the bitstream cannot hold ---

/// Encodes `frame` and returns the field it was refused for.
#[cfg(any(feature = "alloc", feature = "std"))]
fn refused_field(result: Result<usize, crate::error::EncodeError>) -> &'static str {
    match result {
        Err(crate::error::EncodeError::FieldOutOfRange { field }) => field,
        other => panic!("expected FieldOutOfRange, got {other:?}"),
    }
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_out_of_range_values_yield_no_packets() {
    type Change = fn(&mut SlHdrMetadata);
    let cases: [(&str, Change); 4] = [
        ("sl_hdr_spec_minor_version_idc", |m| {
            m.sl_hdr_spec_minor_version_idc = 128
        }),
        ("sl_hdr_payload_mode", |m| {
            m.body.as_mut().unwrap().payload = SlHdrPayload::Unknown(0)
        }),
        ("sl_hdr_payload_mode", |m| {
            m.body.as_mut().unwrap().payload = SlHdrPayload::Unknown(8)
        }),
        ("extension.data", |m| {
            m.body.as_mut().unwrap().extension = Some(SlHdrExtension {
                extension_6bits: 0,
                data: alloc::vec![0; 4000],
            })
        }),
    ];
    for (field, change) in cases {
        let (_, mut meta) = make_slhdr_full_body_payload();
        change(&mut meta);
        assert_eq!(
            refused_field(meta.encode(&mut [0; MAX_METADATA_LEN])),
            field
        );
    }
}

#[test]
#[cfg(not(any(feature = "alloc", feature = "std")))]
fn data_not_retained_without_alloc_is_warned() {
    // A cancel-free SL-HDR body with the extension flag set and no extension bytes.
    let mut w = BitWriter::new();
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(0, 8); // message idc
    w.write_u8(0, 4); // mode_value_minus1
    w.write_u8(1, 4); // major version
    w.write_u8(0, 7); // minor version
    w.write_bool(false); // cancel
    w.write_bool(false); // persistence
    w.write_u8(0, 3); // no picture or mastering display info
    w.write_bool(true); // extension present
    w.write_u8(0, 3); // payload mode 0
    for _ in 0..6 {
        w.write_u16(0, 16); // matrix and chroma-to-luma values
    }
    for _ in 0..3 {
        w.write_u8(0, 8); // k values
    }
    for _ in 0..6 {
        w.write_u8(0, 8); // an empty mode-0 payload
    }
    w.write_u8(0, 6); // extension_6bits
    w.write_u16(0, 10); // extension length
    let (buf, len) = w.finish();
    let mut warned = false;
    let mut decoded = SlHdrMetadata::decode(&buf[..len], &mut |warning| {
        warned |= warning == DynamicHdrWarning::DataNotRetained { field: "extension" };
    })
    .unwrap();
    assert!(warned);
    // The value says the extension is gone, and is not written without it unasked.
    assert!(decoded.body.as_ref().unwrap().extension_not_retained);
    let refused = Err(EncodeError::FieldOutOfRange { field: "extension" });
    assert_eq!(decoded.encode(&mut [0; MAX_METADATA_LEN]), refused);
    decoded.body.as_mut().unwrap().extension_not_retained = false;
    assert!(decoded.encode(&mut [0; MAX_METADATA_LEN]).is_ok());
}

// --- One refused value for each check the encoders make ---

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn each_slhdr_check_refuses() {
    use crate::error::EncodeError::{
        DataBeyondCount as Beyond, FieldOutOfRange as Range, OutsideStandard as Outside,
    };
    fn body(m: &mut SlHdrMetadata) -> &mut SlHdrBody {
        m.body.as_mut().unwrap()
    }
    fn mode0(m: &mut SlHdrMetadata) -> &mut SlHdrMode0 {
        match &mut body(m).payload {
            SlHdrPayload::Mode0(mode0) => mode0,
            other => panic!("expected Mode0, got {other:?}"),
        }
    }
    /// Replaces the payload with a mode-1 one and returns its first table.
    fn table(m: &mut SlHdrMetadata) -> &mut SlHdrTable127 {
        body(m).payload = SlHdrPayload::Mode1(SlHdrMode1::default());
        match &mut body(m).payload {
            SlHdrPayload::Mode1(mode1) => &mut mode1.luminance_mapping,
            other => panic!("expected Mode1, got {other:?}"),
        }
    }
    type Change = fn(&mut SlHdrMetadata);
    let cases: [(crate::error::EncodeError, Change); 12] = [
        (
            Range {
                field: "sl_hdr_mode_value_minus1",
            },
            |m| m.sl_hdr_mode_value_minus1 = 16,
        ),
        (
            Range {
                field: "sl_hdr_spec_major_version_idc",
            },
            |m| m.sl_hdr_spec_major_version_idc = 16,
        ),
        (
            Range {
                field: "extension_6bits",
            },
            |m| {
                body(m).extension = Some(SlHdrExtension {
                    extension_6bits: 64,
                    data: alloc::vec![],
                })
            },
        ),
        (
            Outside {
                field: "tone_mapping_output_fine_tuning.count",
                value: Some(11),
                window: None,
            },
            |m| mode0(m).tone_mapping_output_fine_tuning.count = 11,
        ),
        (
            Outside {
                field: "saturation_gain.count",
                value: Some(7),
                window: None,
            },
            |m| mode0(m).saturation_gain.count = 7,
        ),
        (
            Beyond {
                field: "tone_mapping_output_fine_tuning.x",
            },
            |m| mode0(m).tone_mapping_output_fine_tuning.x[14] = 1,
        ),
        (
            Beyond {
                field: "tone_mapping_output_fine_tuning.y",
            },
            |m| mode0(m).tone_mapping_output_fine_tuning.y[14] = 1,
        ),
        (
            Beyond {
                field: "saturation_gain.x",
            },
            |m| mode0(m).saturation_gain.x[14] = 1,
        ),
        (
            Beyond {
                field: "saturation_gain.y",
            },
            |m| mode0(m).saturation_gain.y[14] = 1,
        ),
        (
            Outside {
                field: "luminance_mapping.count",
                value: Some(66),
                window: None,
            },
            |m| table(m).count = 66,
        ),
        (Beyond { field: "table.x" }, |m| {
            let mut x = [0; 127];
            x[0] = 1;
            table(m).x = Some(x);
        }),
        (Beyond { field: "table.y" }, |m| table(m).y[0] = 1),
    ];
    for (error, change) in cases {
        let (_, mut meta) = make_slhdr_full_body_payload();
        change(&mut meta);
        assert_eq!(meta.encode(&mut [0; MAX_METADATA_LEN]), Err(error));
    }
}

#[cfg(any(feature = "alloc", feature = "std"))]
#[test]
fn metadata_is_written_into_a_callers_buffer() {
    let meta = crate::dynamic_hdr::Hdr10PlusMetadata::default();
    let mut out = [0xAA; MAX_METADATA_LEN];
    let len = meta.encode(&mut out).unwrap();
    assert!(out[len..].iter().all(|&b| b == 0xAA));
    let mut short = [0xAA; 1];
    assert_eq!(
        meta.encode(&mut short),
        Err(EncodeError::BufferTooSmall { needed: len })
    );
    assert_eq!(short, [0xAA]);

    let (_, meta) = make_slhdr_full_body_payload();
    let len = meta.encode(&mut out).unwrap();
    let decoded = SlHdrMetadata::decode(&out[..len], &mut |_| {}).unwrap();
    assert_eq!(decoded, meta);
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_data_beyond_a_count_is_refused() {
    let (_, mut meta) = make_slhdr_full_body_payload();
    match &mut meta.body.as_mut().unwrap().payload {
        SlHdrPayload::Mode0(m) => m.saturation_gain.y[14] = 1,
        other => panic!("expected Mode0, got {other:?}"),
    }
    assert_eq!(
        meta.encode(&mut [0; MAX_METADATA_LEN]),
        Err(EncodeError::DataBeyondCount {
            field: "saturation_gain.y"
        })
    );
}

/// A count over the standard's limit is read with a warning; at the limit it is silent.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_counts_over_the_limits_are_warned() {
    // A mode-0 message up to its counts, followed by as many pairs as they declare.
    let mode0 = |tuning: u8, gain: u8| {
        let (bytes, mut meta) = make_slhdr_full_body_payload();
        let body = meta.body.as_mut().unwrap();
        body.payload = SlHdrPayload::Mode0(SlHdrMode0::default());
        let (empty, len) = meta.encode_buffer(Default::default()).unwrap();
        assert!(len < bytes.len());
        let mut out = empty[..len].to_vec();
        out[len - 1] = tuning << 4 | gain;
        out.resize(len + 2 * usize::from(tuning + gain), 0);
        out
    };
    let mode1 = |luminance: u8, colour: u8| {
        let (_, mut meta) = make_slhdr_full_body_payload();
        let body = meta.body.as_mut().unwrap();
        body.payload = SlHdrPayload::Mode1(SlHdrMode1::default());
        let (empty, len) = meta.encode_buffer(Default::default()).unwrap();
        // Two uniformly sampled tables: a flag and count, then that many values.
        let mut out = empty[..len - 2].to_vec();
        for count in [luminance, colour] {
            out.push(0x80 | count);
            out.resize(out.len() + 2 * usize::from(count), 0);
        }
        out
    };
    let warned = |bytes: &[u8]| {
        let mut fields = alloc::vec::Vec::new();
        SlHdrMetadata::decode(bytes, &mut |w| match w {
            DynamicHdrWarning::ValueOutOfRange { field, value } => fields.push((field, value)),
            other => panic!("{other:?}"),
        })
        .unwrap();
        fields
    };
    assert_eq!(warned(&mode0(10, 6)), []);
    // What is at the limits is written too.
    let at_limits = SlHdrMetadata::decode(&mode0(10, 6), &mut |_| {}).unwrap();
    at_limits.encode(&mut [0; MAX_METADATA_LEN]).unwrap();
    assert_eq!(
        warned(&mode0(11, 7)),
        [
            ("tone_mapping_output_fine_tuning.count", 11),
            ("saturation_gain.count", 7),
        ]
    );
    assert_eq!(warned(&mode1(65, 65)), []);
    assert_eq!(
        warned(&mode1(66, 67)),
        [
            ("luminance_mapping.count", 66),
            ("colour_correction.count", 67),
        ]
    );
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn a_header_that_is_not_slhdrs_is_warned() {
    for (at, field, found) in [
        (0, "itu_t_t35_country_code", 0xB4),
        (2, "terminal_provider_code", 0x3B),
        (3, "terminal_provider_oriented_code_message_idc", 1),
    ] {
        let mut bytes = make_slhdr_cancelled_payload();
        bytes[at] = found;
        let mut warnings = alloc::vec::Vec::new();
        SlHdrMetadata::decode(&bytes, &mut |w| warnings.push(w)).unwrap();
        let found = found.into();
        assert_eq!(
            warnings,
            [DynamicHdrWarning::UnexpectedHeader { field, found }]
        );
    }
}

/// Where an unknown payload ends cannot be told: nothing after it is read as anything.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn nothing_is_read_from_an_unknown_payload() {
    let (mut bytes, meta) = make_slhdr_full_body_payload();
    // The body's flags: the extension flag set, and payload mode 2.
    bytes[6] = bytes[6] & 0b1111_0000 | 0b1010;
    let decoded = SlHdrMetadata::decode(&bytes, &mut |_| {}).unwrap();
    let body = decoded.body.unwrap();
    assert_eq!(body.payload, SlHdrPayload::Unknown(2));
    assert_eq!(body.gamut_mapping, None);
    assert_eq!(body.extension, None);
    assert_eq!(
        body.k_coefficient_values,
        meta.body.unwrap().k_coefficient_values
    );
}

/// Each limit of the standard: at it, written; past it, warned, refused, and written only
/// when the options allow any value.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn slhdr_values_outside_the_standard_are_warned_and_refused() {
    use crate::dynamic_hdr::{SlHdrOptions, ValueLimits};
    type Change = fn(&mut SlHdrMetadata, u32);
    fn body(m: &mut SlHdrMetadata) -> &mut SlHdrBody {
        m.body.as_mut().unwrap()
    }
    /// The colour correction or luminance mapping table of a mode-1 message.
    fn table(m: &mut SlHdrMetadata, colour: bool) -> &mut SlHdrTable127 {
        let point = SlHdrTable127 {
            count: 2,
            x: Some([0; 127]),
            y: [0; 127],
        };
        if !matches!(body(m).payload, SlHdrPayload::Mode1(_)) {
            body(m).payload = SlHdrPayload::Mode1(SlHdrMode1 {
                luminance_mapping: point.clone(),
                colour_correction: point,
            });
        }
        let SlHdrPayload::Mode1(mode1) = &mut body(m).payload else {
            panic!("expected Mode1");
        };
        if colour {
            &mut mode1.colour_correction
        } else {
            &mut mode1.luminance_mapping
        }
    }
    // (field, the last value allowed, the first refused)
    let cases: [(&str, u32, u32, Change); 13] = [
        ("sl_hdr_mode_value_minus1", 2, 3, |m, v| {
            m.sl_hdr_mode_value_minus1 = v as u8
        }),
        ("original_picture_primaries", 12, 2, |m, v| {
            body(m).original_picture_info.as_mut().unwrap().primaries = v as u8
        }),
        ("target_picture_primaries", 9, 12, |m, v| {
            body(m).target_picture_info.as_mut().unwrap().primaries = v as u8
        }),
        ("src_mdcv_max_mastering_luminance", 125, 124, |m, v| {
            body(m)
                .src_mdcv_info
                .as_mut()
                .unwrap()
                .max_mastering_luminance = v as u16
        }),
        ("matrix_coefficient_value", 1023, 1024, |m, v| {
            body(m).matrix_coefficient_values[3] = v as u16
        }),
        ("chroma_to_luma_injection", 8191, 8192, |m, v| {
            body(m).chroma_to_luma_injection[1] = v as u16
        }),
        ("k_coefficient_value", 63, 64, |m, v| {
            body(m).k_coefficient_values[0] = v as u8
        }),
        ("k_coefficient_value", 127, 128, |m, v| {
            body(m).k_coefficient_values[1] = v as u8
        }),
        ("k_coefficient_value", 255, 255, |m, v| {
            body(m).k_coefficient_values[2] = v as u8
        }),
        ("luminance_mapping.x", 8192, 8193, |m, v| {
            table(m, false).x.as_mut().unwrap()[1] = v as u16
        }),
        ("luminance_mapping.y", 8191, 8192, |m, v| {
            table(m, false).y[1] = v as u16
        }),
        ("colour_correction.x", 2048, 2049, |m, v| {
            table(m, true).x.as_mut().unwrap()[1] = v as u16
        }),
        ("colour_correction.y", 2047, 2048, |m, v| {
            table(m, true).y[1] = v as u16
        }),
    ];
    let any = SlHdrOptions {
        limits: ValueLimits::FieldWidths,
        ..Default::default()
    };
    let mut out = [0; MAX_METADATA_LEN];
    for (field, allowed, outside, change) in cases {
        let (_, mut meta) = make_slhdr_full_body_payload();
        body(&mut meta)
            .src_mdcv_info
            .as_mut()
            .unwrap()
            .max_mastering_luminance = 1000;
        change(&mut meta, allowed);
        assert!(meta.encode(&mut out).is_ok(), "{field} {allowed}");
        // k2 has its whole byte.
        if outside == allowed {
            continue;
        }
        change(&mut meta, outside);
        assert_eq!(
            meta.encode(&mut out),
            Err(EncodeError::OutsideStandard {
                field,
                value: Some(outside),
                window: None
            }),
            "{field} {outside}"
        );
        let len = meta.encode_with(any, &mut out).unwrap();
        let mut warnings = alloc::vec::Vec::new();
        let decoded = SlHdrMetadata::decode(&out[..len], &mut |w| warnings.push(w)).unwrap();
        assert_eq!(decoded, meta, "{field}");
        assert!(
            warnings.contains(&DynamicHdrWarning::ValueOutOfRange {
                field,
                value: outside
            }),
            "{field} {warnings:?}"
        );
    }
}

/// A foreign header is why the rest cannot be parsed, so it is warned about first.
#[test]
fn a_foreign_header_is_warned_about_when_the_rest_does_not_parse() {
    use crate::warn::DynamicHdrWarning;
    // The start of an SL-HDR message to the HDR10+ decoder, and the reverse.
    let mut seen = 0;
    let mut count = |w| {
        assert!(matches!(w, DynamicHdrWarning::UnexpectedHeader { .. }));
        seen += 1;
    };
    let slhdr = [0xB5, 0x00, 0x3A, 0x00, 0x00, 0x00, 0x00];
    assert!(Hdr10PlusMetadata::decode(&slhdr, &mut count).is_err());
    let hdr10plus = [0xB5, 0x00, 0x3C, 0x00];
    assert!(SlHdrMetadata::decode(&hdr10plus, &mut count).is_err());
    assert!(seen >= 2, "{seen}");
}

/// Each rule of a single implementation: off, the message is as the standard has it; on,
/// it is warned and refused, or for the looser one, the reverse.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn each_slhdr_implementation_rule_is_a_setting() {
    use crate::dynamic_hdr::{SlHdrOptions, SlHdrRules, ValueLimits};
    type Change = fn(&mut SlHdrMetadata);
    type Rule = fn(&mut SlHdrRules);
    fn body(m: &mut SlHdrMetadata) -> &mut SlHdrBody {
        m.body.as_mut().unwrap()
    }
    /// A message that passes every stricter rule.
    fn strictest() -> SlHdrMetadata {
        let (_, mut meta) = make_slhdr_full_body_payload();
        body(&mut meta)
            .src_mdcv_info
            .as_mut()
            .unwrap()
            .max_mastering_luminance = 1000;
        let target = body(&mut meta).target_picture_info.as_mut().unwrap();
        (target.max_luminance, target.min_luminance) = (100, 0);
        meta
    }
    let any = SlHdrOptions {
        limits: ValueLimits::FieldWidths,
        ..Default::default()
    };
    let mut out = [0; MAX_METADATA_LEN];
    let heard = |meta: &SlHdrMetadata, options, field| {
        let mut out = [0; MAX_METADATA_LEN];
        let len = meta.encode_with(any, &mut out).unwrap();
        let mut heard = false;
        SlHdrMetadata::decode_with(&out[..len], options, &mut |w| heard |= w.field() == field)
            .unwrap();
        heard
    };
    let cases: [(&str, Change, Rule); 7] = [
        (
            "sl_hdr_mode_value_minus1",
            |m| m.sl_hdr_mode_value_minus1 = 2,
            |r| r.mode_value_of_0_or_1 = true,
        ),
        (
            "target_picture_info",
            |m| body(m).target_picture_info = None,
            |r| r.picture_and_display_info_required = true,
        ),
        (
            "src_mdcv_info",
            |m| body(m).src_mdcv_info = None,
            |r| r.picture_and_display_info_required = true,
        ),
        (
            "target_picture_max_luminance",
            |m| body(m).target_picture_info.as_mut().unwrap().max_luminance = 101,
            |r| r.target_of_100_and_0 = true,
        ),
        (
            "target_picture_min_luminance",
            |m| body(m).target_picture_info.as_mut().unwrap().min_luminance = 1,
            |r| r.target_of_100_and_0 = true,
        ),
        (
            "luminance_mapping.count",
            |m| {
                body(m).payload = SlHdrPayload::Mode1(SlHdrMode1 {
                    colour_correction: SlHdrTable127 {
                        count: 65,
                        ..Default::default()
                    },
                    ..Default::default()
                })
            },
            |r| r.curves_of_65_points = true,
        ),
        (
            "colour_correction.count",
            |m| {
                body(m).payload = SlHdrPayload::Mode1(SlHdrMode1 {
                    luminance_mapping: SlHdrTable127 {
                        count: 65,
                        ..Default::default()
                    },
                    ..Default::default()
                })
            },
            |r| r.curves_of_65_points = true,
        ),
    ];
    for (field, change, rule) in cases {
        let mut meta = strictest();
        change(&mut meta);
        let mut options = SlHdrOptions::default();
        assert!(meta.encode_with(options, &mut out).is_ok(), "{field}");
        assert!(!heard(&meta, options, field), "{field}");
        rule(&mut options.rules);
        assert!(matches!(
            meta.encode_with(options, &mut out),
            Err(EncodeError::OutsideStandard { field: f, .. }) if f == field
        ));
        assert!(heard(&meta, options, field), "{field}");
        assert!(
            strictest().encode_with(options, &mut out).is_ok(),
            "{field}"
        );
    }

    // The message idc: 1 is refused unless the rule allows it, and 2 even then.
    let mut meta = strictest();
    meta.terminal_provider_oriented_code_message_idc = 1;
    // That layout has no persistence flag.
    meta.body.as_mut().unwrap().sl_hdr_persistence_flag = false;
    let mut options = SlHdrOptions::default();
    let field = "terminal_provider_oriented_code_message_idc";
    let refused = |value| {
        Err(EncodeError::OutsideStandard {
            field,
            value: Some(value),
            window: None,
        })
    };
    assert_eq!(meta.encode_with(options, &mut out), refused(1));
    assert!(heard(&meta, options, field));
    options.rules.message_idc_1 = true;
    assert!(meta.encode_with(options, &mut out).is_ok());
    assert!(!heard(&meta, options, field));
    meta.terminal_provider_oriented_code_message_idc = 2;
    assert_eq!(meta.encode_with(options, &mut out), refused(2));
}

/// Set in any build, on a value from a build that dropped the extension.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn a_value_marked_as_without_its_extension_is_refused() {
    let (_, mut meta) = make_slhdr_full_body_payload();
    let body = meta.body.as_mut().unwrap();
    body.src_mdcv_info.as_mut().unwrap().max_mastering_luminance = 1000;
    body.extension_not_retained = true;
    let refused = Err(EncodeError::FieldOutOfRange { field: "extension" });
    assert_eq!(meta.encode(&mut [0; MAX_METADATA_LEN]), refused);
}

/// Message idc 1 as Amlogic reads it, packed by hand: 17 bits of repetition period where
/// the other layout has its persistence flag.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn message_idc_1_has_a_repetition_period() {
    let mut w = BitWriter::new();
    w.write_u8(0xB5, 8);
    w.write_u16(0x003A, 16);
    w.write_u8(1, 8);
    w.write_u8(0, 4); // mode
    w.write_u8(1, 4); // major version
    w.write_u8(0, 7); // minor version
    w.write_bool(false); // cancel
    w.write_u32(0x1_0002, 17); // repetition period
    w.write_bool(true); // original picture info, which follows its flag
    w.write_u8(9, 8);
    w.write_u16(4000, 16);
    w.write_u16(5, 16);
    w.write_bool(true); // target picture info
    w.write_bool(false); // mastering display info
    w.write_bool(false); // extension
    w.write_u8(0, 3); // payload mode
    w.write_u8(9, 8); // BT.2020, so no gamut mapping block
    w.write_u16(100, 16);
    w.write_u16(0, 16);
    for value in [700u16, 2, 3, 4, 5, 6] {
        w.write_u16(value, 16);
    }
    for _ in 0..3 {
        w.write_u8(0, 8); // k coefficients
    }
    // A mode-0 payload of zeros: five curve bytes and two empty tables.
    for _ in 0..5 {
        w.write_u8(0, 8);
    }
    w.write_u8(0, 4);
    w.write_u8(0, 4);
    let (bytes, len) = w.finish();

    // The layout does not hang on the rule.
    let plain =
        SlHdrMetadata::decode_with(&bytes[..len], SlHdrOptions::default(), &mut |_| {}).unwrap();
    assert_eq!(plain.body.unwrap().repetition_period, 0x1_0002);

    let mut options = SlHdrOptions::default();
    options.rules.message_idc_1 = true;
    let mut warnings = 0;
    let meta = SlHdrMetadata::decode_with(&bytes[..len], options, &mut |_| warnings += 1).unwrap();
    assert_eq!(warnings, 0);
    let body = meta.body.as_ref().unwrap();
    assert_eq!(body.repetition_period, 0x1_0002);
    assert!(!body.sl_hdr_persistence_flag);
    assert_eq!(
        body.original_picture_info.as_ref().unwrap().max_luminance,
        4000
    );
    assert_eq!(
        body.target_picture_info.as_ref().unwrap().max_luminance,
        100
    );
    assert_eq!(body.matrix_coefficient_values, [700, 2, 3, 4]);

    let mut out = [0; MAX_METADATA_LEN];
    let written = meta.encode_with(options, &mut out).unwrap();
    assert_eq!(out[..written], bytes[..len]);

    // Each layout refuses what only the other can hold.
    let refused = |meta: &SlHdrMetadata, field| {
        let mut out = [0; MAX_METADATA_LEN];
        assert_eq!(
            meta.encode_with(options, &mut out),
            Err(EncodeError::FieldOutOfRange { field })
        );
    };
    let mut wide = meta.clone();
    wide.body.as_mut().unwrap().repetition_period = 1 << 17;
    refused(&wide, "sl_hdr_repetition_period");
    let mut persistent = meta.clone();
    persistent.body.as_mut().unwrap().sl_hdr_persistence_flag = true;
    refused(&persistent, "sl_hdr_persistence_flag");
    let mut other = meta.clone();
    other.terminal_provider_oriented_code_message_idc = 0;
    refused(&other, "sl_hdr_repetition_period");
}

/// With message idc 0 the original picture info comes after the payload mode, and straight
/// after its flag when the option says so.
#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn the_original_picture_info_can_follow_its_flag() {
    let mut meta = SlHdrMetadata {
        body: Some(SlHdrBody::default()),
        ..Default::default()
    };
    meta.body.as_mut().unwrap().original_picture_info = Some(SlHdrPictureInfo {
        primaries: 9,
        max_luminance: 4000,
        min_luminance: 5,
    });
    let following = SlHdrOptions {
        original_picture_info_follows_its_flag: true,
        ..Default::default()
    };
    for (options, at_the_flag) in [(SlHdrOptions::default(), false), (following, true)] {
        let mut out = [0; MAX_METADATA_LEN];
        let len = meta.encode_with(options, &mut out).unwrap();
        // The header is 6 bytes and 7 bits of the seventh, then cancel and persistence.
        let mut r = BitReader::new(&out[..len]);
        for bits in [8, 16, 8, 4, 4, 7, 1, 1] {
            r.read_u32(bits).unwrap();
        }
        assert!(r.read_bool().unwrap());
        assert_eq!(r.read_u8(8).unwrap() == 9, at_the_flag);
        let decoded = SlHdrMetadata::decode_with(&out[..len], options, &mut |_| {}).unwrap();
        assert_eq!(decoded, meta);
    }
}
