using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class BehaviorPage : Page
{
    public BehaviorPage()
    {
        var c = AppState.Cfg;
        // each picture acts out what the engine does with the current value
        static MiniDesktops Art(Func<Frame[]> script) => new(script);
        Content = Ui.Page("Behavior", "How Hyprdows acts when you switch and move things. Point at a row to see it play.", b =>
        {
            b.Children.Add(new Columns(
                Ui.Card("\uE7F4", "Desktop popup", "Show the desktop number and name for a moment after each switch.", Ui.Toggle(c.Popup, v => { c.Popup = v; AppState.Save(); }),
                    Art(() => [new(0, Key: "Win+2"), new(1, Key: "Win+2", Popup: c.Popup)])),
                Ui.Card("\uE962", "Win + mouse wheel", "Hold Win and scroll to go to the previous or next desktop.", Ui.Toggle(c.Wheel, v => { c.Wheel = v; AppState.Save(); }),
                    Art(() => c.Wheel ? [new(0, Key: "Win + scroll"), new(1, Key: "Win + scroll"), new(2, Key: "Win + scroll")] : [new(0, Key: "Win + scroll"), new(0, Key: "nothing")])),
                Ui.Card("\uE7C3", "Back-and-forth", "Pressing the number of the desktop you're already on returns to the previous one (like i3).", Ui.Toggle(c.BackAndForth, v => { c.BackAndForth = v; AppState.Save(); }),
                    Art(() => [new(0), new(1, Key: "Win+2"), new(c.BackAndForth ? 0 : 1, Key: "Win+2 again")])),
                Ui.Card("\uE8D7", "Smart focus", "After switching, focus a window on the new desktop so you can type immediately.", Ui.Toggle(c.SmartFocus, v => { c.SmartFocus = v; AppState.Save(); }),
                    Art(() => [new(0, 1), new(1, 1, "Win+2"), new(1, 1, c.SmartFocus ? "ready to type" : "click it first", Focus: c.SmartFocus)])),
                Ui.Card("\uE8AB", "Follow moved windows", "Win+Shift+N sends the window to desktop N and switches with it.", Ui.Toggle(c.FollowOnMove, v => { c.FollowOnMove = v; AppState.Save(); }),
                    Art(() => [new(0, 0), new(c.FollowOnMove ? 1 : 0, 1, "Win+Shift+2")])),
                Ui.Card("\uE710", "Create desktops on demand", "Win+7 creates desktops up to 7 if they don't exist yet.", Ui.Toggle(c.CreateOnDemand, v => { c.CreateOnDemand = v; AppState.Save(); }),
                    Art(() => c.CreateOnDemand ? [new(0, Tiles: 2), new(2, Key: "Win+3")] : [new(0, Tiles: 2), new(0, Key: "Win+3: nothing", Tiles: 2)])),
                Ui.Card("\uE740", "Native animation in fullscreen", "Skip the custom overlay when a fullscreen app or game is in front, to avoid fighting it.", Ui.Toggle(c.SkipAnimFullscreen, v => { c.SkipAnimFullscreen = v; AppState.Save(); }),
                    Art(() => [new(0, 0, "fullscreen app", Full: true), new(1, 0, c.SkipAnimFullscreen ? "Windows' slide" : "Hyprdows' slide", Full: true)]))));
        });
    }
}
