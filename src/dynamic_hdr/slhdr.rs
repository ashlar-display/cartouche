use super::{
    BitReader, BitWriter, MAX_DYNAMIC_HDR_PAYLOAD, SlHdrGamutMapping, SlHdrOptions, SlHdrRules,
    ValueLimits, copy_metadata, slhdr_gamut,
};
use crate::error::{DecodeError, EncodeError};
use crate::warn::DynamicHdrWarning;
/// `itu_t_t35_country_code` of SL-HDR information (ETSI TS 103 433-1 V1.4.1, clause
/// A.2.2.4).
pub const SLHDR_COUNTRY_CODE: u8 = 0xB5;
/// `terminal_provider_code` of SL-HDR information.
pub const SLHDR_PROVIDER_CODE: u16 = 0x003A;
/// `terminal_provider_oriented_code_message_idc` of SL-HDR information.
pub const SLHDR_MESSAGE_IDC: u8 = 0;

// ---------------------------------------------------------------------------
// SL-HDR metadata types (ETSI TS 103 433-1 Table A.1)
// ---------------------------------------------------------------------------

/// SL-HDR dynamic metadata (ETSI TS 103 433-1 Table A.1, format identifier
/// `0x02`).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct SlHdrMetadata {
    /// `itu_t_t35_country_code` (8 bits).
    pub itu_t_t35_country_code: u8,
    /// `terminal_provider_code` (16 bits).
    pub terminal_provider_code: u16,
    /// `terminal_provider_oriented_code_message_idc` (8 bits).
    pub terminal_provider_oriented_code_message_idc: u8,
    /// `sl_hdr_mode_value_minus1` (4 bits).
    pub sl_hdr_mode_value_minus1: u8,
    /// `sl_hdr_spec_major_version_idc` (4 bits).
    pub sl_hdr_spec_major_version_idc: u8,
    /// `sl_hdr_spec_minor_version_idc` (7 bits).
    pub sl_hdr_spec_minor_version_idc: u8,
    /// The parameter block. `None` when `sl_hdr_cancel_flag` is set: all
    /// SL-HDR parameters are cancelled.
    pub body: Option<SlHdrBody>,
}

impl Default for SlHdrMetadata {
    /// A message of version 1.1 that cancels the parameters before it: set
    /// [`body`](Self::body) to send some.
    fn default() -> Self {
        Self {
            itu_t_t35_country_code: SLHDR_COUNTRY_CODE,
            terminal_provider_code: SLHDR_PROVIDER_CODE,
            terminal_provider_oriented_code_message_idc: SLHDR_MESSAGE_IDC,
            sl_hdr_mode_value_minus1: 0,
            sl_hdr_spec_major_version_idc: 1,
            sl_hdr_spec_minor_version_idc: 1,
            body: None,
        }
    }
}

/// Main SL-HDR parameter block, present when `sl_hdr_cancel_flag` is not set.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct SlHdrBody {
    /// `sl_hdr_persistence_flag`. Not there with message idc 1.
    pub sl_hdr_persistence_flag: bool,
    /// The repetition period (17 bits) that a message with
    /// `terminal_provider_oriented_code_message_idc` 1 has in place of the persistence
    /// flag, and no other message has. ETSI TS 103 433-1 has no message idc 1: the layout
    /// is Amlogic's (`CoreELEC/common_drivers` 44c281f0, `amprime_sl.c:712-718`).
    #[cfg_attr(feature = "serde", serde(default))]
    pub repetition_period: u32,
    /// Present when `original_picture_info_present_flag` is set.
    pub original_picture_info: Option<SlHdrPictureInfo>,
    /// Present when `target_picture_info_present_flag` is set.
    pub target_picture_info: Option<SlHdrPictureInfo>,
    /// Present when `src_mdcv_info_present_flag` is set.
    pub src_mdcv_info: Option<SlHdrMdcvInfo>,
    /// `matrix_coefficient_value[0..4]` (4 × 16 bits).
    pub matrix_coefficient_values: [u16; 4],
    /// `chroma_to_luma_injection[0..2]` (2 × 16 bits).
    pub chroma_to_luma_injection: [u16; 2],
    /// `k_coefficient_value[0..3]` (3 × 8 bits).
    pub k_coefficient_values: [u8; 3],
    /// Mode-dependent payload data. Its variant is what `sl_hdr_payload_mode` says.
    pub payload: SlHdrPayload,
    /// The gamut mapping block: there when the target picture is BT.709 and the mastering
    /// display's gamut is wider. `encode` refuses one that does not follow that.
    pub gamut_mapping: Option<SlHdrGamutMapping>,
    /// Raw extension bytes, present when `sl_hdr_extension_present_flag` was
    /// set. Only retained in `alloc`/`std` builds.
    ///
    /// In bare `no_std` builds this field is absent: see
    /// [`extension_not_retained`](Self::extension_not_retained).
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub extension: Option<SlHdrExtension>,
    /// The message had an extension that was not kept, as `decode` leaves it in bare
    /// `no_std` builds. `encode` refuses the value while this is set, rather than write the
    /// message without it; clear it to do that.
    #[cfg_attr(feature = "serde", serde(default))]
    pub extension_not_retained: bool,
}

impl Default for SlHdrBody {
    /// Every optional part absent, and a mode-0 payload of zeros.
    fn default() -> Self {
        Self {
            sl_hdr_persistence_flag: false,
            repetition_period: 0,
            original_picture_info: None,
            target_picture_info: None,
            src_mdcv_info: None,
            matrix_coefficient_values: [0; 4],
            chroma_to_luma_injection: [0; 2],
            k_coefficient_values: [0; 3],
            payload: SlHdrPayload::Mode0(SlHdrMode0::default()),
            gamut_mapping: None,
            #[cfg(any(feature = "alloc", feature = "std"))]
            extension: None,
            extension_not_retained: false,
        }
    }
}

