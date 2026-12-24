use super::{BitReader, BitWriter, MAX_DYNAMIC_HDR_PAYLOAD, ValueLimits, copy_metadata};
use crate::error::{DecodeError, EncodeError, PayloadFault};
use crate::warn::DynamicHdrWarning;

/// `itu_t_t35_country_code` of HDR10+ metadata.
pub const HDR10PLUS_COUNTRY_CODE: u8 = 0xB5;
/// `terminal_provider_code` of HDR10+ metadata.
pub const HDR10PLUS_PROVIDER_CODE: u16 = 0x003C;
/// `terminal_provider_oriented_code` of HDR10+ metadata.
pub const HDR10PLUS_PROVIDER_ORIENTED_CODE: u16 = 0x0001;
/// `application_identifier` of HDR10+ metadata (SMPTE ST 2094-40).
pub const HDR10PLUS_APPLICATION_IDENTIFIER: u8 = 4;

/// The last `application_version` SMPTE ST 2094-40:2020 defines (section 5).
const LAST_APPLICATION_VERSION: u8 = 1;
/// The version whose curve has at most [`ANCHORS_IN_VERSION_1`] anchors.
const VERSION_1: u8 = 1;

/// In cd/m². Not from ST 2094-40's own limits: `hdr10plus_tool` refuses more
/// (`quietvoid/hdr10plus_tool` 82cb01ba, `hdr10plus/src/metadata.rs`, `validate`).
const MAX_TARGETED_LUMINANCE: u32 = 10_000;

// Value limits of SMPTE ST 2094-40:2020.
/// Sections 8.5.4 and 8.7.3.2.
const PERCENTILES_IN_VERSION_1: u8 = 9;
const ANCHORS_IN_VERSION_1: u8 = 9;
/// 1.0 in steps of 0.00001 (sections 8.3 to 8.5).
const MAX_LINEAR_VALUE: u32 = 100_000;
/// Section 8.5.2.
const MAX_PERCENTAGE: u8 = 100;
/// 1.0 in steps of 0.001 (section 8.6).
const MAX_BRIGHT_FRACTION: u16 = 1000;
/// Section 6.3, in degrees.
const MAX_ROTATION_ANGLE: u8 = 180;
/// The percentages the standard recommends in version 1 (section 8.5.4).
const RECOMMENDED_PERCENTAGES: [u8; 9] = [1, 5, 10, 25, 50, 75, 90, 95, 99];

// Rules of single implementations; see `Hdr10PlusRules`.
/// `quietvoid/hdr10plus_tool` 82cb01ba, `hdr10plus/src/metadata.rs`,
/// `DISTRIBUTION_INDEXES_10`.
const TEN_PERCENTAGES: [u8; 10] = [1, 5, 10, 25, 50, 75, 90, 95, 98, 99];
/// `FFmpeg/FFmpeg` b6699e4b, `libavutil/hdr_dynamic_metadata.c`.
const MIN_TABLE_SIDE: u8 = 2;

// Field widths in bits.
const WINDOW_COUNT_BITS: u8 = 2;
const COORDINATE_BITS: u8 = 16;
const ANGLE_BITS: u8 = 8;
const TARGETED_LUMINANCE_BITS: u8 = 27;
const TABLE_SIZE_BITS: u8 = 5;
const TABLE_ENTRY_BITS: u8 = 4;
const LUMINANCE_BITS: u8 = 17;
const DISTRIBUTION_COUNT_BITS: u8 = 4;
const PERCENTAGE_BITS: u8 = 7;
const BRIGHT_FRACTION_BITS: u8 = 10;
const KNEE_BITS: u8 = 12;
const ANCHOR_COUNT_BITS: u8 = 4;
const ANCHOR_BITS: u8 = 10;
const SATURATION_WEIGHT_BITS: u8 = 6;

// ---------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------

/// Where implementations of HDR10+ metadata differ. The defaults are what most of them do
/// for the two layout questions, which differ only with more than one window or for window
/// geometry in version 0, and the standard's ranges for the values.
///
/// Start from the default and set what differs:
///
/// ```
/// use cartouche::dynamic_hdr::{Hdr10PlusOptions, SaturationWeightLayout};
///
/// let mut options = Hdr10PlusOptions::default();
/// options.saturation_weight = SaturationWeightLayout::PerMessage;
/// ```
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Hdr10PlusOptions {
    /// Which windows carry geometry.
    pub window_geometry: WindowGeometryLayout,
    /// How many colour saturation weights a message holds.
    pub saturation_weight: SaturationWeightLayout,
    /// Which values `encode` refuses.
    pub limits: ValueLimits,
    /// Where one implementation is looser or stricter than the standard.
    pub rules: Hdr10PlusRules,
}

