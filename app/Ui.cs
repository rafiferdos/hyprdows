using System.Numerics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
namespace Hyprdows;

/// Small builders so pages stay readable and every page shares the same look and entrance animation.
public static class Ui
{
    /// The sidebar, in order. Each tab has its own icon colour: a deeper one on light backgrounds, a brighter one on dark.
    public static readonly (string Tab, string Glyph, uint Light, uint Dark)[] Tabs =
    {
        ("Home", "\uE80F", 0x3B5BDB, 0x91A7FF), ("Overview", "\uE7C4", 0x6D28D9, 0xB197FC), ("Carousel", "\uE7AD", 0xB45309, 0xFFD43B), ("Shortcuts", "\uE765", 0xC2410C, 0xFFA94D), ("Animation", "\uE768", 0x0F766E, 0x38D9A9),
        ("Sound", "\uE767", 0xA21CAF, 0xE599F7), ("Desktops", "\uE7F4", 0x0369A1, 0x74C0FC), ("Behavior", "\uE9E9", 0xBE123C, 0xFF8787),
        ("Rules", "\uE71D", 0x3F6212, 0xA9E34B), ("Author", "\uEB51", 0xDB2777, 0xFF8AC4), ("General", "\uE713", 0x475569, 0xCED4DA),
    };
    static readonly bool HighContrast = new Windows.UI.ViewManagement.AccessibilitySettings().HighContrast;
    static Windows.UI.Color Rgb(uint c) => Windows.UI.Color.FromArgb(255, (byte)(c >> 16), (byte)(c >> 8), (byte)c);

    /// The coloured glyph for a tab. High Contrast keeps the system's own colour.
    public static FontIcon TabIcon(string tab)
    {
        var t = Tabs.First(x => x.Tab == tab);
        var icon = new FontIcon { Glyph = t.Glyph };
        if (HighContrast) return icon;
        void Paint() => icon.Foreground = new SolidColorBrush(Rgb(icon.ActualTheme == ElementTheme.Light ? t.Light : t.Dark));
        icon.Loaded += (_, _) => Paint();
        icon.ActualThemeChanged += (_, _) => Paint();
        return icon;
    }

