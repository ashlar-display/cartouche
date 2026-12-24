# Dynamic HDR InfoFrame

Dynamic HDR (CEA-861 type code `0x20`) carries per-frame or per-scene tone-mapping
metadata. Unlike every other InfoFrame type, the payload is variable-length and spread
across a sequence of consecutive packets. Two format identifiers are currently decoded
into typed structs: HDR10+ (`0x04`) and SL-HDR (`0x02`,
ETSI TS 103 433-1 Table A.1). Unrecognised format identifiers are preserved as
`Unknown`.

## Multi-packet assembly

Each 31-byte packet carries at most 23 bytes of metadata. The top-level `decode`
function returns a `DynamicHdrFragment` for every Dynamic HDR packet it sees; the
caller is responsible for collecting the sequence.

The fragment header provides the fields needed to drive assembly:

| `DynamicHdrFragment` field | Description                                                                      |
|----------------------------|----------------------------------------------------------------------------------|
| `seq_num`                  | Zero-based packet index within the sequence                                      |
| `total_bytes`              | Total metadata byte count declared in the packet header (same across all packets) |
| `format_id`                | Metadata format identifier (same across all packets)                             |
| `chunk`                    | Up to 23 metadata bytes carried by this packet                                   |
| `chunk_len`                | Number of valid bytes in `chunk` (≤ 23)                                          |

The sequence is complete when the sum of `chunk_len` values across all received
fragments reaches `total_bytes`. Once complete, pass the raw `[u8; 31]` packets to
`DynamicHdrInfoFrame::decode_sequence`.

## Decoding

Collect the packets in order, starting again at each `seq_num` 0, so that a lost packet
drops its sequence and the next one is not mixed into it. Take `total_bytes` from a packet
whose checksum verifies, as `decode_sequence` does.

```rust
use cartouche::decode;
use cartouche::dynamic_hdr::DynamicHdrInfoFrame;
use cartouche::frame::InfoFramePacket;
use cartouche::warn::{DynamicHdrWarning, Warning};

#[derive(Default)]
struct Collector {
    packets: Vec<[u8; 31]>,
    total_bytes: Option<u16>,
    chunk_sum: usize,
}

impl Collector {
    /// Takes one wire packet and returns the sequence it completes, if it completes one.
    fn push(&mut self, wire_packet: [u8; 31]) -> Option<Vec<[u8; 31]>> {
        let decoded = decode(&wire_packet).ok()?;
        let InfoFramePacket::DynamicHdrFragment(frag) = &decoded.value else {
            return None;
        };
        if frag.seq_num == 0 {
            *self = Self::default();
        } else if usize::from(frag.seq_num) != self.packets.len() {
            // A packet is missing: wait for the next sequence.
            *self = Self::default();
            return None;
        }
        let garbled = decoded.iter_warnings().any(|w| {
            matches!(w, Warning::DynamicHdr(DynamicHdrWarning::ChecksumMismatch { .. }))
        });
        if !garbled {
            self.total_bytes.get_or_insert(frag.total_bytes);
        }
        self.chunk_sum += usize::from(frag.chunk_len);
        self.packets.push(wire_packet);
        let complete = self.chunk_sum >= usize::from(self.total_bytes?);
        complete.then(|| core::mem::take(self).packets)
    }
}

/// Feed each received packet to this; it returns a frame when one is complete.
fn receive(collector: &mut Collector, wire_packet: [u8; 31]) -> Option<DynamicHdrInfoFrame> {
    let packets = collector.push(wire_packet)?;
    Some(DynamicHdrInfoFrame::decode_sequence(&packets).ok()?.value)
}
```

### Errors

`decode_sequence` returns no frame for:

| Error | Cause |
|-------|-------|
| `EmptySequence` | No packets. |
| `Truncated { claimed }` | A packet's length byte is over 27. |
| `PayloadTooLong` | The chunks add up to more than 2200 bytes. |
| `IncompleteSequence { expected, received }` | The chunks add up to less than `total_bytes`: a packet is missing or short, or the header `total_bytes` was read from is wrong. |
| `MalformedPayload` | The HDR10+ or SL-HDR payload is too short or inconsistent to parse. |

