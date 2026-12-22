using System.Text.Json;
namespace Hyprdows;

/// A named curve. Bezier, or 101 samples for the shapes a bezier cannot draw (spring, bounce).
public sealed record CurvePreset(string Id, string Name, string Desc, int Ms, float[]? Bezier, float[]? Points)
{
    public float At(float t)
    {
        if (Bezier != null) return Presets.Bezier(Bezier, t);
        float x = Math.Clamp(t, 0, 1) * (Points!.Length - 1); int i = Math.Min((int)x, Points.Length - 2);
        return Points[i] + (Points[i + 1] - Points[i]) * (x - i);
    }
}

/// A transition. Curve and Ms are what it looks best with; Pass: it flies through the desktops in between. Past: an overshoot can be seen.
public sealed record StylePreset(string Id, string Name, string Group, string Desc, bool Pass, string Curve, int Ms, bool Past);

/// How the windows of a workspace, or of Alt+Tab, are arranged.
public sealed record CarouselPreset(string Id, string Name, string Group, string Desc);

/// The presets shared with the engine (engine/presets/*.json, embedded in both), and the motion they produce.
public static class Presets
{
    public static readonly CurvePreset[] Curves = Load<CurvePreset>("curves.json");
    public static readonly StylePreset[] Styles = Load<StylePreset>("styles.json");

    public static readonly CarouselPreset[] Carousels = Load<CarouselPreset>("carousels.json");

    static T[] Load<T>(string name)
    {
        using var s = typeof(Presets).Assembly.GetManifestResourceStream(name)!;
        return JsonSerializer.Deserialize<T[]>(s, AppState.Json)!;
    }

    public static StylePreset Style(string id) => Styles.FirstOrDefault(s => s.Id == id) ?? Styles[0];
    public static CarouselPreset Carousel(string id) => Carousels.FirstOrDefault(c => c.Id == id) ?? Carousels[0];
    public static CurvePreset? Curve(string id) => Curves.FirstOrDefault(c => c.Id == id);

    /// Same rule as the engine: 2.2 and older only stored the bezier.
    public static string CurveOf(float[] b) => (b[0], b[1], b[2], b[3]) switch
    {
        (0.23f, 1f, 0.32f, 1f) => "hyprland", (0.2f, 0.9f, 0.1f, 1f) => "snappy", (0.4f, 0f, 0.2f, 1f) => "smooth",
        (0.05f, 0.9f, 0.1f, 1.1f) => "overshoot", (0f, 0f, 1f, 1f) => "linear", _ => "custom",
    };

    public static float Ease(AnimCfg a, float t) => Curve(a.Curve)?.At(t) ?? Bezier(a.Bezier, t);

    /// Position over `k` desktops at time t. Overshoot is measured in one screen, however far the jump (see engine/src/curves.rs).
    public static Func<double, double> Motion(Func<float, float> ease, int k)
    {
        double arrive = Enumerable.Range(1, 1000).Select(i => i / 1000.0).FirstOrDefault(t => ease((float)t) >= 0.999f, 1);
        return t =>
        {
            if (t >= 1) return k;
            double e = ease((float)t);
            return e < 0 ? e : t >= arrive ? k + (e - 1) : Math.Min(e, 1) * k;
        };
    }

    /// Same cubic-bezier solver as the engine, so the preview matches the real animation.
    public static float Bezier(float[] b, float t)
    {
        if (t <= 0) return 0; if (t >= 1) return 1;
        float x1 = b[0], y1 = b[1], x2 = b[2], y2 = b[3];
        float cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx, cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
        float X(float s) => ((ax * s + bx) * s + cx) * s;
        float dX(float s) => (3 * ax * s + 2 * bx) * s + cx;
        float s0 = t;
        for (int i = 0; i < 8; i++) { float e = X(s0) - t; if (Math.Abs(e) < 1e-5f) return ((ay * s0 + by) * s0 + cy) * s0; float d = dX(s0); if (Math.Abs(d) < 1e-6f) break; s0 -= e / d; }
        float lo = 0, hi = 1; s0 = t;
        for (int i = 0; i < 32; i++) { float e = X(s0); if (Math.Abs(e - t) < 1e-5f) break; if (e < t) lo = s0; else hi = s0; s0 = (lo + hi) / 2; }
        return ((ay * s0 + by) * s0 + cy) * s0;
    }
}
