# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Breaking changes

- The struct variants of each frame's and packet's own warning enum (`AviWarning` and the like),
  of `DecodeError` and of `EmpAssemblyError` are `#[non_exhaustive]`, so that one can gain a field without breaking callers. A pattern that
  takes one apart needs `..`, and code outside the crate can no longer build one, in an
  `assert_eq!` for example: use `matches!`.

### Changed

- `hdr_static::Eotf` is display-types' `Eotf`, re-exported from the same path with the same
  variants and serialized form, so that a negotiated configuration's transfer function goes into
  the frame as it is. Its codes are display-types' too (`Eotf::code`, `Eotf::from_code`).
- An `AviInfoFrame` with a `ColorFormat` this version has no code for is refused with
  `EncodeError::FieldOutOfRange`, where it was sent as RGB. No format that exists today is
  affected.

## [0.5.0] - 2026-12-25

### Breaking changes

- `AviInfoFrame`, `AudioInfoFrame`, `HdmiForumVsi`, `HdrStaticInfoFrame` and
  `StaticMetadataType1` are `#[non_exhaustive]`, so that fields can be added without
  breaking callers. They can no longer be built as struct literals, also not with
  `..Default::default()`, and a pattern that takes one apart needs `..`. Start from `new()`,
  a `const fn`, or `Default`, and assign: `let mut frame = AviInfoFrame::new();
  frame.vic = 16;`. `HdrStaticInfoFrame` has `new(eotf, metadata)` and no `Default`. A field
  that is forgotten is no longer a compile error: `AviInfoFrame::new` and
  `AudioInfoFrame::new` say what zero sends.
- The HDMI Forum VSIF is the frame senders write: a version byte after the OUI, then ALLM in
  bit 1, the deep colour indication and the 3D format, with a length of 5 or more (`padding` gives the longer 2D lengths). 0.4.0 had
  no version byte and put ALLM in bit 7 of the byte after the OUI, so a sink read it as off.
  `HdmiForumVsi` has `allm`, `deep_color`, `three_d` (`ThreeD`) and `padding`; its FRL rate, FAPA, FVA,
  VRR, `M_VRR` and DSC fields are gone, as no sender or receiver has them in this frame.
  `HdmiForumVsiWarning` gains `UnexpectedHeader`.
- The Audio InfoFrame is read and written where senders put its fields. 0.4.0 had the coding
  type one bit low (AC-3 went out as LPCM), the LFE playback level where the level shift
  value belongs, and its codes for 0 dB and +10 dB swapped.
- `AudioInfoFrame` has `level_shift`.
- The HDR Static InfoFrame has the descriptor ID in PB2 and the metadata from PB3, as
  senders write it. 0.4.0 put the ID in PB1, so every value was a byte early.
  `StaticMetadata::Unknown` holds 25 bytes and the frame's `length`.
- `StaticMetadataType1::display_primaries` replaces `primaries_green`, `primaries_blue` and
  `primaries_red`: senders disagree on which colour comes first.
- The AVI, Audio, HDR Static and HDMI Forum VSI encoders refuse a value its field cannot
  hold (`EncodeError::FieldOutOfRange`). 0.4.0 cut or clamped it and reported success: AVI
  `active_format_aspect_ratio` and `pixel_repetition`; Audio `channel_count` outside 2 to 8 and `coding_ext`; HDR Static
  `descriptor_id`, also 0 in `Unknown`, which read back as Type 1.
- `EncodeError::OutsideStandard`, for HDR10+ and SL-HDR metadata that could be written and
  that the standard or a rule does not allow, with the value and the HDR10+ window.
  `FieldOutOfRange` is what cannot be written at all.
- `DecodeError::MalformedPayload` says why, in `fault` (`PayloadFault`).
- `Decoded::warnings` and `Decoded::num_warnings` are private: read warnings with
  `iter_warnings()`. Without `alloc`, `warnings_dropped()` counts those past the eighth,
  which 0.4.0 dropped with no sign.
- `SlHdrBody` has `repetition_period`, which a message with message idc 1 carries in 17 bits
  where another has its persistence flag. Such a message was read and written with the
  flag, so everything after it was 16 bits out. Its original picture info follows its flag.
