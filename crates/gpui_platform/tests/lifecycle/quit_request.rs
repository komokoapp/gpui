//! Quitting an app whose [`gpui::App::on_quit_requested`] handler refuses.

use std::{cell::Cell, rc::Rc};

use futures::channel::oneshot;
use gpui::QuitMode;

use crate::desktop;

pub(crate) fn run_child(completed: &'static str) {
    desktop::application(QuitMode::Explicit).run(move |cx| {
        let requests = Rc::new(Cell::new(0));
        let (send, asked) = oneshot::channel();
        let send = Cell::new(Some(send));
        cx.on_quit_requested({
            let requests = requests.clone();
            move |request, _| {
                requests.set(requests.get() + 1);
                request.refuse();
                if let Some(send) = send.take() {
                    let _ = send.send(());
                }
            }
        })
        .detach();
        cx.on_app_quit(move |_| {
            assert_eq!(requests.get(), 1, "`App::quit` must not ask");
            async move { println!("{completed}") }
        })
        .detach();

        cx.request_quit();
        cx.spawn(async move |cx| {
            asked.await.unwrap();
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
