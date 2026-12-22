using Microsoft.UI.Xaml;
namespace Hyprdows;
public partial class App : Application
{
    public static MainWindow? Main;
    static Mutex? _single;
    public App() { InitializeComponent(); }
    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _single = new Mutex(true, "Local\\HyprdowsApp" + AppState.Suffix, out bool first);
        if (!first && EngineClient.FocusExisting()) { Exit(); return; }
        Main = new MainWindow();
        AppState.Engine.Start(Main.DispatcherQueue);
        Main.Activate();
    }
}
