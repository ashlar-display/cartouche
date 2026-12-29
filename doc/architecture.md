# Architecture

## Role

`cartouche` encodes and decodes HDMI InfoFrames — the auxiliary metadata packets
transmitted in the data island periods between active video lines of the HDMI signal. The
negotiated video configuration cannot be signaled to the sink without correct InfoFrames:
the AVI InfoFrame communicates color space and colorimetry; the HDR InfoFrames communicate
mastering metadata and dynamic tone mapping; the HDMI Forum VSI communicates ALLM, the deep
colour indication and the 3D format.

Encoding and decoding are equally in scope. Decoding supports diagnostic tooling, protocol
inspection, receiver-side implementations, and any context where an InfoFrame needs to be
read off the wire and interpreted. Absence of an obvious use case is not grounds for
exclusion.

`cartouche` is a pure encoding/decoding library. It has no I/O. It does not know how
InfoFrames are transmitted or received; that is the integration layer's concern. It does
not know whether a constructed InfoFrame is consistent with the negotiated configuration,
nor how a configuration becomes InfoFrame fields; both belong to a planned crate that builds
InfoFrames from a configuration and validates frames against it with the same rules.

---

## Scope

cartouche covers:

- the AVI, Audio, HDR Static Metadata, Source Product Description, HDMI 1.4, HDMI Forum and
  HDR10+ Vendor-Specific InfoFrames,
- the other data island packets ([data-island.md](data-island.md)),
- HDR10+ and SL-HDR dynamic metadata as bytes ([dynamic-hdr.md](dynamic-hdr.md)),
- encoding every type to its wire packet representation,
- decoding every type from wire packet bytes,
- a unified `IntoPackets` encoding interface, an iterator of packets,
- structured decode warnings (checksum mismatch, reserved fields, out-of-range values)
  without discarding the decoded frame,
- checksum computation on encode and verification on decode,
- an `InfoFrame` top-level enum covering all known types and an `Unknown` catch-all.

The following are out of scope:

- **Building InfoFrames from a configuration, and validating them against it** — a planned
  separate crate, depending on cartouche and display-types (where the resolved
  configuration lives) and not on concordance. A configuration type, which will grow and
  change, does not belong in a pure codec that receiver-side code and capture decoders use
  without any configuration.
- **Transmission and reception** — cartouche produces and consumes bytes. The integration
  layer is responsible for writing those bytes into data island periods and reading them
  back.
- **CEC** — a separate protocol crate.
- **SCDC** — `culvert`.

---

## Dependencies

```
display-types  ──►  cartouche
```

`cartouche` depends only on `display-types` for shared HDMI vocabulary types
(`HdmiForumFrl`, color format enums, and similar). It does not depend on `concordance`,
`culvert`, `plumbob`, or any hardware abstraction crate.

`cartouche` is `#![no_std]` and does not require an allocator.

---

## The Wire Format

### Traditional InfoFrames

Every traditional InfoFrame (AVI, Audio, HDR Static Metadata, HDMI Forum VSI) is
transmitted as a single 31-byte packet:

```
Byte 0:    Header — Type Code   (1 byte)
Byte 1:    Header — Version     (1 byte)
Byte 2:    Header — Length      (1 byte, payload byte count, not including header or checksum)
Byte 3:    Checksum             (1 byte, computed such that sum of all 31 bytes = 0x00 mod 256)
Bytes 4–30: Payload             (up to 27 bytes)
```

The checksum covers all 31 bytes including itself. On encode it is computed from the
header and payload and written into byte 3. On decode it is verified; a mismatch is a
warning, not an error.

---

## The Two-Level Abstraction

### Typed structs (logical layer)

Each InfoFrame type is a typed Rust struct representing the full logical content of the
frame. Fields are named and typed; no raw bytes appear at this layer. Constructing a
frame means filling in the struct. Reading a decoded frame means reading its fields.

### `IntoPackets` (wire layer)

All InfoFrame types implement an `IntoPackets` trait that yields an iterator of
`[u8; 31]` wire packets:

```rust
pub trait IntoPackets {
    type Iter: Iterator<Item = [u8; 31]>;
    type Warning;
    fn into_packets(self) -> Result<Decoded<Self::Iter, Self::Warning>, EncodeError>;
}
```

`into_packets` mirrors the decode path: a value that cannot be written is an `EncodeError`,
with no packets; otherwise it returns `Decoded<Iter, Warning>` so that
encode-time anomalies (field values outside the defined range) are surfaced as warnings
rather than silently discarded. The transmission loop:

```rust
let encoded = frame.into_packets()?;
for warning in encoded.iter_warnings() {
    // handle encode warnings
}
for packet in encoded.value {
    transmit(&packet);
}
```

