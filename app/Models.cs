using System.Text.Json;
using System.Text.Json.Serialization;
namespace Hyprdows;

public class AnimCfg
{
    public string Mode { get; set; } = "hyprdows";
    public string Style { get; set; } = "slide";
    public int DurationMs { get; set; } = 320;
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
public class Shortcut
{
    public string Action { get; set; } = "";
    public string Keys { get; set; } = "";
}
public class Config
{
    public bool EngineEnabled { get; set; } = true;
    public int Desktops { get; set; } = 9;
    public bool BackAndForth { get; set; } = true;
    public bool SmartFocus { get; set; } = true;
    public bool FollowOnMove { get; set; } = true;
    public bool CreateOnDemand { get; set; } = true;
    public bool SkipAnimFullscreen { get; set; } = true;
    public bool Autostart { get; set; } = true;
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
        return v;
    }
}

public record EngineStatus(int Idx, int Count, string[] Names, double Fps, bool Paused, string Version, bool Animator, bool Audio,
    bool EngineEnabled, bool HookInstalled, int HookReinstalls, string LastError, string AudioError);

public static class AppState
{
    public static readonly JsonSerializerOptions Json = new() { PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower, WriteIndented = true, PropertyNameCaseInsensitive = true };
    public static string Dir => Environment.GetEnvironmentVariable("HYPRDOWS_CONFIG_DIR") is { Length: > 0 } d ? d : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Hyprdows");
    public static string ConfigPath => Path.Combine(Dir, "config.json");
    public static Config Cfg { get; set; } = Load();
    public static EngineClient Engine { get; } = new();
    public static EngineStatus? Status { get; set; }

    public static Config Load()
    {
        try { return JsonSerializer.Deserialize<Config>(File.ReadAllText(ConfigPath), Json) ?? new(); } catch { return new(); }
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
    static void Flush(Microsoft.UI.Dispatching.DispatcherQueueTimer s, object e)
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
    public static void Reset() { Cfg = new Config { Theme = Cfg.Theme }; Save(); }
}
