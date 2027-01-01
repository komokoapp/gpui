gpui: Custom platform implementations must add `Platform::on_quit_request`,
as an explicit no-op if the system doesn't ask before it quits an app.
