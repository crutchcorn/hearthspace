//! X11 clients look up keycodes asynchronously. Keep the seat map intact
//! and add temporary symbols only on the focused Satellite connection.
use super::*;
use smithay::{
    input::keyboard::{KeymapFile, xkb},
    utils::SERIAL_COUNTER,
};
use wayland_server::{Resource, protocol::wl_keyboard::WlKeyboard};

pub(super) struct Overlay {
    target: WlSurface,
    bridge: wayland_server::Client,
    expires: Instant,
    bindings: Vec<(u32, Keysym)>,
}
impl Overlay {
    pub(super) fn remaining(&self) -> Duration {
        self.expires.saturating_duration_since(Instant::now())
    }
}

fn compile(source: String) -> Option<xkb::Keymap> {
    xkb::Keymap::new_from_string(
        &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        source,
        xkb::KEYMAP_FORMAT_TEXT_V1,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
}

// Keycode 8 is evdev KEY_RESERVED. For sequences, use only additional
// codes with no binding in *any* layout. X11 keycodes stop at 255.
struct Injection {
    file: KeymapFile,
    codes: Vec<u32>,
    bindings: Vec<(u32, Keysym)>,
}

fn extend(
    source: &str,
    recent: &[(u32, Keysym)],
    symbols: &[Keysym],
    held: &std::collections::HashSet<xkb::Keycode>,
) -> Option<Injection> {
    let base = compile(source.to_owned())?;
    let mut available = std::iter::once(8)
        .chain((9..=255).rev())
        .filter(|&code| {
            let key = xkb::Keycode::new(code);
            !held.contains(&key) && base.num_layouts_for_key(key) == 0
        })
        .collect::<Vec<_>>();
    let mut bindings = recent
        .iter()
        .copied()
        .filter(|(code, _)| available.contains(code))
        .collect::<Vec<_>>();
    available.retain(|code| !bindings.iter().any(|(used, _)| used == code));
    let mut free = available.into_iter();
    let mut codes = Vec::with_capacity(symbols.len());
    // Keep assignments stable across bursts. Recycle the oldest unused
    // binding only when the entire sequence would otherwise not fit.
    for &sym in symbols {
        let code = if let Some(&(code, _)) = bindings.iter().find(|(_, s)| *s == sym) {
            code
        } else {
            let code = free.next().or_else(|| {
                let slot = bindings
                    .iter()
                    .position(|(_, old)| !symbols.contains(old))?;
                Some(bindings.remove(slot).0)
            })?;
            bindings.push((code, sym));
            code
        };
        codes.push(code - 8);
    }
    let mut map = source.to_owned();
    let mut keys = String::new();
    let mut names = String::new();
    for &(code, symbol) in &bindings {
        let key = xkb::Keycode::new(code);
        let name = match base.key_get_name(key) {
            Some(name) => name.to_owned(),
            None => {
                names += &format!("\n <H{code}> = {code};");
                format!("H{code}")
            }
        };
        keys += &format!("\n key <{name}> {{ [ {:#x} ] }};", symbol.raw());
    }

    for (section, extra) in [("xkb_keycodes", names), ("xkb_symbols", keys)] {
        let start = map.find(section)?;
        map.insert_str(start + map[start..].find('{')? + 1, &extra);
    }
    Some(Injection {
        file: KeymapFile::new(&compile(map)?),
        codes,
        bindings,
    })
}

fn serial() -> u32 {
    SERIAL_COUNTER.next_serial().into()
}

impl App {
    fn seat_map(&mut self) -> String {
        self.keyboard
            .clone()
            .with_xkb_state(self, |ctx| ctx.xkb().lock().unwrap().keymap_as_string())
    }

    fn sync_modifiers(&self, k: &WlKeyboard) {
        let m = self.keyboard.modifier_state().serialized;
        k.modifiers(
            serial(),
            m.depressed,
            m.latched,
            m.locked,
            m.layout_effective,
        );
    }
    // An unbound code can still come from a physical device. Never let
    // that event resolve to one of our synthetic symbols.
    pub(in crate::compositor) fn restore_borrowed_key(&mut self, code: xkb::Keycode) {
        if self
            .soft
            .overlay
            .as_ref()
            .is_some_and(|o| o.bindings.iter().any(|(c, _)| *c == code.raw()))
        {
            self.expire_overlay(false);
        }
    }

    pub(super) fn expire_overlay(&mut self, active: bool) {
        let Some(overlay) = &self.soft.overlay else {
            return;
        };
        let focused = self
            .keyboard
            .current_focus()
            .is_some_and(|f| f.surface() == &overlay.target);
        if focused
            && active
            && self.soft.visible
            && !self.session_locked()
            && !overlay.remaining().is_zero()
        {
            return;
        }
        let client = overlay.bridge.clone();
        self.soft.overlay = None;

        let Some(map) = compile(self.seat_map()) else {
            return;
        };
        let file = KeymapFile::new(&map);
        let keyboards = self.keyboard.client_keyboards(&client).collect::<Vec<_>>();
        for k in keyboards {
            if file.send(&k).is_ok() && focused {
                self.sync_modifiers(&k);
            }
        }
    }

    pub(super) fn inject_symbols(&mut self, symbols: &[Keysym]) {
        let Some(focus) = self.keyboard.current_focus() else {
            return;
        };
        let target = focus.surface();
        if !crate::compositor::client::is_x11_surface(target) {
            self.keyboard.clone().inject_text_keysyms(self, symbols);
            return;
        }
        let Some(client) = target.client() else {
            return;
        };
        if symbols.is_empty() {
            return;
        }
        self.expire_overlay(true);
        let source = self.seat_map();
        let recent = self
            .soft
            .overlay
            .as_ref()
            .map_or(&[][..], |o| o.bindings.as_slice());
        let Some(Injection {
            file,
            codes,
            bindings,
        }) = extend(&source, recent, symbols, &self.keyboard.pressed_keys())
        else {
            tracing::warn!("No usable X11 keymap for keyboard text");
            return;
        };
        let keyboards = self.keyboard.client_keyboards(&client).collect::<Vec<_>>();
        for k in keyboards {
            if file.send(&k).is_err() {
                continue;
            }
            k.modifiers(serial(), 0, 0, 0, 0);
            for &code in &codes {
                for state in [KeyState::Pressed, KeyState::Released] {
                    k.key(serial(), InputTime::now().millis(), code, state.into());
                }
            }
            self.sync_modifiers(&k);
        }
        // X11 has no acknowledgement for client-side keysym lookup. Limit
        // the lifetime of extra bindings without delaying input or blocking
        // the compositor. The next tick also cleans up on focus loss.
        self.soft.overlay = Some(Overlay {
            bridge: client,
            target: target.clone(),
            expires: Instant::now() + Duration::from_millis(500),
            bindings,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequences_keep_repeated_symbols_and_avoid_held_and_mapped_keys() {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map =
            xkb::Keymap::new_from_names(&ctx, "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
                .unwrap();
        let source = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
        let symbols = "👩‍👩‍👧".chars().map(Keysym::from_char).collect::<Vec<_>>();
        let held = [xkb::Keycode::new(8)].into_iter().collect();
        let injection = extend(&source, &[], &symbols, &held).unwrap();
        assert_eq!(injection.bindings.len(), 3);
        for (code, sym) in injection.codes.iter().zip(symbols) {
            assert_ne!(*code, 0);
            assert_eq!(map.num_layouts_for_key(xkb::Keycode::new(*code + 8)), 0);
            assert!(injection.bindings.contains(&(*code + 8, sym)));
        }
        let all = (8..=255).map(xkb::Keycode::new).collect();
        assert!(extend(&source, &[], &[Keysym::from_char('é')], &all).is_none());
    }
}
