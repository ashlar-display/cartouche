//! The gamut mapping block of SL-HDR information (ETSI TS 103 433-1 V1.4.1, clauses
//! A.2.2.3 and A.2.2.5), and the rule for whether a message has one.

use super::{BitReader, BitWriter, ValueLimits};
use crate::error::DecodeError;
use crate::warn::DynamicHdrWarning;

/// `gamut_mapping_mode` of a block that carries parameters.
const MODE_PARAMETERS: u8 = 1;
/// The last `gamut_mapping_mode` clause A.2.2.4 gives a meaning.
const LAST_DEFINED_MODE: u8 = 3;
/// The `gamut_mapping_mode` values the standard leaves to others, rather than reserving.
const UNSPECIFIED_MODES: core::ops::RangeInclusive<u8> = 64..=127;

// `sat_mapping_mode` (clause A.2.2.5).
const SATURATION_INACTIVE: u8 = 0;
const SATURATION_GLOBAL: u8 = 1;
const SATURATION_PER_COLOUR: u8 = 2;
const SATURATION_RESERVED: u8 = 3;

// The values of the other mode fields that have data after them.
const LIGHTNESS_WEIGHTED: u8 = 3;
const CROPPING_WEIGHTED: u8 = 3;
const HUE_GLOBAL: u8 = 2;
const HUE_PER_COLOUR: u8 = 3;

/// Red, magenta, blue, cyan, green and yellow, in that order.
const COLOURS: usize = 6;

const MODE_BITS: u8 = 2;
const RATIO_BITS: u8 = 3;
const CHROMA_PARAM_BITS: u8 = 2;

/// `target_picture_primaries` of a BT.709 picture (clause A.2.3.4.2).
const PRIMARIES_BT709: u8 = 1;

/// The mastering display values of clause A.2.3.3.3, Table A.4: x and y of the three
/// primaries in the order the message sends them, then of the white point.
const BT709_DISPLAY: [u16; 8] = [15000, 30000, 7500, 3000, 32000, 16500, 15635, 16450];
const BT2020_DISPLAY: [u16; 8] = [8500, 39850, 6550, 2300, 35400, 14600, 15635, 16450];
const P3D65_DISPLAY: [u16; 8] = [13250, 34500, 7500, 3000, 34000, 16000, 15635, 16450];

/// The gamut of the mastering display, as far as the presence of the block depends on it.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MasteringGamut {
    /// BT.709.
    Bt709,
    /// Wider than BT.709: BT.2020 or P3-D65.
    Wide,
}

/// What a caller knows about SL-HDR content that a message does not say, and which values
/// `encode` refuses.
///
/// Start from the default and set what is known:
///
/// ```
/// use cartouche::dynamic_hdr::{MasteringGamut, SlHdrOptions};
///
/// let mut options = SlHdrOptions::default();
/// options.mastering_gamut = Some(MasteringGamut::Bt709);
/// ```
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrOptions {
    /// The mastering display's gamut, from its own metadata. Only used for a message with
    /// a BT.709 target and no source mastering display information, which needs it to say
    /// whether it has a gamut mapping block.
    ///
    /// `None`: a decoder reads a block if the message has an extension or bytes left for
    /// one, and warns; an encoder writes a block it is given, and a message without one
    /// if it has no extension. With an extension and no block, only stating the gamut here
    /// reads the message right.
    pub mastering_gamut: Option<MasteringGamut>,
    /// Which values `encode` refuses.
    pub limits: ValueLimits,
    /// Where one implementation is looser or stricter than the standard.
    pub rules: SlHdrRules,
    /// Read and write the original picture info straight after the flag that says it is
    /// there, as the `Amlogic` receiver does (`CoreELEC/common_drivers` 44c281f0,
    /// `amprime_sl.c:723-731`). ETSI TS 103 433-1 puts it after all the flags and the
    /// payload mode, the default. A message with message idc 1, which only that receiver
    /// defines, is read and written its way whatever this says.
    pub original_picture_info_follows_its_flag: bool,
}

/// Rules of single implementations that differ from ETSI TS 103 433-1's, all of the
/// `Amlogic` receiver (`CoreELEC/common_drivers` 44c281f0, `amprime_sl.c`). Each is off by
/// default. `decode_with` warns by them and `encode_with` refuses by them, unless the
/// options allow any value.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrRules {
    /// Looser: `terminal_provider_oriented_code_message_idc` may be 1 as well as 0.
    pub message_idc_1: bool,
    /// Stricter: `sl_hdr_mode_value_minus1` is 0 or 1.
    pub mode_value_of_0_or_1: bool,
    /// Stricter: the message describes its target picture and its source mastering
    /// display.
    pub picture_and_display_info_required: bool,
    /// Stricter: the target picture is 100 cd/m² at most and 0 at least.
    pub target_of_100_and_0: bool,
    /// Stricter: both curves of the table-based payload have 65 points.
    pub curves_of_65_points: bool,
}

