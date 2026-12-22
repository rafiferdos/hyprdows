using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
namespace Hyprdows;

public sealed class SoundPage : Page
{
    static readonly (string group, (string id, string name, string desc)[] packs)[] Packs =
    [
        ("Travels with the slide, from one ear to the other",
        [
            ("swoosh", "Swoosh", "Air rushing past you, for exactly as long as the slide lasts."),
            ("deep", "Deep sweep", "A low swell that rolls across and settles. Best on headphones or real speakers."),
            ("paper", "Paper", "A sheet turned over beside you, then laid down."),
        ]),
        ("Mechanical: a tick per desktop you pass, then a landing",
        [
            ("detent", "Detent", "A soft notch, then a warm thock. The default."),
            ("key", "Key press", "One crisp key, down and up."),
            ("wood", "Wood knock", "Like a knuckle on a table."),
            ("switch", "Light switch", "Click-clack, like the one on a wall."),
        ]),
        ("Soft and musical",
        [
            ("notes", "Notes", "Every desktop has its own note, so you can hear where you are."),
            ("glass", "Glass", "Bright bell ticks with a shimmering landing."),
            ("droplet", "Droplet", "A drop into still water, with smaller ones on each side."),
            ("pebble", "Pebble", "Tiny pops that fall in pitch."),
            ("air", "Air", "Short, fine puffs of air."),
        ]),
        ("Silence", [("off", "Off", "No sounds.")]),
    ];

    public static readonly (string id, string name, string desc)[] All = [.. Packs.SelectMany(g => g.packs)];

    public SoundPage()
    {
        var c = AppState.Cfg; var s = c.Sound;
        Content = Ui.Page("Sound", "Twelve sound packs in stereo, all equally loud. Each one comes from the side you are moving to.", b =>
        {
            foreach (var (group, packs) in Packs)
            {
                b.Children.Add(Ui.Section(group));
                var cards = new Columns();
                foreach (var p in packs)
                {
                    void Play() { AppState.FlushNow(); AppState.Engine.Send(new { cmd = "play_sound", pack = p.id }); } // with the volume just set
                    var rb = new RadioButton { GroupName = "pack", IsChecked = s.Pack == p.id, MinWidth = 0, Tag = p.id };
                    Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(rb, p.name);
                    rb.Checked += (_, _) => { s.Pack = p.id; AppState.Save(); if (p.id != "off") Play(); };
                    var row = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
                    if (p.id != "off") row.Children.Add(Ui.Btn("Play", Play, "\uE768"));
                    row.Children.Add(rb);
                    cards.Children.Add(Ui.Card(p.id == "off" ? "\uE74F" : "\uE767", p.name, p.desc, row));
                }
                b.Children.Add(cards);
            }
            b.Children.Add(Ui.Section("Tuning"));
            b.Children.Add(new Columns(
                Ui.Card("\uE767", "Volume", "Kept restrained by default so the sound never startles.", Ui.Slider(0, 1, s.Volume, 0.01, v => $"{v * 100:0}%", v => { s.Volume = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE9E9", "Pitch", "Shifts the whole pack up or down, in semitones.", Ui.Slider(-12, 12, s.Pitch, 0.5, v => $"{v:+0.0;-0.0;0} st", v => { s.Pitch = (float)v; AppState.Save(); }, out _)),
                Ui.Card("\uE8C8", "Tick per desktop passed", "Off = only the landing sound. Travelling sounds have no ticks.", Ui.Toggle(s.Ticks, v => { s.Ticks = v; AppState.Save(); }),
                    new MiniDesktops(() => [new(0), new(1, Key: s.Ticks ? "tick" : ""), new(2, Key: "thock")])),
                Ui.Card("\uE7F5", "Stereo direction", "The sound moves with you, from one ear to the other. Off = both ears the same.", Ui.Toggle(s.Pan, v => { s.Pan = v; AppState.Save(); }),
                    new MiniDesktops(() => [new(0), new(2, Key: s.Pan ? "right ear \u25b6" : "both ears"), new(0, Key: s.Pan ? "\u25c0 left ear" : "both ears")]))));
        });
    }
}
