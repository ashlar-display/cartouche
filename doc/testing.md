# Testing strategy

Encode/decode libraries benefit from a testing approach that combines small deterministic
tests with corpus-based fuzz validation.

## Test categories

### Unit tests

Unit tests cover narrow pieces of logic and live next to the code they test. Encode tests
construct a typed struct, call `into_packets()`, and assert on the resulting byte array.
Decode tests take a handcrafted `[u8; 31]` and assert on the decoded fields and any
warnings.

Round-trip tests are the primary correctness signal: construct a frame, encode to packets,
decode from packets, assert that the decoded frame equals the original.

This keeps failures localised: a failing test in `avi.rs` can only mean the AVI encode or
decode path is broken.

### Warning coverage

Each test file should include tests for every warning condition its InfoFrame type can
produce:

- `ChecksumMismatch`: corrupt byte 3 of an otherwise valid packet.
- `ReservedFieldNonZero`: set a reserved bit in the payload.
- `UnknownEnumValue`: set a field to a value not present in the defined enum.

These tests verify that the frame is still returned (not errored) and that exactly the
expected warning is attached.

### `DecodeError::Truncated`

Each decode test file should include a test that sets `length > 27` in the packet header
and asserts that `decode` returns `Err(DecodeError::Truncated { .. })`.

### Fuzzing

Fuzzing is strongly recommended for all decode paths.

Two invariants must hold for any 31-byte input:

1. **No panic** — `decode` must never panic. It either returns `Ok(Decoded { .. })` (with
   zero or more warnings) or `Err(DecodeError::Truncated { .. })`. No other outcome is
   acceptable.
2. **Round-trip identity** — for any well-formed frame, `decode(frame.into_packets().next())
   == frame` (modulo checksum, which is always recomputed on encode).

The fuzz targets live in `fuzz/fuzz_targets/`:

- `avi` — exercises `AviInfoFrame::decode`
- `audio` — exercises `AudioInfoFrame::decode`
- `hdr_static` — exercises `HdrStaticInfoFrame::decode`
- `hdmi_forum_vsi` — exercises `HdmiForumVsi::decode`
- `dynamic_hdr` — exercises `Hdr10PlusMetadata` and `SlHdrMetadata`, decode and encode
- `data_island` — exercises `decode_packet`, every packet and InfoFrame it reaches

All targets are set up using `cargo-fuzz` with libFuzzer. `cargo-fuzz` requires nightly;
the library itself stays on stable.

#### Quick smoke run

Runs until Ctrl+C. Useful for interactive testing:

```
cargo +nightly fuzz run avi
cargo +nightly fuzz run audio
```

Any crashes are written to `fuzz/artifacts/<target>/`.

#### Long campaign

Run for a fixed duration (e.g. one hour), then minimise and commit the resulting corpus:

```
cargo +nightly fuzz run avi -- -max_total_time=3600
cargo +nightly fuzz cmin avi
```

The minimised corpus lives in `fuzz/corpus/<target>/` and should be committed so that
subsequent runs — locally and in CI — start from a richer base.

#### CI

The fuzz workflow (`.github/workflows/fuzz.yml`) runs a 60-second smoke test on every
push and pull request, and a 1-hour deep run on a weekly schedule and on manual dispatch.
The corpus is cached between runs. Crash artifacts are uploaded automatically on failure.

After each deep run, each target uploads its minimised corpus as a workflow artifact. A
final `update-corpus` job assembles all corpora and opens a `ci/fuzz-corpus` PR if any
corpus file changed — one PR per deep run covering every target.

## Builds

CI runs the tests with the default features, with `serde`, with `alloc` only and with no
default features, on stable and on the MSRV, and builds the bare and `alloc`-only
configurations for `thumbv7em-none-eabi`, which has no `std`. The tests that need an
allocator are gated on `alloc`. The `roundtrip` example (which needs `alloc`) runs in CI,
and the README's examples run as doctests: the encode/decode example round-trips its frame
and asserts the result.

## Coverage

CI measures line coverage with `cargo-llvm-cov` over the default and `serde` feature sets
and keeps it from falling with a ratchet: the run fails when coverage drops more than 0.1
percentage points below `.coverage-baseline`, and a push that improves it opens a
`ci/coverage-ratchet` PR. The lines left uncovered are unreachable match arms, the
refusal of a future `ColorFormat` variant, and two paths whose behaviour is to be redesigned. The
baseline is measured with the Rust version CI uses; see [setup.md](setup.md#coverage).

## Test philosophy

cartouche should be strict about the wire format and permissive about out-of-range field
values.

The test suite reflects that balance:

- For a single packet the hard failures are `DecodeError::Truncated` and, for the SPD, HDMI
  1.4 and HDR10+ Vendor-Specific InfoFrames, another version or a length too short for the
  content; everything else returns a frame with warnings attached. Dynamic metadata is also
  refused when it does not parse.
- Round-trip tests cover every field variant to confirm that no information is lost or
  corrupted in the encode/decode cycle.
- Warning tests confirm that anomalous inputs are surfaced to the caller rather than
  silently discarded.

## Mutation testing

Coverage shows which lines the tests run; mutation testing shows whether they would notice
those lines being wrong. [`cargo-mutants`](https://mutants.rs) makes one small change at a
time and runs the tests again: a change no test fails on is a missed mutant.

On a pull request CI tests the mutants in the changed lines and fails on a miss. Weekly, and
by hand, it tests all of them and keeps the misses in one issue labelled `mutants`. A mutant
that no test can catch is excluded in `.cargo/mutants.toml`, with the reason, and listed in
`.cargo/mutants-excluded.txt`.
