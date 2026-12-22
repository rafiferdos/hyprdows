using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class BehaviorPage : Page
{
    public BehaviorPage()
    {
        var c = AppState.Cfg;
        Content = Ui.Page("Behavior", "Behavior", "How Hyprdows acts when you switch and move things.", b =>
        {
            b.Children.Add(Ui.Card("\uE7F4", "Desktop popup", "Show the desktop number and name for a moment after each switch.", Ui.Toggle(c.Popup, v => { c.Popup = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE962", "Win + mouse wheel", "Hold Win and scroll to go to the previous or next desktop.", Ui.Toggle(c.Wheel, v => { c.Wheel = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE7C3", "Back-and-forth", "Pressing the number of the desktop you're already on returns to the previous one (like i3).", Ui.Toggle(c.BackAndForth, v => { c.BackAndForth = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE8D7", "Smart focus", "After switching, focus a window on the new desktop so you can type immediately.", Ui.Toggle(c.SmartFocus, v => { c.SmartFocus = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE8AB", "Follow moved windows", "Win+Shift+N sends the window to desktop N and switches with it.", Ui.Toggle(c.FollowOnMove, v => { c.FollowOnMove = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE710", "Create desktops on demand", "Win+7 creates desktops up to 7 if they don't exist yet.", Ui.Toggle(c.CreateOnDemand, v => { c.CreateOnDemand = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("\uE740", "Native animation in fullscreen", "Skip the custom overlay when a fullscreen app or game is in front, to avoid fighting it.", Ui.Toggle(c.SkipAnimFullscreen, v => { c.SkipAnimFullscreen = v; AppState.Save(); })));
        });
    }
}
