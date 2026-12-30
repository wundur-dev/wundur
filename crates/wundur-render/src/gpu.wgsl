// The GPU renderer's shaders (gpu.rs): the CPU renderer's shading (raster.rs `shade`,
// `background`, the floor shadow) on the GPU. Keep the two in step.

struct Frame {
  view_proj: mat4x4<f32>,
  inv_view_proj: mat4x4<f32>,
  eye: vec4<f32>,
  light: array<vec4<f32>, 3>,
  light_col: array<vec4<f32>, 3>,
  key: vec4<f32>,     // w the tone curve that keeps colours
  sky: vec4<f32>,     // w ambient
  ground: vec4<f32>,  // w environment
  key_col: vec4<f32>, // w shading: 0 material, 1 toon, 2 unlit, 3 clay
  floor: vec4<f32>,   // x floor y, y floor on, z backdrop: 0 light, 1 dark, 2 a portrait's, 3 a rainy night's, w viewport height
  shadow: vec4<f32>,  // origin xy, cell, cells a side
  seen: mat4x4<f32>,  // from the world to where the key light sees it
  casts: vec4<f32>,    // on, how wide, how deep, texels a side
};

struct Slot {
  info: vec4<f32>,  // present, uv set, amount, has transform
  xform: vec4<f32>, // offset xy, scale zw
  rot: vec4<f32>,
};

struct Mat {
  base: vec4<f32>,
  emissive: vec4<f32>, // w: unlit
  pbr: vec4<f32>,      // metallic, roughness, alpha cutoff, lit as: 0 plain, 1 skin (to 1.25: so much light goes into it), 2 hair, 3 an eye, 4 clear
  slots: array<Slot, 5>,
};

@group(0) @binding(0) var<uniform> F: Frame;
@group(0) @binding(1) var shadow_tex: texture_2d<f32>;
@group(0) @binding(2) var cast_t: texture_depth_2d;
@group(0) @binding(3) var glow_t: texture_2d<f32>; // the light on skin, w how far away

@group(1) @binding(0) var<uniform> M: Mat;
@group(1) @binding(1) var base_t: texture_2d<f32>;
@group(1) @binding(2) var base_s: sampler;
@group(1) @binding(3) var mr_t: texture_2d<f32>;
@group(1) @binding(4) var mr_s: sampler;
@group(1) @binding(5) var nrm_t: texture_2d<f32>;
@group(1) @binding(6) var nrm_s: sampler;
@group(1) @binding(7) var occ_t: texture_2d<f32>;
@group(1) @binding(8) var occ_s: sampler;
@group(1) @binding(9) var emi_t: texture_2d<f32>;
@group(1) @binding(10) var emi_s: sampler;

const LINE_BACK: f32 = 0.055;

override FLAT: f32 = 0.0;

const PI: f32 = 3.14159265;
const CLAY: vec3<f32> = vec3<f32>(0.11, 0.11, 0.11);

fn around(n: vec3<f32>) -> vec3<f32> {
  return mix(F.ground.rgb, F.sky.rgb, clamp(n.y * 0.5 + 0.5, 0.0, 1.0));
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
  return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn linear_to_srgb(x: vec3<f32>) -> vec3<f32> {
  let c = clamp(x, vec3<f32>(0.0), vec3<f32>(1.0));
  return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

fn aces(v: vec3<f32>) -> vec3<f32> {
  let x = v * 0.9;
  return (x * (x * 2.51 + 0.03)) / (x * (x * 2.43 + 0.59) + 0.14);
}

// Khronos' PBR Neutral tone curve (raster.rs `neutral`).
fn neutral(v: vec3<f32>) -> vec3<f32> {
  let start = 0.8 - 0.04;
  let low = min(v.r, min(v.g, v.b));
  let c = v - select(0.04, low - 6.25 * low * low, low < 0.08);
  let peak = max(c.r, max(c.g, c.b));
  if (peak < start) {
    return c;
  }
  let d = 1.0 - start;
  let top = 1.0 - d * d / (peak + d - start);
  return mix(c * top / peak, vec3<f32>(top), 1.0 - 1.0 / (0.15 * (peak - top) + 1.0));
}

fn background(over: f32, t: f32, spin: f32) -> vec3<f32> {
  if (F.floor.z > 2.5) {
    // Out of focus: a wet dark blue, and to the left the street lamp's glow.
    let glow = exp(-pow((over - 0.12) / 0.34, 2.0) - pow((t - 0.16) / 0.42, 2.0));
    return mix(vec3<f32>(0.085, 0.112, 0.165), vec3<f32>(0.032, 0.041, 0.065), t) + vec3<f32>(0.25, 0.145, 0.058) * glow + (spin / 6.2831853 - 0.5) / 255.0;
  }
  if (F.floor.z > 1.5) {
    // A dark wall with the lamp's last light on it, and to the right the edge of its shadow.
    let glow = exp(-pow((over - 0.62) / 0.3, 2.0) - pow(t / 0.75, 2.0));
    let lit = 1.0 - 0.85 * smoothstep(-0.03, 0.14, over - 0.7 - 0.16 * t);
    // So dark that its steps would be seen: strewn.
    let grain = (spin / 6.2831853 - 0.5) / 255.0;
    return vec3<f32>(0.052, 0.031, 0.018) * (0.25 + 0.75 * lit) + vec3<f32>(0.15, 0.105, 0.066) * glow * lit + grain;
  }
  if (F.floor.z > 0.5) {
    return mix(vec3<f32>(0.19, 0.20, 0.22), vec3<f32>(0.09, 0.095, 0.105), t);
  }
  return mix(vec3<f32>(0.80, 0.81, 0.83), vec3<f32>(0.60, 0.61, 0.63), t);
}

// ---------------------------------------------------------------- backdrop and floor

struct BackOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_backdrop(@builtin(vertex_index) i: u32) -> BackOut {
  let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
  var o: BackOut;
  o.pos = vec4<f32>(p, 0.0, 1.0);
  o.ndc = p;
  return o;
}

fn shadow_cell(x: i32, y: i32) -> f32 {
  let n = i32(F.shadow.w);
  if (x < 0 || y < 0 || x >= n || y >= n) {
    return 0.0;
  }
  return textureLoad(shadow_tex, vec2<i32>(x, y), 0).r;
}

fn shadow_at(x: f32, z: f32) -> f32 {
  let g = (vec2<f32>(x, z) - F.shadow.xy) / F.shadow.z - vec2<f32>(0.5);
  let c = floor(g);
  let t = g - c;
  let i = vec2<i32>(c);
  let top = mix(shadow_cell(i.x, i.y), shadow_cell(i.x + 1, i.y), t.x);
  let bot = mix(shadow_cell(i.x, i.y + 1), shadow_cell(i.x + 1, i.y + 1), t.x);
  return mix(top, bot, t.y);
}

@fragment
fn fs_backdrop(in: BackOut) -> @location(0) vec4<f32> {
  let bg = background(in.ndc.x * 0.5 + 0.5, in.pos.y / F.floor.w, spin_at(in.pos));
  if (F.floor.y < 0.5) {
    return vec4<f32>(bg, 1.0);
  }
  let far = F.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let dir = normalize(far.xyz / far.w - F.eye.xyz);
  let t = (F.floor.x - F.eye.y) / dir.y;
  if (dir.y < 0.0 && t > 0.0) {
    let hit = F.eye.xyz + dir * t;
    return vec4<f32>(bg * (1.0 - 0.55 * shadow_at(hit.x, hit.z)), 1.0);
  }
  return vec4<f32>(bg, 1.0);
}

// ---------------------------------------------------------------- the model

struct VIn {
  @location(0) pos: vec3<f32>,
  @location(1) nrm: vec3<f32>,
  @location(2) uv0: vec2<f32>,
  @location(3) uv1: vec2<f32>,
  @location(4) col: vec4<f32>,
};

struct VOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) pos: vec3<f32>,
  @location(1) nrm: vec3<f32>,
  @location(2) uv0: vec2<f32>,
  @location(3) uv1: vec2<f32>,
  @location(4) col: vec4<f32>,
};