An error carries none of the warnings gathered before it. Decoding the packets one by one
shows which checksums fail; compare their `seq_num`, `total_bytes` and `format_id` to find a
missing or inconsistent one.

### Length that does not match

`decode_sequence` refuses a sequence whose chunks add up to less than `total_bytes`, and
keeps every byte of one that carries more. Both are choices, with no receiver
implementation surveyed, so `decode_sequence_with` takes `SequenceOptions` to change them:

| Field    | Default  | Other |
|----------|----------|-------|
| `short`  | `Refuse` | `Accept`: decode the packets up to the first one out of place, with `BytesShortOfTotal`. |
| `excess` | `Keep`   | `Discard`: drop bytes beyond `total_bytes`, with `BytesBeyondTotal`. |

## Encoding

```rust,ignore
use cartouche::dynamic_hdr::DynamicHdrInfoFrame;
use cartouche::encode::IntoPackets;

let frame = DynamicHdrInfoFrame::Hdr10Plus(meta);
let encoded = frame.into_packets()?;
for packet in encoded.value {
    transmit(&packet); // each packet is [u8; 31]
}
```

## `DynamicHdrInfoFrame` variants

| Variant              | Format ID | Standard                |
|----------------------|-----------|-------------------------|
| `Hdr10Plus(meta)`    | `0x04`    | —                       |
| `SlHdr(meta)`        | `0x02`    | ETSI TS 103 433-1 §A.1  |
| `Unknown { .. }`     | any other | —                       |

`Unknown` retains the raw payload bytes in `alloc`/`std` builds, making it
re-encodable. In bare `no_std` builds the payload is not retained and
`into_packets` returns `EncodeError::PayloadNotRetained`: a decoded `Unknown` frame cannot be
encoded there.

## Stack size

`DynamicHdrInfoFrame` is stored inline (no boxing). The `Hdr10Plus` variant is
approximately 1,700 bytes and `SlHdr` approximately 1,100 bytes. Callers who need a
pointer-sized handle can box the whole value at the call site; callers on
stack-constrained targets can store it in a `static`.

## `Hdr10PlusMetadata`

Top-level fields:

| Field                                                    | Bits | Notes                                              |
|----------------------------------------------------------|------|----------------------------------------------------|
| `application_identifier`                                 | 8    |                                                    |
| `application_mode`                                       | 8    | `ApplicationMode`: 0 = `SceneBased`; 1 = `FrameBased`, which carries the 1-bit `scene_frame_switching_flag`; others warn and decode as `Other` |
| `targeted_system_display_maximum_luminance`              | 27   | cd/m²                                              |
| `targeted_system_display_actual_peak_luminance`          | —    | `Some` when its flag bit is set; see `ActualPeakLuminance` |
| `windows`                                                | —    | 1–3 windows; see `Hdr10PlusWindows`                |
| `mastering_display_actual_peak_luminance`                | —    | `Some` when its flag bit is set; see `ActualPeakLuminance` |
| `color_saturation_weight`                                | 6    | `Some` when the `color_saturation_mapping_flag` bit is set |

### `Hdr10PlusWindows`

`windows.count` (1–3) is the number of valid entries in `windows.windows`. Only
`windows.windows[..count as usize]` is populated.

Each `Hdr10PlusWindow`:

| Field                              | Bits | Notes                                            |
|------------------------------------|------|--------------------------------------------------|
| `upper_left_corner_x`              | 16   |                                                  |
| `upper_left_corner_y`              | 16   |                                                  |
| `lower_right_corner_x`             | 16   |                                                  |
| `lower_right_corner_y`             | 16   |                                                  |
| `center_of_ellipse_x`              | 16   |                                                  |
| `center_of_ellipse_y`              | 16   |                                                  |
| `rotation_angle`                   | 8    |                                                  |
| `semimajor_axis_internal_ellipse`  | 16   |                                                  |
| `semimajor_axis_external_ellipse`  | 16   |                                                  |
| `semiminor_axis_external_ellipse`  | 16   |                                                  |
| `overlap_process_option`           | 1    |                                                  |
| `maxscl`                           | 3×17 | Maximum scene-referred linear values (R, G, B)   |
| `average_maxrgb`                   | 17   |                                                  |
| `distribution_maxrgb`              | —    | See `DistributionMaxrgb`                         |
| `fraction_bright_pixels`           | 10   |                                                  |
| `tone_mapping`                     | —    | `Some` when the `tone_mapping_flag` bit is set; see `ToneMapping` |