/// Rules of single implementations that differ from SMPTE ST 2094-40's. Each is off by
/// default. `decode_with` warns by them and `encode_with` refuses by them, unless the
/// options allow any value.
///
/// Set the ones that match what the content comes from or goes to:
///
/// ```
/// use cartouche::dynamic_hdr::Hdr10PlusOptions;
///
/// let mut options = Hdr10PlusOptions::default();
/// options.rules.ten_percentiles_in_version_1 = true;
/// ```
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Hdr10PlusRules {
    /// Looser: version 1 may have ten percentiles as well as nine (`hdr10plus_tool`).
    pub ten_percentiles_in_version_1: bool,
    /// Stricter: only version 1 (`hdr10plus_tool`).
    pub only_version_1: bool,
    /// Stricter: the percentages must be the standard's recommended nine, or with ten
    /// percentiles the same with 98 before 99 (`hdr10plus_tool`, `GStreamer`), and no
    /// other number of them is taken.
    pub only_recommended_percentages: bool,
    /// Stricter: version 1's counts of percentiles and anchors in every version
    /// (`GStreamer`).
    pub version_1_counts_in_every_version: bool,
    /// Stricter: the fraction of bright pixels is 0 in version 1 (`GStreamer`).
    pub zero_bright_fraction_in_version_1: bool,
    /// Stricter: a peak luminance table has at least 2 rows and 2 columns (`FFmpeg`).
    pub tables_of_at_least_two: bool,
    /// Stricter: the targeted maximum luminance is 0 exactly when no window has tone
    /// mapping (`hdr10plus_tool`).
    pub zero_luminance_exactly_without_tone_mapping: bool,
}

/// Which windows carry geometry.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum WindowGeometryLayout {
    /// Every window but the first, which covers the whole picture.
    #[default]
    AfterFirstWindow,
    /// Every window, the first too, when `application_version` is 0, as `GStreamer` reads
    /// it. Other versions as [`AfterFirstWindow`](Self::AfterFirstWindow).
    EveryWindowInVersion0,
}

/// How many colour saturation weights a message holds.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SaturationWeightLayout {
    /// A flag and weight after each window's tone mapping.
    #[default]
    PerWindow,
    /// One flag and weight after all the tone mapping, held by the first window.
    PerMessage,
}

impl Hdr10PlusOptions {
    fn has_geometry(self, window: usize, application_version: u8) -> bool {
        window > 0
            || (self.window_geometry == WindowGeometryLayout::EveryWindowInVersion0
                && application_version == 0)
    }
}

// ---------------------------------------------------------------------------
// HDR10+ metadata types
// ---------------------------------------------------------------------------

/// HDR10+ dynamic metadata (SMPTE ST 2094-40), from its ITU-T T.35 header on.
///
/// The default is a version 1 message with one window, the recommended percentages and
/// nothing measured. To send fewer percentiles, zero the entries past the new count.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Hdr10PlusMetadata {
    /// ITU-T T.35 country code.
    pub itu_t_t35_country_code: u8,
    /// Terminal provider code.
    pub terminal_provider_code: u16,
    /// Terminal provider oriented code.
    pub terminal_provider_oriented_code: u16,
    /// Application identifier.
    pub application_identifier: u8,
    /// Application version.
    pub application_version: u8,
    /// Maximum luminance of the targeted system display, in cd/m² (27 bits).
    pub targeted_system_display_maximum_luminance: u32,
    /// Targeted system display actual peak luminance table, if there is one.
    pub targeted_system_display_actual_peak_luminance: Option<ActualPeakLuminance>,
    /// The windows (1–3).
    pub windows: Hdr10PlusWindows,
    /// Mastering display actual peak luminance table, if there is one.
    pub mastering_display_actual_peak_luminance: Option<ActualPeakLuminance>,
}

impl Default for Hdr10PlusMetadata {
    fn default() -> Self {
        Self {
            itu_t_t35_country_code: HDR10PLUS_COUNTRY_CODE,
            terminal_provider_code: HDR10PLUS_PROVIDER_CODE,
            terminal_provider_oriented_code: HDR10PLUS_PROVIDER_ORIENTED_CODE,
            application_identifier: HDR10PLUS_APPLICATION_IDENTIFIER,
            application_version: VERSION_1,
            targeted_system_display_maximum_luminance: 0,
            targeted_system_display_actual_peak_luminance: None,
            windows: {
                let mut windows = Hdr10PlusWindows {
                    count: 1,
                    ..Default::default()
                };
                let distribution = &mut windows.windows[0].distribution_maxrgb;
                distribution.count = PERCENTILES_IN_VERSION_1;
                distribution.percentages[..RECOMMENDED_PERCENTAGES.len()]
                    .copy_from_slice(&RECOMMENDED_PERCENTAGES);
                windows
            },
            mastering_display_actual_peak_luminance: None,
        }
    }
}