/// Picture colour and luminance info (original or target picture).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrPictureInfo {
    /// `*_picture_primaries` (8 bits).
    pub primaries: u8,
    /// `*_picture_max_luminance` (16 bits).
    pub max_luminance: u16,
    /// `*_picture_min_luminance` (16 bits).
    pub min_luminance: u16,
}

/// Source mastering display colour volume info.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrMdcvInfo {
    /// Chromaticity coordinates `[component][0=x, 1=y]` for 3 primaries
    /// (3 × 2 × 16 bits).
    pub primaries: [[u16; 2]; 3],
    /// `src_mdcv_ref_white_x` (16 bits).
    pub ref_white_x: u16,
    /// `src_mdcv_ref_white_y` (16 bits).
    pub ref_white_y: u16,
    /// `src_mdcv_max_mastering_luminance` (16 bits).
    pub max_mastering_luminance: u16,
    /// `src_mdcv_min_mastering_luminance` (16 bits).
    pub min_mastering_luminance: u16,
}

impl SlHdrMdcvInfo {
    /// The primaries and white point, in the order they are sent.
    /// `None` when they are all zero, which describes no display.
    fn display(&self) -> Option<[u16; 8]> {
        let [[x0, y0], [x1, y1], [x2, y2]] = self.primaries;
        let values = [x0, y0, x1, y1, x2, y2, self.ref_white_x, self.ref_white_y];
        (values != [0; 8]).then_some(values)
    }
}

/// Mode-dependent payload.
///
/// `Mode1` carries two 127-entry `u16` tables (approximately 1,000 bytes
/// total). Boxing would require `alloc`, so the data is stored inline in all
/// build configurations. Callers who decode mode-1 streams on stack-limited
/// targets should store the enclosing [`SlHdrMetadata`] in a `static` or
/// equivalent.
#[allow(clippy::large_enum_variant)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SlHdrPayload {
    /// `sl_hdr_payload_mode == 0`: tone-mapping tables.
    Mode0(SlHdrMode0),
    /// `sl_hdr_payload_mode == 1`: luminance/colour mapping tables.
    Mode1(SlHdrMode1),
    /// Any other `sl_hdr_payload_mode` value, as read. Its payload's length is unknown, so
    /// nothing from there on is read: the body has no gamut mapping block and no
    /// extension. `encode` refuses it.
    Unknown(u8),
}

/// `sl_hdr_payload_mode` of the tone-mapping tables.
const PAYLOAD_MODE_TONE_MAPPING: u8 = 0;
/// `sl_hdr_payload_mode` of the luminance/colour mapping tables.
const PAYLOAD_MODE_LUMINANCE_MAPPING: u8 = 1;

// What ETSI TS 103 433-1 V1.4.1 allows (clause A.2.2.4), below what the fields hold.
const MAX_MODE_VALUE_MINUS1: u8 = 2;
const MAX_MATRIX_COEFFICIENT: u16 = 1023;
const MAX_INJECTION: u16 = 8191;
/// k0 and k1; k2 takes its whole byte.
const MAX_K: [u8; 2] = [63, 127];
const MAX_LUMINANCE_MAPPING_X: u16 = 8192;
const MAX_LUMINANCE_MAPPING_Y: u16 = 8191;
const MAX_COLOUR_CORRECTION_X: u16 = 2048;
const MAX_COLOUR_CORRECTION_Y: u16 = 2047;
/// In cd/m².
const MIN_MASTERING_MAXIMUM: u16 = 125;

// Rules of the Amlogic receiver; see `SlHdrRules`.
const AMLOGIC_MESSAGE_IDC: u8 = 1;
/// The width of the repetition period in a message with that idc.
const AMLOGIC_REPETITION_PERIOD_BITS: u8 = 17;

/// Whether the original picture info comes straight after its flag: see
/// [`SlHdrOptions::original_picture_info_follows_its_flag`].
fn original_picture_info_follows_its_flag(message_idc: u8, options: SlHdrOptions) -> bool {
    message_idc == AMLOGIC_MESSAGE_IDC || options.original_picture_info_follows_its_flag
}
const AMLOGIC_MAX_MODE_VALUE_MINUS1: u8 = 1;
const AMLOGIC_CURVE_POINTS: u8 = 65;
/// In cd/m²; the minimum is 0.
const AMLOGIC_TARGET_MAXIMUM: u16 = 100;
/// BT.709, BT.2020 and P3-D65; a target picture is one of the first two.
const ORIGINAL_PRIMARIES: [u8; 3] = [1, 9, 12];
const TARGET_PRIMARIES: [u8; 2] = [1, 9];
const MAX_FINE_TUNING_POINTS: u8 = 10;
const MAX_SATURATION_GAIN_POINTS: u8 = 6;
const MAX_CURVE_POINTS: u8 = 65;

