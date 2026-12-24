use super::{BitReader, BitWriter, MAX_DYNAMIC_HDR_PAYLOAD, copy_metadata};
use crate::error::{DecodeError, EncodeError};
use crate::warn::DynamicHdrWarning;
// ---------------------------------------------------------------------------
// HDR10+ metadata types
// ---------------------------------------------------------------------------

/// HDR10+ dynamic metadata (format identifier `0x04`).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Hdr10PlusMetadata {
    /// Application-specific identifier (8 bits).
    pub application_identifier: u8,
    /// Application mode (8 bits), with the data only one mode carries.
    pub application_mode: ApplicationMode,
    /// Maximum luminance of the targeted system display, in cd/m² (27 bits).
    pub targeted_system_display_maximum_luminance: u32,
    /// Targeted system display actual peak luminance table. `Some` when
    /// `targeted_system_display_actual_peak_luminance_flag` is set.
    pub targeted_system_display_actual_peak_luminance: Option<ActualPeakLuminance>,
    /// Tone-mapping window data (1–3 windows).
    pub windows: Hdr10PlusWindows,
    /// Mastering display actual peak luminance table. `Some` when
    /// `mastering_display_actual_peak_luminance_flag` is set.
    pub mastering_display_actual_peak_luminance: Option<ActualPeakLuminance>,
    /// Colour saturation weight (6 bits). `Some` when
    /// `color_saturation_mapping_flag` is set.
    pub color_saturation_weight: Option<u8>,
}

/// `application_mode` of a scene-based stream.
const APPLICATION_MODE_SCENE_BASED: u8 = 0;
/// `application_mode` of a frame-based stream, which `scene_frame_switching_flag` follows.
const APPLICATION_MODE_FRAME_BASED: u8 = 1;

/// The application mode and what follows from it.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationMode {
    /// Scene-based (`application_mode` 0).
    SceneBased,
    /// Frame-based (`application_mode` 1).
    FrameBased {
        /// `scene_frame_switching_flag` (1 bit).
        scene_frame_switching_flag: bool,
    },
    /// Any other `application_mode` value.
    Other(u8),
}

/// Up to three tone-mapping windows.
///
/// Stored as a fixed array with a count rather than a `Vec` to allow `no_std`
/// without alloc. Only `windows[..count as usize]` is valid.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hdr10PlusWindows {
    /// Number of valid windows (1–3).
    pub count: u8,
    /// Window data; only `windows[..count as usize]` is populated.
    pub windows: [Hdr10PlusWindow; 3],
}

/// Tone-mapping parameters for one window.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Hdr10PlusWindow {
    /// Upper-left corner X coordinate (16 bits).
    pub upper_left_corner_x: u16,
    /// Upper-left corner Y coordinate (16 bits).
    pub upper_left_corner_y: u16,
    /// Lower-right corner X coordinate (16 bits).
    pub lower_right_corner_x: u16,
    /// Lower-right corner Y coordinate (16 bits).
    pub lower_right_corner_y: u16,
    /// Centre of ellipse X coordinate (16 bits).
    pub center_of_ellipse_x: u16,
    /// Centre of ellipse Y coordinate (16 bits).
    pub center_of_ellipse_y: u16,
    /// Rotation angle of the ellipse (8 bits).
    pub rotation_angle: u8,
    /// Semi-major axis of the internal ellipse (16 bits).
    pub semimajor_axis_internal_ellipse: u16,
    /// Semi-major axis of the external ellipse (16 bits).
    pub semimajor_axis_external_ellipse: u16,
    /// Semi-minor axis of the external ellipse (16 bits).
    pub semiminor_axis_external_ellipse: u16,
    /// Overlap process option (1 bit).
    pub overlap_process_option: bool,
    /// Maximum Scene-referred Linear values, one per RGB component (3 × 17
    /// bits).
    pub maxscl: [u32; 3],
    /// Average maximum RGB value (17 bits).
    pub average_maxrgb: u32,
    /// MaxRGB distribution data.
    pub distribution_maxrgb: DistributionMaxrgb,
    /// Fraction of bright pixels (10 bits).
    pub fraction_bright_pixels: u16,
    /// Tone-mapping parameters. `Some` when the window's `tone_mapping_flag`
    /// bit is set.
    pub tone_mapping: Option<ToneMapping>,
}

/// The tone-mapping parameters of one window: the data that follows a set
/// `tone_mapping_flag`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToneMapping {
    /// Knee point of the tone-mapping curve.
    pub knee_point: KneePoint,
    /// Bezier curve anchors of the tone-mapping curve.
    pub bezier_curve_anchors: BezierAnchors,
}

