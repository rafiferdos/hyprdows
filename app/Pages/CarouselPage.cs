using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

/// Alt+Tab, and the carousel that it and Win+Tab twice show.
public sealed class CarouselPage : Page
{
    static CarouselCfg C => AppState.Cfg.Carousel;
    readonly List<GridView> _views = []; bool _setting;

    /// The switch between Windows' Alt+Tab and ours. Also on the Home, Shortcuts and Setup pages.
    public static SettingCard AltTab() => Ui.Card("\uE7AD", "Alt+Tab opens the carousel", "Hold Alt and press Tab to go through your windows. A quick tap goes straight to the last one. Off: Windows' own Alt+Tab.", new Wrap(Ui.Keys("Alt+Tab"), Ui.Toggle(C.AltTab, v => { C.AltTab = v; AppState.Save(); })) { Gap = 16 });

    public CarouselPage()
    {
        Content = Ui.Page("Carousel", "Your windows, brought to the front one by one. For Alt+Tab, and for Win+Tab pressed twice.", b =>
        {
            b.Children.Add(AltTab());
            b.Children.Add(new Wrap(Ui.Btn("Show it on screen", Try, "\uE768", true), new TextBlock { Text = "Plays for a few seconds with your own windows. You end up where you were.", VerticalAlignment = VerticalAlignment.Center, Style = Ui.Themed("SecondaryText") }) { Gap = 12 });
            foreach (var group in Presets.Carousels.GroupBy(c => c.Group))
            {
                b.Children.Add(Ui.Section(group.Key));
                var view = Ui.Tiles(group.Select(Tile));
                view.SelectionChanged += (_, e) => { if (!_setting && e.AddedItems.Count > 0) Pick((string)((FrameworkElement)e.AddedItems[0]).Tag); };
                _views.Add(view); b.Children.Add(view);
            }
            Mark();
            b.Children.Add(Ui.Section("Settings"));
            b.Children.Add(new Columns(
                Ui.Card("\uE916", "Speed", "How quickly it opens and turns.", Ui.Slider(0.5, 2, C.Speed, 0.1, v => $"{v * 100:0}%", v => { C.Speed = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE81E", "Depth", "How far the windows reach into the distance.", Ui.Slider(0.3, 1.6, C.Depth, 0.1, v => $"{v * 100:0}%", v => { C.Depth = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE8B9", "Reflections", "A mirror image on the floor, for the carousels that have one.", Ui.Toggle(C.Reflections, v => { C.Reflections = v; AppState.Save(); })),
                Ui.Card("\uE767", "Its own sound", "Every carousel sounds different. Off: your sound pack. Silent if your sound pack is off.", Ui.Toggle(C.OwnSound, v => { C.OwnSound = v; AppState.Save(); })),
                Ui.Card("\uE7C4", "Windows of all workspaces", "In Alt+Tab, each with the number of its workspace. Off: only the workspace you are on.", Ui.Toggle(C.AllWorkspaces, v => { C.AllWorkspaces = v; AppState.Save(); }))));
            b.Children.Add(Ui.Section("While you hold Alt"));
            b.Children.Add(new Columns(
                Key("Tab", "Next window", "Hold it down to keep going."),
                Key("Shift+Tab", "Previous window", "The arrow keys work too."),
                Key("Esc", "Stay here", "Closes it without going anywhere."),
                Ui.Card("\uE962", "Mouse", "Click a window to open it, drag to spin, scroll to get closer.")));
            b.Children.Add(Ui.Card("\uE946", "When Windows' own Alt+Tab still appears", "In front of a fullscreen game or video, while an app running as administrator is in front, and when Hyprdows is paused."));
        });
    }

    static SettingCard Key(string keys, string title, string desc) => Ui.Card("\uE765", title, desc, Ui.Keys(keys));

    static FrameworkElement Tile(CarouselPreset c)
    {
        var clip = new Clip(216) { Width = 216 }; clip.Loaded += (_, _) => clip.Still("car-" + c.Id);
        return Ui.Tile(clip, c.Name, c.Desc, c.Id, () => clip.Play("car-" + c.Id, t => t, 1, 2400, true), () => clip.Still("car-" + c.Id));
    }

    void Pick(string id) { C.Style = id; AppState.Save(); Mark(); }
    /// One selection across the groups.
    void Mark()
    {
        _setting = true; var id = Presets.Carousel(C.Style).Id;
        foreach (var v in _views) v.SelectedItem = v.Items.Cast<FrameworkElement>().FirstOrDefault(i => (string)i.Tag == id);
        _setting = false;
    }
    // the engine reads the settings from disk: write a change made a moment ago first
    static void Try() { AppState.FlushNow(); AppState.Engine.Send(new { cmd = "carousel" }); }
}
