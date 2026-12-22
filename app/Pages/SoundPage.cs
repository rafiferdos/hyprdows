using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class SoundPage : Page
{
    static readonly (string id, string name, string desc, string glyph)[] Packs =
    {
        ("detent", "Detent", "A soft mechanical notch per desktop you pass, then a warm landing thock. The default.", ""),
        ("glass", "Glass", "Bright, quick glass-bell ticks with a longer shimmering landing.", ""),
        ("air", "Air", "A fine band-limited whoosh that follows the motion.", ""),
        ("pebble", "Pebble", "Tiny pitch-dropping pops, like pebbles on water.", ""),
        ("off", "Off", "No sounds.", ""),
    };

    public SoundPage()
    {
        var c = AppState.Cfg; var s = c.Sound;
        Content = Ui.Page("Sound", "Sound", "Short, soft, direction-aware sounds: one tick per desktop you fly past, then a landing. Pitch rises moving right and falls moving left.", b =>
        {
            b.Children.Add(Ui.Section("Sound pack"));
            var radios = new List<RadioButton>();
            foreach (var p in Packs)
            {
                var rb = new RadioButton { GroupName = "pack", IsChecked = s.Pack == p.id, MinWidth = 0, Tag = p.id };
                rb.Checked += (_, _) => { s.Pack = p.id; AppState.Save(); if (p.id != "off") AppState.Engine.Send(new { cmd = "play_sound", pack = p.id }); };
                radios.Add(rb);
                var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                if (p.id != "off") row.Children.Add(Ui.Btn("Play", () => AppState.Engine.Send(new { cmd = "play_sound", pack = p.id }), ""));
                row.Children.Add(rb);
                b.Children.Add(Ui.Card(p.glyph, p.name, p.desc, row));
            }
            b.Children.Add(Ui.Section("Tuning"));
            b.Children.Add(Ui.Card("", "Volume", "Kept restrained by default so the sound never startles.", Ui.Slider(0, 1, s.Volume, 0.01, v => $"{v * 100:0}%", v => { s.Volume = (float)v; AppState.Save(); }, out _)));
            b.Children.Add(Ui.Card("", "Pitch", "Shifts the whole pack up or down, in semitones.", Ui.Slider(-12, 12, s.Pitch, 0.5, v => $"{v:+0.0;-0.0;0} st", v => { s.Pitch = (float)v; AppState.Save(); }, out _)));
            b.Children.Add(Ui.Card("", "Tick per desktop passed", "Off = only the landing sound.", Ui.Toggle(s.Ticks, v => { s.Ticks = v; AppState.Save(); })));
            b.Children.Add(Ui.Card("", "Stereo direction", "Sound pans left or right with the direction of travel.", Ui.Toggle(s.Pan, v => { s.Pan = v; AppState.Save(); })));
        });
    }
}
