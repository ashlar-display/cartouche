# cartouche

[![CI](https://github.com/ashlar-display/cartouche/actions/workflows/ci.yml/badge.svg)](https://github.com/ashlar-display/cartouche/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/cartouche.svg)](https://crates.io/crates/cartouche)
[![docs.rs](https://docs.rs/cartouche/badge.svg)](https://docs.rs/cartouche)
[![License: MPL-2.0](https://img.shields.io/badge/license-MPL--2.0-blue.svg)](https://github.com/ashlar-display/cartouche/blob/main/LICENSE)
[![Rust 1.85+](https://img.shields.io/badge/rustc-1.85+-orange.svg)](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0.html)
[![SLSA Level 2](https://slsa.dev/images/gh-badge-level2.svg)](https://slsa.dev)
[![trusted publishing only](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fcrates.io%2Fapi%2Fv1%2Fcrates%2Fcartouche&query=%24.crate.trustpub_only&label=trusted%20publishing%20only)](#verifying-releases)

> **Part of [Ashlar](https://ashlar-display.org)** — a display connection stack in Rust,
> HDMI 2.1 first: from EDID parsing through mode negotiation to FRL link training.
> See [all crates](https://ashlar-display.org/crates.html).

Encoding and decoding for HDMI InfoFrames.

cartouche encodes and decodes HDMI InfoFrames: AVI, Audio, HDR Static Metadata, Source
Product Description, the HDMI 1.4 and HDMI Forum Vendor-Specific InfoFrames, and Dynamic HDR
(HDR10+ and SL-HDR). It also reads and writes the other data island packets that describe or
control the stream: General Control, Audio Clock Regeneration, ACP, ISRC1 and ISRC2, and
gamut metadata. It is a pure encoding/decoding library with no I/O and no allocation
requirement.

InfoFrames are the auxiliary metadata packets transmitted in the data island periods of an
HDMI signal. The AVI InfoFrame signals color space and colorimetry; the HDR InfoFrames
carry mastering metadata and dynamic tone mapping parameters; the HDMI Forum VSI signals
ALLM, VRR, and DSC state.

## Usage

```rust
# fn main() -> Result<(), cartouche::error::DecodeError> {
# fn transmit(_packet: &[u8; 31]) {}
# let mut last = [0u8; 31];
use cartouche::avi::{
    AviInfoFrame, BarInfo, Colorimetry, ExtendedColorimetry, ItContentType,
    NonUniformScaling, PictureAspectRatio, RgbQuantization, ScanInfo, YccQuantization,
};
use cartouche::encode::IntoPackets;
use display_types::ColorFormat;

// Encode
let frame = AviInfoFrame {
    color_format: ColorFormat::Rgb444,
    colorimetry: Colorimetry::NoData,
    extended_colorimetry: ExtendedColorimetry::XvYCC601,
    picture_aspect_ratio: PictureAspectRatio::SixteenByNine,
    active_format_present: false,
    active_format_aspect_ratio: 0,
    bar_info: BarInfo::NotPresent,
    scan_info: ScanInfo::NoData,
    it_content: false,
    it_content_type: ItContentType::Graphics,
    rgb_quantization: RgbQuantization::Default,
    ycc_quantization: YccQuantization::LimitedRange,
    non_uniform_scaling: NonUniformScaling::None,
    vic: 16,
    pixel_repetition: 0,
    top_bar: 0,
    bottom_bar: 0,
    left_bar: 0,
    right_bar: 0,
};
let encoded = frame.into_packets().expect("every field fits");
for warning in encoded.iter_warnings() {
    eprintln!("encode warning: {:?}", warning);
}
for packet in encoded.value {
    transmit(&packet);  // your integration layer
#   last = packet;
}

// Decode
# let packet = last;
let decoded = AviInfoFrame::decode(&packet)?;
for warning in decoded.iter_warnings() {
    eprintln!("decode warning: {:?}", warning);
}
# assert_eq!(decoded.iter_warnings().count(), 0);
let frame = decoded.value;
# assert_eq!(frame.vic, 16);
# Ok(())
# }
```

The top-level `decode` function dispatches on the type code and returns an `InfoFramePacket`:

```rust
# fn main() -> Result<(), cartouche::error::DecodeError> {
# // An AVI InfoFrame packet with no payload set, checksum included.
# let mut packet = [0u8; 31];
# packet[..3].copy_from_slice(&[0x82, 0x02, 0x0D]);
# packet[3] = 0u8.wrapping_sub(packet.iter().fold(0u8, |a, &b| a.wrapping_add(b)));
use cartouche::decode;
use cartouche::frame::InfoFramePacket;

match decode(&packet)?.value {
    InfoFramePacket::Avi(f)          => { /* f: AviInfoFrame */ }
    InfoFramePacket::Audio(f)        => { /* f: AudioInfoFrame */ }
    InfoFramePacket::HdrStatic(f)    => { /* f: HdrStaticInfoFrame */ }
    InfoFramePacket::Spd(f)          => { /* f: SpdInfoFrame */ }
    InfoFramePacket::HdmiVsi(f)      => { /* f: HdmiVsi */ }
    InfoFramePacket::HdmiForumVsi(f) => { /* f: HdmiForumVsi */ }
    InfoFramePacket::DynamicHdrFragment(frag) => { /* accumulate sequence */ }
    InfoFramePacket::Unknown { packet }  => { /* unrecognised: packet[0] is its type */ }
    _ => { /* InfoFramePacket is #[non_exhaustive]: types added in later releases */ }
}
# assert!(matches!(decode(&packet)?.value, InfoFramePacket::Avi(_)));
# Ok(())
# }
```

```mermaid
flowchart LR
    dt["display-types\n(shared vocabulary)"]
    cart["cartouche\n(InfoFrame encode/decode)"]
    integ["integration layer\n(HDMI transmitter / receiver)"]

    dt --> cart
    cart -->|"[u8; 31] packets"| integ
    integ -->|"[u8; 31] packets"| cart
```

## Why cartouche

**Complete coverage.** Every InfoFrame and packet listed above is both encoded and decoded,
HDR10+ and SL-HDR metadata included. Where public sources do not settle what bytes mean,
they are carried as they are.

**Typed fields, not raw bytes.** Color spaces are enums, not integers. VICs are 7-bit
wire values; out-of-range values produce an encode warning rather than being silently
truncated. Raw bytes appear only where public sources do not say
what they mean, and there they are preserved exactly. A reserved HDMI video format keeps its
code; what follows it is not kept, and non-zero bytes there are warned about.

**Warnings without data loss.** Anomalous values (bad checksum, reserved field,
out-of-range value) produce a warning rather than an error. On decode the warning is attached to
the returned frame; on encode it is attached to the returned `Decoded`. The caller
receives the data and the warning; nothing is silently discarded. Decoding fails only
where no frame can be made of the bytes: a length or version that cannot be read, or an
incomplete Dynamic HDR sequence.

**Dynamic HDR is first-class.** The `IntoPackets` abstraction and the decode API are
designed for both single-packet and multi-packet (Dynamic HDR) frame types from the
start. For the single-packet types the transmission loop is already uniform:

```rust
# use cartouche::encode::IntoPackets;
# fn transmit(_packet: &[u8; 31]) {}
# fn send(frame: cartouche::avi::AviInfoFrame) -> Result<(), cartouche::error::EncodeError> {
let encoded = frame.into_packets()?;
// check encoded.iter_warnings()
for packet in encoded.value {
    transmit(&packet);
}
# Ok(())
# }
```

Dynamic HDR is fully supported: fragment decode, sequence assembly into typed
`Hdr10PlusMetadata` or `SlHdrMetadata` structs, and `IntoPackets` encoding are all
available and work without allocation.

**No allocation.** All encoding and decoding is done without a heap. The `Iter`
associated type on `IntoPackets` is a state machine that owns the frame — no `Vec`,
no lifetime parameters.

**No unsafe code.** `#![forbid(unsafe_code)]`.

## Features

| Feature | Default | Description                                                  |
|---------|---------|--------------------------------------------------------------|
| `std`   | yes     | Enables `std` support; implies `alloc`                       |
| `alloc` | no      | Enables `alloc` without `std`; `Decoded<T,W>` uses `Vec<W>` |
| `serde` | no      | Derives `Serialize`/`Deserialize` on all public types        |

Without `alloc` or `std`, `Decoded<T, W>` stores up to 8 warnings in a fixed
`[Option<W>; 8]` array. Access is always through `iter_warnings()`, which is portable
across all build configurations.

## `no_std` builds

cartouche declares `#![no_std]`. All encoding is done through iterators over
stack-allocated state; all decoding takes caller-provided slices. Neither encoding nor
decoding touches the heap.

The `alloc` feature (implied by `std`) has two effects. First, `Decoded<T, W>`'s warning
storage switches from a fixed `[Option<W>; 8]` array to a `Vec<W>`, removing the 8-warning
cap. Second, `DynamicHdrInfoFrame::Unknown` retains the raw payload bytes in its `payload`
field, making unrecognised formats re-encodable; in bare builds the payload is discarded.
All encode and decode behaviour — including full HDR10+ and SL-HDR parsing — is otherwise
identical across build tiers.

## Stack position

cartouche is the InfoFrame encoding layer. concordance produces the negotiated
configuration; a planned crate will turn it into InfoFrames (and validate frames against
it), which cartouche encodes; the integration layer transmits and receives the resulting
packets.

```mermaid
flowchart LR
    piaf["piaf\n(EDID parser)"]
    conc["concordance\n(mode negotiation)"]
    cart["cartouche\n(InfoFrame encode/decode)"]
    build["config → InfoFrames\n(planned)"]
    integ["integration layer"]

    piaf -->|"DisplayCapabilities"| conc
    conc -->|"NegotiatedConfig"| integ
    integ -->|"constructs InfoFrames"| cart
    integ -.->|"configuration"| build
    build -.->|"InfoFrames"| cart
    cart -->|"[u8; 31] packets"| integ
```

## Out of scope

- **Building InfoFrames from a configuration, and validating them against it** — a
  separate crate's job; cartouche stays a codec that receiver-side code and capture
  decoders use without any configuration.
- **Transmission and reception** — cartouche produces and consumes bytes; the integration
  layer writes them into data island periods and reads them back.
- **CEC and SCDC** — other crates' protocols.

## Documentation

Extended documentation lives under [`doc/`](doc/).

- [`doc/architecture.md`](doc/architecture.md) — wire format, encode/decode abstraction, InfoFrame types, and design principles
- [`doc/data-island.md`](doc/data-island.md) — `decode_packet` and the packets that are not InfoFrames
- [`doc/setup.md`](doc/setup.md) — build, test, and fuzzing commands
- [`doc/testing.md`](doc/testing.md) — testing strategy and fuzz targets
- [`doc/roadmap.md`](doc/roadmap.md) — planned features and future work
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — how to contribute, and how releases reach the
  crates that depend on cartouche

## Verifying releases

Releases from v0.2.0 onwards are built on GitHub Actions and attested with
[SLSA Build Level 2](https://slsa.dev) provenance. To verify a release
`.crate` against its signed provenance, install the
[GitHub CLI](https://cli.github.com/) and run:

```sh
gh attestation verify cartouche-X.Y.Z.crate --repo ashlar-display/cartouche
```

Releases from before the repository moved to the `ashlar-display` organization (0.2.0 and
0.3.0) were attested under its previous owner, and verify against it:

```sh
gh attestation verify cartouche-X.Y.Z.crate --owner DracoWhitefire \
  --signer-repo DracoWhitefire/cartouche
```

The attested `.crate` is attached to each
[GitHub release](https://github.com/ashlar-display/cartouche/releases).

Releases after 0.2.0 are also uploaded through crates.io
[trusted publishing](https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html): the publish
workflow obtains a short-lived token via OpenID Connect instead of using a stored
API token. crates.io can also reject uploads made with an API token for this crate;
the badge above shows whether that setting is on. Each version's publishing details,
including the workflow run and commit, are available from the crates.io API:

```sh
curl -A "your-tool (contact)" https://crates.io/api/v1/crates/cartouche/X.Y.Z
# see .version.trustpub_data
```

0.1.0 and 0.2.0 were uploaded with an API token (0.1.0 by hand, 0.2.0 from CI); 0.1.0
carries no provenance and has no GitHub release.

## License

Licensed under the [Mozilla Public License 2.0](LICENSE).
