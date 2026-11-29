//! Saved preferences for the two pointer device classes exposed by Settings.
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputSettings {
    pub two_finger_right_click: bool,
    pub touchpad_natural_scroll: bool,
    pub mouse_natural_scroll: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            two_finger_right_click: true,
            touchpad_natural_scroll: false,
            mouse_natural_scroll: false,
        }
    }
}

impl InputSettings {
    pub fn natural_scroll(self, kind: PointerDeviceKind) -> bool {
        match kind {
            PointerDeviceKind::Mouse => self.mouse_natural_scroll,
            PointerDeviceKind::Touchpad => self.touchpad_natural_scroll,
        }
    }

    pub fn set_natural_scroll(&mut self, kind: PointerDeviceKind, enabled: bool) {
        match kind {
            PointerDeviceKind::Mouse => self.mouse_natural_scroll = enabled,
            PointerDeviceKind::Touchpad => self.touchpad_natural_scroll = enabled,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PointerDeviceKind {
    Mouse,
    Touchpad,
}

impl std::fmt::Display for PointerDeviceKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Mouse => "mouse",
            Self::Touchpad => "touchpad",
        })
    }
}

impl FromStr for PointerDeviceKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "mouse" => Ok(Self::Mouse),
            "touchpad" => Ok(Self::Touchpad),
            _ => Err(format!("expected mouse or touchpad, got {value:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Settings, SettingsRequest, parse_settings_request, parse_settings_response,
        settings_response,
    };

    #[test]
    fn click_and_scroll_requests_reject_unknown_devices_and_non_booleans() {
        assert_eq!(
            parse_settings_request("set two-finger-right-click false").unwrap(),
            SettingsRequest::SetTwoFingerRightClick(false)
        );
        assert_eq!(
            parse_settings_request("set natural-scroll touchpad true").unwrap(),
            SettingsRequest::SetNaturalScroll {
                kind: PointerDeviceKind::Touchpad,
                enabled: true
            }
        );
        assert_eq!(
            parse_settings_request("set natural-scroll mouse false").unwrap(),
            SettingsRequest::SetNaturalScroll {
                kind: PointerDeviceKind::Mouse,
                enabled: false
            }
        );
        assert!(parse_settings_request("set natural-scroll keyboard true").is_err());
        assert!(parse_settings_request("set natural-scroll touchpad yes").is_err());
        assert!(parse_settings_request("set two-finger-right-click yes").is_err());
    }

    #[test]
    fn non_default_pointer_preferences_round_trip_in_legacy_responses() {
        let settings = Settings {
            input: InputSettings {
                two_finger_right_click: false,
                touchpad_natural_scroll: true,
                mouse_natural_scroll: false,
            },
            ..Settings::default()
        };
        let response = settings_response(settings.clone());
        assert_eq!(parse_settings_response(&response).unwrap(), settings);
    }

    #[test]
    fn snapshots_without_input_fields_receive_compatible_defaults() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old.as_object_mut().unwrap().remove("input");
        let settings: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(settings.input, InputSettings::default());
    }
}
