// Desktop transitions. Every effect shows A exactly at p = 0 and B exactly at p = 1 (checked by --selftest-fx),
// because the overlay appears over the real A and is removed over the real B.
// Water ripple and Ribbed glass are ported from gl-transitions (MIT), see THIRD-PARTY-NOTICES.md.
Texture2D Prev : register(t0);   // the desktop before A, where the effect passes several
Texture2D A : register(t1);
Texture2D B : register(t2);
Texture2D Next : register(t3);   // the desktop after B
Texture2D Wall : register(t4);   // the desktop without windows (glide)
SamplerState S : register(s0);

cbuffer C : register(b0) {
    float2 res;     // pixels
    float p;        // eased position between A and B; may leave 0..1 when the curve overshoots
    float raw;      // time, 0..1
    float dir;      // 1 = to a higher desktop, -1 = to a lower one
    float vert;     // 1 = along the vertical axis
    float vel;      // screens travelled in this frame
    float quality;  // 2 = full, 1 = reduced
    float2 ptr;     // mouse pointer, 0..1
    float2 have;    // Prev / Next are bound
    float4 ink;     // curtain colour
    float4 bars;    // curtain bars 0..3: 0..1 rising, 1..2 opening
    float4 bar4;    // x: curtain bar 4
};

cbuffer W : register(b1) {
    float4 windows[64];   // left, top, right, bottom in pixels: 16 each for Prev, A, B, Next
    float4 count;
};

static const float PI = 3.14159265;

float4 VS(uint id : SV_VertexID) : SV_Position { return float4(id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1); }

float ratio() { return res.x / res.y; }
float2 mirror(float2 v) { return 1 - abs(1 - (v - 2 * floor(v * 0.5))); }
float3 a_(float2 uv) { return A.SampleLevel(S, uv, 0).rgb; }
float3 b_(float2 uv) { return B.SampleLevel(S, uv, 0).rgb; }
// 0 at both ends, 1 in the middle: scales everything that must vanish at the ends
float swell() { return sin(PI * saturate(raw)) * (raw < 1); }
// position along the direction of travel
float axis(float2 uv) { float a = vert > 0 ? uv.y : uv.x; return dir < 0 ? 1 - a : a; }
float2 place(float a, float2 uv) { if (dir < 0) a = 1 - a; return vert > 0 ? float2(uv.x, a) : float2(a, uv.y); }

bool tile(int i, float2 uv, out float3 c) {
    c = 0;
    if (i == 0) { c = a_(uv); return true; }
    if (i == 1) { c = b_(uv); return true; }
    if (i == -1 && have.x > 0) { c = Prev.SampleLevel(S, uv, 0).rgb; return true; }
    if (i == 2 && have.y > 0) { c = Next.SampleLevel(S, uv, 0).rgb; return true; }
    return false;
}

// the desktops side by side; past the last one an overshooting curve shows its dimmed mirror image
float3 strip(float s, float2 uv) {
    float i = floor(s); float f = s - i; float3 c;
    if (tile((int)i, place(f, uv), c)) return c;
    float past = i < 0 ? 1 - f : f;
    return (i < 0 ? a_(place(1 - f, uv)) : b_(place(1 - f, uv))) * lerp(0.55, 0.25, saturate(past * 3));
}

float4 slide(float4 pos : SV_Position) : SV_Target { float2 uv = pos.xy / res; return float4(strip(axis(uv) + p, uv), 1); }

// distance in pixels to the nearest window of desktop i, < 0 inside
float window(int i, float2 at) {
    float d = 1e5; int n = (int)count[i + 1];
    [loop] for (int k = 0; k < n; k++) {
        float4 w = windows[(i + 1) * 16 + k]; float2 h = (w.zw - w.xy) * 0.5;
        float r = w.x <= 0 && w.y <= 0 ? 0 : 8;                                // rounded corners, except on a maximized window
        float2 q = abs(at - w.xy - h) - h + r;
        d = min(d, length(max(q, 0)) + min(max(q.x, q.y), 0) - r);
    }
    return d;
}
// only the windows travel. Anything else that is not wallpaper (the taskbar, a gadget) belongs to the screen and stays.
float4 glide(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; if (p == 0) return float4(a_(uv), 1); if (p == 1) return float4(b_(uv), 1);
    const float near = 48;                                                     // how far a window's shadow reaches
    float3 w = Wall.SampleLevel(S, uv, 0).rgb;
    float3 c = lerp(window(0, pos.xy) > near ? a_(uv) : w, window(1, pos.xy) > near ? b_(uv) : w, saturate(p));
    float s = axis(uv) + p, i = floor(s), d; float2 at = place(s - i, uv); float3 t;
    if (!tile((int)i, at, t) || (d = window((int)i, at * res)) >= near) return float4(c, 1);
    float3 shade = saturate((t + 0.02) / (Wall.SampleLevel(S, at, 0).rgb + 0.02));
    return float4(lerp(c * shade, t, saturate(0.5 - d)), 1);
}