/// Up to three windows.
///
/// Stored as a fixed array with a count rather than a `Vec` to allow `no_std`
/// without alloc. `encode` refuses anything
/// but the default past `windows[..count as usize]`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Hdr10PlusWindows {
    /// Number of valid windows (1–3).
    pub count: u8,
    /// Window data; `encode` refuses anything
    /// but the default past `windows[..count as usize]`.
    pub windows: [Hdr10PlusWindow; 3],
}

/// The data of one window.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Hdr10PlusWindow {
    /// Where the window is. `None` for a window the layout gives no geometry: by default
    /// the first, and only the first.
    pub geometry: Option<WindowGeometry>,
    /// Maximum scene light, one value per RGB component (3 × 17 bits).
    pub maxscl: [u32; 3],
    /// Average maximum RGB value (17 bits).
    pub average_maxrgb: u32,
    /// `MaxRGB` distribution data.
    pub distribution_maxrgb: DistributionMaxrgb,
    /// Fraction of bright pixels (10 bits).
    pub fraction_bright_pixels: u16,
    /// Tone-mapping parameters, if `tone_mapping_flag` is set.
    pub tone_mapping: Option<ToneMapping>,
    /// Colour saturation weight (6 bits), if `color_saturation_mapping_flag` is set.
    pub color_saturation_weight: Option<u8>,
}

/// Where a window is: its rectangle and elliptical pixel selector.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct WindowGeometry {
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
}

/// The tone-mapping parameters of one window: the data that follows a set
/// `tone_mapping_flag`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ToneMapping {
    /// Knee point of the tone-mapping curve.
    pub knee_point: KneePoint,
    /// Bezier curve anchors of the tone-mapping curve.
    pub bezier_curve_anchors: BezierAnchors,
}

/// `MaxRGB` distribution percentages and percentiles.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct DistributionMaxrgb {
    /// Number of valid distribution entries (up to 15).
    pub count: u8,
    /// Percentage values (7 bits each); `encode` refuses anything
    /// but the default past `[..count as usize]`.
    pub percentages: [u8; 15],
    /// Percentile values (17 bits each); `encode` refuses anything
    /// but the default past `[..count as usize]`.
    pub percentiles: [u32; 15],
}

/// Knee-point coordinates for the tone-mapping curve.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct KneePoint {
    /// X coordinate (12 bits).
    pub x: u16,
    /// Y coordinate (12 bits).
    pub y: u16,
}

/// Bezier curve anchors for the tone-mapping curve.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct BezierAnchors {
    /// Number of valid anchors: up to 15 in version 0, up to 9 in version 1.
    pub count: u8,
    /// Anchor values (10 bits each); `encode` refuses anything
    /// but the default past `[..count as usize]`.
    pub anchors: [u16; 15],
}

/// Actual peak luminance table, used for both targeted system display and
/// mastering display.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ActualPeakLuminance {
    /// Number of rows (5 bits, up to 25).
    pub num_rows: u8,
    /// Number of columns (5 bits, up to 25).
    pub num_cols: u8,
    /// Row-major luminance entries (4 bits each, representing 0–1 in steps of
    /// 1/15). `encode` refuses anything
    /// but the default past `entries[..num_rows][..num_cols]`.
    pub entries: [[u8; 25]; 25],
}

// ---------------------------------------------------------------------------
// Decoding
// ---------------------------------------------------------------------------

impl Hdr10PlusMetadata {
    /// Parse HDR10+ metadata in the layout most implementations use.
    ///
    /// `push_warning` is called for each non-fatal anomaly: a header that is not HDR10+'s,
    /// a version the standard does not define, a value out of its range, data its version
    /// does not allow, or data left over.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::MalformedPayload`] if `payload` is too short for the
    /// structure it declares, declares no window, or declares a table over 25 rows or
    /// columns.
    pub fn decode(
        payload: &[u8],
        push_warning: &mut impl FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        Self::decode_with(payload, Hdr10PlusOptions::default(), push_warning)
    }

    /// [`decode`](Self::decode), with the given options.
    ///
    /// # Errors
    ///
    /// As [`decode`](Self::decode).
    pub fn decode_with(
        payload: &[u8],
        options: Hdr10PlusOptions,
        push_warning: &mut impl FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        Self::decode_payload(payload, options, push_warning)
    }