    public static ScrollViewer Page(string title, string subtitle, Action<StackPanel> build)
    {
        // stretched up to a readable width: every page is equally wide, whatever is on it
        var body = new StackPanel { Spacing = 8, MaxWidth = 1800 };
        if (title.Length > 0)
            body.Children.Add(new StackPanel { Spacing = 2, Margin = new Thickness(0, 4, 0, 10), Children = {
                new TextBlock { Text = title, Style = (Style)Application.Current.Resources["TitleTextBlockStyle"] },
                new TextBlock { Text = subtitle, Style = Themed("SecondaryText"), TextWrapping = TextWrapping.Wrap } } });
        build(body);
        Stagger(body.Children);
        var host = new Grid { Children = { body } };
        var page = new ScrollViewer { Content = host };
        page.SizeChanged += (_, e) => host.Padding = e.NewSize.Width < 640 ? new Thickness(16, 8, 16, 24) : new Thickness(32, 8, 32, 40);
        return page;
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

    /// A shortcut drawn as keys on a keyboard ("Win+Shift+1").
    public static StackPanel Keys(string keys)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 4, VerticalAlignment = VerticalAlignment.Center };
        AutomationProperties.SetName(row, keys.Length == 0 ? "Off" : keys);
        if (keys.Length == 0) { row.Children.Add(new TextBlock { Text = "Off", Style = Themed("SecondaryText") }); return row; }
        foreach (var k in keys.Split('+'))
        {
            var label = k switch { "Grave" => "`", "Left" => "\u2190", "Right" => "\u2192", "Up" => "\u2191", "Down" => "\u2193", "Minus" => "-", "Equals" => "=", "Comma" => ",", "Period" => ".", "Slash" => "/", "Semicolon" => ";", "Quote" => "'", "LBracket" => "[", "RBracket" => "]", "Backslash" => "\\", _ => k };
            row.Children.Add(new Border { Style = Themed("Keycap"), Child = new TextBlock { Text = label, FontSize = 12, HorizontalAlignment = HorizontalAlignment.Center } });
        }
        return row;
    }

    static readonly bool Motion = new Windows.UI.ViewManagement.UISettings().AnimationsEnabled;

    /// Pictures to choose from.
    public static GridView Tiles(IEnumerable<FrameworkElement> items)
    {
        var v = new GridView { SelectionMode = ListViewSelectionMode.Single, Margin = new Thickness(-4, 0, 0, 0), ItemContainerStyle = Themed("TopTile") };
        ScrollViewer.SetVerticalScrollMode(v, ScrollMode.Disabled); ScrollViewer.SetVerticalScrollBarVisibility(v, ScrollBarVisibility.Hidden);
        foreach (var i in items) v.Items.Add(i);
        return v;
    }

    public static StackPanel Tile(FrameworkElement picture, string name, string desc, object tag, Action enter, Action leave)
    {
        var p = new StackPanel { Width = picture.Width, Spacing = 2, Padding = new Thickness(0, 0, 0, 6), Tag = tag, Background = new Microsoft.UI.Xaml.Media.SolidColorBrush(Microsoft.UI.Colors.Transparent), Children = {
            picture,
            new TextBlock { Text = name, Margin = new Thickness(6, 4, 6, 0), Style = (Style)Application.Current.Resources["BodyStrongTextBlockStyle"] },
            new TextBlock { Text = desc, Margin = new Thickness(6, 0, 6, 0), FontSize = 12, TextWrapping = TextWrapping.Wrap, Style = Themed("SecondaryText") } } };
        AutomationProperties.SetName(p, $"{name}. {desc}");
        if (Motion) { p.PointerEntered += (_, _) => enter(); p.PointerExited += (_, _) => leave(); }
        return p;
    }

    public static SettingCard Card(string glyph, string title, string desc, UIElement? content = null, MiniDesktops? art = null)
    {
        // screen readers: the control itself has no label of its own
        var control = content is StackPanel { Children.Count: > 0 } p && p.Children[0] is Microsoft.UI.Xaml.Controls.Slider first ? first : content;
        if (control is ToggleSwitch or ComboBox or Microsoft.UI.Xaml.Controls.Slider or NumberBox) AutomationProperties.SetName(control, title);
        var card = new SettingCard { Glyph = glyph, Title = title, Description = desc, Content = content, Art = art };
        if (art != null)
        {
            // the picture replays on hover and whenever the value changes (the control's own handler has saved it by then)
            card.PointerEntered += (_, _) => art.Play();
            if (content is ToggleSwitch t) t.Toggled += (_, _) => art.Play();
            if (content is ComboBox c) c.SelectionChanged += (_, _) => art.Play();
        }
        return card;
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
        var s = new Slider { Minimum = min, Maximum = max, Value = v, StepFrequency = step, Width = 220, VerticalAlignment = VerticalAlignment.Center };
        var t = new TextBlock { Text = fmt(v), Width = 64, TextAlignment = Microsoft.UI.Xaml.TextAlignment.Right, VerticalAlignment = VerticalAlignment.Center, Style = Themed("SecondaryText") };
        s.ValueChanged += (_, e) => { t.Text = fmt(e.NewValue); on(e.NewValue); };
        slider = s;
        return new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { s, t } };
    }

    public static Button Btn(string text, Action on, string? glyph = null, bool accent = false)
    {
        var b = new Button { Content = glyph == null ? text : new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { new FontIcon { Glyph = glyph, FontSize = 14 }, new TextBlock { Text = text } } } };
        AutomationProperties.SetName(b, text); // with an icon, a screen reader finds no text by itself
        if (accent) b.Style = (Style)Application.Current.Resources["AccentButtonStyle"];
        b.Click += (_, _) => on(); return b;
    }
}
