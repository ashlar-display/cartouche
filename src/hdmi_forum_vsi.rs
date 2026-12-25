use crate::decode::MAX_LENGTH;
use crate::decode::type_code;
use crate::decoded::Decoded;
use crate::encode::{IntoPackets, SinglePacketIter};
use crate::error::{DecodeError, EncodeError};
use crate::warn::HdmiForumVsiWarning;

/// HDMI Forum OUI transmitted in PB1–PB3 of every HDMI Forum VSIF.
///
/// Byte order as it appears on the wire: PB1 = 0xD8, PB2 = 0x5D, PB3 = 0xC4.
pub(crate) const HDMI_FORUM_OUI: [u8; 3] = [0xD8, 0x5D, 0xC4];

// The layout, as these write it:
// NVIDIA/open-gpu-kernel-modules a4b95f6a src/common/modeset/timing/nvt_edidext_861.c:2884-2930,
// torvalds/linux 4dce97c6 drivers/gpu/drm/amd/display/modules/info_packet/info_packet.c:582-648,
// rockchip-linux/kernel 1ba51b05 drivers/gpu/drm/bridge/synopsys/dw-hdmi-qp.c:1612-1622,
// CoreELEC/common_drivers 44c281f0 drivers/media/vout/hdmitx_common/hdmitx_packet.c:46-55,
// Xilinx/embeddedsw 5aebf0de .../v_hdmi_common/src/xv_hdmic_vsif.c:825-842;
// and as these read it: the last at :417-430, CoreELEC/common_drivers
// drivers/media/vin/tvin/hdmirx/hdmi_rx_pktinfo.c:969-976 and TCLOpenSource/rt2851a f6d78b4e
// .../hdmirx/hdmi_info_packet.c:1408-1410. The 3D flags, also read by v4l-utils d2e89246
// utils/edid-decode/parse-if.cpp:174-233.
/// The header version the senders write; `Xilinx` leaves it to its caller.
const HEADER_VERSION: u8 = 1;
/// The version byte, PB4, that every one of them writes after the OUI.
const DATA_VERSION: u8 = 1;
/// The length with nothing after PB5.
const LENGTH: u8 = 5;
/// The length with PB6, which is there when 3D is.
const LENGTH_3D: u8 = 6;
/// The longest 2D length a sender writes: `Xilinx/embeddedsw` 5aebf0de
/// `xv_hdmic_vsif.c:833-837` counts PB6 with no 3D. Its receiver, `:410-415`, refuses fewer
/// than 7.
const LONGEST_SENT_2D: u8 = 6;
/// The most zero bytes a 2D frame can count after PB5.
const MAX_PADDING: u8 = MAX_LENGTH - LENGTH;
/// PB5: the 3D fields from PB6 are valid.
const VALID_3D: u8 = 0x01;
/// PB5: Auto Low Latency Mode.
const ALLM: u8 = 0x02;
/// PB5 bits that none of the senders writes.
const PB5_RESERVED_BITS: [u8; 2] = [2, 3];
/// Where the deep colour indication starts in PB5.
const DEEP_COLOR_SHIFT: u8 = 4;
/// The deep colour code is the bits per component less this; 0 is no indication.
const DEEP_COLOR_OFFSET: u8 = 7;
/// The fewest and most bits per component the indication has a code for.
const MIN_BITS: u8 = 8;
const MAX_BITS: u8 = 16;
/// Where the 3D structure starts in PB6.
const STRUCTURE_SHIFT: u8 = 4;
/// A 4-bit field: the 3D structure and the flags beside it.
const NIBBLE: u8 = 0x0F;
/// Where the OUI, PB1 to PB3, is in the packet.
const OUI: core::ops::Range<usize> = 4..7;
/// Where PB4, PB5, PB6 and PB7 are in the packet.
const PB4: usize = 7;
const PB5: usize = 8;
const PB6: usize = 9;
const PB7: usize = 10;
/// The bytes from PB7 to PB27.
const MAX_3D_DATA: usize = 21;

