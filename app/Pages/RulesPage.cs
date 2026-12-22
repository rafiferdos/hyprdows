using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

/// App rules (new windows of a program go to a desktop) and the scratchpad.
public sealed class RulesPage : Page
{
    public RulesPage()
    {
        var c = AppState.Cfg;
        Content = Ui.Page("Rules", "Give programs a home desktop, and keep one window a keystroke away.", b =>
        {
            b.Children.Add(Ui.Section("App rules"));
            var rules = new Columns();
            foreach (var (exe, desktop) in c.Rules.OrderBy(r => r.Value).ThenBy(r => r.Key))
            {
                var pick = Ui.Combo(Desktops(), desktop - 1, i => { c.Rules[exe] = i + 1; AppState.Save(); }, 150);
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(pick, $"Desktop for {exe}");
                var remove = Ui.Btn("", () => { c.Rules.Remove(exe); AppState.Save(); App.Main!.Show(new RulesPage()); }, "\uE74D");
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(remove, $"Remove rule for {exe}");
                rules.Children.Add(Ui.Card("\uE71D", exe, "New windows open on this desktop", new Wrap(pick, remove)));
            }
            if (rules.Children.Count > 0) b.Children.Add(rules);

            var apps = new ComboBox { Width = 230, PlaceholderText = "Running program", IsEditable = true };
            apps.DropDownOpened += (_, _) =>
            {
                apps.Items.Clear();
                foreach (var name in Process.GetProcesses().Where(p => p.MainWindowHandle != 0 && !p.ProcessName.StartsWith("hyprdows", StringComparison.OrdinalIgnoreCase))
                             .Select(p => p.ProcessName + ".exe").Distinct().OrderBy(n => n)) apps.Items.Add(name);
            };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(apps, "Program");
            var target = Ui.Combo(Desktops(), 1, _ => { }, 130);
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(target, "Desktop");
            var add = Ui.Btn("Add", () =>
            {
                var exe = (apps.SelectedItem as string ?? apps.Text)?.Trim();
                if (string.IsNullOrEmpty(exe)) return;
                if (!exe.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)) exe += ".exe";
                c.Rules[exe] = target.SelectedIndex + 1; AppState.Save(); App.Main!.Show(new RulesPage());
            }, "\uE710", true);
            // the app opens where you are, goes to its desktop, and you stay put
            var goes = new MiniDesktops(() =>
            {
                int n = target.SelectedIndex + 1, here = n == 1 ? 1 : 0, to = n > 3 ? 2 : n - 1, third = Math.Max(n, 3);
                return [new(here, Third: third), new(here, here, "app opens", Third: third), new(here, to, $"goes to {n}", Third: third)];
            });
            target.SelectionChanged += (_, _) => goes.Play();
            b.Children.Add(Ui.Card("\uE710", "Add a rule", "Windows that are already open stay where they are.", new Wrap(apps, target, add), goes));

            b.Children.Add(Ui.Section("Scratchpad"));
            string Keys(string action) => c.Shortcuts.FirstOrDefault(s => s.Action == action)?.Keys ?? "";
            var show = Keys("scratch");
            b.Children.Add(new Columns(
                Ui.Card("\uE718", "Mark a window", "Focus a window and press this to make it the scratchpad. Press again to clear it.", Ui.Keys(Keys("scratch_set"))),
                Ui.Card("\uE8A7", "Show or minimize it", "Brings the scratchpad window to the desktop you are on, or minimizes it.", Ui.Keys(show),
                    new MiniDesktops(() => [new(0, 2), new(0, 0, show.Length == 0 ? "off" : show, Focus: true), new(0, -1, "again: minimized")])),
                Ui.Card("\uE765", "Change these keys", "On the Shortcuts tab.", Ui.Btn("Open", () => App.Main!.Show(new ShortcutsPage()), "\uE765"))));
        });
    }

    static string[] Desktops() => Enumerable.Range(1, 9).Select(n => $"Desktop {n}").ToArray();
}
