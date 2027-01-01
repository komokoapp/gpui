gpui: Ask the user about unsaved changes before the app quits with
`App::on_quit_requested`. On macOS it covers quitting from the Dock, logging
out, restarting and shutting down, and the handler can answer later. Windows
needs the answer before the handler returns. `App::request_quit` asks the same
handler from an app's own Quit command, and `App::quit` still quits without
asking. Use `TestPlatform::simulate_quit_request` in tests.
