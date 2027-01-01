gpui_platform_windows: End an IME composition when its input loses the focus or
the application replaces or unmarks its text. The input keeps the composed
letters once. Before, the next key could continue the composition in the newly
focused input or insert the letters again.