fn placed(v: VIn) -> VOut {
  var o: VOut;
  o.clip = F.view_proj * vec4<f32>(v.pos, 1.0);
  o.pos = v.pos;
  o.nrm = v.nrm;
  o.uv0 = v.uv0;
  o.uv1 = v.uv1;
  o.col = v.col;
  return o;
}

@vertex
fn vs_model(v: VIn, @builtin(instance_index) i: u32) -> VOut {
  if (M.emissive.w < 1.1) {
    // A colour more solid than can be: so far behind its place it lies, as it is seen (metres). What
    // is a line round something then isn't one in its shallow folds.
    let back = v.col.a - 1.0;
    if (back <= 0.0) {
      return placed(v);
    }
    var far = v;
    far.col.a = 1.0;
    far.pos = v.pos + normalize(v.pos - F.eye.xyz) * back;
    return placed(far);
  }
  if (M.emissive.w < 1.5) {
    // The far side of something: behind where it is.
    var o = v;
    o.pos = v.pos + normalize(v.pos - F.eye.xyz) * M.pbr.x * v.col.a;
    return placed(o);
  }
  // A line round something: a little to one side of it as it is seen, and behind it.
  let right = normalize(vec3<f32>(F.view_proj[0].x, F.view_proj[1].x, F.view_proj[2].x));
  let up = normalize(vec3<f32>(F.view_proj[0].y, F.view_proj[1].y, F.view_proj[2].y));
  let a = f32(i) * 0.5235988;
  var o = v;
  let sight = normalize(v.pos - F.eye.xyz);
  o.pos = v.pos + (right * cos(a) + up * sin(a)) * M.pbr.x + sight * LINE_BACK;
  return placed(o);
}

// ---------------------------------------------------------------- what the key light gets to

@vertex
fn vs_seen(v: VIn) -> VOut {
  var o = placed(v);
  o.clip = F.seen * vec4<f32>(v.pos, 1.0);
  return o;
}

@fragment
fn fs_seen(in: VOut) {
  let a = M.base.a * in.col.a * select(1.0, textureSample(base_t, base_s, uv_for(M.slots[0], in)).a, M.slots[0].info.x > 0.5);
  if (M.pbr.z > 0.0 && a < 0.4) {
    discard;
  }
}

// How much light gets to `p` (x, y: seen through a disc so wide, and one wider), and how far in
// from where it comes that is (z), in the world's lengths.
fn reached(p: vec3<f32>, n: vec3<f32>, spin: f32, near: f32, far: f32) -> vec3<f32> {
  if (F.casts.x < 0.5) {
    return vec3<f32>(1.0, 1.0, 0.0);
  }
  let q = F.seen * vec4<f32>(p + n * 0.0015, 1.0);
  let uv = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5);
  if (any(uv < vec2<f32>(0.01)) || any(uv > vec2<f32>(0.99))) {
    return vec3<f32>(1.0, 1.0, 0.0);
  }
  var sum = vec2<f32>(0.0);
  var deep = 0.0;
  for (var i = 0; i < 24; i = i + 1) {
    let r = sqrt((f32(i) + 0.5) / 24.0);
    let a = f32(i) * 2.399963 + spin;
    let d = vec2<f32>(cos(a), sin(a)) * r / F.casts.y;
    let zn = textureLoad(cast_t, vec2<i32>((uv + d * near) * F.casts.w), 0);
    let zf = textureLoad(cast_t, vec2<i32>((uv + d * far) * F.casts.w), 0);
    let less = 0.0012 / F.casts.z;
    sum = sum + vec2<f32>(select(0.0, 1.0, q.z - less * (1.0 + 2.0 * r) <= zn), select(0.0, 1.0, q.z - less * (1.0 + 4.0 * r) <= zf));
    deep = deep + max(q.z - zn, 0.0) * F.casts.z;
  }
  return vec3<f32>(sum / 24.0, deep / 24.0);
}

