use super::{Error, WidgetKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum ClockTimeFormat {
    #[default]
    #[serde(rename = "24h")]
    TwentyFourHour,
    #[serde(rename = "12h")]
    TwelveHour,
}

pub const MAX_DATE_FORMAT_BYTES: usize = 128;

/// Configuration owned by one copy. Readings and shared service state are external.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub expanded_details: bool,
    #[serde(default)]
    pub hide_when_unavailable: bool,
    /// Renderer-specific formatting remains external; this core bounds its input.
    pub clock_date_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_time_format: Option<ClockTimeFormat>,
}

impl Preferences {
    pub(crate) fn validate(&self, kind: WidgetKind) -> Result<(), Error> {
        if self.clock_time_format.is_some() && kind != WidgetKind::Clock {
            return Err(Error::InvalidField("time format requires a clock"));
        }
        let Some(format) = &self.clock_date_format else {
            return Ok(());
        };
        if kind != WidgetKind::Clock {
            return Err(Error::InvalidField("date format requires a clock"));
        }
        if format.is_empty() || format.len() > MAX_DATE_FORMAT_BYTES {
            return Err(Error::InvalidField("clock date format length"));
        }
        if format.chars().any(char::is_control) {
            return Err(Error::InvalidField("clock date format characters"));
        }
        Ok(())
    }
}
