/// The channel counts CC can say; CC 0 is [`ChannelCount::ReferToStream`].
const CHANNEL_COUNTS: core::ops::RangeInclusive<u8> = 2..=8;
// The layout of PB1 and PB5 and the LFE codes, as these write or name them:
// torvalds/linux 4dce97c6 drivers/video/hdmi.c:402-414,
// Xilinx/embeddedsw 5aebf0de .../v_hdmi_common/src/xv_hdmic.c:1186-1210,
// NVIDIA/open-gpu-kernel-modules a4b95f6a src/common/modeset/timing/nvtiming.h:3533-3606,
// openharmony/device_soc_hisilicon 1ee91262 .../hdmi/src/mkp/drv_hdmi_infoframe.c:250-262.
/// Where PB1 to PB5 are in the packet.
const PB1: usize = 4;
const PB2: usize = 5;
const PB3: usize = 6;
const PB4: usize = 7;
const PB5: usize = 8;
/// The first byte nothing is read from.
const PB6: usize = 9;
/// The channel count less one, the low bits of PB1.
const CHANNEL_COUNT: u8 = 0x07;
/// Where the sample frequency starts in PB2, and its width.
const SAMPLE_FREQ_SHIFT: u8 = 2;
const SAMPLE_FREQ: u8 = 0x07;
/// The sample size, the low bits of PB2.
const SAMPLE_SIZE: u8 = 0x03;
/// The reserved bits of PB2 and of PB3.
const PB2_RESERVED_BITS: [u8; 3] = [5, 6, 7];
const PB3_RESERVED_BITS: [u8; 3] = [5, 6, 7];
/// Downmix inhibit, in PB5.
const DOWNMIX_INHIBIT: u8 = 0x80;
/// The one reserved bit of PB5.
const PB5_RESERVED_BIT: u8 = 2;
/// Where the coding type starts in PB1.
const CODING_TYPE_SHIFT: u8 = 4;
/// The one reserved bit of PB1, between the coding type and the channel count.
const PB1_RESERVED_BIT: u8 = 3;
/// Where the level shift value starts in PB5.
const LEVEL_SHIFT_SHIFT: u8 = 3;
/// The widest level shift value, 4 bits.
const MAX_LEVEL_SHIFT: u8 = 0x0F;
/// The LFE playback level, the low bits of PB5.
const LFE_LEVEL: u8 = 0x03;
/// The coding extension type, 5 bits of PB3.
const MAX_CODING_EXT: u8 = 0x1F;

/// Audio coding type (CT field, PB1 bits 7–4).
///
/// Identifies the audio format being transmitted. `ReferToStream` defers to
/// the audio bitstream's own header; this is the common case for compressed
/// formats.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioCodingType {
    /// Coding type is indicated in the audio stream header (CT = 0).
    ReferToStream,
    /// Linear PCM (CT = 1).
    Lpcm,
    /// Dolby AC-3 (CT = 2).
    Ac3,
    /// MPEG-1 layers 1 & 2 (CT = 3).
    Mpeg1,
    /// MPEG-1 layer 3 / MP3 (CT = 4).
    Mp3,
    /// MPEG-2 multi-channel (CT = 5).
    Mpeg2Multichannel,
    /// AAC LC (CT = 6).
    AacLc,
    /// DTS (CT = 7).
    Dts,
    /// ATRAC (CT = 8).
    Atrac,
    /// One Bit Audio / DSD (CT = 9).
    OneBitAudio,
    /// Enhanced AC-3 / Dolby Digital Plus (CT = 10).
    EnhancedAc3,
    /// DTS-HD (CT = 11).
    DtsHd,
    /// MLP / Dolby TrueHD (CT = 12).
    MlpTrueHd,
    /// DST (CT = 13).
    Dst,
    /// WMA Pro (CT = 14).
    WmaPro,
    /// Coding type is in the CXT extension field (CT = 15).
    Extension,
}

/// Audio channel count (CC field, PB1 bits 2–0).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChannelCount {
    /// Channel count is indicated in the audio stream header (CC = 0).
    ReferToStream,
    /// Explicit channel count (CC = 1–7).
    ///
    /// The stored value is the actual number of channels (2–8). On the wire
    /// the CC field carries `count - 1`, and encoding refuses a count outside 2–8.
    Count(u8),
}

/// Audio sample frequency (SF field, PB2 bits 4–2).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SampleFrequency {
    /// Sample frequency is indicated in the audio stream header (SF = 0).
    ReferToStream,
    /// 32 kHz (SF = 1).
    Hz32000,
    /// 44.1 kHz (SF = 2).
    Hz44100,
    /// 48 kHz (SF = 3).
    Hz48000,
    /// 88.2 kHz (SF = 4).
    Hz88200,
    /// 96 kHz (SF = 5).
    Hz96000,
    /// 176.4 kHz (SF = 6).
    Hz176400,
    /// 192 kHz (SF = 7).
    Hz192000,
}