float4 fade(float4 pos : SV_Position) : SV_Target { float2 uv = pos.xy / res; return float4(lerp(a_(uv), b_(uv), saturate(p)), 1); }

float4 slidefade(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; const float d = 0.14; float x = axis(uv);
    float3 a = a_(mirror(place(x + d * p, uv))), b = b_(mirror(place(x - d * (1 - p), uv)));
    return float4(lerp(a, b, smoothstep(0, 0.75, p)), 1);
}

float4 parallax(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; float x = axis(uv), edge = 1 - p;
    if (x >= edge) return float4(strip(1 + x - edge, uv), 1);
    float len = vert > 0 ? 1 : ratio();
    float shadow = 0.55 * exp(-(edge - x) * len * 9) * saturate(p * 6);
    return float4(a_(mirror(place(x + 0.3 * p, uv))) * (1 - 0.6 * saturate(p)) * (1 - shadow), 1);
}

// going up flies into the next desktop; going down plays the same backwards
float4 zoom(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res, m = uv - 0.5; float e = dir < 0 ? 1 - p : p;
    float2 top = 0.5 + m / (1 + 0.4 * e), under = 0.5 + m / lerp(0.84, 1, e);
    float2 out_ = max(abs(under - 0.5) - 0.5, 0);
    float dim = 1 - saturate((out_.x + out_.y) * 14) * 0.7;
    float3 t, u;
    if (dir < 0) { t = b_(mirror(top)); u = a_(mirror(under)); } else { t = a_(mirror(top)); u = b_(mirror(under)); }
    return float4(lerp(t, u * dim, smoothstep(0.05, 0.75, e)), 1);
}

float4 curtain(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; int i = min((int)(uv.x * 5), 4); if (dir < 0) i = 4 - i;
    float v = i == 4 ? bar4.x : bars[i];
    float px = 1 / res.y;
    // rising: covers from the bottom; opening: what is left hangs from the top
    float cover = v <= 1 ? saturate((uv.y - (1 - v)) / px + 0.5) * (v > 0) : saturate(((2 - v) - uv.y) / px + 0.5) * (v < 2);
    float3 under = raw < 0.5 ? a_(uv) : b_(uv);
    return float4(lerp(under, ink.rgb, cover), 1);
}

float3 stage(float2 uv) { return lerp(float3(0.045, 0.047, 0.06), float3(0.10, 0.105, 0.135), uv.y); }

float4 cards(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res;
    float back = smoothstep(0, 0.32, raw) * (1 - smoothstep(0.68, 1, raw));
    if (back <= 0) return float4(strip(axis(uv) + p, uv), 1);
    float scale = 1 + 0.45 * back, pitch = 1 + 0.07 * back;
    float2 c = (uv - 0.5) * scale + 0.5;
    float s = axis(c) + p * pitch, i = floor((s + (pitch - 1) * 0.5) / pitch), f = s - i * pitch;
    float2 at = place(f, c), px = scale / res;
    float2 d = (abs(at - 0.5) - 0.5) / px; float r = 26 * back;       // rounded box, in pixels
    float2 q = d + r; float sd = length(max(q, 0)) + min(max(q.x, q.y), 0) - r;
    float3 bg = stage(uv) * (1 - 0.5 * exp(-max(sd, 0) / 26)), t;
    if (!tile((int)i, saturate(at), t)) return float4(stage(uv), 1);
    return float4(lerp(bg, t, saturate(0.5 - sd)), 1);
}

float4 iris(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res, k = float2(ratio(), 1), d = (uv - ptr) * k; float l = length(d), w = swell();
    float reach = length(max(ptr, 1 - ptr) * k) + 0.03;
    float r = saturate(p) * reach - 0.02 * (1 - saturate(p)), s = l - r;     // < 0 inside the circle
    if (p <= 0) return float4(a_(uv), 1); if (p >= 1) return float4(b_(uv), 1);
    // the rim bends the picture like the edge of a lens
    float rim = exp(-abs(s) * 26) * w; float2 bend = d / max(l, 1e-4) * rim * 0.035 / k;
    float3 a = a_(mirror(uv + bend)) * (1 - 0.45 * exp(-max(s, 0) * 14) * w), b = b_(mirror(uv - bend)) + 0.16 * exp(-abs(s) * 120) * w;
    return float4(lerp(b, a, smoothstep(-0.0015, 0.0015, s)), 1);
}