- `SlHdrOptions` has `original_picture_info_follows_its_flag`, for the receiver that reads it
  there in every message.
- An AVI `vic` over 127 is sent whole, in a version-3 InfoFrame, and read whole; in a frame
  of an earlier version it is read whole with a warning. 0.4.0 cut it to 7 bits, sending or
  reading another mode.
- `SlHdrBody` has `extension_not_retained`. Without `alloc`, 0.4.0 wrote a decoded message
  back without its extension and reported success; `encode` now refuses it until the field
  is cleared.
- The type-0x20 Dynamic HDR InfoFrame is removed: no surveyed source sends it. Gone are
  `DynamicHdrInfoFrame`, `DynamicHdrFragment`, `DynamicHdrIter`, the `DynamicHdr` variants
  of `InfoFrame`, `Warning` and `InfoFramePacket::DynamicHdrFragment`, the
  `DecodeError::EmptySequence` variant and, of `DynamicHdrWarning`, the sequence warnings and
  `ChecksumMismatch` and `ReservedFieldNonZero`, which nothing raises any more. A
  type-0x20 packet decodes as `Unknown`. `Hdr10PlusMetadata` and `SlHdrMetadata` remain, as
  codecs of metadata bytes.
- `decode` returned `Ok(Unknown)` for every type-0x83 packet and every Vendor-Specific
  InfoFrame with the HDMI or the HDR10+ OUI. It now returns their own variants (see Added),
  and an error for one of another version or too short for its content.
- `InfoFrame::Unknown` and `InfoFramePacket::Unknown` hold the whole 31-byte `packet` in
  place of `type_code`, `version` and `payload`, which dropped the length and checksum
  bytes. Encoding sends it unchanged and no longer computes a length or checksum.
- `Hdr10PlusMetadata` is rewritten to the layout public implementations read and write:
  0.4.0 could not decode real HDR10+ metadata. The data now starts at its ITU-T T.35 header,
  which the type holds; `application_version` replaces `application_mode` and the switching
  flag; window geometry is `Hdr10PlusWindow::geometry`; `color_saturation_weight` is a field
  of each window; `tone_mapping_flag`, `knee_point` and `bezier_curve_anchors` are one field,
  `tone_mapping: Option<ToneMapping>`; `BezierAnchors::anchors` holds 15; the presence flags
  of the peak luminance tables are gone. The HDR10+ types are `#[non_exhaustive]`: build one
  from its `Default` and assign.
- `decode` warns about, and `encode` refuses, what 0.4.0 wrote and read in silence: a
  header that is not the format's, an HDR10+ version other than 0 or 1, values outside the
  standards' ranges (and a targeted maximum luminance over 10000) and data HDR10+ version 1
  does not allow, such as ten percentiles. `ValueLimits::FieldWidths` in the options lets
  `encode` write them. `Hdr10PlusMetadata::default()` is a version 1 message with one
  window and the nine recommended percentages.
- The SL-HDR types are `#[non_exhaustive]`: build one from its `Default` and assign.
  `SlHdrBody` and `SlHdrExtension` are exported.
- `SlHdrMetadata::sl_hdr_cancel_flag` is removed: `body: None` means cancelled.
- `SlHdrBody::sl_hdr_payload_mode` is removed: the variant of `payload` says it.
- An SL-HDR message of an unknown payload mode is read up to its payload only: it has no
  extension, `DataNotRetained` says the rest was not read, and `encode` refuses it. 0.4.0
  read the extension out of the unknown payload.
- `SlHdrMode1`'s uniform sampling flags are removed and `SlHdrTable127::x` is an `Option`:
  `None` means uniform sampling.
- `IntoPackets::into_packets` returns `Result`: a value that cannot be written is the new
  `EncodeError`, with no packets.
- With the `serde` feature, do not read HDR10+ or SL-HDR metadata serialized by 0.4.0. In
  a format that names its fields (JSON, for example) it fails to deserialize: a type that
  lost a field refuses unknown fields. A positional format has no names to refuse, and can
  read old data as a different value, an SL-HDR cancel among them.

### Added

- `StaticMetadataType1::rgb_primaries`: the HDR static primaries by colour, told from their
  coordinates.
- `Hdr10PlusMetadata::encode` and `SlHdrMetadata::encode` write metadata into a caller's
  buffer.