/// Audio sample size (SS field, PB2 bits 1–0).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SampleSize {
    /// Sample size is indicated in the audio stream header (SS = 0).
    ReferToStream,
    /// 16-bit samples (SS = 1).
    Bits16,
    /// 20-bit samples (SS = 2).
    Bits20,
    /// 24-bit samples (SS = 3).
    Bits24,
}

/// LFE channel playback level relative to the other channels (PB5 bits 1–0).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LfePlaybackLevel {
    /// No LFE playback level information (code 0).
    NoInfo,
    /// LFE is played back at 0 dB relative to the other channels (code 1).
    Ref0Db,
    /// LFE is played back at +10 dB relative to the other channels (code 2).
    Plus10Db,
}

/// An Audio InfoFrame (CEA-861, type code 0x84).
///
/// Carries the audio format metadata required by the sink to configure its
/// audio decoder and speaker mapping. Transmitted alongside the audio stream.
///
/// The `coding_ext` field is only meaningful when `coding_type` is
/// [`AudioCodingType::Extension`]; in all other cases it should be `0`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AudioInfoFrame {
    /// Audio coding type (CT, PB1 bits 7–4).
    pub coding_type: AudioCodingType,
    /// Number of audio channels (CC, PB1 bits 2–0).
    pub channel_count: ChannelCount,
    /// Audio sample frequency (SF, PB2 bits 4–2).
    pub sample_freq: SampleFrequency,
    /// Audio sample size (SS, PB2 bits 1–0).
    pub sample_size: SampleSize,
    /// Audio coding extension type (CXT, PB3 bits 4–0).
    ///
    /// Only meaningful when `coding_type` is [`AudioCodingType::Extension`].
    pub coding_ext: u8,
    /// Channel/speaker allocation code (CA, PB4).
    ///
    /// Selects the speaker layout.
    /// `0x00` is stereo (FL/FR); `0x01` adds LFE; `0x02` adds FC; etc.
    pub channel_allocation: u8,
    /// Level shift value for downmixing: the attenuation in dB, 0 to 15 (PB5 bits 6–3).
    pub level_shift: u8,
    /// LFE playback level relative to the other channels (PB5 bits 1–0).
    pub lfe_playback_level: LfePlaybackLevel,
    /// Prohibit downmixing by the sink (DM_INH, PB5 bit 7).
    ///
    /// When `true`, the sink must not produce a downmixed stereo output from
    /// the multi-channel audio stream.
    pub downmix_inhibit: bool,
}

impl AudioInfoFrame {
    /// Every code zero, so that every data byte is: the sink takes the coding type, channel
    /// count, sample frequency and size from the audio stream.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            coding_type: AudioCodingType::ReferToStream,
            channel_count: ChannelCount::ReferToStream,
            sample_freq: SampleFrequency::ReferToStream,
            sample_size: SampleSize::ReferToStream,
            coding_ext: 0,
            channel_allocation: 0,
            level_shift: 0,
            lfe_playback_level: LfePlaybackLevel::NoInfo,
            downmix_inhibit: false,
        }
    }
}

