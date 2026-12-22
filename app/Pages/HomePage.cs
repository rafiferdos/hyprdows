using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class HomePage : Page
{
    readonly TextBlock _big = new(), _name = new(), _of = new(), _stats = new();
    readonly Wrap _strip = new() { Gap = 10 };
    readonly InfoBar _bar = new() { IsClosable = false, Severity = InfoBarSeverity.Warning, Title = "Engine isn't running", Message = "Hotkeys and animations are off until it starts." };
    readonly InfoBar _err = new() { IsClosable = false, Severity = InfoBarSeverity.Error, Title = "Hyprdows hit a problem" };
    readonly List<Button> _cards = new();
    int _built = -1;

    public HomePage()
    {
        var c = AppState.Cfg;
        _bar.ActionButton = new Button { Content = "Start engine" };
        ((Button)_bar.ActionButton).Click += (_, _) => EngineClient.TryStartEngine();

        Content = Ui.Page("Home", "Where you are, and the settings you reach for most.", b =>
        {
            b.Children.Add(_bar);
            b.Children.Add(_err);
            _big.Style = Ui.Themed("AccentText"); _big.FontSize = 64; _big.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold; _big.VerticalAlignment = VerticalAlignment.Center;
            _name.FontSize = 20; _name.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold; _name.TextWrapping = TextWrapping.Wrap;
            _of.Style = _stats.Style = Ui.Themed("SecondaryText"); _stats.FontSize = 12; _stats.TextWrapping = TextWrapping.Wrap;
            var words = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 2, Children = { _name, _of, _stats } };
            var now = new Grid { ColumnSpacing = 24, ColumnDefinitions = { new ColumnDefinition { Width = GridLength.Auto }, new ColumnDefinition() }, Children = { _big, words } };
            Grid.SetColumn(words, 1);
            b.Children.Add(new Border { Style = Ui.Themed("Panel"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(8), Padding = new Thickness(24, 12, 24, 14), Child = now });

            b.Children.Add(Ui.Section("Desktops"));
            b.Children.Add(_strip);
            b.Children.Add(Ui.Section("How workspaces work"));
            b.Children.Add(new StylePicker());
            b.Children.Add(Ui.Section("Quick settings"));
            b.Children.Add(new Columns(
                CarouselPage.AltTab(),
                Ui.Card("\uE7E8", "Engine", "Hotkeys, animations and sounds. Turn off to hand Win+number back to Windows.", Ui.Toggle(c.EngineEnabled, v => { c.EngineEnabled = v; AppState.Save(); })),
                Ui.Card("\uE7F8", "Animation", "How desktops switch.", Ui.Combo(["Hyprdows (drawn by the GPU)", "Windows native", "Off (instant)"], c.Animation.Mode switch { "native" => 1, "off" => 2, _ => 0 }, i => { c.Animation.Mode = i switch { 1 => "native", 2 => "off", _ => "hyprdows" }; AppState.Save(); }, 260)),
                Ui.Card("\uE767", "Sound pack", "Switch sounds.", Ui.Combo([.. SoundPage.All.Select(p => p.name)], Array.FindIndex(SoundPage.All, p => p.id == c.Sound.Pack), i => { c.Sound.Pack = SoundPage.All[i].id; AppState.Save(); }, 260)),
                Ui.Card("\uE7F8", "Preview the animation", "Switches to the next desktop with your current animation, then back.", Ui.Btn("Preview switch", () => AppState.Engine.Send(new { cmd = "preview" }), "\uE8AB", true)),
                Ui.Card("\uE767", "Test the sound", "Plays the selected pack once (tick, then landing). Nothing switches.", Ui.Btn("Play sound", () => AppState.Engine.Send(new { cmd = "play_sound", pack = c.Sound.Pack }), "\uE768"))));
        });
        Loaded += (_, _) => { AppState.Engine.Changed += Refresh; Refresh(); };
        Unloaded += (_, _) => AppState.Engine.Changed -= Refresh;
    }

    void Refresh()
    {
        var st = AppState.Status;
        _bar.IsOpen = !AppState.Engine.Connected;
        var problem = st == null ? "" : !string.IsNullOrEmpty(st.LastError) ? st.LastError : !string.IsNullOrEmpty(st.AudioError) ? "Sound: " + st.AudioError : !st.HookInstalled ? "The keyboard hook is not installed. Hyprdows is trying to restore it." : "";
        _err.Message = problem; _err.IsOpen = problem.Length > 0;
        if (st == null) { _big.Text = "\u2013"; _name.Text = "Engine offline"; _of.Text = ""; _stats.Text = ""; return; }
        _big.Text = (st.Idx + 1).ToString();
        var nm = st.Idx < st.Names.Length ? st.Names[st.Idx] : "";
        _name.Text = string.IsNullOrWhiteSpace(nm) ? $"Desktop {st.Idx + 1}" : nm;
        _of.Text = $"{st.Idx + 1} of {st.Count} desktops";
        _stats.Text = $"{(st.Paused ? "paused \u00b7 " : "")}{(st.EngineEnabled ? "" : "engine off \u00b7 ")}animator {(st.Animator ? "on" : "off")} \u00b7 audio {(st.Audio ? "on" : "off")} \u00b7 keys {(st.HookInstalled ? "ok" : "down")}" + (st.HookReinstalls > 0 ? $" ({st.HookReinstalls} recoveries)" : "") + (st.Fps > 0 ? $" \u00b7 last switch {st.Fps:0} fps" : "");
        if (_built != st.Count)
        {
            _built = st.Count; _strip.Children.Clear(); _cards.Clear();
            for (int i = 0; i < st.Count; i++)
            {
                int n = i + 1;
                var card = new Button { Width = 96, Height = 60, CornerRadius = new CornerRadius(8) };
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(card, $"Go to desktop {n}");
                card.Click += (_, _) => AppState.Engine.Send(new { cmd = "goto", n });
                _cards.Add(card); _strip.Children.Add(card);
            }
        }
        for (int i = 0; i < _cards.Count; i++)
        {
            bool cur = i == st.Idx; var card = _cards[i];
            card.Style = Ui.Themed(cur ? "AccentButtonStyle" : "DefaultButtonStyle");
            card.Content = new TextBlock { Text = (i + 1).ToString(), FontSize = 22, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold };
        }
    }
}
