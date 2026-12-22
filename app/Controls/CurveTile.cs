using System.Diagnostics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
namespace Hyprdows;

/// A curve over real time: every tile shows the same second, so a quick curve is steep and a long one is wide. With a dot that runs along it and a small desktop that moves by it, both in real time.
public sealed class CurveTile : UserControl
{
    const double W = 148, H = 104, Left = 8, Top = 16, Pw = 132, Ph = 52, Track = 88, Lo = 22, Hi = 110, Span = 900;
    readonly Ellipse _dot = new() { Width = 9, Height = 9, Style = Ui.Themed("Dot") };
    readonly Border _box = new() { Width = 18, Height = 12, Style = Ui.Themed("MiniWindowFocus") };
    readonly Stopwatch _sw = new();
    readonly CurvePreset _c;
    bool _running;

    public CurveTile(CurvePreset c)
    {
        _c = c;
        var line = new Polyline { StrokeThickness = 2, StrokeLineJoin = PenLineJoin.Round, Style = Ui.Themed("CurvePolyline") };
        for (int i = 0; i <= 150; i++) line.Points.Add(P(i / 150.0 * Span));
        var cv = new Canvas { Width = W, Height = H };
        foreach (double y in new[] { Top, Top + Ph }) cv.Children.Add(new Line { X1 = Left, X2 = Left + Pw, Y1 = y, Y2 = y, StrokeThickness = 1, StrokeDashArray = [2, 3], Style = Ui.Themed("GuideLine") });
        cv.Children.Add(line); cv.Children.Add(_dot);
        foreach (double x in new[] { Lo, Hi }) cv.Children.Add(new Border { Width = 20, Height = 14, Style = Ui.Themed("MiniTile") }.At(x - 1, Track - 1));
        cv.Children.Add(_box.At(0, Track));
        Content = cv;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw);
        IsTabStop = false;
        Unloaded += (_, _) => Stop();
        Draw(Span);
    }

    Point P(double ms) => new(Left + ms / Span * Pw, Top + (1 - _c.At((float)Math.Min(ms / _c.Ms, 1))) * Ph);

    void Draw(double ms) { ms = Math.Clamp(ms, 0, Span); var p = P(ms); Canvas.SetLeft(_dot, p.X - 4.5); Canvas.SetTop(_dot, p.Y - 4.5); Canvas.SetLeft(_box, Lo + _c.At((float)Math.Min(ms / _c.Ms, 1)) * (Hi - Lo)); }

    public void Play() { _sw.Restart(); if (!_running) { _running = true; CompositionTarget.Rendering += Tick; } }
    public void Stop() { if (_running) { _running = false; CompositionTarget.Rendering -= Tick; Draw(Span); } }

    void Tick(object? s, object e)
    {
        double t = _sw.Elapsed.TotalMilliseconds - 250;
        Draw(t);
        if (t > Span + 400) _sw.Restart(); // until the pointer leaves
    }
}
