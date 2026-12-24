/// A successfully decoded InfoFrame paired with any warnings produced during decoding.
///
/// `T` is the decoded frame type (e.g. [`AviInfoFrame`](crate::avi::AviInfoFrame));
/// `W` is the corresponding warning enum (e.g. [`AviWarning`](crate::warn::AviWarning)).
///
/// `Decoded<T, W>` is the `Ok` variant of
/// `Result<Decoded<T, W>, `[`DecodeError`](crate::error::DecodeError)`>`.
/// A non-empty warning list does not mean decoding failed — the frame is present
/// and usable. The caller decides how to act on the warnings.
///
/// # Accessing warnings
///
/// Use [`iter_warnings`](Decoded::iter_warnings) regardless of feature flags:
///
/// ```rust
/// # use cartouche::decoded::Decoded;
/// # use cartouche::warn::AviWarning;
/// # fn example(decoded: Decoded<(), AviWarning>) {
/// for warning in decoded.iter_warnings() {
///     eprintln!("warning: {warning:?}");
/// }
/// # }
/// ```
///
/// # Warning storage
///
/// The storage is private, and the API is the same in every build. With `alloc` or `std`
/// every warning is kept. Without them eight are: a packet with many reserved bytes set
/// draws more, each decoder pushes the anomalies that matter most first, and
/// [`warnings_dropped`](Decoded::warnings_dropped) counts the rest.
pub struct Decoded<T, W> {
    /// The decoded frame.
    pub value: T,

    #[cfg(any(feature = "alloc", feature = "std"))]
    warnings: alloc::vec::Vec<W>,
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    warnings: [Option<W>; CAPACITY],
    /// How many of `warnings` are in use.
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    held: usize,
    dropped: u16,
}

/// How many warnings are kept without `alloc`.
#[cfg(not(any(feature = "alloc", feature = "std")))]
const CAPACITY: usize = 8;

impl<T, W> Decoded<T, W> {
    /// Construct a `Decoded` with no warnings.
    pub(crate) const fn new(value: T) -> Self {
        Self {
            value,
            #[cfg(any(feature = "alloc", feature = "std"))]
            warnings: alloc::vec::Vec::new(),
            #[cfg(not(any(feature = "alloc", feature = "std")))]
            warnings: [const { None }; CAPACITY],
            #[cfg(not(any(feature = "alloc", feature = "std")))]
            held: 0,
            dropped: 0,
        }
    }

    /// Append a warning.
    ///
    /// In bare `no_std` builds, one past the eighth is counted and not kept.
    pub(crate) fn push_warning(&mut self, warning: W) {
        #[cfg(any(feature = "alloc", feature = "std"))]
        self.warnings.push(warning);

        #[cfg(not(any(feature = "alloc", feature = "std")))]
        match self.warnings.get_mut(self.held) {
            Some(slot) => {
                *slot = Some(warning);
                self.held += 1;
            }
            None => self.dropped = self.dropped.saturating_add(1),
        }
    }

    /// Convert this `Decoded<T, W>` into a `Decoded<U, V>` by mapping both the
    /// decoded value and each warning.
    ///
    /// Ownership of both fields is transferred; no cloning is required.
    pub(crate) fn wrap<U, V>(
        self,
        frame_fn: impl FnOnce(T) -> U,
        warn_fn: impl Fn(W) -> V,
    ) -> Decoded<U, V> {
        let mut out = Decoded::new(frame_fn(self.value));
        out.dropped = self.dropped;

        #[cfg(any(feature = "alloc", feature = "std"))]
        for w in self.warnings {
            out.push_warning(warn_fn(w));
        }

        #[cfg(not(any(feature = "alloc", feature = "std")))]
        for w in self.warnings.into_iter().flatten() {
            out.push_warning(warn_fn(w));
        }

        out
    }

    /// How many warnings there was no room to keep: 0 with `alloc` or `std`.
    pub fn warnings_dropped(&self) -> u16 {
        self.dropped
    }

    /// Iterate over all warnings produced during decoding.
    ///
    /// The iterator yields references to each warning in the order they were
    /// recorded. If no warnings were produced, the iterator is empty.
    #[cfg(any(feature = "alloc", feature = "std"))]
    pub fn iter_warnings(&self) -> impl Iterator<Item = &W> {
        self.warnings.iter()
    }

    /// Iterate over all warnings produced during decoding.
    ///
    /// The iterator yields references to each warning in the order they were
    /// recorded. If no warnings were produced, the iterator is empty.
    #[cfg(not(any(feature = "alloc", feature = "std")))]
    pub fn iter_warnings(&self) -> impl Iterator<Item = &W> {
        self.warnings[..self.held].iter().flatten()
    }
}

impl<T: core::fmt::Debug, W: core::fmt::Debug> core::fmt::Debug for Decoded<T, W> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        struct Warnings<'a, T, W>(&'a Decoded<T, W>);
        impl<T, W: core::fmt::Debug> core::fmt::Debug for Warnings<'_, T, W> {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                f.debug_list().entries(self.0.iter_warnings()).finish()
            }
        }
        f.debug_struct("Decoded")
            .field("value", &self.value)
            .field("warnings", &Warnings(self))
            .field("warnings_dropped", &self.dropped)
            .finish()
    }
}

#[cfg(test)]
#[path = "decoded_tests.rs"]
mod tests;
