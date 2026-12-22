using System.Numerics;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
namespace Hyprdows;

public sealed class OverviewPage : Page
{
    readonly TextBlock _big = new(), _name = new(), _of = new(), _stats = new();
    readonly StackPanel _strip = new() { Orientation = Orientation.Horizontal, Spacing = 12 };
    readonly InfoBar _bar = new() { IsClosable = false, Severity = InfoBarSeverity.Warning, Title = "Engine isn't running", Message = "Hotkeys and animations are off until it starts." };
    readonly InfoBar _err = new() { IsClosable = false, Severity = InfoBarSeverity.Error, Title = "Hyprdows hit a problem" };
    readonly List<Border> _cards = new();
    int _built = -1;

    public OverviewPage()
    {
        var c = AppState.Cfg;
        _bar.ActionButton = new Button { Content = "Start engine" };
        ((Button)_bar.ActionButton).Click += (_, _) => EngineClient.TryStartEngine();

        Content = Ui.Page("Overview", "Overview", "Your desktops at a glance. Click one to jump there.", b =>
        {
            b.Children.Add(_bar);
            b.Children.Add(_err);
            _big.FontSize = 112; _big.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold; _big.Foreground = new SolidColorBrush(Colors.White);
            _name.FontSize = 24; _name.FontWeight = Microsoft.UI.Text.FontWeights.SemiBold; _name.Foreground = new SolidColorBrush(Colors.White);
            _of.Foreground = new SolidColorBrush(Color(0xCC, 0xFF, 0xFF, 0xFF)); _stats.Foreground = _of.Foreground;
            _stats.FontSize = 12;
            var hero = new Border
            {
                CornerRadius = new CornerRadius(14), Padding = new Thickness(32, 18, 32, 20), MinHeight = 190,
                Background = new LinearGradientBrush { StartPoint = new Windows.Foundation.Point(0, 0), EndPoint = new Windows.Foundation.Point(1, 1),
                    GradientStops = { new GradientStop { Color = Color(0xFF, 0x3B, 0x5B, 0xDB), Offset = 0 }, new GradientStop { Color = Color(0xFF, 0x8E, 0x3C, 0xD6), Offset = 1 } } },
                Child = new Grid
                {
                    ColumnDefinitions = { new ColumnDefinition { Width = GridLength.Auto }, new ColumnDefinition() },
                    ColumnSpacing = 32,
                    Children =
                    {
                        _big,
                        new StackPanel { VerticalAlignment = VerticalAlignment.Center, Spacing = 4, Children = { _name, _of, _stats } }.With(s => Grid.SetColumn(s, 1)),
                    }
                }
            };
            b.Children.Add(hero);
            b.Children.Add(Ui.Section("Desktops"));
            b.Children.Add(new ScrollViewer { HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, VerticalScrollBarVisibility = ScrollBarVisibility.Disabled, Content = new Grid { Padding = new Thickness(10, 10, 10, 16), Children = { _strip } } });
            b.Children.Add(Ui.Section("Quick settings"));
            b.Children.Add(Ui.Card("", "Engine", "Hotkeys, animations and sounds. Turn off to hand Win+number back to Windows.", Ui.Toggle(c.EngineEnabled, v => { c.EngineEnabled = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("", "Animation", "How desktops switch.", Ui.Combo(["Hyprdows (GPU slide-through)", "Windows native", "Off (instant)"], c.Animation.Mode switch { "native" => 1, "off" => 2, _ => 0 }, i => { c.Animation.Mode = i switch { 1 => "native", 2 => "off", _ => "hyprdows" }; AppState.Save(); }, 260)));
            b.Children.Add(Ui.Card("", "Sound pack", "Switch sounds.", Ui.Combo(["Detent", "Glass", "Air", "Pebble", "Off"], Array.IndexOf(new[] { "detent", "glass", "air", "pebble", "off" }, c.Sound.Pack), i => { c.Sound.Pack = new[] { "detent", "glass", "air", "pebble", "off" }[i]; AppState.Save(); }, 260)));
            b.Children.Add(Ui.Card("", "Preview the animation", "Switches to the next desktop with your current animation, then back.", Ui.Btn("Preview switch", () => AppState.Engine.Send(new { cmd = "preview" }), "", true)));
            b.Children.Add(Ui.Card("", "Test the sound", "Plays the selected pack once (tick, then landing). Nothing switches.", Ui.Btn("Play sound", () => AppState.Engine.Send(new { cmd = "play_sound", pack = c.Sound.Pack }), "")));
        });
        Loaded += (_, _) => { AppState.Engine.Changed += Refresh; Refresh(); };
        Unloaded += (_, _) => AppState.Engine.Changed -= Refresh;
    }

    static Windows.UI.Color Color(byte a, byte r, byte g, byte b) => Windows.UI.Color.FromArgb(a, r, g, b);

    void Refresh()
    {
        var st = AppState.Status;
        _bar.IsOpen = !AppState.Engine.Connected;
        var problem = st == null ? "" : !string.IsNullOrEmpty(st.LastError) ? st.LastError : !string.IsNullOrEmpty(st.AudioError) ? "Sound: " + st.AudioError : !st.HookInstalled ? "The keyboard hook is not installed. Hyprdows is trying to restore it." : !st.EngineEnabled ? "" : "";
        _err.Message = problem; _err.IsOpen = problem.Length > 0;
        if (st == null) { _big.Text = "–"; _name.Text = "Engine offline"; _of.Text = ""; _stats.Text = ""; return; }
        _big.Text = (st.Idx + 1).ToString();
        var nm = st.Idx < st.Names.Length ? st.Names[st.Idx] : "";
        _name.Text = string.IsNullOrWhiteSpace(nm) ? $"Desktop {st.Idx + 1}" : nm;
        _of.Text = $"{st.Idx + 1} of {st.Count} desktops";
        _stats.Text = $"{(st.Paused ? "paused · " : "")}{(st.EngineEnabled ? "" : "engine off · ")}animator {(st.Animator ? "on" : "off")} · audio {(st.Audio ? "on" : "off")} · keys {(st.HookInstalled ? "ok" : "down")}" + (st.HookReinstalls > 0 ? $" ({st.HookReinstalls} recoveries)" : "") + (st.Fps > 0 ? $" · last switch {st.Fps:0} fps" : "");
        if (_built != st.Count)
        {
            _built = st.Count; _strip.Children.Clear(); _cards.Clear();
            for (int i = 0; i < st.Count; i++)
            {
                int n = i + 1;
                var num = new TextBlock { Text = n.ToString(), FontSize = 26, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Center };
                var card = new Border { Width = 116, Height = 78, CornerRadius = new CornerRadius(10), BorderThickness = new Thickness(1), Child = num, Tag = num };
                card.ScaleTransition = new Vector3Transition { Duration = TimeSpan.FromMilliseconds(260) };
                card.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(260) };
                card.SizeChanged += (_, e) => card.CenterPoint = new Vector3((float)e.NewSize.Width / 2, (float)e.NewSize.Height / 2, 0);
                card.Tapped += (_, _) => AppState.Engine.Send(new { cmd = "goto", n });
                card.PointerEntered += (_, _) => { if (card.Tag is TextBlock) card.Opacity = 1; };
                _cards.Add(card); _strip.Children.Add(card);
            }
        }
        for (int i = 0; i < _cards.Count; i++)
        {
            bool cur = i == st.Idx; var card = _cards[i];
            card.Scale = cur ? new Vector3(1.1f, 1.1f, 1f) : Vector3.One;
            card.Opacity = cur ? 1 : 0.75;
            card.Background = (Brush)Application.Current.Resources[cur ? "AccentFillColorDefaultBrush" : "CardBackgroundFillColorDefaultBrush"];
            card.BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"];
            ((TextBlock)card.Tag).Foreground = (Brush)Application.Current.Resources[cur ? "TextOnAccentFillColorPrimaryBrush" : "TextFillColorPrimaryBrush"];
        }
    }
}

static class Ext { public static T With<T>(this T t, Action<T> a) { a(t); return t; } }
