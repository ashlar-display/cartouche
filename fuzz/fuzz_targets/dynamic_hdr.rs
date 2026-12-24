#![no_main]

use cartouche::dynamic_hdr::{Hdr10PlusMetadata, MAX_METADATA_LEN, SlHdrMetadata};
use libfuzzer_sys::fuzz_target;

// Decode arbitrary bytes; whatever decodes must encode, and decode to the same value.
fuzz_target!(|data: &[u8]| {
    let mut out = [0u8; MAX_METADATA_LEN];
    if let Ok(first) = Hdr10PlusMetadata::decode(data, &mut |_| {}) {
        let len = first.encode(&mut out).expect("a decoded value encodes");
        let second = Hdr10PlusMetadata::decode(&out[..len], &mut |_| {}).expect("it decodes");
        assert_eq!(first, second, "round-trip mismatch");
    }
    if let Ok(first) = SlHdrMetadata::decode(data, &mut |_| {}) {
        let len = first.encode(&mut out).expect("a decoded value encodes");
        let second = SlHdrMetadata::decode(&out[..len], &mut |_| {}).expect("it decodes");
        assert_eq!(first, second, "round-trip mismatch");
    }
});
