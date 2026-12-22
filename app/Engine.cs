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
    NamedPipeClientStream? _pipe;           // commands, app -> engine
    DispatcherQueue? _dq;
    readonly object _w = new();

    public void Start(DispatcherQueue dq) { _dq = dq; _ = Task.Run(Loop); }

    void Raise() => _dq?.TryEnqueue(() => Changed?.Invoke());

    /// Two pipes (see engine/src/ipc.rs): events are read from \\.\pipe\hyprdows-events, commands are written to \\.\pipe\hyprdows.
    async Task Loop()
    {
        while (true)
        {
            try
            {
                using var ev = new NamedPipeClientStream(".", "hyprdows-events" + AppState.Suffix, PipeDirection.In, PipeOptions.Asynchronous);
                await ev.ConnectAsync(1500);
                using var cmd = new NamedPipeClientStream(".", "hyprdows" + AppState.Suffix, PipeDirection.InOut, PipeOptions.None);
                await cmd.ConnectAsync(1500);
                _pipe = cmd;
                Connected = true; Raise();
                using var r = new StreamReader(ev);
                string? line;
                while ((line = await r.ReadLineAsync()) != null)
                {
                    try
                    {
                        using var d = JsonDocument.Parse(line);
                        var e = d.RootElement;
                        if (e.TryGetProperty("idx", out var idx))
                        {
                            string Str(string k) => e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() ?? "" : "";
                            bool Bool(string k, bool def) => e.TryGetProperty(k, out var v) && (v.ValueKind == JsonValueKind.True || v.ValueKind == JsonValueKind.False) ? v.GetBoolean() : def;
                            int Int(string k) => e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.Number ? v.GetInt32() : 0;
                            AppState.Status = new EngineStatus(idx.GetInt32(), e.GetProperty("count").GetInt32(),
                                e.GetProperty("names").EnumerateArray().Select(x => x.GetString() ?? "").ToArray(),
                                e.GetProperty("fps").GetDouble(), Bool("paused", false), Str("version"), Bool("animator", false), Bool("audio", false),
                                Bool("engine_enabled", true), Bool("hook_installed", true), Int("hook_reinstalls"), Str("last_error"), Str("audio_error"));
                            Raise();
                        }
                    }
                    catch { }
                }
            }
            catch { }
            _pipe = null; Connected = false; AppState.Status = null; Raise();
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

    /// A second launch: ask the engine to bring the running window here. False if the engine can't be reached.
    public static bool FocusExisting()
    {
        try
        {
            using var p = new NamedPipeClientStream(".", "hyprdows" + AppState.Suffix, PipeDirection.InOut);
            p.Connect(700);
            AllowSetForegroundWindow(-1);
            p.Write("{\"cmd\":\"focus_app\"}\n"u8);
            p.Flush();
            return true;
        }
        catch { return false; }
    }
    [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int processId);

    /// One request, one reply line, on its own short-lived connection (the long-lived pipe is write-only for us).
    public static async Task<string?> Query(object cmd)
    {
        try
        {
            using var p = new NamedPipeClientStream(".", "hyprdows" + AppState.Suffix, PipeDirection.InOut, PipeOptions.Asynchronous);
            await p.ConnectAsync(700);
            await p.WriteAsync(System.Text.Encoding.UTF8.GetBytes(JsonSerializer.Serialize(cmd, AppState.Json).ReplaceLineEndings("") + "\n"));
            using var r = new StreamReader(p);
            using var timeout = new CancellationTokenSource(4000);
            return await r.ReadLineAsync(timeout.Token);
        }
        catch { return null; }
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