    /// [`decode_with`](Self::decode_with), compiled once however many kinds of
    /// `push_warning` there are.
    fn decode_payload(
        payload: &[u8],
        options: Hdr10PlusOptions,
        push_warning: &mut dyn FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        let mut r = BitReader::new(payload);

        let itu_t_t35_country_code = r.read_u8(8)?;
        let terminal_provider_code = r.read_u16(16)?;
        let terminal_provider_oriented_code = r.read_u16(16)?;
        let application_identifier = r.read_u8(8)?;
        let application_version = r.read_u8(8)?;
        Self::check_header(
            itu_t_t35_country_code,
            terminal_provider_code,
            terminal_provider_oriented_code,
            application_identifier,
            application_version,
            push_warning,
        );

        // The count itself, so two bits cannot say more windows than there is room for.
        let count = r.read_u8(WINDOW_COUNT_BITS)?;
        if count == 0 {
            return Err(DecodeError::MalformedPayload {
                fault: PayloadFault::NoWindows,
            });
        }
        let mut windows = Hdr10PlusWindows {
            count,
            ..Default::default()
        };
        let used = usize::from(count);
        for (i, window) in windows.windows.iter_mut().take(used).enumerate() {
            if options.has_geometry(i, application_version) {
                window.geometry = Some(Self::decode_geometry(&mut r)?);
            }
        }

        let targeted_system_display_maximum_luminance = r.read_u32(TARGETED_LUMINANCE_BITS)?;
        let targeted_system_display_actual_peak_luminance = if r.read_bool()? {
            Some(Self::decode_actual_peak_luminance(&mut r)?)
        } else {
            None
        };

        for window in windows.windows.iter_mut().take(used) {
            Self::decode_statistics(&mut r, window)?;
        }

        let mastering_display_actual_peak_luminance = if r.read_bool()? {
            Some(Self::decode_actual_peak_luminance(&mut r)?)
        } else {
            None
        };

        for window in windows.windows.iter_mut().take(used) {
            if r.read_bool()? {
                window.tone_mapping = Some(Self::decode_tone_mapping(&mut r)?);
            }
            if options.saturation_weight == SaturationWeightLayout::PerWindow {
                window.color_saturation_weight = Self::decode_saturation_weight(&mut r)?;
            }
        }
        if options.saturation_weight == SaturationWeightLayout::PerMessage {
            windows.windows[0].color_saturation_weight = Self::decode_saturation_weight(&mut r)?;
        }

        r.warn_unread(push_warning);

        let metadata = Hdr10PlusMetadata {
            itu_t_t35_country_code,
            terminal_provider_code,
            terminal_provider_oriented_code,
            application_identifier,
            application_version,
            targeted_system_display_maximum_luminance,
            targeted_system_display_actual_peak_luminance,
            windows,
            mastering_display_actual_peak_luminance,
        };
        metadata.check_limits(options.rules, &mut |warning, _| push_warning(warning));
        Ok(metadata)
    }

    /// Report a header that is not HDR10+'s, or a version the standard does not define. A
    /// decoder does this as soon as it has read them, so that it is heard when what follows
    /// cannot be parsed.
    fn check_header(
        itu_t_t35_country_code: u8,
        terminal_provider_code: u16,
        terminal_provider_oriented_code: u16,
        application_identifier: u8,
        application_version: u8,
        report: &mut dyn FnMut(DynamicHdrWarning),
    ) {
        for (field, found, expected) in [
            (
                "itu_t_t35_country_code",
                itu_t_t35_country_code.into(),
                HDR10PLUS_COUNTRY_CODE.into(),
            ),
            (
                "terminal_provider_code",
                terminal_provider_code,
                HDR10PLUS_PROVIDER_CODE,
            ),
            (
                "terminal_provider_oriented_code",
                terminal_provider_oriented_code,
                HDR10PLUS_PROVIDER_ORIENTED_CODE,
            ),
            (
                "application_identifier",
                application_identifier.into(),
                HDR10PLUS_APPLICATION_IDENTIFIER.into(),
            ),
        ] {
            if found != expected {
                report(DynamicHdrWarning::UnexpectedHeader { field, found });
            }
        }
        if application_version > LAST_APPLICATION_VERSION {
            report(DynamicHdrWarning::UnknownEnumValue {
                field: "application_version",
                raw: application_version,
            });
        }
    }

