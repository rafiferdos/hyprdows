// Everything in the overview is a rounded rectangle, flat or somewhere in space: a picture, a colour, a text or a shadow.
Texture2D T : register(t0);
SamplerState S : register(s0);
cbuffer Q : register(b0) {
    float2 res; float radius; float clipRadius;
    float4 rect;     // x, y, width, height in pixels
    float4 uv;       // left, top, right, bottom of the picture
    float4 clip;     // nothing is drawn outside this rounded rectangle
    float4 tint;     // colour, and how much of it replaces the picture
    float4 border;   // colour and strength
    float alpha; float bw; float soft; float kind;
    float4 toX, toY, toW;    // where a point (x, y, 1) of the rectangle's plane lands on the screen; toW: how far away it is
    float blur; float layer; float2 _;    // layer: 1 = at the back, 0 = in front
   // kind 0 = picture or colour, 1 = text (tint, shaped by the picture's alpha), 2 = shadow, 3 = picture with its own alpha, 4 = border only, 5 = mirror image on the floor, soft = how far it reaches,
   // 8 = scenery of carousel number `soft` (bw = turn, uv = light theme, lean, screen shape; border.x = number of windows), 9 = planet
};
struct V { float4 pos : SV_Position; float2 px : TEXCOORD0; };

V VS(uint id : SV_VertexID) {
    float2 c = float2(id & 1, id >> 1), m = kind == 2 ? soft : 1;
    V o; o.px = rect.xy - m + c * (rect.zw + 2 * m);
    float3 p = float3(o.px, 1); o.pos = float4(dot(p, toX.xyz), dot(p, toY.xyz), 0, dot(p, toW.xyz)); o.pos.z = layer * o.pos.w; return o;
}
float box(float2 p, float4 r, float rad) { float2 h = r.zw * 0.5, q = abs(p - r.xy - h) - h + rad; return length(max(q, 0)) + min(max(q.x, q.y), 0) - rad; }

