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
/// by more than `tolerance`. A value that is not finite matches only the
/// same infinity, or a NaN against a NaN.
#[expect(clippy::float_cmp, reason = "a value that is not finite matches only the same infinity; a tolerance against one would pass any finite value")]
#[track_caller]
pub fn check(got: &(impl Floats + ?Sized), want: &(impl Floats + ?Sized), tolerance: f64, what: Arguments<'_>) {
    let (got, want) = (got.floats(), want.floats());
    assert_eq!(got.len(), want.len(), "{what}: the lists differ in length");
    for (index, (got, want)) in got.iter().zip(&want).enumerate() {
        if !want.is_finite() || !got.is_finite() {
            assert!(
                got == want || (got.is_nan() && want.is_nan()),
                "{what}: item {index} is {got}, expected {want}"
            );
            continue;
        }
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
    fn fails(got: f64, want: f64, tolerance: f64) -> bool {
        std::panic::catch_unwind(|| crate::assert_close!(got, want, tolerance)).is_err()
    }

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

    #[test]
    fn a_value_that_is_not_finite_matches_only_itself() {
        let cases = [
            ("a finite got against +inf", 1e300, f64::INFINITY, true),
            ("a finite got against -inf", -1e300, f64::NEG_INFINITY, true),
            ("+inf against -inf", f64::INFINITY, f64::NEG_INFINITY, true),
            ("a finite got against NaN", 0.0, f64::NAN, true),
            ("NaN against a finite want", f64::NAN, 0.0, true),
            ("NaN against +inf", f64::NAN, f64::INFINITY, true),
            ("+inf against +inf", f64::INFINITY, f64::INFINITY, false),
            ("-inf against -inf", f64::NEG_INFINITY, f64::NEG_INFINITY, false),
            ("NaN against NaN", f64::NAN, f64::NAN, false),
        ];
        for (what, got, want, fail) in cases {
            assert_eq!(fails(got, want, 1e-6), fail, "{what}");
        }
    }

    #[test]
    fn a_want_of_zero_takes_an_absolute_tolerance() {
        assert!(!fails(5e-7, 0.0, 1e-6));
        assert!(fails(2e-6, 0.0, 1e-6));
        assert!(fails(-2e-6, 0.0, 1e-6));
    }

    #[test]
    fn a_negative_want_takes_the_tolerance_of_its_size() {
        assert!(!fails(-0.999_999_5, -1.0, 1e-6));
        assert!(fails(-0.999, -1.0, 1e-6));
        assert!(!fails(-1_000.000_1, -1000.0, 1e-6));
        assert!(fails(-1000.01, -1000.0, 1e-6));
    }

    #[test]
    fn a_want_over_one_takes_a_relative_tolerance() {
        assert!(!fails(1_000.000_1, 1000.0, 1e-6));
        assert!(fails(1000.01, 1000.0, 1e-6));
        assert!(fails(1.000_002, 1.0, 1e-6));
        assert!(!fails(0.999_999_5, 1.0, 1e-6));
    }
}
