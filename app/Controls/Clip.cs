using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Foundation;
namespace Hyprdows;

/// A small screen that plays a transition: there, a pause, and back.
/// Slides are three pictures moved along the curve, overshoot included. The other styles are film strips drawn by the
/// engine's own shaders at a constant speed (tools/make_clips.py), played along the curve.
public sealed class Clip : UserControl
{
    const int Cols = 8, Frames = 64;
    const double Hold = 550;
    readonly double _w, _h;
    readonly Image _still = new() { Stretch = Stretch.Fill }, _film = new() { Stretch = Stretch.Fill };
    readonly TranslateTransform _filmAt = new();
    readonly Canvas _strip = new();
    readonly Stopwatch _sw = new();
    string _style = "", _loaded = "";
    double _ms; int _k; bool _loop, _running, _vertical, _past;
    Func<double, double> _pos = t => t;

    public Clip(double width)
    {
        _w = width; _h = width * 9 / 16;
        (_still.Width, _still.Height) = (_w, _h);
        (_film.Width, _film.Height) = (_w * Cols, _h * Frames / Cols);
        _film.RenderTransform = _filmAt;
        Content = new Border { CornerRadius = new CornerRadius(6), Width = _w, Height = _h, Child = new Canvas { Width = _w, Height = _h, Clip = new RectangleGeometry { Rect = new Rect(0, 0, _w, _h) }, Children = { _still, _film, _strip } } };
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw); // decoration: the text beside it says the same
        IsTabStop = false;
        Unloaded += (_, _) => Stop();
    }

    BitmapImage Picture(string name, double width) => new() { DecodePixelWidth = (int)(width * (XamlRoot?.RasterizationScale ?? 1.5)), UriSource = new Uri($"ms-appx:///Assets/clips/{name}.jpg") };

    /// One frame from the middle of a style, at rest.
    public void Still(string style) { Stop(); _style = style; _still.Source = Picture(style + ".still", _w); _still.Visibility = Visibility.Visible; _film.Source = null; _loaded = ""; _strip.Children.Clear(); }

    /// pos: time 0..1 -> desktops travelled 0..k
    public void Play(string style, Func<double, double> pos, int k, double ms, bool loop = false)
    {
        (_style, _pos, _k, _ms, _loop, _vertical) = (style, pos, k, ms, loop, style == "slidevert"); _past = Presets.Styles.FirstOrDefault(s => s.Id == style)?.Past ?? false;
        if (style is "slide" or "slidevert")
        {
            _film.Visibility = Visibility.Collapsed;
            if (_strip.Children.Count == 0)
                // a mirrored, darker copy beyond each end, as the engine draws an overshoot
                foreach (int i in new[] { -1, 0, 1, 2, 3 })
                    _strip.Children.Add(new Image { Source = Picture($"{Math.Clamp(i, 0, 2) + 1}", _w), Width = _w, Height = _h, Stretch = Stretch.Fill, Tag = i, Opacity = i is < 0 or > 2 ? 0.55 : 1 });
            foreach (Image i in _strip.Children)
            {
                bool ghost = (int)i.Tag is < 0 or > 2;
                i.RenderTransform = new ScaleTransform { CenterX = _w / 2, CenterY = _h / 2, ScaleX = ghost && !_vertical ? -1 : 1, ScaleY = ghost && _vertical ? -1 : 1 };
            }
            _strip.Visibility = Visibility.Visible; _still.Visibility = Visibility.Collapsed;
            Start();
            return;
        }
        _strip.Visibility = Visibility.Collapsed; _film.Visibility = Visibility.Visible;
        if (_loaded == style) { Start(); return; }
        _loaded = style; _film.Opacity = 0;
        var film = Picture(style, _w * Cols);
        film.ImageOpened += (_, _) => { if (_loaded != style || _style != style) return; _film.Opacity = 1; Start(); };
        _film.Source = film;
    }

    void Start()
    {
        _sw.Restart(); Draw(0);
        if (!_running) { _running = true; CompositionTarget.Rendering += Tick; }
    }

    public void Stop() { if (_running) { _running = false; CompositionTarget.Rendering -= Tick; } }

    public void Rest() { if (!_running) return; Stop(); Draw(0); }

    // nothing is redrawn while it rests
    void Tick(object? s, object e)
    {
        double t = _sw.Elapsed.TotalMilliseconds - Hold;
        if (t < 0) Draw(0);
        else if (t < _ms) Draw(t / _ms);
        else if (t < _ms + Hold) Draw(1);
        else if (t < 2 * _ms + Hold) Draw((t - _ms - Hold) / _ms, true);
        else { Draw(0); if (_loop) _sw.Restart(); else Stop(); }
    }

    void Draw(double t, bool back = false)
    {
        double pos = _pos(t); if (back) pos = _k - pos;
        if (_style is "slide" or "slidevert")
        {
            foreach (Image i in _strip.Children)
            {
                int n = (int)i.Tag;
                bool skipped = _k == 1 && n == 1; // a direct slide: desktop 3 sits right next to desktop 1
                i.Visibility = skipped ? Visibility.Collapsed : Visibility.Visible;
                double at = (_k == 1 && n > 1 ? n - 1 : n) - pos;
                Canvas.SetLeft(i, _vertical ? 0 : at * _w); Canvas.SetTop(i, _vertical ? at * _h : 0);
            }
            return;
        }
        // the curtain's bars have a rhythm of their own and only follow the clock
        double p = _style == "curtain" ? (back ? 1 - t : t) : pos / _k;
        // styles that can go past the end have frames for it on both sides (same numbers in engine/src/fx.rs)
        var (first, last) = _past ? (5, 51) : (0, Frames - 1);
        double at0 = p < 0 ? pos : p > 1 ? 1 + pos - _k : p; // beyond an end, distance counts in screens
        int f = Math.Clamp((int)Math.Round(first + at0 * (last - first)), 0, Frames - 1);
        _filmAt.X = -(f % Cols) * _w; _filmAt.Y = -(f / Cols) * _h;
    }
}
