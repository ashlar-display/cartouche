//! Encoding and decoding for HDMI InfoFrames and the other data island packets.
//!
//! `cartouche` encodes and decodes HDMI InfoFrames (AVI, Audio, HDR Static Metadata, Source
//! Product Description, and the HDMI 1.4, HDMI Forum and HDR10+ Vendor-Specific InfoFrames),
//! the other data island packets that describe or control the stream, extended metadata sets
//! among them ([`data_island`]), and HDR10+ and SL-HDR dynamic metadata as bytes
//! ([`dynamic_hdr`]). It is a pure encoding/decoding library with no I/O and no allocation
//! requirement.
//!
//! # Features
//!
//! - `std` (default, implies `alloc`): enables `std` support. `Decoded<T, W>` uses
//!   `Vec<W>` for warning storage.
//! - `alloc`: enables `alloc` support without `std`. `Decoded<T, W>` uses `Vec<W>`.
//! - `serde`: `Serialize` on the public data types, and `Deserialize` on those that own their
//!   data and are not warnings.
//!
//! Without `alloc` or `std`, warning storage falls back to a fixed `[Option<W>; 8]`
//! array, and an SL-HDR extension, which needs a heap to keep, is warned about and not
//! retained.

#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(any(feature = "alloc", feature = "std"))]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

/// The [`IntoPackets`](encode::IntoPackets) encoding trait.
pub mod encode;

mod checksum;

/// The [`DecodeError`](error::DecodeError) type.
pub mod error;

/// Per-frame warning enums and the unified [`Warning`](warn::Warning) wrapper.
pub mod warn;

/// The [`Decoded<T, W>`](decoded::Decoded) type returned by all decode paths.
pub mod decoded;

/// The [`AudioInfoFrame`](audio::AudioInfoFrame) type.
pub mod audio;
/// The [`AviInfoFrame`](avi::AviInfoFrame) type.
pub mod avi;
/// HDR10+ and SL-HDR dynamic metadata.
pub mod dynamic_hdr;
/// The [`HdmiForumVsi`](hdmi_forum_vsi::HdmiForumVsi) type.
pub mod hdmi_forum_vsi;
/// The [`HdmiVsi`](hdmi_vsi::HdmiVsi) type: the HDMI 1.4 Vendor-Specific InfoFrame.
pub mod hdmi_vsi;
/// The [`Hdr10PlusVsif`](hdr10plus_vsif::Hdr10PlusVsif) type: the HDR10+ Vendor-Specific
/// InfoFrame.
pub mod hdr10plus_vsif;
/// The [`HdrStaticInfoFrame`](hdr_static::HdrStaticInfoFrame) type.
pub mod hdr_static;

/// The [`SpdInfoFrame`](spd::SpdInfoFrame) type.
pub mod spd;

/// The [`InfoFrame`](frame::InfoFrame) and [`InfoFramePacket`](frame::InfoFramePacket) enums.
pub mod frame;

mod decode;
pub use decode::decode;

/// [`decode_packet`] and the data island packets that are not InfoFrames.
pub mod data_island;
pub use data_island::{decode_packet, decode_packet_with};

// Compiles and runs the README's examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

// The same for the example in the dynamic metadata document.
#[cfg(all(doctest, any(feature = "alloc", feature = "std")))]
#[doc = include_str!("../doc/dynamic-hdr.md")]
struct DynamicHdrDoctests;
