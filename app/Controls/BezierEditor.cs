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
public sealed class BezierEditor : UserControl
{
    const double W = 300, H = 372, Pad = 36, Top = 72, Size = 228, YMin = -0.25, YMax = 1.25;
    readonly Canvas _cv = new() { Width = W, Height = H };
    readonly Microsoft.UI.Xaml.Shapes.Path _curve = new() { StrokeThickness = 3.5, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round };
    readonly Line _l1 = new() { StrokeThickness = 1.5, StrokeDashArray = [3, 3] }, _l2 = new() { StrokeThickness = 1.5, StrokeDashArray = [3, 3] };
    readonly Ellipse _h1 = new() { Width = 20, Height = 20, StrokeThickness = 3 }, _h2 = new() { Width = 20, Height = 20, StrokeThickness = 3 };
    int _drag = -1;
    public float[] Value { get; private set; } = [0.23f, 1f, 0.32f, 1f];
    public event Action<float[]>? Changed;

    public BezierEditor()
    {
        var accent = (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"];
        var fg = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"];
        _curve.Stroke = accent; _l1.Stroke = fg; _l2.Stroke = fg;
        foreach (var h in new[] { _h1, _h2 }) { h.Stroke = accent; h.Fill = (Brush)Application.Current.Resources["SolidBackgroundFillColorBaseBrush"]; h.PointerPressed += OnDown; }
        // plot frame + unit guides
        _cv.Children.Add(new Rectangle { Width = Size, Height = Size, Stroke = (Brush)Application.Current.Resources["ControlStrokeColorDefaultBrush"], StrokeThickness = 1 }.At(Pad, Top));
        _cv.Children.Add(new Line { X1 = Pad, Y1 = Top + Size, X2 = Pad + Size, Y2 = Top, Stroke = (Brush)Application.Current.Resources["ControlStrokeColorDefaultBrush"], StrokeThickness = 1, StrokeDashArray = [2, 4] });
        _cv.Children.Add(_l1); _cv.Children.Add(_l2); _cv.Children.Add(_curve); _cv.Children.Add(_h1); _cv.Children.Add(_h2);
        _cv.Background = new SolidColorBrush(Colors.Transparent);
        _cv.PointerMoved += OnMove; _cv.PointerReleased += (_, e) => { _drag = -1; _cv.ReleasePointerCaptures(); };
        Content = new Border { CornerRadius = new CornerRadius(10), Background = (Brush)Application.Current.Resources["CardBackgroundFillColorDefaultBrush"], BorderBrush = (Brush)Application.Current.Resources["CardStrokeColorDefaultBrush"], BorderThickness = new Thickness(1), Child = _cv, Width = W, Height = H };
        Redraw();
    }

    static Point P(double x, double y) => new(Pad + x * Size, Top + (1 - y) * Size);

    public void Set(float[] v) { Value = (float[])v.Clone(); Redraw(); }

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