impl SlHdrBody {
    /// `limit` is told each value, and whether it is allowed.
    fn check_limits(&self, rules: SlHdrRules, limit: &mut dyn FnMut(&'static str, u32, bool)) {
        if rules.target_of_100_and_0 {
            if let Some(ref target) = self.target_picture_info {
                let maximum = target.max_luminance;
                limit(
                    "target_picture_max_luminance",
                    maximum.into(),
                    maximum == AMLOGIC_TARGET_MAXIMUM,
                );
                let minimum = target.min_luminance;
                limit("target_picture_min_luminance", minimum.into(), minimum == 0);
            }
        }
        if rules.curves_of_65_points {
            if let SlHdrPayload::Mode1(ref mode1) = self.payload {
                for (field, count) in [
                    ("luminance_mapping.count", mode1.luminance_mapping.count),
                    ("colour_correction.count", mode1.colour_correction.count),
                ] {
                    limit(field, count.into(), count == AMLOGIC_CURVE_POINTS);
                }
            }
        }
        for (field, info, allowed) in [
            (
                "original_picture_primaries",
                &self.original_picture_info,
                &ORIGINAL_PRIMARIES[..],
            ),
            (
                "target_picture_primaries",
                &self.target_picture_info,
                &TARGET_PRIMARIES[..],
            ),
        ] {
            if let Some(info) = info {
                let primaries = info.primaries;
                limit(field, primaries.into(), allowed.contains(&primaries));
            }
        }
        if let Some(ref mdcv) = self.src_mdcv_info {
            let maximum = mdcv.max_mastering_luminance;
            limit(
                "src_mdcv_max_mastering_luminance",
                maximum.into(),
                maximum >= MIN_MASTERING_MAXIMUM,
            );
        }
        for value in self.matrix_coefficient_values {
            limit(
                "matrix_coefficient_value",
                value.into(),
                value <= MAX_MATRIX_COEFFICIENT,
            );
        }
        for value in self.chroma_to_luma_injection {
            limit(
                "chroma_to_luma_injection",
                value.into(),
                value <= MAX_INJECTION,
            );
        }
        for (value, max) in self.k_coefficient_values.into_iter().zip(MAX_K) {
            limit("k_coefficient_value", value.into(), value <= max);
        }
        match &self.payload {
            SlHdrPayload::Mode0(m) => {
                for (field, count, max) in [
                    (
                        "tone_mapping_output_fine_tuning.count",
                        m.tone_mapping_output_fine_tuning.count,
                        MAX_FINE_TUNING_POINTS,
                    ),
                    (
                        "saturation_gain.count",
                        m.saturation_gain.count,
                        MAX_SATURATION_GAIN_POINTS,
                    ),
                ] {
                    limit(field, count.into(), count <= max);
                }
            }
            SlHdrPayload::Mode1(m) => {
                m.luminance_mapping.check_limits(
                    [
                        "luminance_mapping.count",
                        "luminance_mapping.x",
                        "luminance_mapping.y",
                    ],
                    [MAX_LUMINANCE_MAPPING_X, MAX_LUMINANCE_MAPPING_Y],
                    limit,
                );
                m.colour_correction.check_limits(
                    [
                        "colour_correction.count",
                        "colour_correction.x",
                        "colour_correction.y",
                    ],
                    [MAX_COLOUR_CORRECTION_X, MAX_COLOUR_CORRECTION_Y],
                    limit,
                );
            }
            SlHdrPayload::Unknown(_) => {}
        }
    }
}

impl SlHdrTable127 {
    /// `fields` name the count, X and Y; `max` bounds X and Y.
    fn check_limits(
        &self,
        fields: [&'static str; 3],
        max: [u16; 2],
        limit: &mut dyn FnMut(&'static str, u32, bool),
    ) {
        limit(fields[0], self.count.into(), self.count <= MAX_CURVE_POINTS);
        let used = usize::from(self.count);
        for &x in self.x.iter().flatten().take(used) {
            limit(fields[1], x.into(), x <= max[0]);
        }
        for &y in self.y.iter().take(used) {
            limit(fields[2], y.into(), y <= max[1]);
        }
    }
}

impl SlHdrPayload {
    /// The `sl_hdr_payload_mode` written for this payload.
    fn mode(&self) -> u8 {
        match self {
            Self::Mode0(_) => PAYLOAD_MODE_TONE_MAPPING,
            Self::Mode1(_) => PAYLOAD_MODE_LUMINANCE_MAPPING,
            Self::Unknown(mode) => *mode,
        }
    }
}

/// Tone-mapping payload (`sl_hdr_payload_mode == 0`).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrMode0 {
    /// `tone_mapping_input_signal_black_level_offset` (8 bits).
    pub tone_mapping_input_signal_black_level_offset: u8,
    /// `tone_mapping_input_signal_white_level_offset` (8 bits).
    pub tone_mapping_input_signal_white_level_offset: u8,
    /// `shadow_gain_control` (8 bits).
    pub shadow_gain_control: u8,
    /// `highlight_gain_control` (8 bits).
    pub highlight_gain_control: u8,
    /// `mid_tone_width_adjustment_factor` (8 bits).
    pub mid_tone_width_adjustment_factor: u8,
    /// `tone_mapping_output_fine_tuning` table (up to 10 entries).
    pub tone_mapping_output_fine_tuning: SlHdrTable15,
    /// `saturation_gain` table (up to 6 entries).
    pub saturation_gain: SlHdrTable15,
}

/// Luminance/colour mapping payload (`sl_hdr_payload_mode == 1`).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
// Data naming a field this type no longer has is refused, not read with that field dropped.
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct SlHdrMode1 {
    /// Luminance mapping table (up to 65 entries).
    pub luminance_mapping: SlHdrTable127,
    /// Colour correction table (up to 65 entries).
    pub colour_correction: SlHdrTable127,
}

/// A table of up to 15 (x, y) byte pairs.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrTable15 {
    /// Number of valid entries (up to 15).
    pub count: u8,
    /// X values; `encode` refuses anything
    /// but the default past `x[..count]`.
    pub x: [u8; 15],
    /// Y values; `encode` refuses anything
    /// but the default past `y[..count]`.
    pub y: [u8; 15],
}

/// A table of up to 127 (x, y) u16 pairs.
///
/// X values are absent from the bitstream, and `x` is `None`, when the table is sampled
/// uniformly (`lm_uniform_sampling_flag` or `cc_uniform_sampling_flag` set).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SlHdrTable127 {
    /// Number of valid entries (up to 127).
    pub count: u8,
    /// X values; `encode` refuses anything
    /// but the default past `x[..count]`. `None` for uniform sampling.
    pub x: Option<[u16; 127]>,
    /// Y values; `encode` refuses anything
    /// but the default past `y[..count]`.
    pub y: [u16; 127],
}