float hash(float2 v) { return frac(sin(dot(v, float2(12.9898, 78.233))) * 43758.5453); }

float4 whip(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; float x = axis(uv) + p, len = min(vel * 2.2, 0.4) * saturate(raw * 20);
    if (len < 0.002 || raw >= 1) return float4(strip(x, uv), 1);
    int n = quality > 1 ? 11 : 6; float j = hash(uv); float3 c = 0;
    [loop] for (int i = 0; i < n; i++) c += strip(x + ((i + j) / n - 0.5) * len, uv);
    return float4(c / n, 1);
}

// near: how close the pixel is to an edge of a side, in side lengths
float3 cubeAt(float2 uv, float push, out float near) {
    near = 1;
    const float focus = 2.4; float h = vert > 0 ? ratio() : 1 / ratio();
    float2 v = vert > 0 ? uv.yx : uv; if (dir < 0) v.x = 1 - v.x;
    float3 d = float3(2 * v.x - 1, (2 * v.y - 1) * h, focus); float oz = -(1 + focus) - push;
    float3 bg = stage(uv);
    [loop] for (int i = -1; i <= 2; i++) {
        float ang = (i - p) * PI * 0.5, sn = sin(ang), cs = cos(ang);
        float nd = sn * d.x - cs * d.z; if (nd >= -1e-4) continue;             // facing away
        float t = (1 + cs * oz) / nd; if (t <= 0) continue;
        float u = t * d.x * cs + (oz + t * d.z) * sn, y = t * d.y;
        float over = max(abs(u), abs(y) / h) - 1; near = min(near, abs(over));
        if (over > 0.0001) continue;
        float a = saturate(u * 0.5 + 0.5), b = saturate(y / h * 0.5 + 0.5); if (dir < 0) a = 1 - a;
        float3 c; if (!tile(i, vert > 0 ? float2(b, a) : float2(a, b), c)) c = stage(uv) * 1.6;
        return c * lerp(0.28, 1, saturate(cs));
    }
    return bg;
}
float4 cube(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; float w = swell();
    if (w <= 0) return float4(strip(axis(uv) + p, uv), 1);
    float near, _; float3 c = cubeAt(uv, 0.7 * w, near);
    if (quality < 2 || near > 0.006) return float4(c, 1);
    // the turning edges are slanted: 4 samples per pixel there
    float2 o = 0.25 / res;
    return float4((cubeAt(uv + o * float2(-0.5, -1.5), 0.7 * w, _) + cubeAt(uv + o * float2(1.5, -0.5), 0.7 * w, _)
        + cubeAt(uv + o * float2(0.5, 1.5), 0.7 * w, _) + cubeAt(uv + o * float2(-1.5, 0.5), 0.7 * w, _)) * 0.25, 1);
}

// distance (in screen heights) to the front of the wave: > 0 where the liquid already is
float wave(float2 q, float len) {
    float y = q.y * 6.2832, t = raw * 7;
    float n = 0.055 * sin(y * 0.9 + t) + 0.035 * sin(y * 2.1 - t * 1.3 + 1.7) + 0.016 * sin(y * 4.3 + t * 1.9 + 0.6);
    const float m = 0.42;                                    // room for the waves, drops and rim outside the screen
    float front = lerp(-m, len + m, saturate(p)), d = front + n - q.x;
    // drops run ahead of the front and are swallowed by it
    [unroll] for (int i = 0; i < 5; i++) {
        float2 c = float2(front + 0.10 + 0.13 * frac(i * 0.618) + 0.05 * sin(t * 0.8 + i * 2), frac(0.13 + i * 0.381));
        float r = 0.035 + 0.03 * frac(i * 0.27 + 0.3), b = r - length(q - c);
        const float k = 0.10; float h = saturate(0.5 + 0.5 * (b - d) / k);
        d = lerp(d, b, h) + k * h * (1 - h);
    }
    return d;
}
float4 liquid(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; if (p <= 0) return float4(a_(uv), 1); if (p >= 1) return float4(b_(uv), 1);
    float len = vert > 0 ? 1 / ratio() : ratio(); float2 q = float2(axis(uv) * len, vert > 0 ? uv.x : uv.y);
    // far from the front there is only one desktop to show
    float from = lerp(-0.42, len + 0.42, saturate(p)) - q.x;
    if (from > 0.30) return float4(b_(uv), 1); if (from < -0.62) return float4(a_(uv), 1);
    float d = wave(q, len), e = 0.003;
    if (d < -0.25) return float4(a_(uv), 1);
    float2 g = float2(wave(q + float2(e, 0), len) - d, wave(q + float2(0, e), len) - d) / e;     // points into the liquid
    if (d < 0) return float4(a_(uv) * (1 - 0.4 * exp(d * 22) * saturate(d * 10 + 2.5)), 1);
    float h = saturate(d / 0.10), tilt = (1 - h) * (1 - h);
    float2 bend = g * tilt * 0.07; bend.x *= dir; if (vert > 0) bend = bend.yx;
    float3 c = b_(mirror(uv + bend / float2(ratio(), 1)));
    float3 nrm = normalize(float3(-g * tilt * 2.2, 1));
    float spec = pow(saturate(dot(nrm, normalize(float3(0.45, -0.5, 1)))), 60) * tilt;
    c = c * (1 - 0.35 * tilt) + 0.75 * spec + 0.10 * tilt * tilt;
    return float4(lerp(a_(uv), c, smoothstep(0, 0.003, d)), 1);
}

