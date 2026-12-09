# Security

Hyprdows installs a low-level keyboard hook to detect its own shortcuts. It only acts on the exact combinations you bind (by default Win+digit, Win+Shift+digit, Win+`, Win+Shift+P and Win+Shift+arrows) and writes a diagnostic line for a key press only while the Windows key is held. It does not send keystrokes anywhere, has no network code, and keeps its configuration in `%APPDATA%\Hyprdows`.

To report a vulnerability, please open a private security advisory on GitHub (Security tab) instead of a public issue.
