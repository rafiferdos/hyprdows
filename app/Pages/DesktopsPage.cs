using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class DesktopsPage : Page
{
    public DesktopsPage()
    {
        var c = AppState.Cfg;
        Content = Ui.Page("Desktops", "Desktops", "How many desktops get hotkeys, what they're called, and what opens on an empty one.", b =>
        {
            var nb = new NumberBox { Value = c.Desktops, Minimum = 1, Maximum = 9, SpinButtonPlacementMode = NumberBoxSpinButtonPlacementMode.Inline, Width = 130 };
            nb.ValueChanged += (_, e) => { if (double.IsNaN(e.NewValue)) return; c.Desktops = (int)e.NewValue; Config.FillShortcuts(c.Shortcuts, c.Desktops); AppState.Save(); App.Main!.Show(new DesktopsPage()); };
            b.Children.Add(Ui.Card("\uE7F4", "Desktop count", "Highest N bound to Win+N. Windows keeps your extra desktops either way.", nb));
            b.Children.Add(Ui.Section("Per desktop"));
            var names = AppState.Status?.Names ?? [];
            for (int i = 1; i <= c.Desktops; i++)
            {
                int n = i;
                var name = new TextBox { PlaceholderText = "Name", Width = 150, Text = n - 1 < names.Length ? names[n - 1] : "" };
                name.LostFocus += (_, _) => AppState.Engine.Send(new { cmd = "rename", n, name = name.Text });
                var cmd = new TextBox { PlaceholderText = "App to open when empty", Width = 260, Text = c.Launch.TryGetValue(n.ToString(), out var v) ? v : "" };
                cmd.TextChanged += (_, _) => { if (string.IsNullOrWhiteSpace(cmd.Text)) c.Launch.Remove(n.ToString()); else c.Launch[n.ToString()] = cmd.Text.Trim(); AppState.Save(); };
                var browse = Ui.Btn("", async () =>
                {
                    var pk = new Microsoft.Windows.Storage.Pickers.FileOpenPicker(App.Main!.AppWindow.Id) { FileTypeFilter = { ".exe", ".lnk" } };
                    var f = await pk.PickSingleFileAsync(); if (f != null) cmd.Text = f.Path;
                }, "\uE838");
                b.Children.Add(Ui.Card("\uE7F4", $"Desktop {n}", "Name · launch-on-empty app",
                    new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { name, cmd, browse } }));
            }
        });
    }
}
