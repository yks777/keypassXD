/* ASCII Field — fundo de caracteres WebGL2: camada base estática sutil sempre
   visível (uBase) + trail que intensifica onde o cursor passou.
   Equivalente vanilla do componente React "AsciiField":
   mesmos shaders, paint trail (ScreenPaint) e defaults, sem dependências,
   sem build — compatível com a CSP 'self' e com o funcionamento offline.
   Diferenças em relação ao original React:
   - cores padrão monocromáticas derivadas de --kpx-text-* (tema único
     escuro), em vez do roxo/azul do demo;
   - fonte padrão resolvida de --kpx-mono (JetBrains Mono local), não Google Fonts;
   - montagem manual via mountAsciiField() com destroy() explícito, pois as
     telas são re-renderizadas com innerHTML e não há cleanup do framework. */

const INTRO = 2.4;
const IDLE_AFTER = 1800;

const VERT = `#version 300 es
in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}
`;

const head = `#version 300 es
precision highp float;
in vec2 vUv;
out vec4 o;
`;

/* The trail is Lusion's ScreenPaint, the same as Fluid Type's (see library/SCREEN-PAINT.md): a quarter-size paint
   texture that remembers where the pointer went and how fast, pushed along its own flow by a blurred copy. */
const COPY = `${head}
uniform sampler2D uTexture;
void main() { o = texture(uTexture, vUv); }`;

const BLUR = `${head}
uniform sampler2D uTexture;
uniform vec2 uDelta;
void main() {
  vec4 c = texture(uTexture, vUv) * 0.1633;
  vec2 d = uDelta;
  c += (texture(uTexture, vUv - d) + texture(uTexture, vUv + d)) * 0.1531; d += uDelta;
  c += (texture(uTexture, vUv - d) + texture(uTexture, vUv + d)) * 0.12245; d += uDelta;
  c += (texture(uTexture, vUv - d) + texture(uTexture, vUv + d)) * 0.0918; d += uDelta;
  c += (texture(uTexture, vUv - d) + texture(uTexture, vUv + d)) * 0.051;
  o = c;
}`;

const PAINT = `${head}
uniform sampler2D uLow, uPrev;
uniform vec2 uTexel;
uniform vec4 uFrom, uTo; // xy: pixels, z: radius, w: weight
uniform float uPush;
uniform vec3 uFade; // velocity, weight 1, weight 2
uniform vec2 uVel;
vec2 segment(vec2 p, vec2 a, vec2 b) {
  vec2 pa = p - a, ba = b - a;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
  return vec2(length(pa - ba * h), h);
}
void main() {
  vec2 s = segment(gl_FragCoord.xy, uFrom.xy, uTo.xy);
  vec2 rw = mix(uFrom.zw, uTo.zw, s.y);
  float d = (1.0 - smoothstep(-0.01, max(rw.x, 1e-4), s.x)) * step(1e-4, rw.x);
  vec2 push = (0.5 - texture(uLow, vUv).xy) * uPush;
  vec4 data = texture(uPrev, vUv + push * uTexel);
  data.xy -= 0.5;
  vec4 delta = (uFade.xxyz - 1.0) * data;
  delta += vec4(uVel * d, rw.yy * d);
  delta.zw = sign(delta.zw) * max(vec2(0.004), abs(delta.zw));
  data += delta;
  data.xy += 0.5;
  o = clamp(data, 0.0, 1.0);
}`;