impl Default for SlHdrTable127 {
    fn default() -> Self {
        Self {
            count: 0,
            x: None,
            y: [0u16; 127],
        }
    }
}

/// Raw extension data from `sl_hdr_extension_*` fields.
#[cfg(any(feature = "alloc", feature = "std"))]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrExtension {
    /// `sl_hdr_extension_6bits` (6 bits).
    pub extension_6bits: u8,
    /// Raw `sl_hdr_extension_data_byte` bytes.
    pub data: alloc::vec::Vec<u8>,
}

impl SlHdrMetadata {
    /// Parse an SL-HDR metadata payload (ETSI TS 103 433-1 V1.4.1, clause A.2.2.2).
    ///
    /// `push_warning` is called for each non-fatal anomaly: a header that is not SL-HDR's,
    /// an unknown mode, a value out of its range, or a mastering gamut that had to be
    /// assumed.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::MalformedPayload`] if the payload is too short.
    pub fn decode(
        payload: &[u8],
        push_warning: &mut impl FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        Self::decode_with(payload, SlHdrOptions::default(), push_warning)
    }

    /// [`decode`](Self::decode), with what the caller knows about the content.
    ///
    /// # Errors
    ///
    /// As [`decode`](Self::decode).
    pub fn decode_with(
        payload: &[u8],
        options: SlHdrOptions,
        push_warning: &mut impl FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        Self::decode_payload(payload, options, push_warning)
    }

    /// [`decode_with`](Self::decode_with), compiled once however many kinds of
    /// `push_warning` there are.
    fn decode_payload(
        payload: &[u8],
        options: SlHdrOptions,
        push_warning: &mut dyn FnMut(DynamicHdrWarning),
    ) -> Result<Self, DecodeError> {
        let mut r = BitReader::new(payload);

        let itu_t_t35_country_code = r.read_u8(8)?;
        let terminal_provider_code = r.read_u16(16)?;
        let terminal_provider_oriented_code_message_idc = r.read_u8(8)?;
        Self::check_header(
            itu_t_t35_country_code,
            terminal_provider_code,
            terminal_provider_oriented_code_message_idc,
            options.rules,
            push_warning,
        );
        let sl_hdr_mode_value_minus1 = r.read_u8(4)?;
        let sl_hdr_spec_major_version_idc = r.read_u8(4)?;
        let sl_hdr_spec_minor_version_idc = r.read_u8(7)?;
        // sl_hdr_cancel_flag
        let body = if r.read_bool()? {
            None
        } else {
            let idc = terminal_provider_oriented_code_message_idc;
            Some(Self::decode_body(&mut r, idc, options, push_warning)?)
        };
        // After an unknown payload nothing is read, which has its own warning.
        if !matches!(
            body,
            Some(SlHdrBody {
                payload: SlHdrPayload::Unknown(_),
                ..
            })
        ) {
            r.warn_unread(push_warning);
        }

        let metadata = SlHdrMetadata {
            itu_t_t35_country_code,
            terminal_provider_code,
            terminal_provider_oriented_code_message_idc,
            sl_hdr_mode_value_minus1,
            sl_hdr_spec_major_version_idc,
            sl_hdr_spec_minor_version_idc,
            body,
        };
        metadata.check_limits(options.rules, push_warning);
        Ok(metadata)
    }

    /// Report a header that is not SL-HDR's. A decoder does this as soon as it has read
    /// it, so that it is heard when what follows cannot be parsed.
    fn check_header(
        itu_t_t35_country_code: u8,
        terminal_provider_code: u16,
        terminal_provider_oriented_code_message_idc: u8,
        rules: SlHdrRules,
        report: &mut dyn FnMut(DynamicHdrWarning),
    ) {
        let message_idc = if rules.message_idc_1
            && terminal_provider_oriented_code_message_idc == AMLOGIC_MESSAGE_IDC
        {
            AMLOGIC_MESSAGE_IDC
        } else {
            SLHDR_MESSAGE_IDC
        };
        for (field, found, expected) in [
            (
                "itu_t_t35_country_code",
                itu_t_t35_country_code.into(),
                SLHDR_COUNTRY_CODE.into(),
            ),
            (
                "terminal_provider_code",
                terminal_provider_code,
                SLHDR_PROVIDER_CODE,
            ),
            (
                "terminal_provider_oriented_code_message_idc",
                terminal_provider_oriented_code_message_idc.into(),
                message_idc.into(),
            ),
        ] {
            if found != expected {
                report(DynamicHdrWarning::UnexpectedHeader { field, found });
            }
        }
    }

    /// Report each value that ETSI TS 103 433-1 does not allow. With `check_header`, what a
    /// decoder warns about and an encoder refuses. The gamut mapping block's modes are
    /// checked where they are read and written.
    fn check_limits(&self, rules: SlHdrRules, report: &mut dyn FnMut(DynamicHdrWarning)) {
        if let Some(ref body) = self.body {
            if rules.picture_and_display_info_required {
                if body.target_picture_info.is_none() {
                    report(DynamicHdrWarning::Required {
                        field: "target_picture_info",
                    });
                }
                if body.src_mdcv_info.is_none() {
                    report(DynamicHdrWarning::Required {
                        field: "src_mdcv_info",
                    });
                }
            }
        }
        let mut limit = |field, value: u32, ok: bool| {
            if !ok {
                report(DynamicHdrWarning::ValueOutOfRange { field, value });
            }
        };
        let mode = self.sl_hdr_mode_value_minus1;
        limit(
            "sl_hdr_mode_value_minus1",
            mode.into(),
            mode <= MAX_MODE_VALUE_MINUS1
                && (!rules.mode_value_of_0_or_1 || mode <= AMLOGIC_MAX_MODE_VALUE_MINUS1),
        );
        if let Some(ref body) = self.body {
            body.check_limits(rules, &mut limit);
        }
    }

