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
`DecodeError::MalformedPayload` for bytes that cannot be parsed, with the `PayloadFault`. `encode`
writes to the start of the buffer given and returns the length; `MAX_METADATA_LEN` bytes
always suffice. It returns `EncodeError::FieldOutOfRange` or `DataBeyondCount` for a value
that cannot be written, `OutsideStandard` for one that the standard or a rule of the options
does not allow, and `BufferTooSmall` for a buffer that cannot hold it.

## Stack size

`Hdr10PlusMetadata` is approximately 1,700 bytes and `SlHdrMetadata` approximately 1,100,
stored inline.

## `Hdr10PlusMetadata`

The fields in the order they are sent, most significant bit first. A field marked "per
window" is sent once for each window before the next field starts.

| Field | Bits | Notes |
|-------|------|-------|
| `itu_t_t35_country_code` | 8 | `0xB5` |
| `terminal_provider_code` | 16 | `0x003C` |
| `terminal_provider_oriented_code` | 16 | `0x0001` |
| `application_identifier` | 8 | 4 |
| `application_version` | 8 | 0 or 1 |
| `windows.count` | 2 | The number of windows, 1 to 3 |
| `windows.windows[n].geometry` | 153 | Per window after the first; see `WindowGeometry` |
| `targeted_system_display_maximum_luminance` | 27 | cd/m² |
| `targeted_system_display_actual_peak_luminance` | 1 + | A flag, then the table if set |
| `maxscl`, `average_maxrgb`, `distribution_maxrgb`, `fraction_bright_pixels` | 3×17, 17, 4 + 24 each, 10 | Per window |
| `mastering_display_actual_peak_luminance` | 1 + | A flag, then the table if set |
| `tone_mapping` | 1 + | Per window: a flag, then the knee point and anchors if set |
| `color_saturation_weight` | 1 + | Per window, after its `tone_mapping`: a flag, then 6 bits if set |

### Value limits

`decode` warns about the following, and `encode` refuses it. The limits are those of SMPTE
ST 2094-40 and the format's header, except the targeted maximum luminance, which is
`hdr10plus_tool`'s:

- a header that is not HDR10+'s, or a version other than 0 or 1;
- targeted maximum luminance over 10000; `maxscl`, average or percentile values over 100000;
  percentages over 100 or not ascending; fraction of bright pixels over 1000;
- a rotation angle over 180, a semi-axis of 0, or an external semi-major axis below the
  internal one;
- in version 1: other than nine percentiles, more than nine anchors, a second window, a peak
  luminance table or a saturation weight.

Not checked: that a Bezier curve is monotonic (section 8.7.4), the values of the second and
third percentiles (section 8.5.4) and whether a window lies within the picture.

Single implementations are looser or stricter than this. Each difference is a field of
`options.rules`, off by default; `decode_with` warns by it and `encode_with` refuses by it:

| Rule | Effect | Whose |
|------|--------|-------|
| `ten_percentiles_in_version_1` | allows ten percentiles, which some content has | `hdr10plus_tool` |
| `only_version_1` | refuses version 0 | `hdr10plus_tool` |
| `only_recommended_percentages` | the recommended percentages only | `hdr10plus_tool`, GStreamer |
| `version_1_counts_in_every_version` | nine percentiles and at most nine anchors in version 0 too | GStreamer |
| `zero_bright_fraction_in_version_1` | fraction of bright pixels 0 | GStreamer |
| `tables_of_at_least_two` | no table of one row or column | FFmpeg |
| `zero_luminance_exactly_without_tone_mapping` | targeted luminance 0 exactly without tone mapping | `hdr10plus_tool` |

A refusal under these limits or rules is `EncodeError::OutsideStandard`, with the value and,
in HDR10+, the window. `FieldOutOfRange` means the value cannot be written at all.

Some senders write content outside all of these. To pass it on, set
`options.limits = ValueLimits::FieldWidths`: `encode` then writes whatever its field holds.
`Hdr10PlusMetadata::default()` is a version 1 message with the nine recommended percentages.

### Settings

Implementations differ in two places. `decode_with` and `encode_with` take a
`Hdr10PlusOptions`; `decode` and `encode` use its default, which most implementations do.

