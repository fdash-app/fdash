//! Types of numbers a user may type, and which ones count.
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
    /// Nothing for what no user can type: NaN and the infinities.
    #[doc(hidden)]
    fn told(self) -> Option<f64>;
    /// What a whole number has beyond `told`, which holds no more than 53 bits.
    #[doc(hidden)]
    fn rest(self) -> i64 {
        0
    }
    /// All its digits; empty for no number.
    #[doc(hidden)]
    fn shown(self) -> String;
    /// `typed` as it is, and as a number within the ends of the type; nothing when the type does not hold it.
    #[doc(hidden)]
    fn read(typed: &str, number: f64) -> Option<Self>;
    #[doc(hidden)]
    fn nothing() -> Option<Self> {
        None
    }
}

/// Up to here a whole number is the same one as an `f64`.
const EXACT: f64 = 9_007_199_254_740_991.0;

macro_rules! whole_numbers {
    ($($type:ident)+) => {$(
        impl sealed::Sealed for $type {}

        #[expect(clippy::allow_attributes, reason = "not every type of numbers needs each")]
        #[allow(
            clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss,
            clippy::cast_lossless,
            reason = "what a user types is compared with the ends of the type first, and `rest` is what a cast leaves out"
        )]
        impl Number for $type {
            const LEAST: f64 = $type::MIN as f64;
            const MOST: f64 = $type::MAX as f64;
            const IS_WHOLE: bool = true;

            fn told(self) -> Option<f64> {
                Some(self as f64)
            }

            fn rest(self) -> i64 {
                (self as i128 - self as f64 as i128) as i64
            }

            fn shown(self) -> String {
                self.to_string()
            }

            fn read(typed: &str, number: f64) -> Option<Self> {
                let exact = typed.parse().ok();
                exact.or_else(|| (number.abs() <= EXACT).then_some(number as $type))
            }
        }
    )+};
}
whole_numbers!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize);

impl sealed::Sealed for f64 {}

impl Number for f64 {
    const LEAST: f64 = f64::MIN;
    const MOST: f64 = f64::MAX;
    const IS_WHOLE: bool = false;

    fn told(self) -> Option<f64> {
        self.is_finite().then_some(self)
    }

    fn shown(self) -> String {
        let told = self.told().map(number);
        told.map_or_else(String::new, |told| told.to_string())
    }

    fn read(_: &str, number: f64) -> Option<Self> {
        Some(number)
    }
}

impl sealed::Sealed for f32 {}

impl Number for f32 {
    const LEAST: f64 = f32::MIN as f64;
    const MOST: f64 = f32::MAX as f64;
    const IS_WHOLE: bool = false;

    /// The number with its own digits: 0.1, not the 0.10000000149011612 that the same bits are in an `f64`.
    fn told(self) -> Option<f64> {
        let digits = self.is_finite().then(|| self.to_string())?;
        digits.parse().ok()
    }

    fn shown(self) -> String {
        self.told().map_or_else(String::new, f64::shown)
    }

    #[expect(clippy::cast_possible_truncation, reason = "the nearest one is meant")]
    fn read(_: &str, number: f64) -> Option<Self> {
        Some(number as Self)
    }
}

impl<N: Number> sealed::Sealed for Option<N> {}

impl<N: Number> Number for Option<N> {
    const LEAST: f64 = N::LEAST;
    const MOST: f64 = N::MOST;
    const IS_WHOLE: bool = N::IS_WHOLE;
    const IS_NEEDED: bool = false;

    fn told(self) -> Option<f64> {
        self.and_then(N::told)
    }

    fn rest(self) -> i64 {
        self.map_or(0, N::rest)
    }

    fn shown(self) -> String {
        self.map_or_else(String::new, N::shown)
    }

    fn read(typed: &str, number: f64) -> Option<Self> {
        N::read(typed, number).map(Some)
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
            // The ends of the large types have no digits that help anybody.
            Ok(one) if one < least && least < -EXACT => Err(Error::new("Too small a number")),
            Ok(one) if one > most && most > EXACT => Err(Error::new("Too large a number")),
            Ok(one) if one < least => Err(Error::new(format!("At least {}", shown(least)))),
            Ok(one) if one > most => Err(Error::new(format!("At most {}", shown(most)))),
            Ok(one) if N::IS_WHOLE && one.fract() != 0.0 => Err(Error::new("Not a whole number")),
            Ok(one) => N::read(typed, one).ok_or_else(|| {
                Error::new(match one > 0.0 {
                    true => "Too large a number",
                    false => "Too small a number",
                })
            }),
        }
    }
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
        assert_eq!(2.0.shown(), "2");
        assert_eq!(Some(2.5).shown(), "2.5");
        assert_eq!(None::<u32>.shown(), "");
    }

    #[test]
    fn shows_every_digit_and_reads_it_again() {
        assert_eq!(9_007_199_254_740_993_u64.shown(), "9007199254740993");
        assert_eq!(i64::MAX.shown(), "9223372036854775807");
        assert_eq!(i64::MIN.shown(), "-9223372036854775808");
        assert_eq!(u64::MAX.shown(), "18446744073709551615");
        assert_eq!(0.1_f32.shown(), "0.1");
        assert_eq!(0.1_f64.shown(), "0.1");
        let any = Range::default();
        assert_eq!(
            any.read::<u64>("9007199254740993"),
            Ok(9_007_199_254_740_993)
        );
        assert_eq!(any.read::<i64>("9223372036854775807"), Ok(i64::MAX));
        assert_eq!(any.read::<f32>("0.1"), Ok(0.1));
        assert_eq!(any.read::<u32>("1e3"), Ok(1000));
        assert_eq!(
            problem::<i64>(any, "9223372036854775808"),
            "Too large a number"
        );
        assert_eq!(problem::<u64>(any, "1e30"), "Too large a number");
        assert_eq!(problem::<i64>(any, "-1e30"), "Too small a number");
    }

    #[test]
    fn what_is_no_number_that_can_be_typed_shows_nothing() {
        for none in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!((none.told(), none.shown()), (None, String::new()));
        }
        assert_eq!(f32::NAN.shown(), "");
        assert_eq!(f32::INFINITY.shown(), "");
    }
}