Every InfoFrame yields exactly one item. The interface is an iterator so that a type
spanning several packets can use the same loop.

No allocation is required for encoding. The iterator is a state machine that owns the
typed struct — `into_packets(self)` moves the frame into the iterator. The `Iter`
associated type carries no lifetime parameter. Callers that need to retain the frame
after encoding should clone it before calling `into_packets`.

### Decode

Decode is the inverse of encoding, at the same two levels.

Decode takes a `[u8; 31]` and returns a typed struct
plus any warnings:

```rust
impl AviInfoFrame {
    pub fn decode(packet: &[u8; 31]) -> Result<Decoded<AviInfoFrame, AviWarning>, DecodeError>;
}
```

The top-level decode entry point takes a single `[u8; 31]` and dispatches on the type
code, returning an `InfoFramePacket` — the packet-level decode result type:

```rust
pub fn decode(packet: &[u8; 31]) -> Result<Decoded<InfoFramePacket, Warning>, DecodeError>;
```

`InfoFramePacket` is distinct from `InfoFrame` (the encode-path type): it also names what
is recognised and not read, such as AMD's FreeSync data.

---

## The `InfoFrame` Enum

The encode-path type. Used by callers that hold a collection of fully assembled frames
and need to transmit them:

```rust
#[non_exhaustive]
pub enum InfoFrame {
    Avi(AviInfoFrame),
    Audio(AudioInfoFrame),
    HdrStatic(HdrStaticInfoFrame),
    Spd(SpdInfoFrame),
    HdmiVsi(HdmiVsi),
    HdmiForumVsi(HdmiForumVsi),
    Hdr10PlusVsif(Hdr10PlusVsif),
    Unknown { packet: [u8; 31] },
}
```

`InfoFrame` implements `IntoPackets`. Dispatching over the enum gives a uniform encoding
path regardless of frame type.

`Unknown` carries the whole 31-byte packet and sends it unmodified. Nothing is discarded or
recomputed.

---

## The `InfoFramePacket` Enum

The decode-path type. Returned by the top-level `decode` function when dispatching a
single wire packet:

```rust
#[non_exhaustive]
pub enum InfoFramePacket {
    Avi(AviInfoFrame),
    Audio(AudioInfoFrame),
    HdrStatic(HdrStaticInfoFrame),
    Spd(SpdInfoFrame),
    AmdFreeSync { packet: [u8; 31] },
    HdmiVsi(HdmiVsi),
    HdmiForumVsi(HdmiForumVsi),
    Hdr10PlusVsif(Hdr10PlusVsif),
    DolbyVisionVsif { packet: [u8; 31] },
    Unknown { packet: [u8; 31] },
}
```

`AmdFreeSync` and `DolbyVisionVsif` name frames that are recognised and not read, and hold
the whole packet. The other variants hold the fully decoded frame, identical to what the
per-type `decode` method returns. The `Unknown` variant covers packets whose type code is
not recognised.

---

## Decode Error Handling

### Checksum

The checksum byte is verified on decode. If the sum of all 31 bytes is not 0x00 mod 256,
a `ChecksumMismatch { expected: u8, found: u8 }` variant is attached to the decoded
result. The frame is still returned; the caller decides whether to act on it. This follows
the piaf and concordance pattern: a suspicious but parseable input is a warning, not a
parse failure.

On encode, the checksum is computed from scratch. The input struct carries no checksum
field; the byte is always derived, never round-tripped from user data.

### Unknown type codes

A packet whose type code does not correspond to a known InfoFrame type decodes to
`InfoFramePacket::Unknown`, which holds all 31 bytes. Nothing in it is read, so no checksum
is verified and no warning attached.

### Out-of-range field values

Fields that contain values outside the specified range (a reserved colorimetry code,
an undefined EOTF value) decode to their typed
representation where possible and attach a warning. Where no typed representation exists
for the value (e.g. a reserved enum discriminant), an `UnknownEnumValue` warning variant
carries the raw byte. The frame is still returned.

### Truncated input

The `length` field in the packet header declares the number of payload bytes. Since the
input buffer is always exactly `[u8; 31]`, truncation is not a buffer-overrun check —
it is a validity check on the `length` field itself: if `length > 27` (the maximum
payload capacity of a 31-byte packet) the packet cannot be decoded. For a single packet
this is the one hard error, `DecodeError::Truncated { claimed: u8 }`, and all other
anomalies are warnings; an SPD, HDMI 1.4 or HDR10+ Vendor-Specific InfoFrame of another
version, or too short for its content, is also an error. Dynamic metadata that does
not parse is `DecodeError::MalformedPayload`.

