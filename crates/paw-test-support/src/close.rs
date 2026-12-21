//! A compare of floats within a tolerance, for tests of values that a
//! computation gives. The tolerance is relative to the expected value
//! when that value is over one, and absolute under it.

use std::fmt::Arguments;

/// A float, or a list of floats, that `assert_close!` compares.
pub trait Floats {
    fn floats(&self) -> Vec<f64>;
}

impl Floats for f32 {
    fn floats(&self) -> Vec<f64> {
        vec![f64::from(*self)]
    }
}

impl Floats for f64 {
    fn floats(&self) -> Vec<f64> {
        vec![*self]
    }
}

impl<T: Floats + ?Sized> Floats for &T {
    fn floats(&self) -> Vec<f64> {
        (**self).floats()
    }
}

impl<T: Floats> Floats for [T] {
    fn floats(&self) -> Vec<f64> {
        self.iter().flat_map(Floats::floats).collect()
    }
}

impl<T: Floats, const N: usize> Floats for [T; N] {
    fn floats(&self) -> Vec<f64> {
        self.as_slice().floats()
    }
}

impl<T: Floats> Floats for Vec<T> {
    fn floats(&self) -> Vec<f64> {
        self.as_slice().floats()
    }
}

/// Panics when `got` and `want` differ in length, or when a pair differs
/// by more than `tolerance`.
#[track_caller]
pub fn check(got: &(impl Floats + ?Sized), want: &(impl Floats + ?Sized), tolerance: f64, what: Arguments<'_>) {
    let (got, want) = (got.floats(), want.floats());
    assert_eq!(got.len(), want.len(), "{what}: the lists differ in length");
    for (index, (got, want)) in got.iter().zip(&want).enumerate() {
        let limit = tolerance * want.abs().max(1.0);
        assert!(
            (got - want).abs() <= limit,
            "{what}: item {index} is {got}, expected {want} within {limit}"
        );
    }
}

/// Asserts that two floats, or two lists of floats, are equal within a
/// tolerance: `assert_close!(got, want, 1e-6, "the gain of {part}")`.
#[macro_export]
macro_rules! assert_close {
    ($got:expr, $want:expr, $tolerance:expr $(,)?) => {
        $crate::close::check(&$got, &$want, $tolerance, format_args!("values"))
    };
    ($got:expr, $want:expr, $tolerance:expr, $($what:tt)+) => {
        $crate::close::check(&$got, &$want, $tolerance, format_args!($($what)+))
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_inside_the_tolerance_passes() {
        assert_close!(1.0_f32, 1.000_000_5_f32, 1e-5);
        assert_close!([0.5_f64, 100.0], [0.5, 100.000_000_5], 1e-8);
    }

    #[test]
    #[should_panic(expected = "item 1 is 0.5")]
    fn a_value_outside_the_tolerance_fails() {
        assert_close!([1.0_f64, 0.5], [1.0, 0.6], 1e-6, "pair");
    }

    #[test]
    #[should_panic(expected = "differ in length")]
    fn lists_of_other_lengths_fail() {
        assert_close!([1.0_f64], [1.0, 2.0], 1e-6);
    }
}
