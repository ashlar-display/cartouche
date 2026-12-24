# HDR10+ and SL-HDR dynamic metadata

`cartouche::dynamic_hdr` reads and writes dynamic tone-mapping metadata as bytes:
`Hdr10PlusMetadata` and `SlHdrMetadata` (ETSI TS 103 433-1). Carrying the bytes to a sink is
the job of a packet, which this module does not build.

```rust
use cartouche::dynamic_hdr::{Hdr10PlusMetadata, MAX_METADATA_LEN};

/// Reads metadata bytes and writes them again, or `None` if they do not decode.
fn rewrite(bytes: &[u8], out: &mut [u8; MAX_METADATA_LEN]) -> Option<usize> {
    let metadata = Hdr10PlusMetadata::decode(bytes, &mut |_warning| {}).ok()?;
    metadata.encode(out).ok()
}
```

`decode` calls its second argument for each warning, and returns
`DecodeError::MalformedPayload` for bytes too short or inconsistent to parse. `encode`
writes to the start of the buffer given and returns the length; `MAX_METADATA_LEN` bytes
always suffice. It returns `EncodeError::FieldOutOfRange` or `DataBeyondCount` for a value
that cannot be written, and `BufferTooSmall` for a buffer that cannot hold it.

## Stack size

`Hdr10PlusMetadata` is approximately 1,700 bytes and `SlHdrMetadata` approximately 1,100,
stored inline.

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

| Warning | When |
|---------|------|
| `ReservedFieldNonZero { byte, bit }` | A reserved bit in the metadata was set. Decoding continues. |
| `UnknownEnumValue { field, raw }` | A field carried a value outside the defined set. Decoding continues with the raw value. |
| `DataNotRetained { field }` | Without `alloc`, an SL-HDR extension was not kept. |
