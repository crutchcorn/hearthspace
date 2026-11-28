//! Bind a popup to its initiating part before creating its native window.
use crate::ui::{popup::PopupKind, quick_panel::Kind, state::ShellState};

#[derive(Clone, Debug)]
pub(in crate::ui) enum Popup {
    Apps,
    AppsRequest { token: u64, toggle: bool },
    Notifications,
    Power,
    Map,
    Quick(Kind),
    TrayMenu(crate::tray::ItemKey),
}

impl Popup {
    pub(super) fn toggles(&self) -> bool {
        !matches!(
            self,
            Self::AppsRequest { toggle: false, .. } | Self::TrayMenu(_)
        )
    }

    pub(super) fn same_destination(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Apps | Self::AppsRequest { .. }, Self::Apps | Self::AppsRequest { .. }) => true,
            (Self::Quick(a), Self::Quick(b)) => a == b,
            (Self::TrayMenu(a), Self::TrayMenu(b)) => a == b,
            (Self::Notifications, Self::Notifications)
            | (Self::Power, Self::Power)
            | (Self::Map, Self::Map) => true,
            _ => false,
        }
    }

    fn visible(&self, output: &crate::ui::state::ShellOutputInstance) -> bool {
        match self {
            Self::Apps | Self::AppsRequest { .. } => output.show_search,
            Self::Notifications => output.show_notifications,
            Self::Power => output.show_power,
            Self::Map => output.show_map,
            Self::Quick(kind) => output.show_controls && output.quick_panel == *kind,
            Self::TrayMenu(item) => output.tray.open && output.tray.item.as_ref() == Some(item),
        }
    }

    pub(super) fn matches(&self, kind: PopupKind) -> bool {
        matches!(
            (self, kind),
            (Self::Apps | Self::AppsRequest { .. }, PopupKind::Search)
                | (Self::Notifications, PopupKind::Notifications)
                | (Self::Power, PopupKind::Power)
                | (Self::Map, PopupKind::Map)
                | (Self::Quick(_), PopupKind::Controls)
                | (Self::TrayMenu(_), PopupKind::Tray)
        )
    }
}

