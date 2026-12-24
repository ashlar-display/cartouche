use super::*;

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn debug_impl_includes_value_and_warnings() {
    let mut d: Decoded<u32, &str> = Decoded::new(42u32);
    d.push_warning("something odd");
    let s = alloc::format!("{d:?}");
    assert!(s.contains("42"));
    assert!(s.contains("something odd"));
}

#[test]
#[cfg(any(feature = "alloc", feature = "std"))]
fn debug_impl_empty_warnings() {
    let d: Decoded<u32, &str> = Decoded::new(7u32);
    let s = alloc::format!("{d:?}");
    assert!(s.contains("7"));
}

/// Eight are kept without `alloc` and the rest counted; all are kept with it. `wrap`
/// carries both.
#[test]
fn every_warning_is_kept_or_counted() {
    let mut decoded: Decoded<u8, u8> = Decoded::new(0);
    for warning in 0..11 {
        decoded.push_warning(warning);
    }
    let decoded = decoded.wrap(|v| v, |w| w);
    let kept = if cfg!(any(feature = "alloc", feature = "std")) {
        11
    } else {
        8
    };
    assert_eq!(decoded.iter_warnings().count(), usize::from(kept));
    assert!(decoded.iter_warnings().copied().eq(0..kept));
    assert_eq!(decoded.warnings_dropped(), u16::from(11 - kept));
}
