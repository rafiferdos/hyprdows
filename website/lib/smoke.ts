// The author's portrait: the smoke behind them drifts, and a new light spreads out from behind them. matte.webp keeps the person's own pixels still.
const VERTEX = "attribute vec2 p;varying vec2 v;void main(){v=vec2(p.x,-p.y)*.5+.5;gl_Position=vec4(p,0,1);}";
const FRAGMENT = `precision highp float;
varying vec2 v; uniform sampler2D a,b,m; uniform float t,k;
float h(vec2 p){p=fract(p*vec2(123.34,345.45));p+=dot(p,p+34.345);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+1.),f.x),f.y);}
float smoke(vec2 p){return n(p)*.55+n(p*2.1+7.)*.28+n(p*4.3+3.)*.17;}
void main(){
  float free=1.-texture2D(m,v).r;
  vec2 q=v*3.2+vec2(0.,t*.16);
  float n1=smoke(q+vec2(t*.05,0.)),n2=smoke(q.yx+vec2(5.2,-t*.07));
  vec2 at=v+(vec2(n1,n2)-.5)*.24*free*free;
  at=mix(at,v,smoothstep(.8,.96,texture2D(m,at).r)); // never bring a piece of the person into the smoke
  float d=distance(v,vec2(.5,.52))+(n1-.5)*.42;
  float front=-.25+k*1.55, old=smoothstep(front-.02,front+.22,d);
  vec3 A=texture2D(a,at).rgb,B=texture2D(b,at).rgb,c=mix(B,A,old);
  c+=B*old*(1.-old)*2.2*free;                      // the edge of the new light
  c*=1.+(smoke(v*2.4-vec2(t*.11,t*.05))-.45)*1.1*free; // thicker here, thinner there
  gl_FragColor=vec4(c,1);
}`;

export type Smoke = { show: (url: string) => Promise<void>; run: (on: boolean) => void; free: () => void };

/** Null when the browser has no WebGL: the plain photo stays. */
export function smoke(canvas: HTMLCanvasElement, matte: string): Smoke | null {
  const gl = canvas.getContext("webgl", { alpha: false, antialias: false, powerPreference: "low-power" });
  if (!gl) return null;
  const program = gl.createProgram();
  for (const [kind, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
    const s = gl.createShader(kind)!;
    gl.shaderSource(s, source);
    gl.compileShader(s);
    gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.bindAttribLocation(program, 0, "p");
  gl.vertexAttribPointer(gl.getAttribLocation(program, "p"), 2, gl.FLOAT, false, 0, 0);
  const at = (n: string) => gl.getUniformLocation(program, n);
  const T = at("t");
  const K = at("k");
  ["a", "b", "m"].forEach((n, i) => gl.uniform1i(at(n), i));

  const loaded = new Map<string, Promise<WebGLTexture>>();
  function texture(url: string) {
    const known = loaded.get(url);
    if (known) return known;
    const p = (async () => {
      const image = new Image();
      image.src = url;
      await image.decode();
      const x = gl!.createTexture();
      gl!.activeTexture(gl!.TEXTURE3);
      gl!.bindTexture(gl!.TEXTURE_2D, x);
      gl!.texImage2D(gl!.TEXTURE_2D, 0, gl!.RGB, gl!.RGB, gl!.UNSIGNED_BYTE, image);
      for (const w of [gl!.TEXTURE_WRAP_S, gl!.TEXTURE_WRAP_T]) gl!.texParameteri(gl!.TEXTURE_2D, w, gl!.CLAMP_TO_EDGE);
      gl!.texParameteri(gl!.TEXTURE_2D, gl!.TEXTURE_MIN_FILTER, gl!.LINEAR);
      return x;
    })();
    loaded.set(url, p);
    p.catch(() => loaded.delete(url));
    return p;
  }

  let from: WebGLTexture | null = null;
  let to: WebGLTexture | null = null;
  let mask: WebGLTexture | null = null;
  let k = 1; // how far the new light has come
  let time = 0;
  let last = 0;
  let id = 0;
  let moving = false;

  function draw(now: number) {
    const step = Math.min(0.05, (now - last) / 1000);
    last = now;
    if (moving) time += step;
    k = Math.min(1, k + step / 1.9);
    [from, to, mask].forEach((x, i) => {
      gl!.activeTexture(gl!.TEXTURE0 + i);
      gl!.bindTexture(gl!.TEXTURE_2D, x);
    });
    gl!.uniform1f(T, time);
    gl!.uniform1f(K, k * k * (3 - 2 * k));
    gl!.drawArrays(gl!.TRIANGLES, 0, 3);
    id = moving || k < 1 ? requestAnimationFrame(draw) : 0;
  }
  function wake() {
    if (id || !to) return;
    last = performance.now();
    id = requestAnimationFrame(draw);
  }

  return {
    async show(url) {
      const next = await texture(url);
      mask ??= await texture(matte);
      if (next === to) return;
      from = to ?? next;
      to = next;
      k = 0;
      wake();
    },
    run(on) {
      moving = on;
      wake();
    },
    free() {
      cancelAnimationFrame(id);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
}