    fn decode_picture_info(r: &mut BitReader<'_>) -> Result<SlHdrPictureInfo, DecodeError> {
        Ok(SlHdrPictureInfo {
            primaries: r.read_u8(8)?,
            max_luminance: r.read_u16(16)?,
            min_luminance: r.read_u16(16)?,
        })
    }

    fn encode_picture_info(w: &mut BitWriter, info: &SlHdrPictureInfo) {
        w.write_u8(info.primaries, 8);
        w.write_u16(info.max_luminance, 16);
        w.write_u16(info.min_luminance, 16);
    }

    fn decode_body(
        r: &mut BitReader<'_>,
        message_idc: u8,
        options: SlHdrOptions,
        push_warning: &mut dyn FnMut(DynamicHdrWarning),
    ) -> Result<SlHdrBody, DecodeError> {
        // The layout follows the message idc, whatever the rules say of it.
        let (sl_hdr_persistence_flag, repetition_period) = if message_idc == AMLOGIC_MESSAGE_IDC {
            (false, r.read_u32(AMLOGIC_REPETITION_PERIOD_BITS)?)
        } else {
            (r.read_bool()?, 0)
        };
        let original_picture_info_present_flag = r.read_bool()?;
        let inline = original_picture_info_follows_its_flag(message_idc, options);
        let mut original_picture_info = None;
        if inline && original_picture_info_present_flag {
            original_picture_info = Some(Self::decode_picture_info(r)?);
        }
        let target_picture_info_present_flag = r.read_bool()?;
        let src_mdcv_info_present_flag = r.read_bool()?;
        let sl_hdr_extension_present_flag = r.read_bool()?;
        let sl_hdr_payload_mode = r.read_u8(3)?;

        if !inline && original_picture_info_present_flag {
            original_picture_info = Some(Self::decode_picture_info(r)?);
        }

        let target_picture_info = if target_picture_info_present_flag {
            Some(Self::decode_picture_info(r)?)
        } else {
            None
        };

        let src_mdcv_info = if src_mdcv_info_present_flag {
            let mut primaries = [[0u16; 2]; 3];
            for component in primaries.iter_mut() {
                component[0] = r.read_u16(16)?; // x
                component[1] = r.read_u16(16)?; // y
            }
            Some(SlHdrMdcvInfo {
                primaries,
                ref_white_x: r.read_u16(16)?,
                ref_white_y: r.read_u16(16)?,
                max_mastering_luminance: r.read_u16(16)?,
                min_mastering_luminance: r.read_u16(16)?,
            })
        } else {
            None
        };

        let mut matrix_coefficient_values = [0u16; 4];
        for v in matrix_coefficient_values.iter_mut() {
            *v = r.read_u16(16)?;
        }
        let mut chroma_to_luma_injection = [0u16; 2];
        for v in chroma_to_luma_injection.iter_mut() {
            *v = r.read_u16(16)?;
        }
        let mut k_coefficient_values = [0u8; 3];
        for v in k_coefficient_values.iter_mut() {
            *v = r.read_u8(8)?;
        }

        let payload = match sl_hdr_payload_mode {
            PAYLOAD_MODE_TONE_MAPPING => SlHdrPayload::Mode0(Self::decode_mode0(r)?),
            PAYLOAD_MODE_LUMINANCE_MAPPING => SlHdrPayload::Mode1(Self::decode_mode1(r)?),
            other => {
                push_warning(DynamicHdrWarning::UnknownEnumValue {
                    field: "sl_hdr_payload_mode",
                    raw: other,
                });
                SlHdrPayload::Unknown(other)
            }
        };

        // Where an unknown payload ends cannot be told, so what follows it cannot be found.
        let known = !matches!(payload, SlHdrPayload::Unknown(_));
        if !known {
            push_warning(DynamicHdrWarning::DataNotRetained { field: "payload" });
        }

        let has_block = known
            && slhdr_gamut::has_gamut_mapping(
                target_picture_info.as_ref().map(|info| info.primaries),
                src_mdcv_info.as_ref().and_then(SlHdrMdcvInfo::display),
                options,
            )
            .unwrap_or_else(|| {
                push_warning(DynamicHdrWarning::MasteringGamutAssumed);
                // Taken as wide, unless the message ends here.
                sl_hdr_extension_present_flag || r.remaining_bits() >= 8
            });
        let gamut_mapping = if has_block {
            Some(slhdr_gamut::decode(r, push_warning)?)
        } else {
            None
        };

        #[cfg(any(feature = "alloc", feature = "std"))]
        let extension = if known && sl_hdr_extension_present_flag {
            let extension_6bits = r.read_u8(6)?;
            let length = r.read_u16(10)? as usize;
            let mut data = alloc::vec::Vec::with_capacity(length);
            for _ in 0..length {
                data.push(r.read_u8(8)?);
            }
            Some(SlHdrExtension {
                extension_6bits,
                data,
            })
        } else {
            None
        };
        // In bare no_std builds extension data is consumed and discarded: it cannot be
        // retained without heap allocation. The value says so.
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        if known && sl_hdr_extension_present_flag {
            let _ext_6bits = r.read_u8(6)?;
            let length = r.read_u16(10)? as usize;
            for _ in 0..length {
                r.read_u8(8)?;
            }
            push_warning(DynamicHdrWarning::DataNotRetained { field: "extension" });
        }

        Ok(SlHdrBody {
            sl_hdr_persistence_flag,
            repetition_period,
            original_picture_info,
            target_picture_info,
            src_mdcv_info,
            matrix_coefficient_values,
            chroma_to_luma_injection,
            k_coefficient_values,
            payload,
            gamut_mapping,
            #[cfg(any(feature = "alloc", feature = "std"))]
            extension,
            extension_not_retained: cfg!(not(any(feature = "alloc", feature = "std")))
                && known
                && sl_hdr_extension_present_flag,
        })
    }

