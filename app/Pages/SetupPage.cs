using System.Text.Json;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public record ConflictItem(string Action, string Keys, string Alt);
public record Conflict(string Title, string Owner, string Detail, List<ConflictItem> Items);
record ConflictReply(List<Conflict> Conflicts);

/// First-run check: shortcuts that already mean something on this PC, and what to do about each. Nothing changes without a choice.
public sealed class SetupPage : Page
{
    readonly StackPanel _list = new() { Spacing = 8 };
    readonly List<(Conflict c, ComboBox box)> _choices = new();
    readonly Button _done;

    public SetupPage()
    {
        _done = Ui.Btn("Apply and finish", Apply, "\uE73E", true);
        _done.IsEnabled = false;
        Content = Ui.Page("Setup", "Choose how workspaces should work, then what to do about shortcuts that already mean something on this PC.", b =>
        {
            b.Children.Add(Ui.Section("How workspaces work"));
            b.Children.Add(new StylePicker(async () => await Scan())); // Hyprland style takes one more shortcut
            b.Children.Add(CarouselPage.AltTab());
            b.Children.Add(Ui.Section("Shortcuts"));
            b.Children.Add(_list);
            b.Children.Add(Ui.Card("\uE946", "What this can't see", "Windows does not let one app list another app's keyboard hooks. Also, Windows never delivers hotkeys to Hyprdows while an app running as administrator has focus."));
            b.Children.Add(new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Margin = new Thickness(0, 12, 0, 0), Children = { _done, Ui.Btn("Skip for now", Finish) } });
        });
        Loaded += async (_, _) => await Scan();
    }

    async Task Scan()
    {
        _list.Children.Clear(); _choices.Clear();
        _list.Children.Add(new ProgressRing { IsActive = true, HorizontalAlignment = HorizontalAlignment.Left });
        AppState.FlushNow();
        string? reply = null;
        for (int i = 0; i < 8 && reply == null; i++) { reply = await EngineClient.Query(new { cmd = "conflicts" }); if (reply == null) await Task.Delay(800); }
        _list.Children.Clear();
        List<Conflict>? found = null;
        try { if (reply != null) found = JsonSerializer.Deserialize<ConflictReply>(reply, AppState.Json)?.Conflicts; } catch (JsonException) { }
        if (found == null)
        {
            _list.Children.Add(Ui.Card("\uE783", "The engine didn't answer", "Shortcuts could not be checked.", Ui.Btn("Try again", async () => await Scan(), "\uE72C")));
            return;
        }
        if (found.Count == 0) _list.Children.Add(Ui.Card("\uE73E", "No conflicts found", "Every Hyprdows shortcut is free on this PC."));
        foreach (var c in found)
        {
            var desc = $"{c.Owner}: {c.Detail}";
            ComboBox? box = null;
            if (c.Items.Count > 0)
            {
                var alt = c.Items[0].Alt;
                var options = new List<string> { "Hyprdows takes it", $"Keep {(c.Owner == "Windows" ? "the Windows one" : "the other app's")}" };
                if (alt.Length > 0) options.Add(c.Items.Count == 1 ? $"Use {alt} instead" : $"Use {alt} … instead");
                box = Ui.Combo(options.ToArray(), 0, _ => { }, 260);
                _choices.Add((c, box));
            }
            FrameworkElement? choice = box;
            if (box != null)
            {
                // the keys in question, drawn: the first one and how many more share this answer
                var keys = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { Ui.Keys(c.Items[0].Keys) } };
                if (c.Items.Count > 1) keys.Children.Add(new TextBlock { Text = $"+{c.Items.Count - 1} more", Style = Ui.Themed("SecondaryText"), VerticalAlignment = VerticalAlignment.Center });
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(box, c.Title);
                choice = new Wrap(keys, box) { Gap = 12 };
            }
            _list.Children.Add(Ui.Card("\uE7BA", c.Title.Replace("Grave", "`"), desc, choice));
        }
        _done.IsEnabled = true;
    }

    void Apply()
    {
        foreach (var (c, box) in _choices)
            foreach (var item in c.Items)
            {
                var s = AppState.Cfg.Shortcuts.FirstOrDefault(x => x.Action == item.Action);
                if (s == null) continue;
                if (box.SelectedIndex == 1) s.Keys = "";                                // disabled: the other one keeps working
                else if (box.SelectedIndex == 2 && item.Alt.Length > 0) s.Keys = item.Alt;
            }
        Finish();
    }

    void Finish()
    {
        AppState.Cfg.Onboarded = true;
        AppState.Save();
        App.Main!.Show(new HomePage());
    }
}
