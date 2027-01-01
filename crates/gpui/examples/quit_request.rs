#![cfg_attr(target_family = "wasm", no_main)]

//! Asks before quitting with unsaved changes, and answers once the user has decided.

#[path = "example_support/fonts.rs"]
mod example_support;

use gpui::{
    App, Bounds, Context, Div, KeyBinding, Menu, MenuItem, QuitRequest, Stateful, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

actions!(quit_request, [Quit]);

struct Editor {
    unsaved: bool,
    quit_request: Option<QuitRequest>,
}

impl Editor {
    fn quit_requested(&mut self, request: QuitRequest, cx: &mut Context<Self>) {
        if !self.unsaved {
            request.allow();
            return;
        }
        // Keep the request until the user clicks one of the buttons below.
        self.quit_request = Some(request);
        cx.activate(true);
        cx.notify();
    }
}

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_4()
            .p_8()
            .bg(rgb(0x18181b))
            .text_color(rgb(0xf4f4f5))
            .child(if self.unsaved {
                "This document has unsaved changes."
            } else {
                "All changes are saved."
            })
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button("toggle", if self.unsaved { "Save" } else { "Edit" }).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.unsaved = !this.unsaved;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(button("quit", "Quit").on_click(|_, _, cx| cx.request_quit())),
            )
            .when(self.quit_request.is_some(), |this| {
                this.child("Quit without saving?").child(
                    div()
                        .flex()
                        .gap_3()
                        .child(button("discard", "Discard changes").on_click(cx.listener(
                            |this, _, _, _| {
                                if let Some(request) = this.quit_request.take() {
                                    request.allow();
                                }
                            },
                        )))
                        .child(button("keep", "Keep editing").on_click(cx.listener(
                            |this, _, _, cx| {
                                // Dropping the request refuses it.
                                this.quit_request = None;
                                cx.notify();
                            },
                        ))),
                )
            })
    }
}

fn button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded_md()
        .bg(rgb(0x3f3f46))
        .hover(|style| style.bg(rgb(0x52525b)))
        .cursor_pointer()
        .child(label)
}

fn run_example() {
    application().run(|cx: &mut App| {
        if !example_support::load_fonts(cx) {
            return;
        }
        let editor = cx.new(|_| Editor {
            unsaved: true,
            quit_request: None,
        });

        // The system asks here when the user quits from the macOS Dock or logs out.
        cx.on_quit_requested({
            let editor = editor.clone();
            move |request, cx| editor.update(cx, |editor, cx| editor.quit_requested(request, cx))
        })
        .detach();

        // `App::quit` wouldn't ask.
        cx.on_action(|_: &Quit, cx| cx.request_quit());
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
        cx.set_menus([Menu::new("Quit Request").items([MenuItem::action("Quit", Quit)])]);

        let bounds = Bounds::centered(None, size(px(420.), px(280.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                // Closing the only window asks the same question.
                window.on_window_should_close(cx, |_, cx| {
                    cx.request_quit();
                    false
                });
                editor
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    env_logger::init();
    run_example();
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    run_example();
}