pub(in crate::ui) fn defer(state: &mut ShellState, key: &str, popup: Popup) -> bool {
    if state.frame_layout.opening_popup || !state.frame_layout.visible {
        return false;
    }
    let origin = state
        .frame_layout
        .activation_origin
        .as_ref()
        .filter(|origin| origin.output == key)
        .cloned();
    let Some(output) = state.outputs.iter().find(|output| output.key() == key) else {
        return false;
    };
    // Closing never needs an anchor. Apply it synchronously, so a following
    // reopening receives its own anchor and (for AppsRequest) accepted token.
    if popup.toggles() && popup.visible(output) {
        if origin.is_none() || origin == state.frame_layout.popup_origin {
            return false;
        }
        state.dismiss_panels();
    }
    let output = state
        .outputs
        .iter()
        .find(|output| output.key() == key)
        .unwrap();
    let (id, app_id) = match &popup {
        Popup::Apps => ("apps", output.launcher_app_id()),
        Popup::AppsRequest { token, .. } => (
            "apps",
            hearthspace_common::launcher_app_id_for_request(output.output_name.as_deref(), *token),
        ),
        Popup::Notifications => ("notifications", output.notifications_app_id()),
        Popup::Power => ("power", output.power_app_id()),
        Popup::Map => ("tools", output.map_app_id()),
        Popup::TrayMenu(_) => (
            "tray",
            output
                .output_name
                .as_deref()
                .map(hearthspace_common::tray_menu_app_id_for_output)
                .unwrap_or_else(|| hearthspace_common::TRAY_MENU_APP_ID.into()),
        ),
        Popup::Quick(kind) => (
            match kind {
                Kind::Wifi => "wifi",
                Kind::Sound => "volume",
                Kind::Brightness => "brightness",
                Kind::Battery => "battery",
                Kind::Clock => "clock",
                Kind::Tools => "tools",
            },
            output
                .output_name
                .as_deref()
                .map(hearthspace_common::quick_panel_app_id_for_output)
                .unwrap_or_else(|| hearthspace_common::QUICK_PANEL_APP_ID.into()),
        ),
    };
    let target = origin
        .as_ref()
        .map(|origin| origin.target.clone())
        .or_else(|| {
            let layout = state
                .frame_layout
                .snapshot
                .outputs
                .iter()
                .find(|output| output.output == key)?;
            let instance = if id == "apps" {
                layout
                    .layout
                    .widget_id("launcher")
                    .or_else(|| layout.layout.widget_id("apps"))
            } else {
                layout.layout.widget_id(id)
            }?;
            Some(hearthspace_common::frame_layout::LayoutTarget::widget(
                instance,
            ))
        });
    let command = format!(
        "frame-popup-anchor {}",
        serde_json::to_string(&hearthspace_ipc::frame_layout::Anchor {
            app_id: app_id.clone(),
            output: output.key().into(),
            target
        })
        .unwrap()
    );
    if let Some(prior) = state.frame_layout.intents.reverse(
        key,
        &popup,
        state.frame_layout.popup_epoch,
        origin.as_ref(),
    ) {
        // Fold open then close in one UI update. Reuse the real handlers so
        // dismissal/reset effects survive (including quick kind and query).
        open(state, key, prior);
        open(state, key, popup);
        return true;
    }
    let intent = state.frame_layout.intents.begin(
        key.to_owned(),
        popup,
        state.frame_layout.popup_epoch,
        origin.clone(),
    );
    let request = super::task::Request {
        command,
        open: Some(intent),
        selection: None,
    };
    if let Some(requests) = &state.frame_layout.requests {
        if let Err(error) = requests.try_send(request) {
            state.frame_layout.intents.cancel();
            state.frame_layout.error = Some(format!("Popup could not be opened: {error}"));
        }
        true
    } else {
        state.frame_layout.intents.cancel();
        state.frame_layout.popup_origin = origin;
        false
    }
}

pub(in crate::ui) fn open(state: &mut ShellState, key: &str, popup: Popup) {
    if state.frame_layout.snapshot.editing
        || state.frame_layout.snapshot.confirmation.is_some()
        || !state.outputs.iter().any(|output| output.key() == key)
    {
        return;
    }
    state.frame_layout.opening_popup = true;
    match popup {
        Popup::Apps => state.toggle_search(key),
        Popup::AppsRequest { token, toggle } => {
            // The anchor acknowledgement is asynchronous. Preserve a newer open
            // launcher's query, and attach the accepted token only to this opening.
            if toggle
                || !state
                    .outputs
                    .iter()
                    .any(|output| output.key() == key && output.show_search)
            {
                state.toggle_search(key);
                if let Some(output) = state
                    .outputs
                    .iter_mut()
                    .find(|output| output.key() == key && output.show_search)
                {
                    output.search_request_token = Some(token);
                }
            }
        }
        Popup::Notifications => state.toggle_notifications(key),
        Popup::Power => state.toggle_power(key),
        Popup::Map => state.toggle_map(key),
        Popup::Quick(kind) => state.toggle_quick_panel(key, kind),
        Popup::TrayMenu(item) => crate::ui::tray_state::open_menu(state, key, &item),
    }
    state.frame_layout.opening_popup = false;
}

/// Shared device state does not make every copy the owner of an open popup.
pub(super) fn is_widget_owner(
    state: &ShellState,
    output: &str,
    instance: &str,
    kind: &str,
) -> bool {
    if let Some(origin) = &state.frame_layout.popup_origin {
        return origin.output == output
            && origin.target == hearthspace_common::frame_layout::LayoutTarget::widget(instance);
    }
    // Global shortcuts use the same default instance as the anchor request.
    state
        .frame_layout
        .snapshot
        .outputs
        .iter()
        .find(|layout| layout.output == output)
        .and_then(|output| output.layout.widget_id(kind))
        .as_deref()
        == Some(instance)
}

#[cfg(test)]
#[path = "popups_tests.rs"]
pub(in crate::ui) mod tests;
