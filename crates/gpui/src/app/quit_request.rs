/// A request to quit the application, which the handler registered with
/// [`App::on_quit_requested`](crate::App::on_quit_requested) answers.
///
/// Answer it in the handler, or keep it and answer later. Dropping it without an
/// answer refuses, so closing the dialog that holds it leaves the application running.
#[must_use = "dropping a quit request refuses it"]
pub struct QuitRequest {
    answer: Option<Box<dyn FnOnce(bool)>>,
}

impl QuitRequest {
    /// Creates a request for a [`Platform`](crate::Platform) to pass to its
    /// `on_quit_request` callback. `answer` runs once, with whether the application
    /// may quit. It can run while the application is being updated.
    pub fn new(answer: impl FnOnce(bool) + 'static) -> Self {
        Self {
            answer: Some(Box::new(answer)),
        }
    }

    /// Lets the application quit.
    pub fn allow(self) {
        self.answer(true);
    }

    /// Keeps the application running.
    pub fn refuse(self) {
        self.answer(false);
    }

    pub(super) fn answer(mut self, allowed: bool) {
        if let Some(answer) = self.answer.take() {
            answer(allowed);
        }
    }
}

impl Drop for QuitRequest {
    fn drop(&mut self) {
        if let Some(answer) = self.answer.take() {
            answer(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::QuitRequest;
    use crate::{App, TestAppContext};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };

    /// Counts how often the application has quit.
    fn count_quits(cx: &TestAppContext) -> Rc<Cell<usize>> {
        let quits = Rc::new(Cell::new(0));
        cx.update(|cx| {
            let quits = quits.clone();
            cx.on_app_quit(move |_| {
                quits.set(quits.get() + 1);
                async {}
            })
            .detach();
        });
        quits
    }

    /// Registers a handler that keeps each request, as one that shows a dialog does.
    fn keep_requests(cx: &TestAppContext) -> Rc<RefCell<Vec<QuitRequest>>> {
        let kept = Rc::new(RefCell::new(Vec::new()));
        cx.update(|cx| {
            let kept = kept.clone();
            cx.on_quit_requested(move |request, _| kept.borrow_mut().push(request))
                .detach();
        });
        kept
    }

    #[gpui::test]
    async fn without_a_handler_the_app_quits(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        assert_eq!(cx.platform().simulate_quit_request().await, Ok(true));
        cx.run_until_parked();
        assert_eq!(quits.get(), 1);
    }

    #[gpui::test]
    fn the_handler_refuses_then_allows(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        let unsaved = Rc::new(Cell::new(true));
        cx.update(|cx| {
            let unsaved = unsaved.clone();
            cx.on_quit_requested(move |request, _| {
                if unsaved.get() {
                    request.refuse();
                } else {
                    request.allow();
                }
            })
            .detach();
        });

        for (unsaved_changes, expected_quits) in [(true, 0), (true, 0), (false, 1)] {
            unsaved.set(unsaved_changes);
            let mut answer = cx.platform().simulate_quit_request();
            cx.run_until_parked();
            assert_eq!(answer.try_recv(), Ok(Some(!unsaved_changes)));
            assert_eq!(quits.get(), expected_quits);
        }
    }

    #[gpui::test]
    fn the_answer_can_come_later(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        let kept = keep_requests(cx);
        let answers: [(fn(QuitRequest), bool); 3] = [
            (QuitRequest::refuse, false),
            // As when the dialog that holds the request closes.
            (drop, false),
            (QuitRequest::allow, true),
        ];
        for (answer_request, allowed) in answers {
            let mut answer = cx.platform().simulate_quit_request();
            cx.run_until_parked();
            assert_eq!(answer.try_recv(), Ok(None));
            assert_eq!(quits.get(), 0);

            let request = kept.borrow_mut().pop().expect("the handler was asked");
            // An answer usually comes from an input handler, which updates the app.
            cx.update(|_| answer_request(request));
            cx.run_until_parked();
            assert_eq!(answer.try_recv(), Ok(Some(allowed)));
            assert_eq!(quits.get(), usize::from(allowed));
        }
    }

    #[gpui::test]
    fn requests_share_the_pending_answer(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        let kept = keep_requests(cx);
        for allowed in [false, true] {
            cx.update(|cx| cx.request_quit());
            cx.run_until_parked();
            let mut first = cx.platform().simulate_quit_request();
            let mut second = cx.platform().simulate_quit_request();
            cx.run_until_parked();
            assert_eq!(kept.borrow().len(), 1, "the handler is asked once");
            assert_eq!((first.try_recv(), second.try_recv()), (Ok(None), Ok(None)));

            let request = kept.borrow_mut().pop().unwrap();
            request.answer(allowed);
            cx.run_until_parked();
            assert_eq!(first.try_recv(), Ok(Some(allowed)));
            assert_eq!(second.try_recv(), Ok(Some(allowed)));
            assert_eq!(quits.get(), usize::from(allowed));
        }
    }

    #[gpui::test]
    fn quit_does_not_ask(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        let kept = keep_requests(cx);
        let _answer = cx.platform().simulate_quit_request();
        cx.run_until_parked();
        assert_eq!(kept.borrow().len(), 1);

        cx.update(|cx| cx.quit());
        cx.run_until_parked();
        assert_eq!(kept.borrow().len(), 1);
        assert_eq!(quits.get(), 1);
    }

    #[gpui::test]
    fn only_the_current_handler_is_asked(cx: &mut TestAppContext) {
        let quits = count_quits(cx);
        let replaced = keep_requests(cx);
        let refusals = Rc::new(Cell::new(0));
        let subscription = cx.update(|cx| {
            let refusals = refusals.clone();
            cx.on_quit_requested(move |request, _| {
                refusals.set(refusals.get() + 1);
                request.refuse();
            })
        });
        cx.update(|cx| cx.request_quit());
        cx.run_until_parked();
        assert_eq!((replaced.borrow().len(), refusals.get()), (0, 1));
        assert_eq!(quits.get(), 0);

        drop(subscription);
        cx.update(|cx| cx.request_quit());
        cx.run_until_parked();
        assert_eq!((replaced.borrow().len(), refusals.get()), (0, 1));
        assert_eq!(quits.get(), 1);
    }

    /// Windows delivers requests synchronously, which can be in the middle of an update.
    #[gpui::test]
    fn a_request_during_an_update_is_asked_after_it(cx: &mut TestAppContext) {
        let kept = keep_requests(cx);
        let answer = Rc::new(Cell::new(None));
        cx.update(|_: &mut App| {
            let answer = answer.clone();
            cx.platform()
                .request_quit(QuitRequest::new(move |allowed| answer.set(Some(allowed))));
            assert!(kept.borrow().is_empty());
        });
        cx.run_until_parked();
        assert_eq!(answer.get(), None);
        kept.borrow_mut().pop().unwrap().refuse();
        assert_eq!(answer.get(), Some(false));
    }
}