/// The gamut mapping block.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SlHdrGamutMapping {
    /// A `gamut_mapping_mode` with no parameters: 0 for none, 2 and 3 the standard's
    /// presets, 64 to 127 left to others.
    Mode(u8),
    /// `gamut_mapping_mode` 1: the parameters.
    Parameters(SlHdrGamutParams),
}

/// `gamut_mapping_params()`. A `None` field is one the message leaves out, which the mode
/// before it decides.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrGamutParams {
    /// `sat_mapping_mode` and its ratios.
    pub saturation: SlHdrSaturationMapping,
    /// `lightness_mapping_mode` (2 bits).
    pub lightness_mapping_mode: u8,
    /// `lm_weight_factor` (3 bits each), with lightness mapping mode 3.
    pub lm_weight_factor: Option<[u8; 6]>,
    /// `cropping_mode_scg` (2 bits).
    pub cropping_mode_scg: u8,
    /// `cm_weight_factor` (3 bits each), with cropping mode 3.
    pub cm_weight_factor: Option<[u8; 6]>,
    /// `cm_cropped_lm_enabled_flag`, with a cropping mode other than 0.
    pub cm_cropped_lm_enabled_flag: Option<bool>,
    /// `hue_adjustment_mode` (2 bits).
    pub hue_adjustment_mode: u8,
    /// `hue_global_preservation_ratio` (3 bits), with hue adjustment mode 2.
    pub hue_global_preservation_ratio: Option<u8>,
    /// `hue_preservation_ratio` (3 bits each), with hue adjustment mode 3.
    pub hue_preservation_ratio: Option<[u8; 6]>,
    /// `hue_alignment_correction` (3 bits each); may be present with a hue adjustment
    /// mode other than 0.
    pub hue_alignment_correction: Option<[u8; 6]>,
    /// `chrom_adjustment_param` (2 bits each); may be present with a hue adjustment mode
    /// other than 0.
    pub chrom_adjustment_param: Option<[u8; 6]>,
}

/// The chroma mapping of the gamut mapping process.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SlHdrSaturationMapping {
    /// Mode 0: no chroma mapping.
    #[default]
    Inactive,
    /// Mode 1: one set of ratios for all colours.
    Global(SlHdrSaturationRatios),
    /// Mode 2: ratios for red, magenta, blue, cyan, green and yellow.
    PerColour([SlHdrSaturationRatios; 6]),
    /// Mode 3, which the standard does not define.
    Reserved,
}

/// The inflection points of a chroma mapping curve (3 bits each).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SlHdrSaturationRatios {
    /// The first inflection point (`sat_1seg_ratio`).
    pub one_segment: u8,
    /// The second, for a wide colour gamut (`sat_2seg_ratio_wcg`).
    pub two_segment_wcg: u8,
    /// The second, for a standard colour gamut (`sat_2seg_ratio_scg`).
    pub two_segment_scg: u8,
}

/// Whether the display is closer to BT.709's values than to the wider two.
fn is_bt709(display: [u16; 8]) -> bool {
    let distance = |reference: [u16; 8]| -> u64 {
        display
            .iter()
            .zip(reference)
            .map(|(&a, b)| u64::from(a.abs_diff(b)).pow(2))
            .sum()
    };
    distance(BT709_DISPLAY) < distance(BT2020_DISPLAY).min(distance(P3D65_DISPLAY))
}

/// Whether a message has the block: its target picture is BT.709 and its mastering display
/// is wider. Without a target picture the two are the same. `None` when neither the message
/// nor `options` says what the display is.
///
/// `target_primaries` is `target_picture_primaries`; `source` the source mastering display
/// values, if the message has them. A target of other primaries than BT.709 has none.
pub(super) fn has_gamut_mapping(
    target_primaries: Option<u8>,
    source: Option<[u16; 8]>,
    options: SlHdrOptions,
) -> Option<bool> {
    if target_primaries != Some(PRIMARIES_BT709) {
        return Some(false);
    }
    match source {
        Some(display) => Some(!is_bt709(display)),
        None => options
            .mastering_gamut
            .map(|gamut| gamut == MasteringGamut::Wide),
    }
}