- The SL-HDR gamut mapping block: `SlHdrBody::gamut_mapping`, which 0.4.0 neither read nor
  wrote, with `SlHdrOptions` for the mastering gamut a message does not state.
  `DynamicHdrWarning` gains `MasteringGamutAssumed`.
- `DynamicHdrWarning::DataNotRead`: bytes after HDR10+ or SL-HDR metadata, or set padding
  bits, were dropped with no warning.
- The HDR10+ Vendor-Specific InfoFrame: `hdr10plus_vsif::Hdr10PlusVsif`, with a variant in
  `InfoFrame`, `InfoFramePacket` and `Warning`. It is `#[non_exhaustive]`: build one from its
  `Default` and assign. Its packets decoded as `Unknown` before.
- `Display` and `core::error::Error` for `EncodeError`, `DecodeError` and
  `EmpAssemblyError`.
- `UnexpectedHeader` on the AVI, Audio and HDR Static warnings, for a version or length that
  no surveyed sender writes.
- `ReservedBitsSet` on the AVI, Audio, HDR Static and HDMI Forum VSI warnings, for a
  non-zero byte that decoding does not read and so drops.
- `SlHdrRules`, and `DynamicHdrWarning::Required`.
- `Hdr10PlusRules`: the looser and stricter rules of single implementations, each a setting.
- `ValueLimits`, and `DynamicHdrWarning::NotAllowedInVersion`.
- `Hdr10PlusOptions`, with `decode_with` and `encode_with`, for the two places HDR10+
  implementations differ. `DynamicHdrWarning` gains `UnexpectedHeader` and
  `ValueOutOfRange`.
- `decode_packet`, for data island packets of any type, and the General Control Packet
  (`data_island::GeneralControl`, type 0x03). `Warning` gains
  `GeneralControl`, `AudioClockRegeneration`, `Acp`, `Isrc`, `GamutMetadata`, `Spd` and
  `HdmiVsi`; `InfoFrame` gains `Spd` and `HdmiVsi`.
- The Audio Clock Regeneration packet (`data_island::AudioClockRegeneration`, type 0x01).
- The ACP, ISRC1 and ISRC2 packets (types 0x04 to 0x06), and `decode_packet_with` to choose
  the order of ISRC1's flags.
- The gamut metadata packet (`data_island::GamutMetadata`, type 0x0A).
- Single Extended Metadata Packets (`data_island::EmpPacket`, type 0x7F): the first and
  last flags, the sequence index and the body. `Warning` gains `Emp`.
- Writing an extended metadata set (`data_island::EmpSet`): its header and data, split
  over as many packets as it needs, with `EmpEncodeOptions` for the padding of the last.
- Reading a set from its packets (`data_island::EmpAssembler`), into a buffer the caller
  lends, with `EmpAssemblyError`. Whether a set with packets missing or out of order is
  refused or returned with warnings is a setting (`BrokenSets`).
- The video timing set (`data_island::Vtem`: VRR, QMS and FVA) and the compressed video
  transport set (`data_island::Cvtem`: the DSC picture parameter set), written and read.
- The new types are `#[non_exhaustive]` too, `SpdInfoFrame`, `HdmiVsi` and those of
  `data_island` among them: start from `Default` and assign (`EmpSet::new` for a set).
- The SPD InfoFrame (`spd::SpdInfoFrame`, type 0x83). AMD's FreeSync data, which shares the
  type, decodes to `InfoFramePacket::AmdFreeSync`. Both decoded to `Unknown` before.
  `DecodeError` gains `UnsupportedVersion` and `LengthTooShort`.
- The HDMI 1.4 Vendor-Specific InfoFrame (`hdmi_vsi::HdmiVsi`): `HDMI_VIC` and 3D. It
  decoded to `Unknown` before. Dolby Vision's frame, which has the same OUI and a
  length of 24, decodes to `InfoFramePacket::DolbyVisionVsif`.
- `dynamic_hdr` exports the HDR10+ metadata types and the SL-HDR ones, so a caller can
  name and build them.
- `Display` for every warning type.

### Fixed

- The documentation of `StaticMetadataType1::min_mastering_luminance` gave its unit as
  cd/m². It is 0.0001 cd/m²; the value was and is sent as given.
