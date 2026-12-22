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
    readonly TextBlock _info = new() { Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"] };
    readonly System.Diagnostics.Stopwatch _sw = System.Diagnostics.Stopwatch.StartNew();
    BezierEditor _editor = null!;
    Slider _dist = null!;

    public AnimationPage()
    {
        var a = AppState.Cfg.Animation;
        Content = Ui.Page("Animation", "Animation", "Hyprland-style: moving 1 → 3 slides through 2 in one continuous motion, fastest at the middle, along the curve you draw.", b =>
        {
            b.Children.Add(Ui.Card("", "Mode", "Hyprdows draws its own GPU slide. Windows native uses the built-in animation (steps through each desktop).",
                Ui.Combo(["Hyprdows (GPU slide-through)", "Windows native", "Off (instant)"], a.Mode switch { "native" => 1, "off" => 2, _ => 0 }, i => { a.Mode = i switch { 1 => "native", 2 => "off", _ => "hyprdows" }; AppState.Save(); }, 270)));
            b.Children.Add(Ui.Card("", "Direction", "Horizontal like Hyprland's default, or vertical.", Ui.Combo(["Slide horizontal", "Slide vertical"], a.Style == "slidevert" ? 1 : 0, i => { a.Style = i == 1 ? "slidevert" : "slide"; AppState.Save(); })));
            b.Children.Add(Ui.Card("", "Duration", "Base time for one desktop. Hyprland's feel is ~300 ms.", Ui.Slider(80, 1200, a.DurationMs, 10, v => $"{v:0} ms", v => { a.DurationMs = (int)v; AppState.Save(); UpdateInfo(); }, out _)));
            b.Children.Add(Ui.Card("", "Slide through intermediate desktops", "Show desktop 2 flying past when you jump 1 → 3. Off = one direct slide.", Ui.Toggle(a.PassThru(), v => { a.PassThrough = v; if (_dist != null) _dist.IsEnabled = v; AppState.Save(); UpdateInfo(); })));
            b.Children.Add(Ui.Card("", "Extra time per desktop passed", "Longer jumps take a little longer so the fly-by stays readable.", Ui.Slider(0, 1, a.DistanceScale, 0.05, v => $"+{v * 100:0}%", v => { a.DistanceScale = (float)v; AppState.Save(); UpdateInfo(); }, out _dist)));
            _dist.IsEnabled = a.PassThrough;

            b.Children.Add(Ui.Section("Curve"));
            _editor = new BezierEditor(); _editor.Set(a.Bezier);
            _editor.Changed += v => { a.Bezier = v; AppState.Save(); UpdateInfo(); };
            var presets = new StackPanel { Spacing = 8 };
            foreach (var (name, v) in new (string, float[])[] { ("Hyprland", [0.23f, 1f, 0.32f, 1f]), ("Snappy", [0.2f, 0.9f, 0.1f, 1f]), ("Smooth", [0.4f, 0f, 0.2f, 1f]), ("Overshoot", [0.05f, 0.9f, 0.1f, 1.1f]), ("Linear", [0f, 0f, 1f, 1f]) })
            {
                var vv = v; presets.Children.Add(Ui.Btn(name, () => { a.Bezier = (float[])vv.Clone(); _editor.Set(vv); AppState.Save(); UpdateInfo(); }));
                ((Button)presets.Children[^1]).MinWidth = 130;
            }
            var screen = new Border { Width = TileW, Height = TileH, CornerRadius = new CornerRadius(10), BorderThickness = new Thickness(1), BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"], Child = _strip, Background = new SolidColorBrush(Colors.Black) };
            screen.Clip = new RectangleGeometry { Rect = new Windows.Foundation.Rect(0, 0, TileW, TileH) };
            var colors = new[] { (0xFF3B5BDB, 0xFF5C7CFA), (0xFF8E3CD6, 0xFFB26CF0), (0xFF0CA678, 0xFF38D9A9), (0xFFE8590C, 0xFFFF922B) };
            for (int i = 0; i < 4; i++)
            {
                var (c1, c2) = colors[i];
                var tile = new Grid { Width = TileW, Height = TileH, Background = new LinearGradientBrush { StartPoint = new Windows.Foundation.Point(0, 0), EndPoint = new Windows.Foundation.Point(1, 1), GradientStops = { new GradientStop { Color = Col(c1), Offset = 0 }, new GradientStop { Color = Col(c2), Offset = 1 } } },
                    Children = { new TextBlock { Text = (i + 1).ToString(), FontSize = 54, FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, Foreground = new SolidColorBrush(Colors.White), HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center } } };
                _strip.Children.Add(tile);
            }
            var right = new StackPanel { Spacing = 10, Children = { new TextBlock { Text = "Live preview: 1 → 3 → 1", Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"] }, screen, _info, new TextBlock { Text = "Presets", Margin = new Thickness(0, 8, 0, 0), Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"] }, presets,
                Ui.Btn("Preview on screen", () => AppState.Engine.Send(new { cmd = "preview" }), "", true) } };
            var grid = new Grid { ColumnSpacing = 32, ColumnDefinitions = { new ColumnDefinition { Width = GridLength.Auto }, new ColumnDefinition() }, Children = { _editor, right } };
            Grid.SetColumn(right, 1);
            b.Children.Add(grid);
        });
        UpdateInfo();
        Loaded += (_, _) => CompositionTarget.Rendering += Tick;
        Unloaded += (_, _) => CompositionTarget.Rendering -= Tick;
    }

    static Windows.UI.Color Col(long argb) => Windows.UI.Color.FromArgb((byte)(argb >> 24), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);

    void UpdateInfo()
    {
        var a = AppState.Cfg.Animation;
        double ms = TotalMs(2); _info.Text = $"1 → 3 takes {ms:0} ms · curve {a.Bezier[0]:0.##}, {a.Bezier[1]:0.##}, {a.Bezier[2]:0.##}, {a.Bezier[3]:0.##}";
    }

    double TotalMs(int k) { var a = AppState.Cfg.Animation; if (!a.PassThrough) k = 1; return a.DurationMs * (1 + a.DistanceScale * (k - 1)); }

    void Tick(object? s, object e)
    {
        var a = AppState.Cfg.Animation;
        // timeline: hold, 1->3, hold, 3->1
        double t = _sw.Elapsed.TotalMilliseconds; double move = TotalMs(2), hold = 650, cycle = 2 * (move + hold);
        double c = t % cycle; double pos; // desktop position 0..2
        if (c < hold) pos = 0;
        else if (c < hold + move) pos = Easing.Ease(a.Bezier, (float)((c - hold) / move)) * 2;
        else if (c < 2 * hold + move) pos = 2;
        else pos = 2 - Easing.Ease(a.Bezier, (float)((c - 2 * hold - move) / move)) * 2;
        // direct slide (pass-through off) only shows the two end tiles
        for (int i = 0; i < _strip.Children.Count; i++)
        {
            var tile = (FrameworkElement)_strip.Children[i];
            bool show = a.PassThrough || i == 0 || i == 2 ? true : false;
            tile.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
            double p = a.PassThrough ? pos : pos; // positions measured in desktops either way
            double x = a.Style == "slidevert" ? 0 : (i - (a.PassThrough ? p : p)) * TileW;
            double y = a.Style == "slidevert" ? (i - p) * TileH : 0;
            if (!a.PassThrough) { double q = p / 2; x = a.Style == "slidevert" ? 0 : ((i == 0 ? 0 : 1) - q) * TileW; y = a.Style == "slidevert" ? ((i == 0 ? 0 : 1) - q) * TileH : 0; }
            Canvas.SetLeft(tile, x); Canvas.SetTop(tile, y);
        }
    }
}

static class AnimExt { public static bool PassThru(this AnimCfg a) => a.PassThrough; }
