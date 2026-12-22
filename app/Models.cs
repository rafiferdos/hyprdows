using System.Text.Json;
using System.Text.Json.Serialization;
namespace Hyprdows;

public class AnimCfg
{
    public string Mode { get; set; } = "hyprdows";
    public string Style { get; set; } = "slide";
    public int DurationMs { get; set; } = 320;
    /// a preset from engine/presets/curves.json, or "custom" for the bezier below
    public string Curve { get; set; } = "";
    public float[] Bezier { get; set; } = [0.23f, 1f, 0.32f, 1f];
    public float DistanceScale { get; set; } = 0.35f;
    public bool PassThrough { get; set; } = true;
}
public class SoundCfg
{
    public string Pack { get; set; } = "detent";
    public float Volume { get; set; } = 0.45f;
    public float Pitch { get; set; } = 0f;
    public bool Ticks { get; set; } = true;
    public bool Pan { get; set; } = true;
}
public class OverviewCfg
{
    public string Layout { get; set; } = "orbit";
    public string Animation { get; set; } = "zoom";
    public int DurationMs { get; set; } = 420;
    public string Curve { get; set; } = "hyprland";
    public bool Live { get; set; } = true;
}
public class CarouselCfg
{
    public string Style { get; set; } = "ring";
    public bool AltTab { get; set; }
    public bool AllWorkspaces { get; set; } = true;
    public float Speed { get; set; } = 1;
    public float Depth { get; set; } = 1;
    public bool Reflections { get; set; } = true;
    public bool OwnSound { get; set; } = true;
}
public class Shortcut
{
    public string Action { get; set; } = "";
    public string Keys { get; set; } = "";
}
public class Config
{
    public bool EngineEnabled { get; set; } = true;
    /// "windows" or "hyprland": every app stays on the taskbar, which stands still, and Win+Tab opens the overview
    public string WorkspaceStyle { get; set; } = "windows";
    public OverviewCfg Overview { get; set; } = new();
    public CarouselCfg Carousel { get; set; } = new();
    public int Desktops { get; set; } = 9;
    public bool BackAndForth { get; set; } = true;
    public bool SmartFocus { get; set; } = true;
    public bool FollowOnMove { get; set; } = true;
    public bool CreateOnDemand { get; set; } = true;
    public bool SkipAnimFullscreen { get; set; } = true;
    public bool Autostart { get; set; } = true;
    public bool Onboarded { get; set; }
    public bool Popup { get; set; }
    public bool Wheel { get; set; } = true;
    public Dictionary<string, int> Rules { get; set; } = new();
    public AnimCfg Animation { get; set; } = new();
    public SoundCfg Sound { get; set; } = new();
    public List<Shortcut> Shortcuts { get; set; } = DefaultShortcuts(9);
    public Dictionary<string, string> Launch { get; set; } = new();
    public string Theme { get; set; } = "system";

    public static List<Shortcut> DefaultShortcuts(int n)
    {
        var v = new List<Shortcut>();
        for (int i = 1; i <= Math.Min(9, n); i++)
        {
            v.Add(new() { Action = $"goto:{i}", Keys = $"Win+{i}" });
            v.Add(new() { Action = $"move:{i}", Keys = $"Win+Shift+{i}" });
        }
        v.Add(new() { Action = "last", Keys = "Win+Grave" });
        v.Add(new() { Action = "pin", Keys = "Win+Shift+P" });
        v.Add(new() { Action = "prev", Keys = "Win+Shift+Left" });
        v.Add(new() { Action = "next", Keys = "Win+Shift+Right" });
        v.Add(new() { Action = "scratch", Keys = "Win+Shift+Grave" });
        v.Add(new() { Action = "scratch_set", Keys = "Win+Shift+X" });
        v.Add(new() { Action = "overview", Keys = "Win+Tab" });
        return v;
    }