### `ToneMapping`

| Field                  | Notes               |
|------------------------|---------------------|
| `knee_point`           | See `KneePoint`     |
| `bezier_curve_anchors` | See `BezierAnchors` |

### `DistributionMaxrgb`

`count` (up to 15) entries; only `percentages[..count]` and `percentiles[..count]`
are valid.

| Field         | Bits per entry |
|---------------|---------------|
| `percentages` | 7             |
| `percentiles` | 17            |

### `KneePoint`

| Field | Bits |
|-------|------|
| `x`   | 12   |
| `y`   | 12   |

### `BezierAnchors`

`count` (up to 9) entries; only `anchors[..count]` is valid. Each anchor is 10 bits.

### `ActualPeakLuminance`

`num_rows` and `num_cols` (up to 25 each); only `entries[..num_rows][..num_cols]` is
valid. Each entry is 4 bits, representing 0–1 in steps of 1/15.

## `SlHdrMetadata`

Top-level fields:

| Field                                         | Bits | Notes                                        |
|-----------------------------------------------|------|----------------------------------------------|
| `itu_t_t35_country_code`                      | 8    |                                              |
| `terminal_provider_code`                      | 16   |                                              |
| `terminal_provider_oriented_code_message_idc` | 8    |                                              |
| `sl_hdr_mode_value_minus1`                    | 4    | Stored as mode − 1                           |
| `sl_hdr_spec_major_version_idc`               | 4    |                                              |
| `sl_hdr_spec_minor_version_idc`               | 7    |                                              |
| `body`                                        | —    | `None` when the `sl_hdr_cancel_flag` bit is set (all parameters cancelled); see `SlHdrBody` |

### `SlHdrBody`

| Field                        | Bits | Notes                                                     |
|------------------------------|------|-----------------------------------------------------------|
| `sl_hdr_persistence_flag`    | 1    |                                                           |
| `original_picture_info`      | —    | `None` when not present; see `SlHdrPictureInfo`           |
| `target_picture_info`        | —    | `None` when not present; see `SlHdrPictureInfo`           |
| `src_mdcv_info`              | —    | `None` when not present; see `SlHdrMdcvInfo`              |
| `matrix_coefficient_values`  | 4×16 |                                                           |
| `chroma_to_luma_injection`   | 2×16 |                                                           |
| `k_coefficient_values`       | 3×8  |                                                           |
| `payload`                    | —    | See `SlHdrPayload`                                        |
| `extension`                  | —    | `alloc`/`std` builds only; see note below                 |

`extension` is `None` in bare `no_std` builds — the extension bytes are not retained,
so encoding a decoded extension-carrying stream is lossy in that configuration.

### `SlHdrPictureInfo`

| Field           | Bits |
|-----------------|------|
| `primaries`     | 8    |
| `max_luminance` | 16   |
| `min_luminance` | 16   |

### `SlHdrMdcvInfo`

| Field                   | Bits  | Notes                              |
|-------------------------|-------|------------------------------------|
| `primaries`             | 3×2×16 | Chromaticity x/y for 3 primaries  |
| `ref_white_x`           | 16    |                                    |
| `ref_white_y`           | 16    |                                    |
| `max_mastering_luminance` | 16  |                                    |
| `min_mastering_luminance` | 16  |                                    |

### `SlHdrPayload`

| Variant         | `sl_hdr_payload_mode` | Description                              |
|-----------------|-----------------------|------------------------------------------|
| `Mode0(..)`     | 0                     | Tone-mapping tables; see `SlHdrMode0`    |
| `Mode1(..)`     | 1                     | Luminance/colour mapping; see `SlHdrMode1` |
| `Unknown(u8)`   | any other             | Raw mode byte preserved; encode is lossy |

### `SlHdrMode0`