| Field | Default | Other |
|-------|---------|-------|
| `window_geometry` | `AfterFirstWindow` | `EveryWindowInVersion0`: the first window carries geometry too, in version 0 |
| `saturation_weight` | `PerWindow` | `PerMessage`: one flag and weight after all the tone mapping, held by the first window |
| `limits` | `Standard` | `FieldWidths`: see [Value limits](#value-limits) |

The two differ only with several windows, or for window geometry in version 0.

### `WindowGeometry`

`upper_left_corner_x` and `_y`, `lower_right_corner_x` and `_y` and `center_of_ellipse_x`
and `_y` (16 bits each), `rotation_angle` (8), `semimajor_axis_internal_ellipse`,
`semimajor_axis_external_ellipse` and `semiminor_axis_external_ellipse` (16 each), and
`overlap_process_option` (1). `encode` refuses geometry where the layout places none, and a
window without it where the layout places it.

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

`count` entries, up to 15 in version 0 and 9 in version 1; only `anchors[..count]` is valid.
Each anchor is 10 bits.

### `ActualPeakLuminance`

`num_rows` and `num_cols` (up to 25 each); only `entries[..num_rows][..num_cols]` is
valid. Each entry is 4 bits, representing 0–1 in steps of 1/15.

## `SlHdrMetadata`

Top-level fields:

| Field                                         | Bits | Notes                                        |
|-----------------------------------------------|------|----------------------------------------------|
| `itu_t_t35_country_code`                      | 8    | `0xB5`                                       |
| `terminal_provider_code`                      | 16   | `0x003A`                                     |
| `terminal_provider_oriented_code_message_idc` | 8    | 0                                            |
| `sl_hdr_mode_value_minus1`                    | 4    | Stored as mode − 1                           |
| `sl_hdr_spec_major_version_idc`               | 4    |                                              |
| `sl_hdr_spec_minor_version_idc`               | 7    |                                              |
| `body`                                        | —    | `None` when the `sl_hdr_cancel_flag` bit is set (all parameters cancelled); see `SlHdrBody` |

`decode` warns about a header other than these and about values ETSI TS 103 433-1 does not
allow, and `encode` refuses them unless `SlHdrOptions::limits` is
`ValueLimits::FieldWidths`: `sl_hdr_mode_value_minus1` over 2; original picture primaries
other than 1, 9 and 12, or target primaries other than 1 and 9; a mastering maximum under
125 cd/m²; matrix coefficients over 1023, injection over 8191, k0 over 63 or k1 over 127;
more table points than allowed, or mode-1 values over 8192 and 8191 (luminance x and y) and
2048 and 2047 (colour x and y); and reserved gamut mapping modes.

The Amlogic receiver differs from this. Each difference is a field of `options.rules`, off by
default, as for [HDR10+](#value-limits):

| Rule | Effect |
|------|--------|
| `message_idc_1` | also allows message idc 1, whose layout (a 17-bit repetition period for the persistence flag) is read and written with or without the rule |
| `mode_value_of_0_or_1` | refuses `sl_hdr_mode_value_minus1` 2 |
| `picture_and_display_info_required` | the target picture and source mastering display must be described |
| `target_of_100_and_0` | the target picture is 100 cd/m² at most and 0 at least |
| `curves_of_65_points` | both table-based curves have 65 points |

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

Bare `no_std` builds have no `extension` field. `decode` there warns, and sets
`extension_not_retained`; `encode` refuses a value with that set, in every build, so that
the extension is not dropped unnoticed. Clear it to write the message without one.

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
| `Unknown(u8)`   | any other             | The mode as read. Nothing after the coefficients is read, and `encode` refuses it |

### `SlHdrMode0`

| Field                                          | Bits | Notes                            |
|------------------------------------------------|------|----------------------------------|
| `tone_mapping_input_signal_black_level_offset` | 8    |                                  |
| `tone_mapping_input_signal_white_level_offset` | 8    |                                  |
| `shadow_gain_control`                          | 8    |                                  |
| `highlight_gain_control`                       | 8    |                                  |
| `mid_tone_width_adjustment_factor`             | 8    |                                  |
| `tone_mapping_output_fine_tuning`              | —    | Up to 10 (x, y) byte pairs; see `SlHdrTable15` |
| `saturation_gain`                              | —    | Up to 6 (x, y) byte pairs; see `SlHdrTable15` |

### `SlHdrMode1`

| Field                       | Bits | Notes                                                         |
|-----------------------------|------|---------------------------------------------------------------|
| `luminance_mapping`         | —    | Up to 65 (x, y) u16 pairs; see `SlHdrTable127`              |
| `colour_correction`         | —    | Up to 65 (x, y) u16 pairs; see `SlHdrTable127`              |

### `SlHdrTable15` / `SlHdrTable127`

Both tables use a `count` field (4 bits for `SlHdrTable15`, 7 bits for `SlHdrTable127`)
and parallel `x` / `y` arrays; only `[..count]` is valid. ETSI TS 103 433-1 allows fewer entries
than the fields hold: 10 for `tone_mapping_output_fine_tuning`, 6 for `saturation_gain` and
65 for each mode-1 table (see the value limits above). `SlHdrTable15` entries are
`u8`; `SlHdrTable127` entries are `u16`.

`SlHdrTable127::x` is `None` when the table is sampled uniformly: its
`lm_uniform_sampling_flag` or `cc_uniform_sampling_flag` bit is set and no X values are sent.

### Gamut mapping

`SlHdrBody::gamut_mapping` is the block that follows the payload when the target picture is
BT.709 (`target_picture_info.primaries` 1) and the mastering display's gamut is wider. The
source mastering display values say the gamut, by which of BT.709, BT.2020 and P3-D65 they
are closest to. A message without them leaves it to other metadata: `decode_with` and
`encode_with` take it in `SlHdrOptions::mastering_gamut`. `encode` refuses a block that does
not follow this rule.

Unstated, `decode` warns, and reads a block if the message has an extension or bytes left
for one. With an extension and no block that is wrong, and nothing in the message shows it:
state the gamut where it is known. `encode` then takes a block or none, but not an extension
without a block.

| `SlHdrGamutMapping` | `gamut_mapping_mode` |
|---------------------|----------------------|
| `Mode(mode)` | A mode without parameters: 0, 2, 3 or 64 to 127; others are reserved, warned about and not written |
| `Parameters(params)` | 1, followed by `SlHdrGamutParams` |

In `SlHdrGamutParams` a `None` field is one the message leaves out, which the mode before it
decides; `encode` refuses a field that is there when its mode says it is not, or missing when
it says it is.

## The HDR10+ Vendor-Specific InfoFrame

HDR10+ has a second form on the wire: a Vendor-Specific InfoFrame (type 0x81, OUI bytes
`8B 84 90`, version 1, length 27) with a cut of the metadata.
`cartouche::hdr10plus_vsif::Hdr10PlusVsif` reads and writes it, and `decode` returns it.
Its fields hold the values as sent; making one from `Hdr10PlusMetadata` is the caller's.

| Byte | Content |
|------|---------|
| PB4 | [7:6] `application_version`, [5:1] `targeted_max_luminance` (steps of 32 cd/m²) |
| PB5 | `average_maxrgb` (steps of 16 cd/m²) |
| PB6–PB14 | `distribution` (steps of 16 cd/m²; in version 1 the third is sent as it is) |
| PB15 | [7:4] `anchor_count`, [3:0] `knee_point_x` bits 9–6 |
| PB16 | [7:2] `knee_point_x` bits 5–0, [1:0] `knee_point_y` bits 9–8 |
| PB17 | `knee_point_y` bits 7–0 |
| PB18–PB26 | `anchors` |
| PB27 | [7] `graphics_overlay`, [6] `no_delay` |

The knee point and anchors have two bits fewer than the metadata's.

## Warnings

| Warning | When |
|---------|------|
| `UnknownEnumValue { field, raw }` | A field carried a value outside the defined set. Decoding continues with the raw value. |
| `UnexpectedHeader { field, found }` | An identifying header field does not hold its format's value. |
| `ValueOutOfRange { field, value }` | A value is outside the range its standard allows. It is kept as read. |
| `Required { field }` | Data a rule in the options requires is not there. |
| `NotAllowedInVersion { field }` | Data is there that the HDR10+ version does not allow. |
| `MasteringGamutAssumed` | An SL-HDR message did not say the mastering gamut, and the caller did not either. |
| `DataNotRead { bytes }` | The data goes on after the metadata, or the last byte's padding is not zero. |
| `DataNotRetained { field }` | Without `alloc`, an SL-HDR extension was not kept. |
