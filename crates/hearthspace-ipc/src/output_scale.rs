//! Output density in quarter steps. Keep whole scales as integers on disk and
//! on the wire so existing profiles continue to round-trip unchanged.
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputScale(i64);

impl OutputScale {
    pub const ONE: Self = Self(4);

    pub const fn quarters(value: i32) -> Self {
        Self(value as i64)
    }

    pub fn logical(self, pixels: i32) -> i32 {
        let quarters = self.0.max(4);
        ((i64::from(pixels.max(1)) * 4 + quarters - 1) / quarters) as i32
    }

    pub fn pixels(self, logical: i32) -> i32 {
        (f64::from(self) * f64::from(logical)).round() as i32
    }

    fn from_factor(value: f64) -> Result<Self, &'static str> {
        if !(1.0..=f64::from(i32::MAX)).contains(&value) || (value * 4.).fract() != 0. {
            return Err("monitor scale must be at least 1 in steps of 0.25");
        }
        Ok(Self((value * 4.) as i64))
    }
}

impl From<i32> for OutputScale {
    fn from(value: i32) -> Self {
        Self(i64::from(value) * 4)
    }
}

impl From<OutputScale> for f64 {
    fn from(scale: OutputScale) -> Self {
        scale.0 as f64 / 4.
    }
}

impl std::fmt::Display for OutputScale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f64::from(*self).fmt(f)
    }
}

impl std::str::FromStr for OutputScale {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_factor(value.parse().map_err(|_| "invalid monitor scale")?)
    }
}

impl Serialize for OutputScale {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0 % 4 == 0 {
            serializer.serialize_i64(self.0 / 4)
        } else {
            serializer.serialize_f64(f64::from(*self))
        }
    }
}

impl<'de> Deserialize<'de> for OutputScale {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::from_factor(f64::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}
