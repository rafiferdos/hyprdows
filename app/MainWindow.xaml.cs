using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
namespace Hyprdows;

public sealed partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
        SystemBackdrop = new MicaBackdrop { Kind = Microsoft.UI.Composition.SystemBackdrops.MicaKind.BaseAlt };
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);
        AppWindow.Resize(new Windows.Graphics.SizeInt32(1180, 800));
        var da = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary);
        AppWindow.Move(new Windows.Graphics.PointInt32(da.WorkArea.X + (da.WorkArea.Width - 1180) / 2, da.WorkArea.Y + (da.WorkArea.Height - 800) / 2));
        Title = "Hyprdows";
        Closed += (_, _) => AppState.FlushNow();
        ApplyTheme();
        Host.ContentTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection { new Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition { FromVerticalOffset = 28 } };
        foreach (var (tab, _, _, _) in Ui.Tabs)
        {
            if (tab == "Setup") continue; // first run and General only
            var item = new NavigationViewItem { Tag = tab, Content = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { Ui.Tile(tab, 28), new TextBlock { Text = tab, VerticalAlignment = VerticalAlignment.Center } } } };
            Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(item, tab);
            (tab == "General" ? Nav.FooterMenuItems : Nav.MenuItems).Add(item);
        }
        if (AppState.Cfg.Onboarded) Nav.SelectedItem = Nav.MenuItems[0];
        else Show(new SetupPage());
    }

    public void ApplyTheme()
    {
        if (Content is FrameworkElement fe)
            fe.RequestedTheme = AppState.Cfg.Theme switch { "light" => ElementTheme.Light, "dark" => ElementTheme.Dark, _ => ElementTheme.Default };
    }

    Type? _cur;
    public void Show(Page p) { _cur = p.GetType(); Host.Content = p; }

    void OnNav(NavigationView sender, NavigationViewSelectionChangedEventArgs e)
    {
        if (e.SelectedItemContainer?.Tag is not string tag) return;
        Func<Page>? make = tag switch
        {
            "Overview" => () => new OverviewPage(), "Shortcuts" => () => new ShortcutsPage(), "Animation" => () => new AnimationPage(),
            "Sound" => () => new SoundPage(), "Desktops" => () => new DesktopsPage(), "Behavior" => () => new BehaviorPage(), "Rules" => () => new RulesPage(), "General" => () => new GeneralPage(), _ => null
        };
        if (make == null) return;
        try { var p = make(); if (_cur != p.GetType()) Show(p); }
        catch (Exception ex)
        {
            File.WriteAllText(Path.Combine(AppState.Dir, "ui-error.log"), ex.ToString());
            Host.Content = new ScrollViewer { Content = new TextBlock { Text = ex.ToString(), TextWrapping = Microsoft.UI.Xaml.TextWrapping.Wrap, Margin = new Thickness(24), IsTextSelectionEnabled = true } };
        }
    }
}
