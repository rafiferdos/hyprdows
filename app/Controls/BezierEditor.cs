using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
namespace Hyprdows;

/// Draggable cubic-bezier easing editor (CSS cubic-bezier style). y may overshoot 0..1.
/// A preset that is not a bezier (spring, bounce) is shown as its plain shape, without handles.
public sealed class BezierEditor : UserControl
{
    const double W = 300, H = 420, Pad = 55, Top = 156, Size = 190, YMin = -0.3, YMax = 1.75;
    readonly Canvas _cv = new() { Width = W, Height = H };
    readonly Microsoft.UI.Xaml.Shapes.Path _curve = new() { StrokeThickness = 3.5, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
    readonly Line _l1 = new() { StrokeThickness = 1.5, StrokeDashArray = [3, 3] }, _l2 = new() { StrokeThickness = 1.5, StrokeDashArray = [3, 3] };
    readonly Ellipse _h1 = new() { Width = 20, Height = 20, StrokeThickness = 3 }, _h2 = new() { Width = 20, Height = 20, StrokeThickness = 3 };
    int _drag = -1;
    public float[] Value { get; private set; } = [0.23f, 1f, 0.32f, 1f];
    public event Action<float[]>? Changed;

    public BezierEditor()
    {
        _curve.Style = Ui.Themed("CurveLine"); _l1.Style = _l2.Style = Ui.Themed("HandleLine");
        foreach (var h in new[] { _h1, _h2 }) { h.Style = Ui.Themed("Handle"); h.PointerPressed += OnDown; }
        // plot frame + unit guides
        _cv.Children.Add(new Rectangle { Width = Size, Height = Size, Style = Ui.Themed("GuideFrame"), StrokeThickness = 1 }.At(Pad, Top));
        _cv.Children.Add(new Line { X1 = Pad, Y1 = Top + Size, X2 = Pad + Size, Y2 = Top, Style = Ui.Themed("GuideLine"), StrokeThickness = 1, StrokeDashArray = [2, 4] });
        _cv.Children.Add(_l1); _cv.Children.Add(_l2); _cv.Children.Add(_curve); _cv.Children.Add(_h1); _cv.Children.Add(_h2);
        _cv.Background = new SolidColorBrush(Colors.Transparent);
        _cv.PointerMoved += OnMove; _cv.PointerReleased += (_, e) => { _drag = -1; _cv.ReleasePointerCaptures(); };
        Content = new Border { CornerRadius = new CornerRadius(10), Style = Ui.Themed("Panel"), BorderThickness = new Thickness(1), Child = _cv, Width = W, Height = H };
        Redraw();
    }

    static Point P(double x, double y) => new(Pad + x * Size, Top + (1 - y) * Size);

    public void Set(float[] v, float[]? points = null)
    {
        Value = (float[])v.Clone(); Redraw();
        foreach (UIElement e in new UIElement[] { _l1, _l2, _h1, _h2 }) e.Visibility = points == null ? Visibility.Visible : Visibility.Collapsed;
        if (points == null) return;
        var line = new PolyLineSegment(); for (int i = 1; i < points.Length; i++) line.Points.Add(P(i / (points.Length - 1.0), points[i]));
        _curve.Data = new PathGeometry { Figures = { new PathFigure { StartPoint = P(0, points[0]), Segments = { line } } } };
    }

    void Redraw()
    {
        var p0 = P(0, 0); var p1 = P(Value[0], Value[1]); var p2 = P(Value[2], Value[3]); var p3 = P(1, 1);
        _curve.Data = new PathGeometry { Figures = { new PathFigure { StartPoint = p0, Segments = { new BezierSegment { Point1 = p1, Point2 = p2, Point3 = p3 } } } } };
        _l1.X1 = p0.X; _l1.Y1 = p0.Y; _l1.X2 = p1.X; _l1.Y2 = p1.Y; _l2.X1 = p3.X; _l2.Y1 = p3.Y; _l2.X2 = p2.X; _l2.Y2 = p2.Y;
        Canvas.SetLeft(_h1, p1.X - 10); Canvas.SetTop(_h1, p1.Y - 10); Canvas.SetLeft(_h2, p2.X - 10); Canvas.SetTop(_h2, p2.Y - 10);
    }

    void OnDown(object s, PointerRoutedEventArgs e) { _drag = s == _h1 ? 0 : 1; _cv.CapturePointer(e.Pointer); e.Handled = true; }

    void OnMove(object s, PointerRoutedEventArgs e)
    {
        if (_drag < 0) return;
        var pt = e.GetCurrentPoint(_cv).Position;
        float x = (float)Math.Clamp((pt.X - Pad) / Size, 0, 1);
        float y = (float)Math.Clamp(1 - (pt.Y - Top) / Size, YMin, YMax);
        Value[_drag * 2] = (float)Math.Round(x, 2); Value[_drag * 2 + 1] = (float)Math.Round(y, 2);
        Redraw(); Changed?.Invoke((float[])Value.Clone());
    }
}

static class ShapeExt { public static T At<T>(this T e, double l, double t) where T : UIElement { Canvas.SetLeft(e, l); Canvas.SetTop(e, t); return e; } }
