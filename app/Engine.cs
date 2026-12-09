using System.Diagnostics;
using System.IO.Pipes;
using System.Text.Json;
using Microsoft.UI.Dispatching;
namespace Hyprdows;

/// Talks to hyprdows-engine.exe over \\.\pipe\hyprdows (newline-delimited JSON) and keeps reconnecting.
public sealed class EngineClient
{
    public event Action? Changed;
    public bool Connected { get; private set; }
    NamedPipeClientStream? _pipe;
    DispatcherQueue? _dq;
    readonly object _w = new();

    public void Start(DispatcherQueue dq) { _dq = dq; _ = Task.Run(Loop); }

    void Raise() => _dq?.TryEnqueue(() => Changed?.Invoke());

    async Task Loop()
    {
        while (true)
        {
            try
            {
                _pipe = new NamedPipeClientStream(".", "hyprdows", PipeDirection.InOut, PipeOptions.Asynchronous);
                await _pipe.ConnectAsync(1500);
                Connected = true; Raise();
                using var r = new StreamReader(_pipe);
                string? line;
                while ((line = await r.ReadLineAsync()) != null)
                {
                    try
                    {
                        using var d = JsonDocument.Parse(line);
                        var e = d.RootElement;
                        if (e.TryGetProperty("idx", out var idx))
                            AppState.Status = new EngineStatus(idx.GetInt32(), e.GetProperty("count").GetInt32(),
                                e.GetProperty("names").EnumerateArray().Select(x => x.GetString() ?? "").ToArray(),
                                e.GetProperty("fps").GetDouble(), e.GetProperty("paused").GetBoolean(), e.GetProperty("version").GetString() ?? "",
                                e.GetProperty("animator").GetBoolean(), e.GetProperty("audio").GetBoolean());
                        Raise();
                    }
                    catch { }
                }
            }
            catch { }
            Connected = false; AppState.Status = null; Raise();
            TryStartEngine();
            await Task.Delay(1500);
        }
    }

    public static string EnginePath => Path.Combine(AppContext.BaseDirectory, "hyprdows-engine.exe");
    public static void TryStartEngine()
    {
        try
        {
            if (!File.Exists(EnginePath) || Process.GetProcessesByName("hyprdows-engine").Length > 0) return;
            Process.Start(new ProcessStartInfo(EnginePath) { UseShellExecute = false, CreateNoWindow = true });
        }
        catch { }
    }

    public void Send(object cmd)
    {
        try
        {
            if (_pipe is { IsConnected: true })
                lock (_w) { var b = System.Text.Encoding.UTF8.GetBytes(JsonSerializer.Serialize(cmd, AppState.Json).ReplaceLineEndings("") + "\n"); _pipe.Write(b, 0, b.Length); _pipe.Flush(); }
        }
        catch { }
    }
}