fn defined_mode(mode: u8) -> bool {
    mode <= LAST_DEFINED_MODE || UNSPECIFIED_MODES.contains(&mode)
}

pub(super) fn decode(
    r: &mut BitReader<'_>,
    push_warning: &mut dyn FnMut(DynamicHdrWarning),
) -> Result<SlHdrGamutMapping, DecodeError> {
    let mode = r.read_u8(8)?;
    if mode == MODE_PARAMETERS {
        return Ok(SlHdrGamutMapping::Parameters(decode_params(
            r,
            push_warning,
        )?));
    }
    if !defined_mode(mode) {
        push_warning(DynamicHdrWarning::ValueOutOfRange {
            field: "gamut_mapping_mode",
            value: mode.into(),
        });
    }
    Ok(SlHdrGamutMapping::Mode(mode))
}

fn decode_params(
    r: &mut BitReader<'_>,
    push_warning: &mut dyn FnMut(DynamicHdrWarning),
) -> Result<SlHdrGamutParams, DecodeError> {
    let saturation = match r.read_u8(MODE_BITS)? {
        SATURATION_INACTIVE => SlHdrSaturationMapping::Inactive,
        SATURATION_GLOBAL => SlHdrSaturationMapping::Global(decode_ratios(r)?),
        SATURATION_PER_COLOUR => {
            let mut colours = [SlHdrSaturationRatios::default(); COLOURS];
            for ratios in &mut colours {
                *ratios = decode_ratios(r)?;
            }
            SlHdrSaturationMapping::PerColour(colours)
        }
        other => {
            push_warning(DynamicHdrWarning::UnknownEnumValue {
                field: "sat_mapping_mode",
                raw: other,
            });
            SlHdrSaturationMapping::Reserved
        }
    };

    let lightness_mapping_mode = r.read_u8(MODE_BITS)?;
    let lm_weight_factor =
        decode_colours_if(r, lightness_mapping_mode == LIGHTNESS_WEIGHTED, RATIO_BITS)?;
    let cropping_mode_scg = r.read_u8(MODE_BITS)?;
    let cm_weight_factor =
        decode_colours_if(r, cropping_mode_scg == CROPPING_WEIGHTED, RATIO_BITS)?;
    let cm_cropped_lm_enabled_flag = if cropping_mode_scg != 0 {
        Some(r.read_bool()?)
    } else {
        None
    };
    let hue_adjustment_mode = r.read_u8(MODE_BITS)?;
    let hue_global_preservation_ratio = if hue_adjustment_mode == HUE_GLOBAL {
        Some(r.read_u8(RATIO_BITS)?)
    } else {
        None
    };
    let hue_preservation_ratio =
        decode_colours_if(r, hue_adjustment_mode == HUE_PER_COLOUR, RATIO_BITS)?;
    let mut hue_alignment_correction = None;
    let mut chrom_adjustment_param = None;
    if hue_adjustment_mode != 0 {
        let present = r.read_bool()?;
        hue_alignment_correction = decode_colours_if(r, present, RATIO_BITS)?;
        let present = r.read_bool()?;
        chrom_adjustment_param = decode_colours_if(r, present, CHROMA_PARAM_BITS)?;
    }

    Ok(SlHdrGamutParams {
        saturation,
        lightness_mapping_mode,
        lm_weight_factor,
        cropping_mode_scg,
        cm_weight_factor,
        cm_cropped_lm_enabled_flag,
        hue_adjustment_mode,
        hue_global_preservation_ratio,
        hue_preservation_ratio,
        hue_alignment_correction,
        chrom_adjustment_param,
    })
}

fn decode_ratios(r: &mut BitReader<'_>) -> Result<SlHdrSaturationRatios, DecodeError> {
    Ok(SlHdrSaturationRatios {
        one_segment: r.read_u8(RATIO_BITS)?,
        two_segment_wcg: r.read_u8(RATIO_BITS)?,
        two_segment_scg: r.read_u8(RATIO_BITS)?,
    })
}

/// One value of `bits` bits for each colour, if `present`.
fn decode_colours_if(
    r: &mut BitReader<'_>,
    present: bool,
    bits: u8,
) -> Result<Option<[u8; COLOURS]>, DecodeError> {
    if !present {
        return Ok(None);
    }
    let mut values = [0; COLOURS];
    for value in &mut values {
        *value = r.read_u8(bits)?;
    }
    Ok(Some(values))
}