/// An HDMI Forum Vendor-Specific InfoFrame (type code 0x81).
///
/// Identified on the wire by the HDMI Forum OUI (0xD8, 0x5D, 0xC4) in PB1–PB3.
///
/// # Layout
///
/// - PB4: the version, 1
/// - PB5: deep colour indication \[7:4\], ALLM \[1\], 3D valid \[0\]
/// - PB6, with 3D: 3D structure \[7:4\], flags \[3:0\]
/// - PB7 on, with 3D: what the structure and the flags announce
///
/// Build one from [`new`](Self::new) or `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HdmiForumVsi {
    /// Auto Low Latency Mode: asks the sink for its lowest latency processing.
    pub allm: bool,
    /// The deep colour indication: bits per component, 8 to 16, or `None` for no
    /// indication. Not every sender gives it.
    pub deep_color: Option<u8>,
    /// The 3D format, where the video is 3D.
    pub three_d: Option<ThreeD>,
    /// Zero bytes counted in the length after PB5 of a 2D frame; 0 with 3D. Most senders
    /// send a length of 5 (0 here). `Xilinx`'s sends 6 (1), and its receiver takes no
    /// fewer than 7 (2).
    pub padding: u8,
}

impl HdmiForumVsi {
    /// A frame that asks for and announces nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            allm: false,
            deep_color: None,
            three_d: None,
            padding: 0,
        }
    }
}

impl Default for HdmiForumVsi {
    /// The same as [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

/// The 3D part of an [`HdmiForumVsi`], from PB6 on.
///
/// Build one from its `Default` and assign.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ThreeD {
    /// The 3D structure code, 4 bits: senders write 0 for frame packing, 6 for top and
    /// bottom and 8 for side by side (half).
    pub structure: u8,
    /// PB6 bits 3–0, as they are. `Xilinx`'s library and v4l-utils' `edid-decode` take
    /// bit 3 to announce additional information, bit 2 disparity data and bit 1 metadata.
    pub flags: u8,
    /// PB7 on, as they are.
    pub data: [u8; MAX_3D_DATA],
    /// How many bytes of `data` are sent.
    pub data_len: u8,
}

impl HdmiForumVsi {
    /// Decode an HDMI Forum VSIF from a 31-byte wire packet.
    ///
    /// The caller is responsible for confirming that the packet's type code is
    /// 0x81 (VSIF) and that PB1–PB3 contain the HDMI Forum OUI before calling
    /// this function. The top-level [`decode`](crate::decode) dispatch handles
    /// this routing automatically.
    ///
    /// # Errors
    ///
    /// Returns [`DecodeError::Truncated`] if `packet[2] > 27`.
    pub fn decode(
        packet: &[u8; 31],
    ) -> Result<Decoded<HdmiForumVsi, HdmiForumVsiWarning>, DecodeError> {
        let length = packet[2];
        if length > MAX_LENGTH {
            return Err(DecodeError::Truncated { claimed: length });
        }

        let mut decoded = Decoded::new(HdmiForumVsi::new());

        // Checksum.
        let total: u8 = packet.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        if total != 0x00 {
            let expected = crate::checksum::expected_checksum(packet);
            decoded.push_warning(HdmiForumVsiWarning::ChecksumMismatch {
                expected,
                found: packet[3],
            });
        }

        let pb5 = packet[PB5];
        for bit in PB5_RESERVED_BITS {
            if pb5 & (1 << bit) != 0 {
                decoded.push_warning(HdmiForumVsiWarning::ReservedFieldNonZero {
                    byte: PB5 as u8,
                    bit,
                });
            }
        }
        decoded.value.allm = pb5 & ALLM != 0;
        decoded.value.deep_color = match pb5 >> DEEP_COLOR_SHIFT {
            0 => None,
            code if code <= MAX_BITS - DEEP_COLOR_OFFSET => Some(code + DEEP_COLOR_OFFSET),
            code => {
                decoded.push_warning(HdmiForumVsiWarning::UnknownEnumValue {
                    field: "deep_color",
                    raw: code,
                });
                None
            }
        };

        let three_d = pb5 & VALID_3D != 0;
        // Where the bytes nobody reads start.
        let mut unread = PB6;
        if three_d {
            let data_len = usize::from(length.saturating_sub(LENGTH_3D)).min(MAX_3D_DATA);
            let mut data = [0u8; MAX_3D_DATA];
            data[..data_len].copy_from_slice(&packet[PB7..][..data_len]);
            decoded.value.three_d = Some(ThreeD {
                structure: packet[PB6] >> STRUCTURE_SHIFT,
                flags: packet[PB6] & NIBBLE,
                data,
                data_len: data_len as u8,
            });
            unread = PB7 + data_len;
        } else {
            decoded.value.padding = length.saturating_sub(LENGTH);
        }

        let length_expected = if three_d {
            length >= LENGTH_3D
        } else {
            (LENGTH..=LONGEST_SENT_2D).contains(&length)
        };
        for (field, found, expected) in [
            ("version", packet[1], packet[1] == HEADER_VERSION),
            ("data_version", packet[PB4], packet[PB4] == DATA_VERSION),
            ("length", length, length_expected),
        ] {
            if !expected {
                decoded.push_warning(HdmiForumVsiWarning::UnexpectedHeader { field, found });
            }
        }

        // Last, so that they are the first to go where there is room for only a few.
        for (byte, &bits) in packet.iter().enumerate().skip(unread) {
            if bits != 0 {
                decoded.push_warning(HdmiForumVsiWarning::ReservedBitsSet {
                    byte: byte as u8,
                    bits,
                });
            }
        }

        Ok(decoded)
    }
}

