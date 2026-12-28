//! Types of numbers a user may type, and which ones count.
use serde_json::Value;

use super::words::number;
use crate::screen::error::{Error, Result};

mod sealed {
    pub trait Sealed {}
}

/// A number, or an `Option` of one for a field that may be empty.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is no number that a user can type",
    note = "take a type of numbers such as `u32` or `f64`, and `Option<u32>` where nothing may stand"
)]
pub trait Number: sealed::Sealed + Copy + 'static {
    #[doc(hidden)]
    const LEAST: f64;
    #[doc(hidden)]
    const MOST: f64;
    #[doc(hidden)]
    const IS_WHOLE: bool;
    #[doc(hidden)]
    const IS_NEEDED: bool = true;
    #[doc(hidden)]
    fn told(self) -> Option<f64>;
    #[doc(hidden)]
    fn read(number: f64) -> Self;
    #[doc(hidden)]
    fn nothing() -> Option<Self> {
        None
    }
}

macro_rules! numbers {
    ($($type:ident $is_whole:literal),+) => {$(
        impl sealed::Sealed for $type {}

        #[expect(clippy::allow_attributes, reason = "not every type of numbers needs each")]
        #[allow(
            clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss,
            clippy::cast_lossless, clippy::unnecessary_cast,
            reason = "what a user types is compared with the ends of the type first"
        )]
        impl Number for $type {
            const LEAST: f64 = $type::MIN as f64;
            const MOST: f64 = $type::MAX as f64;
            const IS_WHOLE: bool = $is_whole;

            fn told(self) -> Option<f64> {
                Some(self as f64)
            }

            fn read(number: f64) -> Self {
                number as $type
            }
        }
    )+};
}
numbers!(u8 true, u16 true, u32 true, u64 true, usize true, i8 true, i16 true, i32 true, i64 true, isize true, f32 false, f64 false);

impl<N: Number> sealed::Sealed for Option<N> {}

impl<N: Number> Number for Option<N> {
    const LEAST: f64 = N::LEAST;
    const MOST: f64 = N::MOST;
    const IS_WHOLE: bool = N::IS_WHOLE;
    const IS_NEEDED: bool = false;

    fn told(self) -> Option<f64> {
        self.and_then(N::told)
    }

    fn read(number: f64) -> Self {
        Some(N::read(number))
    }

    fn nothing() -> Option<Self> {
        Some(None)
    }
}

/// Which numbers count, as the author says.
#[derive(Debug, Clone, Copy, Default)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Range {
    /// Types without a sign begin at 0.
    pub fn of<N: Number>() -> Self {
        Self {
            min: (N::LEAST == 0.0).then_some(0.0),
            max: None,
        }
    }

    /// The number somebody typed. The user interface has checked it already; the reason stands at the field all the same.
    pub fn read<N: Number>(self, typed: &str) -> Result<N> {
        let typed = typed.trim();
        if typed.is_empty() {
            return N::nothing().ok_or_else(|| Error::new("A number is needed"));
        }
        let least = self.min.unwrap_or(N::LEAST);
        let most = self.max.unwrap_or(N::MOST);
        let shown = |one: f64| number(one).to_string();
        match typed.parse::<f64>() {
            Ok(one) if !one.is_finite() => Err(Error::new("Not a number")),
            Err(_) => Err(Error::new("Not a number")),
            Ok(one) if one < least => Err(Error::new(format!("At least {}", shown(least)))),
            Ok(one) if one > most => Err(Error::new(format!("At most {}", shown(most)))),
            Ok(one) if N::IS_WHOLE && one.fract() != 0.0 => Err(Error::new("Not a whole number")),
            Ok(one) => Ok(N::read(one)),
        }
    }
}

/// As it stands in a field or a cell: empty without a number.
pub(crate) fn shown(value: impl Number) -> String {
    value
        .told()
        .map_or_else(String::new, |value| Value::to_string(&number(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem<N: Number + std::fmt::Debug>(range: Range, typed: &str) -> String {
        range.read::<N>(typed).unwrap_err().message().to_owned()
    }

    #[test]
    fn takes_what_the_type_holds() {
        let any = Range::of::<u8>();
        assert_eq!(any.read::<u8>(" 20 "), Ok(20));
        assert_eq!(problem::<u8>(any, "-1"), "At least 0");
        assert_eq!(problem::<u8>(any, "300"), "At most 255");
        assert_eq!(problem::<u8>(any, "1.5"), "Not a whole number");
        assert_eq!(problem::<u8>(any, "many"), "Not a number");
        assert_eq!(problem::<f64>(any, "inf"), "Not a number");
        assert_eq!(problem::<u8>(any, ""), "A number is needed");
        assert_eq!(any.read::<Option<u8>>(""), Ok(None));
        assert_eq!(any.read::<Option<f64>>("1.5"), Ok(Some(1.5)));
    }

    #[test]
    fn takes_what_the_author_allows() {
        let some = Range {
            min: Some(2.0),
            max: Some(4.5),
        };
        assert_eq!(problem::<f64>(some, "1"), "At least 2");
        assert_eq!(problem::<f64>(some, "5"), "At most 4.5");
    }

    #[test]
    fn shows_a_whole_number_without_a_point() {
        assert_eq!(shown(2.0), "2");
        assert_eq!(shown(Some(2.5)), "2.5");
        assert_eq!(shown(None::<u32>), "");
    }
}