/// MaxRGB distribution percentages and percentiles.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DistributionMaxrgb {
    /// Number of valid distribution entries (up to 15).
    pub count: u8,
    /// Percentage values (7 bits each); only `[..count as usize]` is valid.
    pub percentages: [u8; 15],
    /// Percentile values (17 bits each); only `[..count as usize]` is valid.
    pub percentiles: [u32; 15],
}

/// Knee-point coordinates for the tone-mapping curve.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KneePoint {
    /// X coordinate (12 bits).
    pub x: u16,
    /// Y coordinate (12 bits).
    pub y: u16,
}

/// Bezier curve anchors for the tone-mapping curve.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BezierAnchors {
    /// Number of valid anchors (up to 9).
    pub count: u8,
    /// Anchor values (10 bits each); only `[..count as usize]` is valid.
    pub anchors: [u16; 9],
}

/// Actual peak luminance table, used for both targeted system display and
/// mastering display.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActualPeakLuminance {
    /// Number of rows (5 bits, up to 25).
    pub num_rows: u8,
    /// Number of columns (5 bits, up to 25).
    pub num_cols: u8,
    /// Row-major luminance entries (4 bits each, representing 0–1 in steps of
    /// 1/15). Only `entries[..num_rows][..num_cols]` is valid.
    pub entries: [[u8; 25]; 25],
}
impl Hdr10PlusMetadata {
    /// Parse a HDR10+ metadata payload.
    ///
    /// `push_warning` is called for each non-fatal anomaly encountered (reserved
    /// bits set, unrecognised `application_mode` value).
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::MalformedPayload`] if `payload` is too short to
    /// hold the mandatory fields for the declared structure.
    pub fn decode(
        payload: &[u8],
        push_warning: &mut impl FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        let mut r = BitReader::new(payload);

        let application_identifier = r.read_u8(8)?;
        let application_mode = match r.read_u8(8)? {
            APPLICATION_MODE_SCENE_BASED => ApplicationMode::SceneBased,
            APPLICATION_MODE_FRAME_BASED => ApplicationMode::FrameBased {
                scene_frame_switching_flag: r.read_bool()?,
            },
            raw => {
                push_warning(DynamicHdrWarning::UnknownEnumValue {
                    field: "application_mode",
                    raw,
                });
                ApplicationMode::Other(raw)
            }
        };

        // Two reserved bits following application_mode (and optional switching flag).
        for _ in 0..2 {
            let byte_idx = r.byte_pos as u8;
            let bit_idx = 7 - r.bit_pos; // convert MSB-first pos → conventional bit number
            if r.read_bool()? {
                push_warning(DynamicHdrWarning::ReservedFieldNonZero {
                    byte: byte_idx,
                    bit: bit_idx,
                });
            }
        }

        let targeted_system_display_maximum_luminance = r.read_u32(27)?;

        // targeted_system_display_actual_peak_luminance_flag
        let targeted_system_display_actual_peak_luminance = if r.read_bool()? {
            Some(Self::decode_actual_peak_luminance(&mut r)?)
        } else {
            None
        };

        // num_windows is stored as (count − 1) in 2 bits. Raw values 0–2 give
        // 1–3 windows; raw value 3 (4 windows) exceeds the array capacity and
        // is rejected as a malformed payload.
        let num_windows_minus1 = r.read_u8(2)?;
        if num_windows_minus1 > 2 {
            return Err(DecodeError::MalformedPayload);
        }
        let num_windows = num_windows_minus1 + 1;
        let mut windows = Hdr10PlusWindows {
            count: num_windows,
            ..Default::default()
        };
        for window in windows.windows.iter_mut().take(num_windows as usize) {
            *window = Self::decode_window(&mut r)?;
        }

        // mastering_display_actual_peak_luminance_flag
        let mastering_display_actual_peak_luminance = if r.read_bool()? {
            Some(Self::decode_actual_peak_luminance(&mut r)?)
        } else {
            None
        };

        // Tone-mapping data is read in a second pass over the windows.
        for window in windows.windows.iter_mut().take(num_windows as usize) {
            if r.read_bool()? {
                let x = r.read_u16(12)?;
                let y = r.read_u16(12)?;
                let num_anchors = r.read_u8(4)?;
                if num_anchors > 9 {
                    return Err(DecodeError::MalformedPayload);
                }
                let mut anchors = BezierAnchors {
                    count: num_anchors,
                    ..Default::default()
                };
                for anchor in anchors.anchors.iter_mut().take(num_anchors as usize) {
                    *anchor = r.read_u16(10)?;
                }
                window.tone_mapping = Some(ToneMapping {
                    knee_point: KneePoint { x, y },
                    bezier_curve_anchors: anchors,
                });
            }
        }

        // color_saturation_mapping_flag
        let color_saturation_weight = if r.read_bool()? {
            Some(r.read_u8(6)?)
        } else {
            None
        };

        Ok(Hdr10PlusMetadata {
            application_identifier,
            application_mode,
            targeted_system_display_maximum_luminance,
            targeted_system_display_actual_peak_luminance,
            windows,
            mastering_display_actual_peak_luminance,
            color_saturation_weight,
        })
    }

    fn decode_actual_peak_luminance(
        r: &mut BitReader<'_>,
    ) -> Result<ActualPeakLuminance, DecodeError> {
        let num_rows = r.read_u8(5)?;
        let num_cols = r.read_u8(5)?;
        let mut entries = [[0u8; 25]; 25];
        // The 5-bit fields reach 31; reading fewer entries than declared would misalign
        // everything after the table.
        if usize::from(num_rows) > entries.len() || usize::from(num_cols) > entries.len() {
            return Err(DecodeError::MalformedPayload);
        }
        for row in entries.iter_mut().take(num_rows as usize) {
            for entry in row.iter_mut().take(num_cols as usize) {
                *entry = r.read_u8(4)?;
            }
        }
        Ok(ActualPeakLuminance {
            num_rows,
            num_cols,
            entries,
        })
    }

    /// Write the metadata to the start of `out` and return its length.
    /// [`MAX_METADATA_LEN`](super::MAX_METADATA_LEN) bytes always suffice.
    ///
    /// # Errors
    ///
    /// Returns [`EncodeError::FieldOutOfRange`] or [`EncodeError::DataBeyondCount`] for a
    /// value that cannot be written, and [`EncodeError::BufferTooSmall`] when `out` cannot
    /// hold it. Nothing is written then.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        copy_metadata(self.encode_buffer()?, out)
    }

    /// Serialize this metadata to a byte buffer using `BitWriter`.
    ///
    /// Returns `(buf, len)` — the populated prefix of `buf` — or the first reason the
    /// value cannot be written.
    pub(crate) fn encode_buffer(
        &self,
    ) -> Result<([u8; MAX_DYNAMIC_HDR_PAYLOAD], usize), EncodeError> {
        let mut w = BitWriter::new();

        w.write_u8(self.application_identifier, 8);
        match self.application_mode {
            ApplicationMode::SceneBased => w.write_u8(APPLICATION_MODE_SCENE_BASED, 8),
            ApplicationMode::FrameBased {
                scene_frame_switching_flag,
            } => {
                w.write_u8(APPLICATION_MODE_FRAME_BASED, 8);
                w.write_bool(scene_frame_switching_flag);
            }
            ApplicationMode::Other(raw) => {
                // The two defined modes have their own variants.
                if matches!(
                    raw,
                    APPLICATION_MODE_SCENE_BASED | APPLICATION_MODE_FRAME_BASED
                ) {
                    w.reject("application_mode");
                }
                w.write_u8(raw, 8);
            }
        }
        w.write_u8(0, 2); // 2 reserved bits

        w.write_field(
            "targeted_system_display_maximum_luminance",
            self.targeted_system_display_maximum_luminance,
            27,
        );
        w.write_bool(self.targeted_system_display_actual_peak_luminance.is_some());
        if let Some(ref lum) = self.targeted_system_display_actual_peak_luminance {
            Self::encode_actual_peak_luminance(&mut w, lum);
        }

        // Stored as count − 1, so there is no way to write none.
        let count = usize::from(self.windows.count);
        if !(1..=self.windows.windows.len()).contains(&count) {
            return Err(EncodeError::FieldOutOfRange {
                field: "windows.count",
            });
        }
        let (windows, unused) = self.windows.windows.split_at(count);
        w.require_empty("windows", unused);
        w.write_u8(self.windows.count - 1, 2);
        for win in windows {
            Self::encode_window(&mut w, win);
        }

        w.write_bool(self.mastering_display_actual_peak_luminance.is_some());
        if let Some(ref lum) = self.mastering_display_actual_peak_luminance {
            Self::encode_actual_peak_luminance(&mut w, lum);
        }

        // Tone-mapping second pass.
        for win in windows {
            w.write_bool(win.tone_mapping.is_some());
            if let Some(ref tm) = win.tone_mapping {
                w.write_field("knee_point.x", tm.knee_point.x.into(), 12);
                w.write_field("knee_point.y", tm.knee_point.y.into(), 12);
                let anchors = &tm.bezier_curve_anchors;
                let count = w.write_count(
                    "bezier_curve_anchors.count",
                    anchors.count,
                    4,
                    anchors.anchors.len(),
                );
                w.require_empty("bezier_curve_anchors.anchors", &anchors.anchors[count..]);
                for &anchor in &anchors.anchors[..count] {
                    w.write_field("bezier_curve_anchors.anchors", anchor.into(), 10);
                }
            }
        }

        w.write_bool(self.color_saturation_weight.is_some());
        if let Some(weight) = self.color_saturation_weight {
            w.write_field("color_saturation_weight", weight.into(), 6);
        }

        match w.error {
            Some(error) => Err(error),
            None => Ok(w.finish()),
        }
    }

    fn encode_actual_peak_luminance(w: &mut BitWriter, lum: &ActualPeakLuminance) {
        let capacity = lum.entries.len();
        let rows = w.write_count("actual_peak_luminance.num_rows", lum.num_rows, 5, capacity);
        let cols = w.write_count("actual_peak_luminance.num_cols", lum.num_cols, 5, capacity);
        for row in &lum.entries[rows..] {
            w.require_empty("actual_peak_luminance.entries", row);
        }
        for row in &lum.entries[..rows] {
            w.require_empty("actual_peak_luminance.entries", &row[cols..]);
            for &entry in &row[..cols] {
                w.write_field("actual_peak_luminance.entries", entry.into(), 4);
            }
        }
    }

    fn encode_window(w: &mut BitWriter, win: &Hdr10PlusWindow) {
        w.write_u16(win.upper_left_corner_x, 16);
        w.write_u16(win.upper_left_corner_y, 16);
        w.write_u16(win.lower_right_corner_x, 16);
        w.write_u16(win.lower_right_corner_y, 16);
        w.write_u16(win.center_of_ellipse_x, 16);
        w.write_u16(win.center_of_ellipse_y, 16);
        w.write_u8(win.rotation_angle, 8);
        w.write_u16(win.semimajor_axis_internal_ellipse, 16);
        w.write_u16(win.semimajor_axis_external_ellipse, 16);
        w.write_u16(win.semiminor_axis_external_ellipse, 16);
        w.write_bool(win.overlap_process_option);
        for &v in win.maxscl.iter() {
            w.write_field("maxscl", v, 17);
        }
        w.write_field("average_maxrgb", win.average_maxrgb, 17);
        let distribution = &win.distribution_maxrgb;
        let count = w.write_count(
            "distribution_maxrgb.count",
            distribution.count,
            4,
            distribution.percentages.len(),
        );
        w.require_empty(
            "distribution_maxrgb.percentages",
            &distribution.percentages[count..],
        );
        w.require_empty(
            "distribution_maxrgb.percentiles",
            &distribution.percentiles[count..],
        );
        for i in 0..count {
            w.write_field(
                "distribution_maxrgb.percentages",
                distribution.percentages[i].into(),
                7,
            );
            w.write_field(
                "distribution_maxrgb.percentiles",
                distribution.percentiles[i],
                17,
            );
        }
        w.write_field(
            "fraction_bright_pixels",
            win.fraction_bright_pixels.into(),
            10,
        );
    }

    fn decode_window(r: &mut BitReader<'_>) -> Result<Hdr10PlusWindow, DecodeError> {
        let upper_left_corner_x = r.read_u16(16)?;
        let upper_left_corner_y = r.read_u16(16)?;
        let lower_right_corner_x = r.read_u16(16)?;
        let lower_right_corner_y = r.read_u16(16)?;
        let center_of_ellipse_x = r.read_u16(16)?;
        let center_of_ellipse_y = r.read_u16(16)?;
        let rotation_angle = r.read_u8(8)?;
        let semimajor_axis_internal_ellipse = r.read_u16(16)?;
        let semimajor_axis_external_ellipse = r.read_u16(16)?;
        let semiminor_axis_external_ellipse = r.read_u16(16)?;
        let overlap_process_option = r.read_bool()?;
        let maxscl = [r.read_u32(17)?, r.read_u32(17)?, r.read_u32(17)?];
        let average_maxrgb = r.read_u32(17)?;

        let num_percentiles = r.read_u8(4)?;
        let mut distribution_maxrgb = DistributionMaxrgb {
            count: num_percentiles,
            ..Default::default()
        };
        for i in 0..num_percentiles as usize {
            distribution_maxrgb.percentages[i] = r.read_u8(7)?;
            distribution_maxrgb.percentiles[i] = r.read_u32(17)?;
        }

        let fraction_bright_pixels = r.read_u16(10)?;

        Ok(Hdr10PlusWindow {
            upper_left_corner_x,
            upper_left_corner_y,
            lower_right_corner_x,
            lower_right_corner_y,
            center_of_ellipse_x,
            center_of_ellipse_y,
            rotation_angle,
            semimajor_axis_internal_ellipse,
            semimajor_axis_external_ellipse,
            semiminor_axis_external_ellipse,
            overlap_process_option,
            maxscl,
            average_maxrgb,
            distribution_maxrgb,
            fraction_bright_pixels,
            // filled in the second pass in decode()
            tone_mapping: None,
        })
    }
}
