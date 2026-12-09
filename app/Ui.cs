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

    /// Cards fade + rise into place one after another when the page appears.
    public static void Stagger(IList<UIElement> items)
    {
        int i = 0;
        foreach (var el in items.ToList())
        {
            el.Opacity = 0; el.Translation = new Vector3(0, 18, 0);
            el.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(420) };
            el.TranslationTransition = new Vector3Transition { Duration = TimeSpan.FromMilliseconds(520) };
            var e = el; int delay = 40 + i++ * 45;
            if (el is FrameworkElement fe)
                fe.Loaded += (_, _) =>
                {
                    var t = fe.DispatcherQueue.CreateTimer(); t.Interval = TimeSpan.FromMilliseconds(delay); t.IsRepeating = false;
                    t.Tick += (_, _) => { e.Opacity = 1; e.Translation = Vector3.Zero; }; t.Start();
                };
        }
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