### Warning types

Each InfoFrame type has its own warning enum — `AviWarning`, `AudioWarning`,
`HdrStaticWarning`, `HdmiForumVsiWarning`, and so on. This is the `W`
parameter in both `Result<Decoded<Self, W>, DecodeError>` (decode) and
`Decoded<Self::Iter, W>` (encode). Per-frame enums allow callers that work with a
specific type directly to exhaustively match without an `_ =>` arm.

All per-frame warning enums share a common set of variants:

- `ChecksumMismatch { expected: u8, found: u8 }` — packet checksum does not verify.
- `ReservedFieldNonZero { byte: u8, bit: u8 }` — a reserved field is set.
- `UnknownEnumValue { field: &'static str, raw: u8 }` — a field contains a value not
  defined by the standard at the time cartouche was written.

The top-level `decode` function, which dispatches on the type code, uses a unified
`Warning` enum that wraps the per-frame types:

```rust
#[non_exhaustive]
pub enum Warning {
    Avi(AviWarning),
    Audio(AudioWarning),
    HdrStatic(HdrStaticWarning),
    HdmiForumVsi(HdmiForumVsiWarning),
    Hdr10PlusVsif(Hdr10PlusVsifWarning),
}
```

Callers using the top-level dispatch receive `Warning`; the wrapped per-frame variant is
accessible by matching.

The common variants (`ChecksumMismatch`, `ReservedFieldNonZero`, `UnknownEnumValue`) are
duplicated across each per-frame enum rather than factored into a shared inner type. A
`Common(CommonWarning)` variant in each per-frame enum would eliminate the duplication but
add an extra match level at every call site. Three shared variants do not justify that
cost; the duplication is intentional.

### Warning storage in `Decoded<T, W>`

`Decoded<T, W>` keeps its warnings private, as every crate of the stack does: a feature may
change the storage, never the API. Cargo turns a feature on for every crate of a build once
one asks, so a public field whose type depended on `alloc` would stop a `no_std` user's
code compiling.

```rust
pub fn iter_warnings(&self) -> impl Iterator<Item = &W>;
pub fn warnings_dropped(&self) -> u16;
```

With `alloc` the storage is a `Vec<W>` and nothing is dropped. Without it eight warnings are
kept and the rest counted: a packet with many reserved bytes set draws more than 8, and
each decoder pushes the anomalies that matter most first.

Unlike piaf's alloc build, which uses a type-erased `Arc<dyn Error + Send + Sync>` to
keep the warning channel open for extension handlers, cartouche uses `Vec<W>` directly.
The warning set is closed and fixed by the standards; there are no extension handlers, so
type-erasure adds complexity without benefit.

---

## InfoFrame Types

### AVI InfoFrame

The most information-dense InfoFrame and the most important for correct display. Carries
the color space, colorimetry, quantization range, aspect ratio, active format, VIC, and
pixel repetition count. A correctly configured AVI InfoFrame is required for the sink to
display the signal correctly.

`ExtendedColorimetry` can say that the colorimetry is named in a further field, the
additional colorimetry. The crate does not read or write that field: such a frame goes out
without saying which colorimetry it is.

Notable complexity:

- The extended colorimetry field is only valid when the primary colorimetry field is
  set to `Extended`; decode must reconstruct the intended colorimetry from both fields
  together.
- The bar data fields (top/bottom/left/right bar pixel counts) are present only when
  their respective "bar data present" flags are set; unused fields contain undefined bytes
  that must not be interpreted.
- The RGB quantization range field applies only when the color space is RGB; YCC
  quantization has its own field.

### Audio InfoFrame

Carries channel count, coding type, sample frequency, sample size, channel allocation,
LFE playback level, and downmix inhibit. Required for the sink to configure its audio
decoder and speaker mapping correctly.

The coding type field has a `ReferToStream` value that defers to the audio stream's own
header; this is the common case for compressed formats. The sample frequency and size
fields similarly have `ReferToStream` variants.

### HDR Static Metadata InfoFrame

Carries the EOTF (Electro-Optical Transfer Function) and the HDR static metadata as
defined in CTA-861. The static metadata includes display mastering luminance, primaries,
white point, and content light level (MaxCLL / MaxFALL). Required for HDR10 and HLG
content.

The metadata type field selects among several static metadata descriptor types defined
by CTA-861. Type 1 (SMPTE ST 2086 mastering display metadata + MaxCLL/MaxFALL) is the
common case for HDR10.

### HDMI Forum Vendor-Specific InfoFrame

Carries ALLM (Auto Low Latency Mode), the deep colour indication (bits per component) and,
for 3D video, the 3D format. The FRL rate, VRR and DSC have no field in this frame: they are
sink capabilities in the HDMI Forum VSDB.

