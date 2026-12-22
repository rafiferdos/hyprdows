using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
namespace Hyprdows;

public static class Easing
{
    /// Same cubic-bezier solver as the engine, so the preview matches the real animation.
    public static float Ease(float[] b, float t)
    {
        if (t <= 0) return 0; if (t >= 1) return 1;
        float x1 = b[0], y1 = b[1], x2 = b[2], y2 = b[3];
        float cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx, cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
        float X(float s) => ((ax * s + bx) * s + cx) * s;
        float dX(float s) => (3 * ax * s + 2 * bx) * s + cx;
        float s0 = t;
        for (int i = 0; i < 8; i++) { float e = X(s0) - t; if (Math.Abs(e) < 1e-5f) return ((ay * s0 + by) * s0 + cy) * s0; float d = dX(s0); if (Math.Abs(d) < 1e-6f) break; s0 -= e / d; }
        float lo = 0, hi = 1; s0 = t;
        for (int i = 0; i < 32; i++) { float e = X(s0); if (Math.Abs(e - t) < 1e-5f) break; if (e < t) lo = s0; else hi = s0; s0 = (lo + hi) / 2; }
        return ((ay * s0 + by) * s0 + cy) * s0;
    }
}

public sealed class AnimationPage : Page
{
    const double TileW = 220, TileH = 124;
    readonly Canvas _strip = new();
    readonly TextBlock _info = new() { Style = Ui.Themed("SecondaryText"), TextWrapping = TextWrapping.Wrap, TextAlignment = Microsoft.UI.Xaml.TextAlignment.Center };
    readonly System.Diagnostics.Stopwatch _sw = new();
    bool _playing;
    BezierEditor _editor = null!;
    Slider _dist = null!;