fn spin_at(p: vec4<f32>) -> f32 {
  return 6.2831853 * fract(52.9829189 * fract(dot(p.xy, vec2<f32>(0.06711056, 0.00583715))));
}

fn lobe(ndh: f32, ndl: f32, ndv: f32, rough: f32) -> f32 {
  let a = rough * rough;
  let k = pow(rough + 1.0, 2.0) / 8.0;
  let d = a * a / (PI * pow(ndh * ndh * (a * a - 1.0) + 1.0, 2.0));
  return d * (ndl / (ndl * (1.0 - k) + k)) * (ndv / (ndv * (1.0 - k) + k)) / (4.0 * ndl * ndv + 1e-4);
}

// How far light goes in skin before it comes out again, in the world's lengths (metres): red
// through blood and fat, green and blue hardly under the surface.
const DEEP: vec3<f32> = vec3<f32>(0.0026, 0.0009, 0.0005);
const TAKES: i32 = 36;

// The light that gets on skin, before its colour: what `scattered` spreads. Sharp as the surface
// is; it is spreading that makes it soft.
fn onto_skin(n: vec3<f32>, flat: vec3<f32>, ao: f32, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, flat, spin_at(at), 0.0025, 0.006);
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let ld = F.light[i].xyz;
    // A lamp is as wide as a face: it isn't gone all at once.
    let nl = clamp((dot(n, ld) + 0.06) / 1.06, 0.0, 1.0);
    var lit = vec3<f32>(nl);
    if (i == 0) {
      lit = lit * got.x;
      // Through what is thin: ears, the wings of the nose, fingers.
      let back = clamp(0.35 - dot(flat, ld), 0.0, 1.0);
      lit = lit + back * exp(-got.z * vec3<f32>(170.0, 620.0, 900.0)) * vec3<f32>(0.5, 0.2, 0.12);
    }
    c = c + lit * F.light_col[i].rgb * 0.9;
  }
  // Light in a fold has been through the skin round it, again and again: it is red.
  return c + around(normalize(mix(n, flat, 0.4))) * F.sky.w * pow(vec3<f32>(ao), vec3<f32>(0.7, 1.1, 1.2));
}

// What comes out of skin at a place: what went in round it, by how far that is. Burley's
// normalized diffusion: at `r` a share of (exp(-r/d) + exp(-r/3d)) / (8 pi d r), taken at
// places strewn as red's is, so that the few that are taken count alike.
fn scattered(own: vec3<f32>, at: vec4<f32>, away: f32) -> vec3<f32> {
  let size = vec2<f32>(textureDimensions(glow_t));
  let lens = length(vec3<f32>(F.view_proj[0].y, F.view_proj[1].y, F.view_proj[2].y));
  let texels = 0.5 * F.floor.w * lens / away;
  // From so far off that it is all within one of them, there is nothing to spread.
  if (DEEP.r * 5.0 * texels < 0.6 || size.x < 2.0) {
    return own;
  }
  let turn = spin_at(at);
  var sum = vec3<f32>(0.0);
  var all = vec3<f32>(0.0);
  for (var i = 0; i < TAKES; i = i + 1) {
    let u = 1.0 - (f32(i) + 0.5) / f32(TAKES);
    let g = pow(1.0 + 4.0 * u * (2.0 * u + sqrt(1.0 + 4.0 * u * u)), 1.0 / 3.0);
    let r = 3.0 * DEEP.r * log((1.0 + 1.0 / g + g) / (4.0 * u));
    let a = f32(i) * 2.399963 + turn;
    let to = vec2<i32>(floor(at.xy + vec2<f32>(cos(a), sin(a)) * r * texels));
    var got = textureLoad(glow_t, clamp(to, vec2<i32>(0), vec2<i32>(size) - 1), 0);
    // As far as it is through space: from the nose to the cheek behind it is too far.
    let off = got.w - away;
    let far = select(10.0, sqrt(r * r + off * off), got.w > 0.0);
    let strewn = (exp(-r / DEEP.r) + exp(-r / (3.0 * DEEP.r))) / DEEP.r;
    let k = (exp(-far / DEEP) + exp(-far / (3.0 * DEEP))) / DEEP / max(strewn, 1e-6);
    sum = sum + got.rgb * k;
    all = all + k;
  }
  // Where little was found it is as it is.
  let few = 0.02 * f32(TAKES);
  return (sum + own * few) / (all + few);
}

