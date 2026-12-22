using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

/// Settings of the overview: every workspace and window at a glance.
public sealed class OverviewPage : Page
{
    static OverviewCfg O => AppState.Cfg.Overview;
    static readonly (string Id, string Name, string Desc)[] Layouts =
    [
        ("orbit", "Orbit", "The current workspace large in the middle, the others around it."),
        ("grid", "Grid", "All workspaces in the same size, side by side."),
    ];
    // each comes with the curve and speed it looks best with
    static readonly (string Id, string Name, string Desc, string Curve, int Ms)[] Openings =
    [
        ("zoom", "Zoom", "The camera moves back until every workspace is in view.", "hyprland", 420),
        ("cascade", "Cascade", "Your screen shrinks into its tile, the others arrive one after another.", "hyprland", 560),
        ("float", "Float", "The overview rises softly over your screen.", "hyprland", 340),
        ("fade", "Fade", "A quiet dissolve. The calmest one.", "smooth", 240),
    ];
    Slider _ms = null!; ComboBox _curve = null!; bool _setting;

    public OverviewPage()
    {
        Content = Ui.Page("Overview", "Win+Tab shows every workspace. Press it again, or scroll, and you fly into one: its windows form a carousel you can spin.", b =>
        {
            var off = new InfoBar { IsClosable = false, IsOpen = !WorkspaceStyles.Hyprland, Severity = InfoBarSeverity.Informational, Title = "Win+Tab still opens Windows' Task View", Message = "The overview belongs to Hyprland style.", ActionButton = new Button { Content = "Turn on Hyprland style" } };
            ((Button)off.ActionButton).Click += (_, _) => { WorkspaceStyles.Set("hyprland"); off.IsOpen = false; };
            b.Children.Add(off);
            b.Children.Add(new Wrap(Ui.Btn("Open the overview", () => { AppState.FlushNow(); AppState.Engine.Send(new { cmd = "overview" }); }, "\uE7C4", true)));

            b.Children.Add(Ui.Section("Layout"));
            var layouts = Ui.Tiles(Layouts.Select(l => { var clip = new Clip(300) { Width = 300 }; clip.Loaded += (_, _) => clip.Still("ov-" + l.Id); return Ui.Tile(clip, l.Name, l.Desc, l.Id, () => { }, () => { }); }));
            layouts.SelectedIndex = Math.Max(0, Array.FindIndex(Layouts, l => l.Id == O.Layout));
            layouts.SelectionChanged += (_, _) => { if (layouts.SelectedIndex >= 0) { O.Layout = Layouts[layouts.SelectedIndex].Id; AppState.Save(); } };
            b.Children.Add(layouts);

            b.Children.Add(Ui.Section("Opening and closing"));
            var openings = Ui.Tiles(Openings.Select(o =>
            {
                var clip = new Clip(216) { Width = 216 }; clip.Loaded += (_, _) => clip.Still("ov-" + o.Id); var c = Presets.Curve(o.Curve)!;
                return Ui.Tile(clip, o.Name, o.Desc, o.Id, () => clip.Play("ov-" + o.Id, Presets.Motion(c.At, 1), 1, o.Ms, true), () => clip.Still("ov-" + o.Id));
            }));
            openings.SelectedIndex = Math.Max(0, Array.FindIndex(Openings, o => o.Id == O.Animation));
            openings.SelectionChanged += (_, _) =>
            {
                if (openings.SelectedIndex < 0) return;
                var o = Openings[openings.SelectedIndex]; (O.Animation, O.Curve, O.DurationMs) = (o.Id, o.Curve, o.Ms); AppState.Save();
                _setting = true; _ms.Value = o.Ms; _curve.SelectedIndex = Array.FindIndex(Presets.Curves, c => c.Id == o.Curve); _setting = false;
            };
            b.Children.Add(openings);

            b.Children.Add(Ui.Section("Inside a workspace"));
            var ring = new Clip(400); var style = "car-" + Presets.Carousel(AppState.Cfg.Carousel.Style).Id; ring.Loaded += (_, _) => ring.Play(style, t => t, 1, 2400, true);
            b.Children.Add(new Wrap(new Viewbox { MaxWidth = 400, Child = ring }, new StackPanel { Width = 320, Spacing = 12, Children = { new TextBlock { TextWrapping = TextWrapping.Wrap, Style = Ui.Themed("SecondaryText"),
                Text = "All windows of the workspace, minimized ones too, are in it, the last used one in front. Win+Tab or the arrow keys bring the next one forward, or grab it with the mouse and give it a push. Scroll in to get closer and then into the window; scroll out to get back to the workspaces." },
                    new Wrap(Ui.Btn("Choose another carousel", () => App.Main!.Show(new CarouselPage()), "\uE7AD")) } }) { Gap = 24 });

            b.Children.Add(Ui.Section("Settings"));
            _curve = Ui.Combo([.. Presets.Curves.Select(c => c.Name)], Array.FindIndex(Presets.Curves, c => c.Id == O.Curve), i => { if (_setting) return; O.Curve = Presets.Curves[i].Id; AppState.Save(); });
            b.Children.Add(new Columns(
                Ui.Card("\uE916", "Duration", "How long it takes to open.", Ui.Slider(80, 1200, O.DurationMs, 10, v => $"{v:0} ms", v => { if (_setting) return; O.DurationMs = (int)v; AppState.Save(); }, out _ms)),
                Ui.Card("\uE9D2", "Curve", "How the speed changes on the way. The Animation page shows them all.", _curve),
                Ui.Card("\uE714", "Live windows", "Videos and other windows keep moving in the overview. Off: one picture of each, which is easier on a weak PC.", Ui.Toggle(O.Live, v => { O.Live = v; AppState.Save(); }))));

            b.Children.Add(Ui.Section("Keys while it is open"));
            b.Children.Add(new Columns(
                Key("Win+Tab", "Go into the workspace", "Once more: the next window."),
                Ui.Card("\uE962", "Zoom with the mouse wheel", "From the workspaces into the one under the pointer, closer, into the window in front, and back out."),
                Key("Left+Right", "Previous or next", "A workspace in the overview, a window in the carousel."),
                Key("Up+Down", "Another workspace", "In the carousel and in the grid."),
                Key("1", "Go to workspace 1", "Up to 9. Win+1 works as well."),
                Key("Enter", "Go there", "To the selected workspace, or the window that is marked or in front."),
                Key("Tab", "Next window", "Marks it on the selected workspace, or turns the carousel."),
                Key("A", "Just type", "Finds a window by its title or program and marks it."),
                Key("Esc", "One step back", "Out of the carousel, then out of the overview. First it clears what you typed.")));
        });
    }

    static SettingCard Key(string keys, string title, string desc) => Ui.Card("\uE765", title, desc, Ui.Keys(keys));
}
