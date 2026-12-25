//! Client-side keyboard logic. No compositor or shell state lives here.
pub mod futo;
mod ime;
use hearthspace_keyboard_engine::{Action, Input};
pub use ime::KeyboardIme;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub epoch: u64,
    pub serial: u32,
    pub modified: bool,
    pub input: Input,
}
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub epoch: u64,
    pub action: Action,
}
mod preferences;
mod runtime;
pub mod transport;
mod view;
use hearthspace_keyboard_engine::Panel;
use hearthspace_ui_components::{Palette, PropertyStyle, hearthspace_properties};
use xilem::{
    EventLoop, WindowId, WindowOptionsExtLinux, WindowView, Xilem,
    core::{MessageProxy, fork},
    dpi::LogicalSize,
    view::{label, task_raw},
};

struct State {
    watcher: WindowId,
    window: Option<(WindowId, Panel)>,
    palette: Palette,
}

fn windows(state: &mut State) -> impl Iterator<Item = WindowView<State>> + use<> {
    let driver = task_raw(
        |proxy: MessageProxy<Option<Panel>>, _: &mut State| async move {
            if runtime::drive(proxy).await.is_err() {
                eprintln!("keyboard connection closed");
                std::process::exit(1);
            }
        },
        |state, panel| {
            state.window = panel.map(|panel| {
                let id = state
                    .window
                    .as_ref()
                    .filter(|(_, old)| old.id == panel.id)
                    .map_or_else(WindowId::next, |(id, _)| *id);
                (id, panel)
            });
        },
    );
    let content = fork(fork(label(""), driver), appearance());
    let watcher =
        xilem::window(state.watcher, "Keyboard controller", content).with_options(|options| {
            options
                .with_name(
                    "org.hearthspace.Keyboard.Watcher",
                    "org.hearthspace.Keyboard.Watcher",
                )
                .with_decorations(false)
                .with_resizable(false)
                .with_initial_inner_size(LogicalSize::new(1., 1.))
        });
    let mut windows = vec![watcher];
    if let Some((id, panel)) = &state.window {
        windows.push(view::window(*id, panel, state.palette))
    }
    windows.into_iter()
}
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let palette = hearthspace_ipc::client_get_settings()
        .map(|s| Palette::new(s.appearance).with_photo(s.has_custom_background()))
        .unwrap_or_default();
    Xilem::new(
        State {
            watcher: WindowId::next(),
            window: None,
            palette,
        },
        windows,
    )
    .with_default_properties(hearthspace_properties(
        palette.for_glass(),
        PropertyStyle::Glass,
    ))
    .run_in(EventLoop::with_user_event())?;
    Ok(())
}
use xilem::core::{NoElement, View};
fn appearance() -> impl View<State, (), xilem::ViewCtx, Element = NoElement> + use<> {
    task_raw(
        |proxy: MessageProxy<Palette>, _: &mut State| async move {
            use hearthspace_ipc::settings_snapshot::{client_get_snapshot, client_wait_for_change};
            let mut previous = None;
            let mut cursor = None;
            loop {
                let after = cursor.clone();
                let result = tokio::task::spawn_blocking(move || match after {
                    Some(after) => {
                        client_wait_for_change(&after, std::time::Duration::from_millis(500))
                    }
                    None => client_get_snapshot().map(Some),
                })
                .await;
                match result {
                    Ok(Ok(Some(snapshot))) => {
                        cursor = Some(snapshot.cursor());
                        let settings = snapshot.settings;
                        let palette = Palette::new(settings.appearance)
                            .with_photo(settings.has_custom_background());
                        if previous != Some(palette) {
                            previous = Some(palette);
                            if proxy.message(palette).is_err() {
                                return;
                            }
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        cursor = None;
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                }
            }
        },
        |state, palette| state.palette = palette,
    )
}
impl xilem::AppState for State {
    fn keep_running(&self) -> bool {
        true
    }
}