    fn decode_mode0(r: &mut BitReader<'_>) -> Result<SlHdrMode0, DecodeError> {
        let tone_mapping_input_signal_black_level_offset = r.read_u8(8)?;
        let tone_mapping_input_signal_white_level_offset = r.read_u8(8)?;
        let shadow_gain_control = r.read_u8(8)?;
        let highlight_gain_control = r.read_u8(8)?;
        let mid_tone_width_adjustment_factor = r.read_u8(8)?;

        let ftm_count = r.read_u8(4)?;
        let sg_count = r.read_u8(4)?;
        let mut tone_mapping_output_fine_tuning = SlHdrTable15 {
            count: ftm_count,
            ..Default::default()
        };
        for i in 0..ftm_count as usize {
            tone_mapping_output_fine_tuning.x[i] = r.read_u8(8)?;
            tone_mapping_output_fine_tuning.y[i] = r.read_u8(8)?;
        }
        let mut saturation_gain = SlHdrTable15 {
            count: sg_count,
            ..Default::default()
        };
        for i in 0..sg_count as usize {
            saturation_gain.x[i] = r.read_u8(8)?;
            saturation_gain.y[i] = r.read_u8(8)?;
        }

        Ok(SlHdrMode0 {
            tone_mapping_input_signal_black_level_offset,
            tone_mapping_input_signal_white_level_offset,
            shadow_gain_control,
            highlight_gain_control,
            mid_tone_width_adjustment_factor,
            tone_mapping_output_fine_tuning,
            saturation_gain,
        })
    }

    fn decode_mode1(r: &mut BitReader<'_>) -> Result<SlHdrMode1, DecodeError> {
        let luminance_mapping = Self::decode_table127(r)?;
        let colour_correction = Self::decode_table127(r)?;

        Ok(SlHdrMode1 {
            luminance_mapping,
            colour_correction,
        })
    }

    /// One mode-1 table: its uniform sampling flag, its count and its entries.
    fn decode_table127(r: &mut BitReader<'_>) -> Result<SlHdrTable127, DecodeError> {
        let uniform_sampling_flag = r.read_bool()?;
        let count = r.read_u8(7)?;
        let mut x = [0u16; 127];
        let mut y = [0u16; 127];
        for i in 0..count as usize {
            if !uniform_sampling_flag {
                x[i] = r.read_u16(16)?;
            }
            y[i] = r.read_u16(16)?;
        }
        Ok(SlHdrTable127 {
            count,
            x: (!uniform_sampling_flag).then_some(x),
            y,
        })
    }