// WaterDrop by Pawel Plociennik, MIT
float rings(float s, float lambda) { return smoothstep(-0.3 * lambda, 0.6 * lambda, s) * exp(-s / (3.5 * lambda)) * sin(6.2831853 / lambda * s + 24 * raw); }
float4 ripple(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; if (p <= 0) return float4(a_(uv), 1); if (p >= 1) return float4(b_(uv), 1);
    const float lambda = 0.13, k = 6.2831853 / lambda; float2 asp = float2(ratio(), 1), q = (uv - ptr) * asp;
    float r = length(q); float2 n = r > 0 ? q / r : 0; float far = length(max(ptr, 1 - ptr) * asp);
    float edge = 0.35 * lambda, soft = 0.1 * lambda, t = saturate(p), e = lerp(t, 1 - (1 - t) * (1 - t), 0.4);
    float front = lerp(-0.3 * lambda, far + edge + soft + 0.01, e), s = front - r;
    float calm = 1 - smoothstep(0.55, 1, t); calm *= calm;
    float d = 0.02 * lambda, r0 = max(r - d, 0);
    float slope = calm * (rings(front - r - d, lambda) - rings(front - r0, lambda)) / ((r + d - r0) * k);
    float2 at = mirror(uv - n * slope * 0.034 / asp);
    float3 c = lerp(a_(at), b_(at), smoothstep(edge - soft, edge + soft, s));
    float lit = -dot(n, normalize(float2(-0.6, -0.8))) * slope;
    return float4(saturate(c + 0.5 * (0.2 * calm * rings(s, lambda) + 0.6 * smoothstep(0.2, 0.9, lit) - 0.3 * smoothstep(0.2, 0.9, -lit))), 1);
}

// ReededGlass by gre, MIT
float3 behind(float x, float2 uv, float cut, float soft) { float2 v = mirror(place(x, uv)); return lerp(b_(v), a_(v), smoothstep(cut - soft, cut + soft, x)); }
float4 glass(float4 pos : SV_Position) : SV_Target {
    float2 uv = pos.xy / res; float x = axis(uv), asp = vert > 0 ? 1 / ratio() : ratio();
    const float pw = 0.55, shade = 0.03, shine = 0.6; float margin = shade / asp + 0.005;
    float left = lerp(-pw - margin, 1 + margin, saturate(p)), right = left + pw, cut = left + 0.5 * pw;
    float3 clear = x < cut ? b_(uv) : a_(uv);
    clear *= 1 - 0.2 * shine * (x > right) * (1 - smoothstep(0, shade, (x - right) * asp));
    if (x < left || x > right) return float4(clear, 1);
    float rw = pw / 13, u = 2 * frac((x - left) / rw) - 1, soft = 0.5 * rw;
    float bend = rw * (0.5 * u + 1.6 * u * sqrt(1 - 0.6 * u * u));
    float3 c = behind(x - bend, uv, cut, soft);
    if (quality > 1) { c.r = behind(x - bend * 1.05, uv, cut, soft).r; c.b = behind(x - bend * 0.95, uv, cut, soft).b; }
    float seam = smoothstep(0.82, 1, abs(u)), hl = (u + 0.45) / 0.16, rim = 1 - smoothstep(0, 0.006, min(x - left, right - x) * asp);
    c = c * (1 - shine * (0.08 * u + 0.45 * seam + 0.4 * rim)) + shine * (0.22 * exp(-hl * hl) + 0.05);
    return float4(lerp(c, float3(0.93, 0.96, 0.97), 0.05 * shine), 1);
}
