use crate::test;
use gpui::AsyncApp;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use std::{cell::Cell, rc::Rc};

/// AppKit waits for the answer in a nested run loop. Another `terminate:` in the meantime
/// must not quit, which is what AppKit does by default.
#[test]
async fn terminate_waits_for_the_application(cx: &mut AsyncApp) {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let asked = Rc::new(Cell::new(0));
    let _subscriptions = cx.update(|cx| {
        let asked = asked.clone();
        [
            // Quitting would end the test run with a successful status.
            cx.on_app_quit(|_| -> std::future::Ready<()> { std::process::abort() }),
            cx.on_quit_requested(move |request, cx| {
                asked.set(asked.get() + 1);
                let app = app.clone();
                cx.spawn(async move |_| {
                    app.terminate(None);
                    request.refuse();
                })
                .detach();
            }),
        ]
    });

    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    for expected in 1..=2 {
        app.terminate(None);
        assert_eq!(asked.get(), expected);
    }
}