| Field                                          | Bits | Notes                            |
|------------------------------------------------|------|----------------------------------|
| `tone_mapping_input_signal_black_level_offset` | 8    |                                  |
| `tone_mapping_input_signal_white_level_offset` | 8    |                                  |
| `shadow_gain_control`                          | 8    |                                  |
| `highlight_gain_control`                       | 8    |                                  |
| `mid_tone_width_adjustment_factor`             | 8    |                                  |
| `tone_mapping_output_fine_tuning`              | —    | Up to 15 (x, y) byte pairs; see `SlHdrTable15` |
| `saturation_gain`                              | —    | Up to 15 (x, y) byte pairs; see `SlHdrTable15` |

### `SlHdrMode1`

| Field                       | Bits | Notes                                                         |
|-----------------------------|------|---------------------------------------------------------------|
| `luminance_mapping`         | —    | Up to 127 (x, y) u16 pairs; see `SlHdrTable127`              |
| `colour_correction`         | —    | Up to 127 (x, y) u16 pairs; see `SlHdrTable127`              |

### `SlHdrTable15` / `SlHdrTable127`

Both tables use a `count` field (4 bits for `SlHdrTable15`, 7 bits for `SlHdrTable127`)
and parallel `x` / `y` arrays; only `[..count]` is valid. `SlHdrTable15` entries are
`u8`; `SlHdrTable127` entries are `u16`.

`SlHdrTable127::x` is `None` when the table is sampled uniformly: its
`lm_uniform_sampling_flag` or `cc_uniform_sampling_flag` bit is set and no X values are sent.

## Warnings

Warnings from fragment decoding and sequence assembly are returned on the
`Decoded<DynamicHdrInfoFrame, DynamicHdrWarning>` wrapper. Up to 4 format-level warnings
(from HDR10+ or SL-HDR payload parsing) are forwarded; further warnings are silently
dropped.

The sequence's `format_id` and `total_bytes` are those of the first packet whose checksum
verifies, or of the first packet if none does.

| Variant                        | Meaning                                                                                  |
|--------------------------------|------------------------------------------------------------------------------------------|
| `ChecksumMismatch { expected, found }` | A packet's checksum byte does not make the 31-byte sum equal zero. Decoding continues. |
| `ReservedFieldNonZero { byte, bit }` | A reserved bit in the payload was set. Decoding continues.                         |
| `UnknownEnumValue { field, raw }` | A field carried a value outside the defined set. Decoding continues with the raw value. |
| `BytesBeyondTotal { expected, received }` | The chunks add up to more than `total_bytes`; by default all are given to the format's decoder, and only `Unknown` (with `alloc`) keeps the extra bytes. |
| `BytesShortOfTotal { expected, received }` | The chunks add up to less than `total_bytes`, and the options accepted it. |
| `DataNotRetained { field }` | Without `alloc`, an SL-HDR extension or an unknown format's payload was not kept. |
| `OutOfOrderPacket { index, found }` | A packet's `seq_num` did not match its position in the sequence slice.             |
| `InconsistentTotalBytes { packet, expected, found }` | A packet's `total_bytes` header field differs from the sequence's. |
| `InconsistentFormatId { packet, expected, found }` | A packet's `format_id` header field differs from the sequence's.   |

A value that cannot be written is not a warning: `into_packets` returns `EncodeError` and no
packets. `FieldOutOfRange { field }` means a value wider than its bit field, a count that
exceeds its table, a mode that names a variant with its own representation, or an unknown
format's payload longer than the 2200 bytes a sequence decodes into. `DataBeyondCount { field }` means a table
holds a non-default entry past its count, which would not be written.

## Fragment wire layout

Each 31-byte Dynamic HDR packet has the following structure:

```text
Byte  0:     type_code = 0x20
Byte  1:     version   = 0x01
Byte  2:     length    = 4 + chunk_len  (chunk_len ≤ 23; length > 27 is a DecodeError)
Byte  3:     checksum  (sum of all 31 bytes must be 0x00 mod 256)
Byte  4:     seq_num   (PB0 — zero-based packet index)
Bytes 5–6:   total_bytes little-endian (PB1–2)
Byte  7:     format_id (PB3)
Bytes 8–30:  metadata chunk (PB4–26; bytes 8..8+chunk_len carry data; remainder zero)
```