// Skin: `n` as its picture has it, `flat` as its shape is. Red goes furthest in, so it goes on
// round the edge of a shadow, and hardly sees what is small. `free`: how much of what it mirrors is
// round it, and not itself.
fn skin(albedo: vec3<f32>, n: vec3<f32>, flat: vec3<f32>, v: vec3<f32>, rough: f32, ao: f32, free: f32, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  // How much of the light is worked out by where it goes.
  let through = clamp((M.pbr.w - 1.0) * 4.0, 0.0, 1.0);
  let got = reached(p, flat, spin_at(at), 0.0035, 0.012);
  let far = vec3<f32>(0.16, 0.09, 0.06);
  let ndv = max(dot(n, v), 1e-3);
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let ld = F.light[i].xyz;
    let li = F.light_col[i].rgb;
    let nl = vec3<f32>(dot(normalize(mix(n, flat, 0.85)), ld), dot(normalize(mix(n, flat, 0.45)), ld), dot(normalize(mix(n, flat, 0.3)), ld));
    let wrap = clamp((nl + far) / (1.0 + far), vec3<f32>(0.0), vec3<f32>(1.0));
    var lit = wrap * wrap * (3.0 - 2.0 * wrap) * 0.35 + wrap * 0.65;
    var open = 1.0;
    if (i == 0) {
      open = got.x;
      lit = lit * vec3<f32>(mix(got.x, got.y, 0.4), mix(got.x, got.y, 0.25), got.x);
      // Through what is thin: ears, the wings of the nose.
      let back = clamp(0.35 - dot(flat, ld), 0.0, 1.0);
      lit = lit + back * exp(-got.z * vec3<f32>(170.0, 620.0, 900.0)) * vec3<f32>(0.45, 0.2, 0.13);
    }
    let ndl = dot(n, ld);
    c = c + albedo * lit * li * 0.82 * (1.0 - through);
    if (ndl > 0.0) {
      let hv = normalize(ld + v);
      let ndh = max(dot(n, hv), 0.0);
      let f = 0.028 + 0.972 * pow(1.0 - max(dot(v, hv), 0.0), 5.0);
      // Oil over a rougher skin.
      let s = 0.62 * lobe(ndh, ndl, ndv, clamp(rough * 1.15, 0.2, 1.0)) + 0.38 * lobe(ndh, ndl, ndv, clamp(rough * 0.62, 0.2, 1.0));
      c = c + li * f * s * PI * ndl * open * 1.25;
    }
  }
  // What is in a fold has light that went through the skin round it: red.
  let deep = pow(vec3<f32>(ao), vec3<f32>(0.85, 1.05, 1.1));
  let fr = 0.028 + (max(1.0 - rough, 0.028) - 0.028) * pow(1.0 - ndv, 5.0);
  c = c + albedo * around(normalize(mix(n, flat, 0.5))) * F.sky.w * deep * (1.0 - through);
  if (through > 0.0) {
    let away = (F.view_proj * vec4<f32>(p, 1.0)).w;
    c = c + albedo * scattered(onto_skin(n, flat, ao, at, p), at, away) * through;
  }
  return c + fr * env(reflect(-v, n), rough) * ao * 0.8 * free;
}

// Hair: `t` along the strand. It shines white across it, and again further on in its own colour,
// and light from behind comes through.
fn hair(picked: vec3<f32>, n: vec3<f32>, t: vec3<f32>, v: vec3<f32>, rough: f32, open: f32, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, n, spin_at(at), 0.004, 0.012);
  // As dark as it was chosen: brown any lighter is orange.
  let albedo = picked * 0.66;
  // Gel leaves it smoother than hair ever is.
  let wet = smoothstep(0.7, 0.3, rough);
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let ld = F.light[i].xyz;
    let li = F.light_col[i].rgb;
    let tl = dot(t, ld);
    let around_it = sqrt(max(1.0 - tl * tl, 0.0));
    let nl = clamp((dot(n, ld) + 0.35) / 1.35, 0.0, 1.0);
    let light = select(1.0, got.x * 0.8 + got.y * 0.2, i == 0) ;
    let through = pow(max(dot(-ld, v), 0.0), 6.0) * exp(-got.z * 90.0);
    let h = normalize(ld + v);
    let t1 = normalize(t - n * 0.10);
    let t2 = normalize(t + n * 0.14);
    let s1 = pow(sqrt(max(1.0 - pow(dot(t1, h), 2.0), 0.0)), 90.0);
    let s2 = pow(sqrt(max(1.0 - pow(dot(t2, h), 2.0), 0.0)), 22.0);
    // Wet, it glints along the locks that face the light, not all over.
    let glint = pow(max(dot(n, h), 0.0), 14.0);
    // In its own colour, not a stronger one: what was chosen is what is seen.
    let tint = vec3<f32>(sqrt(dot(albedo, vec3<f32>(0.3, 0.6, 0.1))));
    c = c + li * light * nl * (albedo * around_it * 0.5 + (vec3<f32>(0.03) * (1.0 + 5.0 * wet * glint) * s1 + tint * albedo * (0.9 + 0.9 * wet * glint) * s2) * open);
    if (i == 0) { c = c + li * tint * albedo * through * 1.5; }
  }
  // What goes from hair to hair comes out warmer, and there is always some, also under the rest.
  let warm = pow(albedo, vec3<f32>(1.12)) * 0.75;
  // As anything does, it mirrors a little of all that is round it, white: without that the tone
  // curve takes what isn't there away, and dark brown loses all its blue.
  let sheen = 0.055 * around(n) * open;
  return c + sheen + (albedo + warm * 0.9) * around(n) * F.sky.w + warm * F.light_col[0].rgb * 0.12;
}

fn bell(wide: f32, x: f32) -> f32 {
  return exp(-0.5 * x * x / (wide * wide)) / (2.5066283 * wide);
}

fn fresnel(x: f32) -> f32 {
  return 0.0465 + 0.9535 * pow(1.0 - clamp(x, 0.0, 1.0), 5.0);
}

