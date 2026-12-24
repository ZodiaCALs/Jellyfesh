// Jellyfesh v0.1.1 "Refrain" promo: the ribbons. Satin bands, the five lines of a staff and the
// five tentacles of the app's icon, drawn with WebGL 2 in the page, so they share one camera with
// the screens (stage.js) and every frame is a pure function of its time.
//
// A frame has two steps. First the light: for each of many directions (points of a soft box, and
// the whole sky) a small shadow map says what each part of each ribbon sees, and the sum goes into
// a texture laid along the ribbons. Then the picture: the mean of a few passes, each moved a
// little within the pixel (clean edges), across the lens (depth of field) and through the
// shutter's time (motion blur). Nothing is random: the offsets come from low-discrepancy
// sequences, so the same frame always comes out the same.
(() => {
  'use strict';

  const J = 20; // Points around a ribbon's cross-section.
  const SHADOW = 512;
  const LS = 128; // The light texture: along a ribbon, and across each of its two sides.
  const LQ = 6;

  /** The i-th point of the van der Corput sequence in base b. */
  function radical(i, b) {
    let f = 1;
    let r = 0;
    while (i > 0) {
      f /= b;
      r += f * (i % b);
      i = Math.floor(i / b);
    }
    return r;
  }
  /** A disc sample from two numbers in 0…1. */
  function disc(u, v) {
    const r = Math.sqrt(u);
    const a = 2 * Math.PI * v;
    return [r * Math.cos(a), r * Math.sin(a)];
  }
  const norm = (v) => {
    const l = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  };
  const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

  // The cross-section: a flat band with round edges. (m, ex, ey): the point is at m times the
  // half width (less the edge's radius) across, plus the edge circle's (ex, ey).
  const SECTION = (() => {
    const out = [];
    const flat = 6;
    const edge = 4;
    for (let i = 0; i < flat; i++) out.push([-1 + (2 * i) / (flat - 1), 0, 1]);
    for (let i = 1; i <= edge; i++) {
      const a = Math.PI / 2 - (Math.PI * i) / (edge + 1);
      out.push([1, Math.cos(a), Math.sin(a)]);
    }
    for (let i = 0; i < flat; i++) out.push([1 - (2 * i) / (flat - 1), 0, -1]);
    for (let i = 1; i <= edge; i++) {
      const a = -Math.PI / 2 - (Math.PI * i) / (edge + 1);
      out.push([-1, Math.cos(a), Math.sin(a)]);
    }
    return out;
  })();

  const FRAME = `
uniform sampler2D uP;   // xyz: the centre line; w: the half width
uniform sampler2D uA;   // xyz: the direction across; w: half the thickness
uniform int uSamples;
void frame(int k, int row, out vec4 c, out vec4 a, out vec3 A, out vec3 B) {
  c = texelFetch(uP, ivec2(k, row), 0);
  a = texelFetch(uA, ivec2(k, row), 0);
  vec3 before = texelFetch(uP, ivec2(max(k - 1, 0), row), 0).xyz;
  vec3 after = texelFetch(uP, ivec2(min(k + 1, uSamples - 1), row), 0).xyz;
  vec3 T = normalize(after - before + vec3(1e-6, 0.0, 0.0));
  A = normalize(a.xyz - T * dot(a.xyz, T));
  B = cross(T, A);
}`;

  // The shadow casters: each ribbon as a plain strip, no thicker than a sheet.
  const VS_SHADOW = `#version 300 es
precision highp float;
precision highp sampler2D;
${FRAME}
uniform mat4 uLight;
void main() {
  vec4 c, a; vec3 A, B;
  int k = min((gl_VertexID / 2) * 2, uSamples - 1);
  frame(k, gl_InstanceID, c, a, A, B);
  gl_Position = uLight * vec4(c.xyz + A * c.w * (gl_VertexID % 2 == 0 ? -1.0 : 1.0), 1.0);
}`;
  const FS_NONE = `#version 300 es
precision mediump float;
void main() {}`;

  const VS_FULL = `#version 300 es
void main() { vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0); gl_Position = vec4(p, 0.0, 1.0); }`;

  // One light direction's part: rgb, the light that arrives from the sky (and through the sheet);
  // a, how much of the soft box is seen.
  const FS_LIGHT = `#version 300 es
precision highp float;
precision highp sampler2D;
precision highp sampler2DShadow;
${FRAME}
uniform highp sampler2DShadow uMap;
uniform mat4 uLight;
uniform vec3 uDir; uniform vec3 uColor; uniform float uKey; uniform vec4 uMat[12];
out vec4 o;
float seen(vec3 p) {
  vec3 c = (uLight * vec4(p, 1.0)).xyz * 0.5 + 0.5;
  if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0 || c.z > 1.0) return 1.0;
  float e = 1.5 / ${SHADOW}.0;
  return 0.25 * (texture(uMap, vec3(c.xy + vec2(e, 0.4 * e), c.z)) + texture(uMap, vec3(c.xy + vec2(-0.4 * e, e), c.z))
               + texture(uMap, vec3(c.xy + vec2(-e, -0.4 * e), c.z)) + texture(uMap, vec3(c.xy + vec2(0.4 * e, -e), c.z)));
}
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  int row = px.y / ${2 * LQ};
  int q = px.y - row * ${2 * LQ};
  float side = q < ${LQ} ? 1.0 : -1.0;
  float m = -1.0 + 2.0 * float(q % ${LQ}) / ${LQ - 1}.0;
  int k = int(float(px.x) / ${LS - 1}.0 * float(uSamples - 1) + 0.5);
  vec4 c, a; vec3 A, B;
  frame(k, row, c, a, A, B);
  vec3 N = normalize(A * (0.16 * m) + B * side);
  vec3 P = c.xyz + A * c.w * m * 0.94;
  float n = dot(N, uDir);
  float v = seen(P + N * sign(n) * 0.06);
  o = uKey > 0.5 ? vec4(0.0, 0.0, 0.0, v * uKey) : vec4(uColor * v * (max(n, 0.0) + uMat[row].y * max(-n, 0.0)), 0.0);
}`;

  const VS = `#version 300 es
precision highp float;
precision highp sampler2D;
layout(location = 0) in vec2 aKJ;
${FRAME}
uniform vec3 uSection[${J}];
uniform mat4 uView;
uniform vec4 uProj;     // x, y scale; near; far
uniform vec4 uLens;     // lens offset x, y; focus distance
uniform vec4 uJitter;   // clip offset x, y; the principal point's shift
centroid out vec3 vP; centroid out vec3 vN; centroid out vec3 vSt; flat out int vRow;
void main() {
  int row = gl_InstanceID;
  int k = int(aKJ.x + 0.5);
  vec4 c, a; vec3 A, B;
  frame(k, row, c, a, A, B);
  vec3 s = uSection[int(aKJ.y + 0.5)];
  float r = min(a.w, c.w);
  vP = c.xyz + A * (s.x * (c.w - r) + s.y * r) + B * (s.z * r);
  // A slight crown across the band, so light travels over it as over cloth.
  vN = normalize(A * (s.y + 0.16 * s.x * (1.0 - abs(s.y))) + B * s.z);
  vSt = vec3(float(k) / float(uSamples - 1), s.x, s.z);
  vRow = row;
  vec4 v = uView * vec4(vP, 1.0);
  v.xy += uLens.xy * (-v.z / uLens.z - 1.0);
  float w = -v.z;
  float n = uProj.z;
  float f = uProj.w;
  gl_Position = vec4(v.x * uProj.x + (uJitter.x + uJitter.z) * w, v.y * uProj.y + (uJitter.y + uJitter.w) * w,
                     (f + n) / (n - f) * v.z + 2.0 * f * n / (n - f), w);
}`;

  const FS = `#version 300 es
precision highp float;
precision highp sampler2D;
// Centroid: at an edge seen almost end-on, a value read outside the triangle can be anything.
centroid in vec3 vP; centroid in vec3 vN; centroid in vec3 vSt; flat in int vRow;
uniform vec3 uEye;
uniform vec3 uColA[12];
uniform vec3 uColB[12];
uniform vec3 uColC[12];        // the colour of the shade
uniform vec4 uMat[12];         // gloss, light through, opacity, unused
uniform sampler2D uLit;
uniform float uRows;
uniform vec3 uKeyMid; uniform vec3 uKeyCol;
uniform vec3 uFillMid; uniform vec3 uFillCol;
uniform vec3 uTop; uniform vec3 uLow;
out vec4 o;
vec3 sky(vec3 d) { return mix(uLow, uTop, smoothstep(-0.5, 0.9, d.y)); }
vec4 lit(float side) {
  float x = (vSt.x * ${LS - 1}.0 + 0.5) / ${LS}.0;
  float y = float(vRow) * ${2 * LQ}.0 + side * ${LQ}.0 + (vSt.y * 0.5 + 0.5) * ${LQ - 1}.0 + 0.5;
  return texture(uLit, vec2(x, y / (uRows * ${2 * LQ}.0)));
}
void main() {
  vec3 V = normalize(uEye - vP);
  // Between two sides seen edge-on the normal can shrink to nothing.
  float size = length(vN);
  vec3 N = size > 1e-5 ? vN / size : V;
  if (dot(N, V) < 0.0) N = normalize(N - 1.02 * dot(N, V) * V);
  // Dyed from one colour to the next, along the band and across it.
  vec3 base = mix(uColA[vRow], uColB[vRow], smoothstep(0.02, 0.98, 0.52 * vSt.x + 0.48 * (0.5 + 0.5 * vSt.y)));
  float gloss = uMat[vRow].x;
  float through = uMat[vRow].y;
  vec4 light = mix(lit(1.0), lit(0.0), clamp(0.5 + 0.5 * vSt.z, 0.0, 1.0));
  float nk = dot(N, uKeyMid);
  vec3 sum = light.rgb + uKeyCol * light.a * (max(nk, 0.0) + through * max(-nk, 0.0));
  // Between the folds the light comes off the satin itself, so the shade is a colour of its own
  // and never grey.
  float shade = 1.0 - smoothstep(0.12, 0.92, dot(sum, vec3(0.3333)));
  vec3 dye = mix(base, uColC[vRow], 0.82 * shade);
  vec3 c = dye * (sum * (1.0 - 0.2 * shade) + 0.44 * shade);
  // Satin: the soft box and the fill reflected in a brushed, slightly rough surface.
  vec3 R = reflect(-V, N);
  float nv = clamp(dot(N, V), 0.0, 1.0); // Rounding can take it past 1, and pow() of less than 0 is no number.
  float fres = 0.045 + 0.955 * pow(1.0 - nv, 5.0);
  float key = smoothstep(0.5, 0.995, dot(R, uKeyMid));
  float fill = smoothstep(0.35, 0.99, dot(R, uFillMid));
  float open = 0.3 + 0.7 * light.a;
  vec3 sheen = mix(vec3(1.0), base, 0.3);
  c += gloss * sheen * (0.34 + 0.9 * fres) * key * key * key * uKeyCol * 0.8 * open;
  c += gloss * (0.07 + fres) * fill * uFillCol * 0.5;
  c += fres * sky(R) * 0.55 * open;
  float a = uMat[vRow].z;
  o = vec4(c * a, a);
}`;

  const FS_ADD = `#version 300 es
precision highp float;
uniform sampler2D uSrc; uniform float uWeight; out vec4 o;
void main() { o = texelFetch(uSrc, ivec2(gl_FragCoord.xy), 0) * uWeight; }`;
  // The mean of the passes, through a soft shoulder, to sRGB with a trace of dither.
  const FS_OUT = `#version 300 es
precision highp float;
uniform sampler2D uSrc; uniform float uExposure; uniform float uSat; uniform float uFade; out vec4 o;
float curve(float x) { x *= uExposure; return x < 0.7 ? x : 0.7 + 0.3 * (1.0 - exp(-(x - 0.7) / 0.3)); }
vec3 srgb(vec3 c) { return mix(12.92 * c, 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)); }
float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
void main() {
  vec4 s = texelFetch(uSrc, ivec2(gl_FragCoord.xy), 0);
  if (s.a < 0.0005) { o = vec4(0.0); return; }
  vec3 c = s.rgb / s.a;
  float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
  c = max(mix(vec3(l), c, uSat), 0.0);
  c = srgb(vec3(curve(c.r), curve(c.g), curve(c.b))) + (hash(gl_FragCoord.xy) - 0.5) / 255.0;
  float a = s.a * uFade;
  o = vec4(clamp(c, 0.0, 1.0) * a, a);
}`;

  function program(gl, vs, fs) {
    const p = gl.createProgram();
    for (const [type, src] of [
      [gl.VERTEX_SHADER, vs],
      [gl.FRAGMENT_SHADER, fs],
    ]) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(`ribbons shader: ${gl.getShaderInfoLog(s)}`);
      gl.attachShader(p, s);
    }
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(`ribbons program: ${gl.getProgramInfoLog(p)}`);
    const loc = {};
    const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < n; i++) {
      const name = gl.getActiveUniform(p, i).name.replace(/\[0\]$/, '');
      loc[name] = gl.getUniformLocation(p, name);
    }
    return { p, loc };
  }

  /** An orthographic light matrix looking along -dir at a sphere (centre, radius). */
  function lightMatrix(dir, centre, radius) {
    const f = norm(dir);
    const up = Math.abs(f[1]) > 0.95 ? [1, 0, 0] : [0, 1, 0];
    const r = norm(cross(up, f));
    const u = cross(f, r);
    const s = 1 / radius;
    const d = (a) => -(a[0] * centre[0] + a[1] * centre[1] + a[2] * centre[2]) * s;
    // Column-major; z grows away from the light.
    return new Float32Array([r[0] * s, u[0] * s, -f[0] * s, 0, r[1] * s, u[1] * s, -f[1] * s, 0, r[2] * s, u[2] * s, -f[2] * s, 0, d(r), d(u), (f[0] * centre[0] + f[1] * centre[1] + f[2] * centre[2]) * s, 1]);
  }

  /**
   * A canvas that draws ribbons: `samples` points along each, at most `rows` of them.
   * render(spec): spec.geometry(shift, P, A) writes the centre lines and the directions across for
   * the time `shift` seconds from the frame's (the shutter); spec.view(shift) gives the 4×4 view
   * matrix (column-major) and the eye.
   */
  class Ribbons {
    constructor(canvas, { samples = 160, rows = 8 } = {}) {
      this.canvas = canvas;
      this.samples = samples;
      this.rows = rows;
      const gl = canvas.getContext('webgl2', { antialias: false, alpha: true, premultipliedAlpha: true, preserveDrawingBuffer: true });
      if (!gl) throw new Error('This film needs WebGL 2');
      if (!gl.getExtension('EXT_color_buffer_float')) throw new Error('This film needs float render targets');
      this.gl = gl;
      this.main = program(gl, VS, FS);
      this.shadow = program(gl, VS_SHADOW, FS_NONE);
      this.light = program(gl, VS_FULL, FS_LIGHT);
      this.add = program(gl, VS_FULL, FS_ADD);
      this.out = program(gl, VS_FULL, FS_OUT);
      // The grid: k along, j around.
      const verts = new Float32Array(samples * J * 2);
      for (let k = 0; k < samples; k++)
        for (let j = 0; j < J; j++) {
          verts[(k * J + j) * 2] = k;
          verts[(k * J + j) * 2 + 1] = j;
        }
      const index = new Uint32Array((samples - 1) * J * 6);
      let n = 0;
      for (let k = 0; k < samples - 1; k++)
        for (let j = 0; j < J; j++) {
          const a = k * J + j;
          const b = k * J + ((j + 1) % J);
          index.set([a, b, b + J, a, b + J, a + J], n);
          n += 6;
        }
      this.count = n;
      this.vao = gl.createVertexArray();
      gl.bindVertexArray(this.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, index, gl.STATIC_DRAW);
      gl.bindVertexArray(null);
      this.empty = gl.createVertexArray();
      // The centre lines and the directions across, one row a ribbon.
      this.P = new Float32Array(samples * rows * 4);
      this.A = new Float32Array(samples * rows * 4);
      this.texP = this.texture(gl.RGBA32F, samples, rows, gl.NEAREST);
      this.texA = this.texture(gl.RGBA32F, samples, rows, gl.NEAREST);
      this.lit = this.target(gl.RGBA16F, LS, rows * 2 * LQ, gl.LINEAR);
      // The shadow map.
      const tex = this.texture(gl.DEPTH_COMPONENT24, SHADOW, SHADOW, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, tex, 0);
      gl.drawBuffers([gl.NONE]);
      this.map = { tex, fbo };
      this.section = new Float32Array(SECTION.flat());
      this.pixel = new Uint8Array(4);
      this.w = 0;
      this.resize(canvas.width, canvas.height);
    }

    texture(format, w, h, filter) {
      const { gl } = this;
      const t = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, h);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return t;
    }

    target(format, w, h, filter) {
      const { gl } = this;
      const tex = this.texture(format, w, h, filter);
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      return { tex, fbo };
    }

    resize(w, h) {
      const { gl } = this;
      if (this.w === w && this.h === h) return;
      this.w = w;
      this.h = h;
      this.canvas.width = w;
      this.canvas.height = h;
      for (const t of [this.pass, this.sum])
        if (t) {
          gl.deleteTexture(t.tex);
          gl.deleteFramebuffer(t.fbo);
        }
      if (this.ms) {
        gl.deleteRenderbuffer(this.ms.color);
        gl.deleteRenderbuffer(this.ms.depth);
        gl.deleteFramebuffer(this.ms.fbo);
      }
      this.pass = this.target(gl.RGBA16F, w, h, gl.NEAREST);
      this.sum = this.target(gl.RGBA16F, w, h, gl.NEAREST);
      const fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      const color = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, color);
      gl.renderbufferStorageMultisample(gl.RENDERBUFFER, 4, gl.RGBA16F, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, color);
      const depth = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
      gl.renderbufferStorageMultisample(gl.RENDERBUFFER, 4, gl.DEPTH_COMPONENT24, w, h);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) throw new Error('ribbons: no multisampled float target');
      this.ms = { fbo, color, depth };
    }

    clear() {
      const { gl } = this;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, this.w, this.h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
    }

    upload() {
      const { gl } = this;
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.texP);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, this.samples, this.rows, gl.RGBA, gl.FLOAT, this.P);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.texA);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, this.samples, this.rows, gl.RGBA, gl.FLOAT, this.A);
    }

    /** The first step: what each part of each ribbon sees of the soft box and of the sky. */
    illuminate(spec, keyMid) {
      const { gl } = this;
      const { light } = spec;
      const centre = spec.centre ?? [0, 0, 0];
      const radius = spec.radius ?? 12;
      const keys = spec.keys ?? 10;
      const skies = spec.skies ?? 24;
      const up = Math.abs(keyMid[1]) > 0.95 ? [1, 0, 0] : [0, 1, 0];
      const kr = norm(cross(up, keyMid));
      const ku = cross(keyMid, kr);
      const spread = Math.tan(light.key.spread ?? 0.4);
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.lit.fbo);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.bindVertexArray(this.empty);
      gl.activeTexture(gl.TEXTURE2);
      for (let i = 0; i < keys + skies; i++) {
        const isKey = i < keys;
        let dir;
        let color = [0, 0, 0];
        if (isKey) {
          const [x, y] = disc((i + 0.5) / keys, (i * 0.618034) % 1);
          dir = norm([0, 1, 2].map((a) => keyMid[a] + spread * (x * kr[a] + y * ku[a])));
        } else {
          const n = i - keys;
          const y = 1 - (2 * (n + 0.5)) / skies;
          const r = Math.sqrt(Math.max(0, 1 - y * y));
          const th = 2.399963 * n + 1.3;
          dir = [r * Math.cos(th), y, r * Math.sin(th)];
          const m = Math.min(1, Math.max(0, (y + 0.5) / 1.4));
          const mm = m * m * (3 - 2 * m);
          // Lambert over the sphere: 4π/n · L · cos/π.
          color = [0, 1, 2].map((a) => (4 / skies) * (light.low[a] + (light.top[a] - light.low[a]) * mm));
        }
        const mat = lightMatrix(dir, centre, radius);
        gl.useProgram(this.shadow.p);
        gl.uniform1i(this.shadow.loc.uP, 0);
        gl.uniform1i(this.shadow.loc.uA, 1);
        gl.uniform1i(this.shadow.loc.uSamples, this.samples);
        gl.uniformMatrix4fv(this.shadow.loc.uLight, false, mat);
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.map.fbo);
        gl.viewport(0, 0, SHADOW, SHADOW);
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
        gl.clear(gl.DEPTH_BUFFER_BIT);
        // Every other sample, two vertices each: a strip the length of the ribbon.
        gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 2 * Math.ceil(this.samples / 2) + 2, spec.count);

        const { loc } = this.light;
        gl.useProgram(this.light.p);
        gl.uniform1i(loc.uP, 0);
        gl.uniform1i(loc.uA, 1);
        gl.bindTexture(gl.TEXTURE_2D, this.map.tex);
        gl.uniform1i(loc.uMap, 2);
        gl.uniform1i(loc.uSamples, this.samples);
        gl.uniformMatrix4fv(loc.uLight, false, mat);
        gl.uniform3fv(loc.uDir, dir);
        gl.uniform3fv(loc.uColor, color);
        gl.uniform1f(loc.uKey, isKey ? 1 / keys : 0);
        gl.uniform4fv(loc.uMat, spec.mat);
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.lit.fbo);
        gl.viewport(0, 0, LS, spec.count * 2 * LQ);
        gl.disable(gl.DEPTH_TEST);
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      gl.disable(gl.BLEND);
    }

    render(spec) {
      const { gl } = this;
      const n = spec.passes ?? 4;
      const { light, count } = spec;
      const shutter = spec.shutter ?? 0;
      const aperture = spec.aperture ?? 0;
      const focus = spec.focus ?? 10;
      const keyMid = norm(light.key.dir);
      // The light is the same for a second picture of the same moment (the part in front).
      if (!spec.keepLight) {
        spec.geometry(0, this.P, this.A);
        this.upload();
        this.illuminate(spec, keyMid);
      }

      gl.bindFramebuffer(gl.FRAMEBUFFER, this.sum.fbo);
      gl.viewport(0, 0, this.w, this.h);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      for (let i = 0; i < n; i++) {
        const shift = shutter > 0 ? ((i + 0.5) / n - 0.5) * shutter : 0;
        if (shutter > 0) {
          spec.geometry(shift, this.P, this.A);
          this.upload();
        }
        const { loc } = this.main;
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.ms.fbo);
        gl.viewport(0, 0, this.w, this.h);
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
        gl.useProgram(this.main.p);
        gl.uniform1i(loc.uP, 0);
        gl.uniform1i(loc.uA, 1);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, this.lit.tex);
        gl.uniform1i(loc.uLit, 3);
        gl.uniform1f(loc.uRows, this.rows);
        gl.uniform1i(loc.uSamples, this.samples);
        gl.uniform3fv(loc.uSection, this.section);
        const view = spec.view(shift);
        gl.uniformMatrix4fv(loc.uView, false, view.matrix);
        gl.uniform3fv(loc.uEye, view.eye);
        const [lx, ly] = disc((i + 0.5) / n, (i * 0.618034 + 0.17) % 1);
        gl.uniform4f(loc.uProj, spec.proj.x, spec.proj.y, spec.proj.near ?? 0.5, spec.proj.far ?? 80);
        gl.uniform4f(loc.uLens, lx * aperture, ly * aperture, focus, 0);
        // The four samples of a pixel are fixed; the passes move them by less than their spacing.
        const jx = n > 1 ? (radical(i + 1, 2) - 0.5) * 0.5 : 0;
        const jy = n > 1 ? (radical(i + 1, 3) - 0.5) * 0.5 : 0;
        gl.uniform4f(loc.uJitter, (jx * 2) / this.w, (jy * 2) / this.h, spec.proj.sx ?? 0, spec.proj.sy ?? 0);
        gl.uniform3fv(loc.uKeyMid, keyMid);
        gl.uniform3fv(loc.uKeyCol, light.key.color);
        gl.uniform3fv(loc.uFillMid, norm(light.fill.dir));
        gl.uniform3fv(loc.uFillCol, light.fill.color);
        gl.uniform3fv(loc.uTop, light.top);
        gl.uniform3fv(loc.uLow, light.low);
        gl.uniform3fv(loc.uColA, spec.colA);
        gl.uniform3fv(loc.uColB, spec.colB);
        gl.uniform3fv(loc.uColC, spec.colC);
        gl.uniform4fv(loc.uMat, spec.mat);
        gl.bindVertexArray(this.vao);
        gl.drawElementsInstanced(gl.TRIANGLES, this.count, gl.UNSIGNED_INT, 0, count);

        gl.bindFramebuffer(gl.READ_FRAMEBUFFER, this.ms.fbo);
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.pass.fbo);
        gl.blitFramebuffer(0, 0, this.w, this.h, 0, 0, this.w, this.h, gl.COLOR_BUFFER_BIT, gl.NEAREST);

        // Add the pass to the sum.
        gl.bindVertexArray(this.empty);
        gl.disable(gl.DEPTH_TEST);
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE);
        gl.bindFramebuffer(gl.FRAMEBUFFER, this.sum.fbo);
        gl.useProgram(this.add.p);
        gl.activeTexture(gl.TEXTURE4);
        gl.bindTexture(gl.TEXTURE_2D, this.pass.tex);
        gl.uniform1i(this.add.loc.uSrc, 4);
        gl.uniform1f(this.add.loc.uWeight, 1 / n);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.disable(gl.BLEND);
      }

      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, this.w, this.h);
      gl.useProgram(this.out.p);
      gl.activeTexture(gl.TEXTURE4);
      gl.bindTexture(gl.TEXTURE_2D, this.sum.tex);
      gl.uniform1i(this.out.loc.uSrc, 4);
      gl.uniform1f(this.out.loc.uExposure, spec.exposure ?? 1);
      gl.uniform1f(this.out.loc.uSat, spec.saturation ?? 1);
      gl.uniform1f(this.out.loc.uFade, spec.fade ?? 1);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      // Wait for the picture: the frame is captured as soon as render() returns.
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, this.pixel);
    }
  }

  window.Ribbons = Ribbons;
})();