float hash(float2 p) { return frac(sin(dot(p, float2(127.1, 311.7))) * 43758.5453); }
float3 stars(float2 p, float size) {
    float3 c = 0;
    [unroll] for (int k = 0; k < 2; k++) { float2 q = p * size * (1 + k * 0.8) + k * 17.3, g = floor(q); [branch] if (hash(g) >= 0.86) { float2 o = frac(q) - 0.5 - (float2(hash(g + 3.1), hash(g + 7.7)) - 0.5) * 0.7; c += exp(-dot(o, o) * 260) * (0.4 + 0.6 * hash(g + 1.7)) * lerp(float3(0.75, 0.85, 1), float3(1, 0.88, 0.7), hash(g + 5.5)); } }
    return c;
}
// what surrounds a carousel. Everything that moves here moves with the turn, so nothing is drawn while it stands still.
float4 scenery(float2 at) {
    float2 p = (at / res - 0.5) * float2(uv.w, 1); float2 lean = uv.yz * 0.02; float turn = bw, light = uv.x; float3 a = tint.rgb, base = lerp(float3(0.03, 0.03, 0.05), float3(0.95, 0.95, 0.97), light);
    int id = (int)soft; float3 c = base; float s = 0.35, r = length(p);
    if (id == 1) {        // covers: a stage with a spotlight
        float cone = smoothstep(0.42, 0.0, abs(p.x) - 0.10 - (p.y + 0.5) * 0.35) * smoothstep(0.6, -0.5, p.y), pool = exp(-dot(p - float2(0, 0.40), (p - float2(0, 0.40)) * float2(3, 40)) * 2);
        c = lerp(base, light > 0 ? a * 0.6 + 0.4 : 1, saturate(cone * 0.16 + pool * 0.22)); s = 0.62;
    } else if (id == 2) { // tunnel: frames that come towards you
        float2 q = p - float2(0.13, -0.14); float d = max(abs(q.x) / 1.7, abs(q.y)), z = 0.62 / max(d, 0.012), v = 0.5 - abs(frac(z - turn) - 0.5); float line_ = smoothstep(0.0035 + 0.006 * d, 0, v * d * d / 0.62 - 0.0015);
        c = float3(0.02, 0.02, 0.06) + a * (line_ * 0.75 * saturate(d * 5) + 0.35 * exp(-d * 16)); s = 0.86;
    } else if (id == 3) { // fan: a card table under a lamp
        float n = hash(floor(at / 2)) * 0.03; c = lerp(float3(0.05, 0.30, 0.20), float3(0.01, 0.05, 0.04), smoothstep(0.0, 1.0, length(p - float2(0, 0.05)))) + n; s = 0.92;
    } else if (id == 4) { // deck: light through a window
        float b = p.x * 0.8 + p.y; c = lerp(base, light > 0 ? 1 : lerp(1, a, 0.4), 0.20 * smoothstep(0.10, 0.16, frac(b * 1.6 + 0.2)) * smoothstep(0.75, 0.62, frac(b * 1.6 + 0.2))); s = 0.55;
    } else if (id == 5) { // helix: a column of light with two strands around it
        float w1 = 0.36 * uv.w * 0.8, ph = p.y * 5.1 + turn * 0.95; float d1 = abs(p.x - w1 * sin(ph)), d2 = abs(p.x + w1 * sin(ph)); float rungs = smoothstep(0.93, 1, cos(p.y * 40 + turn * 7.4)) * step(abs(p.x), abs(w1 * sin(ph)));
        c = float3(0.015, 0.02, 0.05) + a * (0.55 * exp(-p.x * p.x * 60) + 0.5 * exp(-d1 * 90) + 0.5 * exp(-d2 * 90) + 0.10 * rungs); s = 0.86;
    } else if (id == 6 || id == 8) { // globe, constellation: the night sky
        float2 q = p + lean + float2(turn * (id == 8 ? 0.05 : 0.09), 0); float fog = 0.5 + 0.5 * sin(q.x * 3.1 + sin(q.y * 4.3 + 1.7) * 1.4);
        c = float3(0.012, 0.016, 0.045) + a * 0.10 * fog * fog * smoothstep(0.9, 0.0, r) + stars(q, id == 8 ? 17 : 23) * (id == 8 ? 1.0 : 0.8); s = 0.94;
    } else if (id == 7) { // vortex: a black hole
        float2 q = p - float2(-0.31 * uv.w, -0.23) + lean; r = length(q); float ang = atan2(q.y, q.x), arms = 0.5 + 0.5 * sin(ang * 3 + log(max(r, 0.01)) * 7 - turn * 3), hot = exp(-abs(r - 0.205) * 15);
        float3 fire = lerp(a, float3(1, 0.62, 0.25), saturate(1.5 - r * 4)); c = float3(0.01, 0.008, 0.025) + fire * (hot * (0.5 + 0.7 * arms) + 0.24 * arms * exp(-r * 3.2)) + stars(q, 21) * 0.5 * smoothstep(0.2, 0.5, r);
        c *= smoothstep(0.135, 0.17, r); s = 0.94;
    } else if (id == 9) { // ferris wheel: spokes, rim and lamps
        float2 q = p + float2(0, 0.03); r = length(q); float ang = atan2(q.y, q.x) + turn * 6.2831853 / max(border.x, 4), k = 12 / 6.2831853, f = frac(ang * k) - 0.5;
        float spoke = exp(-abs(f) / k * r * 520) * step(r, 0.62), rim = exp(-abs(r - 0.62) * 260) + 0.6 * exp(-abs(r - 0.42) * 260), lamp = exp(-(pow(f / k * r, 2) + pow(r - 0.62, 2)) * 5200);
        c = lerp(base, light > 0 ? a * 0.7 : a, saturate(0.30 * spoke + 0.45 * rim)) + lamp * float3(1, 0.85, 0.55) * (light > 0 ? 0.2 : 1); s = 0.66;
    } else if (id == 10) { // panorama: a horizon that bends around you
        float y = p.y - 0.30 + p.x * p.x * 0.16; c = lerp(base, light > 0 ? a * 0.5 + 0.5 : a, 0.55 * exp(-abs(y) * 14)) + (light > 0 ? 0 : 0.05 * smoothstep(0.4, -0.5, y)); s = 0.66;
    } else if (id == 11) { // gallery: walls, floor and ceiling lamps
        float2 q = p + float2(0, 0.03) + lean; float wx = abs(q.x) / 1.05, wy = abs(q.y) / 0.62, d = max(wx, wy), z = 0.42 / max(d, 0.02) + turn * 0.36 * 1.4; bool wall = wx > wy;
        float lamp = pow(0.5 + 0.5 * cos(z * 6.2831853), 6); float3 paint = wall ? float3(0.40, 0.32, 0.29) : q.y > 0 ? float3(0.25, 0.155, 0.095) : float3(0.17, 0.15, 0.145);
        c = paint * (0.35 + 1.1 * lamp) * saturate(d * 2.2 + 0.1); c += float3(1, 0.85, 0.6) * (!wall && q.y < 0 ? 0.5 * pow(lamp, 4) * smoothstep(0.35, 0.0, abs(q.x) / max(d, 0.02)) : 0); s = 0.93;
    } else if (id == 12) { // domino: a table with squares
        float y = p.y - 0.16; if (y > 0) { float z = 0.16 / max(y, 0.004), fade = saturate(y * 5); float2 g = float2(p.x * z * 4.2 + turn * 0.0, z * 2 + turn * 0.9); float2 e = fwidth(g); float2 l = abs(frac(g) - 0.5); float line_ = 1 - saturate(min((0.5 - l.x) / max(e.x, 1e-4), (0.5 - l.y) / max(e.y, 1e-4)) * 0.7); c = lerp(base, light > 0 ? a * 0.6 : a, 0.32 * line_ * fade); } s = 0.62;
    }
    c += (hash(at) - 0.5) / 200; return float4(c, s);
}
float4 planet(float2 q) {
    float r = length(q), z = sqrt(saturate(1 - r * r)); float3 n = float3(q, z); float lon = atan2(n.x, n.z) + bw * 0.35, lat = n.y;
    float land = sin(lon * 3 + sin(lat * 4) * 1.3) + sin(lat * 7 + lon * 2) * 0.7 + sin(lon * 9 - lat * 6) * 0.25, grid = max(smoothstep(0.97, 1, abs(cos(lon * 6))), smoothstep(0.97, 1, abs(cos(lat * 9))));
    float3 a = tint.rgb, c = lerp(a * 0.16 + float3(0.01, 0.02, 0.06), a * 0.42 + 0.06, smoothstep(0.25, 0.45, land)); c += a * 0.16 * grid;
    float sun = saturate(dot(n, normalize(float3(-0.55, -0.6, 0.6)))); c = c * (0.18 + 1.15 * sun) + a * pow(1 - z, 3) * 0.9 * (0.3 + sun);
    return float4(c, saturate((1 - r) / max(fwidth(r), 1e-4)));
}

