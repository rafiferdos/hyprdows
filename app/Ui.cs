using System.Numerics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
namespace Hyprdows;

/// Small builders so pages stay readable and every page shares the same look and entrance animation.
public static class Ui
{
    /// One table drives the sidebar tiles and the page headers. Colors are dark enough for white text (4.5:1).
    public static readonly (string Tab, string Glyph, uint From, uint To)[] Tabs =
    {
        ("Overview", "\uE80F", 0x3B5BDB, 0x7048E8), ("Shortcuts", "\uE765", 0xC2410C, 0xBE185D), ("Animation", "\uE768", 0x0F766E, 0x15803D),
        ("Sound", "\uE767", 0xA21CAF, 0x6D28D9), ("Desktops", "\uE7F4", 0x0369A1, 0x4338CA), ("Behavior", "\uE9E9", 0x9D174D, 0xB91C1C),
        ("Rules", "\uE71D", 0x3F6212, 0x0F766E),
        ("General", "\uE713", 0x334155, 0x52525B), ("Setup", "\uE73E", 0xB45309, 0x9A3412),
    };
    static readonly bool HighContrast = new Windows.UI.ViewManagement.AccessibilitySettings().HighContrast;
    static Windows.UI.Color Rgb(uint c) => Windows.UI.Color.FromArgb(255, (byte)(c >> 16), (byte)(c >> 8), (byte)c);

    static Brush Gradient(string tab)
    {
        var t = Tabs.First(x => x.Tab == tab);
        if (HighContrast) return (Brush)Application.Current.Resources["AccentFillColorDefaultBrush"];
        return new LinearGradientBrush { StartPoint = new Windows.Foundation.Point(0, 0), EndPoint = new Windows.Foundation.Point(1, 1),
            GradientStops = { new GradientStop { Color = Rgb(t.From), Offset = 0 }, new GradientStop { Color = Rgb(t.To), Offset = 1 } } };
    }

    static Brush OnGradient(byte alpha = 255) => HighContrast ? (Brush)Application.Current.Resources["TextOnAccentFillColorPrimaryBrush"] : new SolidColorBrush(Windows.UI.Color.FromArgb(alpha, 255, 255, 255));

    public static Border Tile(string tab, double size)
    {
        var glyph = Tabs.First(x => x.Tab == tab).Glyph;
        return new Border { Width = size, Height = size, CornerRadius = new CornerRadius(size / 4), Background = Gradient(tab), Child = new FontIcon { Glyph = glyph, FontSize = size / 2, Foreground = OnGradient() } };
    }

    public static ScrollViewer Page(string tab, string title, string subtitle, Action<StackPanel> build)
    {
        var body = new StackPanel { Spacing = 8, MaxWidth = 1000, HorizontalAlignment = HorizontalAlignment.Left };
        var header = new Border
        {
            Background = Gradient(tab), CornerRadius = new CornerRadius(12), Padding = new Thickness(24, 18, 24, 20), Margin = new Thickness(0, 4, 0, 10), Width = double.NaN,
            Child = new StackPanel { Spacing = 4, Children = {
                new TextBlock { Text = title, Style = (Style)Application.Current.Resources["TitleTextBlockStyle"], Foreground = OnGradient() },
                new TextBlock { Text = subtitle, Style = (Style)Application.Current.Resources["BodyTextBlockStyle"], Foreground = OnGradient(235), TextWrapping = TextWrapping.Wrap } } }
        };
        if (title.Length > 0) body.Children.Add(header);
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

    /// A style from App.xaml: its colours follow the element's theme.
    public static Style Themed(string key) => (Style)Application.Current.Resources[key];

    public static TextBlock Section(string text) => new() { Text = text, Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"], Margin = new Thickness(2, 14, 0, 2) };

    public static SettingCard Card(string glyph, string title, string desc, UIElement? content = null)
    {
        // screen readers: the control itself has no label of its own
        var control = content is StackPanel { Children.Count: > 0 } p && p.Children[0] is Microsoft.UI.Xaml.Controls.Slider first ? first : content;
        if (control is ToggleSwitch or ComboBox or Microsoft.UI.Xaml.Controls.Slider or NumberBox) Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(control, title);
        return new() { Glyph = glyph, Title = title, Description = desc, Content = content };
    }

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
        var t = new TextBlock { Text = fmt(v), Width = 64, TextAlignment = Microsoft.UI.Xaml.TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Style = Themed("SecondaryText") };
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