    /// Report each value that the standard, as `rules` change it, does not allow. With
    /// `check_header`, what a decoder warns about and an encoder refuses.
    fn check_limits(
        &self,
        rules: Hdr10PlusRules,
        report: &mut dyn FnMut(DynamicHdrWarning, Option<u8>),
    ) {
        // `at` is the index of the window the value is in.
        let mut limit = |at: Option<u8>, field, value: u32, ok: bool| {
            if !ok {
                report(DynamicHdrWarning::ValueOutOfRange { field, value }, at);
            }
        };
        let at = None;
        let luminance = self.targeted_system_display_maximum_luminance;
        limit(
            at,
            "targeted_system_display_maximum_luminance",
            luminance,
            luminance <= MAX_TARGETED_LUMINANCE,
        );
        let version_1 = self.application_version == VERSION_1;
        limit(
            at,
            "application_version",
            self.application_version.into(),
            !rules.only_version_1 || version_1,
        );
        let counts_apply = version_1 || rules.version_1_counts_in_every_version;
        let mut tone_mapped = false;
        for (fields, table) in [
            (
                [
                    "targeted_system_display_actual_peak_luminance.num_rows",
                    "targeted_system_display_actual_peak_luminance.num_cols",
                ],
                &self.targeted_system_display_actual_peak_luminance,
            ),
            (
                [
                    "mastering_display_actual_peak_luminance.num_rows",
                    "mastering_display_actual_peak_luminance.num_cols",
                ],
                &self.mastering_display_actual_peak_luminance,
            ),
        ] {
            if let Some(table) = table {
                for (field, side) in fields.into_iter().zip([table.num_rows, table.num_cols]) {
                    limit(
                        at,
                        field,
                        side.into(),
                        !rules.tables_of_at_least_two || side >= MIN_TABLE_SIDE,
                    );
                }
            }
        }
        let windows = self.windows.windows.iter().take(self.windows.count.into());
        for (index, window) in (0u8..).zip(windows.clone()) {
            let at = Some(index);
            if let Some(g) = window.geometry {
                let angle = g.rotation_angle;
                limit(
                    at,
                    "rotation_angle",
                    angle.into(),
                    angle <= MAX_ROTATION_ANGLE,
                );
                let internal = g.semimajor_axis_internal_ellipse;
                let external = g.semimajor_axis_external_ellipse;
                limit(
                    at,
                    "semimajor_axis_internal_ellipse",
                    internal.into(),
                    internal != 0,
                );
                limit(
                    at,
                    "semimajor_axis_external_ellipse",
                    external.into(),
                    external != 0 && external >= internal,
                );
                let minor = g.semiminor_axis_external_ellipse;
                limit(
                    at,
                    "semiminor_axis_external_ellipse",
                    minor.into(),
                    minor != 0,
                );
            }
            for value in window.maxscl {
                limit(at, "maxscl", value, value <= MAX_LINEAR_VALUE);
            }
            let average = window.average_maxrgb;
            limit(at, "average_maxrgb", average, average <= MAX_LINEAR_VALUE);
            let distribution = &window.distribution_maxrgb;
            limit(
                at,
                "distribution_maxrgb.count",
                distribution.count.into(),
                !counts_apply
                    || distribution.count == PERCENTILES_IN_VERSION_1
                    || (rules.ten_percentiles_in_version_1
                        && usize::from(distribution.count) == TEN_PERCENTAGES.len()),
            );
            let used = usize::from(distribution.count);
            if rules.only_recommended_percentages {
                // Neither implementation takes another number of them.
                limit(
                    at,
                    "distribution_maxrgb.count",
                    distribution.count.into(),
                    used == RECOMMENDED_PERCENTAGES.len() || used == TEN_PERCENTAGES.len(),
                );
                let recommended: &[u8] = if used == TEN_PERCENTAGES.len() {
                    &TEN_PERCENTAGES
                } else {
                    &RECOMMENDED_PERCENTAGES
                };
                for (&percentage, &expected) in
                    distribution.percentages.iter().take(used).zip(recommended)
                {
                    limit(
                        at,
                        "distribution_maxrgb.percentages",
                        percentage.into(),
                        percentage == expected,
                    );
                }
            }
            let mut previous = None;
            for &percentage in distribution.percentages.iter().take(used) {
                limit(
                    at,
                    "distribution_maxrgb.percentages",
                    percentage.into(),
                    percentage <= MAX_PERCENTAGE && previous.is_none_or(|p| p < percentage),
                );
                previous = Some(percentage);
            }
            for &value in distribution.percentiles.iter().take(used) {
                limit(
                    at,
                    "distribution_maxrgb.percentiles",
                    value,
                    value <= MAX_LINEAR_VALUE,
                );
            }
            let bright = window.fraction_bright_pixels;
            limit(
                at,
                "fraction_bright_pixels",
                bright.into(),
                bright <= MAX_BRIGHT_FRACTION
                    && (bright == 0 || !(version_1 && rules.zero_bright_fraction_in_version_1)),
            );
            if let Some(ref tone_mapping) = window.tone_mapping {
                let count = tone_mapping.bezier_curve_anchors.count;
                limit(
                    at,
                    "bezier_curve_anchors.count",
                    count.into(),
                    !counts_apply || count <= ANCHORS_IN_VERSION_1,
                );
                tone_mapped = true;
            }
        }
        limit(
            at,
            "targeted_system_display_maximum_luminance",
            luminance,
            !rules.zero_luminance_exactly_without_tone_mapping || (luminance != 0) == tone_mapped,
        );

        // Section 9.4.
        if version_1 {
            for (field, present) in [
                ("windows.count", self.windows.count > 1),
                (
                    "targeted_system_display_actual_peak_luminance",
                    self.targeted_system_display_actual_peak_luminance.is_some(),
                ),
                (
                    "mastering_display_actual_peak_luminance",
                    self.mastering_display_actual_peak_luminance.is_some(),
                ),
            ] {
                if present {
                    report(DynamicHdrWarning::NotAllowedInVersion { field }, None);
                }
            }
            for (index, window) in (0u8..).zip(windows) {
                if window.color_saturation_weight.is_some() {
                    let field = "color_saturation_weight";
                    report(
                        DynamicHdrWarning::NotAllowedInVersion { field },
                        Some(index),
                    );
                    break;
                }
            }
        }
    }

