using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class GeneralPage : Page
{
    public GeneralPage()
    {
        var c = AppState.Cfg;
        Content = Ui.Page("General", "General", "Startup, appearance and about.", b =>
        {
            b.Children.Add(Ui.Card("\uE73E", "Setup check", "Find shortcuts that already mean something on this PC.", Ui.Btn("Run", () => App.Main!.Show(new SetupPage()), "\uE73E")));
            b.Children.Add(Ui.Card("\uE7E8", "Start with Windows", "Runs the engine in the background at sign-in.", Ui.Toggle(c.Autostart, v => { c.Autostart = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE790", "Theme", "Follow Windows or force light / dark.", Ui.Combo(["Use system setting", "Light", "Dark"], c.Theme switch { "light" => 1, "dark" => 2, _ => 0 }, i =>
            {
                c.Theme = i switch { 1 => "light", 2 => "dark", _ => "system" }; AppState.Save(); App.Main?.ApplyTheme();
            })));
            b.Children.Add(Ui.Card("\uE8B7", "Config folder", AppState.Dir, Ui.Btn("Open", () => { try { Directory.CreateDirectory(AppState.Dir); System.Diagnostics.Process.Start("explorer.exe", AppState.Dir); } catch { } }, "\uE838")));
            b.Children.Add(Ui.Card("\uE777", "Reset to defaults", "Restores every Hyprdows setting. Your theme is kept.", Ui.Btn("Reset", async () =>
            {
                var d = new ContentDialog { Title = "Reset all settings?", Content = "This restores shortcuts, animation, sound and behavior to their defaults.", PrimaryButtonText = "Reset", CloseButtonText = "Cancel", DefaultButton = ContentDialogButton.Close, XamlRoot = XamlRoot, RequestedTheme = ActualTheme };
                if (await d.ShowAsync() == ContentDialogResult.Primary) { AppState.Reset(); App.Main!.Show(new GeneralPage()); }
            }, "\uE777")));
            b.Children.Add(Ui.Section("Diagnostics"));
            var s0 = AppState.Status;
            string diag = s0 == null ? "Engine not connected." : $"Engine {s0.Version} · keyboard hook {(s0.HookInstalled ? "installed" : "NOT installed")} ({s0.HookReinstalls} recoveries) · audio {(s0.Audio ? "ok" : (string.IsNullOrEmpty(s0.AudioError) ? "unavailable" : s0.AudioError))} · animator {(s0.Animator ? "on" : "off")}" + (string.IsNullOrEmpty(s0.LastError) ? "" : $" · last error: {s0.LastError}");
            b.Children.Add(Ui.Card("\uE9D9", "Engine status", diag, new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = {
                Ui.Btn("Test sound", () => AppState.Engine.Send(new { cmd = "play_sound", pack = AppState.Cfg.Sound.Pack }), "\uE768"),
                Ui.Btn("Open log", () => { try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(System.IO.Path.Combine(AppState.Dir, "engine.log")) { UseShellExecute = true }); } catch { } }, "\uE8A5") } }));
            b.Children.Add(Ui.Section("About"));
            var st = AppState.Status;
            b.Children.Add(Ui.Card("\uE946", $"Hyprdows {System.Reflection.Assembly.GetExecutingAssembly().GetName().Version?.ToString(3)}", "Hyprland-style animated virtual desktops for Windows 11. Rust engine + WinUI 3 app." + (st != null ? $"  Engine {st.Version}, animator {(st.Animator ? "on" : "off")}, audio {(st.Audio ? "on" : "off")}." : "  Engine not connected."),
                new HyperlinkButton { Content = "GitHub", NavigateUri = new Uri("https://github.com/rafiferdos/hyprdows") }));
        });
    }
}
