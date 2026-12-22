using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Windows.System;
namespace Hyprdows;

public sealed class ShortcutsPage : Page
{
    static string Friendly(string a)
    {
        var p = a.Split(':');
        return p[0] switch
        {
            "goto" => $"Go to desktop {p[1]}", "move" => $"Move window to desktop {p[1]}", "last" => "Toggle last desktop",
            "pin" => "Pin window to all desktops", "scratch" => "Show / minimize scratchpad", "scratch_set" => "Mark window as scratchpad", "overview" => "Overview of all workspaces", "next" => "Next desktop", "prev" => "Previous desktop", _ => a
        };
    }

    static string? KeyName(VirtualKey k)
    {
        int v = (int)k;
        if (v >= 48 && v <= 57 || v >= 65 && v <= 90) return ((char)v).ToString();
        if (v >= 96 && v <= 105) return ((char)(v - 48)).ToString();
        if (v >= 112 && v <= 135) return "F" + (v - 111);
        return k switch
        {
            VirtualKey.Left => "Left", VirtualKey.Right => "Right", VirtualKey.Up => "Up", VirtualKey.Down => "Down", VirtualKey.Tab => "Tab", VirtualKey.Space => "Space", VirtualKey.Enter => "Enter",
            _ => v switch { 192 => "Grave", 189 => "Minus", 187 => "Equals", 188 => "Comma", 190 => "Period", 191 => "Slash", 186 => "Semicolon", 222 => "Quote", 219 => "LBracket", 221 => "RBracket", 220 => "Backslash", _ => null }
        };
    }

    string? Warn(Shortcut s, string keys)
    {
        var parts = keys.Split('+').Select(x => x.Trim().ToLowerInvariant()).ToList();
        bool win = parts.Contains("win");
        if (win && parts.Contains("ctrl")) return "Ctrl+Win is Wispr Flow's push-to-talk, avoid it.";
        if (win && parts.Contains("alt")) return "Alt+Win combos are used by Wispr Flow shortcuts.";
        var dup = AppState.Cfg.Shortcuts.FirstOrDefault(o => o != s && string.Equals(o.Keys, keys, StringComparison.OrdinalIgnoreCase));
        if (dup != null) return $"Already used by “{Friendly(dup.Action)}”.";
        return null;
    }

    async Task Capture(Shortcut s, Button btn)
    {
        var mods = s.Keys.Split('+').Select(x => x.Trim()).ToList(); mods.RemoveAt(mods.Count - 1);
        string? key = s.Keys.Length == 0 ? null : s.Keys.Split('+').Last();
        ToggleButton T(string n) => new ToggleButton { Content = n, IsChecked = mods.Contains(n, StringComparer.OrdinalIgnoreCase), MinWidth = 72 };
        var tw = T("Win"); var ts = T("Shift"); var tc = T("Ctrl"); var ta = T("Alt");
        var caps = new Border { MinHeight = 32, HorizontalAlignment = HorizontalAlignment.Center };
        var warn = new TextBlock { Style = Ui.Themed("CautionText"), TextWrapping = TextWrapping.Wrap };
        string Build() => string.Join("+", new[] { tw.IsChecked == true ? "Win" : null, tc.IsChecked == true ? "Ctrl" : null, ta.IsChecked == true ? "Alt" : null, ts.IsChecked == true ? "Shift" : null, key }.Where(x => x != null));
        void Update()
        {
            warn.Text = Warn(s, Build()) ?? "";
            caps.Child = key == null ? new TextBlock { Text = "Press a key", FontSize = 20 } : Ui.Keys(Build());
        }
        Update();
        foreach (var t in new[] { tw, ts, tc, ta }) { t.Checked += (_, _) => Update(); t.Unchecked += (_, _) => Update(); }
        var panel = new StackPanel { Spacing = 14, Width = 380, Children = {
            new TextBlock { Text = "Choose modifiers, then press the main key.", Style = Ui.Themed("SecondaryText") },
            new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, HorizontalAlignment = HorizontalAlignment.Center, Children = { tw, ts, tc, ta } },
            new Border { Padding = new Thickness(0, 16, 0, 16), CornerRadius = new CornerRadius(8), Style = Ui.Themed("KeyBox"), Child = caps },
            warn } };
        var dlg = new ContentDialog { Title = Friendly(s.Action), Content = panel, PrimaryButtonText = "Save", SecondaryButtonText = "Turn off", CloseButtonText = "Cancel", IsPrimaryButtonEnabled = key != null, DefaultButton = ContentDialogButton.Primary, XamlRoot = XamlRoot, RequestedTheme = ActualTheme };
        dlg.PreviewKeyDown += (_, e) =>
        {
            var n = KeyName(e.Key); if (n == null) return;
            key = n; dlg.IsPrimaryButtonEnabled = true; Update(); e.Handled = true;
        };
        var result = await dlg.ShowAsync();
        if (result == ContentDialogResult.None) return;
        s.Keys = result == ContentDialogResult.Primary ? Build() : ""; Label(btn, s); AppState.Save();
    }

    static void Label(Button btn, Shortcut s)
    {
        btn.Content = Ui.Keys(s.Keys);
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(btn, $"{Friendly(s.Action)}: {(s.Keys.Length == 0 ? "off" : s.Keys)}. Change");
    }

    public ShortcutsPage()
    {
        Content = Ui.Page("Shortcuts", "Every hotkey is rebindable. Hyprdows only claims the exact combos below, so other tools' shortcuts keep working.", b =>
        {
            b.Children.Add(Ui.Card("\uE777", "Restore default shortcuts", "Win+1…9, Win+Shift+1…9, Win+`, Win+Shift+P, Win+Shift+←/→, Win+Tab for the overview and the scratchpad keys (Win+Shift+X, Win+Shift+`).", Ui.Btn("Restore", () => { AppState.Cfg.Shortcuts = Config.DefaultShortcuts(AppState.Cfg.Desktops); AppState.Save(); App.Main!.Show(new ShortcutsPage()); }, "\uE777")));
            b.Children.Add(CarouselPage.AltTab());
            static string GroupOf(Shortcut s) => s.Action.Split(':')[0] switch { "goto" => "Switch desktop", "move" => "Move window", _ => "Other" };
            foreach (var group in new[] { "Switch desktop", "Move window", "Other" })
            {
                var items = AppState.Cfg.Shortcuts.Where(s => GroupOf(s) == group).ToList();
                if (items.Count == 0) continue;
                b.Children.Add(Ui.Section(group));
                var cards = new Columns();
                b.Children.Add(cards);
                foreach (var s in items)
                {
                    var btn = new Button { MinWidth = 150 };
                    Label(btn, s);
                    var sc = s; btn.Click += async (_, _) => await Capture(sc, btn);
                    cards.Children.Add(Ui.Card("\uE765", Friendly(s.Action), s.Action == "overview" && !WorkspaceStyles.Hyprland ? "Only in Hyprland style. Until then the keys stay with Windows." : "", btn));
                }
            }
        });
    }
}
