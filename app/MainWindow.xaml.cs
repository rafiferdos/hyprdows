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
        // AppWindow works in physical pixels, so the sizes are scaled for the display and kept inside it
        double scale = GetDpiForWindow(WinRT.Interop.WindowNative.GetWindowHandle(this)) / 96.0;
        var area = DisplayArea.GetFromWindowId(AppWindow.Id, DisplayAreaFallback.Primary).WorkArea;
        int w = Math.Min((int)(1180 * scale), area.Width), h = Math.Min((int)(800 * scale), area.Height);
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(area.X + (area.Width - w) / 2, area.Y + (area.Height - h) / 2, w, h));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = (int)(480 * scale);
            presenter.PreferredMinimumHeight = (int)(560 * scale);
        }
        Title = "Hyprdows";
        AppWindow.SetIcon(Path.Combine(AppContext.BaseDirectory, "Assets", "Hyprdows.ico"));  // window and taskbar
        Closed += (_, _) => AppState.FlushNow();
        ApplyTheme();
        Host.ContentTransitions = new Microsoft.UI.Xaml.Media.Animation.TransitionCollection { new Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition { FromVerticalOffset = 28 } };
        foreach (var (tab, _, _, _) in Ui.Tabs)
        {
            var item = new NavigationViewItem { Tag = tab, Content = tab, Icon = Ui.TabIcon(tab) };
            (tab is "Author" or "General" ? Nav.FooterMenuItems : Nav.MenuItems).Add(item);
        }
        if (AppState.Cfg.Onboarded) Nav.SelectedItem = Nav.MenuItems[0];
        else Show(new SetupPage());
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern uint GetDpiForWindow(nint hwnd);

    void OnDisplayMode(NavigationView sender, NavigationViewDisplayModeChangedEventArgs e) =>
        AppTitleBar.IsPaneToggleButtonVisible = e.DisplayMode != NavigationViewDisplayMode.Expanded;

    void OnPaneToggle(TitleBar sender, object e) => Nav.IsPaneOpen = !Nav.IsPaneOpen;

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
            "Home" => () => new HomePage(), "Overview" => () => new OverviewPage(), "Carousel" => () => new CarouselPage(), "Shortcuts" => () => new ShortcutsPage(), "Animation" => () => new AnimationPage(),
            "Sound" => () => new SoundPage(), "Desktops" => () => new DesktopsPage(), "Behavior" => () => new BehaviorPage(), "Rules" => () => new RulesPage(), "Author" => () => new AuthorPage(), "General" => () => new GeneralPage(), _ => null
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