    public AnimationPage()
    {
        var a = AppState.Cfg.Animation;
        Content = Ui.Page("Animation", "Hyprland-style: moving 1 \u2192 3 slides through 2 in one continuous motion, fastest at the middle, along the curve you draw.", b =>
        {
            // the preview comes first: every setting below plays on it
            var screen = new Grid { Width = TileW, Height = TileH, Children = { _strip } };
            screen.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, TileW, TileH) };
            var colors = new[] { (0xFF3B5BDB, 0xFF5C7CFA), (0xFF8E3CD6, 0xFFB26CF0), (0xFF0CA678, 0xFF38D9A9) };
            for (int i = 0; i < colors.Length; i++)
            {
                var (c1, c2) = colors[i];
                _strip.Children.Add(new Grid { Width = TileW, Height = TileH, Background = new LinearGradientBrush { StartPoint = new Windows.Foundation.Point(0, 0), EndPoint = new Windows.Foundation.Point(1, 1), GradientStops = { new GradientStop { Color = Col(c1), Offset = 0 }, new GradientStop { Color = Col(c2), Offset = 1 } } },
                    Children = { new TextBlock { Text = (i + 1).ToString(), FontSize = 54, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, Foreground = new SolidColorBrush(Colors.White), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center } } });
            }
            var monitor = new Viewbox { MaxWidth = 400, Child = new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), Style = Ui.Themed("Panel"), Child = screen } };
            var stage = new Border { CornerRadius = new CornerRadius(8), BorderThickness = new Thickness(1), Style = Ui.Themed("Panel"), Padding = new Thickness(16), Child = new StackPanel { Spacing = 10, Children = { monitor, _info } } };
            stage.PointerEntered += (_, _) => Play();
            b.Children.Add(stage);
            b.Children.Add(new Wrap(Ui.Btn("Replay", Play, "\uE72C"), Ui.Btn("Preview on screen", () => AppState.Engine.Send(new { cmd = "preview" }), "\uE768", true)));

            b.Children.Add(Ui.Section("Settings"));
            b.Children.Add(new Columns(
                Ui.Card("\uE7F8", "Mode", "Hyprdows draws its own GPU slide. Windows native uses the built-in animation (steps through each desktop).",
                    Ui.Combo(["Hyprdows (GPU slide-through)", "Windows native", "Off (instant)"], a.Mode switch { "native" => 1, "off" => 2, _ => 0 }, i => { a.Mode = i switch { 1 => "native", 2 => "off", _ => "hyprdows" }; AppState.Save(); Changed(); }, 270)),
                Ui.Card("\uE72A", "Direction", "Horizontal like Hyprland's default, or vertical.", Ui.Combo(["Slide horizontal", "Slide vertical"], a.Style == "slidevert" ? 1 : 0, i => { a.Style = i == 1 ? "slidevert" : "slide"; AppState.Save(); Changed(); })),
                Ui.Card("\uE916", "Duration", "Base time for one desktop. Hyprland's feel is ~300 ms.", Ui.Slider(80, 1200, a.DurationMs, 10, v => $"{v:0} ms", v => { a.DurationMs = (int)v; AppState.Save(); Changed(); }, out _)),
                Ui.Card("\uE8B4", "Slide through intermediate desktops", "Show desktop 2 flying past when you jump 1 \u2192 3. Off = one direct slide.", Ui.Toggle(a.PassThrough, v => { a.PassThrough = v; if (_dist != null) _dist.IsEnabled = v; AppState.Save(); Changed(); })),
                Ui.Card("\uE9E9", "Extra time per desktop passed", "Longer jumps take a little longer so the fly-by stays readable.", Ui.Slider(0, 1, a.DistanceScale, 0.05, v => $"+{v * 100:0}%", v => { a.DistanceScale = (float)v; AppState.Save(); Changed(); }, out _dist))));
            _dist.IsEnabled = a.PassThrough;

            b.Children.Add(Ui.Section("Curve"));
            _editor = new BezierEditor(); _editor.Set(a.Bezier);
            _editor.Changed += v => { a.Bezier = v; AppState.Save(); Changed(); };
            var presets = new Wrap();
            foreach (var (name, v) in new (string, float[])[] { ("Hyprland", [0.23f, 1f, 0.32f, 1f]), ("Snappy", [0.2f, 0.9f, 0.1f, 1f]), ("Smooth", [0.4f, 0f, 0.2f, 1f]), ("Overshoot", [0.05f, 0.9f, 0.1f, 1.1f]), ("Linear", [0f, 0f, 1f, 1f]) })
            {
                var vv = v; var preset = Ui.Btn(name, () => { a.Bezier = (float[])vv.Clone(); _editor.Set(vv); AppState.Save(); Changed(); });
                preset.MinWidth = 100; presets.Children.Add(preset);
            }
            var side = new StackPanel { Width = 320, Spacing = 8, Children = {
                new TextBlock { Text = "Drag the two dots, or pick a preset. A steep start feels quick; a flat end lands softly.", TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText") },
                presets } };
            b.Children.Add(new Wrap(_editor, side) { Gap = 24 });
        });
        Loaded += (_, _) => Changed();
        Unloaded += (_, _) => Stop();
    }

    static Windows.UI.Color Col(long argb) => Windows.UI.Color.FromArgb((byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

    void Changed()
    {
        var a = AppState.Cfg.Animation;
        _info.Text = a.Mode switch
        {
            "native" => "Windows' own animation: one step per desktop. Direction, duration and curve don't apply.",
            "off" => "No animation: the desktop changes instantly.",
            _ => $"1 \u2192 3 takes {TotalMs():0} ms \u00b7 curve {a.Bezier[0]:0.##}, {a.Bezier[1]:0.##}, {a.Bezier[2]:0.##}, {a.Bezier[3]:0.##}",
        };
        Play();
    }

    static double TotalMs() { var a = AppState.Cfg.Animation; return a.DurationMs * (1 + a.DistanceScale * (a.PassThrough ? 1 : 0)); }

    // plays 1 -> 3 -> 1 once; nothing is redrawn while it rests
    void Play()
    {
        _sw.Restart();
        if (!_playing) { _playing = true; CompositionTarget.Rendering += Tick; }
    }

    void Stop()
    {
        if (_playing) { _playing = false; CompositionTarget.Rendering -= Tick; }
    }

    void Tick(object? s, object e)
    {
        const double hold = 500, step = 260; // step: roughly one Windows desktop switch
        var a = AppState.Cfg.Animation;
        double move = a.Mode switch { "native" => 2 * step, "off" => 0, _ => TotalMs() };
        // desktops travelled (0..2) after `t` ms of one leg
        double Travel(double t)
        {
            if (t >= move) return 2;
            if (a.Mode != "native") return Easing.Ease(a.Bezier, (float)(t / move)) * 2;
            double k = Math.Floor(t / step), f = 1 - Math.Pow(1 - (t / step - k), 3);
            return k + f;
        }
        double now = _sw.Elapsed.TotalMilliseconds, back = 2 * hold + move;
        double pos = now < hold ? 0 : now < back ? Travel(now - hold) : 2 - Travel(now - back);
        bool done = now >= back + move;
        Draw(done ? 0 : pos);
        if (done) Stop();
    }

    void Draw(double pos)
    {
        var a = AppState.Cfg.Animation;
        bool custom = a.Mode == "hyprdows", vertical = custom && a.Style == "slidevert", direct = custom && !a.PassThrough;
        for (int i = 0; i < _strip.Children.Count; i++)
        {
            var tile = (FrameworkElement)_strip.Children[i];
            tile.Visibility = direct && i == 1 ? Visibility.Collapsed : Visibility.Visible;
            // direct slide: desktop 3 sits right next to desktop 1
            double offset = direct ? (i == 0 ? 0 : 1) - pos / 2 : i - pos;
            Canvas.SetLeft(tile, vertical ? 0 : offset * TileW);
            Canvas.SetTop(tile, vertical ? offset * TileH : 0);
        }
    }
}