impl IntoPackets for HdmiForumVsi {
    type Iter = SinglePacketIter;
    type Warning = HdmiForumVsiWarning;

    fn into_packets(self) -> Result<Decoded<SinglePacketIter, HdmiForumVsiWarning>, EncodeError> {
        let code = match self.deep_color {
            None => 0,
            Some(bits @ MIN_BITS..=MAX_BITS) => bits - DEEP_COLOR_OFFSET,
            Some(_) => {
                return Err(EncodeError::FieldOutOfRange {
                    field: "deep_color",
                });
            }
        };

        let most_padding = if self.three_d.is_some() {
            0
        } else {
            MAX_PADDING
        };
        if self.padding > most_padding {
            return Err(EncodeError::FieldOutOfRange { field: "padding" });
        }

        let mut packet = [0u8; 31];
        packet[0] = type_code::VSIF;
        packet[1] = HEADER_VERSION;
        packet[2] = LENGTH + self.padding;
        packet[OUI].copy_from_slice(&HDMI_FORUM_OUI);
        packet[PB4] = DATA_VERSION;
        // The fields of PB5 do not overlap.
        packet[PB5] = code << DEEP_COLOR_SHIFT;
        if self.allm {
            packet[PB5] += ALLM;
        }

        if let Some(three_d) = self.three_d {
            for (value, field) in [
                (three_d.structure, "3d_structure"),
                (three_d.flags, "3d_flags"),
            ] {
                if value > NIBBLE {
                    return Err(EncodeError::FieldOutOfRange { field });
                }
            }
            let data_len = usize::from(three_d.data_len);
            if data_len > MAX_3D_DATA {
                return Err(EncodeError::FieldOutOfRange { field: "data_len" });
            }
            if three_d.data[data_len..].iter().any(|&byte| byte != 0) {
                return Err(EncodeError::DataBeyondCount { field: "data" });
            }
            packet[2] = LENGTH_3D + three_d.data_len;
            packet[PB5] += VALID_3D;
            packet[PB6] = (three_d.structure << STRUCTURE_SHIFT) + three_d.flags;
            packet[PB7..].copy_from_slice(&three_d.data);
        }

        packet[3] = crate::checksum::expected_checksum(&packet);

        Ok(Decoded::new(SinglePacketIter::new(packet)))
    }
}

#[cfg(test)]
#[path = "hdmi_forum_vsi_tests.rs"]
mod tests;