    /// Write the metadata to the start of `out` and return its length.
    /// [`MAX_METADATA_LEN`](super::MAX_METADATA_LEN) bytes always suffice.
    ///
    /// # Errors
    ///
    /// Returns [`EncodeError::FieldOutOfRange`] or [`EncodeError::DataBeyondCount`] for a
    /// value that cannot be written;
    /// [`EncodeError::OutsideStandard`], unless the options allow it, for one that the
    /// standard or a rule of the options does not allow, which `decode` warns about; and
    /// [`EncodeError::BufferTooSmall`] when `out` cannot hold the metadata. Nothing is
    /// written then.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, EncodeError> {
        self.encode_with(SlHdrOptions::default(), out)
    }

    /// [`encode`](Self::encode), with what the caller knows about the content.
    ///
    /// # Errors
    ///
    /// As [`encode`](Self::encode).
    pub fn encode_with(&self, options: SlHdrOptions, out: &mut [u8]) -> Result<usize, EncodeError> {
        copy_metadata(self.encode_buffer(options)?, out)
    }

    /// Serialize this metadata to a byte buffer using `BitWriter`.
    ///
    /// Returns `(buf, len)` — the populated prefix of `buf` — or the first reason the
    /// value cannot be written.
    pub(crate) fn encode_buffer(
        &self,
        options: SlHdrOptions,
    ) -> Result<([u8; MAX_DYNAMIC_HDR_PAYLOAD], usize), EncodeError> {
        let mut w = BitWriter::new();

        w.write_u8(self.itu_t_t35_country_code, 8);
        w.write_u16(self.terminal_provider_code, 16);
        w.write_u8(self.terminal_provider_oriented_code_message_idc, 8);
        w.write_field(
            "sl_hdr_mode_value_minus1",
            self.sl_hdr_mode_value_minus1.into(),
            4,
        );
        w.write_field(
            "sl_hdr_spec_major_version_idc",
            self.sl_hdr_spec_major_version_idc.into(),
            4,
        );
        w.write_field(
            "sl_hdr_spec_minor_version_idc",
            self.sl_hdr_spec_minor_version_idc.into(),
            7,
        );
        w.write_bool(self.body.is_none()); // sl_hdr_cancel_flag

        if let Some(ref body) = self.body {
            let idc = self.terminal_provider_oriented_code_message_idc;
            Self::encode_body(&mut w, body, idc, options);
        }

        if options.limits == ValueLimits::Standard {
            let mut reject = |warning: DynamicHdrWarning| {
                w.refuse_outside(warning.field(), warning.value(), None);
            };
            Self::check_header(
                self.itu_t_t35_country_code,
                self.terminal_provider_code,
                self.terminal_provider_oriented_code_message_idc,
                options.rules,
                &mut reject,
            );
            self.check_limits(options.rules, &mut reject);
        }

        match w.refusal() {
            Some(error) => Err(error),
            None => Ok(w.finish()),
        }
    }

    fn encode_body(w: &mut BitWriter, body: &SlHdrBody, message_idc: u8, options: SlHdrOptions) {
        if message_idc == AMLOGIC_MESSAGE_IDC {
            if body.sl_hdr_persistence_flag {
                w.reject("sl_hdr_persistence_flag");
            }
            w.write_field(
                "sl_hdr_repetition_period",
                body.repetition_period,
                AMLOGIC_REPETITION_PERIOD_BITS,
            );
        } else {
            if body.repetition_period != 0 {
                w.reject("sl_hdr_repetition_period");
            }
            w.write_bool(body.sl_hdr_persistence_flag);
        }
        w.write_bool(body.original_picture_info.is_some());
        let inline = original_picture_info_follows_its_flag(message_idc, options);
        if let (true, Some(info)) = (inline, &body.original_picture_info) {
            Self::encode_picture_info(w, info);
        }
        w.write_bool(body.target_picture_info.is_some());
        w.write_bool(body.src_mdcv_info.is_some());
        #[cfg(any(feature = "alloc", feature = "std"))]
        w.write_bool(body.extension.is_some());
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        w.write_bool(false); // no extension storage in bare no_std
        if body.extension_not_retained {
            w.reject("extension");
        }
        // An unknown payload was not read, so there is nothing to write for it.
        if let SlHdrPayload::Unknown(_) = body.payload {
            w.reject("sl_hdr_payload_mode");
        }
        w.write_field("sl_hdr_payload_mode", body.payload.mode().into(), 3);

        if let (false, Some(info)) = (inline, &body.original_picture_info) {
            Self::encode_picture_info(w, info);
        }
        if let Some(ref info) = body.target_picture_info {
            Self::encode_picture_info(w, info);
        }
        if let Some(ref mdcv) = body.src_mdcv_info {
            for component in mdcv.primaries.iter() {
                w.write_u16(component[0], 16);
                w.write_u16(component[1], 16);
            }
            w.write_u16(mdcv.ref_white_x, 16);
            w.write_u16(mdcv.ref_white_y, 16);
            w.write_u16(mdcv.max_mastering_luminance, 16);
            w.write_u16(mdcv.min_mastering_luminance, 16);
        }

        for &v in body.matrix_coefficient_values.iter() {
            w.write_u16(v, 16);
        }
        for &v in body.chroma_to_luma_injection.iter() {
            w.write_u16(v, 16);
        }
        for &v in body.k_coefficient_values.iter() {
            w.write_u8(v, 8);
        }

        match &body.payload {
            SlHdrPayload::Mode0(m) => Self::encode_mode0(w, m),
            SlHdrPayload::Mode1(m) => Self::encode_mode1(w, m),
            SlHdrPayload::Unknown(_) => {}
        }

        let expected = slhdr_gamut::has_gamut_mapping(
            body.target_picture_info.as_ref().map(|info| info.primaries),
            body.src_mdcv_info.as_ref().and_then(SlHdrMdcvInfo::display),
            options,
        );
        #[cfg(any(feature = "alloc", feature = "std"))]
        let extended = body.extension.is_some();
        #[cfg(not(any(feature = "alloc", feature = "std")))]
        let extended = false;
        let present = body.gamut_mapping.is_some();
        // Unstated, a message without a block reads back only if nothing follows it.
        if expected.map_or(!present && extended, |expected| present != expected) {
            w.reject("gamut_mapping");
        }
        if let Some(ref block) = body.gamut_mapping {
            slhdr_gamut::encode(w, block, options.limits);
        }

        #[cfg(any(feature = "alloc", feature = "std"))]
        if let Some(ref ext) = body.extension {
            w.write_field("extension_6bits", ext.extension_6bits.into(), 6);
            // A 10-bit length. Longer data is not written: it would overrun the buffer.
            let length = u32::try_from(ext.data.len()).unwrap_or(u32::MAX);
            w.write_field("extension.data", length, 10);
            let fits = length >> 10 == 0;
            for &byte in ext.data.iter().filter(|_| fits) {
                w.write_u8(byte, 8);
            }
        }
    }

    fn encode_mode0(w: &mut BitWriter, m: &SlHdrMode0) {
        w.write_u8(m.tone_mapping_input_signal_black_level_offset, 8);
        w.write_u8(m.tone_mapping_input_signal_white_level_offset, 8);
        w.write_u8(m.shadow_gain_control, 8);
        w.write_u8(m.highlight_gain_control, 8);
        w.write_u8(m.mid_tone_width_adjustment_factor, 8);
        let tuning = &m.tone_mapping_output_fine_tuning;
        let tuning_count = w.write_count(
            "tone_mapping_output_fine_tuning.count",
            tuning.count,
            4,
            tuning.x.len(),
        );
        let gain = &m.saturation_gain;
        let gain_count = w.write_count("saturation_gain.count", gain.count, 4, gain.x.len());
        w.require_empty(
            "tone_mapping_output_fine_tuning.x",
            &tuning.x[tuning_count..],
        );
        w.require_empty(
            "tone_mapping_output_fine_tuning.y",
            &tuning.y[tuning_count..],
        );
        w.require_empty("saturation_gain.x", &gain.x[gain_count..]);
        w.require_empty("saturation_gain.y", &gain.y[gain_count..]);
        for i in 0..tuning_count {
            w.write_u8(m.tone_mapping_output_fine_tuning.x[i], 8);
            w.write_u8(m.tone_mapping_output_fine_tuning.y[i], 8);
        }
        for i in 0..gain_count {
            w.write_u8(m.saturation_gain.x[i], 8);
            w.write_u8(m.saturation_gain.y[i], 8);
        }
    }

    fn encode_mode1(w: &mut BitWriter, m: &SlHdrMode1) {
        Self::encode_table127(w, "luminance_mapping.count", &m.luminance_mapping);
        Self::encode_table127(w, "colour_correction.count", &m.colour_correction);
    }

    fn encode_table127(w: &mut BitWriter, field: &'static str, table: &SlHdrTable127) {
        w.write_bool(table.x.is_none()); // uniform sampling flag
        let count = w.write_count(field, table.count, 7, table.y.len());
        if let Some(ref x) = table.x {
            w.require_empty("table.x", &x[count..]);
        }
        w.require_empty("table.y", &table.y[count..]);
        for i in 0..count {
            if let Some(ref x) = table.x {
                w.write_u16(x[i], 16);
            }
            w.write_u16(table.y[i], 16);
        }
    }
}