    /// Default binding for every action that has none (same rule as the engine). Disabled ones are listed with empty keys.
    public static void FillShortcuts(List<Shortcut> v, int n)
    {
        foreach (var d in DefaultShortcuts(n)) if (!v.Any(s => s.Action == d.Action)) v.Add(d);
    }
}

/// The one choice between switching like Windows and switching like Hyprland.
public static class WorkspaceStyles
{
    public static bool Hyprland => AppState.Cfg.WorkspaceStyle == "hyprland";
    public static void Set(string style)
    {
        var c = AppState.Cfg; c.WorkspaceStyle = style;
        // the plain slide has a counterpart where only the windows move; any other transition was picked on purpose and stays
        c.Animation.Style = (Hyprland, c.Animation.Style) switch { (true, "slide") => "glide", (true, "slidevert") => "glidevert", (false, "glide") => "slide", (false, "glidevert") => "slidevert", _ => c.Animation.Style };
        AppState.Save();
    }
}

public record EngineStatus(int Idx, int Count, string[] Names, double Fps, bool Paused, string Version, bool Animator, bool Audio,
    bool EngineEnabled, bool HookInstalled, int HookReinstalls, string LastError, string AudioError);

public static class AppState
{
    public static readonly JsonSerializerOptions Json = new() { PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower, WriteIndented = true, PropertyNameCaseInsensitive = true };
    public static string Dir => Environment.GetEnvironmentVariable("HYPRDOWS_CONFIG_DIR") is { Length: > 0 } d ? d : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Hyprdows");
    public static string ConfigPath => Path.Combine(Dir, "config.json");
    /// Set for dev/test instances (own config folder): separate pipes and mutex, so they run beside the installed app.
    public static string Suffix => Environment.GetEnvironmentVariable("HYPRDOWS_CONFIG_DIR") is { Length: > 0 } ? "-dev" : "";
    public static Config Cfg { get; set; } = Load();
    public static EngineClient Engine { get; } = new();
    public static EngineStatus? Status { get; set; }

    public static Config Load()
    {
        var c = new Config();
        try
        {
            if (File.Exists(ConfigPath))
            {
                var text = File.ReadAllText(ConfigPath);
                try { c = JsonSerializer.Deserialize<Config>(text, Json) ?? c; }
                catch (JsonException) { File.WriteAllText(ConfigPath + ".bad", text); } // keep the user's file before we overwrite it
            }
        }
        catch (IOException) { }
        if (c.Animation.Curve.Length == 0) c.Animation.Curve = Presets.CurveOf(c.Animation.Bezier);
        Config.FillShortcuts(c.Shortcuts, Math.Clamp(c.Desktops, 1, 9));
        return c;
    }

    static Microsoft.UI.Dispatching.DispatcherQueueTimer? _t;
    /// Debounced: sliders fire many times per second, the engine only needs the final value.
    public static void Save()
    {
        var dq = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread();
        _t ??= dq.CreateTimer();
        _t.Interval = TimeSpan.FromMilliseconds(250);
        _t.IsRepeating = false;
        _t.Tick -= Flush; _t.Tick += Flush;
        _t.Stop(); _t.Start();
    }
    static void Flush(Microsoft.UI.Dispatching.DispatcherQueueTimer s, object e) => Write();
    /// Closing the window inside the debounce delay must not lose the last change.
    public static void FlushNow() { if (_t is { IsRunning: true }) { _t.Stop(); Write(); } }
    static void Write()
    {
        try
        {
            Directory.CreateDirectory(Dir);
            var tmp = ConfigPath + ".tmp";
            File.WriteAllText(tmp, JsonSerializer.Serialize(Cfg, Json));
            File.Move(tmp, ConfigPath, true);
            Engine.Send(new { cmd = "reload" });
        }
        catch { }
    }
    public static void Reset() { Cfg = new Config { Theme = Cfg.Theme, Onboarded = true }; Cfg.Animation.Curve = Presets.CurveOf(Cfg.Animation.Bezier); Save(); }
}
