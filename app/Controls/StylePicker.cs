using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

/// The choice between Windows' way and Hyprland's way of switching workspaces, as two moving pictures.
public sealed class StylePicker : UserControl
{
    public StylePicker(Action? changed = null)
    {
        var view = Ui.Tiles([
            Choice("windows", "slide", "Windows style", "As Windows does it: each desktop has its own taskbar, and Win+Tab opens Task View."),
            Choice("hyprland", "glide", "Hyprland style", "Every app stays on the taskbar, only windows move, and Win+Tab opens the overview."),
        ]);
        view.SelectedIndex = WorkspaceStyles.Hyprland ? 1 : 0;
        view.SelectionChanged += (_, e) => { if (e.AddedItems.Count > 0) { WorkspaceStyles.Set((string)((FrameworkElement)e.AddedItems[0]).Tag); changed?.Invoke(); } };
        Content = view; IsTabStop = false;
    }

    static StackPanel Choice(string id, string style, string name, string desc)
    {
        var clip = new Clip(300) { Width = 300 }; clip.Loaded += (_, _) => clip.Still(style);
        var c = Presets.Curve("hyprland")!;
        return Ui.Tile(clip, name, desc, id, () => clip.Play(style, Presets.Motion(c.At, 2), 2, 520, true), () => clip.Still(style));
    }
}