- The `expected` value of every `ChecksumMismatch` warning was wrong: it was computed
  from bytes that included the checksum received and left out the last one.
- HDR10+ encoding wrote a bitstream that decoded wrongly when a flag and the data it
  announces disagreed (the knee point, either actual peak luminance table, the colour
  saturation weight). Those states can no longer be expressed.
- SL-HDR encoding did the same when the cancel flag and the presence of the parameter
  block disagreed, the payload mode and the payload, the switching flag and the application
  mode, or a uniform sampling flag and the table's X values.
- Encoding HDR10+ or SL-HDR metadata with a value the bitstream cannot hold truncated it
  without a warning or panicked. `encode` returns
  `EncodeError::FieldOutOfRange`.
- HDR10+ or SL-HDR entries past a table's count were left out without a word. `encode`
  returns `EncodeError::DataBeyondCount`.
- `SlHdrTable127` could not be deserialized from a positional serde format; serializing one
  with a `count` over 127 panicked, and one with entries past its count lost them. It now
  deserializes, and the other two are serialization errors.
- Decoding an HDR10+ actual peak luminance table of more than 25 rows or columns read the
  rest of the payload from the wrong place; it is now `MalformedPayload`.
- The documentation attributed HDR10+ to ETSI TS 103 433, which is where SL-HDR comes from.
- Without `alloc`, decoding dropped an SL-HDR extension without a warning. It now warns
  with `DynamicHdrWarning::DataNotRetained`.

### Internal

- Fuzzing runs the shared workflow in `ashlar-display/.github`: the corpus commit is signed,
  and it replaces each target's corpus, so inputs that minimisation drops are removed.
- Mutation testing (cargo-mutants) runs the shared workflow in `ashlar-display/.github`: on
  pull requests for the changed lines, weekly in full.

## [0.4.0] - 2026-12-21

### Breaking changes

- **Requires display-types 0.8.1** (the requirement was `>=0.4.3, <0.7`), so cartouche builds
  alongside piaf 0.11 and concordance 0.5. The `ColorFormat`, `HdmiForumFrl` and
  `HdmiDscMaxSlices` in cartouche's API are now display-types 0.8's: a project that names
  display-types itself moves to 0.8 with it.

### Internal

- Coverage runs the shared steps in `ashlar-display/.github`, and the ratchet commit is signed.
- Coverage runs in its own `coverage.yml`.
- Release Tag and Publish use the shared workflows from `ashlar-display/.github`. Release
  Tag waits for CI, coverage and fuzzing; publish runs `ci.yml` itself on the release
  tag and refuses a git dependency. Releases verify with `gh attestation verify` as before.
- **Release Prep calls the shared workflow in `ashlar-display/.github`** (pinned to v1.0.0),
  which the crates keep in one place. Besides `cargo semver-checks`, it finds breaking changes
  that the check cannot see: a public dependency whose requirement no longer accepts a release
  the last one accepted, and a `### Breaking changes` heading under `[Unreleased]`; either one
  makes the release at least minor. A requested minor bump is no longer refused for a breaking
  change, and the checkout keeps no git credentials while the crate builds.
- **The documentation is cleaned up.** The doc comments and the architecture document no longer
  suggest they were derived from non-public standards.

## [0.3.2] - 2026-11-30

### Added

- **docs.rs marks the items that need a feature** (`alloc`, `std`, `serde`) with the
  `doc_cfg` badge, enabled only in docs.rs builds.

### Changed

- **Accepts display-types 0.6** (the requirement is `>=0.4.3, <0.7`), so cartouche builds
  alongside piaf 0.8 and concordance 0.4. It uses none of the display-types types that
  changed in 0.6.
- **The README's Ashlar block links the stack's crate list** instead of naming every crate,
  so it no longer goes stale on crates.io when a crate is added.

### Fixed

- **The `roundtrip` example runs again**: its Dynamic HDR part decoded format identifier
  0x04 and expected an `Unknown` frame, but since 0.2.0 that identifier decodes as HDR10+,
  so the example panicked with `MalformedPayload`. It now uses an identifier cartouche
  does not type. CI only built the example, so the panic went unnoticed.