// What a hair along `u` sends to `v` of light from `l`: off its surface, white (R); through it (TT);
// and in, off its far side and out again, in its own colour twice over (TRT). After Brian Karis,
// "Physically Based Hair Shading in Unreal" (SIGGRAPH 2016).
fn fibre(c: vec3<f32>, u: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rough: f32, shine: f32, thin: f32) -> vec3<f32> {
  let sl = clamp(dot(u, l), -1.0, 1.0);
  let sv = clamp(dot(u, v), -1.0, 1.0);
  let cd = cos(0.5 * abs(asin(sv) - asin(sl)));
  let lp = l - u * sl;
  let vp = v - u * sv;
  let cp = dot(lp, vp) / sqrt(dot(lp, lp) * dot(vp, vp) + 1e-4);
  let ch = sqrt(clamp(0.5 + 0.5 * cp, 0.0, 1.0));
  let tilt = 0.035;
  let b = rough * rough;
  // R
  let sa = sin(-2.0 * tilt);
  let ca = cos(2.0 * tilt);
  let shift = 2.0 * sa * (ca * ch * sqrt(1.0 - sv * sv) + sa * sv);
  let r = bell(b * 1.4142 * max(ch, 0.05), sl + sv - shift) * 0.25 * ch * fresnel(sqrt(clamp(0.5 + 0.5 * dot(v, l), 0.0, 1.0)));
  // TT
  let bent = 1.0 / (1.19 / cd + 0.36 * cd);
  let h = ch * (1.0 + bent * (0.6 - 0.8 * cp));
  let f = 1.0 - fresnel(cd * sqrt(clamp(1.0 - h * h, 0.0, 1.0)));
  let once = pow(c, vec3<f32>(0.5 * sqrt(max(1.0 - h * h * bent * bent, 0.0)) / cd));
  let tt = bell(b * 0.5, sl + sv - tilt) * exp(-3.65 * cp - 3.98) * f * f * once;
  // TRT
  let g = fresnel(cd * 0.5);
  let trt = bell(b * 2.0, sl + sv - 4.0 * tilt) * exp(17.0 * cp - 16.78) * (1.0 - g) * (1.0 - g) * g * pow(c, vec3<f32>(0.8 / cd));
  return vec3<f32>(r * shine) + tt * thin + trt * shine;
}

// Hair of many strips. `n` as its picture has it, `flat` as all of the hair is; `own`: how light this
// hair is beside others; `deep.x`: how much light gets to where it lies.
fn strands(picked: vec3<f32>, n: vec3<f32>, flat: vec3<f32>, t: vec3<f32>, v: vec3<f32>, rough: f32, own: f32, deep: vec2<f32>, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, flat, spin_at(at), 0.003, 0.012);
  let open = clamp(deep.x, 0.0, 1.0);
  // What goes through dark hair again and again would come out orange.
  let c = clamp(mix(vec3<f32>(dot(picked, vec3<f32>(0.3, 0.6, 0.1))), picked, 0.9), vec3<f32>(0.002), vec3<f32>(0.95));
  // Each hair lies and shines a little its own way.
  let lot = own - 1.0;
  let u = normalize(t + n * (0.10 * (deep.y - 0.5) + 0.12 * lot));
  let r = clamp(0.2 + 0.42 * rough - 0.06 * lot, 0.16, 0.7);
  let shine = (0.4 + 0.4 * deep.y) * mix(0.08, 1.7, smoothstep(0.7, 1.9, own));
  // As hair is lit that has no surface: from where it is seen.
  let faced = normalize(v - u * dot(u, v));
  let round = normalize(mix(faced, flat, 0.65) + n * 0.25);
  var sum = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let l = F.light[i].xyz;
    let on = dot(flat, l);
    // The first lamp's shadow says how much hair is before it; for the others it is guessed.
    let through = select(clamp((on + 0.45) / 0.9, 0.0, 1.0), exp(-got.z * 85.0) * (0.25 + 0.75 * got.y), i == 0);
    let light = through * mix(open, 1.0, 0.06);
    let wrap = clamp((dot(round, l) + 0.35) / 1.35, 0.0, 1.0);
    let luma = max(dot(c, vec3<f32>(0.3, 0.6, 0.1)), 1e-3);
    let soft = c * (0.4 + 0.75 * deep.y) * (0.55 + 0.45 * min(own, 1.6)) * wrap * pow(c / luma, vec3<f32>(1.0 - through) * 0.5);
    sum = sum + F.light_col[i].rgb * light * (soft + fibre(c, u, v, l, select(min(r + 0.14, 0.8), r, i == 0), shine * select(0.55, 1.0, i == 0), open * open) * PI * clamp(on * 2.0 + 0.9, 0.0, 1.0));
  }
  return sum + c * around(round) * F.sky.w * open * open * 1.1 + 0.03 * around(flat) * open * open;
}

