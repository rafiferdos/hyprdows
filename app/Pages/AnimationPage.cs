using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class AnimationPage : Page
{
    static readonly bool Motion = new Windows.UI.ViewManagement.UISettings().AnimationsEnabled;
    readonly Clip _stage = new(400);
    readonly TextBlock _info = new() { Style = Ui.Themed("SecondaryText"), TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center };
    readonly List<GridView> _styles = [];
    GridView _curves = null!;
    readonly TextBlock _note = new() { TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText") };
    BezierEditor _editor = null!;
    ComboBox _mode = null!;
    Slider _duration = null!, _dist = null!;
    ToggleSwitch _pass = null!;
    bool _setting; // the page is moving its own controls

    static AnimCfg A => AppState.Cfg.Animation;

    public AnimationPage()
    {
        Content = Ui.Page("Animation", "Pick how one desktop turns into the next, then the curve it moves along. Everything you choose plays here first.", b =>
        {
            // the preview comes first: every setting below plays on it
            var stage = new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), Style = Ui.Themed("Panel"), Padding = new Thickness(16), Child = new StackPanel { Spacing = 10, Children = { new Viewbox { MaxWidth = 400, Child = _stage }, _info } } };
            b.Children.Add(stage);
            b.Children.Add(new Wrap(Ui.Btn("Replay", Play, "\uE72C"), OnScreen()));

            foreach (var group in Presets.Styles.GroupBy(s => s.Group))
            {
                b.Children.Add(Ui.Section($"{group.Key} transitions"));
                var view = Tiles(group.Select(StyleTile));
                view.SelectionChanged += (_, e) => { if (!_setting && e.AddedItems.Count > 0) Pick((StylePreset)((FrameworkElement)e.AddedItems[0]).Tag); };
                _styles.Add(view); b.Children.Add(view);
            }

            b.Children.Add(Ui.Section("Curve"));
            b.Children.Add(new Wrap(new TextBlock { Text = "How the speed changes on the way. Each preset brings its own duration, and every plot below covers the same 0.9 seconds. Point at one to see it move.", TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText") }));
            b.Children.Add(new Wrap(_note));
            _curves = Tiles(Presets.Curves.Select(CurveItem));
            _curves.SelectionChanged += (_, e) => { if (!_setting && e.AddedItems.Count > 0) Pick((CurvePreset)((FrameworkElement)e.AddedItems[0]).Tag); };
            b.Children.Add(_curves);
            _editor = new BezierEditor();
            _editor.Changed += v => { A.Bezier = v; A.Curve = "custom"; AppState.Save(); Changed(); };
            var own = Ui.Btn("Draw my own", () => { A.Bezier = _editor.Value; A.Curve = "custom"; AppState.Save(); Changed(); }, "\uE70F");
            b.Children.Add(new Wrap(_editor, new StackPanel { Width = 320, Spacing = 8, Children = {
                new TextBlock { Text = "Drag the two dots to draw your own curve. A steep start feels quick; a flat end lands softly; above the top line it goes too far and comes back.", TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText") },
                new Wrap(own, OnScreen()) } }) { Gap = 24 });

            b.Children.Add(Ui.Section("Settings"));
            _mode = Ui.Combo(["Hyprdows (drawn by the GPU)", "Windows native", "Off (instant)"], A.Mode switch { "native" => 1, "off" => 2, _ => 0 }, i => { if (_setting) return; A.Mode = i switch { 1 => "native", 2 => "off", _ => "hyprdows" }; AppState.Save(); Changed(); }, 270);
            _pass = Ui.Toggle(A.PassThrough, v => { A.PassThrough = v; AppState.Save(); if (!_setting) Changed(); });
            b.Children.Add(new Columns(
                Ui.Card("\uE7F8", "Mode", "Windows native uses the built-in animation, one step per desktop. On a PC without a working graphics driver, Hyprdows uses it by itself.", _mode),
                Ui.Card("\uE916", "Duration", "For one desktop.", Ui.Slider(80, 1500, A.DurationMs, 10, v => $"{v:0} ms", v => { if (_setting) return; A.DurationMs = (int)v; AppState.Save(); Changed(); }, out _duration)),
                Ui.Card("\uE8B4", "Pass through the desktops in between", "1 \u2192 3 flies past 2. For Slide, Slide up, Card deck and Cube; the others always go straight there.", _pass),
                Ui.Card("\uE9E9", "Extra time per desktop passed", "Longer jumps take a little longer so the fly-by stays readable.", Ui.Slider(0, 1, A.DistanceScale, 0.05, v => $"+{v * 100:0}%", v => { A.DistanceScale = (float)v; AppState.Save(); if (!_setting) Changed(); }, out _dist))));
        });
        Loaded += (_, _) => Changed();
    }

    // the engine reads the config from disk: write a change made a moment ago first. The small preview pauses, both would share the GPU.
    Button OnScreen() => Ui.Btn("Preview on screen", () => { _stage.Rest(); AppState.FlushNow(); AppState.Engine.Send(new { cmd = "preview" }); }, "\uE768", true);

    static GridView Tiles(IEnumerable<FrameworkElement> items)
    {
        var v = new GridView { SelectionMode = ListViewSelectionMode.Single, Margin = new Thickness(-4, 0, 0, 0), ItemContainerStyle = Ui.Themed("TopTile") };
        ScrollViewer.SetVerticalScrollMode(v, ScrollMode.Disabled); ScrollViewer.SetVerticalScrollBarVisibility(v, ScrollBarVisibility.Hidden);
        foreach (var i in items) v.Items.Add(i);
        return v;
    }

    static StackPanel Tile(FrameworkElement picture, string name, string desc, object tag, Action enter, Action leave)
    {
        var p = new StackPanel { Width = picture.Width, Spacing = 2, Padding = new Thickness(0, 0, 0, 6), Tag = tag, Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), Children = {
            picture,
            new TextBlock { Text = name, Margin = new Thickness(6, 4, 6, 0), Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"] },
            new TextBlock { Text = desc, Margin = new Thickness(6, 0, 6, 0), FontSize = 12, TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText") } } };
        AutomationProperties.SetName(p, $"{name}. {desc}");
        if (Motion) { p.PointerEntered += (_, _) => enter(); p.PointerExited += (_, _) => leave(); }
        return p;
    }

    static FrameworkElement StyleTile(StylePreset s)
    {
        var clip = new Clip(216) { Width = 216 }; clip.Loaded += (_, _) => clip.Still(s.Id);
        var c = Presets.Curve(s.Curve)!; int k = s.Pass ? 2 : 1;
        // as it comes: with the curve and duration it is made for
        return Tile(clip, s.Name, s.Desc, s, () => clip.Play(s.Id, Presets.Motion(c.At, k), k, s.Ms * (s.Pass ? 1.35 : 1), true), () => clip.Still(s.Id));
    }

    static FrameworkElement CurveItem(CurvePreset c)
    {
        var t = new CurveTile(c) { Width = 148 };
        return Tile(t, $"{c.Name} \u00b7 {c.Ms} ms", c.Desc, c, t.Play, t.Stop);
    }

    void Pick(StylePreset s)
    {
        (A.Style, A.Curve, A.DurationMs, A.Mode) = (s.Id, s.Curve, s.Ms, "hyprdows");
        A.Bezier = Presets.Curve(s.Curve)!.Bezier ?? A.Bezier;
        AppState.Save(); Changed();
    }

    void Pick(CurvePreset c)
    {
        var s = Presets.Style(A.Style);
        // the bigger effects need some time to be seen at all
        (A.Curve, A.DurationMs) = (c.Id, s.Id is "slide" or "slidevert" ? c.Ms : Math.Max(c.Ms, s.Ms * 6 / 10));
        A.Bezier = c.Bezier ?? A.Bezier;
        AppState.Save(); Changed();
    }

    /// Bring every control in line with the settings, and play them.
    void Changed()
    {
        _setting = true;
        var s = Presets.Style(A.Style); var c = Presets.Curve(A.Curve); bool on = A.Mode == "hyprdows";
        foreach (var v in _styles) v.SelectedItem = v.Items.Cast<FrameworkElement>().FirstOrDefault(i => ((StylePreset)i.Tag).Id == s.Id);
        _curves.SelectedItem = _curves.Items.Cast<FrameworkElement>().FirstOrDefault(i => ((CurvePreset)i.Tag).Id == A.Curve);
        _editor.Set(c?.Bezier ?? A.Bezier, c?.Points);
        _duration.Value = A.DurationMs; _duration.IsEnabled = on;
        _mode.SelectedIndex = A.Mode switch { "native" => 1, "off" => 2, _ => 0 };
        _pass.IsEnabled = on && s.Pass; _dist.IsEnabled = on && s.Pass && A.PassThrough;
        _setting = false;
        _info.Text = A.Mode switch
        {
            "native" => "Windows' own animation: one step per desktop. Transition, curve and duration don't apply.",
            "off" => "No animation: the desktop changes instantly.",
            _ => $"{s.Name} \u00b7 {c?.Name ?? $"your curve {A.Bezier[0]:0.##}, {A.Bezier[1]:0.##}, {A.Bezier[2]:0.##}, {A.Bezier[3]:0.##}"} \u00b7 {(s.Pass && A.PassThrough ? $"1 \u2192 3 takes {TotalMs(s):0} ms" : $"{TotalMs(s):0} ms")}",
        };
        _note.Visibility = on && !s.Past ? Visibility.Visible : Visibility.Collapsed;
        _note.Text = s.Id == "curtain" ? "Curtain: on screen every bar follows the curve. The picture above always shows the timing Curtain comes with."
            : $"{s.Name} stops exactly at its end, so Overshoot, Spring and Anticipate only change its timing. To see them swing, pick a transition that moves the desktops, such as Slide, Cube or Card deck.";
        Play();
    }

    static double TotalMs(StylePreset s) => A.DurationMs * (1 + (s.Pass && A.PassThrough ? A.DistanceScale : 0));

    void Play()
    {
        var s = Presets.Style(A.Style); int k = s.Pass && A.PassThrough ? 2 : 1;
        const double step = 260; // roughly one Windows desktop switch
        if (A.Mode == "native") _stage.Play("slide", t => { double n = Math.Min(Math.Floor(t * 2), 1), f = t * 2 - n; return t >= 1 ? 2 : n + 1 - Math.Pow(1 - f, 3); }, 2, 2 * step);
        else if (A.Mode == "off") _stage.Play("slide", t => t > 0 ? 2 : 0, 2, 1);
        else _stage.Play(s.Id, Presets.Motion(t => Presets.Ease(A, t), k), k, TotalMs(s));
    }
}