- **The README's examples compile against the current API.** The encode/decode example
  took `decoded.value` before reading `decoded`'s warnings, so it did not compile; the
  `decode` dispatch example did not import `InfoFramePacket` and had no `_` arm, which a
  `#[non_exhaustive]` enum needs.

### Internal

- **The tests build without `alloc`** and pass `clippy --all-targets`: the tests and
  imports that need `alloc` are gated on it, the audio checksum test searches the warnings
  without collecting them, and the `roundtrip` example declares `required-features =
  ["alloc"]`, so `cargo test --no-default-features` runs the 98 library tests that need no
  allocator. A test that writes bit fields keeps its grouped binary literal under
  `#[expect]` with the reason, and a table test uses struct update syntax.
- **A test that an oversized Dynamic HDR sequence stays within the payload buffer**: 2300
  bytes of chunks decode without panicking, and the kept payload is within the 2200-byte
  buffer.
- **The coverage baseline is 99.01%, measured with Rust 1.100**: Rust 1.100 counts the
  same code's lines differently from 1.99 (1517 lines instead of 1550, from a clean
  `target/`), which measures 98.95% where 1.99 measured 99.16%. The lines left uncovered
  are unreachable match arms, a fallback for future `ColorFormat` variants, and two paths
  whose behaviour is to be redesigned rather than pinned by tests.
- **The README's Rust examples run as doctests** (`ReadmeDoctests` in `lib.rs`, compiled
  only for `cargo test`): the encode/decode example round-trips its frame and asserts the
  result, the dispatch example decodes a packet, and the transmission loop compiles inside
  a hidden function. That is how the errors above were found.
- **The published `.crate` holds only what the crate needs**: `include` in `Cargo.toml`
  limits it to the sources, `doc/`, the README, changelog and license; it also shipped the
  CI workflows, Dependabot configuration, coverage baseline, `.gitignore`,
  `CONTRIBUTING.md` and the example.
- **The documentation is built as docs.rs builds it, weekly**: `docs.yml` runs
  `cargo doc --all-features` with nightly and `--cfg docsrs` (and `-D warnings`), so a
  nightly change to the `doc_cfg` feature badges shows up before it breaks a docs.rs build.
- **CI runs with a read-only token by default**: `ci.yml` sets `permissions: contents: read`;
  the coverage job keeps the write permissions it needs to open its ratchet PR. The test job
  ran with the repository's default token permissions.
- **CI's test job does not keep the checkout's git credentials** (`persist-credentials:
  false`); it never pushes. The coverage job keeps them to push its ratchet branch.
- **CI fails on a `[patch]` section in `Cargo.toml`**, on `main` and in the publish
  workflow's `verify` job: `cargo package` drops it, so a release built with one would not
  build from crates.io.
- **Clippy lints the tests and the example too, in every feature set**: `--all-targets`,
  once each with the default features, none, `alloc` only and `serde`, in CI and in the
  publish workflow's `verify` job; it linted only the library with the default features.
- **rustdoc runs with every feature and `-D warnings`**, as docs.rs builds, in CI and in
  the publish workflow's `verify` job: `-D missing_docs` alone let broken intra-doc links
  through, and the `serde` items were not checked.
- **The tests run in every feature set**, also with `alloc` only and with no default
  features, and **the `roundtrip` example runs**, in CI and in the publish workflow's
  `verify` job; those builds and the example were only compiled, which is how the
  example's panic went unnoticed.
- **The `no_std` builds target a bare-metal target** (`thumbv7em-none-eabi`), in CI and in
  the publish workflow's `verify` job; on the host, `std` was still there for a dependency
  that pulls it in, so the builds did not show that the crate needs none.
- **The MSRV is checked**: an `MSRV` job in CI and in the publish workflow (which waits for
  it) runs the tests in every feature set and the bare-metal builds on the `rust-version`
  from `Cargo.toml` (1.85) with `cargo msrv verify`; the crate declared it, and nothing
  checked it.
- **The coverage job's cache is keyed on the Rust version** as well as `Cargo.lock`, so a
  `target/` built by an older Rust is not restored: `cargo llvm-cov clean --workspace`
  leaves its instrumented binaries behind, and the report would count their lines as
  uncovered (it did so in other Ashlar crates after the update to Rust 1.100).