// The same, painted: a few clear tones, dark deep inside and light along the edge that is lit, with
// each lock its own. `far`: how much of it, or as it would be otherwise.
fn painted(c: vec3<f32>, flat: vec3<f32>, t: vec3<f32>, v: vec3<f32>, own: f32, stroke: f32, end: f32, deep: vec2<f32>, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, flat, spin_at(at), 0.004, 0.016);
  let l = F.light[0].xyz;
  let lot = deep.y - 0.5;
  // What single hairs do only frays the edge from one tone to the next.
  let fray = clamp(own - 1.0, -0.6, 0.8) * 0.17 * end + clamp(stroke - 0.95, -0.4, 0.5) * 0.2 * end;
  let open = clamp(deep.x, 0.0, 1.0);
  let wrap = clamp((dot(flat, l) + 0.35) / 1.35, 0.0, 1.0);
  let q = wrap * (0.6 + 0.4 * got.y) * (0.1 + 0.9 * open) + 0.13 * lot + fray;
  let e = 0.05;
  var tone = 0.55 + 0.85 * smoothstep(0.13 - e, 0.13 + e, q) + 1.0 * smoothstep(0.32 - e, 0.32 + e, q) + 0.9 * smoothstep(0.62 - e, 0.62 + e, q);
  // One broad band across each lock where the lamp glints, and the edge the lamps behind reach.
  let u = normalize(t);
  let half = normalize(l + v);
  let along = dot(u, half) + 0.07 * lot;
  let band = exp(-along * along / 0.018) * smoothstep(0.2, 0.45, q) + fray * 0.9;
  tone = tone + 1.4 * smoothstep(0.45, 0.85, band);
  var edge = 0.0;
  for (var i = 1; i < 3; i = i + 1) {
    let on = dot(flat, F.light[i].xyz);
    edge = edge + smoothstep(0.42, 0.46, on * (1.0 - max(dot(flat, v), 0.0)) * open + fray) * min(max(F.light_col[i].r, F.light_col[i].b), 1.5);
  }
  // Its darks go to ink, not to grey.
  let grey = vec3<f32>(dot(c, vec3<f32>(0.3, 0.6, 0.1)));
  // Dark hair goes nearly grey as it is painted up; light hair keeps its colour, and isn't.
  let fair = smoothstep(0.05, 0.3, grey.x);
  let c1 = mix(grey, c, mix(0.45, 1.1, fair));
  // Light finds its way through it to what lies deep.
  tone = max(tone, 1.25 * fair);
  let ink = c1 * vec3<f32>(0.75, 0.75, 0.95);
  let body = mix(ink, c1, smoothstep(0.55, 2.4, tone)) * tone * mix(1.0, 0.42, fair);
  return body * (F.light_col[0].rgb * 0.75 + around(flat) * F.sky.w * 0.6) + c * edge * mix(1.6, 0.6, fair) * (F.light_col[1].rgb + F.light_col[2].rgb) * 0.5;
}

// The eye itself, under what is wet on it: the lids and the hair shade it, softly.
fn eye(albedo: vec3<f32>, n: vec3<f32>, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, n, spin_at(at), 0.0022, 0.006);
  let round = vec3<f32>(0.3, 0.22, 0.18);
  var c = albedo * around(n) * F.sky.w;
  for (var i = 0; i < 3; i = i + 1) {
    let lit = clamp((dot(n, F.light[i].xyz) + round) / (1.0 + round), vec3<f32>(0.0), vec3<f32>(1.0));
    c = c + albedo * lit * F.light_col[i].rgb * select(1.0, got.x * 0.55 + got.y * 0.45, i == 0) * 0.9;
  }
  return c;
}

// What glints on something clear: each lamp as it is, a disc, and dimly all that is round it.
fn clear(n: vec3<f32>, v: vec3<f32>, at: vec4<f32>, p: vec3<f32>) -> vec3<f32> {
  let got = reached(p, n, spin_at(at), 0.0015, 0.005);
  let r = reflect(-v, n);
  let f = 0.025 + 0.975 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
  var c = env(r, 0.3) * f * (0.3 + 0.7 * got.y);
  for (var i = 0; i < 3; i = i + 1) {
    let d = dot(r, F.light[i].xyz);
    let disc = smoothstep(0.988, 0.994, d) + 0.05 * pow(max(d, 0.0), 24.0);
    // One sees a lamp itself, however little of the room it lights.
    let lamp = F.light_col[i].rgb / sqrt(max(F.light_col[i].r, max(F.light_col[i].g, F.light_col[i].b)) + 1e-4);
    c = c + lamp * disc * select(1.1, 1.2 * got.x, i == 0);
  }
  return c;
}

fn uv_for(s: Slot, in: VOut) -> vec2<f32> {
  var uv = select(in.uv0, in.uv1, s.info.y > 0.5);
  if (s.info.w > 0.5) {
    let sc = uv * s.xform.zw;
    let sn = sin(s.rot.x);
    let cs = cos(s.rot.x);
    uv = vec2<f32>(cs * sc.x + sn * sc.y, -sn * sc.x + cs * sc.y) + s.xform.xy;
  }
  return uv;
}

fn env(dir: vec3<f32>, rough: f32) -> vec3<f32> {
  let base = around(dir);
  let sharp = 2.0 + pow(1.0 - rough, 2.0) * 300.0;
  let soft_box = pow(max(dot(dir, F.key.xyz), 0.0), sharp) * (0.3 + 3.0 * (1.0 - rough));
  return (base + F.key_col.rgb * soft_box) * F.ground.w;
}

// Cel shading (raster.rs `toon`).
fn toon(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, ndv: f32, rough: f32, metal: f32, ao: f32) -> vec3<f32> {
  let diffuse = albedo * (1.0 - 0.5 * metal);
  var c = diffuse * around(n) * (F.sky.w * 0.6) * ao;
  let gloss = 1.0 - rough;
  for (var i = 0; i < 3; i = i + 1) {
    let ld = F.light[i].xyz;
    let li = F.light_col[i].rgb;
    let ndl = dot(n, ld);
    let lit = smoothstep(0.18, 0.22, ndl) * 0.5 + smoothstep(0.62, 0.66, ndl) * 0.25;
    c = c + diffuse * li * lit;
    if (i == 0 && gloss > 0.35) {
      let ndh = dot(n, normalize(ld + v));
      c = c + li * smoothstep(0.985 - 0.02 * gloss, 0.99 - 0.02 * gloss, ndh) * 0.35 * gloss;
    }
  }
  c = c + F.key_col.rgb * diffuse * smoothstep(0.7, 0.74, 1.0 - ndv) * 0.3;
  if (FLAT < 0.5) {
    c = c * (1.0 - 0.85 * smoothstep(0.8, 0.84, 1.0 - ndv));
  }
  return c;
}

// Drawing only what the solid pass left out, to be blended over it.
override SOFT: f32 = 0.0;
// Only the light that gets on skin, and how far away it is.
override GLOW: f32 = 0.0;
override STRANDS: f32 = 0.0;

// How much of a pixel a strand covers, by how solid its picture is there and how fast that changes.
fn covers(a: f32, by: f32) -> f32 {
  return clamp((a - M.pbr.z) / max(by, 0.3) + 0.5, 0.0, 1.0);
}

