//! Encoding and decoding for HDMI InfoFrames.
//!
//! `cartouche` encodes and decodes HDMI InfoFrames (AVI, Audio, HDR Static Metadata, Source
//! Product Description, the HDMI 1.4 and HDMI Forum Vendor-Specific InfoFrames, and Dynamic
//! HDR) and the other data island packets that describe or control the stream
//! ([`data_island`]). It is a pure encoding/decoding library with no I/O and no allocation
//! requirement.
//!
//! # Features
//!
//! - `std` (default, implies `alloc`): enables `std` support. `Decoded<T, W>` uses
//!   `Vec<W>` for warning storage.
//! - `alloc`: enables `alloc` support without `std`. `Decoded<T, W>` uses `Vec<W>`.
//! - `serde`: derives `Serialize` and `Deserialize` on all public types.
//!
//! Without `alloc` or `std`, warning storage falls back to a fixed `[Option<W>; 8]`
//! array, and Dynamic HDR data that needs a heap to keep (an SL-HDR extension, an unknown
//! format's payload) is not retained: decoding warns, and an `Unknown` frame cannot be
//! encoded.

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
/// The [`DynamicHdrInfoFrame`](dynamic_hdr::DynamicHdrInfoFrame) and [`DynamicHdrFragment`](dynamic_hdr::DynamicHdrFragment) types.
pub mod dynamic_hdr;
/// The [`HdmiForumVsi`](hdmi_forum_vsi::HdmiForumVsi) type.
pub mod hdmi_forum_vsi;
/// The [`HdmiVsi`](hdmi_vsi::HdmiVsi) type: the HDMI 1.4 Vendor-Specific InfoFrame.
pub mod hdmi_vsi;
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

// The same for the collector in the Dynamic HDR document.
#[cfg(all(doctest, any(feature = "alloc", feature = "std")))]
#[doc = include_str!("../doc/dynamic-hdr.md")]
struct DynamicHdrDoctests;