- **The fuzz workflow runs with a read-only token by default**, and its fuzz job without
  the checkout's git credentials; the corpus job keeps both, to push its PR.
  `fuzz/.gitignore` also covers the fuzzer's coverage output.
- **`doc/setup.md` lists the checks CI runs**: clippy and the tests in every feature set,
  rustdoc with every feature, the example, the bare-metal `no_std` builds and the MSRV
  check; it says which feature sets coverage measures, and its tolerance in percentage
  points.
- **`doc/testing.md` describes the builds** CI runs the tests in, the example run and the
  README doctests.
- **`CONTRIBUTING.md` matches the CI checks** (clippy over all targets in every feature set,
  rustdoc with `-D warnings`, the example, the bare-metal builds, the MSRV, a tolerance of
  0.1 percentage points), states the provenance rule for claims about HDMI behaviour, and
  has a publishing section.
- **The README has Out of scope and License sections**, and its documentation list links
  `CONTRIBUTING.md`.
- **HDR10+ decoding iterates over the windows and anchors** instead of indexing them, as
  Rust 1.100's clippy requires (`needless_range_loop`); the bounds checks before the loops
  are unchanged.
- **The docs say how coverage is measured**: `doc/testing.md` has a coverage section, and
  `doc/setup.md` says to measure the baseline with the Rust version CI uses, since versions
  count lines differently. The README's examples sit under a Usage heading, Documentation
  comes before Verifying releases, and the dispatch example asserts it takes the AVI arm.

## [0.3.1] - 2026-11-02

### Changed

- **`display-types` requirement widened to `>=0.4.3, <0.6`**, so both 0.4.3 and 0.5 are
  accepted, as in hdmi-hal. The display-types items cartouche uses are the same in both, so this
  is not a breaking change: an existing dependency on display-types 0.4 keeps resolving, and
  one on 0.5 now lines up with cartouche's.
