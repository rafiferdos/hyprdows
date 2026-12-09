using System.Numerics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
namespace Hyprdows;

/// Small builders so pages stay readable and every page shares the same look and entrance animation.
public static class Ui
{
    public static ScrollViewer Page(string title, string subtitle, Action<StackPanel> build)
    {
        var body = new StackPanel { Spacing = 8, MaxWidth = 1000, HorizontalAlignment = HorizontalAlignment.Left };
        body.Children.Add(new TextBlock { Text = title, Style = (Style)Application.Current.Resources["TitleTextBlockStyle"], Margin = new Thickness(0, 4, 0, 0) });
        body.Children.Add(new TextBlock { Text = subtitle, Style = (Style)Application.Current.Resources["BodyTextBlockStyle"], Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"], Margin = new Thickness(0, 0, 0, 10), TextWrapping = TextWrapping.Wrap });
        build(body);
        Stagger(body.Children);
        return new ScrollViewer { Content = new Grid { Padding = new Thickness(40, 8, 40, 40), Children = { body } } };
    }

    // A DispatcherQueueTimer is not kept alive by the dispatcher: if nothing references it the GC collects it before it ticks.
    // (v2.0.0/2.0.1 created one unreferenced timer per row, so rows with longer delays never became visible.)
    static readonly List<object> Alive = new();

    /// Cards fade + rise into place one after another when the page appears. One timer reveals the rows in order.
    public static void Stagger(IList<UIElement> items)
    {
        var list = items.ToList();
        foreach (var el in list)
        {
            el.Opacity = 0; el.Translation = new Vector3(0, 18, 0);
            el.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(420) };
            el.TranslationTransition = new Vector3Transition { Duration = TimeSpan.FromMilliseconds(520) };
        }
        if (list.Count == 0) return;
        var dq = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread();
        var timer = dq.CreateTimer(); Alive.Add(timer);
        int next = 0;
        timer.Interval = TimeSpan.FromMilliseconds(40); timer.IsRepeating = true;
        timer.Tick += (t, _) =>
        {
            // reveal up to two rows per tick so long lists (shortcuts) don't take seconds; always finish
            for (int k = 0; k < 2 && next < list.Count; k++, next++) { list[next].Opacity = 1; list[next].Translation = Vector3.Zero; }
            if (next >= list.Count) { t.Stop(); Alive.Remove(t); }
        };
        timer.Start();
    }

    public static TextBlock Section(string text) => new() { Text = text, Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"], Margin = new Thickness(2, 14, 0, 2) };

    public static SettingCard Card(string glyph, string title, string desc, UIElement? content = null) => new() { Glyph = glyph, Title = title, Description = desc, Content = content };

    public static ToggleSwitch Toggle(bool v, Action<bool> on)
    {
        var t = new ToggleSwitch { IsOn = v, OnContent = "", OffContent = "", MinWidth = 0 };
        t.Toggled += (_, _) => on(t.IsOn); return t;
    }

    public static ComboBox Combo(string[] items, int sel, Action<int> on, double width = 230)
    {
        var c = new ComboBox { Width = width };
        foreach (var i in items) c.Items.Add(i);
        c.SelectedIndex = Math.Clamp(sel, 0, items.Length - 1);
        c.SelectionChanged += (_, _) => { if (c.SelectedIndex >= 0) on(c.SelectedIndex); };
        return c;
    }

    public static StackPanel Slider(double min, double max, double v, double step, Func<double, string> fmt, Action<double> on, out Slider slider)
    {
        var s = new Slider { Minimum = min, Maximum = max, Value = v, StepFrequency = step, Width = 230, VerticalAlignment = VerticalAlignment.Center };
        var t = new TextBlock { Text = fmt(v), Width = 64, TextAlignment = Microsoft.UI.Xaml.TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Foreground = (Brush)Application.Current.Resources["TextFillColorSecondaryBrush"] };
        s.ValueChanged += (_, e) => { t.Text = fmt(e.NewValue); on(e.NewValue); };
        slider = s;
        return new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { s, t } };
    }

    public static Button Btn(string text, Action on, string? glyph = null, bool accent = false)
    {
        var b = new Button { Content = glyph == null ? text : new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = glyph, FontSize = 14 }, new TextBlock { Text = text } } } };
        if (accent) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
        b.Click += (_, _) => on(); return b;
    }
}