    fn decode_geometry(r: &mut BitReader<'_>) -> Result<WindowGeometry, DecodeError> {
        // Struct fields are evaluated in the order written, which is the wire's.
        Ok(WindowGeometry {
            upper_left_corner_x: r.read_u16(COORDINATE_BITS)?,
            upper_left_corner_y: r.read_u16(COORDINATE_BITS)?,
            lower_right_corner_x: r.read_u16(COORDINATE_BITS)?,
            lower_right_corner_y: r.read_u16(COORDINATE_BITS)?,
            center_of_ellipse_x: r.read_u16(COORDINATE_BITS)?,
            center_of_ellipse_y: r.read_u16(COORDINATE_BITS)?,
            rotation_angle: r.read_u8(ANGLE_BITS)?,
            semimajor_axis_internal_ellipse: r.read_u16(COORDINATE_BITS)?,
            semimajor_axis_external_ellipse: r.read_u16(COORDINATE_BITS)?,
            semiminor_axis_external_ellipse: r.read_u16(COORDINATE_BITS)?,
            overlap_process_option: r.read_bool()?,
        })
    }

    fn decode_statistics(
        r: &mut BitReader<'_>,
        window: &mut Hdr10PlusWindow,
    ) -> Result<(), DecodeError> {
        for value in &mut window.maxscl {
            *value = r.read_u32(LUMINANCE_BITS)?;
        }
        window.average_maxrgb = r.read_u32(LUMINANCE_BITS)?;
        let distribution = &mut window.distribution_maxrgb;
        distribution.count = r.read_u8(DISTRIBUTION_COUNT_BITS)?;
        for i in 0..usize::from(distribution.count) {
            distribution.percentages[i] = r.read_u8(PERCENTAGE_BITS)?;
            distribution.percentiles[i] = r.read_u32(LUMINANCE_BITS)?;
        }
        window.fraction_bright_pixels = r.read_u16(BRIGHT_FRACTION_BITS)?;
        Ok(())
    }

    fn decode_tone_mapping(r: &mut BitReader<'_>) -> Result<ToneMapping, DecodeError> {
        let knee_point = KneePoint {
            x: r.read_u16(KNEE_BITS)?,
            y: r.read_u16(KNEE_BITS)?,
        };
        let mut anchors = BezierAnchors {
            count: r.read_u8(ANCHOR_COUNT_BITS)?,
            ..Default::default()
        };
        for anchor in anchors.anchors.iter_mut().take(usize::from(anchors.count)) {
            *anchor = r.read_u16(ANCHOR_BITS)?;
        }
        Ok(ToneMapping {
            knee_point,
            bezier_curve_anchors: anchors,
        })
    }

    fn decode_saturation_weight(r: &mut BitReader<'_>) -> Result<Option<u8>, DecodeError> {
        Ok(if r.read_bool()? {
            Some(r.read_u8(SATURATION_WEIGHT_BITS)?)
        } else {
            None
        })
    }