@fragment
fn fs_model(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let a = M.base.a * in.col.a * select(1.0, textureSample(base_t, base_s, uv_for(M.slots[0], in)).a, M.slots[0].info.x > 0.5);
  let by = fwidth(a);
  let px = fwidth(in.uv1.x);
  var c = shade(in, front);
  if (M.pbr.w > 3.5 && SOFT > 0.5 || GLOW > 0.5) {
    return c;
  }
  if (M.slots[0].rot.y > 0.0 && F.key_col.w < 2.5) {
    // The line drawn on it (gltf.rs `Drawn`), as thin at its ends as a pen leaves it.
    let half = M.slots[0].rot.y * (0.85 + 0.15 * smoothstep(0.05, 0.3, in.uv1.y)) * (1.0 - smoothstep(0.86, 1.0, in.uv1.y));
    let ink = (1.0 - smoothstep(half - px * 0.5, half + px * 0.5, abs(in.uv1.x))) * clamp(half / max(px, 1e-6) * 2.0, 0.0, 1.0);
    c = vec4<f32>(mix(c.rgb, linear_to_srgb(M.slots[1].rot.yzw), ink), c.a);
  }
  return vec4<f32>(c.rgb, select(select(1.0, a, SOFT > 0.5), covers(a, by), STRANDS > 0.5));
}

