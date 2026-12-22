using System.Numerics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

/// One moment of a mini-desktops picture.
/// Cur: highlighted desktop. Win: desktop holding the window (-1 = no window). Key: caption under the desktops.
/// Third: number on the third desktop, for pictures about a higher one.
public sealed record Frame(int Cur, int Win = -1, string Key = "", int Tiles = 3, bool Popup = false, bool Focus = false, bool Full = false, int Third = 3);

/// A small picture of a few desktops that acts out what a setting does.
/// The script is read again on every play, so it always follows the current value. Plays once, then rests on the last frame.
public sealed class MiniDesktops : UserControl
{
    const double TileW = 40, TileH = 28, Gap = 6;
    static readonly bool Motion = new Windows.UI.ViewManagement.UISettings().AnimationsEnabled;
    readonly Func<Frame[]> _script;
    readonly Grid[] _tiles = new Grid[3];
    readonly Border _cur, _win, _popup;
    readonly TextBlock _popupText, _key, _third = new();
    readonly DispatcherTimer _timer = new() { Interval = TimeSpan.FromMilliseconds(800) };
    Frame[] _frames = [];
    int _at;

    public MiniDesktops(Func<Frame[]> script)
    {
        _script = script;
        Width = 3 * TileW + 2 * Gap; Height = TileH + 20;
        var canvas = new Canvas { Width = Width, Height = Height };
        for (int i = 0; i < 3; i++)
        {
            var num = i == 2 ? _third : new TextBlock();
            num.Text = (i + 1).ToString(); num.FontSize = 9; num.Margin = new Thickness(4, 1, 0, 0); num.Style = Ui.Themed("SecondaryText");
            _tiles[i] = new Grid { Width = TileW, Height = TileH, Children = { new Border { Style = Ui.Themed("MiniTile") }, num } };
            Canvas.SetLeft(_tiles[i], X(i));
            canvas.Children.Add(_tiles[i]);
        }
        _win = new Border { Width = 18, Height = 11 };
        _cur = new Border { Width = TileW + 2, Height = TileH + 2, Style = Ui.Themed("MiniFrame") };
        _popupText = new TextBlock { FontSize = 9, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Style = Ui.Themed("OnAccentText") };
        _popup = new Border { Width = 16, Height = 14, Style = Ui.Themed("MiniWindowFocus"), Child = _popupText };
        _key = new TextBlock { Width = Width, FontSize = 10, TextAlignment = Microsoft.UI.Xaml.TextAlignment.Center, Style = Ui.Themed("SecondaryText") };
        Canvas.SetTop(_key, TileH + 5);
        foreach (var el in new FrameworkElement[] { _win, _cur, _popup, _key }) canvas.Children.Add(el);
        if (Motion)
        {
            var slide = new Vector3Transition { Duration = TimeSpan.FromMilliseconds(260) };
            _cur.TranslationTransition = slide; _win.TranslationTransition = slide; _popup.TranslationTransition = slide;
            foreach (var el in new UIElement[] { _win, _popup, _tiles[2] }) el.OpacityTransition = new ScalarTransition { Duration = TimeSpan.FromMilliseconds(200) };
        }
        Content = canvas;
        IsTabStop = false;
        AutomationProperties.SetAccessibilityView(this, AccessibilityView.Raw); // decoration: the card's text says the same
        _timer.Tick += (_, _) => { if (++_at >= _frames.Length - 1) _timer.Stop(); Show(_frames[Math.Min(_at, _frames.Length - 1)]); };
        Loaded += (_, _) => Rest();
        Unloaded += (_, _) => _timer.Stop();
    }

    static double X(int tile) => tile * (TileW + Gap);

    /// Show the outcome without moving.
    public void Rest() { _timer.Stop(); _frames = _script(); Show(_frames[^1]); }

    public void Play()
    {
        _frames = _script();
        if (!Motion || _frames.Length < 2) { Rest(); return; }
        _at = 0; Show(_frames[0]); _timer.Stop(); _timer.Start();
    }

    void Show(Frame f)
    {
        _tiles[2].Opacity = f.Tiles > 2 ? 1 : 0;
        _cur.Translation = new Vector3((float)X(f.Cur) - 1, -1, 0);
        _win.Opacity = f.Win < 0 ? 0 : 1;
        _win.Style = Ui.Themed(f.Focus ? "MiniWindowFocus" : "MiniWindow");
        _win.Width = f.Full ? TileW - 4 : 18; _win.Height = f.Full ? TileH - 4 : 11;
        if (f.Win >= 0) _win.Translation = new Vector3((float)(X(f.Win) + (TileW - _win.Width) / 2), (float)(f.Full ? 2 : TileH - _win.Height - 4), 0);
        _popup.Opacity = f.Popup ? 1 : 0;
        _third.Text = f.Third.ToString();
        _popupText.Text = (f.Cur == 2 ? f.Third : f.Cur + 1).ToString();
        _popup.Translation = new Vector3((float)(X(f.Cur) + (TileW - _popup.Width) / 2), 7, 0);
        _key.Text = f.Key;
    }
}