    fn decode_actual_peak_luminance(
        r: &mut BitReader<'_>,
    ) -> Result<ActualPeakLuminance, DecodeError> {
        let num_rows = r.read_u8(TABLE_SIZE_BITS)?;
        let num_cols = r.read_u8(TABLE_SIZE_BITS)?;
        let mut entries = [[0u8; 25]; 25];
        // The 5-bit fields reach 31; reading fewer entries than declared would misalign
        // everything after the table.
        if usize::from(num_rows) > entries.len() || usize::from(num_cols) > entries.len() {
            return Err(DecodeError::MalformedPayload {
                fault: PayloadFault::TableTooLarge,
            });
        }
        for row in entries.iter_mut().take(usize::from(num_rows)) {
            for entry in row.iter_mut().take(usize::from(num_cols)) {
                *entry = r.read_u8(TABLE_ENTRY_BITS)?;
            }
        }
        Ok(ActualPeakLuminance {
            num_rows,
            num_cols,
            entries,
        })
    }

    // -----------------------------------------------------------------------
    // Encoding
    // -----------------------------------------------------------------------

    /// Write the metadata, in the layout most implementations use, to the start of `out`
    /// and return its length. [`MAX_METADATA_LEN`](super::MAX_METADATA_LEN) bytes always
    /// suffice.
    ///
    /// # Errors
    ///
    /// Returns [`EncodeError::FieldOutOfRange`] or [`EncodeError::DataBeyondCount`] for a
    /// value that cannot be written, among them window geometry or a saturation weight
    /// where the layout has no place for it;
    /// [`EncodeError::OutsideStandard`], unless the options allow it, for one that the
    /// standard or a rule of the options does not allow, which `decode` warns about; and
    /// [`EncodeError::BufferTooSmall`] when `out` cannot hold the metadata. Nothing is
    /// written then.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        self.encode_with(Hdr10PlusOptions::default(), out)
    }

    /// [`encode`](Self::encode), with the given options.
    ///
    /// # Errors
    ///
    /// As [`encode`](Self::encode).
    pub fn encode_with(
        &self,
        options: Hdr10PlusOptions,
        out: &mut [u8],
    ) -> Result<usize, EncodeError> {
        copy_metadata(self.encode_buffer(options)?, out)
    }

    /// The encoded bytes as `(buffer, length)`, or the first reason the value cannot be
    /// written.
    pub(crate) fn encode_buffer(
        &self,
        options: Hdr10PlusOptions,
    ) -> Result<([u8; MAX_DYNAMIC_HDR_PAYLOAD], usize), EncodeError> {
        let mut w = BitWriter::new();

        w.write_u8(self.itu_t_t35_country_code, 8);
        w.write_u16(self.terminal_provider_code, 16);
        w.write_u16(self.terminal_provider_oriented_code, 16);
        w.write_u8(self.application_identifier, 8);
        w.write_u8(self.application_version, 8);

        let count = usize::from(self.windows.count);
        if !(1..=self.windows.windows.len()).contains(&count) {
            return Err(EncodeError::FieldOutOfRange {
                field: "windows.count",
            });
        }
        let (windows, unused) = self.windows.windows.split_at(count);
        w.require_empty("windows", unused);
        w.write_u8(self.windows.count, WINDOW_COUNT_BITS);
        for (i, window) in windows.iter().enumerate() {
            let placed = options.has_geometry(i, self.application_version);
            if window.geometry.is_some() != placed {
                w.reject("windows.geometry");
            }
            if let Some(geometry) = window.geometry.filter(|_| placed) {
                Self::encode_geometry(&mut w, geometry);
            }
        }

        w.write_field(
            "targeted_system_display_maximum_luminance",
            self.targeted_system_display_maximum_luminance,
            TARGETED_LUMINANCE_BITS,
        );
        w.write_bool(self.targeted_system_display_actual_peak_luminance.is_some());
        if let Some(ref lum) = self.targeted_system_display_actual_peak_luminance {
            Self::encode_actual_peak_luminance(&mut w, lum);
        }

        for window in windows {
            Self::encode_statistics(&mut w, window);
        }

        w.write_bool(self.mastering_display_actual_peak_luminance.is_some());
        if let Some(ref lum) = self.mastering_display_actual_peak_luminance {
            Self::encode_actual_peak_luminance(&mut w, lum);
        }

        for (i, window) in windows.iter().enumerate() {
            w.write_bool(window.tone_mapping.is_some());
            if let Some(ref tone_mapping) = window.tone_mapping {
                Self::encode_tone_mapping(&mut w, tone_mapping);
            }
            match options.saturation_weight {
                SaturationWeightLayout::PerWindow => {
                    Self::encode_saturation_weight(&mut w, window.color_saturation_weight);
                }
                SaturationWeightLayout::PerMessage => {
                    if i > 0 && window.color_saturation_weight.is_some() {
                        w.reject("windows.color_saturation_weight");
                    }
                }
            }
        }
        if options.saturation_weight == SaturationWeightLayout::PerMessage {
            Self::encode_saturation_weight(&mut w, windows[0].color_saturation_weight);
        }

        // Last, so that what cannot be written at all is reported first.
        if options.limits == ValueLimits::Standard {
            let mut reject = |warning: DynamicHdrWarning, window| {
                w.refuse_outside(warning.field(), warning.value(), window);
            };
            Self::check_header(
                self.itu_t_t35_country_code,
                self.terminal_provider_code,
                self.terminal_provider_oriented_code,
                self.application_identifier,
                self.application_version,
                &mut |warning| reject(warning, None),
            );
            self.check_limits(options.rules, &mut reject);
        }

        match w.refusal() {
            Some(error) => Err(error),
            None => Ok(w.finish()),
        }
    }

    fn encode_geometry(w: &mut BitWriter, geometry: WindowGeometry) {
        w.write_u16(geometry.upper_left_corner_x, COORDINATE_BITS);
        w.write_u16(geometry.upper_left_corner_y, COORDINATE_BITS);
        w.write_u16(geometry.lower_right_corner_x, COORDINATE_BITS);
        w.write_u16(geometry.lower_right_corner_y, COORDINATE_BITS);
        w.write_u16(geometry.center_of_ellipse_x, COORDINATE_BITS);
        w.write_u16(geometry.center_of_ellipse_y, COORDINATE_BITS);
        w.write_u8(geometry.rotation_angle, ANGLE_BITS);
        w.write_u16(geometry.semimajor_axis_internal_ellipse, COORDINATE_BITS);
        w.write_u16(geometry.semimajor_axis_external_ellipse, COORDINATE_BITS);
        w.write_u16(geometry.semiminor_axis_external_ellipse, COORDINATE_BITS);
        w.write_bool(geometry.overlap_process_option);
    }

    fn encode_statistics(w: &mut BitWriter, window: &Hdr10PlusWindow) {
        for &value in &window.maxscl {
            w.write_field("maxscl", value, LUMINANCE_BITS);
        }
        w.write_field("average_maxrgb", window.average_maxrgb, LUMINANCE_BITS);
        let distribution = &window.distribution_maxrgb;
        let count = w.write_count(
            "distribution_maxrgb.count",
            distribution.count,
            DISTRIBUTION_COUNT_BITS,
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
                PERCENTAGE_BITS,
            );
            w.write_field(
                "distribution_maxrgb.percentiles",
                distribution.percentiles[i],
                LUMINANCE_BITS,
            );
        }
        w.write_field(
            "fraction_bright_pixels",
            window.fraction_bright_pixels.into(),
            BRIGHT_FRACTION_BITS,
        );
    }

    fn encode_tone_mapping(w: &mut BitWriter, tone_mapping: &ToneMapping) {
        w.write_field("knee_point.x", tone_mapping.knee_point.x.into(), KNEE_BITS);
        w.write_field("knee_point.y", tone_mapping.knee_point.y.into(), KNEE_BITS);
        let anchors = &tone_mapping.bezier_curve_anchors;
        let count = w.write_count(
            "bezier_curve_anchors.count",
            anchors.count,
            ANCHOR_COUNT_BITS,
            anchors.anchors.len(),
        );
        w.require_empty("bezier_curve_anchors.anchors", &anchors.anchors[count..]);
        for &anchor in &anchors.anchors[..count] {
            w.write_field("bezier_curve_anchors.anchors", anchor.into(), ANCHOR_BITS);
        }
    }

    fn encode_saturation_weight(w: &mut BitWriter, weight: Option<u8>) {
        w.write_bool(weight.is_some());
        if let Some(weight) = weight {
            w.write_field(
                "color_saturation_weight",
                weight.into(),
                SATURATION_WEIGHT_BITS,
            );
        }
    }

    fn encode_actual_peak_luminance(w: &mut BitWriter, lum: &ActualPeakLuminance) {
        let capacity = lum.entries.len();
        let rows = w.write_count(
            "actual_peak_luminance.num_rows",
            lum.num_rows,
            TABLE_SIZE_BITS,
            capacity,
        );
        let cols = w.write_count(
            "actual_peak_luminance.num_cols",
            lum.num_cols,
            TABLE_SIZE_BITS,
            capacity,
        );
        for row in &lum.entries[rows..] {
            w.require_empty("actual_peak_luminance.entries", row);
        }
        for row in &lum.entries[..rows] {
            w.require_empty("actual_peak_luminance.entries", &row[cols..]);
            for &entry in &row[..cols] {
                w.write_field(
                    "actual_peak_luminance.entries",
                    entry.into(),
                    TABLE_ENTRY_BITS,
                );
            }
        }
    }
}