pub(super) fn encode(w: &mut BitWriter, block: &SlHdrGamutMapping, limits: ValueLimits) {
    let strict = limits == ValueLimits::Standard;
    match block {
        SlHdrGamutMapping::Mode(mode) => {
            // Mode 1 without its parameters cannot be read back.
            if *mode == MODE_PARAMETERS {
                w.reject("gamut_mapping_mode");
            } else if strict && !defined_mode(*mode) {
                w.refuse_outside("gamut_mapping_mode", Some((*mode).into()), None);
            }
            w.write_u8(*mode, 8);
        }
        SlHdrGamutMapping::Parameters(params) => {
            w.write_u8(MODE_PARAMETERS, 8);
            encode_params(w, params, strict);
        }
    }
}

fn encode_params(w: &mut BitWriter, params: &SlHdrGamutParams, strict: bool) {
    match params.saturation {
        SlHdrSaturationMapping::Inactive => w.write_u8(SATURATION_INACTIVE, MODE_BITS),
        SlHdrSaturationMapping::Global(ratios) => {
            w.write_u8(SATURATION_GLOBAL, MODE_BITS);
            encode_ratios(w, ratios);
        }
        SlHdrSaturationMapping::PerColour(colours) => {
            w.write_u8(SATURATION_PER_COLOUR, MODE_BITS);
            for ratios in colours {
                encode_ratios(w, ratios);
            }
        }
        SlHdrSaturationMapping::Reserved => {
            if strict {
                w.refuse_outside("sat_mapping_mode", Some(SATURATION_RESERVED.into()), None);
            }
            w.write_u8(SATURATION_RESERVED, MODE_BITS);
        }
    }

    w.write_field(
        "lightness_mapping_mode",
        params.lightness_mapping_mode.into(),
        MODE_BITS,
    );
    let weighted = params.lightness_mapping_mode == LIGHTNESS_WEIGHTED;
    encode_colours_if(
        w,
        "lm_weight_factor",
        params.lm_weight_factor,
        weighted,
        RATIO_BITS,
    );

    w.write_field(
        "cropping_mode_scg",
        params.cropping_mode_scg.into(),
        MODE_BITS,
    );
    let weighted = params.cropping_mode_scg == CROPPING_WEIGHTED;
    encode_colours_if(
        w,
        "cm_weight_factor",
        params.cm_weight_factor,
        weighted,
        RATIO_BITS,
    );
    if params.cm_cropped_lm_enabled_flag.is_some() != (params.cropping_mode_scg != 0) {
        w.reject("cm_cropped_lm_enabled_flag");
    }
    if let Some(flag) = params.cm_cropped_lm_enabled_flag {
        w.write_bool(flag);
    }

    let hue = params.hue_adjustment_mode;
    w.write_field("hue_adjustment_mode", hue.into(), MODE_BITS);
    if params.hue_global_preservation_ratio.is_some() != (hue == HUE_GLOBAL) {
        w.reject("hue_global_preservation_ratio");
    }
    if let Some(ratio) = params.hue_global_preservation_ratio {
        w.write_field("hue_global_preservation_ratio", ratio.into(), RATIO_BITS);
    }
    encode_colours_if(
        w,
        "hue_preservation_ratio",
        params.hue_preservation_ratio,
        hue == HUE_PER_COLOUR,
        RATIO_BITS,
    );
    let optional = [
        (
            "hue_alignment_correction",
            params.hue_alignment_correction,
            RATIO_BITS,
        ),
        (
            "chrom_adjustment_param",
            params.chrom_adjustment_param,
            CHROMA_PARAM_BITS,
        ),
    ];
    for (field, values, bits) in optional {
        if hue != 0 {
            w.write_bool(values.is_some());
            encode_colours_if(w, field, values, values.is_some(), bits);
        } else if values.is_some() {
            w.reject(field);
        }
    }
}

fn encode_ratios(w: &mut BitWriter, ratios: SlHdrSaturationRatios) {
    for (field, value) in [
        ("sat_1seg_ratio", ratios.one_segment),
        ("sat_2seg_ratio_wcg", ratios.two_segment_wcg),
        ("sat_2seg_ratio_scg", ratios.two_segment_scg),
    ] {
        w.write_field(field, value.into(), RATIO_BITS);
    }
}

/// Write the values of each colour, which must be there exactly when `expected`.
fn encode_colours_if(
    w: &mut BitWriter,
    field: &'static str,
    values: Option<[u8; COLOURS]>,
    expected: bool,
    bits: u8,
) {
    if values.is_some() != expected {
        w.reject(field);
    }
    for value in values.into_iter().flatten() {
        w.write_field(field, value.into(), bits);
    }
}