/* The characters: wherever the trail is, a slowly drifting light shows through as text. */
const FRAG = `#version 300 es
precision highp float;
uniform vec2 uRes;
uniform vec2 uCell;
uniform float uTime;
uniform float uBase;
uniform sampler2D uPaint;
uniform sampler2D uLow;
uniform sampler2D uAtlas;
uniform float uCount;
uniform vec3 uC0;
uniform vec3 uC1;
uniform vec3 uC2;
out vec4 outColor;

float hash(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
float fbm(vec2 p) {
  float v = 0.0, a = 0.5;
  for (int i = 0; i < 4; i++) { v += a * noise(p); p *= 2.02; a *= 0.5; }
  return v;
}

void main() {
  // The grid starts at the top left, like text.
  vec2 fc = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y);
  vec2 cell = floor(fc / uCell);
  vec2 local = fract(fc / uCell);
  vec2 centre = (cell + 0.5) * uCell / uRes;
  vec2 uv = vec2(centre.x, 1.0 - centre.y);

  // How much trail is here, from the sharp paint; its flow, from the blurred copy so it reads as soft bands.
  vec4 paint = texture(uPaint, uv);
  float weight = (paint.z + paint.w) * 0.5;
  float reveal = smoothstep(0.003, 0.05, weight);
  /* Camada base: sem trail o campo continua visivel, apenas mais fraco. */
  float vis = max(reveal, uBase);
  if (vis < 0.015) discard;
  vec4 low = texture(uLow, uv);
  vec2 flow = (0.5 - low.xy) * 2.0 * (low.z + low.w) * 0.5;
  float age = clamp(low.z - low.w, 0.0, 1.0);

  vec2 q = (centre - flow * vec2(0.08, -0.08)) * vec2(uRes.x / uRes.y, 1.0) * 2.6;
  float light = fbm(q + vec2(uTime * 0.04, -uTime * 0.03) + age * 0.8 + fbm(q * 1.4 - uTime * 0.02));
  light = smoothstep(0.2, 0.85, light);

  float tick = floor(uTime * 1.5 + hash(cell) * 7.0);
  float jitter = hash(cell + tick * 17.31) - 0.5;
  float blank = step(hash(cell * 1.7 + tick * 3.13), 0.22);
  float level = clamp(light * 0.8 + reveal * 0.35 + jitter * 0.3, 0.0, 0.999);
  float glyph = texture(uAtlas, vec2((floor(level * uCount) + local.x) / uCount, local.y)).a;

  // The faint colour in the dim cells, the middle one next, the dense one where it's brightest.
  vec3 ink = mix(uC0, uC1, smoothstep(0.2, 0.6, level));
  ink = mix(ink, uC2, smoothstep(0.65, 0.95, level));
  float a = glyph * (1.0 - blank) * vis * (0.22 + 0.5 * light);
  outColor = vec4(ink * a, a);
}
`;

