# Security

Hyprdows installs a low-level keyboard hook to detect its own shortcuts. It only acts on the exact combinations you bind (by default Win+digit, Win+Shift+digit, Win+`, Win+Shift+P, Win+Shift+X, Win+Shift+` and Win+Shift+arrows; Win+Tab in Hyprland style, Alt+Tab if you turn it on) and writes a diagnostic line for a key press only while the Windows key is held. For transitions and the overview it takes pictures of the screen and of open windows; they stay in memory and are never saved or sent. What you type in the overview to find a window is not logged. It does not send keystrokes anywhere, has no network code, and keeps its configuration in `%APPDATA%\Hyprdows`.

To report a vulnerability, please open a private security advisory on GitHub (Security tab) instead of a public issue.