fn shade(in: VOut, front: bool) -> vec4<f32> {
  // Base colour in linear light.
  var base = M.base * in.col;
  // Sampled before anything that branches, so the derivatives are good.
  let bt = textureSample(base_t, base_s, uv_for(M.slots[0], in));
  // As if from further away: hairs that go together, as one.
  let far = textureSampleBias(base_t, base_s, uv_for(M.slots[0], in), 2.5);
  let mrt = textureSample(mr_t, mr_s, uv_for(M.slots[1], in));
  let nt = textureSample(nrm_t, nrm_s, uv_for(M.slots[2], in));
  let ot = textureSample(occ_t, occ_s, uv_for(M.slots[3], in));
  let et = textureSample(emi_t, emi_s, uv_for(M.slots[4], in));
  let dpx = dpdx(in.pos);
  let dpy = dpdy(in.pos);
  let uvn = uv_for(M.slots[2], in);
  let dux = dpdx(uvn);
  let duy = dpdy(uvn);
  if (M.slots[0].info.x > 0.5) {
    base = base * vec4<f32>(srgb_to_linear(bt.rgb), bt.a);
  }
  let by = fwidth(base.a);
  if (M.emissive.w > 1.5) {
    // The line goes round locks, not round every hair.
    base.a = far.a;
  }
  if (STRANDS > 0.5) {
    if (covers(base.a, by) < 0.1) {
      discard;
    }
  } else if (SOFT > 0.5) {
    if (base.a >= M.pbr.z || base.a < 0.01) {
      discard;
    }
  } else if (M.pbr.z > 0.0 && base.a < M.pbr.z) {
    discard;
  }
  let shading = F.key_col.w;
  let clay = shading > 2.5;
  var emissive = M.emissive.rgb;
  if (M.slots[4].info.x > 0.5) {
    emissive = emissive * srgb_to_linear(et.rgb);
  }
  if (clay) {
    base = vec4<f32>(CLAY, 1.0);
    emissive = vec3<f32>(0.0);
  }
  if (shading > 1.5 && !clay) {
    return vec4<f32>(linear_to_srgb(base.rgb + emissive), 1.0);
  }
  if (M.emissive.w > 0.5 && !clay) {
    return vec4<f32>(linear_to_srgb(base.rgb), 1.0);
  }
  let v = normalize(F.eye.xyz - in.pos);
  var geo = normalize(cross(dpx, dpy));
  if (dot(geo, v) < 0.0) {
    geo = -geo;
  }
  var along = vec3<f32>(0.0, -1.0, 0.0);
  var n: vec3<f32>;
  if (FLAT > 0.5) {
    n = geo;
  } else {
    n = normalize(in.nrm);
    // A strip of hair is lit as what it lies on, whichever side of it is seen.
    if (!front && (M.pbr.w < 1.5 || M.pbr.w > 2.5)) {
      n = -n;
    }
  }
  let smooth_n = n;
  if (M.slots[2].info.x > 0.5) {
    // Tangents from the screen-space change of position and texture coordinates.
    let det = dux.x * duy.y - dux.y * duy.x;
    if (abs(det) > 1e-12) {
      let t0 = (dpx * duy.y - dpy * dux.y) / det;
      let b0 = (dpy * dux.x - dpx * duy.x) / det;
      let t = normalize(t0 - n * dot(t0, n));
      let b = normalize(b0 - n * dot(b0, n));
      along = b;
      if (M.pbr.w > 1.5 && M.pbr.w < 2.5) {
        // Which way hair lies on its picture, where that is not down it.
        let size = vec2<f32>(textureDimensions(nrm_t, 0));
        let way = textureLoad(nrm_t, vec2<i32>(clamp(fract(uv_for(M.slots[2], in)) * size, vec2<f32>(0.0), size - 1.0)), 0).a;
        if (way < 0.998) {
          let a = way * 6.2831853;
          let to = t0 * cos(a) + b0 * sin(a);
          along = normalize(to - n * dot(to, n));
        }
      }
      let amount = M.slots[2].info.z;
      let ts = vec3<f32>((nt.x * 2.0 - 1.0) * amount, (nt.y * 2.0 - 1.0) * amount, nt.z * 2.0 - 1.0);
      n = normalize(mat3x3<f32>(t, -b, n) * ts);
    }
  }
  var metal = M.pbr.x;
  var rough = M.pbr.y;
  if (M.slots[1].info.x > 0.5) {
    rough = rough * mrt.g;
    metal = metal * mrt.b;
  }
  if (clay) {
    metal = 0.0;
    rough = 0.65;
  }
  rough = clamp(rough, 0.04, 1.0);
  metal = clamp(metal, 0.0, 1.0);
  var ao = 1.0;
  if (M.slots[3].info.x > 0.5) {
    ao = 1.0 + M.slots[3].info.z * (ot.r - 1.0);
  }
  let albedo = base.rgb;
  let ndv = max(dot(n, v), 1e-3);
  if (GLOW > 0.5) {
    return vec4<f32>(onto_skin(n, smooth_n, ao, in.clip, in.pos), (F.view_proj * vec4<f32>(in.pos, 1.0)).w);
  }
  if (shading > 0.5 && shading < 1.5) {
    return vec4<f32>(linear_to_srgb(toon(albedo, n, v, ndv, rough, metal, ao) + emissive), 1.0);
  }
  if (M.pbr.w > 4.5) {
    // Its own colour, and over that a little of the room and of each lamp.
    let r = reflect(-v, n);
    let f = 0.03 + 0.6 * pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), 5.0);
    var g = around(r) * f * 0.6;
    for (var i = 0; i < 3; i = i + 1) {
      let d = max(dot(r, F.light[i].xyz), 0.0);
      g = g + F.light_col[i].rgb * (0.045 * smoothstep(0.985, 0.995, d) + 0.004 * pow(d, 12.0));
    }
    let own = albedo * around(n) * 0.6;
    let t = M.base.a;
    let c = own * t + g;
    let s = linear_to_srgb(select(aces(c), neutral(c), F.key.w > 0.5));
    let shine = clamp(max(g.r, max(g.g, g.b)), 0.0, 1.0);
    let a = select(t + (1.0 - t) * shine, 0.0, clay);
    return vec4<f32>(s / max(a, 1e-3) * select(1.0, a, a > 0.6), a);
  }
  if (M.pbr.w > 3.5) {
    // Shade, where it is rough.
    if (rough > 0.5) {
      return vec4<f32>(linear_to_srgb(albedo), select(base.a, 0.0, clay));
    }
    // Else as much of it is there as glints.
    let c = clear(n, v, in.clip, in.pos) * base.a / 0.12;
    let s = linear_to_srgb(select(aces(c), neutral(c), F.key.w > 0.5));
    let a = clamp(max(s.r, max(s.g, s.b)), 0.0, 1.0);
    return vec4<f32>(s / max(a, 1e-3), select(a, 0.0, clay));
  }
  if (M.pbr.w > 0.5 && !clay) {
    var c = vec3<f32>(0.0);
    if (M.pbr.w > 2.5) {
      c = eye(albedo, smooth_n, in.clip, in.pos);
    } else if (M.pbr.w < 1.5) {
      c = skin(albedo, n, smooth_n, v, rough, ao, in.col.a, in.clip, in.pos);
    } else {
      if (M.pbr.w > 2.1) {
        // How light this hair is beside the rest is only on its picture.
        let own = clamp(srgb_to_linear(bt.rgb).g / 0.36, 0.0, 2.2);
        let picked = srgb_to_linear(bt.rgb);
        c = strands(M.base.rgb * picked, n, smooth_n, along, v, rough, own, in.uv1, in.clip, in.pos);
        if (M.pbr.w > 2.3) {
          let even = M.base.rgb * picked * 0.36 / max(picked.g, 0.02);
          c = mix(c, painted(even, smooth_n, along, v, own, clamp(srgb_to_linear(far.rgb).g / 0.36, 0.0, 2.2), mix(0.35, 1.0, smoothstep(0.5, 0.95, fract(in.uv0.y * 2.0))), in.uv1, in.clip, in.pos), clamp(M.pbr.x, 0.0, 1.0));
        }
      } else {
        c = hair(albedo, n, along, v, rough, in.col.r, in.clip, in.pos);
      }
    }
    c = c + emissive;
    if (F.key.w > 0.5) {
      return vec4<f32>(linear_to_srgb(neutral(c)), 1.0);
    }
    return vec4<f32>(linear_to_srgb(aces(c)), 1.0);
  }
  let f0 = mix(vec3<f32>(0.04), albedo, metal);
  let diffuse = albedo * (1.0 - metal);
  let a = rough * rough;
  let k = pow(rough + 1.0, 2.0) / 8.0;
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let ld = F.light[i].xyz;
    let li = F.light_col[i].rgb;
    let ndl = dot(n, ld);
    if (ndl <= 0.0) {
      continue;
    }
    let hv = normalize(ld + v);
    let ndh = max(dot(n, hv), 0.0);
    let vdh = max(dot(v, hv), 0.0);
    let f = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vdh, 5.0);
    let d = a * a / (PI * pow(ndh * ndh * (a * a - 1.0) + 1.0, 2.0));
    let g = (ndl / (ndl * (1.0 - k) + k)) * (ndv / (ndv * (1.0 - k) + k));
    let spec = f * (d * g / (4.0 * ndl * ndv + 1e-4));
    c = c + (diffuse * (vec3<f32>(1.0) - f) + spec * PI) * ndl * li;
  }
  let fr = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(1.0 - ndv, 5.0);
  let refl = reflect(-v, n);
  let ambient = around(n) * F.sky.w;
  c = c + (diffuse * ambient * (vec3<f32>(1.0) - fr) + fr * env(refl, rough)) * ao;
  c = c + emissive;
  if (F.key.w > 0.5) {
    return vec4<f32>(linear_to_srgb(neutral(c)), 1.0);
  }
  return vec4<f32>(linear_to_srgb(aces(c)), 1.0);
}
