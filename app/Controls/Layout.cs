using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Windows.Foundation;
namespace Hyprdows;

/// Cards in one column, or up to three when there is room for comfortable ones. Cards in a row share its height.
public sealed class Columns : Panel
{
    const double MinColumn = 480, Gap = 8;

    public Columns(params UIElement[] items) { foreach (var i in items) Children.Add(i); }

    static (int n, double width) Split(double total)
    {
        if (double.IsInfinity(total)) return (1, MinColumn);
        int n = Math.Clamp((int)((total + Gap) / (MinColumn + Gap)), 1, 3);
        return (n, (total - Gap * (n - 1)) / n);
    }

    protected override Size MeasureOverride(Size available)
    {
        var (n, w) = Split(available.Width);
        foreach (var c in Children) c.Measure(new Size(w, double.PositiveInfinity));
        double h = 0;
        for (int i = 0; i < Children.Count; i += n) h += Children.Skip(i).Take(n).Max(c => c.DesiredSize.Height) + Gap;
        return new Size(n * w + Gap * (n - 1), Math.Max(0, h - Gap));
    }

    protected override Size ArrangeOverride(Size final)
    {
        var (n, w) = Split(final.Width);
        double y = 0;
        for (int i = 0; i < Children.Count; i += n)
        {
            var row = Children.Skip(i).Take(n).ToList();
            double h = row.Max(c => c.DesiredSize.Height);
            for (int k = 0; k < row.Count; k++) row[k].Arrange(new Rect(k * (w + Gap), y, w, h));
            y += h + Gap;
        }
        return final;
    }
}

/// Lays items out left to right and starts a new line when the next one would not fit.
public sealed class Wrap : Panel
{
    public double Gap { get; set; } = 8;

    public Wrap(params UIElement[] items) { foreach (var i in items) Children.Add(i); }

    protected override Size MeasureOverride(Size available)
    {
        foreach (var c in Children) c.Measure(new Size(available.Width, double.PositiveInfinity));
        return Flow(available.Width, false);
    }

    protected override Size ArrangeOverride(Size final) { Flow(final.Width, true); return final; }

    Size Flow(double width, bool arrange)
    {
        double x = 0, y = 0, line = 0, widest = 0;
        foreach (var c in Children)
        {
            var s = c.DesiredSize;
            if (x > 0 && x + s.Width > width + 0.5) { y += line + Gap; x = 0; line = 0; }
            if (arrange) c.Arrange(new Rect(x, y, s.Width, s.Height));
            widest = Math.Max(widest, x + s.Width);
            x += s.Width + Gap; line = Math.Max(line, s.Height);
        }
        return new Size(widest, y + line);
    }
}
