// Copyright 2026 the Xilem Authors
// SPDX-License-Identifier: Apache-2.0

//! Clipboard transport follows Winit's actual display, rather than `$DISPLAY`.
use copypasta::{ClipboardContext, ClipboardProvider, nop_clipboard::NopClipboardContext};
use winit::event_loop::ActiveEventLoop;

pub(crate) fn for_display(event_loop: &ActiveEventLoop) -> Box<dyn ClipboardProvider> {
    #[cfg(target_os = "linux")]
    {
        use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
        let display = event_loop.owned_display_handle();
        let raw = display.display_handle().map(|handle| handle.as_raw());
        if let Ok(RawDisplayHandle::Wayland(handle)) = raw {
            return Box::new(wayland::Clipboard::new(display, handle));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = event_loop;
    let context = ClipboardContext::new()
        .map(|provider| -> Box<dyn ClipboardProvider> { Box::new(provider) });
    if cfg!(target_os = "linux") {
        context.unwrap_or_else(|error| {
            tracing::warn!(?error, "Unable to initialize clipboard");
            Box::new(NopClipboardContext)
        })
    } else {
        context.unwrap()
    }
}

#[cfg(target_os = "linux")]
mod wayland {
    use copypasta::{ClipboardProvider, wayland_clipboard};
    use std::error::Error;
    use winit::{event_loop::OwnedDisplayHandle, raw_window_handle::WaylandDisplayHandle};

    pub(super) struct Clipboard {
        // Drop the worker before its connection owner, including after Winit exits.
        provider: wayland_clipboard::Clipboard,
        _display: OwnedDisplayHandle,
    }

    impl Clipboard {
        #[allow(unsafe_code)]
        pub(super) fn new(display: OwnedDisplayHandle, handle: WaylandDisplayHandle) -> Self {
            // SAFETY: handle comes from this owned Winit display. Keeping that
            // owner until after provider drop keeps wl_display valid for its worker.
            let (_, provider) = unsafe {
                wayland_clipboard::create_clipboards_from_external(handle.display.as_ptr())
            };
            Self {
                provider,
                _display: display,
            }
        }
    }

    impl ClipboardProvider for Clipboard {
        fn get_contents(&mut self) -> Result<String, Box<dyn Error + Send + Sync>> {
            self.provider.get_contents()
        }

        fn set_contents(&mut self, text: String) -> Result<(), Box<dyn Error + Send + Sync>> {
            self.provider.set_contents(text)
        }
    }
}