function hexToVec(hex) {
  const h = String(hex || "").replace("#", "").trim();
  const n = parseInt(h.length === 3 ? [...h].map((c) => c + c).join("") : h, 16) || 0;
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

function cssVar(name) {
  try {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  } catch {
    return "";
  }
}

/* Monocromático (tema único escuro): faintest -> densest segue
   --kpx-text-disabled -> --kpx-text-secondary -> --kpx-text-primary. */
export function resolveThemeColors() {
  return [
    cssVar("--kpx-text-disabled") || "#555555",
    cssVar("--kpx-text-secondary") || "#a0a0a0",
    cssVar("--kpx-text-primary") || "#ebebeb",
  ];
}

function resolveFont(explicit) {
  if (explicit) return explicit;
  return cssVar("--kpx-mono") || "ui-monospace, SFMono-Regular, Menlo, monospace";
}

const noop = { destroy() {} };

/* Fallback estático 2D (sem WebGL2 ou com reduced-motion): grade ASCII fraca
   redesenhada em resize — o fundo nunca fica vazio nem animado, e não
   congela com a geometria antiga ao redimensionar a janela. */
function drawStaticAscii(canvas, characters, font, baseAlpha = 0.4) {
  try {
    const w = canvas.clientWidth || window.innerWidth || 1280;
    const h = canvas.clientHeight || window.innerHeight || 800;
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    canvas.width = Math.round(w * dpr);
    canvas.height = Math.round(h * dpr);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.scale(dpr, dpr);
    const cw = 11;
    const ch = 17;
    ctx.font = `500 11px ${font}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const cols = Math.ceil(w / cw);
    const rows = Math.ceil(h / ch);
    for (let y = 0; y < rows; y++) {
      for (let x = 0; x < cols; x++) {
        const n = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
        const r = n - Math.floor(n);
        const wave = 0.5 + 0.5 * Math.sin(x * 0.05 + y * 0.11) * Math.cos(y * 0.07 - x * 0.03);
        if (r > 0.35 + wave * 0.4) continue;
        const glyph = characters[Math.floor(r * characters.length) % characters.length];
        if (glyph === " ") continue;
        const a = 0.05 * baseAlpha * (0.4 + wave) + 0.015;
        ctx.fillStyle = `rgba(235, 235, 235, ${a.toFixed(3)})`;
        ctx.fillText(glyph, x * cw + cw / 2, y * ch + ch / 2);
      }
    }
  } catch {
    /* fundo transparente é aceitável se até o 2D falhar */
  }
}

/**
 * A background of characters, faint everywhere by default (uBase) and brighter where the cursor has just been. Moving the mouse paints a trail
 * that flows and fades like liquid (Lusion's ScreenPaint, the same trail as Fluid Type), and wherever the trail is,
 * a slowly drifting light shows through as text. When the mouse is still, or there isn't one, a slow invisible
 * cursor wanders the field instead, easing in and out. It pauses off screen and once the trail has faded.
 * Hidden with reduced motion or without WebGL 2.
 *
 * opts: { colors?: [string, string, string] (fixas; sem ela, monocromático
 *         derivado dos tokens --kpx-text-*), characters?, cell?, wander?,
 *         sweep?, font? }
 * Retorna { destroy } — chamar destroy() libera GL, listeners e observers.
 */
export function createAsciiField(canvas, opts = {}) {
  if (!canvas) return noop;
  const {
    characters = " .:-+x*#%@",
    cell = 10,
    wander = true,
    sweep = true,
    base = 0.38,
  } = opts;
  const font = resolveFont(opts.font);
  const fixedColors = opts.colors || null;
  // Fallback sem WebGL2/reduced-motion: desenha a grade 2D e redesenha em
  // resize (debounce) e quando a fonte mono local terminar de carregar.
  const staticFallback = () => {
    drawStaticAscii(canvas, characters, font, base);
    let timer = 0;
    const redraw = () => {
      clearTimeout(timer);
      timer = setTimeout(() => drawStaticAscii(canvas, characters, font, base), 120);
    };
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(redraw) : null;
    ro?.observe(canvas);
    document.fonts?.ready.then(() => drawStaticAscii(canvas, characters, font, base));
    return {
      destroy() {
        clearTimeout(timer);
        ro?.disconnect();
      },
    };
  };
  if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
    return staticFallback();
  }
  const gl = canvas.getContext("webgl2", { premultipliedAlpha: true, antialias: false });
  if (!gl || gl.isContextLost() || !gl.getExtension("EXT_color_buffer_float")) {
    return staticFallback();
  }

  const compile = (type, src) => {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    return sh;
  };
  const vs = compile(gl.VERTEX_SHADER, VERT);
  const shaders = [vs];
  const program = (src) => {
    const fs = compile(gl.FRAGMENT_SHADER, src);
    shaders.push(fs);
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.bindAttribLocation(prog, 0, "aPos");
    gl.linkProgram(prog);
    const u = {};
    const n = gl.getProgramParameter(prog, gl.ACTIVE_UNIFORMS);
    for (let k = 0; k < n; k++) {
      const name = gl.getActiveUniform(prog, k).name;
      u[name] = gl.getUniformLocation(prog, name);
    }
    return { p: prog, u };
  };
  const P = { copy: program(COPY), blur: program(BLUR), paint: program(PAINT), text: program(FRAG) };

  const applyColors = () => {
    const [c0, c1, c2] = fixedColors || resolveThemeColors();
    gl.useProgram(P.text.p);
    gl.uniform1f(P.text.u.uCount, characters.length);
    gl.uniform1f(P.text.u.uBase, base);
    gl.uniform3f(P.text.u.uC0, ...hexToVec(c0));
    gl.uniform3f(P.text.u.uC1, ...hexToVec(c1));
    gl.uniform3f(P.text.u.uC2, ...hexToVec(c2));
  };

  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

  applyColors();

  const made = [];
  // Paint targets start still: velocity 0.5, no weight.
  const target = (w, h) => {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null);
    const fbo = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.viewport(0, 0, w, h);
    gl.clearColor(0.5, 0.5, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    const t = { tex, fbo, w, h };
    made.push(t);
    return t;
  };
  const freeTargets = () => {
    made.forEach((t) => {
      gl.deleteTexture(t.tex);
      gl.deleteFramebuffer(t.fbo);
    });
    made.length = 0;
  };
  const draw = (dest) => {
    if (dest) {
      gl.viewport(0, 0, dest.w, dest.h);
      gl.bindFramebuffer(gl.FRAMEBUFFER, dest.fbo);
    } else {
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  const bind = (unit, tex) => {
    gl.activeTexture(gl.TEXTURE0 + unit);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    return unit;
  };

  const atlas = gl.createTexture();
  let W = 1;
  let H = 1;
  let curr = null;
  let prevT = null;
  let low = null;
  let lowTmp = null;

  const resize = () => {
    W = Math.max(1, canvas.clientWidth);
    H = Math.max(1, canvas.clientHeight);
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    gl.useProgram(P.text.p);
    gl.uniform2f(P.text.u.uRes, canvas.width, canvas.height);
    gl.uniform2f(P.text.u.uCell, cell * dpr, cell * 1.6 * dpr);
    // The characters, white on clear, one per cell; the shader colours them.
    const cw = Math.round(cell * dpr * 2);
    const ch = Math.round(cell * 1.6 * dpr * 2);
    const strip = document.createElement("canvas");
    strip.width = cw * characters.length;
    strip.height = ch;
    const sctx = strip.getContext("2d");
    sctx.fillStyle = "#fff";
    sctx.font = `500 ${ch * 0.62}px ${font}`;
    sctx.textAlign = "center";
    sctx.textBaseline = "middle";
    [...characters].forEach((c, k) => sctx.fillText(c, k * cw + cw / 2, ch / 2));
    gl.bindTexture(gl.TEXTURE_2D, atlas);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, strip);
    // The paint at a quarter of the size, its blurred copy at an eighth.
    freeTargets();
    curr = target(Math.max(16, Math.round(W / 4)), Math.max(16, Math.round(H / 4)));
    prevT = target(curr.w, curr.h);
    low = target(Math.max(8, Math.round(W / 8)), Math.max(8, Math.round(H / 8)));
    lowTmp = target(low.w, low.h);
    vel[0] = vel[1] = 0;
    lifted = true;
  };

  // The brush, in CSS pixels from the canvas's corner: the real pointer, the opening sweep or the wandering cursor.
  const brush = { x: 0, y: 0, px: 0, py: 0 };
  const from = [0, 0, 0, 0];
  const to = [0, 0, 0, 0];
  const vel = [0, 0];
  let lifted = true;
  let idle = 0;
  let source = "";

  // One step of the paint, as in Fluid Type: the brush grows with speed, the trail fades faster once it rests, and a
  // blurred copy steers the next step. `least` is a smallest radius and `linger` stretches the fades (Fluid Type's
  // linger), both for the slow sweep and wander; the real pointer uses the original settings.
  const step = (dt, down, least, linger) => {
    if (!curr || !prevT || !low || !lowTmp) return;
    const f = dt * 60;
    const moved = Math.hypot(brush.x - brush.px, brush.y - brush.py);
    idle = moved > 0.5 ? 0 : idle + dt;
    let radius = down ? Math.max(70 * Math.min(moved / 90, 1), least) : 0;
    radius = (radius / H) * curr.h;
    const fade = Math.min(Math.max((idle - 0.25) * 2, 0), 1);
    const keep = 1 / linger;
    from[0] = to[0];
    from[1] = to[1];
    from[2] = to[2];
    from[3] = to[3];
    to[0] = (brush.x / W) * curr.w;
    to[1] = (1 - brush.y / H) * curr.h;
    to[2] = radius;
    to[3] = 1;
    if (lifted && down) {
      // A fresh stroke starts where the brush is, not where it was last.
      from[0] = to[0];
      from[1] = to[1];
      from[2] = to[2];
      from[3] = to[3];
      lifted = false;
    }
    if (!down) lifted = true;
    const damp = Math.pow(0.8, f);
    vel[0] = vel[0] * damp + (to[0] - from[0]) * dt * 0.8;
    vel[1] = vel[1] * damp + (to[1] - from[1]) * dt * 0.8;
    brush.px = brush.x;
    brush.py = brush.y;

    const tmp = curr;
    curr = prevT;
    prevT = tmp;
    gl.disable(gl.BLEND);
    gl.useProgram(P.paint.p);
    const u = P.paint.u;
    gl.uniform1i(u.uPrev, bind(0, prevT.tex));
    gl.uniform1i(u.uLow, bind(1, low.tex));
    gl.uniform2f(u.uTexel, 1 / curr.w, 1 / curr.h);
    gl.uniform4f(u.uFrom, from[0], from[1], from[2], from[3]);
    gl.uniform4f(u.uTo, to[0], to[1], to[2], to[3]);
    gl.uniform1f(u.uPush, 22);
    gl.uniform3f(u.uFade, Math.pow(0.96 - fade * 0.06, f), Math.pow(0.92 - fade * 0.1, f * keep), Math.pow(0.75 - fade * 0.1, f * keep));
    gl.uniform2f(u.uVel, vel[0], vel[1]);
    draw(curr);
    gl.useProgram(P.copy.p);
    gl.uniform1i(P.copy.u.uTexture, bind(0, curr.tex));
    draw(low);
    gl.useProgram(P.blur.p);
    for (let k = 0; k < 2; k++) {
      gl.uniform1i(P.blur.u.uTexture, bind(0, low.tex));
      gl.uniform2f(P.blur.u.uDelta, 1 / low.w, 0);
      draw(lowTmp);
      gl.uniform1i(P.blur.u.uTexture, bind(0, lowTmp.tex));
      gl.uniform2f(P.blur.u.uDelta, 0, 1 / low.h);
      draw(low);
    }
  };

  const show = (t) => {
    if (!curr || !low) return;
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.enable(gl.BLEND);
    gl.useProgram(P.text.p);
    gl.uniform1f(P.text.u.uTime, t);
    gl.uniform1i(P.text.u.uPaint, bind(0, curr.tex));
    gl.uniform1i(P.text.u.uLow, bind(1, low.tex));
    gl.uniform1i(P.text.u.uAtlas, bind(2, atlas));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };

  let dead = false;
  resize();
  document.fonts?.ready.then(() => !dead && resize());
  const ro = new ResizeObserver(() => {
    resize();
    wake();
  });
  ro.observe(canvas);

  const pointer = { x: 0, y: 0, on: false, movedAt: -Infinity };
  const move = (e) => {
    if (e.pointerType !== "mouse") return;
    const r = canvas.getBoundingClientRect();
    pointer.x = e.clientX - r.left;
    pointer.y = e.clientY - r.top;
    pointer.on = pointer.x >= 0 && pointer.y >= 0 && pointer.x <= r.width && pointer.y <= r.height;
    pointer.movedAt = performance.now();
    if (pointer.on) wake();
  };
  // Leaving lifts the brush, so coming back in elsewhere doesn't draw a line across.
  const leave = () => (pointer.on = false);
  window.addEventListener("pointermove", move, { passive: true });
  document.addEventListener("pointerleave", leave);

  const auto = { level: 0 };
  let raf = 0;
  let running = false;
  let visible = false;
  let busyUntil = 0;
  let last = performance.now();
  let start = -1;
  const frame = (now) => {
    const dt = Math.min(1 / 20, Math.max(1 / 240, (now - last) / 1000));
    last = now;
    if (start < 0) start = now;
    const t = (now - start) / 1000;

    // Which brush is down this frame.
    let down = false;
    let least = 0;
    let linger = 1;
    let next = "";
    const active = pointer.on && now - pointer.movedAt < IDLE_AFTER;
    if (active) {
      brush.x = pointer.x;
      brush.y = pointer.y;
      down = true;
      next = "mouse";
    } else if (sweep && t < INTRO) {
      // The entrance: one sweep of characters crosses from left to right.
      const k = t / INTRO;
      const e = 1 - (1 - k) ** 2;
      brush.x = W * (-0.1 + 1.2 * e);
      brush.y = H * (0.42 + 0.1 * Math.sin(k * Math.PI * 2));
      down = t > 0.05;
      least = 40;
      linger = 3;
      next = "sweep";
    } else if (wander) {
      // A slow invisible cursor takes over while the real one is still, fading in and out gently.
      auto.level += ((now - pointer.movedAt > IDLE_AFTER ? 1 : 0) - auto.level) * (1 - Math.exp(-dt * 0.8));
      const tw = t * 2.2;
      brush.x = W * (0.5 + 0.42 * Math.sin(tw * 0.21) * Math.cos(tw * 0.07));
      brush.y = H * (0.5 + 0.34 * Math.sin(tw * 0.29 + 1.3));
      down = auto.level > 0.05;
      least = 34 * auto.level;
      linger = 3;
      next = "wander";
    }
    // The real pointer takes over at once; the wander eases back in after it has rested.
    if (active) auto.level = 0;
    if (next !== source) {
      // A new source lifts the brush and puts it down where it is.
      lifted = true;
      brush.px = brush.x;
      brush.py = brush.y;
      source = next;
    }
    if (down) busyUntil = now + 3000;

    // The trail steps until it has faded, then the field clears and the loop stops.
    if (now < busyUntil) {
      step(dt, down, least, linger);
      show(t);
    } else {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    }
    if (visible && (now < busyUntil || (wander && !active) || (sweep && t < INTRO))) raf = requestAnimationFrame(frame);
    else running = false;
  };
  const wake = () => {
    if (running || !visible || dead) return;
    running = true;
    last = performance.now();
    raf = requestAnimationFrame(frame);
  };
  // Off screen the loop stops altogether; coming back starts it again.
  const io = new IntersectionObserver(([e]) => {
    visible = e.isIntersecting;
    if (visible) wake();
    else {
      cancelAnimationFrame(raf);
      running = false;
    }
  });
  io.observe(canvas);

  return {
    destroy() {
      dead = true;
      cancelAnimationFrame(raf);
      ro.disconnect();
      io.disconnect();
      window.removeEventListener("pointermove", move);
      document.removeEventListener("pointerleave", leave);
      // Free what we made, but keep the context: a remount may hand the same canvas back.
      freeTargets();
      gl.deleteTexture(atlas);
      gl.deleteBuffer(buf);
      gl.deleteVertexArray(vao);
      Object.values(P).forEach((prog) => gl.deleteProgram(prog.p));
      shaders.forEach((sh) => gl.deleteShader(sh));
    },
  };
}

/* Insere o fundo como canvas fixed atrás de tudo, uma única vez.
   Re-montar retorna a instância existente (nunca um segundo contexto GL).
   Uso: const campo = mountAsciiField(); ... campo.destroy() remove o canvas. */
export function mountAsciiField(opts = {}) {
  const existing = document.querySelector("canvas.ascii-field");
  if (existing?._asciiField) return existing._asciiField;
  const canvas = document.createElement("canvas");
  canvas.className = "ascii-field";
  canvas.setAttribute("aria-hidden", "true");
  document.body.prepend(canvas);
  const instance = createAsciiField(canvas, opts);
  const destroy = instance.destroy.bind(instance);
  const wrapped = {
    destroy() {
      destroy();
      canvas.remove();
      if (canvas._asciiField === wrapped) delete canvas._asciiField;
    },
  };
  canvas._asciiField = wrapped;
  return wrapped;
}
