//! The parameters of a built-in device, kept by an enum of the device: the
//! place of a parameter in its enum is its index, and its name in snake
//! case is the key of its row in the table. [`table`] refuses a row whose
//! key is not the name at its place, so that the table and the indices
//! cannot disagree, and [`Values::set`] is the one way that a value of the
//! main thread comes in.

use std::marker::PhantomData;
use std::ops::Index;

use strum::VariantArray;

use crate::device::ParamInfo;

/// A parameter of one built-in device. The enum derives
/// `strum::VariantArray` and `strum::IntoStaticStr` with
/// `serialize_all = "snake_case"`.
pub(super) trait Param: Copy + PartialEq + VariantArray + Into<&'static str> + 'static {
    /// The place of the parameter in its enum, which is its row.
    fn index(self) -> usize;
}

/// The table of the parameters `P`, as `rows` gives it: the rows in the
/// order of `P`. A device can leave out the parameters at the end.
///
/// # Panics
///
/// A row whose key is not the name of the parameter at its place, or more
/// rows than parameters. This is a defect of the device, which each test
/// that makes the device finds.
pub(super) fn table<P: Param>(rows: Vec<ParamInfo>) -> Vec<ParamInfo> {
    assert!(rows.len() <= P::VARIANTS.len(), "{} rows for {} parameters", rows.len(), P::VARIANTS.len());
    for (row, param) in rows.iter().zip(P::VARIANTS) {
        let name: &'static str = (*param).into();
        assert_eq!(row.key, name, "the row of the parameter at place {}", param.index());
    }
    rows
}

/// The values of the parameters `P` of one device, `N` of them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Values<P, const N: usize> {
    values: [f32; N],
    params: PhantomData<P>,
}

impl<P: Param, const N: usize> Values<P, N> {
    /// The default of each row of `table`, the table of `P`, and 0 for a
    /// parameter that the table leaves out.
    pub(super) fn new(table: &[ParamInfo]) -> Self {
        const { assert!(N == P::VARIANTS.len(), "one value for each parameter") };
        Self {
            values: std::array::from_fn(|i| table.get(i).map_or(0.0, |row| row.default)),
            params: PhantomData,
        }
    }

    /// Keep `value` for the parameter at `index`, and give the parameter.
    /// `None`, and nothing kept, for an index past the parameters or a value
    /// that is not finite.
    pub(super) fn set(&mut self, index: u32, value: f32) -> Option<P> {
        let param = *P::VARIANTS.get(usize::try_from(index).ok()?)?;
        if !value.is_finite() {
            return None;
        }
        self.values[param.index()] = value;
        Some(param)
    }
}

impl<P: Param, const N: usize> Index<P> for Values<P, N> {
    type Output = f32;

    fn index(&self, param: P) -> &f32 {
        &self.values[param.index()]
    }
}

/// The value of `param` in `values`, the values of a device's parameters
/// in the order of its table, as a face gets them; 0 when there are fewer.
pub(super) fn value_of<P: Param>(values: &[f32], param: P) -> f32 {
    values.get(param.index()).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, strum::VariantArray, strum::IntoStaticStr)]
    #[strum(serialize_all = "snake_case")]
    enum Two {
        Gain,
        LowCut,
    }

    impl Param for Two {
        fn index(self) -> usize {
            self as usize
        }
    }

    fn rows(keys: &[&str]) -> Vec<ParamInfo> {
        keys.iter().map(|key| ParamInfo::new(key).range(0.0, 10.0).default_value(1.0)).collect()
    }

    #[test]
    fn a_value_is_kept_only_for_a_parameter_there_is_and_a_finite_value() {
        let mut values = Values::<Two, 2>::new(&table::<Two>(rows(&["gain"])));
        assert_eq!((values[Two::Gain], values[Two::LowCut]), (1.0, 0.0), "the default, and 0 for a row left out");
        assert_eq!(values.set(1, 4.0), Some(Two::LowCut));
        assert_eq!(values.set(2, 5.0), None, "past the parameters");
        assert_eq!(values.set(0, f32::NAN), None, "not finite");
        assert_eq!((values[Two::Gain], values[Two::LowCut]), (1.0, 4.0));
    }

    #[test]
    #[should_panic(expected = "the row of the parameter at place 1")]
    fn a_table_whose_rows_are_not_in_the_order_of_the_parameters_is_refused() {
        table::<Two>(rows(&["gain", "high_cut"]));
    }
}