impl Default for AudioInfoFrame {
    /// The same as [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

use crate::decode::MAX_LENGTH;
use crate::decode::type_code;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::DecodeError;
use crate::warn::AudioWarning;

/// The version every surveyed sender writes.
const VERSION: u8 = 1;
/// The length every surveyed sender writes: PB1 to PB10.
const LENGTH: u8 = 10;

impl AudioInfoFrame {
    /// Decode an Audio InfoFrame from a 31-byte wire packet.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::Truncated`] if `packet[2] > 27`.
    ///
    /// # Warnings
    ///
    /// The returned [`Decoded`] may carry any of:
    /// - [`AudioWarning::ChecksumMismatch`] — the packet checksum did not verify.
    /// - [`AudioWarning::ReservedFieldNonZero`] — a reserved bit was set.
    /// - [`AudioWarning::UnknownEnumValue`] — a field contained a value not
    ///   defined by CTA-861.
    /// - [`AudioWarning::UnexpectedHeader`]: a version or length no surveyed sender writes.
    /// - [`AudioWarning::ReservedBitsSet`]: a byte that is not read was not zero.
    pub fn decode(packet: &[u8; 31]) -> Result<Decoded<AudioInfoFrame, AudioWarning>, DecodeError> {
        let length = packet[2];
        if length > MAX_LENGTH {
            return Err(DecodeError::Truncated { claimed: length });
        }

        let mut decoded = Decoded::new(AudioInfoFrame {
            coding_type: AudioCodingType::ReferToStream,
            channel_count: ChannelCount::ReferToStream,
            sample_freq: SampleFrequency::ReferToStream,
            sample_size: SampleSize::ReferToStream,
            coding_ext: 0,
            channel_allocation: 0,
            level_shift: 0,
            lfe_playback_level: LfePlaybackLevel::NoInfo,
            downmix_inhibit: false,
        });

        // Checksum: sum of all 31 bytes must be 0x00 mod 256.
        let total: u8 = packet.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        if total != 0x00 {
            let expected = crate::checksum::expected_checksum(packet);
            decoded.push_warning(AudioWarning::ChecksumMismatch {
                expected,
                found: packet[3],
            });
        }

        for (field, found, expected) in [
            ("version", packet[1], packet[1] == VERSION),
            ("length", length, length == LENGTH),
        ] {
            if !expected {
                decoded.push_warning(AudioWarning::UnexpectedHeader { field, found });
            }
        }

        // PB1 (byte 4): bits[7:4] = CT, bit[3] reserved, bits[2:0] = CC
        let pb1 = packet[PB1];
        if pb1 & (1 << PB1_RESERVED_BIT) != 0 {
            decoded.push_warning(AudioWarning::ReservedFieldNonZero {
                byte: PB1 as u8,
                bit: PB1_RESERVED_BIT,
            });
        }
        let ct = pb1 >> CODING_TYPE_SHIFT;
        let cc = pb1 & CHANNEL_COUNT;

        decoded.value.coding_type = match ct {
            0 => AudioCodingType::ReferToStream,
            1 => AudioCodingType::Lpcm,
            2 => AudioCodingType::Ac3,
            3 => AudioCodingType::Mpeg1,
            4 => AudioCodingType::Mp3,
            5 => AudioCodingType::Mpeg2Multichannel,
            6 => AudioCodingType::AacLc,
            7 => AudioCodingType::Dts,
            8 => AudioCodingType::Atrac,
            9 => AudioCodingType::OneBitAudio,
            10 => AudioCodingType::EnhancedAc3,
            11 => AudioCodingType::DtsHd,
            12 => AudioCodingType::MlpTrueHd,
            13 => AudioCodingType::Dst,
            14 => AudioCodingType::WmaPro,
            15 => AudioCodingType::Extension,
            _ => unreachable!(), // 4-bit field
        };

        decoded.value.channel_count = match cc {
            0 => ChannelCount::ReferToStream,
            n => ChannelCount::Count(n + 1), // wire CC = channels - 1
        };

        // PB2 (byte 5): bits[7:5] reserved, bits[4:2] = SF, bits[1:0] = SS
        let pb2 = packet[PB2];
        for bit in PB2_RESERVED_BITS {
            if pb2 & (1 << bit) != 0 {
                decoded.push_warning(AudioWarning::ReservedFieldNonZero {
                    byte: PB2 as u8,
                    bit,
                });
            }
        }
        let sf = (pb2 >> SAMPLE_FREQ_SHIFT) & SAMPLE_FREQ;
        let ss = pb2 & SAMPLE_SIZE;

        decoded.value.sample_freq = match sf {
            0 => SampleFrequency::ReferToStream,
            1 => SampleFrequency::Hz32000,
            2 => SampleFrequency::Hz44100,
            3 => SampleFrequency::Hz48000,
            4 => SampleFrequency::Hz88200,
            5 => SampleFrequency::Hz96000,
            6 => SampleFrequency::Hz176400,
            7 => SampleFrequency::Hz192000,
            _ => unreachable!(), // 3-bit field
        };

        decoded.value.sample_size = match ss {
            0 => SampleSize::ReferToStream,
            1 => SampleSize::Bits16,
            2 => SampleSize::Bits20,
            3 => SampleSize::Bits24,
            _ => unreachable!(), // 2-bit field
        };

        // PB3 (byte 6): bits[7:5] reserved, bits[4:0] = CXT
        let pb3 = packet[PB3];
        for bit in PB3_RESERVED_BITS {
            if pb3 & (1 << bit) != 0 {
                decoded.push_warning(AudioWarning::ReservedFieldNonZero {
                    byte: PB3 as u8,
                    bit,
                });
            }
        }
        decoded.value.coding_ext = pb3 & MAX_CODING_EXT;

        // PB4 (byte 7): channel allocation
        decoded.value.channel_allocation = packet[PB4];

        // PB5 (byte 8): bit[7] = DM_INH, bits[6:3] = LSV, bit[2] reserved, bits[1:0] = LFEPBL
        let pb5 = packet[PB5];
        if pb5 & (1 << PB5_RESERVED_BIT) != 0 {
            decoded.push_warning(AudioWarning::ReservedFieldNonZero {
                byte: PB5 as u8,
                bit: PB5_RESERVED_BIT,
            });
        }
        decoded.value.downmix_inhibit = pb5 & DOWNMIX_INHIBIT != 0;
        decoded.value.level_shift = (pb5 >> LEVEL_SHIFT_SHIFT) & MAX_LEVEL_SHIFT;
        let lfe = pb5 & LFE_LEVEL;
        decoded.value.lfe_playback_level = match lfe {
            0 => LfePlaybackLevel::NoInfo,
            1 => LfePlaybackLevel::Ref0Db,
            2 => LfePlaybackLevel::Plus10Db,
            _ => {
                decoded.push_warning(AudioWarning::UnknownEnumValue {
                    field: "lfe_playback_level",
                    raw: lfe,
                });
                LfePlaybackLevel::NoInfo
            }
        };

        // Last, so that they are the first to go where there is room for only a few.
        for (byte, &bits) in packet.iter().enumerate().skip(PB6) {
            if bits != 0 {
                decoded.push_warning(AudioWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }

        Ok(decoded)
    }
}

impl IntoPackets for AudioInfoFrame {
    type Iter = SinglePacketIter;
    type Warning = AudioWarning;

    fn into_packets(
        self,
    ) -> Result<crate::decoded::Decoded<SinglePacketIter, AudioWarning>, crate::error::EncodeError>
    {
        let ct: u8 = match self.coding_type {
            AudioCodingType::ReferToStream => 0,
            AudioCodingType::Lpcm => 1,
            AudioCodingType::Ac3 => 2,
            AudioCodingType::Mpeg1 => 3,
            AudioCodingType::Mp3 => 4,
            AudioCodingType::Mpeg2Multichannel => 5,
            AudioCodingType::AacLc => 6,
            AudioCodingType::Dts => 7,
            AudioCodingType::Atrac => 8,
            AudioCodingType::OneBitAudio => 9,
            AudioCodingType::EnhancedAc3 => 10,
            AudioCodingType::DtsHd => 11,
            AudioCodingType::MlpTrueHd => 12,
            AudioCodingType::Dst => 13,
            AudioCodingType::WmaPro => 14,
            AudioCodingType::Extension => 15,
        };

        let cc: u8 = match self.channel_count {
            ChannelCount::ReferToStream => 0,
            // Actual channel count n (2–8) encodes as n-1 on the wire.
            ChannelCount::Count(n) if CHANNEL_COUNTS.contains(&n) => n - 1,
            ChannelCount::Count(_) => {
                return Err(crate::error::EncodeError::FieldOutOfRange {
                    field: "channel_count",
                });
            }
        };
        if self.level_shift > MAX_LEVEL_SHIFT {
            return Err(crate::error::EncodeError::FieldOutOfRange {
                field: "level_shift",
            });
        }
        if self.coding_ext > MAX_CODING_EXT {
            return Err(crate::error::EncodeError::FieldOutOfRange {
                field: "coding_ext",
            });
        }

        let sf: u8 = match self.sample_freq {
            SampleFrequency::ReferToStream => 0,
            SampleFrequency::Hz32000 => 1,
            SampleFrequency::Hz44100 => 2,
            SampleFrequency::Hz48000 => 3,
            SampleFrequency::Hz88200 => 4,
            SampleFrequency::Hz96000 => 5,
            SampleFrequency::Hz176400 => 6,
            SampleFrequency::Hz192000 => 7,
        };

        let ss: u8 = match self.sample_size {
            SampleSize::ReferToStream => 0,
            SampleSize::Bits16 => 1,
            SampleSize::Bits20 => 2,
            SampleSize::Bits24 => 3,
        };

        let lfe: u8 = match self.lfe_playback_level {
            LfePlaybackLevel::NoInfo => 0,
            LfePlaybackLevel::Ref0Db => 1,
            LfePlaybackLevel::Plus10Db => 2,
        };

        let mut packet = [0u8; 31];
        packet[0] = type_code::AUDIO;
        packet[1] = VERSION;
        packet[2] = LENGTH;
        // The fields of a byte do not overlap. PB6 on is reserved and stays zero.
        packet[PB1] = (ct << CODING_TYPE_SHIFT) + cc;
        packet[PB2] = (sf << SAMPLE_FREQ_SHIFT) + ss;
        packet[PB3] = self.coding_ext;
        packet[PB4] = self.channel_allocation;
        packet[PB5] = (self.level_shift << LEVEL_SHIFT_SHIFT) + lfe;
        if self.downmix_inhibit {
            packet[PB5] += DOWNMIX_INHIBIT;
        }
        packet[3] = crate::checksum::expected_checksum(&packet);

        Ok(crate::decoded::Decoded::new(SinglePacketIter::new(packet)))
    }
}

#[cfg(test)]
#[path = "audio_tests.rs"]
mod tests;