---

## `no_std` Compatibility

`cartouche` declares `#![no_std]` and `#![forbid(unsafe_code)]`. All encoding is done
through iterators over stack-allocated state; all decoding takes caller-provided slices.

The `alloc` feature (implied by `std`) has two concrete effects on the API:

1. `Decoded<T, W>` switches its warning storage from a fixed `[Option<W>; 8]` array to a
   `Vec<W>`, removing the 8-warning cap. See the "Warning storage in `Decoded<T, W>`"
   section above for the full layout.

2. `SlHdrBody` keeps the SL-HDR `extension`, whose length varies, only in `alloc`/`std`
   builds. In bare `no_std` builds its bytes are consumed and discarded, and decoding warns
   with `DynamicHdrWarning::DataNotRetained`.

All other encode and decode behaviour is identical across all three build tiers.

A `serde` feature flag (optional, no implied `std`) enables `Serialize` and `Deserialize`
on all public types, matching the convention of the sibling crates. It has no effect on
encoding or decoding behaviour.

---

## Design Principles

- **Complete coverage.** Every field of an InfoFrame or packet that public sources document
  is represented, and bytes they do not explain are carried as they are. No field is omitted because it seems niche or unlikely
  to be needed. What is relevant to the caller is the caller's decision, not cartouche's.
- **Typed fields, not raw bytes.** Every InfoFrame field is a named, typed Rust value.
  Color spaces are enums, not integers. A value too wide for
  its field is refused on encode, never cut to fit. Raw
  bytes appear only where public sources do not say what they mean, and there they are
  preserved exactly, except after a reserved HDMI video format, where non-zero bytes are
  warned about and not kept.
- **Warnings without data loss.** Anomalous input (bad checksum, reserved field,
  out-of-range value) produces a warning, not an error. On decode the warning is attached
  to the returned frame; on encode it is attached to the returned `Decoded`. The caller
  receives the data and the warning. The hard errors are a packet no frame can be made of:
  a length or version that cannot be read.
- **Checksum is a wire detail.** The checksum byte is computed from the rest of the
  frame on encode and verified on decode. It is not a field in the typed struct; callers
  do not set or read it. It is always correct on encode; a mismatch on decode is reported
  as a warning.
- **No I/O.** cartouche produces and consumes bytes. When and how those bytes move across
  a wire is never cartouche's concern.
- **No allocation.** All encoding and decoding is done without a heap. The integration
  layer may choose to collect packets into a `Vec`; cartouche does not need to.
- **No unsafe code.** `#![forbid(unsafe_code)]`.
- **Types that can grow.** All public enums, and all public structs with public fields but
  two, are `#[non_exhaustive]`, so that variants and fields can be added without breaking
  callers. A caller builds a frame from its `Default` or `new` and assigns the fields. The
  two are `RgbPrimaries`, three colours and no more, and `Decoded`, which has private
  fields.
- **Variants that can grow, and closed ones.** The struct variants of each frame's and
  packet's own warning enum, of `DecodeError` and of `EmpAssemblyError` are
  `#[non_exhaustive]`: only cartouche builds them, and one may gain a field. The others are
  not. `Warning`'s each hold one such warning whole. Callers build `HdmiVideoFormat::Stereo` and
  `StaticMetadata::Unknown`, for example, and each holds all that its code gives a meaning to
  or carries the rest as bytes; a code that gains a meaning gets a variant of its own. The
  variants of `InfoFramePacket` and `DataIslandPacket` hold the whole packet. `EncodeError`'s
  are for an implementation of `IntoPackets` outside the crate to build too.
- **Full test coverage.** Every InfoFrame type has round-trip tests covering every field
  variant, every warning condition, and checksum behaviour. The coverage ratchet in CI
  enforces that coverage does not regress.
- **Fuzz-tested decode paths.** The decode path accepts arbitrary bytes and must never
  panic. Fuzz targets verify two invariants: any single 31-byte input either decodes
  successfully (possibly with warnings) or returns `DecodeError::Truncated` — no other
  outcome is acceptable; and encode followed by decode is identity for well-formed
  frames.
- **Attested releases.** From 0.2.0, every release is published through a GitHub Actions
  workflow that signs the `.crate` package with [SLSA Build Level 2](https://slsa.dev)
  provenance, and releases after 0.2.0 use crates.io trusted publishing. Verify with
  `gh attestation verify <file> --repo ashlar-display/cartouche` (0.2.0 and 0.3.0, from
  before the move to the `ashlar-display` organization: see "Verifying releases" in the
  README). 0.1.0 was uploaded by hand, without provenance.