// ---------------------------------------------------------------------------
// Manual serde impl for SlHdrTable127
//
// serde's derive supports arrays only up to 32 elements; `[u16; 127]` requires
// a hand-written impl.  The format serialises only the `count` valid entries
// (not all 127 slots), which is both smaller and more meaningful.
// ---------------------------------------------------------------------------
#[cfg(feature = "serde")]
const _: () = {
    use serde::de::{self, MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeStruct;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    impl Serialize for SlHdrTable127 {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            // Only the `count` entries are written, so anything else would be lost.
            let n = self.count as usize;
            let past_count = |values: &[u16]| values.iter().skip(n).any(|&v| v != 0);
            if n > self.y.len()
                || past_count(&self.y)
                || self.x.as_ref().is_some_and(|x| past_count(x))
            {
                return Err(serde::ser::Error::custom(
                    "SlHdrTable127: count exceeds the table, or entries lie past it",
                ));
            }
            let mut st = s.serialize_struct("SlHdrTable127", 3)?;
            st.serialize_field("count", &self.count)?;
            st.serialize_field("x", &self.x.as_ref().map(|x| &x[..n]))?;
            st.serialize_field("y", &&self.y[..n])?;
            st.end()
        }
    }

    impl<'de> Deserialize<'de> for SlHdrTable127 {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            #[derive(serde::Deserialize)]
            #[serde(field_identifier, rename_all = "lowercase")]
            enum Field {
                Count,
                X,
                Y,
            }

            /// Deserialise a sequence of up to 127 `u16` values into a
            /// fixed-size `[u16; 127]` array without heap allocation.
            struct Arr127(pub [u16; 127]);
            impl<'de> Deserialize<'de> for Arr127 {
                fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                    struct Seq127Visitor;
                    impl<'de> Visitor<'de> for Seq127Visitor {
                        type Value = Arr127;
                        fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                            f.write_str("a sequence of up to 127 u16 values")
                        }
                        fn visit_seq<A: SeqAccess<'de>>(
                            self,
                            mut seq: A,
                        ) -> Result<Arr127, A::Error> {
                            let mut arr = [0u16; 127];
                            let mut i = 0usize;
                            while let Some(v) = seq.next_element()? {
                                if i >= 127 {
                                    return Err(de::Error::invalid_length(
                                        i + 1,
                                        &"at most 127 elements",
                                    ));
                                }
                                arr[i] = v;
                                i += 1;
                            }
                            Ok(Arr127(arr))
                        }
                    }
                    d.deserialize_seq(Seq127Visitor)
                }
            }

            struct T127Visitor;
            impl<'de> Visitor<'de> for T127Visitor {
                type Value = SlHdrTable127;
                fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                    f.write_str("struct SlHdrTable127")
                }
                /// A positional format gives the fields in order, without names.
                fn visit_seq<A: SeqAccess<'de>>(
                    self,
                    mut seq: A,
                ) -> Result<SlHdrTable127, A::Error> {
                    let count = seq
                        .next_element()?
                        .ok_or_else(|| de::Error::missing_field("count"))?;
                    let x: Option<Arr127> = seq
                        .next_element()?
                        .ok_or_else(|| de::Error::missing_field("x"))?;
                    let y: Arr127 = seq
                        .next_element()?
                        .ok_or_else(|| de::Error::missing_field("y"))?;
                    Ok(SlHdrTable127 {
                        count,
                        x: x.map(|x| x.0),
                        y: y.0,
                    })
                }

                fn visit_map<V: MapAccess<'de>>(
                    self,
                    mut map: V,
                ) -> Result<SlHdrTable127, V::Error> {
                    let mut count: Option<u8> = None;
                    let mut x: Option<Option<Arr127>> = None;
                    let mut y: Option<Arr127> = None;
                    while let Some(key) = map.next_key()? {
                        match key {
                            Field::Count => {
                                count = Some(map.next_value()?);
                            }
                            Field::X => {
                                x = Some(map.next_value()?);
                            }
                            Field::Y => {
                                y = Some(map.next_value()?);
                            }
                        }
                    }
                    let count = count.ok_or_else(|| de::Error::missing_field("count"))?;
                    let x = x.ok_or_else(|| de::Error::missing_field("x"))?;
                    let y = y.ok_or_else(|| de::Error::missing_field("y"))?;
                    Ok(SlHdrTable127 {
                        count,
                        x: x.map(|x| x.0),
                        y: y.0,
                    })
                }
            }

            const FIELDS: &[&str] = &["count", "x", "y"];
            d.deserialize_struct("SlHdrTable127", FIELDS, T127Visitor)
        }
    }
};
