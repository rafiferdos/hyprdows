using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class SoundPage : Page
{
    static readonly (string id, string name, string desc, string glyph)[] Packs =
    {
        ("detent", "Detent", "A soft mechanical notch per desktop you pass, then a warm landing thock. The default.", "\uE767"),
        ("glass", "Glass", "Bright, quick glass-bell ticks with a longer shimmering landing.", "\uE767"),
        ("air", "Air", "A fine band-limited whoosh that follows the motion.", "\uE767"),
        ("pebble", "Pebble", "Tiny pitch-dropping pops, like pebbles on water.", "\uE767"),
        ("off", "Off", "No sounds.", "\uE74F"),
    };

    public SoundPage()
    {
        var c = AppState.Cfg; var s = c.Sound;
        Content = Ui.Page("Sound", "Short, soft, direction-aware sounds: one tick per desktop you fly past, then a landing. Pitch rises moving right and falls moving left.", b =>
        {
            b.Children.Add(Ui.Section("Sound pack"));
            var packs = new Columns();
            foreach (var p in Packs)
            {
                var rb = new RadioButton { GroupName = "pack", IsChecked = s.Pack == p.id, MinWidth = 0, Tag = p.id };
                Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(rb, p.name);
                rb.Checked += (_, _) => { s.Pack = p.id; AppState.Save(); if (p.id != "off") AppState.Engine.Send(new { cmd = "play_sound", pack = p.id }); };
                var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                if (p.id != "off") row.Children.Add(Ui.Btn("Play", () => AppState.Engine.Send(new { cmd = "play_sound", pack = p.id }), "\uE768"));
                row.Children.Add(rb);
                packs.Children.Add(Ui.Card(p.glyph, p.name, p.desc, row));
            }
            b.Children.Add(packs);
            b.Children.Add(Ui.Section("Tuning"));
            b.Children.Add(new Columns(
                Ui.Card("\uE767", "Volume", "Kept restrained by default so the sound never startles.", Ui.Slider(0, 1, s.Volume, 0.01, v => $"{v * 100:0}%", v => { s.Volume = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE9E9", "Pitch", "Shifts the whole pack up or down, in semitones.", Ui.Slider(-12, 12, s.Pitch, 0.5, v => $"{v:+0.0;-0.0;0} st", v => { s.Pitch = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE8C8", "Tick per desktop passed", "Off = only the landing sound.", Ui.Toggle(s.Ticks, v => { s.Ticks = v; AppState.Save(); }),
                    new MiniDesktops(() => [new(0), new(1, Key: s.Ticks ? "tick" : ""), new(2, Key: "thock")])),
                Ui.Card("\uE7F5", "Stereo direction", "Sound pans left or right with the direction of travel.", Ui.Toggle(s.Pan, v => { s.Pan = v; AppState.Save(); }),
                    new MiniDesktops(() => [new(0), new(2, Key: s.Pan ? "right ear \u25b6" : "both ears"), new(0, Key: s.Pan ? "\u25c0 left ear" : "both ears")]))));
        });
    }
}
