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
   // kind 0 = picture or colour, 1 = text (tint, shaped by the picture's alpha), 2 = shadow, 3 = picture with its own alpha, 4 = border only, 5 = mirror image on the floor, soft = how far it reaches
};
struct V { float4 pos : SV_Position; float2 px : TEXCOORD0; };

V VS(uint id : SV_VertexID) {
    float2 c = float2(id & 1, id >> 1), m = kind == 2 ? soft : 1;
    V o; o.px = rect.xy - m + c * (rect.zw + 2 * m);
    float3 p = float3(o.px, 1); o.pos = float4(dot(p, toX.xyz), dot(p, toY.xyz), 0, dot(p, toW.xyz)); o.pos.z = layer * o.pos.w; return o;
}
float box(float2 p, float4 r, float rad) { float2 h = r.zw * 0.5, q = abs(p - r.xy - h) - h + rad; return length(max(q, 0)) + min(max(q.x, q.y), 0) - rad; }

float4 PS(V i) : SV_Target {
    float2 gx = ddx(i.px), gy = ddy(i.px); float px = max(length(gx), length(gy));    // size of a screen pixel here
    float inside = saturate(0.5 - box(i.px, clip, clipRadius)), d = box(i.px, rect, radius) / px;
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