- **Part of Ashlar** — the README now opens with a block naming the
  [Ashlar](https://ashlar-display.org) stack and linking the other crates in it. Keywords
  are aligned across the stack, with `ashlar` and `hdmi` on every crate; `ashlar` and `hdr`
  are added, `display` and `hardware` are dropped. Categories: `parser-implementations` is
  replaced by `no-std` and `no-std::no-alloc` (`encoding` already covers both directions).
  The crate's `homepage` is now the Ashlar website.

- `doc/roadmap.md` drops its "Shipped" section, a stale copy of what this changelog
  records; the roadmap lists only what is planned.
- **Moved to the `ashlar-display` organization** — the repository is now
  `ashlar-display/cartouche` (the old URLs redirect), and `repository` points there.
  Releases are attested and published from the new repository; 0.2.0 and 0.3.0, attested
  before the move, verify with `--owner DracoWhitefire --signer-repo
  DracoWhitefire/cartouche` (see "Verifying releases" in the README). The code of conduct
  is now the organization's, shared by every Ashlar repository; the repository's own copy
  is removed.

## [0.3.0] - 2026-10-18

### Changed

- **`display-types` updated to 0.4** — tracks DisplayID 2.x support added in `piaf` 0.4.1.

### Fixed

- `DynamicHdrInfoFrame::decode_sequence` — replaced two `match ... { Ok(v) => v, Err(e) => return Err(e) }`
  blocks with `?`, fixing a `clippy::question_mark` failure under current toolchain lints.
- `Arr127` (internal `serde` deserialization helper in `slhdr.rs`) — dropped its unused length
  field; the count was already sourced from the sibling `count` field on `SlHdrTable127`, so
  this was genuine dead code, not just an unused-but-needed value.

### Internal

- **CI builds with `--locked`** — every cargo command in CI and the publish workflow uses
  `Cargo.lock` as committed, so a lock file that no longer matches the manifests fails the
  build instead of being re-resolved silently. `fuzz/Cargo.lock` still recorded cartouche
  0.1.0 and display-types 0.3.1 and is refreshed.
- **Publishing uses crates.io trusted publishing** — `publish.yml` obtains a short-lived
  token through OIDC (`rust-lang/crates-io-auth-action`, revoked at the end of the job, and
  short-lived regardless) instead of the long-lived `CARGO_REGISTRY_TOKEN` secret. The
  upload job runs in the `release` environment, which only `v*` tags can deploy to and
  which requires a maintainer's approval. Quality gates moved to a separate `verify` job,
  so no dependency build scripts run and no cache is restored where publishing credentials
  exist. The attested `.crate` is kept as a separate copy; after upload the job fails if
  crates.io's checksum differs from it, and that same copy is attached to the GitHub
  release. Re-running a partially failed publish reuses an existing GitHub release.
  `publish.yml` refuses tags that do not match the `Cargo.toml` version, and gains a
  `workflow_dispatch` trigger for `release-tag` (tags pushed with `GITHUB_TOKEN` start no
  push-triggered workflows); dispatches against a non-tag ref are skipped.
- **Release summary before approval** — `publish.yml` gains a `summary` job that shows the
  crate, version and commit, changes since the previous published release (ignoring
  pre-release or malformed tags, and flagging a baseline that is not on crates.io), changes
  to workflow, toolchain and build configuration, manifest changes, the changelog section,
  and the `.crate` sha256 with a command to reproduce it, on the run page while the publish
  job waits for approval. The publish job refuses to attest a package whose sha256 differs
  from the reviewed one.
- **Release workflows** — `release-prep` picks the version bump with `cargo-semver-checks`
  (`auto`, or checks an explicit bump), stamps the changelog, refreshes `Cargo.lock` and
  `fuzz/Cargo.lock` (cartouche's own entry only) and opens a `Release vX.Y.Z` PR.
  `release-tag` checks that CI and the fuzz smoke run passed on `develop` (and says so when
  a run has not finished yet), promotes `develop` to `main` through a `release-promote/v*`
  branch and PR, fails if that merge fails, tags only when `main` holds exactly the
  promoted tree, and dispatches `publish.yml` for the tag; it also accepts a squash-merged
  release commit (`Release vX.Y.Z (#N)`). Both fail when started from a branch other than
  `develop`. Releases were previously tagged by hand. The version bumped on `develop`
  ahead of a release (0.3.0) is back at the published 0.2.0, so release-prep stamps it.
- **No CI or fuzz run on promotion PRs** — CI and the fuzz workflow no longer run on pull
  requests into `main`. The only ones are `release-tag`'s `release-promote/*` PRs, whose
  content already passed both on `develop`; opened by `github-actions[bot]`, their runs
  would be held for approval and listed as `action_required` or failed.
- **Supply-chain hardening for CI** — every third-party action is pinned to a commit SHA
  of a release tag, with `dependabot.yml` keeping the pins (and both `Cargo.lock`s, the
  crate's and the fuzz crate's) current. The Rust toolchains themselves still follow
  `stable` and `nightly`. `cargo-semver-checks` and `cargo-llvm-cov` are installed as
  checksum-verified prebuilt binaries by the pinned `install-action`; `cargo-fuzz` is
  installed from crates.io at a fixed version, with its lock file, instead of the latest.
  The security audit also runs weekly.
- **README documents release provenance** — a badge shows whether crates.io requires trusted
  publishing for this crate, and "Verifying releases" now states that 0.1.0 and 0.2.0 were
  uploaded with an API token (0.1.0 by hand, without provenance), that later releases use
  trusted publishing, and how to look up a version's publishing details on crates.io.

## [0.2.0] - 2026-04-11

### Added

- **HDR10+ decode and encode** — `Hdr10PlusMetadata` struct covering all ETSI TS 103 433-1
  fields: application identifier, distribution function, window descriptors, Bezier curve
  anchors, and tone mapping parameters. `DynamicHdrInfoFrame::decode_sequence` now returns
  `DynamicHdrInfoFrame::Hdr10Plus(Hdr10PlusMetadata)` for format identifier `0x04`.
  `IntoPackets` encodes a full `Hdr10PlusMetadata` back to the wire packet sequence.
- **SL-HDR decode and encode** — `SlHdrMetadata` struct covering ETSI TS 103 433-2 fields:
  mode, payload type, body fields (`SlHdrBody`), and lookup tables (`SlHdrTable127`).
  `DynamicHdrInfoFrame::decode_sequence` now returns `DynamicHdrInfoFrame::SlHdr(SlHdrMetadata)`
  for format identifier `0x02`. `IntoPackets` encodes a full `SlHdrMetadata` back to the
  wire packet sequence.
- **`IntoPackets` for `DynamicHdrInfoFrame`** — dynamic HDR frames can now be encoded to
  a packet sequence, completing the encode–decode symmetry for all InfoFrame types.
- **`serde` feature** — opt-in `Serialize` and `Deserialize` implementations on all public
  types. Warning enums derive `Serialize` only (their `field: &'static str` field makes
  `Deserialize` derivation unsound). `SlHdrTable127` uses a hand-written implementation
  to handle its `[u16; 127]` array correctly under all serde backends.
- **SLSA Build Level 2 provenance** — release artifacts are attested via
  `actions/attest-build-provenance` and verified with
  `gh attestation verify <file> --repo DracoWhitefire/cartouche`.

### Changed

- **`DynamicHdrInfoFrame` dispatch** — `decode_sequence` previously returned
  `DynamicHdrInfoFrame::Unknown { format_id: 0x04 }` for HDR10+ and
  `DynamicHdrInfoFrame::Unknown { format_id: 0x02 }` for SL-HDR. It now returns the
  typed `Hdr10Plus` and `SlHdr` variants respectively. Code that matched `Unknown` for
  these format identifiers must be updated. All other format identifiers continue to
  return `Unknown`.

## [0.1.0] - 2026-04-07

### Added

- **AVI InfoFrame** — full encode and decode covering all fields: color space,
  colorimetry (including Extended Colorimetry and ACE chain), quantization range,
  aspect ratio, active format, VIC, pixel repetition, and bar data fields.
- **Audio InfoFrame** — full encode and decode: channel count, coding type, sample
  frequency, sample size, channel allocation, LFE playback level, downmix inhibit.
- **HDR Static Metadata InfoFrame** — full encode and decode: EOTF, metadata type,
  display mastering luminance, primaries, white point, MaxCLL, MaxFALL.
- **HDMI Forum VSI** — full encode and decode: ALLM, VRR, DSC, QMS, FRL rate, and
  all auxiliary signaling fields defined by the HDMI Forum VSDB.
- **Dynamic HDR InfoFrame (partial)** — `DynamicHdrFragment::decode` decodes individual
  Dynamic HDR packets exposing `seq_num`, `total_bytes`, `format_id`, and `chunk` fields.
  `DynamicHdrInfoFrame::decode_sequence` assembles a complete packet sequence and returns
  `DynamicHdrInfoFrame::Unknown { format_id }` for all format identifiers. Per-format
  metadata structs (HDR10+, SL-HDR) and `IntoPackets` are planned for a future release.
- **`IntoPackets` trait** — encoding interface returning `Decoded<Iter, Warning>`,
  pairing the packet iterator with any encode-time warnings; works for both
  single-packet and multi-packet frame types.
- **`InfoFrame` enum** — encode-path top-level enum covering all five InfoFrame types
  and an `Unknown` catch-all; implements `IntoPackets`.
- **`InfoFramePacket` enum** — decode-path top-level type returned by the top-level
  `decode` dispatch.
- **`Decoded<T, W>`** — pairs a decoded frame with its warnings; warning storage is
  feature-gated between `Vec<W>` (`alloc`/`std`) and `[Option<W>; 8]` (bare `no_std`).
- **Per-frame warning enums** — `AviWarning`, `AudioWarning`, `HdrStaticWarning`,
  `HdmiForumVsiWarning`, `DynamicHdrWarning`, each with `ChecksumMismatch`,
  `ReservedFieldNonZero`, and `UnknownEnumValue` variants.
- **Checksum** — computed on encode, verified on decode; mismatch is a warning, not
  an error.
- **`DecodeError`** — `Truncated { claimed }` is the only hard decode error.
- **`no_std` + `alloc` + `std` support** — all three build tiers are explicitly
  supported and verified in CI.
- **`serde` feature** — derives `Serialize`/`Deserialize` on all public types.
- **Fuzz targets** — one target per InfoFrame type in `fuzz/fuzz_targets/`, exercising
  the no-panic and round-trip invariants via `cargo-fuzz`.
- **Round-trip example** — `examples/roundtrip` constructs, encodes, decodes, and
  asserts field equality for each InfoFrame type.