float4 PS(V i) : SV_Target {
    float2 gx = ddx(i.px), gy = ddy(i.px); float px = max(length(gx), length(gy));    // size of a screen pixel here
    float inside = saturate(0.5 - box(i.px, clip, clipRadius)), d = box(i.px, rect, radius) / px;
    [branch] if (kind == 8) { float4 c = scenery(i.pos.xy); return float4(c.rgb, c.a * alpha); }
    [branch] if (kind == 9) { float4 c = planet((i.px - rect.xy) / rect.zw * 2 - 1); return float4(c.rgb, c.a * alpha); }
    if (kind == 2) { float s = 1 - saturate((d * px + soft * 0.4) / (soft * 1.4)); return float4(tint.rgb, tint.a * s * s * alpha * inside); }
    if (kind == 4) return float4(border.rgb, border.a * saturate(0.5 - d) * saturate(0.5 + bw / px + d) * alpha * inside);
    float4 t = T.SampleBias(S, lerp(uv.xy, uv.zw, (i.px - rect.xy) / rect.zw), blur - 0.6);
    if (kind == 1) return float4(tint.rgb, t.a * tint.a * alpha * inside);
    if (kind == 3) return float4(t.rgb / max(t.a, 0.004), t.a * alpha * inside);
    float3 c = lerp(t.rgb, tint.rgb, tint.a);
    if (tint.a > 0) c += (frac(52.9829189 * frac(dot(i.pos.xy, float2(0.06711056, 0.00583715)))) - 0.5) / 255;    // no bands in the blurred wallpaper
    if (bw > 0) c = lerp(c, border.rgb, border.a * saturate(0.5 + bw / px + d));
    if (kind == 5) { float far = (rect.y + rect.w - i.px.y) / rect.w, s = saturate(1 - far / soft); inside *= s * s; }
    return float4(c, saturate(0.5 - d) * alpha * inside);
}

// one direction of a wide gaussian blur; rect.xy = step
float4 VSFull(uint id : SV_VertexID) : SV_Position { return float4(id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1); }
float4 Blur(float4 pos : SV_Position) : SV_Target {
    float2 at = pos.xy / res; float3 c = 0; float n = 0;
    [loop] for (int k = -14; k <= 14; k++) { float g = exp(-k * k / 72.0); c += T.SampleLevel(S, at + rect.xy * k, uv.x).rgb * g; n += g; }
    return float4(c / n, 1);
}
