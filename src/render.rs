// Modulo de renderizado (wgpu).

use crate::world::{Level, AIR};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

pub const CHUNK: usize = 16;

pub const SHADER_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    // 1.0 = GL_EXP (rd-132211); 0.0 = la cuadratica de la familia nueva
    fog_exp: f32,
    // 1.0 = GL_LINEAR (0.0.14a base); start/end en bloques.
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    // Distancia en el eje de la vista (|z_eye|): es la que usa glFog, no la
    // distancia euclidea.
    @location(2) fogz: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    o.fogz = clip.w;
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    // GL_ALPHA_TEST con GL_GREATER 0.5: el original descarta el texel, no lo
    // mezcla. Es lo que recorta las hojas del arbusto (tile 15 del atlas).
    if (c.a < 0.5) {
        discard;
    }
    let dist = max(v.fogz, 0.0);
    var fog = 1.0 - exp(-dist * dist * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) {
        fog = 1.0 - exp(-dist * u.fog_density);
    }
    if (u.fog_linear > 0.5) {
        fog = clamp((dist - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0);
    }
    let rgb = mix(c.rgb * v.shade, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return vec4<f32>(rgb, 1.0);
}
"#;

// Terreno con alpha-test para la malla recortada (hojas, arbusto y plantas) y
// las particulas. La niebla se calcula en el vertice (son quads de 1 bloque):
// el exp por pixel salia caro en la GPU del telefono y daba el mismo color.
pub const TERRAIN_SHADER_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) fog: f32,
};

fn niebla(dist: f32) -> f32 {
    let d = max(dist, 0.0);
    var fog = 1.0 - exp(-d * d * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) {
        fog = 1.0 - exp(-d * u.fog_density);
    }
    if (u.fog_linear > 0.5) {
        fog = clamp((d - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0);
    }
    return clamp(fog, 0.0, 1.0);
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    o.fog = niebla(clip.w);
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    if (c.a < 0.5) {
        discard;
    }
    let rgb = mix(c.rgb * v.shade, u.fog_color.rgb, v.fog);
    return vec4<f32>(rgb, 1.0);
}
"#;

// Misma pasada para la malla opaca (piedra, tierra, tablones...): sin discard
// ni alpha-test, asi la GPU hace el depth-test temprano y se salta el pixel
// tapado antes de muestrear la textura. Era el grueso del coste de relleno.
pub const TERRAIN_OPACO_SHADER_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) fog: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    let d = max(clip.w, 0.0);
    var fog = 1.0 - exp(-d * d * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) {
        fog = 1.0 - exp(-d * u.fog_density);
    }
    if (u.fog_linear > 0.5) {
        fog = clamp((d - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0);
    }
    o.fog = clamp(fog, 0.0, 1.0);
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    let rgb = mix(c.rgb * v.shade, u.fog_color.rgb, v.fog);
    return vec4<f32>(rgb, 1.0);
}
"#;

// Particulas de particles.png (humo y gotas de 0.27): el alfa sale de la
// textura y el color de `shade`, sin el alpha-test del atlas de terreno.
pub const ALPHA_TEX_SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) fogz: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    o.fogz = clip.w;
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    if (c.a < 0.01) { discard; }
    let dist = max(v.fogz, 0.0);
    var fog = 1.0 - exp(-dist * dist * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) { fog = 1.0 - exp(-dist * u.fog_density); }
    if (u.fog_linear > 0.5) { fog = clamp((dist - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0); }
    let rgb = mix(c.rgb * v.shade, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return vec4<f32>(rgb, c.a);
}
"#;

// Lluvia de 0.27: rain.png tiene alfa propio y se mezcla normal; `shade` lleva
// el alfa por columna que calcula a/d.d(float).
pub const RAIN_SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) fogz: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    o.fogz = clip.w;
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    if (c.a < 0.01) { discard; }
    let dist = max(v.fogz, 0.0);
    var fog = 1.0 - exp(-dist * dist * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) { fog = 1.0 - exp(-dist * u.fog_density); }
    if (u.fog_linear > 0.5) { fog = clamp((dist - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0); }
    let rgb = mix(c.rgb, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return vec4<f32>(rgb, c.a * v.shade);
}
"#;

// Segundo pase aditivo de PrimedTnt.render: un cubo blanco sin textura cuyo
// alfa parpadea con la mecha.
pub const TNT_ALPHA_SHADER: &str = r#"
struct U { view_proj: mat4x4<f32> };
@group(0) @binding(0) var<uniform> u: U;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) shade: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.shade = shade;
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 1.0, 1.0, v.shade);
}
"#;

// Agua y lava de c0.0.12a: misma geometria que el terreno, pero el color sale
// con el alfa del atlas y se mezcla con lo que hay detras. La textura importada
// de c0.0.13a_03 se ajusta a la transparencia de c0.0.12a en parchear el atlas.
pub const LIQUID_SHADER_WGSL: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    time: f32,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
    @location(2) fogz: f32,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) shade: f32) -> VOut {
    var o: VOut;
    let clip = u.view_proj * vec4<f32>(pos, 1.0);
    o.clip = clip;
    o.uv = uv;
    o.shade = shade;
    o.fogz = clip.w;
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    if (c.a < 0.01) { discard; }
    let dist = max(v.fogz, 0.0);
    var fog = 1.0 - exp(-dist * dist * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) {
        fog = 1.0 - exp(-dist * u.fog_density);
    }
    if (u.fog_linear > 0.5) {
        fog = clamp((dist - u.fog_start) / max(u.fog_end - u.fog_start, 0.0001), 0.0, 1.0);
    }
    // El jar de 0.30-s pinta el agua y la lava con su brillo fijo por cara
    // (0.5/0.8/0.6) y el alfa del atlas, sin onda de tiempo. La onda anterior
    // cambiaba el tono un 7% arriba y abajo y no existe en el original.
    let rgb = mix(c.rgb * v.shade, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return vec4<f32>(rgb, c.a);
}
"#;

// Resaltado del bloque apuntado. Modo romper: una sola cara, la que se esta
// mirando, con una capa blanca translucida (no se enciende el bloque entero).
// Modo construir: el bloque elegido dibujado con terrain.png en la casilla donde
// caeria, con blending normal y escribiendo profundidad para que se vea macizo.
// El shader sirve para los dos: el velo usa un texel blanco de 1x1 y el preview
// el atlas, con el color uniforme modulando brillo y alfa.
pub const HIT_SHADER: &str = r#"
struct HitU { view_proj: mat4x4<f32>, model: mat4x4<f32>, color: vec4<f32>, };
@group(0) @binding(0) var<uniform> u: HitU;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) shade: f32,
};
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) s: f32) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * u.model * vec4<f32>(p, 1.0);
    o.uv = uv;
    o.shade = s;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    // El atlas corta las hojas con alfa; el texel blanco del velo siempre pasa.
    if (c.a < 0.5) { discard; }
    return vec4<f32>(c.rgb * v.shade * u.color.rgb, u.color.a);
}
"#;

// Modelos de personaje (zombis): piel char.png y el mismo esquema de niebla que
// el terreno (la capa 0 va sin niebla; la capa 1 usa el uniform oscuro). El
// original tambien mete a los zombis sin luz en la pasada de niebla.
pub const MODEL_SHADER: &str = r#"
struct MU {
    view_proj: mat4x4<f32>,
    fog_color: vec4<f32>,
    camera_pos: vec4<f32>,
    fog_density: f32,
    fog_exp: f32,
    _pad: vec2<f32>,
};
@group(0) @binding(0) var<uniform> u: MU;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
struct VIn {
    @location(0) p: vec3<f32>,
    @location(1) uv: vec2<f32>,
    // Creeper.getBrightness del jar: glColor3f con su pulso por salud.
    @location(2) shade: f32,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) fogz: f32,
    @location(2) shade: f32,
};
@vertex fn vs(v: VIn) -> VOut {
    var o: VOut;
    o.clip = u.view_proj * vec4<f32>(v.p, 1.0);
    o.uv = v.uv;
    o.fogz = o.clip.w;
    o.shade = v.shade;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
    let c = sample_fog(v);
    return vec4<f32>(c, 1.0);
}
// Segundo pase del destello de dano: Mob.render redibuja el modelo con
// glColor4f(1,1,1,0.75), blending aditivo (GL_SRC_ALPHA, GL_ONE) y sin
// escribir profundidad. El alfa 0.75 va en el color del fragmento y el
// factor SrcAlpha lo usa para atenuar el blanco que se suma.
@fragment fn fs_brillo(v: VOut) -> @location(0) vec4<f32> {
    // Mob.render fija glColor4f(1,1,1,0.75) para el destello: el pulso del
    // creeper no tiñe este segundo pase.
    let c = sample_fog_tint(v, 1.0);
    return vec4<f32>(c, 0.75);
}
fn sample_fog(v: VOut) -> vec3<f32> {
    return sample_fog_tint(v, v.shade);
}
fn sample_fog_tint(v: VOut, tint: f32) -> vec3<f32> {
    let c = sample_textura(v) * tint;
    let dist = max(v.fogz, 0.0);
    var fog = 1.0 - exp(-dist * dist * u.fog_density * u.fog_density);
    if (u.fog_exp > 0.5) {
        fog = 1.0 - exp(-dist * u.fog_density);
    }
    return mix(c, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
}
fn sample_textura(v: VOut) -> vec3<f32> {
    let c = textureSample(tex, samp, v.uv);
    // La piel del esqueleto trae el cuerpo transparente y el creeper trozos
    // recortados: sin el corte de alfa el texel transparente sale negro.
    if (c.a < 0.5) { discard; }
    return c.rgb;
}
"#;

// Caras en el orden de hit_cube_vertices (0 arriba, 1 abajo, 2 +x, 3 -x,
// 4 +z, 5 -z) llevadas a la numeracion de Tile.textura, y su brillo fijo como
// en la malla del chunk: arriba/abajo 1.0, lados z 0.8, lados x 0.6.
const HIT_CARA_TILE: [usize; 6] = [1, 0, 5, 4, 3, 2];
const HIT_CARA_BRILLO: [f32; 6] = [1.0, 1.0, 0.6, 0.6, 0.8, 0.8];

// UV de las 4 esquinas de cada cara, en el mismo orden que sus vertices y con
// el mismo reparto que Tile.renderFace (el de legacy::mesh::CARAS).
const HIT_CARA_UV: [[[f32; 2]; 4]; 6] = [
    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
];

// 0.0.13a: caja negra de aristas finas alrededor del bloque apuntado. Cada
// arista son dos quads perpendiculares (asi se ve desde cualquier angulo) y se
// emiten en los dos sentidos porque el pipeline descarta caras traseras.
fn outline_vertices((bx, by, bz): (i32, i32, i32)) -> Vec<Vertex> {
    let t = 0.02f32;
    let e = 0.002f32;
    let (x0, y0, z0) = (bx as f32 - e, by as f32 - e, bz as f32 - e);
    let (x1, y1, z1) = (bx as f32 + 1.0 + e, by as f32 + 1.0 + e, bz as f32 + 1.0 + e);
    let mut out: Vec<Vertex> = Vec::new();
    let mut quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| {
        let p = [a, b, c, d];
        for i in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { pos: p[i], uv: [0.0, 0.0], shade: 1.0 });
        }
    };
    // Aristas en X.
    for (y, z) in [(y0, z0), (y0, z1), (y1, z0), (y1, z1)] {
        quad([x0, y, z], [x1, y, z], [x1, y + t, z], [x0, y + t, z]);
        quad([x0, y, z], [x1, y, z], [x1, y, z + t], [x0, y, z + t]);
    }
    // Aristas en Y.
    for (x, z) in [(x0, z0), (x0, z1), (x1, z0), (x1, z1)] {
        quad([x, y0, z], [x, y1, z], [x + t, y1, z], [x + t, y0, z]);
        quad([x, y0, z], [x, y1, z], [x, y1, z + t], [x, y0, z + t]);
    }
    // Aristas en Z.
    for (x, y) in [(x0, y0), (x0, y1), (x1, y0), (x1, y1)] {
        quad([x, y, z0], [x, y, z1], [x + t, y, z1], [x + t, y, z0]);
        quad([x, y, z0], [x, y, z1], [x, y + t, z1], [x, y + t, z0]);
    }
    out
}

// renderHit con mode 1 dibuja `Tile.tiles[tileType].render` en la casilla
// contigua: el bloque elegido con su textura, sus brillos por cara y blending
// normal. `bloque` elige el preview; para la seleccion de una sola cara esta
// hit_face_vertices.
fn hit_cube_vertices((bx, by, bz): (i32, i32, i32), bloque: Option<u8>) -> [Vertex; 36] {
    let esquinas: [[[f32; 3]; 4]; 6] = [
        [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        // Mismo sentido que las otras cinco caras (las traseras se descartan).
        [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    ];
    let duv = 0.0624375f32;
    let mut out = [Vertex { pos: [0.0; 3], uv: [0.0, 0.0], shade: 1.0 }; 36];
    for (fi, c) in esquinas.iter().enumerate() {
        let (u0, v0, brillo, uvs) = match bloque {
            Some(id) => {
                let tex = hud_textura(id, HIT_CARA_TILE[fi]);
                (
                    (tex % 16) as f32 / 16.0,
                    (tex / 16) as f32 / 16.0,
                    HIT_CARA_BRILLO[fi],
                    HIT_CARA_UV[fi],
                )
            }
            // Velo blanco: da igual la UV (el bind group es un texel blanco).
            None => (0.0, 0.0, 1.0, [[0.0, 0.0]; 4]),
        };
        for (vi, p) in c.iter().enumerate() {
            out[fi * 6 + vi] = Vertex {
                pos: [bx as f32 + p[0], bz as f32 + p[1], by as f32 + p[2]],
                uv: [u0 + uvs[vi][0] * duv, v0 + uvs[vi][1] * duv],
                shade: brillo,
            };
        }
        out[fi * 6 + 4] = out[fi * 6];
        out[fi * 6 + 5] = out[fi * 6 + 2];
    }
    out
}

// Cubo del overlay de rotura: las 6 caras con la misma textura de grieta,
// escaladas 1.01 alrededor del centro del bloque, como el glScalef(1.01) del
// jar. El brillo por cara es el mismo de la malla del terreno.
fn crack_cube_vertices((bx, by, bz): (i32, i32, i32), tex: u32) -> [Vertex; 36] {
    let esquinas: [[[f32; 3]; 4]; 6] = [
        [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    ];
    let duv = 0.0624375f32;
    let u0 = (tex % 16) as f32 / 16.0;
    let v0 = (tex / 16) as f32 / 16.0;
    let mut out = [Vertex { pos: [0.0; 3], uv: [0.0, 0.0], shade: 1.0 }; 36];
    for (fi, c) in esquinas.iter().enumerate() {
        for (vi, p) in c.iter().enumerate() {
            out[fi * 6 + vi] = Vertex {
                pos: [
                    bx as f32 + 0.5 + (p[0] - 0.5) * 1.01,
                    bz as f32 + 0.5 + (p[1] - 0.5) * 1.01,
                    by as f32 + 0.5 + (p[2] - 0.5) * 1.01,
                ],
                uv: [
                    u0 + HIT_CARA_UV[fi][vi][0] * duv,
                    v0 + HIT_CARA_UV[fi][vi][1] * duv,
                ],
                // La grieta no lleva sombreado por cara: en el jar Tile.a solo
                // emite vertices y el color glColor4f(1,1,1,0.5) vale para las
                // seis caras. Con el brillo del terreno (0.6 en los laterales)
                // el 2*src*dst del blend dejaba el bloque a media luz.
                shade: 1.0,
            };
        }
        out[fi * 6 + 4] = out[fi * 6];
        out[fi * 6 + 5] = out[fi * 6 + 2];
    }
    out
}

// El arbusto no es un cubo: Bush.render son dos planos cruzados. El preview de
// colocacion llama al mismo render, asi que tiene que salir la planta y no una
// cara de bloque con hojas. Se emiten los dos sentidos de cada plano porque el
// pipeline descarta las caras traseras.
fn hit_bush_vertices((bx, by, bz): (i32, i32, i32)) -> Vec<Vertex> {
    let tex = 15u32;
    let u0 = (tex % 16) as f32 / 16.0;
    let v0 = (tex / 16) as f32 / 16.0;
    let duv = 0.0624375f32;
    let mut out = Vec::with_capacity(24);
    for r in 0..2usize {
        let a = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
        let xa = a.sin() * 0.5;
        let za = a.cos() * 0.5;
        let (x0, x1) = (bx as f32 + 0.5 - xa, bx as f32 + 0.5 + xa);
        let (z0, z1) = (bz as f32 + 0.5 - za, bz as f32 + 0.5 + za);
        let (y0, y1) = (by as f32, by as f32 + 1.0);
        let quad = [
            ([x0, y1, z0], [u0 + duv, v0]),
            ([x1, y1, z1], [u0, v0]),
            ([x1, y0, z1], [u0, v0 + duv]),
            ([x0, y0, z0], [u0 + duv, v0 + duv]),
        ];
        for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { pos: quad[e].0, uv: quad[e].1, shade: 1.0 });
        }
    }
    out
}

fn hit_vertices((bx, by, bz): (i32, i32, i32), bloque: Option<u8>) -> Vec<Vertex> {
    match bloque {
        Some(6) => hit_bush_vertices((bx, by, bz)),
        None => hit_cube_vertices((bx, by, bz), None).to_vec(),
        Some(id) => hit_cube_vertices((bx, by, bz), Some(id)).to_vec(),
    }
}

// Vertices (2 triangulos) de la cara indicada de un bloque, con la textura y el
// brillo que le tocarian en la malla del chunk. Misma tabla de caras que
// build_chunk_mesh: si se toca una hay que tocar la otra.
fn hit_face_vertices((bx, by, bz): (i32, i32, i32), n: (i32, i32, i32)) -> [Vertex; 6] {
    let faces: [(i32, i32, i32, f32, (i32, i32, i32), [[f32; 3]; 4]); 6] = [
        (0, 0, 1, 1.0, (0, 0, 0), [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
        (0, 0, -1, 1.0, (0, 0, -1), [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
        (1, 0, 0, 0.6, (1, 0, 0), [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]]),
        (-1, 0, 0, 0.6, (-1, 0, 0), [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]),
        (0, 1, 0, 0.8, (0, 1, 0), [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]),
        (0, -1, 0, 0.8, (0, -1, 0), [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
    ];
    let fi = match n {
        (0, 0, 1) => 0,
        (0, 0, -1) => 1,
        (1, 0, 0) => 2,
        (-1, 0, 0) => 3,
        (0, 1, 0) => 4,
        (0, -1, 0) => 5,
        // Normal cero: el ojo esta dentro del bloque. El original dibuja la inferior.
        _ => 1,
    };
    let (_, _, _, _, _, corners) = faces[fi];
    // Un unico texel para toda la cara y sin brillo, como el original: renderFace
    // solo emite vertices, asi que el velo lleva la coordenada que quedo puesta
    // (0,0) en los 4 y el color del glColor4f. Antes se texturizaba la cara y se
    // elegia el tile por altura, y en un lateral del borde superior salia la
    // textura de arriba: parecia una capa blanca puesta encima del bloque.
    let shade = 1.0;
    let uv = [0.0, 0.0];
    // La cara va unos micrones por delante del bloque. Compartir plano con la
    // cara del chunk hacia que ambos fragmentos compitieran por el mismo valor de
    // profundidad (z-fighting); separarlos 1 mm es imperceptible a simple vista y
    // deja la capa siempre delante, sin tocar el depth bias de la GPU.
    let eps = 0.001f32;
    let off = [
        n.0 as f32 * eps,
        n.2 as f32 * eps,
        n.1 as f32 * eps,
    ];
    let mut p = [Vertex { pos: [0.0; 3], uv, shade }; 4];
    for (ci, c) in corners.iter().enumerate() {
        p[ci] = Vertex {
            pos: [
                bx as f32 + c[0] + off[0],
                bz as f32 + c[1] + off[1],
                by as f32 + c[2] + off[2],
            ],
            uv,
            shade,
        };
    }
    [p[0], p[1], p[2], p[0], p[2], p[3]]
}

// Overlay de texto (F3). Los vertices llegan ya en coordenadas de recorte, asi que
// el vertex shader no transforma nada y el fragment shader solo devuelve el color.
// Texto del HUD con la fuente del jar: muestrea default.gif y tinta con el
// color uniforme, como Tesselator con GL_MODULATE y el glColor de Font.
pub const TEXT_SHADER: &str = r#"
struct TU { color: vec4<f32>, };
@group(0) @binding(0) var<uniform> u: TU;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) shade: f32 };
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) s: f32) -> VOut {
    var o: VOut;
    o.clip = vec4<f32>(p, 1.0);
    o.uv = uv;
    o.shade = s;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(tex, samp, v.uv);
    if (c.a < 0.5) { discard; }
    return vec4<f32>(u.color.rgb * v.shade * c.rgb, u.color.a * c.a);
}
"#;

pub const UI_SHADER: &str = r#"
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) c: vec4<f32>) -> VOut {
    var o: VOut;
    o.clip = vec4<f32>(p, 1.0);
    o.color = c;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> { return v.color; }
"#;

// Overlay con color por vertice: la tarjeta de "captura realizada" necesita
// varios colores en el mismo draw (panel, borde, insignia y textos), y el
// pipeline de UI usa un unico color uniforme.
pub const UI_COLOR_SHADER: &str = r#"
struct VOut { @builtin(position) clip: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) c: vec4<f32>) -> VOut {
    var o: VOut;
    o.clip = vec4<f32>(p, 1.0);
    o.color = c;
    return o;
}
@fragment fn fs(v: VOut) -> @location(0) vec4<f32> { return v.color; }
"#;

// Vertices reservados para el overlay (cada pixel del glifo son 6 vertices).
const UI_MAX_VERTS: usize = 32768;

// Fuente 5x7 minima: solo lo que necesita el contador.
const FONT_CHARS: &[(char, [u8; 7])] = &[
    ('0', [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110]),
    ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('2', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('3', [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110]),
    ('4', [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010]),
    ('5', [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110]),
    ('6', [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
    ('7', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000]),
    ('8', [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110]),
    ('9', [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100]),
    ('.', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110]),
    (',', [0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110, 0b00100]),
    (':', [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00110, 0b00000]),
    ('-', [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000]),
    ('/', [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000]),
    ('a', [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111]),
    ('b', [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b11110]),
    ('c', [0b00000, 0b00000, 0b01110, 0b10001, 0b10000, 0b10001, 0b01110]),
    ('d', [0b00001, 0b00001, 0b01101, 0b10011, 0b10001, 0b10001, 0b01111]),
    ('e', [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110]),
    ('f', [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000]),
    ('g', [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110]),
    ('h', [0b10000, 0b10000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001]),
    ('i', [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('j', [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('k', [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010]),
    ('l', [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('m', [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10001, 0b10001]),
    ('n', [0b00000, 0b00000, 0b10110, 0b11001, 0b10001, 0b10001, 0b10001]),
    ('o', [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('p', [0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000]),
    ('q', [0b00000, 0b00000, 0b01101, 0b10011, 0b01111, 0b00001, 0b00001]),
    ('r', [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000]),
    ('s', [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110]),
    ('t', [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110]),
    ('u', [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101]),
    ('v', [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('w', [0b00000, 0b00000, 0b10001, 0b10001, 0b10101, 0b10101, 0b01010]),
    ('x', [0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001]),
    ('y', [0b00000, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110]),
    ('z', [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111]),
    ('F', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('P', [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000]),
    ('S', [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
    ('A', [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('B', [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110]),
    ('C', [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110]),
    ('D', [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110]),
    ('E', [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
    ('G', [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111]),
    ('H', [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
    ('I', [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
    ('J', [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100]),
    ('K', [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
    ('L', [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111]),
    ('M', [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001]),
    ('N', [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001]),
    ('O', [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('Q', [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101]),
    ('R', [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001]),
    ('T', [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('U', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
    ('V', [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100]),
    ('W', [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010]),
    ('X', [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001]),
    ('Y', [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100]),
    ('Z', [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111]),
    ('+', [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000]),
    ('!', [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100]),
    ('?', [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100]),
    ('(', [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010]),
    (')', [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000]),
    ('\'', [0b00100, 0b00100, 0b00010, 0b00000, 0b00000, 0b00000, 0b00000]),
    ('"', [0b01010, 0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000]),
    ('_', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111]),
    ('%', [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011]),
    ('&', [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101]),
    ('=', [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000]),
    ('*', [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000]),
    (';', [0b00000, 0b00110, 0b00110, 0b00000, 0b00110, 0b00110, 0b00100]),
    ('[', [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110]),
    (']', [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110]),
];

// Genera los triangulos del texto en coordenadas de recorte. Cada pixel encendido
// de la fuente es un quad de lado `p` pixeles de PANTALLA (usando el ancho y el alto
// reales para que el glifo no salga estirado por el aspecto de la ventana).
fn ui_text_quads(text: &str, width: u32, height: u32, y0: f32) -> Vec<f32> {
    let p = 3.0f32;
    let margin = 8.0f32;
    const BLANCO: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let mut out: Vec<f32> = Vec::new();
    let mut cx = margin;
    let mut cy = 0.0f32;
    for ch in text.chars() {
        // Segunda linea (coordenadas debajo del FPS) sin tocar la fuente.
        if ch == '\n' {
            cx = margin;
            // El glifo mide 7 px a escala 3: 26 px deja aire entre lineas.
            cy += 26.0;
            continue;
        }
        if let Some((_, rows)) = FONT_CHARS.iter().find(|(c, _)| *c == ch) {
            for (r, bits) in rows.iter().enumerate() {
                for c in 0..5u32 {
                    if *bits & (1u8 << (4 - c)) != 0 {
                        let x0 = -1.0 + (cx + c as f32 * p) * dx;
                        let py = 1.0 - (margin + y0 + cy + r as f32 * p) * dy;
                        let x1 = x0 + p * dx;
                        let y1 = py - p * dy;
                        let cuad = |x: f32, y: f32| [x, y, 0.0, BLANCO[0], BLANCO[1], BLANCO[2], BLANCO[3]];
                        let (a, b, d, e) = (cuad(x0, py), cuad(x1, py), cuad(x1, y1), cuad(x0, y1));
                        out.extend_from_slice(&a);
                        out.extend_from_slice(&b);
                        out.extend_from_slice(&d);
                        out.extend_from_slice(&a);
                        out.extend_from_slice(&d);
                        out.extend_from_slice(&e);
                    }
                }
            }
        }
        cx += 6.0 * p;
    }
    out
}

// Texto con la fuente real del jar (default.gif) para el HUD de Classic.
// Font.java pinta el glifo entero de 8x8 y avanza por charWidths, con una copia
// oscura desplazada 1 px (drawShadow). Aqui los vertices llevan la UV del glifo
// y el brillo: 1.0 el texto y 0.247 la sombra ((0xFFFFFF & 0xFCFCFC) >> 2).
const FUENTE_SOMBRA: f32 = 0.247;

/// Anchos de la fuente del jar (default.gif), como Font.java original: avanza
/// hasta la primera columna vacia. Los glifos del jar empiezan en la columna 0
/// y su propio ancho ya lleva el hueco de separacion (la 'i' ocupa 1 columna y
/// avanza 2; 'n' ocupa 5 y avanza 6; ':' y '.' avanzan 2).
fn fuente_anchos(rgba: &[u8], w: usize, h: usize) -> [u8; 128] {
    let mut anchos = [0u8; 128];
    for i in 0..128usize {
        let xt = i % 16;
        let yt = i / 16;
        let mut n3 = 0usize;
        let mut vacia = false;
        while n3 < 8 && !vacia {
            vacia = true;
            let px = xt * 8 + n3;
            if px < w {
                for y in 0..8usize {
                    let py = yt * 8 + y;
                    if py < h && rgba[(py * w + px) * 4 + 2] > 128 {
                        vacia = false;
                        break;
                    }
                }
            }
            n3 += 1;
        }
        anchos[i] = if i == 32 { 4 } else { n3 as u8 };
    }
    anchos
}

/// Anchos de la fuente de reserva (generate_fuente, glifos 5x7 centrados en su
/// celda de 8x8). Cada glifo ocupa hasta su ultima columna con pixel y avanza
/// una columna mas, para que nunca se pegue al siguiente: 'i' e 'I' (columnas
/// 1-3) avanzan 5; 'n', 'M' o '-' (0-4) avanzan 6; ':' y '.' (1-2) avanzan 4.
fn fuente_anchos_reserva(rgba: &[u8], w: usize, h: usize) -> [u8; 128] {
    let mut anchos = [0u8; 128];
    for i in 0..128usize {
        let xt = i % 16;
        let yt = i / 16;
        let mut ultima: i32 = -1;
        for x in 0..8usize {
            let px = xt * 8 + x;
            if px >= w {
                continue;
            }
            for y in 0..8usize {
                let py = yt * 8 + y;
                if py < h && rgba[(py * w + px) * 4 + 2] > 128 {
                    ultima = x as i32;
                    break;
                }
            }
        }
        let ancho = if i == 32 { 4 } else { (ultima + 2).max(2) as u8 };
        anchos[i] = ancho;
    }
    anchos
}

/// Ancho en unidades de GUI de un texto, ignorando los codigos de color.
fn ancho_texto(texto: &str, anchos: &[u8; 128]) -> f32 {
    let mut w = 0.0f32;
    let mut codigo = false;
    for ch in texto.chars() {
        if codigo {
            codigo = false;
            continue;
        }
        if ch == '&' {
            codigo = true;
            continue;
        }
        w += anchos[(ch as usize).min(127)] as f32;
    }
    w
}

/// Pinta un texto repartiendo cada trozo en la tanda de su color, como los
/// codigos del jar ("Score: &e0"): blanco por defecto, &e amarillo y &7 gris.
#[allow(clippy::too_many_arguments)]
fn repartir_texto(
    texto: &str,
    x_gui: f32,
    y_gui: f32,
    ancho: u32,
    alto: u32,
    fw: f32,
    fh: f32,
    esc: f32,
    anchos: &[u8; 128],
    sombra: bool,
    tv: &mut Vec<Vertex>,
    tv2: &mut Vec<Vertex>,
    tv3: &mut Vec<Vertex>,
) {
    // 0 = blanco, 1 = amarillo (&e), 2 = gris (&7).
    let mut color = 0u8;
    let mut x = x_gui;
    let mut resto = texto;
    loop {
        let (trozo, cola) = match resto.find('&') {
            Some(i) => (&resto[..i], Some(&resto[i..])),
            None => (resto, None),
        };
        if !trozo.is_empty() {
            let dst = match color {
                1 => &mut *tv2,
                2 => &mut *tv3,
                _ => &mut *tv,
            };
            fuente_quads(trozo, x, y_gui, ancho, alto, fw, fh, esc, anchos, sombra, dst);
            x += ancho_texto(trozo, anchos) * esc;
        }
        match cola {
            Some(t) if t.len() >= 2 => {
                color = match t.as_bytes()[1] {
                    b'e' => 1,
                    b'7' => 2,
                    b'f' => 0,
                    _ => color,
                };
                resto = &t[2..];
                if resto.is_empty() {
                    break;
                }
            }
            _ => break,
        }
    }
}

fn fuente_quads(
    texto: &str,
    x_gui: f32,
    y_gui: f32,
    ancho: u32,
    alto: u32,
    fw: f32,
    fh: f32,
    esc: f32,
    anchos: &[u8; 128],
    sombra: bool,
    out: &mut Vec<Vertex>,
) {
    let d = if sombra { 1.0 } else { 0.0 };
    let shade = if sombra { FUENTE_SOMBRA } else { 1.0 };
    fuente_quads_shade(
        texto, x_gui, y_gui, ancho, alto, fw, fh, esc, anchos, shade, d, d, out,
    );
}

/// Igual que `fuente_quads`, con el brillo y el desplazamiento de la sombra
/// elegidos por el llamante: el nombre del jar usa sombra 0x505050 desplazada
/// un pixel de fuente (escala incluida), no la sombra 0.247 del HUD.
#[allow(clippy::too_many_arguments)]
fn fuente_quads_shade(
    texto: &str,
    x_gui: f32,
    y_gui: f32,
    ancho: u32,
    alto: u32,
    fw: f32,
    fh: f32,
    esc: f32,
    anchos: &[u8; 128],
    shade: f32,
    dx: f32,
    dy: f32,
    out: &mut Vec<Vertex>,
) {
    let sh = 240.0f32;
    let sw = ancho as f32 * sh / alto.max(1) as f32;
    let mut cx = x_gui + dx;
    let cy = y_gui + dy;
    for ch in texto.chars() {
        let c = ch as usize;
        if c < 128 {
            let (u0, v0) = ((c % 16) as f32 * 8.0 / fw, (c / 16) as f32 * 8.0 / fh);
            let (u1, v1) = (u0 + 8.0 / fw, v0 + 8.0 / fh);
            let (x0, x1) = (cx, cx + 8.0 * esc);
            let (y0, y1) = (cy, cy + 8.0 * esc);
            let p = |px: f32, py: f32| [2.0 * px / sw - 1.0, 1.0 - 2.0 * py / sh, 0.5];
            let (a, b, d, e) = (p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1));
            let v = |pos: [f32; 3], uv: [f32; 2]| Vertex { pos, uv, shade };
            out.extend_from_slice(&[
                v(a, [u0, v0]), v(b, [u1, v0]), v(d, [u1, v1]),
                v(a, [u0, v0]), v(d, [u1, v1]), v(e, [u0, v1]),
            ]);
        }
        cx += anchos[c.min(127)] as f32 * esc;
    }
}

// Texto del HUD en coordenadas de la GUI del original (alto 240). Cada pixel
// de la fuente es una unidad de GUI, asi que a 854x480 la letra mide 8 px y a
// 1024x768 unos 25, como el default.gif del jar.
fn ui_rect(out: &mut Vec<f32>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4], width: u32, height: u32) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let x0 = -1.0 + x * dx;
    let x1 = -1.0 + (x + w) * dx;
    let y0 = 1.0 - y * dy;
    let y1 = 1.0 - (y + h) * dy;
    let v = |px: f32, py: f32| [px, py, 0.0, color[0], color[1], color[2], color[3]];
    let (a, b, d, e) = (v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1));
    out.extend_from_slice(&a);
    out.extend_from_slice(&b);
    out.extend_from_slice(&d);
    out.extend_from_slice(&a);
    out.extend_from_slice(&d);
    out.extend_from_slice(&e);
}

// Igual que `ui_rect`, pero con un color arriba y otro abajo: el velo de
// muerte del jar es un solo quad con gradiente, y pintarlo por bandas dejaba
// una costura de 1 px visible en cada union.
fn ui_rect_grad(
    out: &mut Vec<f32>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    arriba: [f32; 4],
    abajo: [f32; 4],
    width: u32,
    height: u32,
) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let x0 = -1.0 + x * dx;
    let x1 = -1.0 + (x + w) * dx;
    let y0 = 1.0 - y * dy;
    let y1 = 1.0 - (y + h) * dy;
    let v = |px: f32, py: f32, c: [f32; 4]| [px, py, 0.0, c[0], c[1], c[2], c[3]];
    let (a, b) = (v(x0, y0, arriba), v(x1, y0, arriba));
    let (d, e) = (v(x1, y1, abajo), v(x0, y1, abajo));
    out.extend_from_slice(&a);
    out.extend_from_slice(&b);
    out.extend_from_slice(&d);
    out.extend_from_slice(&a);
    out.extend_from_slice(&d);
    out.extend_from_slice(&e);
}

// Un segmento como quad girado: dos verteces a cada lado del eje.
fn segmento_ui(
    out: &mut Vec<f32>,
    a: (f32, f32),
    b: (f32, f32),
    grosor: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / largo * grosor * 0.5, dx / largo * grosor * 0.5);
    let dxn = 2.0 / width.max(1) as f32;
    let dyn_ = 2.0 / height.max(1) as f32;
    let v = |p: (f32, f32)| {
        [
            -1.0 + p.0 * dxn,
            1.0 - p.1 * dyn_,
            0.0,
            color[0],
            color[1],
            color[2],
            color[3],
        ]
    };
    let q = [
        (a.0 + nx, a.1 + ny),
        (b.0 + nx, b.1 + ny),
        (b.0 - nx, b.1 - ny),
        (a.0 - nx, a.1 - ny),
    ];
    for idx in [0usize, 1, 2, 0, 2, 3] {
        out.extend_from_slice(&v(q[idx]));
    }
}

// Reaparicion con la R: un destello azul y rayos que salen del centro y se
// apagan en medio segundo. `t` va de 1 (recien aparecido) a 0.
fn rayo_verts(out: &mut Vec<f32>, t: f32, width: u32, height: u32) {
    let t = t.clamp(0.0, 1.0);
    let p = 1.0 - t;
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let (cx, cy) = (w * 0.5, h * 0.45);
    // Velo de luz: el fogonazo va con la reaparicion y se apaga pronto, para
    // que el mundo se siga viendo detras de los rayos.
    let flash = ((t - 0.6) / 0.4).clamp(0.0, 1.0);
    // Oscurece los bordes para que los rayos se vean contra el cielo.
    let oscuro = [0.02, 0.04, 0.12, 0.55 * (1.0 - p)];
    let claro = [0.02, 0.04, 0.12, 0.0];
    let banda = h * 0.22;
    ui_rect_grad(out, 0.0, 0.0, w, banda, oscuro, claro, width, height);
    ui_rect_grad(out, 0.0, h - banda, w, banda, claro, oscuro, width, height);
    // Destello azul de la reaparicion.
    ui_rect(out, 0.0, 0.0, w, h, [0.55, 0.80, 1.0, 0.28 * flash], width, height);
    // Ruido barato y estable por fotograma: el rayo tiembla pero no salta.
    let mut semilla = 0x2545_f491u32 ^ ((p * 97.0) as u32).wrapping_mul(2654435761);
    let mut azar = move || {
        semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
        ((semilla >> 9) & 0xffff) as f32 / 65535.0
    };
    let opaco = (1.0 - p).powf(1.7);
    for i in 0..10 {
        let ang = i as f32 * std::f32::consts::TAU / 10.0 + (azar() - 0.5) * 0.5;
        let largo = w.min(h) * (0.45 + 0.5 * azar());
        let mut a = (cx, cy);
        let mut radio = 0.0;
        let paso = largo / 6.0;
        for k in 0..6 {
            radio += paso;
            let jx = (azar() - 0.5) * paso * 1.1;
            let jy = (azar() - 0.5) * paso * 1.1;
            let b = (cx + ang.cos() * radio + jx, cy + ang.sin() * radio * 0.8 + jy);
            let alfa = (1.0 - radio / largo).powf(0.7) * opaco;
            // Halo azul ancho y nucleo blanco: dos pasadas por segmento.
            segmento_ui(out, a, b, 9.0 * (1.0 - k as f32 / 8.0) + 2.0, [0.20, 0.62, 1.0, alfa * 0.85], width, height);
            segmento_ui(out, a, b, 2.6, [0.90, 0.98, 1.0, alfa], width, height);
            a = b;
        }
    }
}

fn ui_texto_color(out: &mut Vec<f32>, text: &str, width: u32, height: u32, x: f32, y: f32, escala: f32, color: [f32; 4]) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let mut cx = x;
    for ch in text.chars() {
        if let Some((_, rows)) = FONT_CHARS.iter().find(|(c, _)| *c == ch) {
            for (r, bits) in rows.iter().enumerate() {
                for c in 0..5u32 {
                    if *bits & (1u8 << (4 - c)) != 0 {
                        let px = cx + c as f32 * escala;
                        let py = y + r as f32 * escala;
                        ui_rect(out, px, py, escala, escala, color, width, height);
                    }
                }
            }
        }
        cx += 6.0 * escala;
    }
}

// Controles en pantalla para el port de Android: los mismos botones que Pocket
// Edition (stick a la izquierda, salto y acciones a la derecha) en vez de mitades
// invisibles de pantalla. La geometria la comparte `app.rs` para saber que dedo
// pulsa cada control, asi que dibujo y toque nunca se desalinean.
#[derive(Clone, Copy)]
pub struct TactilGeom {
    /// Centro y radio del stick de movimiento (abajo a la izquierda).
    pub stick: (f32, f32),
    pub stick_r: f32,
    /// Radio base del stick (el de escala 1.0). La velocidad al mover el dedo
    /// se mide con este radio para que agrandar la GUI no cambie la respuesta.
    pub stick_respuesta: f32,
    /// Salto abajo a la derecha; romper a su izquierda y colocar en diagonal.
    pub salto: (f32, f32),
    pub romper: (f32, f32),
    pub colocar: (f32, f32),
    pub boton_r: f32,
}

pub struct Tactil {
    pub geom: TactilGeom,
    /// Posicion del dedo que lleva el stick; el pomo se dibuja ahi.
    pub knob: (f32, f32),
    pub stick_activo: bool,
    pub salto: bool,
    pub romper: bool,
    pub colocar: bool,
    /// Botones de teclas extra (F3, G, TAB...), con su etiqueta.
    pub teclas: Vec<&'static str>,
    /// MINE y PLACE solo se dibujan si la build deja tocar bloques.
    pub acciones: bool,
}

/// Escala de la interfaz tactil (controles y barra rapida), en `RD_GUI_ESCALA`.
/// El menu del telefono la guarda en config.txt como `gui=`; 1.0 es el tamano
/// base del jar. Se limita para que los controles no se salgan de la pantalla.
pub fn escala_interfaz() -> f32 {
    std::env::var("RD_GUI_ESCALA")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.8, 1.5))
        .unwrap_or(1.0)
}

/// Radio de los botones de tecla de la fila de arriba.
fn tecla_r(height: f32) -> f32 {
    (height * 0.042).clamp(16.0, 46.0)
}

/// Centros de la fila de teclas extra, centrada en la parte superior. La
/// comparten el dibujo y `legacy::juego::toque`.
pub fn teclas_geometria(width: f32, height: f32, n: usize) -> Vec<(f32, f32, f32)> {
    teclas_geometria_k(width, height, n, escala_interfaz())
}

/// Igual que `teclas_geometria`, pero con la escala dada (para pruebas).
fn teclas_geometria_k(width: f32, height: f32, n: usize, k: f32) -> Vec<(f32, f32, f32)> {
    if n == 0 {
        return Vec::new();
    }
    let r = tecla_r(height) * k;
    // La primera linea del HUD (version a la izquierda, "Score" a la derecha)
    // vive en y=2..10 del espacio de 240. La fila va centrada arriba y baja lo
    // justo para no taparla.
    let y_texto = 10.0 * height / 240.0 + 4.0;
    let y = y_texto + r + 4.0;
    let paso = r * 2.25;
    let total = (n - 1) as f32 * paso;
    let x0 = width * 0.5 - total * 0.5;
    (0..n)
        .map(|i| (x0 + i as f32 * paso, y, r))
        .collect()
}

/// Casillas de la barra rapida en pixeles (0.0.19a y posteriores). La fila va
/// centrada abajo, como la dibuja `hud_hotbar_vertices`; sirve para que un toque
/// elija casilla.
pub fn barra_rects(width: u32, height: u32) -> [((f32, f32), (f32, f32)); 9] {
    barra_rects_k(width, height, escala_interfaz())
}

/// Casillas de la barra con una escala dada. Las casillas coinciden con el
/// fondo de 182x22 dibujado: borde de 1, huecos de 20 y anclaje en el centro
/// de abajo (240). La caja tactil es 10 unidades mas alta para el dedo.
fn barra_rects_k(width: u32, height: u32, k: f32) -> [((f32, f32), (f32, f32)); 9] {
    let alto = height.max(1) as f32;
    let sw = width as f32 * 240.0 / alto;
    let s = alto / 240.0;
    let mut out = [((0.0, 0.0), (0.0, 0.0)); 9];
    for (i, hueco) in out.iter_mut().enumerate() {
        // x0 del fondo = sw/2 - 91k; el primer hueco empieza en x0 + k y mide
        // 20k, igual que el marco de la casilla dibujada.
        let x = sw / 2.0 + (-90.0 + i as f32 * 20.0) * k;
        let y = 240.0 - 30.0 * k;
        *hueco = ((x * s, y * s), (20.0 * k * s, 30.0 * k * s));
    }
    out
}

/// Casillas del inventario abierto (0.0.20a y Select block), en pixeles.
pub fn inventario_rects(width: u32, height: u32, filas: usize, select_block: bool) -> Vec<((f32, f32), (f32, f32))> {
    let alto = height.max(1) as f32;
    let sw = width as f32 * 240.0 / alto;
    let s = alto / 240.0;
    let (cols, x0, y0) = if select_block {
        (INV_COLS_LATE, sw / 2.0 - 98.0, 65.0)
    } else {
        (INV_COLS_OLD, (sw - INV_ANCHO_OLD) / 2.0 + 10.0, 77.0)
    };
    let mut out = Vec::with_capacity(cols * filas);
    for i in 0..cols * filas {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        // `x0`/`y0` son el centro del cubo. La caja tactil del jar va de
        // n3 a n3+24 en x, pero de n4-12 a n4+12 en y con el cubo 5 abajo
        // del ancla: 24x24 desde (centro-10, centro-17).
        let (cx, cy) = (x0 + col * INV_PASO - 10.0, y0 + row * INV_PASO - 17.0);
        out.push(((cx * s, cy * s), (INV_PASO * s, INV_PASO * s)));
    }
    out
}

pub fn tactil_geometria(width: f32, height: f32) -> TactilGeom {
    tactil_geometria_k(width, height, escala_interfaz())
}

/// Geometria tactil con una escala dada. El radio visual y la zona sensible
/// crecen con k; la respuesta del stick se mide con el radio base.
fn tactil_geometria_k(width: f32, height: f32, k: f32) -> TactilGeom {
    let lado = width.min(height);
    // En un telefono el lado corto pasa de 1000 px y el stick queda en ~160 px
    // de radio, comodo para el pulgar; en una ventana pequena no baja de 56.
    // La escala de interfaz crece los radios sin que invadan toda la pantalla.
    let stick_base = (lado * 0.15).clamp(56.0, 190.0);
    let stick_r = (stick_base * k).min(lado * 0.35);
    let boton_r = ((lado * 0.082).clamp(34.0, 100.0) * k).min(lado * 0.18);
    let m = lado * 0.03 + 10.0;
    let salto = (width - m - boton_r, height - m - boton_r);
    TactilGeom {
        stick: (m + stick_r, height - m - stick_r),
        stick_r,
        stick_respuesta: stick_base,
        salto,
        romper: (salto.0 - boton_r * 2.3, salto.1),
        colocar: (salto.0 - boton_r * 1.15, salto.1 - boton_r * 1.9),
        boton_r,
    }
}

// Las coordenadas de estos tres helpers son pixeles de pantalla, como `ui_rect`.
const LADOS_CIRCULO: usize = 48;

fn ui_disco(out: &mut Vec<f32>, cx: f32, cy: f32, r: f32, color: [f32; 4], width: u32, height: u32) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let v = |x: f32, y: f32| [x, y, 0.0, color[0], color[1], color[2], color[3]];
    let centro = v(-1.0 + cx * dx, 1.0 - cy * dy);
    for i in 0..LADOS_CIRCULO {
        let a0 = i as f32 / LADOS_CIRCULO as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / LADOS_CIRCULO as f32 * std::f32::consts::TAU;
        out.extend_from_slice(&centro);
        out.extend_from_slice(&v(-1.0 + (cx + a0.cos() * r) * dx, 1.0 - (cy + a0.sin() * r) * dy));
        out.extend_from_slice(&v(-1.0 + (cx + a1.cos() * r) * dx, 1.0 - (cy + a1.sin() * r) * dy));
    }
}

fn ui_anillo(out: &mut Vec<f32>, cx: f32, cy: f32, r: f32, grosor: f32, color: [f32; 4], width: u32, height: u32) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let v = |x: f32, y: f32| [x, y, 0.0, color[0], color[1], color[2], color[3]];
    let (rin, rout) = (r - grosor * 0.5, r + grosor * 0.5);
    for i in 0..LADOS_CIRCULO {
        let a0 = i as f32 / LADOS_CIRCULO as f32 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / LADOS_CIRCULO as f32 * std::f32::consts::TAU;
        let p = |a: f32, rr: f32| v(-1.0 + (cx + a.cos() * rr) * dx, 1.0 - (cy + a.sin() * rr) * dy);
        let (a, b, d, e) = (p(a0, rin), p(a1, rin), p(a1, rout), p(a0, rout));
        out.extend_from_slice(&a);
        out.extend_from_slice(&b);
        out.extend_from_slice(&d);
        out.extend_from_slice(&a);
        out.extend_from_slice(&d);
        out.extend_from_slice(&e);
    }
}

/// Rectangulo con esquinas redondeadas, en pixeles. Los botones tactiles lo
/// usan para tener la misma silueta que los de Pocket Edition sin copiarlos:
/// esquinas suaves, relleno oscuro y borde claro.
fn ui_rect_redondo(
    out: &mut Vec<f32>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let r = r.min(w * 0.5).min(h * 0.5);
    if r <= 0.5 {
        ui_rect(out, x, y, w, h, color, width, height);
        return;
    }
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let v = |x: f32, y: f32| [x, y, 0.0, color[0], color[1], color[2], color[3]];
    const SEG: usize = 6;
    let mut pts: Vec<(f32, f32)> = Vec::with_capacity((SEG + 1) * 4);
    for (cx, cy, a0) in [
        (x + r, y + r, 180.0f32),
        (x + w - r, y + r, 270.0),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, 90.0),
    ] {
        for i in 0..=SEG {
            let a = (a0 + 90.0 * i as f32 / SEG as f32).to_radians();
            pts.push((cx + a.cos() * r, cy + a.sin() * r));
        }
    }
    let centro = v(
        -1.0 + (x + w * 0.5) * dx,
        1.0 - (y + h * 0.5) * dy,
    );
    for i in 0..pts.len() {
        let (ax, ay) = pts[i];
        let (bx, by) = pts[(i + 1) % pts.len()];
        out.extend_from_slice(&centro);
        out.extend_from_slice(&v(-1.0 + ax * dx, 1.0 - ay * dy));
        out.extend_from_slice(&v(-1.0 + bx * dx, 1.0 - by * dy));
    }
}

/// Segmento grueso entre dos puntos, para los iconos de los botones (pico,
/// flecha, cubo). En pixeles de pantalla, como el resto de la GUI tactil.
fn ui_segmento(
    out: &mut Vec<f32>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    grosor: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let v = |x: f32, y: f32| [x, y, 0.0, color[0], color[1], color[2], color[3]];
    let (mx, my) = (x1 - x0, y1 - y0);
    let len = (mx * mx + my * my).sqrt().max(0.001);
    let (nx, ny) = (-my / len * grosor * 0.5, mx / len * grosor * 0.5);
    let a = v(-1.0 + (x0 + nx) * dx, 1.0 - (y0 + ny) * dy);
    let b = v(-1.0 + (x1 + nx) * dx, 1.0 - (y1 + ny) * dy);
    let c = v(-1.0 + (x1 - nx) * dx, 1.0 - (y1 - ny) * dy);
    let d = v(-1.0 + (x0 - nx) * dx, 1.0 - (y0 - ny) * dy);
    out.extend_from_slice(&a);
    out.extend_from_slice(&b);
    out.extend_from_slice(&c);
    out.extend_from_slice(&a);
    out.extend_from_slice(&c);
    out.extend_from_slice(&d);
}

/// Triangulo relleno (puntas del pico, flechas, altavoz). Pixeles de pantalla.
fn ui_tri(
    out: &mut Vec<f32>,
    a: (f32, f32),
    b: (f32, f32),
    c: (f32, f32),
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let dx = 2.0 / width.max(1) as f32;
    let dy = 2.0 / height.max(1) as f32;
    let v = |p: (f32, f32)| [ -1.0 + p.0 * dx, 1.0 - p.1 * dy, 0.0, color[0], color[1], color[2], color[3] ];
    out.extend_from_slice(&v(a));
    out.extend_from_slice(&v(b));
    out.extend_from_slice(&v(c));
}

/// Arco grueso por segmentos, con angulos en grados y en sentido de pantalla
/// (0 a la derecha, 90 abajo). Sirve para el pico, el altavoz y el reinicio.
#[allow(clippy::too_many_arguments)]
fn ui_arco(
    out: &mut Vec<f32>,
    cx: f32,
    cy: f32,
    r: f32,
    a0: f32,
    a1: f32,
    pasos: usize,
    grosor: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let pasos = pasos.max(1);
    let mut prev = {
        let a = a0.to_radians();
        (cx + a.cos() * r, cy + a.sin() * r)
    };
    for i in 1..=pasos {
        let a = (a0 + (a1 - a0) * i as f32 / pasos as f32).to_radians();
        let p = (cx + a.cos() * r, cy + a.sin() * r);
        ui_segmento(out, prev.0, prev.1, p.0, p.1, grosor, color, width, height);
        ui_disco(out, p.0, p.1, grosor * 0.5, color, width, height);
        prev = p;
    }
}

/// Iconos de la fila superior (II, F3, TAB/TAB_FLECHA, M, R, F5, B, G). Todos
/// se dibujan centrados en la pastilla y sin texto: pause, bicho de
/// depuracion, jugadores (o flecha de disparo), altavoz, flecha de reinicio,
/// nube con lluvia, mochila y cara de creeper.
#[allow(clippy::too_many_arguments)]
fn ui_icono_mini(
    out: &mut Vec<f32>,
    etiqueta: &str,
    cx: f32,
    cy: f32,
    r: f32,
    color: [f32; 4],
    width: u32,
    height: u32,
) {
    let s = r * 0.62;
    let g = (r * 0.12).max(1.4);
    let bg = [0.05, 0.06, 0.09, 0.92];
    match etiqueta {
        "II" => {
            // Pausa: dos barras redondeadas y juntas. El hueco es de 0.16s
            // (antes 0.60s): se leen como pausa y no como dos palillos.
            let bw = s * 0.40;
            let bh = s * 1.20;
            let sep = s * 0.08;
            ui_rect_redondo(out, cx - sep - bw, cy - bh * 0.5, bw, bh, bw * 0.32, color, width, height);
            ui_rect_redondo(out, cx + sep, cy - bh * 0.5, bw, bh, bw * 0.32, color, width, height);
        }
        "F3" => {
            // Bicho: cuerpo, cabeza, antenas y patas.
            ui_disco(out, cx, cy + s * 0.10, s * 0.46, color, width, height);
            ui_disco(out, cx, cy - s * 0.38, s * 0.28, color, width, height);
            ui_segmento(out, cx - s * 0.16, cy - s * 0.56, cx - s * 0.34, cy - s * 0.86, g * 0.8, color, width, height);
            ui_segmento(out, cx + s * 0.16, cy - s * 0.56, cx + s * 0.34, cy - s * 0.86, g * 0.8, color, width, height);
            for k in [-0.22f32, 0.14, 0.46] {
                ui_segmento(out, cx - s * 0.34, cy + s * k, cx - s * 0.74, cy + s * (k + 0.16), g * 0.8, color, width, height);
                ui_segmento(out, cx + s * 0.34, cy + s * k, cx + s * 0.74, cy + s * (k + 0.16), g * 0.8, color, width, height);
            }
        }
        "TAB_FLECHA" => {
            // Arco y flecha de lado, girados 32° hacia arriba a la derecha:
            // arco curvo con las puntas finas y el centro grueso, cuerda tensa
            // y flecha con punta y plumas. Todo se dibuja en un sistema local
            // girado para que el conjunto quede inclinado y se lea mejor.
            let ang = 32.0f32.to_radians();
            let (sa, ca) = ang.sin_cos();
            let l = s * 0.90;
            let j = |x: f32, y: f32| -> (f32, f32) {
                let (x, y) = (x * l, y * l);
                (cx + x * ca + y * sa, cy - x * sa + y * ca - s * 0.02)
            };
            let pluma = [color[0], color[1], color[2], color[3] * 0.85];
            // Arco: circunferencia de lado que abre a la izquierda.
            let (acx, acy, radio, medio) = (0.10f32, 0.0f32, 0.62f32, 62.0f32);
            let punta = |a: f32| {
                let r = a.to_radians();
                j(acx + r.cos() * radio, acy + r.sin() * radio)
            };
            let (pt, pb) = (punta(-medio), punta(medio));
            // Cuerda entre las dos puntas.
            ui_segmento(
                out, pt.0, pt.1, pb.0, pb.1, (g * 0.55).max(1.0),
                [color[0], color[1], color[2], color[3] * 0.5], width, height,
            );
            // Arco: puntas finas, centro grueso.
            let pasos = 16usize;
            let mut prev = pt;
            ui_disco(out, pt.0, pt.1, (s * 0.048).max(0.8), color, width, height);
            for i in 1..=pasos {
                let t = i as f32 / pasos as f32;
                let p = punta(-medio + 2.0 * medio * t);
                let centro = 1.0 - (t * 2.0 - 1.0).abs();
                let grosor = (s * (0.095 + 0.115 * centro)).max(1.4);
                ui_segmento(out, prev.0, prev.1, p.0, p.1, grosor, color, width, height);
                ui_disco(out, p.0, p.1, (grosor * 0.5).max(0.8), color, width, height);
                prev = p;
            }
            // Asta de la flecha, atravesando el arco hacia la derecha.
            let (a0, a1) = (j(-0.78, 0.0), j(0.52, 0.0));
            ui_segmento(out, a0.0, a0.1, a1.0, a1.1, (s * 0.16).max(1.4), color, width, height);
            // Punta triangular.
            let (t1, t2, t3) = (j(0.46, -0.25), j(0.46, 0.25), j(1.0, 0.0));
            ui_tri(out, t1, t2, t3, color, width, height);
            // Plumas arriba y abajo.
            let (f1, f2, f3) = (j(-0.84, -0.02), j(-0.50, -0.32), j(-0.60, -0.02));
            ui_tri(out, f1, f2, f3, pluma, width, height);
            let (f4, f5, f6) = (j(-0.84, 0.02), j(-0.50, 0.32), j(-0.60, 0.02));
            ui_tri(out, f4, f5, f6, pluma, width, height);
        }
        "F2" => {
            // Camara: cuerpo redondeado, visor arriba, lente con aro y flash.
            let bw = s * 1.56;
            let bh = s * 1.02;
            let cuerpo_y = cy - bh * 0.34;
            ui_rect_redondo(out, cx - s * 0.46, cuerpo_y - s * 0.32, s * 0.62, s * 0.44, s * 0.14, color, width, height);
            ui_rect_redondo(out, cx - bw * 0.5, cuerpo_y, bw, bh, s * 0.22, color, width, height);
            let lente_y = cuerpo_y + bh * 0.50;
            ui_disco(out, cx, lente_y, s * 0.34, bg, width, height);
            ui_anillo(out, cx, lente_y, s * 0.34, (g * 1.15).max(1.4), color, width, height);
            ui_disco(out, cx, lente_y, s * 0.14, color, width, height);
            ui_disco(out, cx + bw * 0.31, cuerpo_y + bh * 0.24, s * 0.085, bg, width, height);
        }
        "TAB" => {
            // Dos siluetas: una delante y otra asomando detras.
            let lejos = [color[0], color[1], color[2], color[3] * 0.55];
            ui_disco(out, cx + s * 0.40, cy - s * 0.28, s * 0.24, lejos, width, height);
            ui_rect_redondo(out, cx + s * 0.12, cy - s * 0.02, s * 0.56, s * 0.44, s * 0.24, lejos, width, height);
            ui_disco(out, cx - s * 0.18, cy - s * 0.34, s * 0.30, color, width, height);
            ui_rect_redondo(out, cx - s * 0.66, cy - s * 0.02, s * 0.96, s * 0.52, s * 0.30, color, width, height);
        }
        "M" => {
            // Altavoz con dos ondas.
            ui_rect_redondo(out, cx - s * 0.78, cy - s * 0.22, s * 0.36, s * 0.44, g * 0.6, color, width, height);
            ui_tri(
                out,
                (cx - s * 0.50, cy - s * 0.22),
                (cx - s * 0.50, cy + s * 0.22),
                (cx - s * 0.10, cy + s * 0.56),
                color,
                width,
                height,
            );
            ui_tri(
                out,
                (cx - s * 0.50, cy - s * 0.22),
                (cx - s * 0.10, cy - s * 0.56),
                (cx - s * 0.10, cy + s * 0.56),
                color,
                width,
                height,
            );
            ui_arco(out, cx - s * 0.08, cy, s * 0.42, -48.0, 48.0, 6, g, color, width, height);
            ui_arco(out, cx - s * 0.08, cy, s * 0.78, -44.0, 44.0, 8, g, color, width, height);
        }
        "R" => {
            // Flecha circular de reinicio.
            ui_arco(out, cx, cy, s * 0.62, -210.0, 54.0, 12, g * 1.15, color, width, height);
            let a = 54.0f32.to_radians();
            let (px, py) = (cx + a.cos() * s * 0.62, cy + a.sin() * s * 0.62);
            let tang = (-a.sin(), a.cos());
            let rad = (a.cos(), a.sin());
            let c2 = (px + tang.0 * s * 0.22, py + tang.1 * s * 0.22);
            let p1 = (c2.0 + rad.0 * s * 0.36 - tang.0 * s * 0.30, c2.1 + rad.1 * s * 0.36 - tang.1 * s * 0.30);
            let p2 = (c2.0 - rad.0 * s * 0.36 - tang.0 * s * 0.30, c2.1 - rad.1 * s * 0.36 - tang.1 * s * 0.30);
            ui_tri(out, c2, p1, p2, color, width, height);
        }
        "F5" => {
            // Nube con gotas de lluvia.
            ui_disco(out, cx - s * 0.30, cy - s * 0.02, s * 0.30, color, width, height);
            ui_disco(out, cx + s * 0.04, cy - s * 0.24, s * 0.38, color, width, height);
            ui_disco(out, cx + s * 0.38, cy - s * 0.02, s * 0.28, color, width, height);
            ui_rect_redondo(out, cx - s * 0.52, cy - s * 0.04, s * 1.08, s * 0.30, s * 0.15, color, width, height);
            for ox in [-0.32f32, 0.02, 0.36] {
                ui_segmento(
                    out,
                    cx + s * ox,
                    cy + s * 0.36,
                    cx + s * (ox - 0.16),
                    cy + s * 0.74,
                    g * 0.9,
                    color,
                    width,
                    height,
                );
            }
        }
        "B" => {
            // Mochila: cuerpo, solapa, asa y hebilla.
            ui_arco(out, cx, cy - s * 0.42, s * 0.26, 180.0, 360.0, 6, g, color, width, height);
            ui_rect_redondo(out, cx - s * 0.56, cy - s * 0.42, s * 1.12, s * 1.16, s * 0.24, color, width, height);
            ui_rect_redondo(out, cx - s * 0.62, cy - s * 0.48, s * 1.24, s * 0.46, s * 0.22, color, width, height);
            ui_rect_redondo(out, cx - s * 0.62, cy - s * 0.14, s * 1.24, s * 0.12, 0.0, bg, width, height);
            ui_rect_redondo(out, cx - s * 0.12, cy - s * 0.16, s * 0.24, s * 0.30, g * 0.4, bg, width, height);
        }
        "G" => {
            // Cara de creeper: cuadro con ojos y boca recortados.
            ui_rect_redondo(out, cx - s * 0.66, cy - s * 0.66, s * 1.32, s * 1.32, s * 0.12, color, width, height);
            ui_rect_redondo(out, cx - s * 0.44, cy - s * 0.34, s * 0.28, s * 0.28, 0.0, bg, width, height);
            ui_rect_redondo(out, cx + s * 0.16, cy - s * 0.34, s * 0.28, s * 0.28, 0.0, bg, width, height);
            ui_rect_redondo(out, cx - s * 0.16, cy - s * 0.06, s * 0.32, s * 0.36, 0.0, bg, width, height);
            ui_rect_redondo(out, cx - s * 0.48, cy + s * 0.26, s * 0.32, s * 0.30, 0.0, bg, width, height);
            ui_rect_redondo(out, cx + s * 0.16, cy + s * 0.26, s * 0.32, s * 0.30, 0.0, bg, width, height);
        }
        _ => {
            // Texto de reserva para teclas futuras.
            let esc = (r / 26.0).max(0.7);
            let ancho = (etiqueta.chars().count() as f32 * 6.0 - 1.0) * esc;
            ui_texto_color(
                out,
                etiqueta,
                width,
                height,
                cx - ancho * 0.5,
                cy - 3.5 * esc,
                esc,
                color,
            );
        }
    }
}

fn tactil_quads(out: &mut Vec<f32>, t: &Tactil, width: u32, height: u32) {
    let g = t.geom;
    // Paleta de los controles: vidrio oscuro con borde claro. El pulsado sube
    // el azul y el brillo, como los botones de Bedrock, pero con formas propias.
    const FONDO: [f32; 4] = [0.030, 0.040, 0.060, 0.36];
    const BORDE: [f32; 4] = [1.0, 1.0, 1.0, 0.30];
    const PULSADO: [f32; 4] = [0.30, 0.58, 0.98, 0.62];
    const BORDE_PULSADO: [f32; 4] = [1.0, 1.0, 1.0, 0.62];
    const SOMBRA: [f32; 4] = [0.0, 0.0, 0.0, 0.22];
    const TINTA: [f32; 4] = [1.0, 1.0, 1.0, 0.92];

    // --- Stick: base circular, aro, cuatro puntas y pomo con sombra ---
    ui_disco(out, g.stick.0 + 2.0, g.stick.1 + 4.0, g.stick_r, SOMBRA, width, height);
    ui_disco(out, g.stick.0, g.stick.1, g.stick_r, FONDO, width, height);
    // Aro exterior y aro interior tenue: dos cerculos concentricos.
    ui_anillo(out, g.stick.0, g.stick.1, g.stick_r, (g.stick_r * 0.060).max(2.0), BORDE, width, height);
    ui_anillo(
        out,
        g.stick.0,
        g.stick.1,
        g.stick_r * 0.80,
        (g.stick_r * 0.022).max(1.2),
        [1.0, 1.0, 1.0, 0.10],
        width,
        height,
    );
    // Cuatro puntas de direccion (chevrones rellenos hacia fuera).
    for k in 0..4 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::FRAC_PI_2;
        let (s, c) = a.sin_cos();
        let (tx, ty) = (g.stick.0 + c * g.stick_r * 0.86, g.stick.1 + s * g.stick_r * 0.86);
        let (mx, my) = (g.stick.0 + c * g.stick_r * 0.68, g.stick.1 + s * g.stick_r * 0.68);
        let ancho = g.stick_r * 0.095;
        let (px, py) = (c * ancho, s * ancho);
        let (wx, wy) = (s * ancho * 1.05, -c * ancho * 1.05);
        ui_tri(
            out,
            (tx, ty),
            (mx + wx - px, my + wy - py),
            (mx - wx - px, my - wy - py),
            [1.0, 1.0, 1.0, 0.34],
            width,
            height,
        );
    }
    // Sin dedo el pomo se queda en el centro; con dedo, se separa como mucho un
    // 62% del radio para que no se salga del aro.
    let (mut kx, mut ky) = if t.stick_activo {
        (t.knob.0 - g.stick.0, t.knob.1 - g.stick.1)
    } else {
        (0.0, 0.0)
    };
    let d = (kx * kx + ky * ky).sqrt();
    let tope = g.stick_r * 0.62;
    if d > tope {
        kx *= tope / d;
        ky *= tope / d;
    }
    let kr = g.stick_r * 0.37;
    let pomo = if t.stick_activo {
        [0.97, 0.98, 1.0, 0.82]
    } else {
        [0.88, 0.90, 0.94, 0.50]
    };
    ui_disco(out, g.stick.0 + kx + 1.5, g.stick.1 + ky + 3.5, kr, SOMBRA, width, height);
    ui_disco(out, g.stick.0 + kx, g.stick.1 + ky, kr, pomo, width, height);
    ui_anillo(
        out,
        g.stick.0 + kx,
        g.stick.1 + ky,
        kr,
        (g.stick_r * 0.045).max(1.5),
        [0.06, 0.07, 0.10, if t.stick_activo { 0.62 } else { 0.45 }],
        width,
        height,
    );
    // Punto central y brillo interior del pomo.
    ui_disco(
        out,
        g.stick.0 + kx,
        g.stick.1 + ky,
        kr * 0.20,
        [0.08, 0.09, 0.13, if t.stick_activo { 0.42 } else { 0.26 }],
        width,
        height,
    );
    ui_disco(
        out,
        g.stick.0 + kx - kr * 0.28,
        g.stick.1 + ky - kr * 0.32,
        kr * 0.16,
        [1.0, 1.0, 1.0, 0.40],
        width,
        height,
    );

    // --- Botones de accion: cuadrados redondeados con icono centrado ---
    let mut boton = |c: (f32, f32), pulsado: bool, texto: &str, icono: u8| {
        let r = g.boton_r;
        let lado = r * 1.8;
        let esq = r * 0.52;
        let (f, b) = if pulsado {
            (PULSADO, BORDE_PULSADO)
        } else {
            (FONDO, BORDE)
        };
        ui_rect_redondo(
            out,
            c.0 - lado * 0.5 + 2.0,
            c.1 - lado * 0.5 + 4.0,
            lado,
            lado,
            esq,
            SOMBRA,
            width,
            height,
        );
        ui_rect_redondo(out, c.0 - lado * 0.5, c.1 - lado * 0.5, lado, lado, esq, b, width, height);
        ui_rect_redondo(
            out,
            c.0 - lado * 0.5 + 2.0,
            c.1 - lado * 0.5 + 2.0,
            lado - 4.0,
            lado - 4.0,
            (esq - 1.6).max(1.0),
            f,
            width,
            height,
        );
        let s = r * 0.98;
        let (gx, gy) = (c.0, c.1 - r * 0.16);
        let grosor = (s * 0.16).max(2.0);
        match icono {
            // Pico: mango de madera de abajo-izquierda a arriba-derecha y
            // cabeza de acero en media luna, con el centro grueso donde entra
            // el mango y las puntas afinadas.
            0 => {
                // Todo en TINTA: con la paleta en blanco el pico va entero en
                // blanco, sin mango de madera de color.
                let madera = TINTA;
                let ang = -50.0f32.to_radians();
                let (ux, uy) = (ang.cos(), ang.sin());
                let centro = (gx - s * 0.08, gy + s * 0.14);
                let radio = s * 0.56;
                let tope = (centro.0 + ux * radio, centro.1 + uy * radio);
                let base = (tope.0 - ux * s * 1.04, tope.1 - uy * s * 1.04);
                let grosor_mango = (s * 0.115).max(2.0);
                ui_segmento(
                    out,
                    base.0,
                    base.1,
                    tope.0,
                    tope.1,
                    grosor_mango,
                    madera,
                    width,
                    height,
                );
                ui_disco(out, base.0, base.1, grosor_mango * 0.5, madera, width, height);
                let pasos = 10usize;
                let (a0, a1) = (-114.0f32, 18.0f32);
                let mut prev = (0.0f32, 0.0f32);
                for i in 0..=pasos {
                    let t = i as f32 / pasos as f32;
                    let a = (a0 + (a1 - a0) * t).to_radians();
                    let pt = (centro.0 + a.cos() * radio, centro.1 + a.sin() * radio);
                    let g = (s * 0.155 * (0.52 + 0.48 * (std::f32::consts::PI * t).sin())).max(1.8);
                    if i > 0 {
                        ui_segmento(out, prev.0, prev.1, pt.0, pt.1, g, TINTA, width, height);
                    }
                    ui_disco(out, pt.0, pt.1, g * 0.5, TINTA, width, height);
                    prev = pt;
                }
            }
            // Cubo isometrico: tapa clara, cara izquierda media y derecha oscura.
            1 => {
                let cxp = gx;
                let cyp = gy + s * 0.02;
                let rad = s * 0.56;
                let top = (cxp, cyp - rad);
                let ur = (cxp + rad * 0.88, cyp - rad * 0.46);
                let dr = (cxp + rad * 0.88, cyp + rad * 0.46);
                let bot = (cxp, cyp + rad);
                let dl = (cxp - rad * 0.88, cyp + rad * 0.46);
                let ul = (cxp - rad * 0.88, cyp - rad * 0.46);
                let center = (cxp, cyp);
                ui_tri(out, top, ur, center, [1.0, 1.0, 1.0, 0.95], width, height);
                ui_tri(out, top, center, ul, [1.0, 1.0, 1.0, 0.80], width, height);
                ui_tri(out, ul, center, bot, [1.0, 1.0, 1.0, 0.42], width, height);
                ui_tri(out, center, dr, bot, [1.0, 1.0, 1.0, 0.58], width, height);
                ui_tri(out, ur, dr, center, [1.0, 1.0, 1.0, 0.72], width, height);
                let arista = (s * 0.075).max(1.2);
                for (a, b) in [
                    (top, ur),
                    (ur, dr),
                    (dr, bot),
                    (bot, dl),
                    (dl, ul),
                    (ul, top),
                    (top, center),
                    (center, bot),
                    (center, ul),
                    (center, ur),
                ] {
                    ui_segmento(out, a.0, a.1, b.0, b.1, arista, TINTA, width, height);
                }
            }
            // Salto: doble chevron hacia arriba con puntas redondeadas.
            _ => {
                let mut chevron = |y0: f32| {
                    let a = (gx - s * 0.44, gy + y0 + s * 0.30);
                    let b = (gx, gy + y0 - s * 0.10);
                    let c = (gx + s * 0.44, gy + y0 + s * 0.30);
                    ui_segmento(out, a.0, a.1, b.0, b.1, grosor, TINTA, width, height);
                    ui_segmento(out, b.0, b.1, c.0, c.1, grosor, TINTA, width, height);
                    ui_disco(out, b.0, b.1, grosor * 0.5, TINTA, width, height);
                    ui_disco(out, a.0, a.1, grosor * 0.5, TINTA, width, height);
                    ui_disco(out, c.0, c.1, grosor * 0.5, TINTA, width, height);
                };
                chevron(-s * 0.14);
                chevron(s * 0.20);
            }
        }
        // Etiqueta pequena bajo el icono: el icono se entiende, el texto lo
        // confirma (y sirve de ayuda a quien juega por primera vez).
        let esc = (r / 34.0).max(1.0);
        let ancho = (texto.chars().count() as f32 * 6.0 - 1.0) * esc;
        ui_texto_color(
            out,
            texto,
            width,
            height,
            c.0 - ancho * 0.5,
            c.1 + r * 0.46,
            esc,
            [1.0, 1.0, 1.0, 0.88],
        );
    };
    boton(g.salto, t.salto, "JUMP", 2);
    if t.acciones {
        boton(g.romper, t.romper, "MINE", 0);
        boton(g.colocar, t.colocar, "PLACE", 1);
    }
    // Teclas extra (F3, G, TAB...): pastillas arriba a la derecha, mas
    // discretas que los botones de accion para no tapar el HUD. Llevan un
    // icono centrado en vez de la etiqueta.
    for (c, etiqueta) in teclas_geometria(width as f32, height as f32, t.teclas.len())
        .into_iter()
        .zip(t.teclas.iter())
    {
        let (w, h) = (c.2 * 2.0, c.2 * 1.72);
        let esq = c.2 * 0.55;
        ui_rect_redondo(out, c.0 - w * 0.5 + 1.5, c.1 - h * 0.5 + 3.0, w, h, esq, SOMBRA, width, height);
        ui_rect_redondo(out, c.0 - w * 0.5, c.1 - h * 0.5, w, h, esq, BORDE, width, height);
        ui_rect_redondo(
            out,
            c.0 - w * 0.5 + 2.0,
            c.1 - h * 0.5 + 2.0,
            w - 4.0,
            h - 4.0,
            (esq - 1.4).max(1.0),
            [0.05, 0.06, 0.09, 0.46],
            width,
            height,
        );
        ui_icono_mini(out, etiqueta, c.0, c.1, c.2, TINTA, width, height);
    }
}

// Tarjeta de captura: entra deslizandose desde la derecha, la insignia late,
// la barra se llena y se va sola. Se dibuja en el renderer compartido, asi que
// sale en las 15 versiones.
const TOAST_DURACION: f32 = 2.6;
const TOAST_ANCHO: f32 = 292.0;
const TOAST_ALTO: f32 = 58.0;

/// El launcher pasa su idioma al juego; el aviso de captura se escribe en ese
/// idioma. Si el juego se abre solo, se queda en inglés, que es el idioma que
/// entiende cualquiera que no haya elegido otro.
fn toast_textos() -> (&'static str, &'static str) {
    let code = std::env::var("RUSTIUM_LANG").unwrap_or_default();
    let code = code.to_ascii_lowercase();
    match code.split(|c| c == '-' || c == '_').next().unwrap_or("") {
        "es" => ("CAPTURA REALIZADA", "+1 CAPTURA"),
        "pt" => ("CAPTURA GUARDADA", "+1 CAPTURA"),
        "fr" => ("CAPTURE ENREGISTREE", "+1 CAPTURE"),
        "de" => ("FOTO GESPEICHERT", "+1 FOTO"),
        _ => ("SCREENSHOT SAVED", "+1 SCREENSHOT"),
    }
}

fn toast_quads(edad: f32, width: u32, height: u32, y_base: f32) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    if !(0.0..TOAST_DURACION).contains(&edad) || width < 360 {
        return out;
    }
    let entrada = (edad / 0.30).min(1.0);
    let ease = 1.0 - (1.0 - entrada).powi(3);
    let salida = ((edad - (TOAST_DURACION - 0.40)) / 0.40).clamp(0.0, 1.0);
    let ease_sal = salida * salida;
    let panel_w = TOAST_ANCHO.min(width as f32 - 28.0);
    let panel_h = TOAST_ALTO;
    // La posicion se mide en pixeles de pantalla, como el resto del HUD.
    let x = width as f32 - panel_w - 14.0
        + (1.0 - ease) * (panel_w + 24.0)
        + ease_sal * (panel_w + 24.0);
    let y = y_base - (1.0 - ease) * 5.0;
    let a = (1.0 - salida).clamp(0.0, 1.0);
    let violeta = [0.63, 0.44, 1.0, 0.95 * a];
    let oro = [1.0, 0.78, 0.20, a];

    // Sombra y panel con borde violeta y filo dorado a la izquierda.
    ui_rect(&mut out, x + 4.0, y + 4.0, panel_w, panel_h, [0.0, 0.0, 0.0, 0.30 * a], width, height);
    ui_rect(&mut out, x, y, panel_w, panel_h, [0.075, 0.045, 0.13, 0.94 * a], width, height);
    ui_rect(&mut out, x, y, panel_w, 2.0, violeta, width, height);
    ui_rect(&mut out, x, y + panel_h - 2.0, panel_w, 2.0, violeta, width, height);
    ui_rect(&mut out, x, y, 2.0, panel_h, violeta, width, height);
    ui_rect(&mut out, x + panel_w - 2.0, y, 2.0, panel_h, violeta, width, height);
    ui_rect(&mut out, x, y, 5.0, panel_h, oro, width, height);
    // Esquinas doradas, el detalle de tarjeta de recompensa.
    ui_rect(&mut out, x + panel_w - 22.0, y, 22.0, 3.0, oro, width, height);
    ui_rect(&mut out, x + panel_w - 3.0, y + panel_h - 22.0, 3.0, 22.0, oro, width, height);

    // Brillo que barre la tarjeta al entrar.
    let barrido = ((edad - 0.14) / 0.52).clamp(0.0, 1.0);
    if barrido > 0.0 && barrido < 1.0 {
        let sx = x - 26.0 + barrido * (panel_w + 52.0);
        ui_rect(&mut out, sx, y + 2.0, 26.0, panel_h - 4.0, [1.0, 1.0, 1.0, 0.055 * a], width, height);
        ui_rect(&mut out, sx + 26.0, y + 2.0, 8.0, panel_h - 4.0, [1.0, 1.0, 1.0, 0.035 * a], width, height);
    }

    // Insignia: marco dorado con una camara de pixeles.
    let ix = x + 10.0;
    let iy = y + 9.0;
    ui_rect(&mut out, ix, iy, 40.0, 40.0, [0.13, 0.08, 0.24, a], width, height);
    ui_rect(&mut out, ix, iy, 40.0, 2.0, oro, width, height);
    ui_rect(&mut out, ix, iy + 38.0, 40.0, 2.0, oro, width, height);
    ui_rect(&mut out, ix, iy, 2.0, 40.0, oro, width, height);
    ui_rect(&mut out, ix + 38.0, iy, 2.0, 40.0, oro, width, height);
    // Cuerpo, visor y flash de la camara.
    ui_rect(&mut out, ix + 8.0, iy + 16.0, 24.0, 15.0, oro, width, height);
    ui_rect(&mut out, ix + 14.0, iy + 12.0, 10.0, 4.0, oro, width, height);
    ui_rect(&mut out, ix + 16.0, iy + 19.0, 9.0, 9.0, [0.13, 0.08, 0.24, a], width, height);
    ui_rect(&mut out, ix + 18.0, iy + 21.0, 5.0, 5.0, [1.0, 0.92, 0.55, a], width, height);
    ui_rect(&mut out, ix + 27.0, iy + 13.0, 4.0, 3.0, [0.13, 0.08, 0.24, a], width, height);

    // Textos: titulo blanco y recompensa en dorado, en el idioma del launcher.
    let (titulo, premio) = toast_textos();
    ui_texto_color(&mut out, titulo, width, height, x + 60.0, y + 9.0, 2.0, [1.0, 1.0, 1.0, a]);
    ui_texto_color(&mut out, premio, width, height, x + 60.0, y + 28.0, 2.0, oro);

    // Barra de XP: fondo, relleno que sube y punta que brilla al completarse.
    let bx = x + 60.0;
    let by = y + 47.0;
    let bw = panel_w - 72.0;
    ui_rect(&mut out, bx, by, bw, 5.0, [0.18, 0.12, 0.28, a], width, height);
    let progreso = ((edad - 0.10) / 0.55).clamp(0.0, 1.0);
    let lleno = 1.0 - (1.0 - progreso).powi(2);
    let pulso = 0.80 + 0.20 * ((edad * 10.0).sin() * 0.5 + 0.5);
    let brillo = [1.0, 0.84, 0.30, pulso * a];
    ui_rect(&mut out, bx, by, bw * lleno, 5.0, brillo, width, height);
    if progreso > 0.02 {
        ui_rect(&mut out, bx + (bw * lleno - 5.0).max(0.0), by - 1.0, 5.0, 7.0, [1.0, 1.0, 0.85, a], width, height);
    }
    out
}

// ---------------------------------------------------------------- Discord RPC
// Rich Presence through Discord's local IPC pipe. It needs no HTTP, no bot
// token and no proxy: the game talks to the Discord client running on the same
// machine, which forwards the activity. The Application ID is public; it can be
// compiled in or supplied with RUSTIUM_DISCORD_CLIENT_ID / discord_id.txt while
// testing. Without an id Discord rejects the handshake, so presence stays off.
const DISCORD_CLIENT_ID: &str = "1574818792494604319";

trait DiscordPipe: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> DiscordPipe for T {}

fn discord_client_id() -> Option<String> {
    let mut id = DISCORD_CLIENT_ID.trim().to_string();
    if id.is_empty() {
        if let Ok(v) = std::env::var("RUSTIUM_DISCORD_CLIENT_ID") {
            id = v.trim().to_string();
        }
    }
    if id.is_empty() {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let path = std::path::Path::new(&appdata)
                .join("Rustium")
                .join("discord_id.txt");
            if let Ok(txt) = std::fs::read_to_string(path) {
                id = txt.lines().next().unwrap_or("").trim().to_string();
            }
        }
    }
    let ok = (17..=20).contains(&id.len()) && id.chars().all(|c| c.is_ascii_digit());
    ok.then_some(id)
}

#[cfg(windows)]
fn discord_pipe() -> Option<Box<dyn DiscordPipe>> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(path) {
            return Some(Box::new(f));
        }
    }
    None
}

#[cfg(unix)]
fn discord_pipe() -> Option<Box<dyn DiscordPipe>> {
    use std::os::unix::net::UnixStream;
    let mut dirs = Vec::new();
    if let Ok(d) = std::env::var("XDG_RUNTIME_DIR") {
        dirs.push(d);
    }
    dirs.push("/tmp".to_string());
    for dir in dirs {
        for i in 0..10 {
            let path = format!("{dir}/discord-ipc-{i}");
            if let Ok(s) = UnixStream::connect(path) {
                return Some(Box::new(s));
            }
        }
    }
    None
}

#[cfg(not(any(windows, unix)))]
fn discord_pipe() -> Option<Box<dyn DiscordPipe>> {
    None
}

fn discord_send(pipe: &mut dyn DiscordPipe, op: u32, payload: &str) -> std::io::Result<()> {
    pipe.write_all(&op.to_le_bytes())?;
    pipe.write_all(&(payload.len() as u32).to_le_bytes())?;
    pipe.write_all(payload.as_bytes())?;
    pipe.flush()
}

fn discord_recv(pipe: &mut dyn DiscordPipe) -> std::io::Result<()> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len == 0 || len > 1_048_576 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "discord frame",
        ));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    Ok(())
}

fn discord_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn discord_textos(version: &str) -> (String, String) {
    let lang = std::env::var("RUSTIUM_LANG")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let playing = match lang.split(|c| c == '-' || c == '_').next().unwrap_or("") {
        "es" => "Jugando",
        "pt" => "A jogar",
        "fr" => "En train de jouer",
        "de" => "Spielt",
        _ => "Playing",
    };
    let version = version.trim();
    let details = if version.is_empty() {
        "Rustium".to_string()
    } else {
        format!("{playing} {version}")
    };
    (details, format!("Rustium {}", env!("CARGO_PKG_VERSION")))
}

/// Keeps the activity alive while the game runs. A disconnected Discord client
/// just means this thread retries quietly; it never blocks or stops the game.
fn iniciar_presencia_discord() {
    if std::env::var_os("RD_BENCH").is_some() {
        return;
    }
    let Some(client_id) = discord_client_id() else { return };
    let version = std::env::var("RUSTIUM_GAME_VERSION").unwrap_or_default();
    let (details, state) = discord_textos(&version);
    let _ = std::thread::Builder::new()
        .name("discord-rpc".into())
        .spawn(move || {
            let start = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            loop {
                if let Some(mut pipe) = discord_pipe() {
                    let handshake = format!(r#"{{"v":1,"client_id":"{client_id}"}}"#);
                    if discord_send(pipe.as_mut(), 0, &handshake).is_ok()
                        && discord_recv(pipe.as_mut()).is_ok()
                    {
                        let mut nonce = 0u64;
                        loop {
                            let activity = format!(
                                r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{{"details":"{}","state":"{}","timestamps":{{"start":{}}},"instance":false}}}},"nonce":"rustium-{}-{}"}}"#,
                                std::process::id(),
                                discord_escape(&details),
                                discord_escape(&state),
                                start,
                                std::process::id(),
                                nonce
                            );
                            if discord_send(pipe.as_mut(), 1, &activity).is_err()
                                || discord_recv(pipe.as_mut()).is_err()
                            {
                                break;
                            }
                            nonce = nonce.wrapping_add(1);
                            std::thread::sleep(std::time::Duration::from_secs(20));
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(15));
            }
        });
}

fn ui_text_gui(text: &str, width: u32, height: u32, x_gui: f32, y_gui: f32) -> Vec<f32> {
    let sh = 240.0f32;
    let sw = width as f32 * sh / height.max(1) as f32;
    let mut out: Vec<f32> = Vec::new();
    let mut cx = x_gui;
    const BLANCO: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    for ch in text.chars() {
        if let Some((_, rows)) = FONT_CHARS.iter().find(|(c, _)| *c == ch) {
            for (r, bits) in rows.iter().enumerate() {
                for c in 0..5u32 {
                    if *bits & (1u8 << (4 - c)) != 0 {
                        let x0 = 2.0 * (cx + c as f32) / sw - 1.0;
                        let x1 = 2.0 * (cx + c as f32 + 1.0) / sw - 1.0;
                        let y0 = 1.0 - 2.0 * (y_gui + r as f32) / sh;
                        let y1 = 1.0 - 2.0 * (y_gui + r as f32 + 1.0) / sh;
                        let cuad = |x: f32, y: f32| [x, y, 0.0, BLANCO[0], BLANCO[1], BLANCO[2], BLANCO[3]];
                        let (a, b, d, e) = (cuad(x0, y0), cuad(x1, y0), cuad(x1, y1), cuad(x0, y1));
                        out.extend_from_slice(&a);
                        out.extend_from_slice(&b);
                        out.extend_from_slice(&d);
                        out.extend_from_slice(&a);
                        out.extend_from_slice(&d);
                        out.extend_from_slice(&e);
                    }
                }
            }
        }
        cx += 6.0;
    }
    out
}

// Cruz de mira del original (drawGui): en su ortográfica la pantalla mide 240
// de alto, y la cruz son dos barras de 9x1 px centradas. Aqui se pasan a clip
// space con el mismo criterio (y hacia abajo).
fn cruz_quads(width: u32, height: u32) -> Vec<f32> {
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let cx = (sw / 2.0).round();
    let cy = sh / 2.0;
    let mut out: Vec<f32> = Vec::new();
    let mut quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let c = |px: f32, py: f32| [2.0 * px / sw - 1.0, 1.0 - 2.0 * py / sh, 0.0, 1.0, 1.0, 1.0, 1.0];
        let (a, b, d, e) = (c(x0, y0), c(x1, y0), c(x1, y1), c(x0, y1));
        out.extend_from_slice(&a);
        out.extend_from_slice(&b);
        out.extend_from_slice(&d);
        out.extend_from_slice(&a);
        out.extend_from_slice(&d);
        out.extend_from_slice(&e);
    };
    // Barra vertical (1 px de ancho, de hc-4 a hc+5)
    quad(cx, cy - 4.0, cx + 1.0, cy + 5.0);
    // Barra horizontal (de wc-4 a wc+5, 1 px de alto)
    quad(cx - 4.0, cy, cx + 5.0, cy + 1.0);
    out
}

// rd-160052 no normaliza la GUI a 240 de alto: su drawGui hace
// glOrtho(0, width, height, 0), asi que las unidades son pixeles y la cruz
// mide 17 (dos barras de 1 px de hc-8 a hc+9 y de wc-8 a wc+9).
// rd-161348 engrosa la cruz: las dos barras pasan de 1 a 2 px, centradas.
fn cruz_quads_gruesa(width: u32, height: u32) -> Vec<f32> {
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let cx = (sw / 2.0).round();
    let cy = sh / 2.0;
    let mut out: Vec<f32> = Vec::new();
    let mut quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let c = |px: f32, py: f32| [2.0 * px / sw - 1.0, 1.0 - 2.0 * py / sh, 0.0, 1.0, 1.0, 1.0, 1.0];
        let (a, b, d, e) = (c(x0, y0), c(x1, y0), c(x1, y1), c(x0, y1));
        out.extend_from_slice(&a);
        out.extend_from_slice(&b);
        out.extend_from_slice(&d);
        out.extend_from_slice(&a);
        out.extend_from_slice(&d);
        out.extend_from_slice(&e);
    };
    // 2 px de ancho, con medio pixel a cada lado del centro.
    quad(cx - 0.5, cy - 4.0, cx + 1.5, cy + 5.0);
    quad(cx - 4.0, cy - 0.5, cx + 5.0, cy + 1.5);
    out
}

// rd-161348 tiene el preview de la esquina dado la vuelta: se espeja el cubo
// entero sobre su centro en horizontal.
fn voltear_hud_x(vs: &mut [Vertex]) {
    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
    for v in vs.iter() {
        x0 = x0.min(v.pos[0]);
        x1 = x1.max(v.pos[0]);
    }
    let suma = x0 + x1;
    for v in vs.iter_mut() {
        v.pos[0] = suma - v.pos[0];
    }
}

fn cruz_quads_px(width: u32, height: u32, largo: f32) -> Vec<f32> {
    let (sw, sh) = (width as f32, height as f32);
    // El jar calcula wc/hc con division entera de la pantalla.
    let wc = (width / 2) as f32;
    let hc = (height / 2) as f32;
    let antes = (largo - 1.0) * 0.5;
    let mut out: Vec<f32> = Vec::new();
    let mut quad = |x0: f32, y0: f32, x1: f32, y1: f32| {
        let c = |px: f32, py: f32| [2.0 * px / sw - 1.0, 1.0 - 2.0 * py / sh, 0.0, 1.0, 1.0, 1.0, 1.0];
        let (a, b, d, e) = (c(x0, y0), c(x1, y0), c(x1, y1), c(x0, y1));
        out.extend_from_slice(&a);
        out.extend_from_slice(&b);
        out.extend_from_slice(&d);
        out.extend_from_slice(&a);
        out.extend_from_slice(&d);
        out.extend_from_slice(&e);
    };
    quad(wc, hc - antes, wc + 1.0, hc + antes + 1.0);
    quad(wc - antes, hc, wc + antes + 1.0, hc + 1.0);
    out
}

// Cubo del bloque elegido, como en RubyDung.drawGui: en la ortografica de 240 de
// alto (esquina superior derecha), girado 30 y 45 grados y espejado en x e y.
// Cada cara visible se emite en los dos sentidos porque el espejo cambia la
// orientacion y el pipeline descarta las caras traseras. Las caras que miran
// hacia atras no se emiten: el pipeline del HUD compara con `Always`, asi que
// una cara trasera taparia a la que esta delante (el fallo de los iconos).
const HUD_VERTS: usize = 6 * 12;

fn hud_proyecta_en(p: [f32; 3], sw: f32, sh: f32, tx: f32, ty: f32, escala: f32) -> [f32; 3] {
    // Misma cadena que el original: scale(-1,-1,1), translate(-1.5,0.5,-0.5),
    // rotacion 45 en Y, rotacion 30 en X, scale(16) y translate(sw-16, 16).
    let mut x = -p[0];
    let mut y = -p[1];
    let mut z = p[2];
    x -= 1.5;
    y += 0.5;
    z -= 0.5;
    // Giro en Y del original (45): al ir despues del espejo de x, el sentido
    // util es el contrario; comprobado contra el reparto de luces por cara del
    // drawGui (0.8 a la izquierda, 0.6 a la derecha).
    let (s45, c45) = (-45.0f32).to_radians().sin_cos();
    let (nx, nz) = (x * c45 + z * s45, -x * s45 + z * c45);
    x = nx;
    z = nz;
    // El original gira 30 en X; aqui el eje y de la GUI ya viene espejado, asi que
    // el giro equivalente es el contrario (si no, el cubo se ve desde abajo).
    let (s30, c30) = (-30.0f32).to_radians().sin_cos();
    let (ny, nz2) = (y * c30 - z * s30, y * s30 + z * c30);
    y = ny;
    z = nz2;
    x = x * 16.0 * escala + tx;
    y = y * 16.0 * escala + ty;
    z *= 16.0 * escala;
    [
        2.0 * x / sw - 1.0,
        1.0 - 2.0 * y / sh,
        // La z del cubo (16 unidades de GUI) va de -24 a 24; se lleva a 0.5±0.24
        // para que ninguna cara se salga del rango y el orden por profundidad mande.
        0.5 + z * 0.01,
    ]
}

// Textura del atlas por cara de los bloques pintables. Son los ids de Tile tal
// como estan en rd-160052/rd-20090515 (los que usa el motor de legacy::tiles;
// se repite aqui para que este archivo siga sirviendo a los binarios viejos).
fn hud_textura(id: u8, cara: usize) -> u32 {
    // Un solo indice para el mundo y para los iconos: `tiles::textura` sabe de
    // que atlas usa cada build (0.0.14a, 0.0.20a con el agua en el 14, 0.25).
    // Antes esta funcion llevaba su propia tabla fija y en 0.0.20a-0.0.23a el
    // agua de la barra salia como el diente de leon.
    crate::legacy::tiles::textura(id, cara)
}

// El arbusto no es un cubo: Bush.render dibuja dos planos cruzados de suelo a
// techo. El drawGui del original llama al mismo render, asi que en la esquina
// tiene que salir la planta y no una cara de bloque con textura de hojas.
fn hud_arbusto_vertices(width: u32, height: u32) -> Vec<Vertex> {
    hud_cruz_vertices(6, width, height, 0.0, 0.0, 1.0)
}

fn hud_cruz_vertices(
    id: u8,
    width: u32,
    height: u32,
    tx: f32,
    ty: f32,
    escala: f32,
) -> Vec<Vertex> {
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let tex = hud_textura(id, 1);
    let u0 = (tex % 16) as f32 / 16.0;
    let v0 = (tex / 16) as f32 / 16.0;
    let duv = 0.0624375f32;
    let mut out = Vec::with_capacity(2 * 2 * 6);
    for r in 0..2usize {
        let a = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
        let xa = a.sin() * 0.5;
        let za = a.cos() * 0.5;
        // Mismas coordenadas que Bush.render para el bloque en (-2, 0, 0).
        let (x0, x1) = (-2.0 + 0.5 - xa, -2.0 + 0.5 + xa);
        let (z0, z1) = (0.0 + 0.5 - za, 0.0 + 0.5 + za);
        let (y0, y1) = (0.0, 1.0);
        // Orden de Tile.renderFace/Bush.render: u1/v0, u0/v0, u0/v1, u1/v1.
        let quad = [
            ([x0, y1, z0], [u0 + duv, v0]),
            ([x1, y1, z1], [u0, v0]),
            ([x1, y0, z1], [u0, v0 + duv]),
            ([x0, y0, z0], [u0 + duv, v0 + duv]),
        ];
        let mut p = [[0.0f32; 3]; 4];
        let mut uv = [[0.0f32; 2]; 4];
        for (i, (pos, t)) in quad.iter().enumerate() {
            p[i] = hud_proyecta_en(*pos, sw, sh, tx, ty, escala);
            uv[i] = *t;
        }
        // El original emite cada plano dos veces, en los dos sentidos, porque el
        // espejo de la GUI invierte la orientacion y hay back-face culling.
        for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { pos: p[e], uv: uv[e], shade: 1.0 });
        }
    }
    out
}

fn hud_cubo_vertices(id: u8, width: u32, height: u32) -> Vec<Vertex> {
    // drawGui de rd-20090515/rd-161348: translate(screenWidth-16, 16) y escala
    // 16 en el espacio de 240 de alto que esos jars usan para la GUI.
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    hud_cubo_vertices_en(id, width, height, sw - 16.0, 16.0, 1.0, None)
}

// (factor de luz, cara, 4 vertices: x, y, z, u01, v01) tal cual los manda
// Tile.renderFace para el bloque en (x=-2, y=0, z=0), el que pinta el drawGui.
// Los factores salen de Tile.a(c2): 0.5 abajo, 1.0 arriba, 0.8 en z y 0.6 en x.
const CARAS_CUBO: [(f32, usize, [[f32; 5]; 4]); 6] = [
    (0.5, 0, [[-2.0, 0.0, 1.0, 0.0, 1.0], [-2.0, 0.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 1.0, 0.0], [-1.0, 0.0, 1.0, 1.0, 1.0]]),
    (1.0, 1, [[-1.0, 1.0, 1.0, 1.0, 1.0], [-1.0, 1.0, 0.0, 1.0, 0.0], [-2.0, 1.0, 0.0, 0.0, 0.0], [-2.0, 1.0, 1.0, 0.0, 1.0]]),
    (0.8, 2, [[-2.0, 1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0, 1.0], [-2.0, 0.0, 0.0, 1.0, 1.0]]),
    (0.8, 3, [[-2.0, 1.0, 1.0, 0.0, 0.0], [-2.0, 0.0, 1.0, 0.0, 1.0], [-1.0, 0.0, 1.0, 1.0, 1.0], [-1.0, 1.0, 1.0, 1.0, 0.0]]),
    (0.6, 4, [[-2.0, 1.0, 1.0, 1.0, 0.0], [-2.0, 1.0, 0.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 0.0, 1.0], [-2.0, 0.0, 1.0, 1.0, 1.0]]),
    (0.6, 5, [[-1.0, 0.0, 1.0, 0.0, 1.0], [-1.0, 0.0, 0.0, 1.0, 1.0], [-1.0, 1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 1.0, 0.0, 0.0]]),
];

// drawGui de rd-160052: la GUI va en pixeles, el cubo en (width-48, 48) con
// escala 48 y la cadena de matrices es giro 30 en X, giro 45 en Y y
// translate(1.5, -0.5, -0.5), SIN el espejo scale(-1,-1,1) que anadio
// rd-20090515. Por eso el cubo de esta build se ve con la cara contraria.
fn proyeccion_160052(p: [f32; 3], sw: f32, sh: f32) -> [f32; 3] {
    let (mut x, mut y, mut z) = (p[0] + 1.5, p[1] - 0.5, p[2] - 0.5);
    let (s45, c45) = 45.0f32.to_radians().sin_cos();
    let (nx, nz) = (x * c45 + z * s45, -x * s45 + z * c45);
    x = nx;
    z = nz;
    let (s30, c30) = 30.0f32.to_radians().sin_cos();
    let (ny, nz2) = (y * c30 - z * s30, y * s30 + z * c30);
    y = ny;
    z = nz2;
    x = x * 48.0 + (sw - 48.0);
    y = y * 48.0 + 48.0;
    // La z del cubo son 48 unidades de GUI: se comprime para que quepa en el
    // rango de profundidad y solo mande el orden entre caras.
    [2.0 * x / sw - 1.0, 1.0 - 2.0 * y / sh, 0.5 + z * 48.0 * 0.004]
}

/// La losa de media altura (id 44) usa y 0..0.5, como p.class. Ademas
/// Tile.a(c2, x, y, z, cara, tex) del jar recorta la UV de los lados (caras
/// 2..5) a la caja de la losa (af..ai = 0..0.5): se lee la mitad superior del
/// tile 5, no el tile entero estirado en media altura.
fn hud_ajusta_losa(id: u8, cara: usize, v: &mut [f32; 5]) {
    if id == crate::legacy::tiles::LOSA_MITAD {
        if v[1] > 0.5 {
            v[1] = 0.5;
        }
        if cara >= 2 {
            v[4] *= 0.5;
        }
    }
}

fn hud_cubo_160052(id: u8, width: u32, height: u32) -> Vec<Vertex> {
    let (sw, sh) = (width as f32, height as f32);
    let duv = 0.0624375f32;
    let mut out = Vec::with_capacity(HUD_VERTS);
    for (factor, cara, vs) in CARAS_CUBO.iter() {
        let tex = hud_textura(id, *cara);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        let mut p = [[0.0f32; 3]; 4];
        let mut uv = [[0.0f32; 2]; 4];
        let mut suma_z = 0.0f32;
        for (i, v) in vs.iter().enumerate() {
            let mut vv = *v;
            hud_ajusta_losa(id, *cara, &mut vv);
            p[i] = proyeccion_160052([vv[0], vv[1], vv[2]], sw, sh);
            suma_z += p[i][2];
            uv[i] = [u0 + vv[3] * duv, v0 + vv[4] * duv];
        }
        // Centro del cubo en z=0.5 de clip; solo se pinta lo que mira a camara.
        if suma_z * 0.25 <= 0.5 + 1e-4 {
            continue;
        }
        for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex {
                pos: p[e],
                uv: uv[e],
                shade: *factor,
            });
        }
    }
    out
}

#[cfg(test)]
mod hud_rd_tests {
    use super::*;

    /// Lleva una posicion en clip space a pixeles de la GUI (y hacia abajo).
    fn a_px(v: &Vertex, w: f32, h: f32) -> (f32, f32) {
        ((v.pos[0] + 1.0) * 0.5 * w, (1.0 - v.pos[1]) * 0.5 * h)
    }

    fn caja(vs: &[Vertex], w: f32, h: f32) -> (f32, f32, f32, f32) {
        let mut c = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for v in vs {
            let (x, y) = a_px(v, w, h);
            c.0 = c.0.min(x);
            c.1 = c.1.max(x);
            c.2 = c.2.min(y);
            c.3 = c.3.max(y);
        }
        c
    }

    // rd-160052: drawGui en pixeles, cruz de dos barras de 1 px que van de
    // hc-8 a hc+9 y de wc-8 a wc+9.
    #[test]
    fn la_cruz_de_rd160052_mide_17_px() {
        let q = cruz_quads_px(640, 480, 17.0);
        assert_eq!(q.len(), 12 * 7);
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for v in q.chunks(7) {
            let x = (v[0] + 1.0) * 0.5 * 640.0;
            let y = (1.0 - v[1]) * 0.5 * 480.0;
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        assert!((x0 - 312.0).abs() < 0.01, "x0 {x0}");
        assert!((x1 - 329.0).abs() < 0.01, "x1 {x1}");
        assert!((y0 - 232.0).abs() < 0.01, "y0 {y0}");
        assert!((y1 - 249.0).abs() < 0.01, "y1 {y1}");
    }

    // El cubo de rd-160052 va a escala 48 (el de 20090515 es de 16) y en la
    // esquina superior derecha, en (width-48, 48).
    #[test]
    fn el_cubo_de_rd160052_va_en_la_esquina_a_escala_48() {
        let vs = hud_cubo_160052(1, 640, 480);
        let (x0, x1, y0, y1) = caja(&vs, 640.0, 480.0);
        let (ancho, alto) = (x1 - x0, y1 - y0);
        assert!((55.0..=80.0).contains(&ancho), "ancho {ancho}");
        assert!((55.0..=80.0).contains(&alto), "alto {alto}");
        let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        assert!((cx - (640.0 - 48.0)).abs() < 20.0, "centro x {cx}");
        assert!((cy - 48.0).abs() < 30.0, "centro y {cy}");
    }

    // rd-20090515/rd-161348: el cubo de 16 va en el espacio de 240 de alto, en
    // la esquina superior derecha; antes el port lo dibujaba en (0,0).
    #[test]
    fn el_cubo_de_rd20090515_va_en_la_esquina_derecha() {
        let vs = hud_cubo_vertices(1, 1024, 768);
        let (x0, x1, y0, y1) = caja(&vs, 320.0, 240.0);
        let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        assert!(cx > 200.0 && cx < 320.0, "centro x {cx}");
        assert!(cy < 60.0, "centro y {cy}");
    }

    // 0.0.13a: la caja negra cubre las 12 aristas del bloque, un poco por
    // fuera, y se emite en los dos sentidos (12 aristas x 2 quads x 12
    // vertices).
    #[test]
    fn el_contorno_de_0013a_rodea_el_bloque() {
        let v = outline_vertices((2, 3, 4));
        assert_eq!(v.len(), 288);
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        let (mut z0, mut z1) = (f32::MAX, f32::MIN);
        for v in &v {
            x0 = x0.min(v.pos[0]);
            x1 = x1.max(v.pos[0]);
            y0 = y0.min(v.pos[1]);
            y1 = y1.max(v.pos[1]);
            z0 = z0.min(v.pos[2]);
            z1 = z1.max(v.pos[2]);
        }
        // Las aristas de los otros ejes se engordan hacia dentro, asi que el
        // maximo crece 2 cm en cada eje.
        assert!((x0 - 1.998).abs() < 0.001 && (x1 - 3.022).abs() < 0.001);
        assert!((y0 - 2.998).abs() < 0.001 && (y1 - 4.022).abs() < 0.001);
        assert!((z0 - 3.998).abs() < 0.001 && (z1 - 5.022).abs() < 0.001);
    }

    // La losa de media altura en la barra y en Select block (0.28-0.30) tiene
    // que verse como en el jar: tapa y dos lados con la mitad superior del
    // tile 5. Antes, con y recortada a 0..0.5, el centro de la tapa caia justo
    // en el limite del descarte por z y el icono salia sin tapa (como un libro
    // abierto); ademas los lados estiraban el tile 5 entero.
    #[test]
    fn la_losa_media_del_hud_conserva_la_tapa_y_recorta_la_uv() {
        let id = crate::legacy::tiles::LOSA_MITAD;
        let (w, h) = (1280u32, 720u32);
        let duv = 0.0624375f32;
        let barra = hud_icono_barra_025(id, w, h, 100.0, 200.0, None, 1.0);
        let rejilla = hud_cubo_vertices_en(id, w, h, 300.0, 300.0, 0.625, None);
        // Cada cara se emite en los dos sentidos: 12 vertices por cara.
        for (nombre, vs) in [("barra", &barra), ("Select block", &rejilla)] {
            assert_eq!(vs.len(), 3 * 12, "{nombre}: la losa tiene 3 caras visibles");
            let mut tapa = 0;
            let mut lados = 0;
            for cara in vs.chunks(12) {
                let vmin = cara.iter().map(|v| v.uv[1]).fold(f32::MAX, f32::min);
                let vmax = cara.iter().map(|v| v.uv[1]).fold(f32::MIN, f32::max);
                let alto = vmax - vmin;
                if (alto - duv).abs() < 1e-5 {
                    tapa += 1;
                } else if (alto - 0.5 * duv).abs() < 1e-5 {
                    lados += 1;
                }
            }
            assert_eq!(tapa, 1, "{nombre}: la tapa lee el tile 6 entero");
            assert_eq!(lados, 2, "{nombre}: los lados leen media textura");
        }
    }

    // Barra de 0.30-s: la planta (arbusto id 6, flores y setas 36..=39) tiene
    // que quedar centrada igual que un cubo y dentro de su casilla de 20.
    #[test]
    fn la_planta_de_la_barra_030_s_queda_centrada_como_un_cubo() {
        let (w, h) = (854u32, 480u32);
        let sw = w as f32 * 240.0 / h as f32;
        let ty = 240.0 - 16.0;
        let tx = sw / 2.0 - 90.0 + 2.0 * 20.0;
        let cubo = hud_icono_barra_025(3, w, h, tx, ty, None, 1.0);
        for id in [6u8, 36, 37, 38, 39] {
            let planta = hud_icono_barra_025(id, w, h, tx, ty, None, 1.0);
            let (cx0, cx1, cy0, cy1) = caja(&cubo, sw, 240.0);
            let (px0, px1, py0, py1) = caja(&planta, sw, 240.0);
            let ccx = (cx0 + cx1) * 0.5;
            let ccy = (cy0 + cy1) * 0.5;
            let pcx = (px0 + px1) * 0.5;
            let pcy = (py0 + py1) * 0.5;
            assert!((pcx - ccx).abs() < 2.0, "id {id}: centro x {pcx} vs {ccx}");
            assert!((pcy - ccy).abs() < 2.0, "id {id}: centro y {pcy} vs {ccy}");
            // La planta no se sale de la casilla de 20 de ancho.
            assert!(px0 >= tx - 0.5, "id {id}: borde izq {px0} < casilla {tx}");
            assert!(px1 <= tx + 20.5, "id {id}: borde der {px1} > casilla {}", tx + 20.0);
            assert!(py1 <= ty + 13.0, "id {id}: borde inferior {py1} pisa los corazones");
        }
    }
}

fn hud_cubo_vertices_en(
    id: u8,
    width: u32,
    height: u32,
    tx: f32,
    ty: f32,
    escala: f32,
    pop: Option<(f32, f32, f32)>,
) -> Vec<Vertex> {
    // El arbusto y las plantas no son cubos: se dibujan como dos planos
    // cruzados, igual que en el mundo.
    if id == 6 || matches!(id, 36..=39) {
        return hud_cruz_vertices(id, width, height, tx, ty, escala);
    }
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let duv = 0.0624375f32;
    let caras = CARAS_CUBO;
    let mut out = Vec::with_capacity(HUD_VERTS);
    for (factor, cara, vs) in caras.iter() {
        let tex = hud_textura(id, *cara);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        let mut p = [[0.0f32; 3]; 4];
        let mut uv = [[0.0f32; 2]; 4];
        for (i, v) in vs.iter().enumerate() {
            let mut vv = *v;
            hud_ajusta_losa(id, *cara, &mut vv);
            let mut q = hud_proyecta_en([vv[0], vv[1], vv[2]], sw, sh, tx, ty, escala);
            // El pop de Hud.a va en espacio de GUI: translate(10, f4+10),
            // scale(f5, f6, 1) y translate(-10, -10) alrededor del icono.
            if let Some((sx, sy, dy)) = pop {
                let gx = (q[0] + 1.0) * 0.5 * sw;
                let gy = (1.0 - q[1]) * 0.5 * sh;
                let px = (gx - tx - 10.0) * sx + tx + 10.0;
                let py = (gy - ty - 10.0) * sy + ty + 10.0 + dy;
                q[0] = 2.0 * px / sw - 1.0;
                q[1] = 1.0 - 2.0 * py / sh;
            }
            p[i] = q;
            uv[i] = [u0 + vv[3] * duv, v0 + vv[4] * duv];
        }
        // Solo la cara que mira a camara: en clip (y hacia arriba) las
        // visibles tienen area con signo negativa. Antes se comparaba el
        // centro de la cara con z=0.5 y en la losa (y 0..0.5) la tapa caia
        // justo en el limite y se perdia.
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
            - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area >= -1e-9 {
            continue;
        }
        for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { pos: p[e], uv: uv[e], shade: *factor });
        }
    }
    out
}

/// Barra rapida de 0.0.19a: nueve cubos pequenos en la parte de abajo. La
/// geometria va por el mismo pase que el cubo de la esquina, con la matriz
/// identidad y la profundidad limpia.
// ---------------------------------------------- GUI real de 0.24/0.25
// El jar pinta la barra rapida, los corazones y la cruz con blits de
// /gui/gui.png y /gui/icons.png. Se dibujan en el mismo espacio de la GUI que
// el original (240 de alto) y con la UV de esos sprites, sin rectangulos
// pintados a mano.
/// Rectangulo de textura en espacio de GUI (240 de alto). `w`/`h` son lo que
/// ocupa en pantalla y `uw`/`uh` lo que se recorta de la textura: al escalar
/// la GUI cambia el tamano dibujado, no la parte del sprite que se lee.
#[allow(clippy::too_many_arguments)]
fn hud_tex_quad(
    out: &mut Vec<Vertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    u: f32,
    v: f32,
    uw: f32,
    uh: f32,
    tw: f32,
    th: f32,
    sw: f32,
) {
    let x0 = 2.0 * x / sw - 1.0;
    let x1 = 2.0 * (x + w) / sw - 1.0;
    let y0 = 1.0 - 2.0 * y / 240.0;
    let y1 = 1.0 - 2.0 * (y + h) / 240.0;
    let (u0, v0, u1, v1) = (u / tw, v / th, (u + uw) / tw, (v + uh) / th);
    let vert = |px: f32, py: f32, tu: f32, tv: f32| Vertex {
        pos: [px, py, 0.0],
        uv: [tu, tv],
        shade: 1.0,
    };
    let (a, b, c, d) = (
        vert(x0, y0, u0, v0),
        vert(x1, y0, u1, v0),
        vert(x1, y1, u1, v1),
        vert(x0, y1, u0, v1),
    );
    out.extend_from_slice(&[a, b, c, a, c, d]);
}

// java.util.Random, que el HUD del jar usa con setSeed(c * 312871) para el
// temblor de los corazones cuando queda poca vida (nextInt(2)).
struct JavaRnd {
    seed: i64,
}

impl JavaRnd {
    fn new(seed: i64) -> Self {
        JavaRnd { seed: (seed ^ 0x5DEECE66D) & ((1i64 << 48) - 1) }
    }

    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self
            .seed
            .wrapping_mul(0x5DEECE66D)
            .wrapping_add(0xB)
            & ((1i64 << 48) - 1);
        (self.seed >> (48 - bits)) as i32
    }

    fn next_int(&mut self, n: i32) -> i32 {
        if (n & -n) == n {
            return ((n as i64 * self.next(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next(31);
            let val = bits % n;
            if bits - val + (n - 1) >= 0 {
                return val;
            }
        }
    }
}

// Corazones de Hud.a: diez sprites de 9x9, dos por corazon. La UV sale de
// icons.png: (16,0) corazon vacio, (25,0) el mismo parpadeando con
// invulnerableTime, (52,0) lleno, (61,0) medio, y (70,0)/(79,0) para la vida
// que se acaba de perder (lastHealth).
//
// Con la textura de reserva (`reserva = true`) no hay parpadeo: se pintan solo
// los corazones que tocan (vacios, llenos y el medio) para que al bajar la vida
// no queden corazones fantasma ni medios corazones en los huecos que ya no son.
#[allow(clippy::too_many_arguments)]
fn hud_corazones_tex(
    out: &mut Vec<Vertex>,
    salud: i32,
    previa: i32,
    invulnerable: i32,
    tick: i32,
    width: u32,
    height: u32,
    tw: f32,
    th: f32,
    reserva: bool,
) {
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let k = escala_interfaz();
    let x0 = sw / 2.0 - 91.0 * k;
    let mut rnd = JavaRnd::new(tick as i64 * 312871);
    let mut parpadeo = 0;
    if !reserva && invulnerable / 3 % 2 == 1 && invulnerable >= 10 {
        parpadeo = 1;
    }
    for i in 0..10i32 {
        let x = x0 + i as f32 * 8.0 * k;
        let mut y = 240.0 - 32.0 * k;
        if salud <= 4 {
            y += rnd.next_int(2) as f32 * k;
        }
        let lado = 9.0 * k;
        hud_tex_quad(out, x, y, lado, lado, (16 + parpadeo * 9) as f32, 0.0, 9.0, 9.0, tw, th, sw);
        if parpadeo != 0 {
            if i * 2 + 1 < previa {
                hud_tex_quad(out, x, y, lado, lado, 70.0, 0.0, 9.0, 9.0, tw, th, sw);
            }
            if i * 2 + 1 == previa {
                hud_tex_quad(out, x, y, lado, lado, 79.0, 0.0, 9.0, 9.0, tw, th, sw);
            }
        }
        if i * 2 + 1 < salud {
            hud_tex_quad(out, x, y, lado, lado, 52.0, 0.0, 9.0, 9.0, tw, th, sw);
        }
        if i * 2 + 1 == salud {
            hud_tex_quad(out, x, y, lado, lado, 61.0, 0.0, 9.0, 9.0, tw, th, sw);
        }
    }
}

// Burbujas de Hud.a: diez sprites de 9x9 encima de los corazones. El jar
// dibuja n7 llenas y el resto vacias; (16,18) es la llena y (25,18) la vacia.
fn hud_aire_tex(
    out: &mut Vec<Vertex>,
    aire: i32,
    width: u32,
    height: u32,
    tw: f32,
    th: f32,
) {
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let k = escala_interfaz();
    let x0 = sw / 2.0 - 91.0 * k;
    // Hud.a: n7 = ceil((airSupply - 2) * 10 / 300) llenas y n6 = ceil(airSupply
    // * 10 / 300) - n7 vacias. Solo dibuja n7 + n6, no siempre diez.
    let llenas = (((aire - 2) as f32 * 10.0 / 300.0).ceil() as i32).clamp(0, 10);
    let total = ((aire as f32 * 10.0 / 300.0).ceil() as i32).clamp(0, 10);
    for i in 0..total {
        let x = x0 + i as f32 * 8.0 * k;
        // Hud.a: (g - 32 - 9), justo encima de los corazones (208).
        let y = 240.0 - 41.0 * k;
        let (u, v) = if i < llenas { (16.0, 18.0) } else { (25.0, 18.0) };
        let lado = 9.0 * k;
        hud_tex_quad(out, x, y, lado, lado, u, v, 9.0, 9.0, tw, th, sw);
    }
}

/// Icono de la barra rapida de 0.24/0.25 con la cadena de matrices de c/l.java:
/// translate(base), pop, scale(10), translate(1, 0.5, 0), rotate(-30, X),
/// rotate(45, Y), translate(-1.5, 0.5, 0.5), scale(-1, -1, -1) y el bloque en
/// (0, -2, 0) que pinta Tile.render. No vale la cadena del cubo de la esquina
/// (esa lleva scale(-1,-1,1) y otra traslacion): de ahi que los iconos
/// salieran descolocados.
fn hud_icono_barra_025(
    id: u8,
    width: u32,
    height: u32,
    tx: f32,
    ty: f32,
    pop: Option<(f32, f32, f32)>,
    k: f32,
) -> Vec<Vertex> {
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let sh = 240.0f32;
    let duv = 0.0624375f32;
    let (s45, c45) = 45.0f32.to_radians().sin_cos();
    let (s30, c30) = (-30.0f32).to_radians().sin_cos();
    // La MISMA cadena de matrices para cubos y plantas: scale(-1,-1,-1),
    // translate(-1.5, 0.5, 0.5), rot 45 Y, rot -30 X, translate(1, 0.5, 0),
    // scale(10), pop y escala k de la interfaz. Devuelve (clip, gz) para que
    // el cubo pueda descartar las caras traseras.
    let proyecta = |vv: &[f32; 3]| -> ([f32; 3], f32) {
        let mut x = -vv[0] - 1.5;
        let mut y = -vv[1] + 0.5;
        let mut z = -vv[2] + 0.5;
        let (nx, nz) = (x * c45 + z * s45, -x * s45 + z * c45);
        x = nx;
        z = nz;
        let (ny, nz2) = (y * c30 - z * s30, y * s30 + z * c30);
        y = ny;
        z = nz2;
        let mut gx = tx + (x + 1.0) * 10.0;
        let mut gy = ty + (y + 0.5) * 10.0;
        let gz = z * 10.0;
        if let Some((sx, sy, dy)) = pop {
            gx = (gx - tx - 10.0) * sx + tx + 10.0;
            gy = (gy - ty - 10.0) * sy + ty + 10.0 + dy;
        }
        gx = sw * 0.5 + (gx - sw * 0.5) * k;
        gy = 240.0 + (gy - 240.0) * k;
        (
            [
                2.0 * gx / sw - 1.0,
                1.0 - 2.0 * gy / sh,
                0.5 + gz * 0.01,
            ],
            gz,
        )
    };
    if id == 6 || matches!(id, 36..=39) {
        // Planta (arbusto, flor, seta): cruz de dos planos, suelo a techo, en
        // las mismas coordenadas de bloque que el cubo (-2..-1, 0..1, 0..1).
        // Antes se dibujaba con hud_cubo_vertices_en (escala 16 y otra
        // matriz): salia 1.6 veces mas grande y pisaba la casilla vecina.
        let tex = hud_textura(id, 1);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        let mut out = Vec::with_capacity(2 * 12);
        for r in 0..2usize {
            let a = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
            let xa = a.sin() * 0.5;
            let za = a.cos() * 0.5;
            let (x0, x1) = (-2.0 + 0.5 - xa, -2.0 + 0.5 + xa);
            let (z0, z1) = (0.5 - za, 0.5 + za);
            let (y0, y1) = (0.0, 1.0);
            let quad = [
                ([x0, y1, z0], [u0 + duv, v0]),
                ([x1, y1, z1], [u0, v0]),
                ([x1, y0, z1], [u0, v0 + duv]),
                ([x0, y0, z0], [u0 + duv, v0 + duv]),
            ];
            let mut p = [[0.0f32; 3]; 4];
            let mut uv = [[0.0f32; 2]; 4];
            for (i, (pos, t)) in quad.iter().enumerate() {
                p[i] = proyecta(pos).0;
                uv[i] = *t;
            }
            // Sin culling: la cruz se emite en los dos sentidos, como
            // hud_cruz_vertices y Bush.render.
            for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
                out.push(Vertex { pos: p[e], uv: uv[e], shade: 1.0 });
            }
        }
        return out;
    }
    // Los mismos vertigos de Tile.renderFace para el bloque en (-2, 0, 0):
    // con la cadena del jar el centro del cubo cae en el ancla (1.5, -0.5,
    // -0.5), que es lo que deja el icono centrado en su casilla.
    let caras: [(f32, usize, [[f32; 5]; 4]); 6] = [
        (0.5, 0, [[-2.0, 0.0, 1.0, 0.0, 1.0], [-2.0, 0.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 1.0, 0.0], [-1.0, 0.0, 1.0, 1.0, 1.0]]),
        (1.0, 1, [[-1.0, 1.0, 1.0, 1.0, 1.0], [-1.0, 1.0, 0.0, 1.0, 0.0], [-2.0, 1.0, 0.0, 0.0, 0.0], [-2.0, 1.0, 1.0, 0.0, 1.0]]),
        (0.8, 2, [[-2.0, 1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0, 1.0], [-2.0, 0.0, 0.0, 1.0, 1.0]]),
        (0.8, 3, [[-2.0, 1.0, 1.0, 0.0, 0.0], [-2.0, 0.0, 1.0, 0.0, 1.0], [-1.0, 0.0, 1.0, 1.0, 1.0], [-1.0, 1.0, 1.0, 1.0, 0.0]]),
        (0.6, 4, [[-2.0, 1.0, 1.0, 1.0, 0.0], [-2.0, 1.0, 0.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 0.0, 1.0], [-2.0, 0.0, 1.0, 1.0, 1.0]]),
        (0.6, 5, [[-1.0, 0.0, 1.0, 0.0, 1.0], [-1.0, 0.0, 0.0, 1.0, 1.0], [-1.0, 1.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 1.0, 0.0, 0.0]]),
    ];
    let mut out = Vec::with_capacity(HUD_VERTS);
    for (factor, cara, vs) in caras.iter() {
        let tex = hud_textura(id, *cara);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        let mut p = [[0.0f32; 3]; 4];
        let mut uv = [[0.0f32; 2]; 4];
        for (i, v) in vs.iter().enumerate() {
            let mut vv = *v;
            hud_ajusta_losa(id, *cara, &mut vv);
            let (q, _gz) = proyecta(&[vv[0], vv[1], vv[2]]);
            p[i] = q;
            uv[i] = [u0 + vv[3] * duv, v0 + vv[4] * duv];
        }
        // Solo la cara que mira a camara: en clip (y hacia arriba) las
        // visibles tienen area con signo positiva en esta cadena. Antes se
        // comparaba el centro con gz=0 y la tapa de la losa (y 0..0.5) caia
        // justo en cero y se perdia.
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
            - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area <= 1e-9 {
            continue;
        }
        for e in [0usize, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2] {
            out.push(Vertex { pos: p[e], uv: uv[e], shade: *factor });
        }
    }
    out
}

fn hud_hotbar_vertices(
    ids: &[u8],
    pops: &[f32; 9],
    width: u32,
    height: u32,
    jar: bool,
) -> Vec<Vertex> {
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let k = escala_interfaz();
    let mut out = Vec::with_capacity(ids.len().min(9) * HUD_VERTS);
    for (i, id) in ids.iter().take(9).enumerate() {
        // Casilla vacia: solo queda el fondo de gui.png.
        if *id == 0 {
            continue;
        }
        if jar {
            // Hud.a: translate(f/2 - 90 + i*20, g - 16, -50) y la cadena de
            // hud_icono_barra_025; el pop salta en espacio de GUI.
            let tx = sw / 2.0 - 90.0 + i as f32 * 20.0;
            let ty = sh - 16.0;
            let pop = if pops[i] > 0.0 {
                let f3 = pops[i].clamp(0.0, 1.0);
                let s = (f3 * f3 * std::f32::consts::PI).sin();
                Some((s + 1.0, (f3 * std::f32::consts::PI).sin() + 1.0, -s * 8.0))
            } else {
                None
            };
            out.extend(hud_icono_barra_025(*id, width, height, tx, ty, pop, k));
        } else {
            let tx = sw / 2.0 + (i as f32 - 4.0) * 20.0 * k;
            out.extend(hud_cubo_vertices_en(
                *id,
                width,
                height,
                tx,
                240.0 - 12.0 * k,
                0.66 * k,
                None,
            ));
        }
    }
    out
}

/// Corazones de la GUI de 0.24/0.25. La mascara es 9x9 con contorno oscuro,
/// como el sprite del jar, y la fila va alineada con la barra rapida.
fn hud_corazones_vertices(salud: i32, width: u32, height: u32) -> Vec<f32> {
    const MASCARA: [&str; 9] = [
        ".ooooooo.",
        "o#w#####o",
        "o#######o",
        "o#######o",
        "o#######o",
        ".o#####o.",
        "..o###o..",
        "...o#o...",
        "....o....",
    ];
    let base = height as f32 / 240.0;
    let k = escala_interfaz();
    let esc = base * k;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let x0 = sw / 2.0 - 91.0 * k;
    let mut out = Vec::with_capacity(10 * 81 * 6 * 7);
    for i in 0..10 {
        let x = x0 + i as f32 * 8.0 * k;
        let y = 240.0 - 32.0 * k;
        let lleno = salud >= (i as i32 + 1) * 2;
        let medio = salud == i as i32 * 2 + 1;
        for (py, fila) in MASCARA.iter().enumerate() {
            for (px, celda) in fila.chars().enumerate() {
                let color = match celda {
                    'o' => [0.0, 0.0, 0.0, 0.95],
                    'w' if lleno || medio => [1.0, 1.0, 1.0, 1.0],
                    'w' => [0.20, 0.20, 0.20, 0.95],
                    '#' if lleno || (medio && px <= 4) => [1.0, 0.0, 0.0, 1.0],
                    '#' => [0.20, 0.20, 0.20, 0.95],
                    _ => continue,
                };
                ui_rect(
                    &mut out,
                    (x + px as f32 * k) * base,
                    (y + py as f32 * k) * base,
                    esc,
                    esc,
                    color,
                    width,
                    height,
                );
            }
        }
    }
    out
}

// Rejillas del inventario. 0.0.20a-0.0.23a usan 8 columnas de 24 desde
// (b/2-96, c/2-48); Select block (0.28-0.30) usa 9 columnas desde
// (b/2-108, c/2-60). Las dos caben en cinco filas.
const INV_COLS_OLD: usize = 8;
const INV_COLS_LATE: usize = 9;
const INV_ROWS: usize = 5;
const INV_PASO: f32 = 24.0;
const INV_ANCHO_OLD: f32 = INV_COLS_OLD as f32 * INV_PASO;
const INV_Y_OLD: f32 = 72.0;
const INV_Y_LATE: f32 = 60.0;

fn hud_inventario_vertices(
    ids: &[u8],
    width: u32,
    height: u32,
    filas: usize,
    select_block: bool,
    seleccionado: usize,
) -> Vec<Vertex> {
    let sh = 240.0f32;
    let sw = width as f32 * 240.0 / height.max(1) as f32;
    let cols = if select_block { INV_COLS_LATE } else { INV_COLS_OLD };
    let mut out = Vec::with_capacity(ids.len().min(cols * filas) * HUD_VERTS);
    for (i, id) in ids.iter().take(cols * filas).enumerate() {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        // e/d.java: translate(b/2-108, c/2-60) y el cubo queda centrado 10
        // unidades a la derecha y 5 abajo. b/d.java usa -96/-48 y el mismo
        // desplazamiento. `hud_cubo_vertices_en` recibe el centro, no el
        // ancla de la matriz del jar.
        let (cx, cy) = if select_block {
            (
                sw / 2.0 - 108.0 + col * INV_PASO + 10.0,
                INV_Y_LATE + row * INV_PASO + 5.0,
            )
        } else {
            (
                (sw - INV_ANCHO_OLD) / 2.0 + col * INV_PASO + 10.0,
                INV_Y_OLD + row * INV_PASO + 5.0,
            )
        };
        // El jar escala 10 sobre una base de 16: 10/16 = 0.625. El bloque
        // elegido de Select block se multiplica por 1.6.
        let escala = if select_block && i == seleccionado { 0.625 * 1.6 } else { 0.625 };
        out.extend(hud_cubo_vertices_en(*id, width, height, cx, cy, escala, None));
    }
    out
}

/// Nombre de otro jugador apuntado, como `NetworkPlayer.renderHover`: va en
/// coordenadas de GUI (alto 240), con su sombra y la escala 0.05 del jar.
pub struct NombreHud {
    pub texto: String,
    pub sombra: String,
    /// Centro horizontal y borde superior del texto en unidades de GUI.
    pub x: f32,
    pub y: f32,
    pub esc: f32,
    pub amarillo: bool,
}

fn hsv_a_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h6 = (h.fract() + 1.0).fract() * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Estado del TextureFX de agua de 0.24-0.30-s
/// (com.mojang.minecraft.b.a.b, tile de agua `a.l.ab`): los cuatro campos
/// `d/e/f/g` de 256 floats (rejilla 16x16), el contador `h` y los 1024 bytes
/// RGBA que se suben al tile del atlas.
struct TexturaAguaFx {
    d: [f32; 256],
    f: [f32; 256],
    g: [f32; 256],
    rgba: [u8; 1024],
    h: u32,
    semilla: u32,
}

impl TexturaAguaFx {
    fn new() -> Self {
        let mut fx = Self {
            d: [0.0; 256],
            f: [0.0; 256],
            g: [0.0; 256],
            rgba: [0; 1024],
            h: 0,
            semilla: 0x9E37_79B9,
        };
        // TextureManager.a(TextureFX) llama a a() una vez al registrarlo.
        fx.paso();
        fx
    }

    fn azar(&mut self) -> f32 {
        let mut x = self.semilla;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.semilla = x;
        (x as f64 / 4_294_967_296.0) as f32
    }

    /// b.a.b.a(): tres muestras horizontales por celda (suma/3.3 + f*0.8),
    /// `f += g*0.05`, `g -= 0.1` y reinicio aleatorio de `g` con p=0.05.
    fn paso(&mut self) {
        self.h = self.h.wrapping_add(1);
        let mut nuevo = [0.0f32; 256];
        for i in 0..16usize {
            for j in 0..16usize {
                let mut suma = 0.0f32;
                for k in (i as i32 - 1)..=(i as i32 + 1) {
                    let ix = ((k & 15) + (((j as i32) & 15) << 4)) as usize;
                    suma += self.d[ix];
                }
                let idx = i + (j << 4);
                nuevo[idx] = suma / 3.3 + self.f[idx] * 0.8;
            }
        }
        for i in 0..16usize {
            for j in 0..16usize {
                let idx = i + (j << 4);
                self.f[idx] += self.g[idx] * 0.05;
                if self.f[idx] < 0.0 {
                    self.f[idx] = 0.0;
                }
                self.g[idx] -= 0.1;
                if self.azar() < 0.05 {
                    self.g[idx] = 0.5;
                }
            }
        }
        self.d = nuevo;
        for n in 0..256 {
            let mut a = self.d[n];
            if a > 1.0 {
                a = 1.0;
            }
            if a < 0.0 {
                a = 0.0;
            }
            let sq = a * a;
            let r = (32.0 + sq * 32.0) as i32;
            let g = (50.0 + sq * 64.0) as i32;
            let b = 255;
            let alfa = (146.0 + sq * 50.0) as i32;
            let o = n * 4;
            self.rgba[o] = r as u8;
            self.rgba[o + 1] = g as u8;
            self.rgba[o + 2] = b as u8;
            self.rgba[o + 3] = alfa as u8;
        }
    }
}

/// Estado del TextureFX de lava de 0.24-0.30-s
/// (com.mojang.minecraft.b.a.a, tile de lava `a.n.ab`): rejilla 3x3 con
/// desplazamiento senoidal y colores naranjas (r=155+100a, g=255a^2,
/// b=128a^4, alfa 255).
struct TexturaLavaFx {
    d: [f32; 256],
    f: [f32; 256],
    g: [f32; 256],
    rgba: [u8; 1024],
    semilla: u32,
}

impl TexturaLavaFx {
    fn new() -> Self {
        let mut fx = Self {
            d: [0.0; 256],
            f: [0.0; 256],
            g: [0.0; 256],
            rgba: [0; 1024],
            semilla: 0x85EB_CA6B,
        };
        fx.paso();
        fx
    }

    fn azar(&mut self) -> f32 {
        let mut x = self.semilla;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.semilla = x;
        (x as f64 / 4_294_967_296.0) as f32
    }

    /// b.a.a.a(): rejilla 3x3 con offsets de seno, `f += g*0.01`,
    /// `g -= 0.06` y reinicio aleatorio de `g` con p=0.005.
    fn paso(&mut self) {
        let mut nuevo = [0.0f32; 256];
        let tau = std::f32::consts::TAU;
        for i in 0..16usize {
            for j in 0..16usize {
                let off4 = ((j as f32 * tau / 16.0).sin() * 1.2) as i32;
                let off5 = ((i as f32 * tau / 16.0).sin() * 1.2) as i32;
                let mut suma = 0.0f32;
                for k in (i as i32 - 1)..=(i as i32 + 1) {
                    for l in (j as i32 - 1)..=(j as i32 + 1) {
                        let ix = (((k + off4) & 15) + (((l + off5) & 15) << 4)) as usize;
                        suma += self.d[ix];
                    }
                }
                let idx = i + (j << 4);
                let mezcla = (self.f[(i & 15) + ((j & 15) << 4)]
                    + self.f[((i + 1) & 15) + ((j & 15) << 4)]
                    + self.f[((i + 1) & 15) + (((j + 1) & 15) << 4)]
                    + self.f[(i & 15) + (((j + 1) & 15) << 4)])
                    / 4.0
                    * 0.8;
                nuevo[idx] = suma / 10.0 + mezcla;
                self.f[idx] += self.g[idx] * 0.01;
                if self.f[idx] < 0.0 {
                    self.f[idx] = 0.0;
                }
                self.g[idx] -= 0.06;
                if self.azar() < 0.005 {
                    self.g[idx] = 1.5;
                }
            }
        }
        self.d = nuevo;
        for n in 0..256 {
            let mut a = self.d[n] * 2.0;
            if a > 1.0 {
                a = 1.0;
            }
            if a < 0.0 {
                a = 0.0;
            }
            let r = (a * 100.0 + 155.0) as i32;
            let g = (a * a * 255.0) as i32;
            let b = (a * a * a * a * 128.0) as i32;
            let o = n * 4;
            self.rgba[o] = r as u8;
            self.rgba[o + 1] = g as u8;
            self.rgba[o + 2] = b as u8;
            self.rgba[o + 3] = 255;
        }
    }
}

pub struct Renderer {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub pipeline: wgpu::RenderPipeline,
    /// Malla opaca del terreno (sin alpha-test ni discard): deja que la GPU
    /// descarte los pixeles tapados antes de muestrear el atlas.
    pub pipeline_opaco: wgpu::RenderPipeline,
    /// Cubos del HUD (barra rapida de las Classic). Mismo shader que el mundo
    /// pero sin test de profundidad: el HUD ya no tiene un pase propio donde
    /// limpiar la z.
    pub hud_cube_pipeline: wgpu::RenderPipeline,
    pub liquid_pipeline: wgpu::RenderPipeline,
    pub bind_group: wgpu::BindGroup,
    /// 0.24/0.25: roca y agua del borde con textura 16x16 y sampler Repeat.
    /// No usan el atlas del mundo: asi el UV 0..128 repite cada bloque.
    pub borde_bg: wgpu::BindGroup,
    pub borde_agua_bg: wgpu::BindGroup,
    pub uniform_buf: wgpu::Buffer,
    pub depth_tex: wgpu::Texture,
    pub depth_view: wgpu::TextureView,
    pub chunks: Vec<Option<Chunk>>,
    /// Caras con alpha-test (hojas, arbusto, plantas), en su propia malla para
    /// el pase opaco siga sin discard.
    pub chunks_recorte: Vec<Option<Chunk>>,
    pub chunks_recorte_fog: Vec<Option<Chunk>>,
    /// Columnas de chunks del mundo y su altura, para descartar los que quedan
    /// fuera de la vista sin recorrer sus vertices.
    chunk_nx: usize,
    chunk_fondo: usize,
    /// RD_SIN_CULL apaga el descarte por frustum: solo para medir el antes.
    cull: bool,
    pub chunks_liquidos: Vec<Option<Chunk>>,
    pub chunks_liquidos_fog: Vec<Option<Chunk>>,
    // 0.24/0.25: borde de roca y plano de agua que el jar dibuja fuera del mundo.
    pub borde: Option<Chunk>,
    pub borde_agua: Option<Chunk>,
    pub hit_pipeline: wgpu::RenderPipeline,
    pub hit_preview_pipeline: wgpu::RenderPipeline,
    pub hit_uniform: wgpu::Buffer,
    pub hit_bind_group: wgpu::BindGroup,
    // Rotura (SurvivalMode -> LevelRenderer.h): las 6 caras del bloque con la
    // textura de grieta 240 + (int)(progreso * 10), multiplicando el color.
    pub crack_pipeline: wgpu::RenderPipeline,
    pub crack_uniform: wgpu::Buffer,
    pub crack_bg: wgpu::BindGroup,
    pub crack_vbuf: wgpu::Buffer,
    pub destroy: Option<((i32, i32, i32), u32)>,
    pub ui_pipeline: wgpu::RenderPipeline,
    /// Botones tactiles del port de Android; `None` en escritorio con raton.
    pub tactil: Option<Tactil>,
    // HUD de Classic con la fuente default.gif del jar.
    pub hud_fuente: Option<([u8; 128], f32, f32)>,
    pub text_pipeline: wgpu::RenderPipeline,
    pub text_uniform: wgpu::Buffer,
    pub text_bind_group: wgpu::BindGroup,
    pub text_vbuf: wgpu::Buffer,
    pub text_font_bg: Option<wgpu::BindGroup>,
    pub text_verts: usize,
    /// Segunda tanda de texto del HUD, con otro color: el `&e` amarillo que
    /// usa el jar para el Score de 0.25. Mismo pipeline, otro uniform.
    pub text2_uniform: wgpu::Buffer,
    pub text2_bind_group: wgpu::BindGroup,
    pub text2_vbuf: wgpu::Buffer,
    pub text_verts2: usize,
    /// Tercera tanda de texto: el gris del boton desactivado del jar.
    pub text3_uniform: wgpu::Buffer,
    pub text3_bind_group: wgpu::BindGroup,
    pub text3_vbuf: wgpu::Buffer,
    pub text_verts3: usize,
    /// Cuarta tanda: el amarillo puro 0xFFFF00 del nombre de Notch.
    pub text4_uniform: wgpu::Buffer,
    pub text4_bind_group: wgpu::BindGroup,
    pub text4_vbuf: wgpu::Buffer,
    pub text_verts4: usize,
    /// Texto del menu de pausa: va despues del velo, encima del HUD. El jar
    /// dibuja el HUD primero y la pantalla de pausa (velo, botones y rotulos)
    /// despues; separarlo de `text_vbuf` conserva ese orden.
    pub hud_menu_lineas: Vec<(String, f32, f32)>,
    pub textm_uniform: wgpu::Buffer,
    pub textm_bind_group: wgpu::BindGroup,
    pub textm_vbuf: wgpu::Buffer,
    pub text_vertsm: usize,
    /// Fraccion del popTime de cada casilla de la barra (0 = sin animacion).
    pub hotbar_pop: [f32; 9],
    pub ui_uniform: wgpu::Buffer,
    pub ui_bind_group: wgpu::BindGroup,
    pub ui_vbuf: wgpu::Buffer,
    pub hit_tex_bg: wgpu::BindGroup,
    pub hit_flat_bg: wgpu::BindGroup,
    pub hit_face_vbuf: wgpu::Buffer,
    // Modelos de personaje
    pub model_pipeline: wgpu::RenderPipeline,
    pub model_brillo_pipeline: wgpu::RenderPipeline,
    pub model_uniform: wgpu::Buffer,
    pub model_bind_group: wgpu::BindGroup,
    pub model_fog_bind_group: wgpu::BindGroup,
    pub model_tex_bgl: wgpu::BindGroupLayout,
    pub model_bg: Option<wgpu::BindGroup>,
    pub model_vbuf: wgpu::Buffer,
    // Particulas: buffer persistente que se reescribe cada frame (como el de
    // los modelos), en vez de crear buffers nuevos por frame.
    pub part_vbuf: wgpu::Buffer,
    pub part_fondo_vbuf: wgpu::Buffer,
    pub part_ibuf: wgpu::Buffer,
    pub part_count: u32,
    pub part_fondo_count: u32,
    // Items: segundo pase aditivo de Item.render (glBlendFunc(SRC_ALPHA, ONE)).
    pub part_brillo_vbuf: wgpu::Buffer,
    pub part_brillo_fondo_vbuf: wgpu::Buffer,
    pub part_brillo_count: u32,
    pub part_brillo_fondo_count: u32,
    brillo_pipeline: wgpu::RenderPipeline,
    // 0.27: humo y gotas de particles.png, con alfa de textura.
    pub part_alpha_vbuf: wgpu::Buffer,
    pub part_alpha_fondo_vbuf: wgpu::Buffer,
    pub part_alpha_count: u32,
    pub part_alpha_fondo_count: u32,
    pub part_alpha_bg: Option<wgpu::BindGroup>,
    pub part_alpha_fog_bg: Option<wgpu::BindGroup>,
    part_alpha_pipeline: wgpu::RenderPipeline,
    // 0.27: lluvia de rain.png, quads verticales con alfa por columna.
    pub rain_vbuf: wgpu::Buffer,
    pub rain_count: u32,
    pub rain_bg: Option<wgpu::BindGroup>,
    rain_pipeline: wgpu::RenderPipeline,
    // 0.27: segundo pase aditivo del cubo de TNT.
    pub tnt_vbuf: wgpu::Buffer,
    pub tnt_count: u32,
    tnt_pipeline: wgpu::RenderPipeline,
    // Densidad y color de la niebla del pase oscuro: la familia nueva usa
    // 0.06 y la mitad de alfa que rd-132211. El juego cambia el color cuando
    // la camara esta dentro de lava en 0.0.13a.
    pub fog_densidad: f32,
    pub fog_color: [f32; 4],
    /// Densidad para el pase principal cuando la camara esta dentro de un
    /// liquido; 0 fuera del agua/lava deja el cielo sin niebla.
    pub fog_densidad_principal: f32,
    /// 0.0.14a base: niebla lineal azul (start 0, end 1024 por defecto).
    /// Las demas versiones conservan su niebla exponencial/cuadratica.
    pub fog_color_principal: [f32; 4],
    pub fog_exp_principal: f32,
    pub fog_linear_principal: f32,
    pub fog_start_principal: f32,
    pub fog_end_principal: f32,
    pub hit_alpha_escala: f32,
    // Bloque que se colocaria con el clic: si esta, renderHit va texturado con
    // blending normal; si no, velo blanco aditivo (modo romper).
    pub hit_preview: Option<u8>,
    // Cruz de mira (la dibuja el juego que la quiera, como el original)
    pub mostrar_cruz: bool,
    /// Classic: lineas del HUD en coordenadas de la GUI (alto 240), como
    /// Minecraft.drawGui (version arriba y "N fps, N chunk updates").
    pub hud_lineas: Vec<(String, f32, f32)>,
    /// Nombres sobre otros jugadores apuntados (0.30-s: solo el apuntado).
    pub hud_nombres: Vec<NombreHud>,
    /// 0.25: puntuacion alineada al borde derecho de la GUI.
    pub hud_derecha: Vec<String>,
    /// 0.24/0.25: flechas alineadas abajo a la derecha.
    pub hud_abajo_derecha: Vec<String>,
    /// 0.24/0.25: salud para los corazones; -1 los desactiva.
    pub hud_corazones: i32,
    /// 0.24/0.25: airSupply para las burbujas; -1 las desactiva.
    pub hud_aire: i32,
    /// Coordenadas del extra F3 en las versiones sin HUD propio.
    pub coords: Option<String>,
    /// F2: copia el frame actual a PNG al terminar de dibujarlo.
    pub pedir_captura: bool,
    /// Ruta fija para la captura (RD_CAPTURA); sin ella va a screenshots/.
    pub captura_ruta: Option<String>,
    /// Ya se guardo la captura de `captura_ruta`.
    pub captura_hecha: bool,
    /// Captura secreta de la primera entrada al mundo: se guarda como
    /// `screenshot.png` en la carpeta del mundo (el directorio actual) sin aviso
    /// en pantalla y sin pisar una que ya exista.
    pub captura_mundo: bool,
    /// Rayo del reinicio: 1 al reaparecer y baja a 0 en medio segundo.
    pub rayo: f32,
    /// Aviso de captura realizada: `Some` mientras corre la animacion.
    pub toast_inicio: Option<std::time::Instant>,
    pub toast_vbuf: wgpu::Buffer,
    pub toast_verts: usize,
    pub toast_pipeline: wgpu::RenderPipeline,
    // Cubo del bloque elegido en la esquina (RubyDung.drawGui)
    pub hud_bloque: Option<u8>,
    /// rd-160052 dibuja su GUI en pixeles de la ventana (glOrtho(0, width,
    /// height, 0)): el cubo va en (width-48, 48) a escala 48 y la cruz mide 17
    /// px. rd-20090515 y rd-161348 usan el espacio de 240 de alto, con el cubo
    /// de 16 y la cruz de 9.
    pub hud_rd160052: bool,
    /// rd-161348: cruz de 2 px y preview de la esquina espejado.
    pub hud_rd161348: bool,
    /// 0.0.13a: contorno negro fino alrededor del bloque apuntado.
    pub contorno_seleccion: bool,
    // 0.0.19a: barra rapida de nueve bloques. Vacia en las versiones anteriores.
    pub hotbar: Vec<u8>,
    pub hotbar_sel: usize,
    // 0.0.20a: inventario con todos los bloques, abierto con B.
    pub inventario: Vec<u8>,
    pub inventario_sel: usize,
    pub inventario_visible: bool,
    /// 0.28-0.30: pantalla "Select block" de e/d.java, con panel 240x150 y
    /// cubos a paso 24 en vez de la rejilla oscura de 0.0.20a.
    pub select_block: bool,
    /// Filas de la rejilla: 4 en 0.0.20a y 5 en 0.28/0.29 (41 bloques).
    pub inventario_filas: usize,
    /// 0.0.21a pinta el inventario con fondo gris en vez del panel oscuro.
    pub inventario_gris: bool,
    pub hud_uniform: wgpu::Buffer,
    pub hud_bg: wgpu::BindGroup,
    pub hud_vbuf: wgpu::Buffer,
    /// 0.24/0.25: la GUI se pinta con /gui/gui.png y /gui/icons.png del jar.
    pub hud_jar: bool,
    /// La barra rapida usa gui.png del jar (0.19a-0.23a y 0.24-0.30). Va aparte
    /// de `hud_jar` porque 0.19a-0.23a no tienen icons.png ni corazones.
    pub hud_barra_jar: bool,
    /// Botones del menu de pausa del jar: (x, y, ancho, alto) en coordenadas de
    /// la GUI y estado de gui.png (0 desactivado, 1 normal, 2 con el raton).
    pub hud_botones: Vec<([f32; 4], u8)>,
    /// Texto a doble tamano: el "Game over!" de c/p.java (glScalef(2,2,2)).
    pub hud_grande: Vec<(String, f32, f32)>,
    /// Pantalla de muerte: velo en gradiente 0x60500000 -> 0xA0803030.
    pub hud_velo_muerte: bool,
    /// 0.26 quito el gradiente: el velo de muerte va de un solo color.
    pub hud_velo_plano: bool,
    pub outline_uniform: wgpu::Buffer,
    pub outline_bg: wgpu::BindGroup,
    pub outline_vbuf: wgpu::Buffer,
    /// Velo del menu: rango de ui_vbuf que se dibuja DESPUES del HUD (el jar
    /// pinta la pantalla encima de corazones y barra).
    pub ui_velo_ini: u32,
    pub ui_velo_n: u32,
    /// Quads de gui.png que van encima del velo (los botones).
    pub hud_menu_n: u32,
    pub hud_gui_bg: Option<wgpu::BindGroup>,
    pub hud_gui_tam: [f32; 2],
    pub hud_icons_bg: Option<wgpu::BindGroup>,
    pub hud_icons_tam: [f32; 2],
    /// icons.png generado (no viene del jar): corazones sin parpadeo de dano.
    pub hud_icons_reserva: bool,
    pub hud_tex_vbuf: wgpu::Buffer,
    pub hud_gui_n: u32,
    pub hud_icons_n: u32,
    /// Atlas vivo: permite animar los tiles de agua y lava en 0.24-0.30-s.
    pub atlas: wgpu::Texture,
    agua_fx: TexturaAguaFx,
    lava_fx: TexturaLavaFx,
    /// lastHealth del jugador: los corazones blancos de la vida perdida.
    pub hud_salud_previa: i32,
    /// invulnerableTime del jugador, que hace parpadear los corazones.
    pub hud_invulnerable: i32,
    pub hud_tick: i32,
    /// Color de cielo (Level.skyColor del jar: 0x99CCFF en 0.24/0.25).
    pub cielo: [f32; 3],
    /// 0.24/0.25: bloque sostenido en primera persona (el cubo grande del
    /// original). Se dibuja antes de corazones y hotbar.
    pub mano_bloque: Option<u8>,
    pub mano_vbuf: wgpu::Buffer,
    // Caras de la capa 1 (con bloque encima): el original las dibuja aparte con
    // niebla exponencial densa y casi negra.
    pub chunks_fog: Vec<Option<Chunk>>,
    pub fog_uniform: wgpu::Buffer,
    pub fog_bg: wgpu::BindGroup,
    // Nubes de 0.0.14a: plano a Level.depth+2 con clouds.png del jar.
    pub cloud_pipeline: wgpu::RenderPipeline,
    pub cloud_bg: Option<wgpu::BindGroup>,
    pub cloud_vbuf: wgpu::Buffer,
    pub cloud_ibuf: wgpu::Buffer,
    pub nubes: bool,
    /// Plano lejano de la camara en bloques. 512 por defecto; la F de
    /// c0.0.12a lo acerca a la distancia elegida, y asi el terreno de mas alla
    /// queda recortado sin tocar las mallas (los bordes de chunk no tienen
    /// caras y descartar chunks enteros abria agujeros).
    pub far: f32,
    pub nubes_dim: [f32; 3],
    pub nubes_inicio: std::time::Instant,
    // Plano de cielo de `a/g.java`: quad a Level.depth+10 con el color de la
    // familia (0x99CCFF desde 0.24). El jar lo pinta sin textura, asi que va
    // un texel de ese color que se reescribe cada frame.
    pub cielo_plano: bool,
    pub cielo_plano_color: [f32; 3],
    cielo_tex: wgpu::Texture,
    cielo_bg: wgpu::BindGroup,
    cielo_vbuf: wgpu::Buffer,
}

pub struct Chunk {
    pub vbuf: wgpu::Buffer,
    pub ibuf: wgpu::Buffer,
    pub icount: u32,
}

#[repr(C)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    fog_color: [f32; 4],
    camera_pos: [f32; 4],
    fog_density: f32,
    fog_exp: f32,
    fog_linear: f32,
    fog_start: f32,
    fog_end: f32,
    _pad: [f32; 2],
    time: f32,
}

impl Renderer {
    pub async fn new(window: Arc<Window>) -> Self {
        iniciar_presencia_discord();
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .expect("no se pudo crear la superficie de wgpu para la ventana");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("no hay ninguna GPU compatible con wgpu en este equipo");
        // Android con GLES solo permite 16 KB de uniform buffer por binding, y
        // el limite por defecto de wgpu pide 64 KB: request_device fallaba con
        // LimitsExceeded y el juego moria al arrancar en el telefono. Los
        // uniformes del juego miden 256 bytes, asi que se pide lo que permita el
        // adaptador; en Vulkan y en escritorio ese limite ya es 64 KB o mas y
        // esto no cambia nada.
        let mut limits = wgpu::Limits::default();
        limits.max_uniform_buffer_binding_size = limits
            .max_uniform_buffer_binding_size
            .min(adapter.limits().max_uniform_buffer_binding_size);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .expect("la GPU no acepta el dispositivo de wgpu");
        let caps = surface.get_capabilities(&adapter);
        // Sin sRGB para que el color de cielo (0.5, 0.8, 1.0) salga igual que en el GL original
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            // COPY_SRC deja a F2 copiar el frame a un PNG antes de presentarlo.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            // El original no usa vsync (su bucle corre libre): sin este modo, el
            // FPS de las dos versiones no es comparable.
            present_mode: wgpu::PresentMode::AutoNoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
        });
        let terrain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terrain shader"),
            source: wgpu::ShaderSource::Wgsl(TERRAIN_SHADER_WGSL.into()),
        });
        let terrain_opaco_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terrain opaco shader"),
            source: wgpu::ShaderSource::Wgsl(TERRAIN_OPACO_SHADER_WGSL.into()),
        });

        // El atlas puede ser el de otra version (familia B tiene 6 tiles distintos):
        // RD_ATLAS_VERSION elige de que jar se saca, por defecto rd-132211.
        let version_atlas = std::env::var("RD_ATLAS_VERSION").unwrap_or_else(|_| "rd-132211".to_string());
        // La release real de 0.0.13a no se conserva; su atlas se toma prestado
        // del reupload oficial 0.0.13a_03, que es el que queda.
        // 0.0.14a esta perdida; el atlas que queda es el de la ultima build de
        // desarrollo, 0.0.14a_08, que ya trae arena, grava, menas, troncos y
        // hojas en los tiles definitivos.
        let atlas_source: &str = match version_atlas.as_str() {
            "c0.0.13a" => "c0.0.13a_03",
            "c0.0.14a" => "c0.0.14a_08",
            _ => version_atlas.as_str(),
        };
        // 0.0.15a-0.0.18a tienen su propio terrain.png en el jar (a menudo
        // bajo el id del reupload, que resuelve id_de_jar). Si esa copia no
        // esta instalada, se conserva el respaldo de 0.0.14a_08 para no dejar
        // los tiles nuevos en magenta.
        let atlas_fallback = matches!(
            version_atlas.as_str(),
            "c0.0.15a"
                | "c0.0.15a_01"
                | "c0.0.15a_02"
                | "c0.0.16a"
                | "c0.0.16a_02"
                | "c0.0.17a"
                | "c0.0.18a"
                | "c0.0.18a_02"
        )
        .then_some("c0.0.14a_08");
        // Prioridad: RD_ATLAS (ruta elegida a mano o detectada por el launcher) ->
        // jar de la version en %APPDATA% -> terrain.png del jar de rd-132211 ->
        // textura de reemplazo propia.
        let usar_jar = crate::importar::activo();
        let mut atlas_data = if usar_jar { std::env::var("RD_ATLAS").ok() } else { None }
            .and_then(|r| cargar_atlas_de_ruta(&r))
            .filter(|(w, h, _)| *w == ATLAS_SIZE as u32 && *h == ATLAS_SIZE as u32)
            .map(|(_, _, px)| px)
            .or_else(|| {
                cargar_png_del_jar(atlas_source, "terrain.png")
                    .filter(|(w, h, _)| *w == ATLAS_SIZE as u32 && *h == ATLAS_SIZE as u32)
                    .map(|(_, _, px)| px)
            })
            .or_else(|| {
                atlas_fallback
                    .and_then(|v| cargar_png_del_jar(v, "terrain.png"))
                    .filter(|(w, h, _)| *w == ATLAS_SIZE as u32 && *h == ATLAS_SIZE as u32)
                    .map(|(_, _, px)| px)
            })
            // 0.0.3a, 0.0.9a y 0.0.10a no tienen jar propio: usan el de c0.0.11a, que es
            // la primera Classic conservada y de donde salen estas versiones.
            .or_else(|| {
                cargar_png_del_jar("c0.0.11a", "terrain.png")
                    .filter(|(w, h, _)| *w == ATLAS_SIZE as u32 && *h == ATLAS_SIZE as u32)
                    .map(|(_, _, px)| px)
            })
            .or_else(load_original_atlas)
            .unwrap_or_else(generate_atlas);
        // c0.0.12a anadio agua, lava y bedrock. El jar de 0.0.11a no trae esas
        // caras. Primero se intentan importar del jar oficial de c0.0.13a_03
        // (la version con lava mas antigua que sigue en el launcher); si no
        // esta instalada, se pintan los tiles propios del port. Las versiones
        // 0.0.13a usan el mismo atlas oficial, pero conservan su lava opaca.
        let familia_012 = es_familia_012a(&version_atlas);
        if usar_jar && (familia_012 || version_atlas == "c0.0.13a" || version_atlas == "c0.0.13a_03") {
            let fuente = if familia_012 {
                std::env::var("RD_ATLAS_012").ok()
                    .and_then(|r| cargar_atlas_de_ruta(&r))
                    .or_else(|| cargar_png_del_jar("c0.0.13a_03", "terrain.png"))
            } else {
                cargar_png_del_jar("c0.0.13a_03", "terrain.png")
            }
            .filter(|(w, h, _)| *w == ATLAS_SIZE as u32 && *h == ATLAS_SIZE as u32)
            .map(|(_, _, px)| px);
            let importado = fuente
                .as_deref()
                .map(|src| importar_tiles_desde_013a_con_alfa(&mut atlas_data, src, familia_012))
                .unwrap_or(false);
            if !importado {
                parchear_atlas_clasico_012(&mut atlas_data);
            }
        }
        // Si no esta el jar de 0.0.14a_08, el atlas cae en el de 0.0.11a y los
        // tiles nuevos seguiran siendo el magenta de relleno. Se pintan los
        // colores propios del port (no son texturas de Mojang).
        // Un mundo guardado por una version posterior (0.0.14a o mas) puede
        // traer arena, grava, menas, troncos u hojas. El atlas de 0.0.11a-
        // 0.0.13a no tiene esos tiles: se copian del jar 0.0.14a_08 si esta
        // instalado, para que un mundo importado no salga en magenta.
        if familia_012
            || matches!(version_atlas.as_str(), "c0.0.11a" | "c0.0.13a" | "c0.0.13a_03")
        {
            if let Some((w, h, px)) = cargar_png_del_jar("c0.0.14a_08", "terrain.png") {
                if w == ATLAS_SIZE as u32 && h == ATLAS_SIZE as u32 {
                    importar_tiles_faltantes(&mut atlas_data, &px, &[18, 19, 20, 21, 22, 32, 33, 34]);
                }
            }
            // Flores y setas: llegan en 0.0.20a, pero un mundo guardado por una
            // version posterior puede traerlas igualmente.
            if let Some((w, h, px)) = cargar_png_del_jar("c0.0.20a_01", "terrain.png") {
                if w == ATLAS_SIZE as u32 && h == ATLAS_SIZE as u32 {
                    importar_tiles_faltantes(&mut atlas_data, &px, &[12, 13, 28, 29]);
                }
            }
        }
        if es_familia_014a(&version_atlas) {
            let tx = 18 % TILES_PER_ROW;
            let ty = 18 / TILES_PER_ROW;
            let i = ((ty * TILE + 8) * ATLAS_SIZE + tx * TILE + 8) * 4;
            let magenta = atlas_data[i] > 180 && atlas_data[i + 1] < 150 && atlas_data[i + 2] > 200;
            if magenta {
                parchear_atlas_014(&mut atlas_data);
            }
        }
        // Los bloques de 0.0.19a y 0.0.20a (esponja, cristal, oro, telas,
        // flores y setas) estan en el terrain.png del jar, asi que se usan tal
        // cual. Lo unico que no vive ahi es la flecha: 0.24/0.25 la traen en
        // item/arrows.png y se copia al atlas desde el jar. 0.28-0.30 tambien
        // la llevan, pero el esqueleto dispara igual en creativo: sin esto la
        // flecha de 0.30-c se dibujaba invisible.
        if matches!(
            version_atlas.as_str(),
            "0.24_SURVIVAL_TEST"
                | "0.25_SURVIVAL_TEST"
                | "0.26_SURVIVAL_TEST"
                | "0.27_SURVIVAL_TEST"
                | "0.28_01"
                | "0.29"
                | "0.29_01"
                | "0.29_02"
                | "0.30-c"
                | "0.30-s"
                | "0.30_01c"
        ) {
            let flechas = if usar_jar { std::env::var("RD_ARROWS").ok() } else { None }
                .and_then(|r| cargar_atlas_de_ruta(&r))
                .or_else(|| cargar_png_del_jar(&version_atlas, "item/arrows.png"));
            if let Some((w, h, px)) = flechas {
                importar_flechas_del_jar(&mut atlas_data, w as usize, h as usize, &px);
            }
        }
        // RD_ATLAS_DUMP=1 escribe el atlas que se esta usando, para comprobarlo
        // contra el terrain.png del jar (careo de texturas).
        if std::env::var_os("RD_ATLAS_DUMP").is_some() {
            let f = std::fs::File::create("atlas_port.png");
            if let Ok(f) = f {
                let mut enc = png::Encoder::new(std::io::BufWriter::new(f), ATLAS_SIZE as u32, ATLAS_SIZE as u32);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                if let Ok(mut w) = enc.write_header() {
                    let _ = w.write_image_data(&atlas_data);
                }
            }
        }
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE as u32,
                height: ATLAS_SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas_data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS_SIZE as u32 * 4),
                rows_per_image: Some(ATLAS_SIZE as u32),
            },
            wgpu::Extent3d {
                width: ATLAS_SIZE as u32,
                height: ATLAS_SIZE as u32,
                depth_or_array_layers: 1,
            },
        );
        let atlas_view = atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        // La lluvia repite rain.png en horizontal y vertical (UV 0..2 y
        // n*2/8 + animacion); el muestreo nearest es el del jar.
        let sampler_rep = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sampler repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pl"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let crear_pipeline_terreno = |modulo: &wgpu::ShaderModule, etiqueta: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(etiqueta),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: modulo,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Vertex::layout()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: modulo,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Greater,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = crear_pipeline_terreno(&terrain_shader, "pipeline");
        let pipeline_opaco = crear_pipeline_terreno(&terrain_opaco_shader, "pipeline opaco");
        // HUD en el mismo pase que el mundo: los cubos del HUD no pueden usar
        // el pipeline del terreno (compara con `Greater` y la z del mundo ya
        // esta escrita), asi que llevan su copia con `Always`.
        let hud_cube_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hud cube pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 0.27: humo/gotas con particles.png, lluvia con rain.png y el segundo
        // pase aditivo de la TNT. Los tres reutilizan el layout de Vertex.
        let alpha_tex_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("alpha tex shader"),
            source: wgpu::ShaderSource::Wgsl(ALPHA_TEX_SHADER.into()),
        });
        let rain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rain shader"),
            source: wgpu::ShaderSource::Wgsl(RAIN_SHADER.into()),
        });
        let tnt_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tnt alpha shader"),
            source: wgpu::ShaderSource::Wgsl(TNT_ALPHA_SHADER.into()),
        });
        let alpha_tex_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("alpha tex pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &alpha_tex_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &alpha_tex_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let rain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rain pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &rain_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &rain_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let tnt_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tnt alpha pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &tnt_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &tnt_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // glBlendFunc(GL_SRC_ALPHA, GL_ONE): el pase blanco se suma.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Nubes de 0.0.14a: un plano a Level.depth+2 con clouds.png del jar.
        // La 0.0.14a base las introdujo; _08 solo anadio sombras en agua/lava.
        let cloud_bg = cargar_png_del_jar(atlas_source, "clouds.png")
            .or_else(|| Some(generate_nubes_png()))
            .map(|(w, h, rgba)| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("clouds"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let samp = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("cloud sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloud bg"),
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&samp) },
                ],
            })
        });
        // Cielo: mismo plano grande que a/g.java a depth+10, sin textura.
        let cielo_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cielo"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let cielo_view = cielo_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let cielo_samp = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let cielo_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cielo bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&cielo_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&cielo_samp) },
            ],
        });
        let cielo_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cielo vbuf"),
            size: 4 * std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cloud_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud vbuf"),
            size: 4 * std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cloud_indices: [u32; 6] = [0, 1, 2, 0, 2, 3];
        let cloud_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cloud ibuf"),
            contents: unsafe {
                std::slice::from_raw_parts(cloud_indices.as_ptr() as *const u8, 24)
            },
            usage: wgpu::BufferUsages::INDEX,
        });
        let cloud_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cloud pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Greater,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let liquid_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("liquid shader"),
            source: wgpu::ShaderSource::Wgsl(LIQUID_SHADER_WGSL.into()),
        });
        let liquid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquid pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &liquid_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &liquid_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // El color se mezcla, pero el liquido no debe tapar el fondo
                // en el depth buffer: el terreno opaco ya se dibujo antes.
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Greater,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_tex = depth;

        // Pipeline de resaltado (caja del bloque apuntado): cubo unitario + color plano
        let hit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hit shader"),
            source: wgpu::ShaderSource::Wgsl(HIT_SHADER.into()),
        });
        // El resaltado muestrea el atlas, asi que necesita la textura en su propio
        // grupo de bindings (el grupo 0 es solo el uniform de proyeccion y alfa).
        let hit_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hit tex bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let hit_tex_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hit tex bg"),
            layout: &hit_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        // renderHit del original va SIN textura (glDisable(GL_TEXTURE_2D) antes de
        // dibujarlo): es un blanco plano. Para no tocar el shader se le da un
        // texel blanco de 1x1 en lugar del atlas.
        let hit_blanco = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hit blanco"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &hit_blanco,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let hit_blanco_view = hit_blanco.create_view(&wgpu::TextureViewDescriptor::default());
        let hit_flat_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hit flat bg"),
            layout: &hit_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&hit_blanco_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        // 6 vertices de la cara resaltada, reescritos cada frame
        let hit_face_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hit face vbuf"),
            size: (36 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // HUD: cubo del bloque elegido, con el atlas y su propia matriz
        let hud_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud uniform"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hud_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: hud_uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let fog_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fog uniform"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fog_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fog bg"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: fog_uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        // Segunda textura de 0.27: particles.png (humo/gotas) y rain.png. Se
        // leen del jar de la version, no se empaquetan en el atlas de bloques.
        let crear_bg_textura = |uniform: &wgpu::Buffer,
                                samp: &wgpu::Sampler,
                                w: u32,
                                h: u32,
                                rgba: &[u8],
                                label: &str| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(samp) },
                ],
            })
        };
        // Todos los jars desde 0.27 traen particles.png y rain.png: la TNT de
        // 0.30-s suelta SmokeParticle y sin esta textura el humo sale invisible.
        let (rain_bg, part_alpha_bg, part_alpha_fog_bg) = if matches!(
            version_atlas.as_str(),
            "0.26_SURVIVAL_TEST"
                | "0.27_SURVIVAL_TEST"
                | "0.28_01"
                | "0.29"
                | "0.29_01"
                | "0.29_02"
                | "0.30-c"
                | "0.30-s"
                | "0.30_01c"
        ) {
                let lluvia = cargar_png_del_jar(atlas_source, "rain.png")
                    .or_else(|| Some(generate_lluvia_png()));
                let particulas = cargar_png_del_jar(atlas_source, "particles.png")
                    .or_else(|| Some(generate_particulas_png()));
                (
                    lluvia.as_ref().map(|(w, h, px)| {
                        crear_bg_textura(&uniform_buf, &sampler_rep, *w, *h, px, "rain bg")
                    }),
                    particulas.as_ref().map(|(w, h, px)| {
                        crear_bg_textura(&uniform_buf, &sampler, *w, *h, px, "particles bg")
                    }),
                    particulas.as_ref().map(|(w, h, px)| {
                        crear_bg_textura(&fog_uniform, &sampler, *w, *h, px, "particles fog bg")
                    }),
                )
            } else {
                (None, None, None)
            };
        // Borde de 0.25: dos texturas de 16x16 independientes del atlas. El
        // jar usa rock.png/water.png con GL_REPEAT; el UV 0..128 de la malla
        // del borde necesita Repeat de verdad, no un tile estirado.
        let tile_16 = |tile: u32| -> Vec<u8> {
            let tx = (tile % 16) as usize * 16;
            let ty = (tile / 16) as usize * 16;
            let mut px = vec![0u8; 16 * 16 * 4];
            for y in 0..16 {
                let src = ((ty + y) * ATLAS_SIZE + tx) * 4;
                let dst = y * 16 * 4;
                px[dst..dst + 16 * 4]
                    .copy_from_slice(&atlas_data[src..src + 16 * 4]);
            }
            px
        };
        let borde_bg = crear_bg_textura(
            &uniform_buf,
            &sampler_rep,
            16,
            16,
            &tile_16(1), // piedra
            "borde roca",
        );
        let borde_agua_bg = crear_bg_textura(
            &uniform_buf,
            &sampler_rep,
            16,
            16,
            &tile_16(14), // agua de 0.25
            "borde agua",
        );
        let hud_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud vbuf"),
            // Cubo de la esquina + nueve iconos de la barra rapida + 36 del
        // inventario de 0.0.20a.
        size: (HUD_VERTS * 64 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mano_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mano vbuf"),
            size: (HUD_VERTS * 2 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hit bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let hit_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hit uniform"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hit_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hit bg"),
            layout: &hit_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: hit_uniform.as_entire_binding() }],
        });
        let crack_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crack uniform"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let crack_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crack bg"),
            layout: &hit_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: crack_uniform.as_entire_binding() }],
        });
        let crack_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("crack vbuf"),
            size: (36 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Contorno negro de 0.0.13a: uniform, bind group y malla propios para
        // no pisar el color del resaltado ni el de la grieta.
        let outline_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline uniform"),
            size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let outline_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("outline bg"),
            layout: &hit_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: outline_uniform.as_entire_binding() }],
        });
        let outline_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline vbuf"),
            size: (320 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hit pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("hit pl"),
                bind_group_layouts: &[&hit_bgl, &hit_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &hit_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &hit_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // Capa blanca normal: se mezcla hacia blanco, no se suma al
                    // color del bloque (eso lo encendia entero).
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                // La capa ya va 1 mm por delante de la cara (hit_face_vertices),
                // asi que no hace falta depth bias.
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // Preview de colocacion: mismo shader y geometria, pero blending normal
        // (GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA), descarte de caras traseras y
        // escritura de profundidad. Sin escribir profundidad se veian las caras
        // interiores del bloque (el cubo parecia hueco).
        let hit_preview_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hit preview pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("hit preview pl"),
                bind_group_layouts: &[&hit_bgl, &hit_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &hit_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &hit_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                // Mismo sentido que la malla del terreno (y que las seis caras
                // del preview): las caras interiores del cubo se descartan.
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // El bloque del preview se tapa a si mismo: sin esto, las caras
                // del fondo se mezclaban sobre las de delante y parecia hueco.
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // Rotura: el jar pone glBlendFunc(GL_DST_COLOR, GL_SRC_COLOR), que en
        // wgpu es src_factor Dst y dst_factor Src: resultado 2*src*dst. Con las
        // grietas grises (tiles 240-249) el bloque queda igual y solo se marcan
        // los pixeles oscuros; con Src+Src todo el bloque se oscurecia.
        let crack_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("crack pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("crack pl"),
                bind_group_layouts: &[&hit_bgl, &hit_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &hit_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &hit_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Dst,
                            dst_factor: wgpu::BlendFactor::Src,
                            operation: wgpu::BlendOperation::Add,
                        },
                        // El alfa del destino se conserva.
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // ---- modelos de personaje (zombis) ----
        let model_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("model shader"),
            source: wgpu::ShaderSource::Wgsl(MODEL_SHADER.into()),
        });
        let model_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("model tex bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let model_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("model bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let model_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model uniform"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("model bg"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: model_uniform.as_entire_binding() }],
        });
        let model_fog_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("model fog bg"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: fog_uniform.as_entire_binding() }],
        });
        // 100 zombis x 6 cajas x 6 caras x 6 verticess = 21600 vertices de 6 floats
        let model_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model vbuf"),
            size: 4 * 1024 * 1024,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let model_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("model pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("model pl"),
                bind_group_layouts: &[&model_bgl, &model_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &model_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
                        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
                        wgpu::VertexAttribute { offset: 20, shader_location: 2, format: wgpu::VertexFormat::Float32 },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &model_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Destello de dano: mismo modelo y bind groups, pero el fragmento sale
        // con alfa 0.75 y blending aditivo, sin escribir profundidad. Es el
        // segundo pase de Mob.render cuando invulnerableTime > duracion - 10.
        let model_brillo_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("model brillo pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("model pl"),
                bind_group_layouts: &[&model_bgl, &model_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &model_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
                        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x2 },
                        wgpu::VertexAttribute { offset: 20, shader_location: 2, format: wgpu::VertexFormat::Float32 },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &model_shader,
                entry_point: Some("fs_brillo"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // ---- overlay de FPS (F3) ----
        let ui_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui shader"),
            source: wgpu::ShaderSource::Wgsl(UI_SHADER.into()),
        });
        let ui_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let ui_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: ui_uniform.as_entire_binding() }],
        });
        // Pipeline del HUD de Classic: glifos texturados de default.gif, con
        // mezcla alfa normal y sin tocar la profundidad (van siempre encima).
        let text_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("text shader"),
            source: wgpu::ShaderSource::Wgsl(TEXT_SHADER.into()),
        });
        let text_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("text bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: text_uniform.as_entire_binding() }],
        });
        let text_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text vbuf"),
            size: (20000 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text2_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text2 uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text2_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("text2 bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: text2_uniform.as_entire_binding() }],
        });
        let text2_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text2 vbuf"),
            size: (20000 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text3_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text3 uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text3_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("text3 bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: text3_uniform.as_entire_binding() }],
        });
        let text3_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text3 vbuf"),
            size: (20000 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text4_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text4 uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text4_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("text4 bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: text4_uniform.as_entire_binding() }],
        });
        let text4_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("text4 vbuf"),
            size: (20000 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let textm_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("textm uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let textm_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("textm bg"),
            layout: &ui_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: textm_uniform.as_entire_binding() }],
        });
        let textm_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("textm vbuf"),
            size: (20000 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let text_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("text pl"),
                bind_group_layouts: &[&ui_bgl, &hit_tex_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &text_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &text_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // La fuente sale del jar de la version que se esta jugando; si no hay
        // jar, la de reserva (que necesita sus propios anchos con hueco).
        let del_jar = cargar_gif_del_jar(&version_atlas, "/default.gif")
            .or_else(|| cargar_gif_del_jar(&version_atlas, "default.gif"))
            .or_else(|| cargar_gif_del_jar("c0.0.11a", "default.gif"));
        let (fuente, fuente_reserva) = match del_jar {
            Some(g) => (Some(g), false),
            None => {
                let (w, h, rgba) = generate_fuente();
                (Some(Gif { width: w, height: h, rgba }), true)
            }
        };
        let hud_fuente = fuente.as_ref().map(|g| {
            let anchos = if fuente_reserva {
                fuente_anchos_reserva(&g.rgba, g.width, g.height)
            } else {
                fuente_anchos(&g.rgba, g.width, g.height)
            };
            (anchos, g.width as f32, g.height as f32)
        });
        let text_font_bg = fuente.as_ref().map(|g| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("font"),
                size: wgpu::Extent3d {
                    width: g.width as u32,
                    height: g.height as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &g.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(g.width as u32 * 4),
                    rows_per_image: Some(g.height as u32),
                },
                wgpu::Extent3d {
                    width: g.width as u32,
                    height: g.height as u32,
                    depth_or_array_layers: 1,
                },
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("font bg"),
                layout: &hit_tex_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            })
        });
        // 0.24/0.25: barra rapida, corazones y cruz salen de los PNG del jar.
        // 0.19a-0.23a guardan el mismo gui.png en la raiz del jar.
        let hud_gui_img = cargar_png_del_jar(&version_atlas, "gui/gui.png")
            .or_else(|| cargar_png_del_jar(&version_atlas, "gui.png"))
            .or_else(|| Some(generate_gui_png()));
        let (hud_icons_img, hud_icons_reserva) =
            match cargar_png_del_jar(&version_atlas, "gui/icons.png") {
                Some(img) => (Some(img), false),
                None => (Some(generate_icons_png()), true),
            };
        let hud_gui_tam = hud_gui_img
            .as_ref()
            .map(|(w, h, _)| [*w as f32, *h as f32])
            .unwrap_or([256.0, 256.0]);
        let hud_icons_tam = hud_icons_img
            .as_ref()
            .map(|(w, h, _)| [*w as f32, *h as f32])
            .unwrap_or([256.0, 256.0]);
        let hud_gui_bg = hud_gui_img.as_ref().map(|(w, h, rgba)| {
            textura_hud(&device, &queue, &hit_tex_bgl, &sampler, *w, *h, rgba, "gui")
        });
        let hud_icons_bg = hud_icons_img.as_ref().map(|(w, h, rgba)| {
            textura_hud(&device, &queue, &hit_tex_bgl, &sampler, *w, *h, rgba, "icons")
        });
        let hud_tex_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hud texturas vbuf"),
            size: (4096 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ui pl"),
                bind_group_layouts: &[&ui_bgl],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &ui_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 28,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
                        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x4 },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &ui_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            // El texto va siempre por encima de la escena: nunca falla el test ni
            // escribe profundidad (el pase tiene adjunto de depth, asi que el
            // pipeline debe declarar el mismo formato).
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // Tarjeta de captura: color por vertice, sin bind groups.
        let ui_color_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui color shader"),
            source: wgpu::ShaderSource::Wgsl(UI_COLOR_SHADER.into()),
        });
        let toast_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("toast pipeline"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("toast pl"),
                bind_group_layouts: &[],
                push_constant_ranges: &[],
            })),
            vertex: wgpu::VertexState {
                module: &ui_color_shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 28,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { offset: 0, shader_location: 0, format: wgpu::VertexFormat::Float32x3 },
                        wgpu::VertexAttribute { offset: 12, shader_location: 1, format: wgpu::VertexFormat::Float32x4 },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &ui_color_shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        // Particulas: buffer de vertices reutilizable + indices precalculados
        let part_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let part_fondo_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part fondo vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut pidx: Vec<u32> = Vec::with_capacity(MAX_PART_QUADS as usize * 12);
        for q in 0..MAX_PART_QUADS {
            let b: u32 = q * 4;
            pidx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3, b, b + 2, b + 1, b, b + 3, b + 2]);
        }
        let part_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("part ibuf"),
            contents: unsafe {
                std::slice::from_raw_parts(
                    pidx.as_ptr() as *const u8,
                    pidx.len() * std::mem::size_of::<u32>(),
                )
            },
            usage: wgpu::BufferUsages::INDEX,
        });
        // 0.27: humo/gotas (mismo tamano que las particulas normales), lluvia
        // (242 quads como maximo) y el segundo pase aditivo de la TNT (36
        // vertices por cubo, sin indices).
        let part_alpha_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part alpha vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let part_alpha_fondo_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part alpha fondo vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let rain_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rain vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tnt_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tnt alpha vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Items: pase aditivo del jar (glBlendFunc(GL_SRC_ALPHA, GL_ONE)) sin
        // escribir profundidad, para que no tape nada detras del cubo.
        let part_brillo_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part brillo vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let part_brillo_fondo_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("part brillo fondo vbuf"),
            size: (MAX_PART_QUADS as usize * 4 * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let brillo_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("brillo pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                // El jar corre con glDepthFunc(GL_LEQUAL) (glDepthFunc(515) en
                // Pre startup), asi que el segundo pase del item pasa con la
                // misma profundidad que su cubo. Con Greater era invisible.
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let ui_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui vbuf"),
            size: (UI_MAX_VERTS * 28) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let toast_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("toast vbuf"),
            // La tarjeta no llega a 400 vertices; 4096 deja aire de sobra.
            size: 4096 * 28,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Renderer {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            pipeline_opaco,
            hud_cube_pipeline,
            liquid_pipeline,
            bind_group,
            borde_bg,
            borde_agua_bg,
            uniform_buf,
            depth_tex,
            depth_view,
            chunks: Vec::new(),
            chunks_recorte: Vec::new(),
            chunks_recorte_fog: Vec::new(),
            chunk_nx: 1,
            chunk_fondo: 64,
            cull: std::env::var_os("RD_SIN_CULL").is_none(),
            chunks_liquidos: Vec::new(),
            chunks_liquidos_fog: Vec::new(),
            borde: None,
            borde_agua: None,
            hit_pipeline,
            hit_preview_pipeline,
            hit_uniform,
            hit_bind_group,
            crack_pipeline,
            crack_uniform,
            crack_bg,
            crack_vbuf,
            destroy: None,
            ui_pipeline,
            tactil: None,
            hud_fuente,
            text_pipeline,
            text_uniform,
            text_bind_group,
            text2_uniform,
            text2_bind_group,
            text2_vbuf,
            text_verts2: 0,
            text3_uniform,
            text3_bind_group,
            text3_vbuf,
            text_verts3: 0,
            text4_uniform,
            text4_bind_group,
            text4_vbuf,
            text_verts4: 0,
            atlas,
            hud_menu_lineas: Vec::new(),
            textm_uniform,
            textm_bind_group,
            textm_vbuf,
            text_vertsm: 0,
            hotbar_pop: [0.0; 9],
            text_vbuf,
            text_font_bg,
            text_verts: 0,
            ui_uniform,
            ui_bind_group,
            ui_vbuf,
            part_vbuf,
            part_fondo_vbuf,
            part_ibuf,
            part_count: 0,
            part_fondo_count: 0,
            part_brillo_vbuf,
            part_brillo_fondo_vbuf,
            part_brillo_count: 0,
            part_brillo_fondo_count: 0,
            brillo_pipeline,
            part_alpha_vbuf,
            part_alpha_fondo_vbuf,
            part_alpha_count: 0,
            part_alpha_fondo_count: 0,
            part_alpha_bg,
            part_alpha_fog_bg,
            part_alpha_pipeline: alpha_tex_pipeline,
            rain_vbuf,
            rain_count: 0,
            rain_bg,
            rain_pipeline,
            tnt_vbuf,
            tnt_count: 0,
            tnt_pipeline,
            fog_densidad: 0.2,
            fog_color: [14.0 / 255.0, 11.0 / 255.0, 10.0 / 255.0, 1.0],
            fog_densidad_principal: 0.0,
            fog_color_principal: [14.0 / 255.0, 11.0 / 255.0, 10.0 / 255.0, 1.0],
            fog_exp_principal: 1.0,
            fog_linear_principal: 0.0,
            fog_start_principal: 0.0,
            fog_end_principal: 0.0,
            hit_alpha_escala: 1.0,
            hit_preview: None,
            mostrar_cruz: false,
            hud_lineas: Vec::new(),
            hud_nombres: Vec::new(),
            hud_derecha: Vec::new(),
            hud_abajo_derecha: Vec::new(),
            hud_corazones: -1,
            hud_aire: -1,
            coords: None,
            pedir_captura: false,
            captura_ruta: None,
            captura_hecha: false,
            captura_mundo: false,
            rayo: 0.0,
            toast_inicio: None,
            toast_vbuf,
            toast_verts: 0,
            toast_pipeline,
            hud_bloque: None,
            hud_rd160052: false,
            hud_rd161348: false,
            contorno_seleccion: false,
            hotbar: Vec::new(),
            hotbar_sel: 0,
            inventario: Vec::new(),
            inventario_sel: 0,
            inventario_visible: false,
            select_block: false,
            inventario_filas: INV_ROWS,
            inventario_gris: false,
            hud_uniform,
            hud_bg,
            hud_vbuf,
            hud_jar: false,
            hud_barra_jar: false,
            hud_botones: Vec::new(),
            hud_grande: Vec::new(),
            hud_velo_muerte: false,
            hud_velo_plano: false,
            ui_velo_ini: 0,
            ui_velo_n: 0,
            hud_menu_n: 0,
            hud_gui_bg,
            hud_gui_tam,
            hud_icons_bg,
            hud_icons_tam,
            hud_icons_reserva,
            hud_tex_vbuf,
            hud_gui_n: 0,
            hud_icons_n: 0,
            agua_fx: TexturaAguaFx::new(),
            lava_fx: TexturaLavaFx::new(),
            hud_salud_previa: 20,
            hud_invulnerable: 0,
            hud_tick: 0,
            cielo: [0.5, 0.8, 1.0],
            mano_bloque: None,
            mano_vbuf,
            chunks_fog: Vec::new(),
            fog_uniform,
            fog_bg,
            hit_tex_bg,
            hit_flat_bg,
            hit_face_vbuf,
            outline_uniform,
            outline_bg,
            outline_vbuf,
            model_pipeline,
            model_brillo_pipeline,
            model_uniform,
            model_bind_group,
            model_fog_bind_group,
            model_tex_bgl,
            model_bg: None,
            model_vbuf,
            cloud_pipeline,
            cloud_bg,
            cloud_vbuf,
            cloud_ibuf,
            nubes: false,
            far: 512.0,
            nubes_dim: [0.0; 3],
            nubes_inicio: std::time::Instant::now(),
            cielo_plano: false,
            cielo_plano_color: [0.5, 0.8, 1.0],
            cielo_tex,
            cielo_bg,
            cielo_vbuf,
        }
    }

    // Sube la textura que usan los modelos de personaje: char.png sola o la
    // tira de pieles que empaqueta legacy/juego.rs (char + mob/*.png).
    pub fn pon_piel(&mut self, w: u32, h: u32, rgba: &[u8]) {
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("piel"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        // El original usa GL_NEAREST (9728) para la piel
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("piel sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        self.model_bg = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("piel bg"),
            layout: &self.model_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        }));
    }

    // Sube una malla a la GPU como chunk
    fn chunk_desde(&self, verts: &[Vertex], indices: &[u32]) -> Chunk {
        let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("chunk vbuf"),
            contents: unsafe {
                std::slice::from_raw_parts(
                    verts.as_ptr() as *const u8,
                    verts.len() * std::mem::size_of::<Vertex>(),
                )
            },
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("chunk ibuf"),
            contents: unsafe {
                std::slice::from_raw_parts(
                    indices.as_ptr() as *const u8,
                    indices.len() * std::mem::size_of::<u32>(),
                )
            },
            usage: wgpu::BufferUsages::INDEX,
        });
        Chunk { vbuf, ibuf, icount: indices.len() as u32 }
    }

    fn chunk_opcional(&self, verts: &[Vertex], indices: &[u32]) -> Option<Chunk> {
        if indices.is_empty() {
            None
        } else {
            Some(self.chunk_desde(verts, indices))
        }
    }

    pub fn build_chunks(&mut self, level: &Level) {
        self.chunks.clear();
        self.chunks_fog.clear();
        let nx = crate::world::WIDTH / CHUNK;
        let ny = crate::world::HEIGHT / CHUNK;
        // Misma rejilla que subir_chunks: el descarte por frustum necesita saber
        // donde cae cada chunk tambien en el motor RubyDung.
        self.chunk_nx = nx.max(1);
        self.chunk_fondo = crate::world::DEPTH;
        for cy in 0..ny {
            for cx in 0..nx {
                for capa in [0u8, 1] {
                    let (verts, indices) = build_chunk_mesh(level, cx, cy, capa);
                    let c = self.chunk_opcional(&verts, &indices);
                    if capa == 0 {
                        self.chunks.push(c);
                    } else {
                        self.chunks_fog.push(c);
                    }
                }
            }
        }
    }

    pub fn rebuild_chunk(&mut self, level: &Level, cx: usize, cy: usize) {
        let nx = crate::world::WIDTH / CHUNK;
        let i = cy * nx + cx;
        for capa in [0u8, 1] {
            let (verts, indices) = build_chunk_mesh(level, cx, cy, capa);
            let c = self.chunk_opcional(&verts, &indices);
            if capa == 0 {
                if i < self.chunks.len() {
                    self.chunks[i] = c;
                }
            } else if i < self.chunks_fog.len() {
                self.chunks_fog[i] = c;
            }
        }
    }

    // Sube mallas ya construidas (sirve para versiones con otro Level). Las dos
    // listas van en el mismo orden de chunks; un chunk sin caras queda como None
    // para que el indice de `actualizar_chunk` siga cuadrando.
    pub fn subir_chunks(
        &mut self,
        capa0: Vec<(Vec<Vertex>, Vec<u32>)>,
        capa1: Vec<(Vec<Vertex>, Vec<u32>)>,
        recorte0: Vec<(Vec<Vertex>, Vec<u32>)>,
        recorte1: Vec<(Vec<Vertex>, Vec<u32>)>,
        nx: usize,
        fondo: usize,
    ) {
        // Para descartar chunks fuera de la vista hace falta saber donde cae
        // cada uno: la lista va por filas (k = cy * nx + cx).
        self.chunk_nx = nx.max(1);
        self.chunk_fondo = fondo;
        let a: Vec<Option<Chunk>> = capa0
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        let b: Vec<Option<Chunk>> = capa1
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        let r0: Vec<Option<Chunk>> = recorte0
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        let r1: Vec<Option<Chunk>> = recorte1
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        self.chunks = a;
        self.chunks_fog = b;
        self.chunks_recorte = r0;
        self.chunks_recorte_fog = r1;
    }

    // Sustituye las dos capas de un unico chunk sin re-subir el mundo entero.
    pub fn actualizar_chunk(
        &mut self,
        k: usize,
        capa0: (Vec<Vertex>, Vec<u32>),
        capa1: (Vec<Vertex>, Vec<u32>),
        recorte0: (Vec<Vertex>, Vec<u32>),
        recorte1: (Vec<Vertex>, Vec<u32>),
    ) {
        if k >= self.chunks.len() || k >= self.chunks_fog.len() {
            return;
        }
        self.chunks[k] = self.chunk_opcional(&capa0.0, &capa0.1);
        self.chunks_fog[k] = self.chunk_opcional(&capa1.0, &capa1.1);
        if k < self.chunks_recorte.len() {
            self.chunks_recorte[k] = self.chunk_opcional(&recorte0.0, &recorte0.1);
        }
        if k < self.chunks_recorte_fog.len() {
            self.chunks_recorte_fog[k] = self.chunk_opcional(&recorte1.0, &recorte1.1);
        }
    }

    // Sube las mallas de liquido; van en su propio pase con alpha blending.
    pub fn subir_liquidos(
        &mut self,
        capa0: Vec<(Vec<Vertex>, Vec<u32>)>,
        capa1: Vec<(Vec<Vertex>, Vec<u32>)>,
    ) {
        let a: Vec<Option<Chunk>> = capa0
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        let b: Vec<Option<Chunk>> = capa1
            .iter()
            .map(|(v, i)| self.chunk_opcional(v, i))
            .collect();
        self.chunks_liquidos = a;
        self.chunks_liquidos_fog = b;
    }

    /// Mallas estaticas del borde. Se pasan vacias para las versiones que no
    /// tienen el borde de 0.24/0.25.
    pub fn subir_borde(
        &mut self,
        roca: (Vec<Vertex>, Vec<u32>),
        agua: (Vec<Vertex>, Vec<u32>),
    ) {
        self.borde = self.chunk_opcional(&roca.0, &roca.1);
        self.borde_agua = self.chunk_opcional(&agua.0, &agua.1);
    }

    pub fn actualizar_liquidos(
        &mut self,
        k: usize,
        capa0: (Vec<Vertex>, Vec<u32>),
        capa1: (Vec<Vertex>, Vec<u32>),
    ) {
        if k >= self.chunks_liquidos.len() || k >= self.chunks_liquidos_fog.len() {
            return;
        }
        self.chunks_liquidos[k] = self.chunk_opcional(&capa0.0, &capa0.1);
        self.chunks_liquidos_fog[k] = self.chunk_opcional(&capa1.0, &capa1.1);
    }

    /// 0.0.19a: barra rapida. `ids` va en el orden de las teclas 1-9 y `sel`
    /// marca la casilla activa.
    pub fn set_hotbar(&mut self, ids: &[u8], sel: usize) {
        self.hotbar.clear();
        self.hotbar.extend_from_slice(&ids[..ids.len().min(9)]);
        self.hotbar_sel = sel.min(8);
    }

    /// 0.0.20a: inventario de bloques. La rejilla es de 9x4 y se navega con
    /// las flechas y Enter; B lo abre y lo cierra.
    pub fn set_inventario(&mut self, ids: &[u8], sel: usize, visible: bool) {
        let cols = if self.select_block { INV_COLS_LATE } else { INV_COLS_OLD };
        let tope = cols * self.inventario_filas;
        self.inventario.clear();
        self.inventario.extend_from_slice(&ids[..ids.len().min(tope)]);
        self.inventario_sel = sel.min(tope - 1);
        self.inventario_visible = visible;
    }

    /// Filas de la rejilla del inventario. Las dos familias usan cinco filas:
    /// 0.0.20a tiene 36 bloques en 8x5 y 0.28-0.30 tiene 44 en 9x5.
    pub fn set_inventario_filas(&mut self, filas: usize) {
        self.inventario_filas = filas.clamp(1, 6);
    }

    pub fn set_select_block(&mut self, on: bool) {
        self.select_block = on;
    }

    // Particulas: reescribe el buffer persistente. Los indices ya estan
    // precalculados (12 por quad, doble cara).
    pub fn set_particulas(&mut self, lit: &[Vertex], fondo: &[Vertex], brillo: &[Vertex], brillo_fondo: &[Vertex]) {
        self.part_count = subir_particulas(&self.queue, &self.part_vbuf, lit);
        self.part_fondo_count = subir_particulas(&self.queue, &self.part_fondo_vbuf, fondo);
        self.part_brillo_count = subir_particulas(&self.queue, &self.part_brillo_vbuf, brillo);
        self.part_brillo_fondo_count =
            subir_particulas(&self.queue, &self.part_brillo_fondo_vbuf, brillo_fondo);
    }

    /// 0.27: humo y gotas de particles.png, separados por luz como el resto.
    pub fn set_particulas_alpha(&mut self, lit: &[Vertex], fondo: &[Vertex]) {
        self.part_alpha_count = subir_particulas(&self.queue, &self.part_alpha_vbuf, lit);
        self.part_alpha_fondo_count =
            subir_particulas(&self.queue, &self.part_alpha_fondo_vbuf, fondo);
    }

    /// 0.27: quads de lluvia (4 vertices por quad, indices dobles del buffer
    /// de particulas).
    pub fn set_lluvia(&mut self, verts: &[Vertex]) {
        self.rain_count = subir_particulas(&self.queue, &self.rain_vbuf, verts);
    }

    /// 0.27: cubo blanco del segundo pase de la TNT, sin indices (36 vertices
    /// por cubo en orden de triangulos).
    pub fn set_tnt(&mut self, verts: &[Vertex]) {
        let n = verts.len().min(MAX_PART_QUADS as usize * 4);
        if n == 0 {
            self.tnt_count = 0;
            return;
        }
        self.queue.write_buffer(&self.tnt_vbuf, 0, unsafe {
            std::slice::from_raw_parts(
                verts.as_ptr() as *const u8,
                n * std::mem::size_of::<Vertex>(),
            )
        });
        self.tnt_count = n as u32;
    }

    /// Ancho de un texto en unidades de GUI, medido con la fuente del jar (o
    /// con el avance de 6 px de la de respaldo). Los codigos de color no cuentan.
    pub fn ancho_texto_gui(&self, texto: &str) -> f32 {
        match &self.hud_fuente {
            Some((anchos, _, _)) => ancho_texto(texto, anchos),
            None => texto.chars().count() as f32 * 6.0,
        }
    }

    /// Texto blanco y amarillo del HUD. Va aparte para poder dibujarlo antes
    /// del velo de pausa y despues en la pantalla de muerte.
    fn dibujar_texto_hud(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.text_verts > 0 {
            if let Some(bg) = &self.text_font_bg {
                pass.set_pipeline(&self.text_pipeline);
                pass.set_bind_group(0, &self.text_bind_group, &[]);
                pass.set_bind_group(1, bg, &[]);
                pass.set_vertex_buffer(0, self.text_vbuf.slice(..));
                pass.draw(0..self.text_verts as u32, 0..1);
            }
        }
        // El Score amarillo del jar, en su propia tanda.
        if self.text_verts2 > 0 {
            if let Some(bg) = &self.text_font_bg {
                pass.set_pipeline(&self.text_pipeline);
                pass.set_bind_group(0, &self.text2_bind_group, &[]);
                pass.set_bind_group(1, bg, &[]);
                pass.set_vertex_buffer(0, self.text2_vbuf.slice(..));
                pass.draw(0..self.text_verts2 as u32, 0..1);
            }
        }
        // Nombre amarillo puro (0xFFFF00) del jugador Notch.
        if self.text_verts4 > 0 {
            if let Some(bg) = &self.text_font_bg {
                pass.set_pipeline(&self.text_pipeline);
                pass.set_bind_group(0, &self.text4_bind_group, &[]);
                pass.set_bind_group(1, bg, &[]);
                pass.set_vertex_buffer(0, self.text4_vbuf.slice(..));
                pass.draw(0..self.text_verts4 as u32, 0..1);
            }
        }
    }

    /// Avanza un paso los TextureFX de agua y lava y sube sus tiles al atlas
    /// (equivalente a l.e(): FX.a() + glTexSubImage2D por frame).
    pub fn animar_liquidos(&mut self) {
        let agua = crate::legacy::tiles::textura(crate::legacy::tiles::AGUA, 1);
        self.agua_fx.paso();
        self.escribir_tile_fx(agua, &self.agua_fx.rgba);
        let lava = crate::legacy::tiles::textura(crate::legacy::tiles::LAVA, 1);
        self.lava_fx.paso();
        self.escribir_tile_fx(lava, &self.lava_fx.rgba);
    }

    fn escribir_tile_fx(&self, tile: u32, px: &[u8; 1024]) {
        let ox = (tile % 16) * 16;
        let oy = (tile / 16) * 16;
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: ox,
                    y: oy,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            px,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16 * 4),
                rows_per_image: Some(16),
            },
            wgpu::Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, eye: [f32; 3], yaw: f32, pitch: f32, roll: f32, hit: Option<((i32, i32, i32), (i32, i32, i32))>, fps: Option<u32>, modelos: &[[f32; 6]], modelos_fondo: &[[f32; 6]], modelos_brillo: &[[f32; 6]], modelos_brillo_fondo: &[[f32; 6]]) {
        // El original hace glTranslatef(0,0,-0.3) antes de rotar. Eso NO adelanta
        // la camara: la deja 0.3 bloques DETRAS del ojo (con yaw 0, en +z). Se
        // comprobo moviendo la camara del Java 0.6 y viendo que el zombi coincide
        // pixel a pixel con el port. Antes se sumaba 0.3 hacia delante y todo el
        // mundo salia 0.6 bloques desplazado respecto al original.
        let (sy_c, cy_c) = yaw.sin_cos();
        let (sp_c, cp_c) = pitch.sin_cos();
        let eye = [
            eye[0] - sy_c * cp_c * 0.3,
            eye[1] - sp_c * 0.3,
            eye[2] + cy_c * cp_c * 0.3,
        ];
        // El mundo mide 256x256x64: la diagonal maxima ronda 370 bloques. Un
        // far de 512 deja margen y gasta mucha mas precision de profundidad que
        // 1000, que es lo que hacia parpadear caras casi coplanares al moverse.
        let view_proj = mat_mul(&perspective(70.0f32.to_radians(), self.config.width as f32 / self.config.height as f32, 0.05, self.far), &look_at(eye, yaw, pitch, roll));
        // Descarte por frustum: el mundo tiene 256 chunks por capa y antes se
        // dibujaban todos, tambien los que quedan a la espalda. La caja de cada
        // chunk es su columna de 16x16 en (x, altura, fondo).
        let planos = frustum_planes(&view_proj);
        let nx = self.chunk_nx.max(1);
        let fondo = self.chunk_fondo as f32;
        let cull = self.cull;
        let visible = |k: usize| -> bool {
            if !cull {
                return true;
            }
            let x0 = ((k % nx) * 16) as f32;
            let y0 = ((k / nx) * 16) as f32;
            !caja_fuera(&planos, [x0, 0.0, y0], [x0 + 16.0, fondo, y0 + 16.0])
        };
        // Pasada de niebla de rd-132211: GL_EXP, densidad 0.2, color (14,11,10).
        let fu = Uniforms {
            view_proj,
            fog_color: self.fog_color,
            camera_pos: [eye[0], eye[1], eye[2], 1.0],
            fog_density: self.fog_densidad,
            fog_exp: 1.0,
            fog_linear: 0.0,
            fog_start: 0.0,
            fog_end: 0.0,
            _pad: [0.0; 2],
            time: self.nubes_inicio.elapsed().as_secs_f32(),
        };
        self.queue.write_buffer(&self.fog_uniform, 0, unsafe {
            std::slice::from_raw_parts(&fu as *const Uniforms as *const u8, std::mem::size_of::<Uniforms>())
        });
        let u = Uniforms {
            view_proj,
            fog_color: self.fog_color_principal,
            camera_pos: [eye[0], eye[1], eye[2], 1.0],
            fog_density: self.fog_densidad_principal,
            fog_exp: self.fog_exp_principal,
            fog_linear: self.fog_linear_principal,
            fog_start: self.fog_start_principal,
            fog_end: self.fog_end_principal,
            _pad: [0.0; 2],
            time: self.nubes_inicio.elapsed().as_secs_f32(),
        };
        self.queue.write_buffer(&self.uniform_buf, 0, unsafe {
            std::slice::from_raw_parts(&u as *const Uniforms as *const u8, std::mem::size_of::<Uniforms>())
        });
        // Cielo: el quad de a/g.java a depth+10, con el color fijo de la
        // familia. El sesgo de niebla lo deja del mismo color que el fondo en
        // el horizonte, como el original.
        if self.cielo_plano {
            let c = self.cielo_plano_color;
            let px = [
                (c[0] * 255.0).round() as u8,
                (c[1] * 255.0).round() as u8,
                (c[2] * 255.0).round() as u8,
                255u8,
            ];
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.cielo_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &px,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            );
            let (w, d, h) = (self.nubes_dim[0], self.nubes_dim[1], self.nubes_dim[2]);
            let (x0, x1) = (-2048.0f32, w + 2048.0);
            let (y0, y1) = (-2048.0f32, d + 2048.0);
            let z = h + 10.0;
            let quad = [
                Vertex { pos: [x0, z, y0], uv: [0.5, 0.5], shade: 1.0 },
                Vertex { pos: [x1, z, y0], uv: [0.5, 0.5], shade: 1.0 },
                Vertex { pos: [x1, z, y1], uv: [0.5, 0.5], shade: 1.0 },
                Vertex { pos: [x0, z, y1], uv: [0.5, 0.5], shade: 1.0 },
            ];
            self.queue.write_buffer(&self.cielo_vbuf, 0, unsafe {
                std::slice::from_raw_parts(
                    quad.as_ptr() as *const u8,
                    std::mem::size_of::<Vertex>() * 4,
                )
            });
        }
        // Nubes: plano unico como el de LevelRenderer.a(float). La textura se
        // repite cada 2048 bloques y el desplazamiento es lento.
        if self.nubes {
            let (w, d, h) = (self.nubes_dim[0], self.nubes_dim[1], self.nubes_dim[2]);
            let t = self.nubes_inicio.elapsed().as_secs_f32() * 20.0;
            let scroll = t * 0.03 / 2048.0;
            let (x0, x1) = (-2048.0f32, w + 2048.0);
            let (y0, y1) = (-2048.0f32, d + 2048.0);
            let z = h + 2.0;
            let uv = |x: f32, y: f32| [x / 2048.0 + scroll, y / 2048.0];
            let nubes = [
                Vertex { pos: [x0, z, y0], uv: uv(x0, y0), shade: 1.0 },
                Vertex { pos: [x1, z, y0], uv: uv(x1, y0), shade: 1.0 },
                Vertex { pos: [x1, z, y1], uv: uv(x1, y1), shade: 1.0 },
                Vertex { pos: [x0, z, y1], uv: uv(x0, y1), shade: 1.0 },
            ];
            self.queue.write_buffer(&self.cloud_vbuf, 0, unsafe {
                std::slice::from_raw_parts(
                    nubes.as_ptr() as *const u8,
                    std::mem::size_of::<Vertex>() * 4,
                )
            });
        }
        // Overlay 2D (FPS con F3 y cruz de mira): geometria ya en clip space
        let mut ui_count = 0u32;
        let mut ui_verts: Vec<f32> = Vec::new();
        if let Some(f) = fps {
            let mut text = format!("FPS {}", f);
            if let Some(c) = &self.coords {
                text.push('\n');
                text.push_str(c);
            }
            // El jar pinta el FPS en (2,12), debajo del titulo de la version;
            // el overlay de las Classic lo deja arriba del todo.
            let y0 = if self.hud_jar { 10.0 } else { 0.0 };
            ui_verts.extend(ui_text_quads(
                &text,
                self.config.width,
                self.config.height,
                y0,
            ));
        }
        // Sprites del jar (0.24/0.25): primero los de gui.png (barra rapida) y
        // luego los de icons.png (cruz y corazones), en ese orden de dibujo.
        let mut tex_gui: Vec<Vertex> = Vec::new();
        // Botones del menu: se dibujan despues del velo, que va despues del HUD.
        let mut tex_menu: Vec<Vertex> = Vec::new();
        let mut tex_icons: Vec<Vertex> = Vec::new();
        let hud_sw = self.config.width as f32 * 240.0 / self.config.height.max(1) as f32;
        let con_iconos = self.hud_jar && self.hud_icons_bg.is_some();
        if self.mostrar_cruz {
            if con_iconos {
                // icons.png (0,0): la cruz de 16x16 del original.
                hud_tex_quad(
                    &mut tex_icons,
                    hud_sw / 2.0 - 7.0,
                    120.0 - 7.0,
                    16.0,
                    16.0,
                    0.0,
                    0.0,
                    16.0,
                    16.0,
                    self.hud_icons_tam[0],
                    self.hud_icons_tam[1],
                    hud_sw,
                );
            } else if self.hud_rd160052 {
                // rd-160052: la GUI va en pixeles y su cruz mide 17 px.
                ui_verts.extend(cruz_quads_px(self.config.width, self.config.height, 17.0));
            } else if self.hud_rd161348 {
                // rd-161348 engrosa la cruz a 2 px.
                ui_verts.extend(cruz_quads_gruesa(self.config.width, self.config.height));
            } else {
                ui_verts.extend(cruz_quads(self.config.width, self.config.height));
            }
        }
        // Menu de pausa de 0.24/0.25: velo 0x60050500 y botones de gui.png
        // (0, 46 + 20*estado, 200, 20), partidos en dos mitades como en
        // c/n.java para no estirar el borde.
        self.ui_velo_ini = 0;
        self.ui_velo_n = 0;
        if !self.hud_botones.is_empty() || self.hud_velo_muerte {
            self.ui_velo_ini = (ui_verts.len() / 7) as u32;
            let (tw, th) = (self.hud_gui_tam[0], self.hud_gui_tam[1]);
            if self.hud_velo_muerte && self.hud_velo_plano {
                // 0.26 quito el gradiente; queda un velo de un solo color.
                ui_rect(
                    &mut ui_verts,
                    0.0,
                    0.0,
                    self.config.width as f32,
                    self.config.height as f32,
                    [0x50 as f32 / 255.0, 0x20 as f32 / 255.0, 0x20 as f32 / 255.0, 0x80 as f32 / 255.0],
                    self.config.width,
                    self.config.height,
                );
            } else if self.hud_velo_muerte {
                // c/p.java: a(0, 0, w, h, 0x60500000, 0xA0803030), un solo quad
                // con el color interpolado de arriba abajo (ARGB).
                ui_rect_grad(
                    &mut ui_verts,
                    0.0,
                    0.0,
                    self.config.width as f32,
                    self.config.height as f32,
                    [0x50 as f32 / 255.0, 0.0, 0.0, 0x60 as f32 / 255.0],
                    [
                        0x80 as f32 / 255.0,
                        0x30 as f32 / 255.0,
                        0x30 as f32 / 255.0,
                        0xA0 as f32 / 255.0,
                    ],
                    self.config.width,
                    self.config.height,
                );
            } else {
                // c/m.java, e/n.java, e/f.java y e/c.java: velo
                // 0x60050500 -> 0xA0303060, no un color plano.
                ui_rect_grad(
                    &mut ui_verts,
                    0.0,
                    0.0,
                    self.config.width as f32,
                    self.config.height as f32,
                    [5.0 / 255.0, 5.0 / 255.0, 0.0, 0x60 as f32 / 255.0],
                    [0x30 as f32 / 255.0, 0x30 as f32 / 255.0, 0x60 as f32 / 255.0, 0xA0 as f32 / 255.0],
                    self.config.width,
                    self.config.height,
                );
            }
            for (caja, estado) in &self.hud_botones {
                let (bx, by, bw, bh) = (caja[0], caja[1], caja[2], caja[3]);
                let v = 46.0 + 20.0 * *estado as f32;
                hud_tex_quad(
                    &mut tex_menu, bx, by, bw / 2.0, bh, 0.0, v, bw / 2.0, bh, tw, th, hud_sw,
                );
                hud_tex_quad(
                    &mut tex_menu,
                    bx + bw / 2.0,
                    by,
                    bw / 2.0,
                    bh,
                    200.0 - bw / 2.0,
                    v,
                    bw / 2.0,
                    bh,
                    tw,
                    th,
                    hud_sw,
                );
            }
            self.ui_velo_n = (ui_verts.len() / 7) as u32 - self.ui_velo_ini;
        }
        // HUD de Classic: con la fuente del jar, sombra incluida. Si el jar no
        // tiene default.gif se cae a la fuente 5x7 del contador.
        self.text_verts = 0;
        self.text_verts2 = 0;
        self.text_verts3 = 0;
        self.text_verts4 = 0;
        self.text_vertsm = 0;
        if !self.hud_lineas.is_empty()
            || !self.hud_nombres.is_empty()
            || !self.hud_derecha.is_empty()
            || !self.hud_abajo_derecha.is_empty()
            || !self.hud_menu_lineas.is_empty()
        {
            let mut con_fuente = false;
            if let (Some((anchos, fw, fh)), true) = (&self.hud_fuente, self.text_font_bg.is_some()) {
                let (w, h) = (self.config.width, self.config.height);
                let mut tv: Vec<Vertex> = Vec::new();
                let mut tv2: Vec<Vertex> = Vec::new();
                let mut tv3: Vec<Vertex> = Vec::new();
                let mut tv4: Vec<Vertex> = Vec::new();
                // Nombres de jugadores apuntados: primero la sombra (this.name,
                // 0x505050, desplazada 1 pixel de fuente) y luego el texto
                // (displayName, blanco o 0xFFFF00 si es Notch). Van antes que
                // las lineas del HUD para que estas queden encima.
                for nombre in &self.hud_nombres {
                    let ancho_n = ancho_texto(&nombre.texto, anchos) * nombre.esc;
                    let x = nombre.x - ancho_n * 0.5;
                    let sombra_shade = 80.0 / 255.0;
                    fuente_quads_shade(
                        &nombre.sombra,
                        x,
                        nombre.y,
                        w,
                        h,
                        *fw,
                        *fh,
                        nombre.esc,
                        anchos,
                        sombra_shade,
                        nombre.esc,
                        nombre.esc,
                        &mut tv,
                    );
                    let dst = if nombre.amarillo { &mut tv4 } else { &mut tv };
                    fuente_quads_shade(
                        &nombre.texto,
                        x,
                        nombre.y,
                        w,
                        h,
                        *fw,
                        *fh,
                        nombre.esc,
                        anchos,
                        1.0,
                        0.0,
                        0.0,
                        dst,
                    );
                }
                for sombra in [true, false] {
                    for (texto, x, y) in &self.hud_lineas {
                        repartir_texto(
                            texto, *x, *y, w, h, *fw, *fh, 1.0, anchos, sombra,
                            &mut tv, &mut tv2, &mut tv3,
                        );
                    }
                    let sw = w as f32 * 240.0 / h.max(1) as f32;
                    for texto in &self.hud_derecha {
                        // Alineado a la derecha del jar, con sus codigos de color.
                        let total = ancho_texto(texto, anchos);
                        let x = (sw - total - 2.0).max(2.0);
                        repartir_texto(
                            texto, x, 2.0, w, h, *fw, *fh, 1.0, anchos, sombra,
                            &mut tv, &mut tv2, &mut tv3,
                        );
                    }
                    let k = escala_interfaz();
                    for texto in &self.hud_abajo_derecha {
                        // Como el original: el contador empieza a la derecha del
                        // centro de la pantalla, no pegado al borde derecho.
                        // Con la escala de interfaz sube junto a corazones y barra.
                        let x = (sw / 2.0 + 8.0 * k).max(2.0);
                        repartir_texto(
                            texto, x, 240.0 - 33.0 * k, w, h, *fw, *fh, 1.0, anchos, sombra,
                            &mut tv, &mut tv2, &mut tv3,
                        );
                    }
                    for (texto, centro, y) in &self.hud_grande {
                        // c/p.java: glScalef(2,2,2) y el titulo en (w/2, 30).
                        let total = ancho_texto(texto, anchos) * 2.0;
                        let x = (*centro - total / 2.0).max(2.0);
                        repartir_texto(
                            texto, x, *y, w, h, *fw, *fh, 2.0, anchos, sombra,
                            &mut tv, &mut tv2, &mut tv3,
                        );
                    }
                }
                if tv.len() <= 20000 {
                    self.queue.write_buffer(&self.text_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(
                            tv.as_ptr() as *const u8,
                            tv.len() * std::mem::size_of::<Vertex>(),
                        )
                    });
                    let blanco = [1.0f32, 1.0, 1.0, 1.0];
                    self.queue.write_buffer(&self.text_uniform, 0, unsafe {
                        std::slice::from_raw_parts(blanco.as_ptr() as *const u8, 16)
                    });
                    self.text_verts = tv.len();
                    con_fuente = true;
                }
                // El Score de 0.25 va con "&e" en el jar, o sea amarillo 0xFFFF55.
                if !tv2.is_empty() && tv2.len() <= 20000 {
                    self.queue.write_buffer(&self.text2_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(
                            tv2.as_ptr() as *const u8,
                            tv2.len() * std::mem::size_of::<Vertex>(),
                        )
                    });
                    let amarillo = [1.0f32, 1.0, 0.333_333_34, 1.0];
                    self.queue.write_buffer(&self.text2_uniform, 0, unsafe {
                        std::slice::from_raw_parts(amarillo.as_ptr() as *const u8, 16)
                    });
                    self.text_verts2 = tv2.len();
                }
                // Rotulos del menu de pausa: van en su propia tanda para
                // dibujarlos despues del velo y de los botones, como c/n.java.
                if !self.hud_menu_lineas.is_empty() {
                    let mut tvm: Vec<Vertex> = Vec::new();
                    let mut tvm2: Vec<Vertex> = Vec::new();
                    let mut tvm3: Vec<Vertex> = Vec::new();
                    for sombra in [true, false] {
                        for (texto, x, y) in &self.hud_menu_lineas {
                            repartir_texto(
                                texto, *x, *y, w, h, *fw, *fh, 1.0, anchos, sombra,
                                &mut tvm, &mut tvm2, &mut tvm3,
                            );
                        }
                    }
                    if tvm.len() <= 20000 {
                        self.queue.write_buffer(&self.textm_vbuf, 0, unsafe {
                            std::slice::from_raw_parts(
                                tvm.as_ptr() as *const u8,
                                tvm.len() * std::mem::size_of::<Vertex>(),
                            )
                        });
                        let blanco = [1.0f32, 1.0, 1.0, 1.0];
                        self.queue.write_buffer(&self.textm_uniform, 0, unsafe {
                            std::slice::from_raw_parts(blanco.as_ptr() as *const u8, 16)
                        });
                        self.text_vertsm = tvm.len();
                    }
                    // Los "&7" del menu (Save/Load apagados) comparten la
                    // tanda gris del HUD; en pausa no hay otra linea gris.
                    tv3.extend_from_slice(&tvm3);
                }
                // Amarillo puro del nombre de Notch (0xFFFF00).
                if !tv4.is_empty() && tv4.len() <= 20000 {
                    self.queue.write_buffer(&self.text4_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(
                            tv4.as_ptr() as *const u8,
                            tv4.len() * std::mem::size_of::<Vertex>(),
                        )
                    });
                    let amarillo = [1.0f32, 1.0, 0.0, 1.0];
                    self.queue.write_buffer(&self.text4_uniform, 0, unsafe {
                        std::slice::from_raw_parts(amarillo.as_ptr() as *const u8, 16)
                    });
                    self.text_verts4 = tv4.len();
                }
                // Gris del boton desactivado (0x9F9F9F, el 0xFF9F9F9F de c/n.java).
                if !tv3.is_empty() && tv3.len() <= 20000 {
                    self.queue.write_buffer(&self.text3_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(
                            tv3.as_ptr() as *const u8,
                            tv3.len() * std::mem::size_of::<Vertex>(),
                        )
                    });
                    let gris = [0.623_529_4f32, 0.623_529_4, 0.623_529_4, 1.0];
                    self.queue.write_buffer(&self.text3_uniform, 0, unsafe {
                        std::slice::from_raw_parts(gris.as_ptr() as *const u8, 16)
                    });
                    self.text_verts3 = tv3.len();
                }
            }
            if !con_fuente {
                for (texto, x, y) in &self.hud_lineas {
                    ui_verts.extend(ui_text_gui(texto, self.config.width, self.config.height, *x, *y));
                }
                for (texto, x, y) in &self.hud_menu_lineas {
                    ui_verts.extend(ui_text_gui(texto, self.config.width, self.config.height, *x, *y));
                }
                let sw = self.config.width as f32 * 240.0 / self.config.height.max(1) as f32;
                let k = escala_interfaz();
                for texto in &self.hud_abajo_derecha {
                    ui_verts.extend(ui_text_gui(
                        texto,
                        self.config.width,
                        self.config.height,
                        (sw / 2.0 + 8.0 * k).max(2.0),
                        240.0 - 33.0 * k,
                    ));
                }
            }
        }
        // Barra rapida de 0.0.19a: fondo y casillas. Los iconos son cubos 3D y
        // van en el pase del HUD, encima de este fondo.
        if !self.hotbar.is_empty() {
            let esc = self.config.height as f32 / 240.0;
            let k = escala_interfaz();
            // Barra centrada abajo, escalada alrededor de ese ancla.
            let x0 = hud_sw / 2.0 - 91.0 * k;
            let y0 = 240.0 - 22.0 * k;
            if self.hud_barra_jar && self.hud_gui_bg.is_some() {
                // Hud.a del 0.25: gui.png (0,0) 182x22 para la barra y
                // gui.png (0,22) 24x22 para la casilla elegida, un pixel por
                // encima de la barra.
                let (tw, th) = (self.hud_gui_tam[0], self.hud_gui_tam[1]);
                hud_tex_quad(
                    &mut tex_gui, x0, y0, 182.0 * k, 22.0 * k, 0.0, 0.0, 182.0, 22.0, tw, th, hud_sw,
                );
                hud_tex_quad(
                    &mut tex_gui,
                    x0 + (-1.0 + self.hotbar_sel as f32 * 20.0) * k,
                    y0 - k,
                    24.0 * k,
                    22.0 * k,
                    0.0,
                    22.0,
                    24.0,
                    22.0,
                    tw,
                    th,
                    hud_sw,
                );
            } else {
                // 0.19a-0.23a sin gui.png a mano: el panel plano que ya habia.
                let fondo = [0.13, 0.125, 0.02, 0.73];
                ui_rect(
                    &mut ui_verts,
                    x0 * esc,
                    y0 * esc,
                    182.0 * k * esc,
                    22.0 * k * esc,
                    fondo,
                    self.config.width,
                    self.config.height,
                );
                for i in 0..9usize {
                    let sx = x0 + (1.0 + i as f32 * 20.0) * k;
                    let borde = if i == self.hotbar_sel {
                        [0.95, 0.95, 0.95, 0.95]
                    } else {
                        [0.36, 0.36, 0.36, 0.95]
                    };
                    ui_rect(
                        &mut ui_verts,
                        sx * esc,
                        (y0 + k) * esc,
                        18.0 * k * esc,
                        18.0 * k * esc,
                        borde,
                        self.config.width,
                        self.config.height,
                    );
                    ui_rect(
                        &mut ui_verts,
                        (sx + k) * esc,
                        (y0 + 2.0 * k) * esc,
                        16.0 * k * esc,
                        16.0 * k * esc,
                        fondo,
                        self.config.width,
                        self.config.height,
                    );
                }
            }
        }
        // Inventario de 0.0.20a: velo oscuro y rejilla de 9x4. Los iconos son
        // cubos del pase del HUD, como los de la barra rapida.
        if self.inventario_visible && self.select_block {
            // e/d.java: panel de 240x150 desde y=30 y un unico resaltado; no
            // hay casillas ni velo negro a pantalla completa. El panel y el
            // resaltado son los gradientes ARGB del jar.
            let esc = self.config.height as f32 / 240.0;
            let sw_gui = self.config.width as f32 / esc;
            let x0 = (sw_gui - 240.0) / 2.0;
            ui_rect_grad(
                &mut ui_verts,
                x0 * esc,
                30.0 * esc,
                240.0 * esc,
                150.0 * esc,
                [5.0 / 255.0, 5.0 / 255.0, 0.0, 0x90 as f32 / 255.0],
                [0x30 as f32 / 255.0, 0x30 as f32 / 255.0, 0x60 as f32 / 255.0, 0xC0 as f32 / 255.0],
                self.config.width,
                self.config.height,
            );
            let col = (self.inventario_sel % INV_COLS_LATE) as f32;
            let row = (self.inventario_sel / INV_COLS_LATE) as f32;
            let cx = sw_gui / 2.0 - 108.0 + col * INV_PASO + 10.0;
            let cy = INV_Y_LATE + row * INV_PASO + 5.0;
            ui_rect_grad(
                &mut ui_verts,
                // e/d.java: n3-3, n4-8, n3+23, n4+18 (26x26), blanco
                // translucido 0x90FFFFFF -> 0xC0FFFFFF.
                (cx - 13.0) * esc,
                (cy - 13.0) * esc,
                26.0 * esc,
                26.0 * esc,
                [1.0, 1.0, 1.0, 0x90 as f32 / 255.0],
                [1.0, 1.0, 1.0, 0xC0 as f32 / 255.0],
                self.config.width,
                self.config.height,
            );
        } else if self.inventario_visible {
            let esc = self.config.height as f32 / 240.0;
            let sw_gui = self.config.width as f32 / esc;
            let x0 = (sw_gui - INV_ANCHO_OLD) / 2.0;
            // 0.0.20a: solo el velo a pantalla completa. 0.0.21a-0.0.23a:
            // panel de 240x150 desde y=30 y resaltado blanco del bloque.
            ui_rect_grad(
                &mut ui_verts,
                0.0,
                0.0,
                self.config.width as f32,
                self.config.height as f32,
                [5.0 / 255.0, 5.0 / 255.0, 0.0, 0x60 as f32 / 255.0],
                [0x30 as f32 / 255.0, 0x30 as f32 / 255.0, 0x60 as f32 / 255.0, 0xA0 as f32 / 255.0],
                self.config.width,
                self.config.height,
            );
            if self.inventario_gris {
                ui_rect_grad(
                    &mut ui_verts,
                    (x0 - 24.0) * esc,
                    30.0 * esc,
                    240.0 * esc,
                    150.0 * esc,
                    [5.0 / 255.0, 5.0 / 255.0, 0.0, 0x90 as f32 / 255.0],
                    [0x30 as f32 / 255.0, 0x30 as f32 / 255.0, 0x60 as f32 / 255.0, 0xC0 as f32 / 255.0],
                    self.config.width,
                    self.config.height,
                );
                let col = (self.inventario_sel % INV_COLS_OLD) as f32;
                let row = (self.inventario_sel / INV_COLS_OLD) as f32;
                let cx = x0 + col * INV_PASO + 10.0;
                let cy = INV_Y_OLD + row * INV_PASO + 5.0;
                ui_rect_grad(
                    &mut ui_verts,
                    (cx - 13.0) * esc,
                    (cy - 13.0) * esc,
                    26.0 * esc,
                    26.0 * esc,
                    [1.0, 1.0, 1.0, 0x90 as f32 / 255.0],
                    [1.0, 1.0, 1.0, 0xC0 as f32 / 255.0],
                    self.config.width,
                    self.config.height,
                );
            }
        }
        // Corazones de 0.24/0.25: se dibujan encima del fondo de la barra.
        if self.hud_corazones >= 0 {
            if con_iconos {
                hud_corazones_tex(
                    &mut tex_icons,
                    self.hud_corazones,
                    self.hud_salud_previa,
                    self.hud_invulnerable,
                    self.hud_tick,
                    self.config.width,
                    self.config.height,
                    self.hud_icons_tam[0],
                    self.hud_icons_tam[1],
                    self.hud_icons_reserva,
                );
                if self.hud_aire >= 0 {
                    hud_aire_tex(
                        &mut tex_icons,
                        self.hud_aire,
                        self.config.width,
                        self.config.height,
                        self.hud_icons_tam[0],
                        self.hud_icons_tam[1],
                    );
                }
            } else {
                ui_verts.extend(hud_corazones_vertices(
                    self.hud_corazones,
                    self.config.width,
                    self.config.height,
                ));
            }
        }
        // Sube los dos grupos seguidos: primero gui.png y despues icons.png.
        self.hud_gui_n = 0;
        self.hud_icons_n = 0;
        self.hud_menu_n = 0;
        if !tex_gui.is_empty() || !tex_icons.is_empty() || !tex_menu.is_empty() {
            let mut todos = tex_gui;
            self.hud_gui_n = todos.len() as u32;
            self.hud_icons_n = tex_icons.len() as u32;
            self.hud_menu_n = tex_menu.len() as u32;
            todos.extend_from_slice(&tex_icons);
            todos.extend_from_slice(&tex_menu);
            if todos.len() <= 4096 {
                self.queue.write_buffer(&self.hud_tex_vbuf, 0, unsafe {
                    std::slice::from_raw_parts(
                        todos.as_ptr() as *const u8,
                        todos.len() * std::mem::size_of::<Vertex>(),
                    )
                });
                let blanco = [1.0f32, 1.0, 1.0, 1.0];
                self.queue.write_buffer(&self.text_uniform, 0, unsafe {
                    std::slice::from_raw_parts(blanco.as_ptr() as *const u8, 16)
                });
            } else {
                self.hud_gui_n = 0;
                self.hud_icons_n = 0;
                self.hud_menu_n = 0;
            }
        }
        // Los botones tactiles van al final del overlay: encima del HUD y debajo
        // de nada mas (el velo de pausa solo existe en las versiones del jar).
        // Se anaden ANTES del `if` porque en Android puede no haber cruz ni HUD:
        // con la lista vacia el bloque entero se saltaba y no se dibujaba nada.
        if self.rayo > 0.0 {
            rayo_verts(&mut ui_verts, self.rayo, self.config.width, self.config.height);
        }
        if let Some(t) = &self.tactil {
            tactil_quads(&mut ui_verts, t, self.config.width, self.config.height);
        }
        if !ui_verts.is_empty() {
            let n = (ui_verts.len() / 7) as u32;
            if (n as usize) <= UI_MAX_VERTS {
                self.queue.write_buffer(&self.ui_vbuf, 0, unsafe {
                    std::slice::from_raw_parts(ui_verts.as_ptr() as *const u8, ui_verts.len() * 4)
                });
                let color = [1.0f32, 1.0, 1.0, 1.0];
                self.queue.write_buffer(&self.ui_uniform, 0, unsafe {
                    std::slice::from_raw_parts(color.as_ptr() as *const u8, 16)
                });
                ui_count = n - self.ui_velo_n;
            }
        }
        // Aviso de captura: la geometria se escribe aqui y se dibuja en el pase
        // del HUD, encima del cubo y del texto.
        self.toast_verts = 0;
        if let Some(inicio) = self.toast_inicio {
            let edad = inicio.elapsed().as_secs_f32();
            if edad >= TOAST_DURACION {
                self.toast_inicio = None;
            } else {
                // Classic dibuja el cubo del bloque en la esquina: ahi la
                // tarjeta baja para no taparlo. En el resto va pegada arriba.
                let y_base = if self.hud_bloque.is_some() { 88.0 } else { 14.0 };
                let verts = toast_quads(edad, self.config.width, self.config.height, y_base);
                if !verts.is_empty() && verts.len() / 7 <= 4096 {
                    self.queue.write_buffer(&self.toast_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(verts.as_ptr() as *const u8, verts.len() * 4)
                    });
                    self.toast_verts = verts.len() / 7;
                }
            }
        }
        // 0.24/0.25: bloque sostenido en primera persona. Va antes de los
        // corazones y de la barra rapida para que el HUD quede por encima.
        let mut mano_verts = Vec::new();
        if let Some(id) = self.mano_bloque {
            let sw = self.config.width as f32 * 240.0 / self.config.height.max(1) as f32;
            mano_verts = hud_cubo_vertices_en(
                id,
                self.config.width,
                self.config.height,
                sw - 72.0,
                195.0,
                3.5,
                None,
            );
        }
        let mano_count = if !mano_verts.is_empty() && mano_verts.len() <= HUD_VERTS * 2 {
            self.queue.write_buffer(&self.mano_vbuf, 0, unsafe {
                std::slice::from_raw_parts(
                    mano_verts.as_ptr() as *const u8,
                    mano_verts.len() * std::mem::size_of::<Vertex>(),
                )
            });
            mano_verts.len() as u32
        } else {
            0
        };
        // HUD: cubo del bloque elegido (el drawGui del original) y, desde
        // 0.0.19a, los nueve iconos de la barra rapida.
        let mut hud_verts = Vec::new();
        if let Some(id) = self.hud_bloque {
            let (w, h) = (self.config.width, self.config.height);
            hud_verts.extend(if self.hud_rd160052 {
                hud_cubo_160052(id, w, h)
            } else {
                let mut v = hud_cubo_vertices(id, w, h);
                if self.hud_rd161348 {
                    voltear_hud_x(&mut v);
                }
                v
            });
        }
        if !self.hotbar.is_empty() {
            hud_verts.extend(hud_hotbar_vertices(
                &self.hotbar,
                &self.hotbar_pop,
                self.config.width,
                self.config.height,
                self.hud_barra_jar,
            ));
        }
        if self.inventario_visible && !self.inventario.is_empty() {
            hud_verts.extend(hud_inventario_vertices(
                &self.inventario,
                self.config.width,
                self.config.height,
                self.inventario_filas,
                self.select_block,
                self.inventario_sel,
            ));
        }
        let hud_count = if !hud_verts.is_empty() && hud_verts.len() <= HUD_VERTS * 64 {
            self.queue.write_buffer(&self.hud_vbuf, 0, unsafe {
                std::slice::from_raw_parts(
                    hud_verts.as_ptr() as *const u8,
                    hud_verts.len() * std::mem::size_of::<Vertex>(),
                )
            });
            hud_verts.len() as u32
        } else {
            0
        };
        // Modelos: los claros van antes de la capa 1 y los oscuros dentro de
        // ella, como el bucle de zombis del original. Los dos comparten buffer
        // de vertices; el uniform de los oscuros es el mismo de la niebla.
        let max_verts = 4 * 1024 * 1024 / 24;
        let lit_n = modelos.len().min(max_verts);
        let fondo_n = modelos_fondo.len().min(max_verts - lit_n);
        // Destellos de dano: los claros se dibujan tras la lista clara y los
        // oscuros tras la oscura, para que cada uno lleve su niebla.
        let brillo_n = modelos_brillo.len().min(max_verts - lit_n - fondo_n);
        let brillo_fondo_n = modelos_brillo_fondo
            .len()
            .min(max_verts - lit_n - fondo_n - brillo_n);
        let off_fondo = lit_n * 24;
        let off_brillo = (lit_n + fondo_n) * 24;
        let off_brillo_fondo = (lit_n + fondo_n + brillo_n) * 24;
        if self.model_bg.is_some() && lit_n + fondo_n + brillo_n + brillo_fondo_n > 0 {
            if lit_n > 0 {
                self.queue.write_buffer(&self.model_vbuf, 0, unsafe {
                    std::slice::from_raw_parts(modelos.as_ptr() as *const u8, lit_n * 6 * 4)
                });
            }
            if fondo_n > 0 {
                self.queue.write_buffer(&self.model_vbuf, off_fondo as u64, unsafe {
                    std::slice::from_raw_parts(modelos_fondo.as_ptr() as *const u8, fondo_n * 6 * 4)
                });
            }
            if brillo_n > 0 {
                self.queue.write_buffer(&self.model_vbuf, off_brillo as u64, unsafe {
                    std::slice::from_raw_parts(modelos_brillo.as_ptr() as *const u8, brillo_n * 6 * 4)
                });
            }
            if brillo_fondo_n > 0 {
                self.queue.write_buffer(&self.model_vbuf, off_brillo_fondo as u64, unsafe {
                    std::slice::from_raw_parts(modelos_brillo_fondo.as_ptr() as *const u8, brillo_fondo_n * 6 * 4)
                });
            }
            let mu = Uniforms {
                view_proj,
                fog_color: [self.cielo[0], self.cielo[1], self.cielo[2], 1.0],
                camera_pos: [eye[0], eye[1], eye[2], 1.0],
                fog_density: 0.0,
                fog_exp: 0.0,
                fog_linear: 0.0,
                fog_start: 0.0,
                fog_end: 0.0,
                _pad: [0.0; 2],
                time: 0.0,
            };
            self.queue.write_buffer(&self.model_uniform, 0, unsafe {
                std::slice::from_raw_parts(&mu as *const Uniforms as *const u8, std::mem::size_of::<Uniforms>())
            });
        }
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(_) => return,
        };
        // Si el frame real cambió de tamaño (HiDPI/resize), recrear el depth buffer.
        // En Android, winit da el tamaño de la ventana sin girar (1080x2400 en un
        // telefono en horizontal) y el swapchain si esta girado: manda el
        // swapchain, que es donde se dibuja y donde llegan los toques. Sin esto
        // la GUI se calculaba para un lienzo vertical y salia cortada.
        let sz = frame.texture.size();
        if sz.width > 0
            && sz.height > 0
            && (sz.width != self.config.width || sz.height != self.config.height)
        {
            self.config.width = sz.width;
            self.config.height = sz.height;
            self.surface.configure(&self.device, &self.config);
        }
        if sz.width != self.depth_tex.size().width || sz.height != self.depth_tex.size().height {
            self.depth_tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: sz,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.depth_view = self.depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
        }
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enc") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: self.cielo[0] as f64,
                            g: self.cielo[1] as f64,
                            b: self.cielo[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline_opaco);
            pass.set_bind_group(0, &self.bind_group, &[]);
            for (k, c) in self.chunks.iter().enumerate() {
                let Some(c) = c else { continue };
                if c.icount == 0 || !visible(k) { continue; }
                pass.set_vertex_buffer(0, c.vbuf.slice(..));
                pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.icount, 0, 0..1);
            }
            if let Some(c) = &self.borde {
                pass.set_bind_group(0, &self.borde_bg, &[]);
                pass.set_vertex_buffer(0, c.vbuf.slice(..));
                pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..c.icount, 0, 0..1);
            }
            // Hojas, arbusto y plantas: alpha-test en su propia pasada.
            if !self.chunks_recorte.is_empty() {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                for (k, c) in self.chunks_recorte.iter().enumerate() {
                    let Some(c) = c else { continue };
                    if c.icount == 0 || !visible(k) { continue; }
                    pass.set_vertex_buffer(0, c.vbuf.slice(..));
                    pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.icount, 0, 0..1);
                }
            }
            if self.cielo_plano {
                pass.set_pipeline(&self.cloud_pipeline);
                pass.set_bind_group(0, &self.cielo_bg, &[]);
                pass.set_vertex_buffer(0, self.cielo_vbuf.slice(..));
                pass.set_index_buffer(self.cloud_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..6, 0, 0..1);
            }
            if self.nubes {
                if let Some(bg) = &self.cloud_bg {
                    pass.set_pipeline(&self.cloud_pipeline);
                    pass.set_bind_group(0, bg, &[]);
                    pass.set_vertex_buffer(0, self.cloud_vbuf.slice(..));
                    pass.set_index_buffer(self.cloud_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..6, 0, 0..1);
                }
            }
            // Zombis a plena luz, como el primer bucle de Zombie.render.
            if lit_n > 0 {
                if let Some(bg) = &self.model_bg {
                    pass.set_pipeline(&self.model_pipeline);
                    pass.set_bind_group(0, &self.model_bind_group, &[]);
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_vertex_buffer(0, self.model_vbuf.slice(..));
                    pass.draw(0..lit_n as u32, 0..1);
                }
            }
            // Destello de dano de los claros: segundo pase aditivo encima.
            // Sus vertices van en el buffer despues de los oscuros
            // (off_brillo = lit_n + fondo_n), no justo detras de lit_n.
            if brillo_n > 0 {
                if let Some(bg) = &self.model_bg {
                    pass.set_pipeline(&self.model_brillo_pipeline);
                    pass.set_bind_group(0, &self.model_bind_group, &[]);
                    pass.set_bind_group(1, bg, &[]);
                    pass.set_vertex_buffer(0, self.model_vbuf.slice(..));
                    let ini = (lit_n + fondo_n) as u32;
                    pass.draw(ini..ini + brillo_n as u32, 0..1);
                }
            }
            // Particulas a plena luz (antes del cambio de niebla).
            if self.part_count > 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.part_vbuf.slice(..));
                pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.part_count, 0, 0..1);
            }
            // Humo y gotas con particles.png (alfa de textura).
            if self.part_alpha_count > 0 {
                if let Some(bg) = &self.part_alpha_bg {
                    pass.set_pipeline(&self.part_alpha_pipeline);
                    pass.set_bind_group(0, bg, &[]);
                    pass.set_vertex_buffer(0, self.part_alpha_vbuf.slice(..));
                    pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.part_alpha_count, 0, 0..1);
                }
            }
            // Segundo pase aditivo de PrimedTnt.render.
            if self.tnt_count > 0 {
                pass.set_pipeline(&self.tnt_pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.tnt_vbuf.slice(..));
                pass.draw(0..self.tnt_count, 0..1);
            }
            // Brillo aditivo de los items, encima de su cubo.
            if self.part_brillo_count > 0 {
                pass.set_pipeline(&self.brillo_pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, self.part_brillo_vbuf.slice(..));
                pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.part_brillo_count, 0, 0..1);
            }
            // Capa 1: las caras con bloque encima, con la niebla del original.
            if !self.chunks_fog.is_empty()
                || !self.chunks_recorte_fog.is_empty()
                || self.part_fondo_count > 0
                || self.part_brillo_fondo_count > 0
                || fondo_n > 0
                || brillo_fondo_n > 0
            {
                // Los zombis claros dejan el pipeline de modelos activo. Sin
                // volver al del terreno, esta capa se dibujaba con el pipeline
                // de modelos y el bind group de niebla no le encajaba (wgpu
                // abortaba el juego).
                pass.set_pipeline(&self.pipeline_opaco);
                pass.set_bind_group(0, &self.fog_bg, &[]);
                for (k, c) in self.chunks_fog.iter().enumerate() {
                    let Some(c) = c else { continue };
                    if c.icount == 0 || !visible(k) { continue; }
                    pass.set_vertex_buffer(0, c.vbuf.slice(..));
                    pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.icount, 0, 0..1);
                }
                if !self.chunks_recorte_fog.is_empty() {
                    pass.set_pipeline(&self.pipeline);
                    for (k, c) in self.chunks_recorte_fog.iter().enumerate() {
                        let Some(c) = c else { continue };
                        if c.icount == 0 || !visible(k) { continue; }
                        pass.set_vertex_buffer(0, c.vbuf.slice(..));
                        pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..c.icount, 0, 0..1);
                    }
                }
                if fondo_n > 0 {
                    if let Some(bg) = &self.model_bg {
                        pass.set_pipeline(&self.model_pipeline);
                        pass.set_bind_group(0, &self.model_fog_bind_group, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.model_vbuf.slice(..));
                        pass.draw(lit_n as u32..(lit_n + fondo_n) as u32, 0..1);
                    }
                }
                // Destello de dano de los oscuros, con su niebla. Va despues
                // de lit_n + fondo_n + brillo_n, que es donde se subio.
                if brillo_fondo_n > 0 {
                    if let Some(bg) = &self.model_bg {
                        pass.set_pipeline(&self.model_brillo_pipeline);
                        pass.set_bind_group(0, &self.model_fog_bind_group, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.model_vbuf.slice(..));
                        let ini = (lit_n + fondo_n + brillo_n) as u32;
                        pass.draw(ini..ini + brillo_fondo_n as u32, 0..1);
                    }
                }
                if fondo_n > 0 || brillo_fondo_n > 0 {
                    // Las particulas de fondo que vienen detras vuelven al
                    // pipeline del terreno, que quiere su bind group en 0:
                    // dejar el del modelo abortaba wgpu en el siguiente draw.
                    pass.set_bind_group(0, &self.fog_bg, &[]);
                }
                if self.part_fondo_count > 0 {
                    pass.set_pipeline(&self.pipeline);
                    pass.set_vertex_buffer(0, self.part_fondo_vbuf.slice(..));
                    pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.part_fondo_count, 0, 0..1);
                }
                if self.part_alpha_fondo_count > 0 {
                    if let Some(bg) = &self.part_alpha_fog_bg {
                        pass.set_pipeline(&self.part_alpha_pipeline);
                        pass.set_bind_group(0, bg, &[]);
                        pass.set_vertex_buffer(0, self.part_alpha_fondo_vbuf.slice(..));
                        pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..self.part_alpha_fondo_count, 0, 0..1);
                    }
                }
                if self.part_brillo_fondo_count > 0 {
                    pass.set_pipeline(&self.brillo_pipeline);
                    pass.set_vertex_buffer(0, self.part_brillo_fondo_vbuf.slice(..));
                    pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.part_brillo_fondo_count, 0, 0..1);
                }
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
            // Agua y lava al final del terreno: el pipeline mezcla el alfa del
            // atlas con el terreno opaco que ya esta en el color buffer.
            if !self.chunks_liquidos.is_empty() || !self.chunks_liquidos_fog.is_empty() {
                pass.set_pipeline(&self.liquid_pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                for (k, c) in self.chunks_liquidos.iter().enumerate() {
                    let Some(c) = c else { continue };
                    if c.icount == 0 || !visible(k) { continue; }
                    pass.set_vertex_buffer(0, c.vbuf.slice(..));
                    pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.icount, 0, 0..1);
                }
                if let Some(c) = &self.borde_agua {
                    pass.set_bind_group(0, &self.borde_agua_bg, &[]);
                    pass.set_vertex_buffer(0, c.vbuf.slice(..));
                    pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.icount, 0, 0..1);
                }
                pass.set_bind_group(0, &self.fog_bg, &[]);
                for (k, c) in self.chunks_liquidos_fog.iter().enumerate() {
                    let Some(c) = c else { continue };
                    if c.icount == 0 || !visible(k) { continue; }
                    pass.set_vertex_buffer(0, c.vbuf.slice(..));
                    pass.set_index_buffer(c.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..c.icount, 0, 0..1);
                }
                pass.set_bind_group(0, &self.bind_group, &[]);
            }
            // 0.27: lluvia de rain.png, 11x11 columnas alrededor del jugador.
            if self.rain_count > 0 {
                if let Some(bg) = &self.rain_bg {
                    pass.set_pipeline(&self.rain_pipeline);
                    pass.set_bind_group(0, bg, &[]);
                    pass.set_vertex_buffer(0, self.rain_vbuf.slice(..));
                    pass.set_index_buffer(self.part_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.rain_count, 0, 0..1);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                }
            }
            // Resaltado del bloque apuntado: en modo romper, una capa blanca en
            // la cara que se mira; en modo construir, el preview del bloque entero.
            if let Some(((hx, hy, hz), n)) = hit {
                #[repr(C)]
                struct HitU {
                    view_proj: [[f32; 4]; 4],
                    model: [[f32; 4]; 4],
                    color: [f32; 4],
                }
                // Modo romper: rd-132211 usa 0.4 + 0.2*sin(ms/100) (alfa 0.2..0.6);
                // la familia nueva envuelve la misma expresion en *0.5 (0.1..0.3).
                // Modo construir: brillo 0.6..1.0 (sin/100) y alfa 0.3..0.7
                // (sin/200), sin la escala del velo.
                let ms = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as f64)
                    .unwrap_or_default();
                let preview = self.hit_preview;
                let color = match preview {
                    Some(_) => {
                        let br = ((ms / 100.0).sin() * 0.2 + 0.8) as f32;
                        let alpha = ((ms / 200.0).sin() * 0.2 + 0.5) as f32;
                        [br, br, br, alpha]
                    }
                    None => {
                        let alpha = (((ms / 100.0).sin() * 0.2 + 0.4) as f32)
                            * self.hit_alpha_escala;
                        [1.0, 1.0, 1.0, alpha]
                    }
                };
                // Los vertices van ya en coordenadas de mundo: modelo identidad.
                let ident = [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ];
                let hu = HitU { view_proj, model: ident, color };
                self.queue.write_buffer(&self.hit_uniform, 0, unsafe {
                    std::slice::from_raw_parts(&hu as *const HitU as *const u8, std::mem::size_of::<HitU>())
                });
                let verts = match preview {
                    Some(id) => hit_vertices((hx, hy, hz), Some(id)),
                    None => hit_face_vertices((hx, hy, hz), n).to_vec(),
                };
                self.queue.write_buffer(&self.hit_face_vbuf, 0, unsafe {
                    std::slice::from_raw_parts(verts.as_ptr() as *const u8, std::mem::size_of_val(&verts[..]))
                });
                if preview.is_some() {
                    pass.set_pipeline(&self.hit_preview_pipeline);
                    pass.set_bind_group(1, &self.hit_tex_bg, &[]);
                } else {
                    pass.set_pipeline(&self.hit_pipeline);
                    pass.set_bind_group(1, &self.hit_flat_bg, &[]);
                }
                pass.set_bind_group(0, &self.hit_bind_group, &[]);
                pass.set_vertex_buffer(0, self.hit_face_vbuf.slice(..));
                pass.draw(0..verts.len() as u32, 0..1);
                // 0.0.13a: contorno negro fino del bloque apuntado.
                if self.contorno_seleccion {
                    let cont = outline_vertices((hx, hy, hz));
                    let ou = HitU { view_proj, model: ident, color: [0.0, 0.0, 0.0, 1.0] };
                    self.queue.write_buffer(&self.outline_uniform, 0, unsafe {
                        std::slice::from_raw_parts(&ou as *const HitU as *const u8, std::mem::size_of::<HitU>())
                    });
                    self.queue.write_buffer(&self.outline_vbuf, 0, unsafe {
                        std::slice::from_raw_parts(
                            cont.as_ptr() as *const u8,
                            std::mem::size_of_val(&cont[..]),
                        )
                    });
                    pass.set_pipeline(&self.hit_pipeline);
                    pass.set_bind_group(1, &self.hit_flat_bg, &[]);
                    pass.set_bind_group(0, &self.outline_bg, &[]);
                    pass.set_vertex_buffer(0, self.outline_vbuf.slice(..));
                    pass.draw(0..cont.len() as u32, 0..1);
                    pass.set_bind_group(0, &self.hit_bind_group, &[]);
                }
            }
            // Overlay de rotura del jar: cubo entero con la textura de grieta
            // mientras se pica (h = (f + parcial - 1) / dureza).
            if let Some((dpos, dtex)) = self.destroy {
                #[repr(C)]
                struct CrackU {
                    view_proj: [[f32; 4]; 4],
                    model: [[f32; 4]; 4],
                    color: [f32; 4],
                }
                let cu = CrackU {
                    view_proj,
                    model: [
                        [1.0, 0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                        [0.0, 0.0, 0.0, 1.0],
                    ],
                    color: [1.0, 1.0, 1.0, 1.0],
                };
                self.queue.write_buffer(&self.crack_uniform, 0, unsafe {
                    std::slice::from_raw_parts(&cu as *const CrackU as *const u8, std::mem::size_of::<CrackU>())
                });
                let cv = crack_cube_vertices(dpos, dtex);
                self.queue.write_buffer(&self.crack_vbuf, 0, unsafe {
                    std::slice::from_raw_parts(cv.as_ptr() as *const u8, std::mem::size_of_val(&cv[..]))
                });
                pass.set_pipeline(&self.crack_pipeline);
                pass.set_bind_group(0, &self.crack_bg, &[]);
                pass.set_bind_group(1, &self.hit_tex_bg, &[]);
                pass.set_vertex_buffer(0, self.crack_vbuf.slice(..));
                pass.draw(0..36, 0..1);
            }
            // Bloque sostenido: mismo pipeline y atlas que la GUI, con la
            // matriz identidad del HUD. Va antes de corazones/hotbar.
            if mano_count > 0 {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &self.hud_bg, &[]);
                pass.set_vertex_buffer(0, self.mano_vbuf.slice(..));
                pass.draw(0..mano_count, 0..1);
            }
            if ui_count > 0 {
                pass.set_pipeline(&self.ui_pipeline);
                pass.set_bind_group(0, &self.ui_bind_group, &[]);
                pass.set_vertex_buffer(0, self.ui_vbuf.slice(..));
                pass.draw(0..ui_count, 0..1);
            }
            // El HUD va en el MISMO pase que el mundo. Antes tenia un pase
            // aparte que limpiaba la profundidad; en el telefono se grababa
            // pero habia cuadros en que no llegaba a la pantalla y se perdian
            // la cruz, la barra, los corazones y el texto. Los pipelines del
            // HUD comparan con `Always`, asi que no necesitan z limpia.
            if hud_count > 0
                || self.text_verts > 0
                || self.text_verts2 > 0
                || self.text_verts3 > 0
                || self.text_verts4 > 0
                || self.text_vertsm > 0
                || self.hud_gui_n > 0
                || self.hud_icons_n > 0
                || self.hud_menu_n > 0
                || self.ui_velo_n > 0
                || self.toast_verts > 0
            {
                let ident = [
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ];
                let hu = Uniforms {
                    view_proj: ident,
                    fog_color: [0.5, 0.8, 1.0, 1.0],
                    camera_pos: [0.0; 4],
                    fog_density: 0.0,
                    fog_exp: 0.0,
                    fog_linear: 0.0,
                    fog_start: 0.0,
                    fog_end: 0.0,
                    _pad: [0.0; 2],
                    time: 0.0,
                };
                self.queue.write_buffer(&self.hud_uniform, 0, unsafe {
                    std::slice::from_raw_parts(
                        &hu as *const Uniforms as *const u8,
                        std::mem::size_of::<Uniforms>(),
                    )
                });
                // Sprites del jar: gui.png y luego icons.png, ambos con el
                // pipeline de texto y el uniform blanco (asi el color del PNG
                // sale intacto).
                if self.hud_gui_n > 0 || self.hud_icons_n > 0 {
                    pass.set_pipeline(&self.text_pipeline);
                    pass.set_bind_group(0, &self.text_bind_group, &[]);
                    pass.set_vertex_buffer(0, self.hud_tex_vbuf.slice(..));
                    if self.hud_gui_n > 0 {
                        if let Some(bg) = &self.hud_gui_bg {
                            pass.set_bind_group(1, bg, &[]);
                            pass.draw(0..self.hud_gui_n, 0..1);
                        }
                    }
                    if self.hud_icons_n > 0 {
                        if let Some(bg) = &self.hud_icons_bg {
                            pass.set_bind_group(1, bg, &[]);
                            pass.draw(
                                self.hud_gui_n..self.hud_gui_n + self.hud_icons_n,
                                0..1,
                            );
                        }
                    }
                }
                // Los cubos de la barra son HUD: van debajo del velo, como el
                // drawGui del jar (velo y menu se pintan despues).
                if hud_count > 0 {
                    pass.set_pipeline(&self.hud_cube_pipeline);
                    pass.set_bind_group(0, &self.hud_bg, &[]);
                    pass.set_vertex_buffer(0, self.hud_vbuf.slice(..));
                    pass.draw(0..hud_count, 0..1);
                }
                // En pausa todo el HUD queda debajo del velo y se ve atenuado.
                // En la pantalla de muerte el jar pinta "Game over!" y el Score
                // encima del velo, asi que alli el texto va despues.
                let texto_antes_del_velo = !self.hud_velo_muerte;
                if texto_antes_del_velo {
                    self.dibujar_texto_hud(&mut pass);
                }
                if self.ui_velo_n > 0 {
                    pass.set_pipeline(&self.ui_pipeline);
                    pass.set_bind_group(0, &self.ui_bind_group, &[]);
                    pass.set_vertex_buffer(0, self.ui_vbuf.slice(..));
                    pass.draw(self.ui_velo_ini..self.ui_velo_ini + self.ui_velo_n, 0..1);
                }
                if self.hud_menu_n > 0 {
                    if let Some(bg) = &self.hud_gui_bg {
                        pass.set_pipeline(&self.text_pipeline);
                        pass.set_bind_group(0, &self.text_bind_group, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.hud_tex_vbuf.slice(..));
                        let ini = self.hud_gui_n + self.hud_icons_n;
                        pass.draw(ini..ini + self.hud_menu_n, 0..1);
                    }
                }
                if !texto_antes_del_velo {
                    self.dibujar_texto_hud(&mut pass);
                }
                // Rotulos del menu de pausa (titulo y botones): encima del velo
                // y de los botones, como e/n.java. `text3` lleva los &7.
                if self.text_vertsm > 0 {
                    if let Some(bg) = &self.text_font_bg {
                        pass.set_pipeline(&self.text_pipeline);
                        pass.set_bind_group(0, &self.textm_bind_group, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.textm_vbuf.slice(..));
                        pass.draw(0..self.text_vertsm as u32, 0..1);
                    }
                }
                if self.text_verts3 > 0 {
                    if let Some(bg) = &self.text_font_bg {
                        pass.set_pipeline(&self.text_pipeline);
                        pass.set_bind_group(0, &self.text3_bind_group, &[]);
                        pass.set_bind_group(1, bg, &[]);
                        pass.set_vertex_buffer(0, self.text3_vbuf.slice(..));
                        pass.draw(0..self.text_verts3 as u32, 0..1);
                    }
                }
                if self.toast_verts > 0 {
                    pass.set_pipeline(&self.toast_pipeline);
                    pass.set_vertex_buffer(0, self.toast_vbuf.slice(..));
                    pass.draw(0..self.toast_verts as u32, 0..1);
                }
            }
        }
        // F2: copiar el frame a un buffer antes de presentarlo. La lectura se
        // hace en el mismo thread porque el juego no vuelve a dibujar hasta
        // guardar el PNG; es un fotograma puntual, no una grabacion.
        let mut captura: Option<(wgpu::Buffer, u32, u32, u32)> = None;
        let secreta = self.captura_mundo;
        if self.pedir_captura || self.captura_mundo {
            self.pedir_captura = false;
            self.captura_mundo = false;
            let w = sz.width;
            let h = sz.height;
            let padded = (w * 4 + 255) & !255;
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("screenshot"),
                size: padded as u64 * h as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &frame.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            captura = Some((buffer, w, h, padded));
        }
        self.queue.submit(Some(encoder.finish()));
        if let Some((buffer, w, h, padded)) = captura {
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            let _ = self.device.poll(wgpu::PollType::Wait);
            let _ = rx.recv();
            let guardada = {
                let data = slice.get_mapped_range();
                guardar_captura(
                    w,
                    h,
                    padded,
                    &data,
                    self.config.format,
                    self.captura_ruta.as_deref(),
                    secreta,
                )
            };
            buffer.unmap();
            if guardada {
                // Las capturas del arnes (RD_CAPTURA) y la captura secreta del
                // mundo no llevan el aviso: el PNG tiene que salir limpio.
                if self.captura_ruta.is_none() && !secreta {
                    self.toast_inicio = Some(std::time::Instant::now());
                }
                if self.captura_ruta.is_some() {
                    self.captura_hecha = true;
                }
            }
        }
        frame.present();
    }
}

/// Strip the row padding the GPU needs, turn BGRA into RGBA when needed and
/// write a PNG under `screenshots/` in the world folder.
fn guardar_captura(
    w: u32,
    h: u32,
    padded: u32,
    data: &[u8],
    format: wgpu::TextureFormat,
    ruta: Option<&str>,
    secreta: bool,
) -> bool {
    let bgra = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for row in data.chunks(padded as usize) {
        for px in row[..(w * 4) as usize].chunks_exact(4) {
            if bgra {
                rgba.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            } else {
                rgba.extend_from_slice(px);
            }
        }
    }
    let path = if secreta {
        // Captura secreta del mundo: siempre `screenshot.png` en la carpeta del
        // mundo, que es el directorio actual del juego.
        let Ok(dir) = std::env::current_dir() else { return false };
        let p = dir.join("screenshot.png");
        if p.exists() {
            return false;
        }
        p
    } else {
        match ruta {
        // Ruta exacta pedida (RD_CAPTURA): se crean sus carpetas.
        Some(r) => {
            let p = std::path::PathBuf::from(r);
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            p
        }
        None => {
            let Ok(dir) = std::env::current_dir().map(|d| d.join("screenshots")) else { return false };
            if std::fs::create_dir_all(&dir).is_err() {
                return false;
            }
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            dir.join(format!("shot-{ms}.png"))
        }
        }
    };
    let f = if secreta {
        // create_new falla si la captura ya existe: nunca se pisa.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(_) => return false,
        }
    } else {
        match std::fs::File::create(&path) {
            Ok(f) => f,
            Err(_) => return false,
        }
    };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    match enc.write_header() {
        Ok(mut writer) => writer.write_image_data(&rgba).is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod toast_tests {
    use super::*;

    #[test]
    fn la_tarjeta_de_captura_entra_y_se_va() {
        let dentro = toast_quads(0.6, 1024, 768, 14.0);
        assert!(!dentro.is_empty());
        // Cada vertice son 7 floats (posicion y color).
        assert_eq!(dentro.len() % 7, 0);
        assert!(toast_quads(TOAST_DURACION + 0.1, 1024, 768, 14.0).is_empty());
        // En una ventana diminuta no cabe: no se dibuja.
        assert!(toast_quads(0.6, 320, 240, 14.0).is_empty());
    }

    #[test]
    fn la_tarjeta_entra_desde_la_derecha() {
        let al_empezar = toast_quads(0.02, 1024, 768, 14.0);
        let al_final = toast_quads(0.30, 1024, 768, 14.0);
        assert!(!al_empezar.is_empty() && !al_final.is_empty());
        // El primer vertice es la esquina superior izquierda del panel.
        assert!(al_empezar[0] > al_final[0]);
    }
}

/// Initial window size chosen by the launcher for the current instance. Each
/// side is independent; a missing or insane value keeps the size that build
/// used originally (640x480 for c0.0.9a, 1024x768 for the rest). The smoke/photo
/// harnesses keep their own fixed size.
pub fn tamano_inicial(defecto: (u32, u32)) -> (u32, u32) {
    let side = |key: &str| {
        std::env::var(key)
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|v| (320..=7680).contains(v))
    };
    (
        side("RD_WIDTH").unwrap_or(defecto.0),
        side("RD_HEIGHT").unwrap_or(defecto.1),
    )
}

// Proyeccion con profundidad INVERSA (reversed-Z): near -> 1, far -> 0.
// Con float32 la precision deja de desplomarse con la distancia, que es justo
// donde el resaltado (1 mm delante de la cara) se peleaba con el bloque.
// Requiere depth_compare Greater/GreaterEqual y limpiar la profundidad a 0.0.
pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
    let f = 1.0 / (fov_y / 2.0).tan();
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, near / (far - near), -1.0],
        [0.0, 0.0, near * far / (far - near), 0.0],
    ]
}

pub fn look_at(eye: [f32; 3], yaw: f32, pitch: f32, roll: f32) -> [[f32; 4]; 4] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let fwd = [sy * cp, sp, -cy * cp];
    // El eje derecha solo depende del yaw: [cos, 0, sin]. Calculado con el
    // producto vectorial se degenera al mirar justo arriba o abajo, y limitar
    // el pitch a 1.55 rad desalineaba la camara del pick, que si llega a 90.
    let mut right = [cy, 0.0, sy];
    let mut upv = cross(right, fwd);
    // Player.die del jar: glRotatef(40 - 8000/(deathTime+200), 0, 0, 1) sobre
    // el eje de la vista, o sea girar los ejes derecha/arriba de la camara.
    if roll != 0.0 {
        let (srr, crr) = roll.sin_cos();
        let r2 = [
            right[0] * crr + upv[0] * srr,
            right[1] * crr + upv[1] * srr,
            right[2] * crr + upv[2] * srr,
        ];
        let u2 = [
            upv[0] * crr - right[0] * srr,
            upv[1] * crr - right[1] * srr,
            upv[2] * crr - right[2] * srr,
        ];
        right = r2;
        upv = u2;
    }
    [
        [right[0], upv[0], -fwd[0], 0.0],
        [right[1], upv[1], -fwd[1], 0.0],
        [right[2], upv[2], -fwd[2], 0.0],
        [-dot(right, eye), -dot(upv, eye), dot(fwd, eye), 1.0],
    ]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// Planos del frustum sacados de la matriz mundo->clip (columnas primero, como
/// la usan perspective/look_at). Solo importa el signo: no se normalizan.
pub fn frustum_planes(m: &[[f32; 4]; 4]) -> [[f32; 4]; 6] {
    let fila = |i: usize| [m[0][i], m[1][i], m[2][i], m[3][i]];
    let (r0, r1, r2, r3) = (fila(0), fila(1), fila(2), fila(3));
    let suma = |a: [f32; 4], b: [f32; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
    let resta = |a: [f32; 4], b: [f32; 4]| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]];
    [
        suma(r3, r0),
        resta(r3, r0),
        suma(r3, r1),
        resta(r3, r1),
        suma(r3, r2),
        resta(r3, r2),
    ]
}

/// Cierto si la caja queda entera fuera de algun plano.
fn caja_fuera(planos: &[[f32; 4]; 6], min: [f32; 3], max: [f32; 3]) -> bool {
    for p in planos {
        // Vertice de la caja mas lejos del plano por el lado positivo.
        let x = if p[0] >= 0.0 { max[0] } else { min[0] };
        let y = if p[1] >= 0.0 { max[1] } else { min[1] };
        let z = if p[2] >= 0.0 { max[2] } else { min[2] };
        if p[0] * x + p[1] * y + p[2] * z + p[3] < 0.0 {
            return true;
        }
    }
    false
}

pub fn mat_mul(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut r = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for row in 0..4 {
            r[c][row] = a[0][row] * b[c][0] + a[1][row] * b[c][1] + a[2][row] * b[c][2] + a[3][row] * b[c][3];
        }
    }
    r
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub shade: f32,
}

impl Vertex {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32];

    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

// 4096 quads: alcanza para muchas explosiones simultaneas y deja sitio a los
// items y los cubos de TNT, que se anaden detras de las particulas en la misma
// lista (antes 512 recortaba los items y los cuerpos de TNT en cuanto una
// explosion metia 100 particulas de terreno).
const MAX_PART_QUADS: u32 = 4096;

pub const ATLAS_SIZE: usize = 256;
pub const TILE: usize = 16;
pub const TILES_PER_ROW: usize = ATLAS_SIZE / TILE;

fn hash2(x: usize, y: usize, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343)
        ^ (y as u32).wrapping_mul(0xd8163841)
        ^ seed.wrapping_mul(0xcb1ab1df);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h
}

// Carga el terrain.png ORIGINAL desde la propia instalacion local del juego
// (tu copia legitima de rd-132211). No se copia ningun asset al proyecto:
// solo si el archivo existe en tu PC se usa; si no, se usa el atlas procedural.
/// Raiz de la instalacion de Minecraft con los jars. En escritorio es
/// `%APPDATA%\.minecraft`; en Android el menu de arranque fija `RD_MC` a la
/// carpeta de la app donde el usuario copio `versions`.
pub fn carpeta_minecraft() -> Option<std::path::PathBuf> {
    if let Some(v) = std::env::var_os("RD_MC") {
        if !v.is_empty() {
            return Some(std::path::PathBuf::from(v));
        }
    }
    // Igual que el launcher: APPDATA en Windows, ~/.minecraft en Linux y
    // Application Support en macOS.
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(std::path::PathBuf::from(appdata).join(".minecraft"));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return Some(
            std::path::PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("minecraft"),
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(home) = std::env::var_os("HOME") {
        return Some(std::path::PathBuf::from(home).join(".minecraft"));
    }
    None
}

pub fn load_original_atlas() -> Option<Vec<u8>> {
    if !crate::importar::activo() {
        return None;
    }
    let jar = carpeta_minecraft()?
        .join("versions/rd-132211/rd-132211.jar");
    let data = std::fs::read(&jar).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
    let mut entry = archive.by_name("terrain.png").ok()?;
    let mut png_bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut png_bytes).ok()?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    // Tras EXPAND la salida es 8-bit RGB/RGBA/gray: reserva 4 bytes/pixel de sobra
    let mut raw = vec![0u8; w * h * 4];
    let out = reader.next_frame(&mut raw).ok()?;
    let (w, h) = (out.width as usize, out.height as usize);
    let bpp = out.buffer_size() / (w * h);
    let mut rgba = vec![0u8; w * h * 4];
    let ct = out.color_type;
    for i in 0..w * h {
        let (r, g, b, a) = match ct {
            png::ColorType::Grayscale => { let v = raw[i]; (v, v, v, 255) }
            png::ColorType::GrayscaleAlpha => { let v = raw[i * 2]; (v, v, v, raw[i * 2 + 1]) }
            png::ColorType::Rgb => { (raw[i * 3], raw[i * 3 + 1], raw[i * 3 + 2], 255) }
            png::ColorType::Rgba => { (raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]) }
            _ => (0, 0, 0, 255),
        };
        let _ = bpp;
        rgba[i * 4] = r;
        rgba[i * 4 + 1] = g;
        rgba[i * 4 + 2] = b;
        rgba[i * 4 + 3] = a;
    }
    if w == 256 && h == 256 { Some(rgba) } else { None }
}

// Atlas desde una ruta concreta (RD_ATLAS): vale un .jar del que se saca
// terrain.png, o un .png suelto. Asi el jugador puede decir de donde coger las
// texturas si las tiene en una instalacion que no es la de %APPDATA%.
pub fn cargar_atlas_de_ruta(ruta: &str) -> Option<(u32, u32, Vec<u8>)> {
    let datos = std::fs::read(ruta).ok()?;
    let png_bytes = if datos.starts_with(b"PK") {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(datos)).ok()?;
        let mut entry = archive.by_name("terrain.png").ok()?;
        let mut v = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut v).ok()?;
        v
    } else {
        datos
    };
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    let mut raw = vec![0u8; w * h * 4];
    let out = reader.next_frame(&mut raw).ok()?;
    let (w, h) = (out.width as usize, out.height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..w * h {
        let (r, g, b, a) = match out.color_type {
            png::ColorType::Grayscale => { let v = raw[i]; (v, v, v, 255) }
            png::ColorType::GrayscaleAlpha => { let v = raw[i * 2]; (v, v, v, raw[i * 2 + 1]) }
            png::ColorType::Rgb => (raw[i * 3], raw[i * 3 + 1], raw[i * 3 + 2], 255),
            png::ColorType::Rgba => (raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]),
            _ => (0, 0, 0, 255),
        };
        rgba[i * 4] = r;
        rgba[i * 4 + 1] = g;
        rgba[i * 4 + 2] = b;
        rgba[i * 4 + 3] = a;
    }
    Some((w as u32, h as u32, rgba))
}

// Saca un PNG de un jar de una version concreta (instalacion local del usuario)
// y lo devuelve como RGBA de 8 bits. Sirve para terrain.png y para char.png.
// ------------------------------------------------------- GIF (default.gif)
// El HUD de Classic usa la fuente default.gif del jar. Para no meter una
// dependencia solo por esto, aqui va un decodificador GIF minimo (paleta, LZW,
// transparencia y entrelazado) que basta para ese fichero.

pub struct Gif {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

fn gif_lzw(data: &[u8], min_code: u8) -> Vec<u8> {
    let clear = 1u16 << min_code;
    let eoi = clear + 1;
    let mut dict: Vec<Vec<u8>> = Vec::new();
    let reset = |dict: &mut Vec<Vec<u8>>| {
        dict.clear();
        for i in 0..clear {
            dict.push(vec![i as u8]);
        }
        dict.push(Vec::new());
        dict.push(Vec::new());
    };
    reset(&mut dict);
    let mut size = min_code + 1;
    let mut out = Vec::new();
    let mut bit = 0usize;
    let mut prev: Option<Vec<u8>> = None;
    while bit + size as usize <= data.len() * 8 {
        let mut code = 0u16;
        for i in 0..size as usize {
            let b = (data[(bit + i) / 8] >> ((bit + i) % 8)) & 1;
            code |= (b as u16) << i;
        }
        bit += size as usize;
        if code == clear {
            reset(&mut dict);
            size = min_code + 1;
            prev = None;
            continue;
        }
        if code == eoi {
            break;
        }
        let entry: Vec<u8> = if (code as usize) < dict.len() {
            dict[code as usize].clone()
        } else if let Some(p) = &prev {
            let mut e = p.clone();
            e.push(p[0]);
            e
        } else {
            break;
        };
        out.extend_from_slice(&entry);
        if let Some(p) = prev {
            let mut e = p.clone();
            e.push(entry[0]);
            dict.push(e);
            if dict.len() == (1usize << size) && size < 12 {
                size += 1;
            }
        }
        prev = Some(entry);
    }
    out
}

fn le16(d: &[u8], p: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*d.get(p)?, *d.get(p + 1)?]) as usize)
}

pub fn decode_gif(data: &[u8]) -> Option<Gif> {
    if data.len() < 13 || &data[0..3] != b"GIF" {
        return None;
    }
    let w = le16(data, 6)?;
    let h = le16(data, 8)?;
    let packed = data[10];
    let mut p = 13;
    let mut palette = vec![[0u8; 3]; 256];
    if packed & 0x80 != 0 {
        let n = 1usize << ((packed & 7) + 1);
        for slot in palette.iter_mut().take(n) {
            if p + 3 > data.len() {
                return None;
            }
            *slot = [data[p], data[p + 1], data[p + 2]];
            p += 3;
        }
    }
    let mut transparent: Option<u8> = None;
    loop {
        let b = *data.get(p)?;
        p += 1;
        match b {
            0x21 => {
                let label = *data.get(p)?;
                p += 1;
                if label == 0xF9 {
                    let size = *data.get(p)? as usize;
                    p += 1;
                    if size >= 4 {
                        let flags = data[p];
                        transparent = if flags & 1 != 0 { Some(data[p + 3]) } else { None };
                    }
                    p += size;
                }
                loop {
                    let s = *data.get(p)? as usize;
                    p += 1;
                    if s == 0 {
                        break;
                    }
                    p += s;
                }
            }
            0x2C => {
                let left = le16(data, p)?;
                let top = le16(data, p + 2)?;
                let iw = le16(data, p + 4)?;
                let ih = le16(data, p + 6)?;
                let flags = data[p + 8];
                p += 9;
                if flags & 0x80 != 0 {
                    let n = 1usize << ((flags & 7) + 1);
                    for slot in palette.iter_mut().take(n) {
                        if p + 3 > data.len() {
                            return None;
                        }
                        *slot = [data[p], data[p + 1], data[p + 2]];
                        p += 3;
                    }
                }
                let interlace = flags & 0x40 != 0;
                let min_code = *data.get(p)?;
                p += 1;
                let mut lzw = Vec::new();
                loop {
                    let s = *data.get(p)? as usize;
                    p += 1;
                    if s == 0 {
                        break;
                    }
                    lzw.extend_from_slice(data.get(p..p + s)?);
                    p += s;
                }
                let idx = gif_lzw(&lzw, min_code);
                let mut rgba = vec![0u8; w * h * 4];
                // Orden de filas del GIF entrelazado (passes 0..3).
                let mut filas: Vec<usize> = if interlace {
                    let mut f = Vec::with_capacity(ih);
                    for (inicio, paso) in [(0, 8), (4, 8), (2, 4), (1, 2)] {
                        let mut y = inicio;
                        while y < ih {
                            f.push(y);
                            y += paso;
                        }
                    }
                    f
                } else {
                    (0..ih).collect()
                };
                for y in 0..ih {
                    let fy = filas.get(y).copied().unwrap_or(y);
                    for x in 0..iw {
                        let ci = idx.get(y * iw + x).copied().unwrap_or(0) as usize;
                        let (cx, cy) = (left + x, top + fy);
                        if cx >= w || cy >= h {
                            continue;
                        }
                        let c = palette[ci.min(255)];
                        let o = (cy * w + cx) * 4;
                        rgba[o] = c[0];
                        rgba[o + 1] = c[1];
                        rgba[o + 2] = c[2];
                        rgba[o + 3] = if transparent == Some(ci as u8) { 0 } else { 255 };
                    }
                }
                return Some(Gif { width: w, height: h, rgba });
            }
            0x3B => return None,
            _ => return None,
        }
    }
}

/// Las dos Survival Test se publicaron con otro id en el launcher de Mojang;
/// las builds que solo tienen un reupload instalado usan la carpeta de ese
/// reupload. Son los mismos PNG del jar original, no una reconstruccion.
pub(crate) fn id_de_jar(version: &str) -> &str {
    match version {
        "0.24_SURVIVAL_TEST" => "c0.24_st_03",
        "0.25_SURVIVAL_TEST" => "c0.25_05_st",
        // El jar de 0.26 no se archivo; sus texturas son las del 0.27, que es la
        // version siguiente y la unica que conserva esos tiles.
        "0.26_SURVIVAL_TEST" => "c0.27_st",
        "0.27_SURVIVAL_TEST" => "c0.27_st",
        // Los dos jars de 0.0.12a viven en carpetas con otro nombre: el de
        // desarrollo y el reupload oficial _03.
        "c0.0.12a" => "c0.0.12a-dev",
        "c0.0.12a_03" => "c0.0.12a_03-200018",
        // Late Classic: el launcher de Mojang guarda la carpeta con la c.
        "0.28_01" => "c0.28_01",
        "0.29" => "c0.29",
        "0.29_01" => "c0.29_01",
        "0.29_02" => "c0.29_02",
        "0.30-c" => "c0.30-c-1900",
        "0.30-s" => "c0.30-s-1858",
        "0.30_01c" => "c0.30_01c",
        "c0.0.15a" | "c0.0.15a_01" | "c0.0.15a_02" => "c0.0.15a-05311904",
        "c0.0.16a" | "c0.0.16a_02" => "c0.0.16a_02-081047",
        "c0.0.17a" => "c0.0.17a-2014",
        "c0.0.18a" | "c0.0.18a_02" => "c0.0.18a_02",
        "c0.0.19a" => "c0.0.19a_04",
        "c0.0.19a_06" => "c0.0.19a_06-0137",
        "c0.0.20a" => "c0.0.20a_01",
        "c0.0.20a_02" => "c0.0.20a_02",
        "c0.0.21a" => "c0.0.21a_01",
        "c0.0.22a" => "c0.0.22a_05",
        "c0.0.23a" => "c0.0.23a_01",
        v => v,
    }
}

/// Saca un recurso del jar elegido con el selector (RD_ATLAS). Solo se usa para
/// la build que se esta jugando: los parches que piden el terrain.png de otra
/// version (c0.0.14a_08, c0.0.13a_03...) tienen que seguir saliendo de esa
/// version y no del jar elegido. En el jar las entradas van sin barra inicial,
/// pero se prueba tambien con ella.
fn recurso_del_jar_elegido(version: &str, nombre: &str) -> Option<Vec<u8>> {
    let actual = std::env::var("RD_ATLAS_VERSION").ok()?;
    let misma = actual == version
        || (actual == "c0.0.13a" && version == "c0.0.13a_03")
        || (actual == "c0.0.14a" && version == "c0.0.14a_08");
    if !misma {
        return None;
    }
    let ruta = std::env::var("RD_ATLAS").ok()?;
    let datos = std::fs::read(ruta).ok()?;
    if !datos.starts_with(b"PK") {
        return None;
    }
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(datos)).ok()?;
    let sin_barra = nombre.trim_start_matches('/');
    let con_barra = format!("/{sin_barra}");
    let idx = archive
        .index_for_name(sin_barra)
        .or_else(|| archive.index_for_name(&con_barra))?;
    let mut entry = archive.by_index(idx).ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut bytes).ok()?;
    Some(bytes)
}

pub fn cargar_gif_del_jar(version: &str, nombre: &str) -> Option<Gif> {
    if !crate::importar::activo() {
        return None;
    }
    // El jar elegido manda para todas sus texturas, no solo para terrain.png.
    if let Some(bytes) = recurso_del_jar_elegido(version, nombre) {
        if let Some(g) = decode_gif(&bytes) {
            return Some(g);
        }
    }
    if let Some(bytes) = crate::importar::recurso(version, nombre) {
        return decode_gif(&bytes);
    }
    let v = id_de_jar(version);
    let jar = carpeta_minecraft()?.join(format!("versions/{v}/{v}.jar"));
    let data = std::fs::read(&jar).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
    let mut entry = archive.by_name(nombre).ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut bytes).ok()?;
    decode_gif(&bytes)
}

pub fn cargar_png_del_jar(version: &str, nombre: &str) -> Option<(u32, u32, Vec<u8>)> {
    // Con el interruptor apagado no se lee ni el jar importado ni el de
    // %APPDATA%/.minecraft: todo cae a las texturas propias de Rustium.
    if !crate::importar::activo() {
        return None;
    }
    // El jar elegido (RD_ATLAS) manda: fuente, GUI, iconos, pieles y particulas
    // salen de el, no solo el atlas de terreno.
    if let Some(bytes) = recurso_del_jar_elegido(version, nombre) {
        if let Some(png) = decodificar_png(&bytes) {
            return Some(png);
        }
    }
    // Jar importado por el jugador.
    if let Some(bytes) = crate::importar::recurso(version, nombre) {
        return decodificar_png(&bytes);
    }
    let v = id_de_jar(version);
    let jar = carpeta_minecraft()?.join(format!("versions/{v}/{v}.jar"));
    let data = std::fs::read(&jar).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
    let mut entry = archive.by_name(nombre).ok()?;
    let mut png_bytes = Vec::new();
    std::io::Read::read_to_end(&mut entry, &mut png_bytes).ok()?;
    decodificar_png(&png_bytes)
}

/// Una piel elegida por el jugador, ya en RGBA. Mismo formato que las que salen
/// del jar, para que el juego no sepa de dónde vienen.
pub fn cargar_png_de_ruta(ruta: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let bytes = std::fs::read(ruta).ok()?;
    decodificar_png(&bytes)
}

/// PNG que ya vive dentro del binario (`include_bytes!`), sin pasar por disco.
/// Se usa para las pieles empaquetadas como recurso del juego.
pub fn cargar_png_de_bytes(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    decodificar_png(png_bytes)
}

/// Icono de ventana a partir de los bytes de un PNG.
pub fn icono_version_png(png_bytes: &[u8]) -> Option<winit::window::Icon> {
    let (w, h, rgba) = decodificar_png(png_bytes)?;
    winit::window::Icon::from_rgba(rgba, w, h).ok()
}

/// Icono de cada build, empaquetado en el propio juego (256 px). Es el que
/// lleva la ventana y la barra de tareas del juego al abrir una instancia,
/// segun la version de esa instancia. Si faltara alguna, cae al logo.
fn icono_png_version(version: &str) -> &'static [u8] {
    // Solo dos estilos: hierba antigua para las preclasicas (rd-* y mc-*) y
    // adoquin antiguo para Classic y posteriores.
    if version.starts_with("rd-") || version.starts_with("mc-") {
        include_bytes!("../assets/iconos_version/preclassic.png")
    } else {
        include_bytes!("../assets/iconos_version/classic.png")
    }
}

/// Icono de la ventana del juego para una build. Si `RUSTIUM_ICON_DIR` trae
/// `iconos_version/<build>.png`, se usa ese; si no, el PNG empaquetado de la
/// build; y si tampoco, el logo.
/// En Android `set_window_icon` no hace nada, pero la API compila igual.
pub fn icono_version(version: &str) -> Option<winit::window::Icon> {
    if let Some(d) = std::env::var_os("RUSTIUM_ICON_DIR") {
        let ruta = std::path::PathBuf::from(d).join(format!("{version}.png"));
        if let Ok(bytes) = std::fs::read(&ruta) {
            if let Some(icono) = icono_version_png(&bytes) {
                return Some(icono);
            }
        }
    }
    icono_version_png(icono_png_version(version))
}

fn decodificar_png(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    let mut raw = vec![0u8; w * h * 4];
    let out = reader.next_frame(&mut raw).ok()?;
    let (w, h) = (out.width as usize, out.height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    for i in 0..w * h {
        let (r, g, b, a) = match out.color_type {
            png::ColorType::Grayscale => { let v = raw[i]; (v, v, v, 255) }
            png::ColorType::GrayscaleAlpha => { let v = raw[i * 2]; (v, v, v, raw[i * 2 + 1]) }
            png::ColorType::Rgb => (raw[i * 3], raw[i * 3 + 1], raw[i * 3 + 2], 255),
            png::ColorType::Rgba => (raw[i * 4], raw[i * 4 + 1], raw[i * 4 + 2], raw[i * 4 + 3]),
            _ => (0, 0, 0, 255),
        };
        rgba[i * 4] = r;
        rgba[i * 4 + 1] = g;
        rgba[i * 4 + 2] = b;
        rgba[i * 4 + 3] = a;
    }
    Some((w as u32, h as u32, rgba))
}

// Sube un PNG del jar (gui.png/icons.png) y devuelve su bind group con el mismo
// layout que usa el pipeline de texto (textura + sampler, muestreo nearest).
fn textura_hud(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    w: u32,
    h: u32,
    rgba: &[u8],
    etiqueta: &str,
) -> wgpu::BindGroup {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(etiqueta),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(w * 4),
            rows_per_image: Some(h),
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(etiqueta),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

fn es_familia_012a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.12a" | "c0.0.12a_01" | "c0.0.12a_02" | "c0.0.12a_03"
    )
}

/// Builds que usan el atlas de 0.0.14a (o el de su build de desarrollo). Si no
/// esta el jar de 0.0.14a_08, el atlas base de 0.0.11a solo tiene seis tiles y
/// todos los bloques nuevos salian magenta. Hay que parchearlos en todas estas
/// versiones, no solo en c0.0.14a.
fn es_familia_014a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.14a"
            | "c0.0.14a_08"
            | "c0.0.15a"
            | "c0.0.15a_01"
            | "c0.0.15a_02"
            | "c0.0.16a"
            | "c0.0.16a_02"
            | "c0.0.17a"
            | "c0.0.18a"
            | "c0.0.18a_02"
            | "c0.0.19a"
            | "c0.0.19a_06"
            | "c0.0.20a"
            | "c0.0.20a_02"
            | "c0.0.21a"
            | "c0.0.22a"
            | "c0.0.23a"
            | "0.24_SURVIVAL_TEST"
            | "0.25_SURVIVAL_TEST"
    )
}

/// Copia agua, lava y bedrock del atlas oficial de c0.0.13a_03 al atlas del
/// port. En ese jar los tiles son 14 (agua), 17 (bedrock) y 30 (lava); el port
/// usa 8, 7 y 9. La lava de c0.0.13a es opaca, pero la de c0.0.12a era
/// transparente: se le pone el mismo alfa que tenia la 0.0.12a (148, y 201 en
/// los pixeles rojo oscuro). No se copia ningun asset al proyecto: se lee del
/// jar que el usuario ya tiene instalado.
pub fn importar_tiles_desde_013a(dst: &mut [u8], src: &[u8]) -> bool {
    importar_tiles_desde_013a_con_alfa(dst, src, true)
}

fn importar_tiles_desde_013a_con_alfa(dst: &mut [u8], src: &[u8], alfa_012: bool) -> bool {
    let len = ATLAS_SIZE * ATLAS_SIZE * 4;
    if dst.len() < len || src.len() < len {
        return false;
    }

    let tile = |data: &[u8], t: usize, px: usize, py: usize| -> [u8; 4] {
        let x = (t % TILES_PER_ROW) * TILE + px;
        let y = (t / TILES_PER_ROW) * TILE + py;
        let i = (y * ATLAS_SIZE + x) * 4;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    };
    let media = |t: usize| -> (i32, i32, i32, i32) {
        let mut s = (0i32, 0i32, 0i32, 0i32);
        for py in 0..TILE {
            for px in 0..TILE {
                let p = tile(src, t, px, py);
                s.0 += p[0] as i32;
                s.1 += p[1] as i32;
                s.2 += p[2] as i32;
                s.3 += p[3] as i32;
            }
        }
        (s.0 / 256, s.1 / 256, s.2 / 256, s.3 / 256)
    };

    // Comprobar que los tiles son los esperados antes de tocar el atlas: si el
    // jar no es el de c0.0.13a_03, no se importa nada y queda el fallback.
    let bedrock = media(17);
    let agua = media(14);
    let lava = media(30);
    let bedrock_ok = (bedrock.0 - bedrock.1).abs() < 12
        && (bedrock.1 - bedrock.2).abs() < 12
        && bedrock.3 > 245;
    let agua_ok = agua.2 > agua.0 + 40 && agua.2 > agua.1 + 40 && agua.3 < 240;
    let lava_ok = lava.0 > 180 && lava.1 < 190 && lava.3 > 245;
    if !(bedrock_ok && agua_ok && lava_ok) {
        return false;
    }

    for (origen, destino) in [(17usize, 7usize), (14, 8), (30, 9)] {
        for py in 0..TILE {
            for px in 0..TILE {
                let mut p = tile(src, origen, px, py);
                if destino == 9 && alfa_012 {
                    // La lava de 0.0.12a tambien era transparente; el rojo
                    // oscuro tenia un poco mas de opacidad que el resto.
                    p[3] = if p[0] < 230 { 201 } else { 148 };
                }
                let x = (destino % TILES_PER_ROW) * TILE + px;
                let y = (destino / TILES_PER_ROW) * TILE + py;
                let i = (y * ATLAS_SIZE + x) * 4;
                dst[i..i + 4].copy_from_slice(&p);
            }
        }
    }
    true
}

/// Copia tiles de un atlas oficial al de una version anterior. Solo hace falta
/// cuando se abre un mundo guardado por una version posterior: un mundo propio
/// de 0.0.12a no tiene esos bloques. No se pisa ningun tile que ya tenga
/// textura, asi que una version con su propio jar no cambia.
fn importar_tiles_faltantes(dst: &mut [u8], src: &[u8], lista: &[usize]) -> bool {
    let len = ATLAS_SIZE * ATLAS_SIZE * 4;
    if dst.len() < len || src.len() < len {
        return false;
    }
    let mut copiado = false;
    for &t in lista {
        let tx = t % TILES_PER_ROW;
        let ty = t / TILES_PER_ROW;
        for py in 0..TILE {
            for px in 0..TILE {
                let x = tx * TILE + px;
                let y = ty * TILE + py;
                let i = (y * ATLAS_SIZE + x) * 4;
                let vacio = dst[i + 3] == 0
                    || (dst[i] > 180 && dst[i + 1] < 150 && dst[i + 2] > 200);
                if vacio {
                    dst[i..i + 4].copy_from_slice(&src[i..i + 4]);
                    copiado = true;
                }
            }
        }
    }
    copiado
}

/// Tiles propios de c0.0.12a. El atlas de c0.0.11a no tiene agua, lava ni
/// bedrock, asi que se pintan encima: bedrock oscuro, agua azul y lava naranja.
/// El resto del atlas (hierba, piedra, tierra, madera...) se conserva tal cual.
pub fn parchear_atlas_clasico_012(data: &mut [u8]) {
    if data.len() < ATLAS_SIZE * ATLAS_SIZE * 4 {
        return;
    }
    let tiles = [
        (7usize, 62i32, 62i32, 68i32),
        (8usize, 42i32, 92i32, 186i32),
        (9usize, 214i32, 88i32, 22i32),
    ];
    for (tile, br, bg, bb) in tiles {
        let tx = tile % TILES_PER_ROW;
        let ty = tile / TILES_PER_ROW;
        for py in 0..TILE {
            for px in 0..TILE {
                let x = tx * TILE + px;
                let y = ty * TILE + py;
                let i = (y * ATLAS_SIZE + x) * 4;
                let mut h = (hash2(x, y, 0x012A_5EED ^ tile as u32) % 35) as i32 - 17;
                if tile == 8 && py % 5 == 0 {
                    h += 22;
                }
                if tile == 9 && hash2(x, y, 0xBEEF_012A) % 17 < 3 {
                    h += 38;
                }
                data[i] = (br + h).clamp(0, 255) as u8;
                data[i + 1] = (bg + h).clamp(0, 255) as u8;
                data[i + 2] = (bb + h).clamp(0, 255) as u8;
                data[i + 3] = 255;
            }
        }
    }
}

/// Colores de relleno para los tiles que anadio 0.0.14a. Se usan solo si el
/// equipo no tiene el jar de 0.0.14a_08; no son texturas de Mojang.
pub fn parchear_atlas_014(data: &mut [u8]) {
    if data.len() < ATLAS_SIZE * ATLAS_SIZE * 4 {
        return;
    }
    let tiles = [
        (13usize, 41i32, 93i32, 255i32),
        (17usize, 83i32, 83i32, 83i32),
        (18usize, 183i32, 175i32, 123i32),
        (19usize, 106i32, 106i32, 106i32),
        (20usize, 100i32, 80i32, 48i32),
        (21usize, 155i32, 125i32, 77i32),
        (22usize, 74i32, 122i32, 58i32),
        (30usize, 245i32, 65i32, 0i32),
        (32usize, 170i32, 155i32, 90i32),
        (33usize, 150i32, 120i32, 105i32),
        (34usize, 90i32, 90i32, 90i32),
    ];
    for (tile, br, bg, bb) in tiles {
        let tx = tile % TILES_PER_ROW;
        let ty = tile / TILES_PER_ROW;
        for py in 0..TILE {
            for px in 0..TILE {
                let x = tx * TILE + px;
                let y = ty * TILE + py;
                let i = (y * ATLAS_SIZE + x) * 4;
                let h = (hash2(x, y, 0x014A_08 ^ tile as u32) % 35) as i32 - 17;
                data[i] = (br + h).clamp(0, 255) as u8;
                data[i + 1] = (bg + h).clamp(0, 255) as u8;
                data[i + 2] = (bb + h).clamp(0, 255) as u8;
                data[i + 3] = 255;
            }
        }
    }
}

/// Copia la flecha de `item/arrows.png` (las dos Survival Test) al atlas.
/// `Arrow.render$2a8c5a` usa dos trozos del PNG por flecha: la silueta entera
/// de 16x5 px (u 0..0,5, v (0+10*type)/32..(5+10*type)/32) para los cuatro
/// planos largos, y un trozo de 5x5 px del asta (u 0..5/32, v
/// (5+10*type)/32..(10+10*type)/32) para el cuadrado de la cola. El tile del
/// atlas guarda los dos: filas 0-4 la silueta completa y filas 5-9 (solo las
/// cinco primeras columnas) el asta. Los tiles 90 y 91 son de relleno en 0.25
/// (ningun bloque los usa), asi que ahi no se pisa ningun pixel del jar.
fn importar_flechas_del_jar(data: &mut [u8], img_w: usize, img_h: usize, src: &[u8]) {
    if data.len() < ATLAS_SIZE * ATLAS_SIZE * 4 || src.len() < img_w * img_h * 4 {
        return;
    }
    for (fila0, tile) in [(0usize, 90usize), (10, 91)] {
        let tx = tile % TILES_PER_ROW;
        let ty = tile / TILES_PER_ROW;
        for py in 0..TILE {
            for px in 0..TILE {
                let i = ((ty * TILE + py) * ATLAS_SIZE + tx * TILE + px) * 4;
                data[i..i + 4].fill(0);
            }
        }
        // Silueta completa (16 px de ancho, 5 de alto) en las filas 0-4.
        for py in 0..5 {
            let sy = fila0 + py;
            if sy >= img_h {
                continue;
            }
            for px in 0..TILE.min(img_w) {
                let si = (sy * img_w + px) * 4;
                let di = ((ty * TILE + py) * ATLAS_SIZE + tx * TILE + px) * 4;
                data[di..di + 4].copy_from_slice(&src[si..si + 4]);
            }
        }
        // Asta: las cinco primeras columnas de las cinco filas siguientes.
        for py in 0..5 {
            let sy = fila0 + 5 + py;
            if sy >= img_h {
                continue;
            }
            for px in 0..5.min(img_w) {
                let si = (sy * img_w + px) * 4;
                let di = ((ty * TILE + 5 + py) * ATLAS_SIZE + tx * TILE + px) * 4;
                data[di..di + 4].copy_from_slice(&src[si..si + 4]);
            }
        }
    }
}

// Textura de REEMPLAZO: la usa el juego cuando el equipo no tiene ninguna copia
// de la version original (no es de Mojang: los colores y el ruido son nuestros).
// Es jugable y se ve decente en vez del tablero magenta de depuracion, que queda
// solo si se pide con RD_ATLAS_DEBUG=1.
pub fn generate_atlas() -> Vec<u8> {
    let debug = std::env::var_os("RD_ATLAS_DEBUG").is_some();
    let mut data = vec![0u8; ATLAS_SIZE * ATLAS_SIZE * 4];
    for ty in 0..TILES_PER_ROW {
        for tx in 0..TILES_PER_ROW {
            let tile = ty * TILES_PER_ROW + tx;
            for py in 0..TILE {
                for px in 0..TILE {
                    let x = tx * TILE + px;
                    let y = ty * TILE + py;
                    let i = (y * ATLAS_SIZE + x) * 4;
                    if debug {
                        let (r, g, b) = if (px / 4 + py / 4) % 2 == 0 { (0, 0, 0) } else { (255, 0, 255) };
                        data[i] = r;
                        data[i + 1] = g;
                        data[i + 2] = b;
                        data[i + 3] = 255;
                        continue;
                    }
                    let c = color_tile_fallback(tile, px, py);
                    data[i..i + 4].copy_from_slice(&c);
                }
            }
        }
    }
    data
}

fn ruido_tile(px: usize, py: usize, tile: usize, amp: i32) -> i32 {
    (hash2(px, py, 0x9e37_79b9 ^ (tile as u32).wrapping_mul(0x45d9f3b)) % (amp as u32 * 2 + 1)) as i32 - amp
}

fn con_luz(c: [i32; 3], d: i32) -> [u8; 4] {
    [
        (c[0] + d).clamp(0, 255) as u8,
        (c[1] + d).clamp(0, 255) as u8,
        (c[2] + d).clamp(0, 255) as u8,
        255,
    ]
}

fn color_tile_fallback(tile: usize, px: usize, py: usize) -> [u8; 4] {
    let n = ruido_tile(px, py, tile, 14);
    match tile {
        0 => con_luz([95, 159, 53], ruido_tile(px, py, tile, 22)),
        1 => {
            let mut d = ruido_tile(px / 2, py / 2, tile, 16);
            if hash2(px / 2, py / 2, 0x51ed) % 11 == 0 { d -= 24; }
            con_luz([128, 128, 128], d)
        }
        2 => {
            if py < 4 || (py == 4 && hash2(px, 0, 0xce5) % 2 == 0) {
                con_luz([95, 159, 53], ruido_tile(px, py, tile, 22))
            } else {
                con_luz([134, 96, 67], ruido_tile(px, py, tile, 20))
            }
        }
        3 => con_luz([134, 96, 67], ruido_tile(px, py, tile, 20)),
        4 => {
            let junta = py % 4 == 0 || (px == ((py / 4) * 5 + 3) % 16);
            let c = if junta { [132, 108, 70] } else if py % 4 == 1 { [186, 152, 96] } else { [164, 134, 82] };
            con_luz(c, n / 2)
        }
        5 => {
            let borde = py == 0 || py == 15;
            con_luz(if borde { [120, 120, 120] } else { [152, 152, 152] }, n / 2)
        }
        6 => {
            let borde = px == 0 || py == 0 || px == 15 || py == 15;
            con_luz(if borde { [124, 124, 124] } else { [166, 166, 166] }, n / 2)
        }
        7 => {
            let fila = py / 4;
            let desfase = (fila % 2) * 4;
            let mortero = py % 4 == 0 || (px + desfase) % 8 == 0;
            if mortero { con_luz([176, 168, 156], n / 3) } else { con_luz([150, 78, 62], n) }
        }
        8 => {
            if py >= 5 && py <= 10 {
                let letra = (px / 2 + py) % 3 == 0;
                if letra { con_luz([36, 36, 36], n / 3) } else { con_luz([228, 226, 220], n / 3) }
            } else {
                con_luz([176, 48, 40], n / 2)
            }
        }
        9 => {
            if px >= 4 && px <= 11 && py >= 4 && py <= 11 { con_luz([60, 60, 60], n / 3) } else { con_luz([190, 66, 52], n / 2) }
        }
        10 => con_luz([70, 70, 70], n / 2),
        12 => {
            if (px >= 6 && px <= 9 && py >= 3 && py <= 6) || (px == 7 && py == 2) || (px == 8 && py == 2) {
                [(214 + n / 4).clamp(0, 255) as u8, 40, 46, 255]
            } else if (px == 7 || px == 8) && py >= 7 && py <= 14 {
                [58, 142, 42, 255]
            } else if py == 10 && (px == 5 || px == 6 || px == 9 || px == 10) {
                [58, 142, 42, 255]
            } else {
                [0, 0, 0, 0]
            }
        }
        13 => {
            if px >= 6 && px <= 9 && py >= 2 && py <= 5 {
                [245, 214, 52, 255]
            } else if (px == 7 || px == 8) && py >= 6 && py <= 14 {
                [62, 140, 44, 255]
            } else if py == 9 && (px == 5 || px == 6 || px == 9 || px == 10) {
                [62, 140, 44, 255]
            } else {
                [0, 0, 0, 0]
            }
        }
        14 => {
            let onda = ((px as i32 + (py as i32 * 2) + n) / 3) % 2 == 0;
            let c = if onda { [46, 98, 220] } else { [58, 112, 238] };
            let a = (168 + n).clamp(120, 200) as u8;
            [c[0], c[1], c[2], a]
        }
        15 => {
            let rama = (px == 7 || px == 8) && py >= 5;
            let hoja = hash2(px, py, 0x15b) % 5 < 2 && py >= 2 && py <= 12 && px >= 3 && px <= 12;
            if rama { [72, 112, 40, 255] } else if hoja {
                [
                    (64 + n / 3).clamp(0, 255) as u8,
                    (122 + n / 2).clamp(0, 255) as u8,
                    48,
                    255,
                ]
            } else { [0, 0, 0, 0] }
        }
        16 => {
            let mortero = py % 8 == 0 || (px + (py / 8) * 8) % 16 == 0;
            if mortero { con_luz([110, 102, 96], n / 3) } else { con_luz([150, 96, 82], n / 2) }
        }
        17 => {
            let d = ruido_tile(px, py, tile, 25);
            let base = if hash2(px / 2, py / 2, 0x17) % 3 == 0 { 44 } else { 82 };
            con_luz([base, base, base], d / 2)
        }
        18 => con_luz([219, 207, 163], ruido_tile(px, py, tile, 16)),
        19 => {
            let pebble = hash2(px / 2, py / 2, 0x19a) % 4;
            let base = 82 + (pebble as i32) * 14;
            con_luz([base, base, base - 4], n / 2)
        }
        20 => {
            let veta = hash2(px, py / 3, 0x20) % 5;
            let base = if veta == 0 { [78, 58, 34] } else { [102, 78, 48] };
            con_luz(base, n / 2)
        }
        21 => {
            let dx = px as i32 - 7;
            let dy = py as i32 - 7;
            let r2 = dx * dx + dy * dy;
            let anillo = ((r2 as f32).sqrt() as i32 / 2) % 2 == 0;
            let base = if anillo { [168, 136, 84] } else { [132, 102, 62] };
            con_luz(base, n / 3)
        }
        22 => {
            let hueco = hash2(px / 2, py / 2, 0x22) % 8 == 0;
            if hueco { [40, 78, 34, 255] } else {
                let d = ruido_tile(px, py, tile, 20);
                let base: [i32; 3] = if py % 4 == 0 { [58, 104, 44] } else { [74, 122, 58] };
                [
                    (base[0] + d).clamp(0, 255) as u8,
                    (base[1] + d).clamp(0, 255) as u8,
                    base[2] as u8,
                    255,
                ]
            }
        }
        23 | 39 | 55 => {
            let borde = px == 0 || py == 0;
            let c = if borde { [222, 222, 222] } else if px == 15 || py == 15 { [150, 150, 150] } else { [190, 190, 190] };
            con_luz(c, n / 2)
        }
        28 => {
            if (px == 7 || px == 8) && py >= 8 && py <= 14 {
                [214, 202, 188, 255]
            } else if (px >= 5 && px <= 10 && py >= 4 && py <= 7) || (px == 6 && py == 3) || (px == 9 && py == 3) {
                [188, 42, 38, 255]
            } else if (px == 6 || px == 9) && py == 5 {
                [240, 232, 220, 255]
            } else {
                [0, 0, 0, 0]
            }
        }
        29 => {
            if (px == 7 || px == 8) && py >= 8 && py <= 14 {
                [206, 192, 176, 255]
            } else if (px >= 5 && px <= 10 && py >= 4 && py <= 7) || (px == 6 && py == 3) || (px == 9 && py == 3) {
                [138, 102, 66, 255]
            } else {
                [0, 0, 0, 0]
            }
        }
        30 => {
            let brillo = ((px as i32 + py as i32 * 3 + n * 2) % 7) - 3;
            if brillo > 1 { [255, 196, 42, 255] } else { [(238 + brillo * 8).clamp(150, 255) as u8, (84 + brillo * 10).clamp(10, 220) as u8, 8, 255] }
        }
        32 => {
            let pepita = hash2(px / 2, py / 2, 0x32) % 6 == 0;
            if pepita { con_luz([238, 206, 72], n / 3) } else { con_luz([128, 128, 128], n / 2) }
        }
        33 => {
            let pepita = hash2(px / 2, py / 2, 0x33) % 6 == 0;
            if pepita { con_luz([214, 176, 148], n / 3) } else { con_luz([128, 128, 128], n / 2) }
        }
        34 => {
            let pepita = hash2(px / 2, py / 2, 0x34) % 5 == 0;
            if pepita { con_luz([34, 34, 34], n / 3) } else { con_luz([128, 128, 128], n / 2) }
        }
        35 => {
            if px < 2 || px >= 14 || py < 2 || py >= 14 {
                con_luz([132, 102, 62], n / 2)
            } else {
                let lomo = hash2(px, py / 2, 0x35) % 6;
                let col = match py / 4 {
                    0 => [148, 58, 54],
                    1 => [62, 104, 150],
                    2 => [176, 144, 66],
                    _ => [88, 128, 74],
                };
                let d = if lomo == 0 { -30 } else { n / 2 };
                con_luz(col, d)
            }
        }
        36 => {
            let musgo = hash2(px / 3, py / 3, 0x36) % 5 == 0;
            let junta = px % 5 == 0 || py % 5 == 0;
            let base = if musgo { [72, 112, 58] } else if junta { [92, 96, 90] } else { [128, 128, 128] };
            con_luz(base, n / 2)
        }
        37 => {
            let d = ruido_tile(px, py, tile, 10);
            con_luz([32, 20, 46], d / 2)
        }
        40 => {
            let borde = px == 0 || py == 0 || px == 15 || py == 15;
            let c = if borde { [180, 140, 32] } else { [246, 214, 72] };
            con_luz(c, n / 2)
        }
        48 => {
            let poro = hash2(px, py, 0x48) % 7 == 0;
            if poro { con_luz([156, 142, 62], n / 3) } else { con_luz([214, 196, 78], n / 2) }
        }
        49 => {
            let borde = px == 0 || py == 0 || px == 15 || py == 15;
            if borde { [196, 224, 232, 190] }
            else if px == py && px >= 3 && px <= 8 { [230, 244, 250, 120] }
            else if px + 1 == py && px >= 3 && px <= 8 { [210, 234, 240, 80] }
            else { [190, 220, 228, 46] }
        }
        64..=79 => {
            let pal: [[i32; 3]; 16] = [
                [176, 46, 42], [206, 116, 40], [212, 190, 58], [92, 168, 62],
                [58, 132, 52], [88, 156, 86], [58, 156, 168], [86, 134, 190],
                [48, 76, 178], [98, 64, 160], [150, 64, 158], [192, 70, 156],
                [208, 120, 156], [68, 68, 68], [136, 136, 136], [228, 228, 228],
            ];
            con_luz(pal[tile - 64], n / 2)
        }
        90 | 91 => {
            if px >= 7 && px <= 8 && py >= 4 && py <= 13 {
                con_luz([120, 86, 48], n / 4)
            } else if px >= 6 && px <= 9 && py >= 2 && py <= 4 {
                con_luz([176, 176, 176], n / 4)
            } else {
                [0, 0, 0, 0]
            }
        }
        _ => con_luz([110, 110, 120], n / 2),
    }
}

/// Fuente de reemplazo: 128x128 (16x16 glifos de 8x8). El canal azul marca
/// el ancho de cada glifo y el alfa lo que se pinta; rojo/verde van blancos
/// para que el shader de texto los tinte con su color uniforme.
pub fn generate_fuente() -> (usize, usize, Vec<u8>) {
    let mut data = vec![0u8; 128 * 128 * 4];
    for (ch, filas) in FONT_CHARS {
        let idx = *ch as usize;
        if idx >= 128 {
            continue;
        }
        let ox = (idx % 16) * 8;
        let oy = (idx / 16) * 8;
        for (r, bits) in filas.iter().enumerate() {
            for c in 0..5usize {
                if bits & (1u8 << (4 - c)) != 0 {
                    let px = ox + c;
                    let py = oy + r;
                    if px < 128 && py < 128 {
                        let i = (py * 128 + px) * 4;
                        data[i] = 255;
                        data[i + 1] = 255;
                        data[i + 2] = 255;
                        data[i + 3] = 255;
                    }
                }
            }
        }
    }
    (128, 128, data)
}

fn set_px(data: &mut [u8], w: usize, h: usize, x: usize, y: usize, c: [u8; 4]) {
    if x < w && y < h {
        let i = (y * w + x) * 4;
        data[i..i + 4].copy_from_slice(&c);
    }
}

fn rect_px(data: &mut [u8], w: usize, h: usize, x: usize, y: usize, rw: usize, rh: usize, c: [u8; 4]) {
    for yy in y..y + rh {
        for xx in x..x + rw {
            set_px(data, w, h, xx, yy, c);
        }
    }
}

/// Boton del menu: 200x20, tres estados en y = 46, 66 y 86.
fn boton_fallback(data: &mut [u8], w: usize, h: usize, y0: usize, claro: [u8; 4], fondo: [u8; 4], borde: [u8; 4]) {
    rect_px(data, w, h, 0, y0, 200, 20, borde);
    rect_px(data, w, h, 1, y0 + 1, 198, 18, fondo);
    rect_px(data, w, h, 1, y0 + 1, 198, 1, claro);
    let medio = [
        ((fondo[0] as u16 + claro[0] as u16) / 2) as u8,
        ((fondo[1] as u16 + claro[1] as u16) / 2) as u8,
        ((fondo[2] as u16 + claro[2] as u16) / 2) as u8,
        255,
    ];
    rect_px(data, w, h, 1, y0 + 2, 198, 1, medio);
    let oscuro = [
        (fondo[0] as u16 * 3 / 4) as u8,
        (fondo[1] as u16 * 3 / 4) as u8,
        (fondo[2] as u16 * 3 / 4) as u8,
        255,
    ];
    rect_px(data, w, h, 1, y0 + 18, 198, 1, oscuro);
    for yy in y0 + 3..y0 + 18 {
        for xx in 2..198 {
            let n = (hash2(xx, yy, 0x601) % 9) as i32 - 4;
            let i = (yy * w + xx) * 4;
            data[i] = (data[i] as i32 + n).clamp(0, 255) as u8;
            data[i + 1] = (data[i + 1] as i32 + n).clamp(0, 255) as u8;
            data[i + 2] = (data[i + 2] as i32 + n).clamp(0, 255) as u8;
        }
    }
}

/// gui.png de reemplazo (256x256): barra rapida (0,0 182x22), casilla activa
/// (0,22 24x22) y botones del menu en (0,46/66/86 200x20).
pub fn generate_gui_png() -> (u32, u32, Vec<u8>) {
    let (w, h) = (256usize, 256usize);
    let mut data = vec![0u8; w * h * 4];
    rect_px(&mut data, w, h, 0, 0, 182, 22, [24, 24, 28, 196]);
    rect_px(&mut data, w, h, 0, 0, 182, 1, [92, 92, 100, 230]);
    rect_px(&mut data, w, h, 0, 21, 182, 1, [12, 12, 14, 226]);
    for i in 0..9usize {
        let sx = 1 + i * 20;
        rect_px(&mut data, w, h, sx, 1, 18, 18, [58, 58, 64, 150]);
        rect_px(&mut data, w, h, sx, 1, 18, 1, [34, 34, 38, 200]);
        rect_px(&mut data, w, h, sx, 1, 1, 18, [34, 34, 38, 200]);
        rect_px(&mut data, w, h, sx, 18, 18, 1, [104, 104, 112, 180]);
        rect_px(&mut data, w, h, sx + 17, 1, 1, 18, [104, 104, 112, 180]);
    }
    rect_px(&mut data, w, h, 0, 22, 24, 22, [238, 238, 240, 245]);
    rect_px(&mut data, w, h, 1, 23, 22, 20, [150, 150, 156, 220]);
    rect_px(&mut data, w, h, 2, 24, 20, 18, [0, 0, 0, 0]);
    rect_px(&mut data, w, h, 2, 24, 20, 1, [255, 255, 255, 220]);
    rect_px(&mut data, w, h, 2, 24, 1, 18, [255, 255, 255, 220]);
    boton_fallback(&mut data, w, h, 46, [150, 150, 152, 255], [104, 104, 108, 255], [30, 30, 32, 255]);
    boton_fallback(&mut data, w, h, 66, [190, 190, 194, 255], [128, 128, 132, 255], [30, 30, 32, 255]);
    boton_fallback(&mut data, w, h, 86, [226, 222, 170, 255], [150, 146, 104, 255], [80, 78, 40, 255]);
    (w as u32, h as u32, data)
}

fn corazon_pixel(px: usize, py: usize) -> u8 {
    const FORMA: [&str; 9] = [
        ".........",
        ".XXX.XXX.",
        ".XXXXXXX.",
        ".XXXXXXX.",
        "..XXXXX..",
        "...XXX...",
        "....X....",
        ".........",
        ".........",
    ];
    if FORMA[py].as_bytes()[px] != b'X' {
        return 0;
    }
    let dentro = |x: i32, y: i32| {
        y >= 0
            && y < 9
            && x >= 0
            && x < 9
            && FORMA[y as usize].as_bytes()[x as usize] == b'X'
    };
    let borde = !dentro(px as i32 - 1, py as i32)
        || !dentro(px as i32 + 1, py as i32)
        || !dentro(px as i32, py as i32 - 1)
        || !dentro(px as i32, py as i32 + 1);
    if borde {
        1
    } else if (px == 2 && py == 2) || (px == 3 && py == 2) || (px == 2 && py == 3) {
        2
    } else {
        3
    }
}

/// icons.png de reemplazo (256x256): cruz (0,0 16x16), corazones (16..87, 0)
/// y burbujas (16,18 y 25,18).
pub fn generate_icons_png() -> (u32, u32, Vec<u8>) {
    let (w, h) = (256usize, 256usize);
    let mut data = vec![0u8; w * h * 4];
    // Cruz (0,0): el jar la pinta de 1 px de grosor y 9 de largo dentro del
    // tile de 16; el centro queda de 1 px. Un cuadrado relleno en el centro
    // se veia como una mancha blanca al escalar la GUI.
    for y in 0..16usize {
        for x in 0..16usize {
            let brazo = (x == 7 && (3..=12).contains(&y)) || (y == 7 && (3..=12).contains(&x));
            if brazo {
                set_px(&mut data, w, h, x, y, [235, 235, 245, 255]);
            }
        }
    }
    // Mismos sprites que icons.png del jar: el vacio con borde oscuro, el vacio
    // parpadeando con borde claro, lleno y medio rojos, y lleno/medio
    // parpadeando en rosa claro. El medio es solo la mitad izquierda (la derecha
    // deja ver el corazon vacio que va debajo).
    let corazones: [(usize, &str); 6] = [
        (16, "vacio"), (25, "vacio_parpadeo"), (52, "lleno"),
        (61, "medio"), (70, "lleno_parpadeo"), (79, "medio_parpadeo"),
    ];
    for (x0, modo) in corazones {
        let parpadeo = modo.ends_with("parpadeo");
        let medio = modo.starts_with("medio");
        let lleno = modo.starts_with("lleno") || medio;
        for py in 0..9usize {
            for px in 0..9usize {
                let m = corazon_pixel(px, py);
                if m == 0 || (medio && px > 4) {
                    continue;
                }
                // 1 = borde, 2 = brillo, 3 = relleno.
                let c = if modo == "vacio_parpadeo" {
                    if m == 1 { [226, 220, 220, 255] } else if m == 2 { [118, 98, 98, 255] } else { [86, 70, 70, 255] }
                } else if m == 1 && !parpadeo {
                    [40, 18, 20, 255]
                } else if lleno {
                    if parpadeo {
                        if m == 1 { [214, 140, 140, 255] } else if m == 2 { [255, 228, 228, 255] } else { [248, 164, 164, 255] }
                    } else if m == 2 {
                        [255, 196, 200, 255]
                    } else {
                        [212, 36, 40, 255]
                    }
                } else if m == 2 {
                    [118, 98, 98, 255]
                } else {
                    [86, 70, 70, 255]
                };
                set_px(&mut data, w, h, x0 + px, py, c);
            }
        }
    }
    // Burbujas en (16,18) y (25,18), no en la fila de los corazones: estaban
    // tapando el corazon vacio y el parpadeo, y el circulo azul asomaba como
    // un halo alrededor de cada corazon lleno.
    for (x0, lleno) in [(16usize, true), (25usize, false)] {
        for py in 0..9usize {
            for px in 0..9usize {
                let dx = px as i32 - 4;
                let dy = py as i32 - 4;
                let d2 = dx * dx + dy * dy;
                if d2 > 17 {
                    continue;
                }
                let c = if d2 > 10 {
                    [214, 236, 250, 255]
                } else if lleno {
                    if dx == -2 && dy == -2 { [255, 255, 255, 255] } else { [72, 142, 224, 255] }
                } else {
                    [54, 76, 110, 220]
                };
                set_px(&mut data, w, h, x0 + px, 18 + py, c);
            }
        }
    }
    (w as u32, h as u32, data)
}

/// clouds.png de reemplazo (256x256): nubes binarias en alfa, porque el
/// shader de nubes descarta todo lo que baje de 0.5.
pub fn generate_nubes_png() -> (u32, u32, Vec<u8>) {
    let (w, h) = (256usize, 256usize);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 * std::f32::consts::TAU / w as f32;
            let fy = y as f32 * std::f32::consts::TAU / h as f32;
            let mut v = 0.0f32;
            v += (fx * 3.0 + fy * 1.0).sin() * 0.32;
            v += (fx * 7.0 - fy * 2.0).cos() * 0.22;
            v += (fx * 2.0 + fy * 5.0).sin() * 0.20;
            v += (fx * 13.0 + fy * 11.0).cos() * 0.12;
            v += (fx * 5.0 - fy * 9.0).sin() * 0.10;
            if v > 0.16 {
                let luz = (232.0 + v * 20.0).clamp(210.0, 255.0) as u8;
                let i = (y * w + x) * 4;
                data[i] = luz;
                data[i + 1] = luz.saturating_add(2);
                data[i + 2] = 255;
                data[i + 3] = 255;
            }
        }
    }
    (w as u32, h as u32, data)
}

/// rain.png de reemplazo (64x256): rayas verticales azul claro con alfa.
pub fn generate_lluvia_png() -> (u32, u32, Vec<u8>) {
    let (w, h) = (64usize, 256usize);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let cx = x % 32;
            let cy = y % 32;
            let carril = cx % 4 == 1;
            let tramo = (cy as i32 + (cx as i32 / 4) * 5).rem_euclid(32);
            if carril && (4..=23).contains(&tramo) {
                let a = if tramo <= 6 || tramo >= 21 { 96 } else { 176 };
                let i = (y * w + x) * 4;
                data[i] = 168;
                data[i + 1] = 198;
                data[i + 2] = 255;
                data[i + 3] = a;
            }
        }
    }
    (w as u32, h as u32, data)
}

/// particles.png de reemplazo (128x128): humo en los tiles 0..7 (celdas de
/// 8 px dentro de cada tile de 16) y gota en el tile 16.
pub fn generate_particulas_png() -> (u32, u32, Vec<u8>) {
    let (w, h) = (128usize, 128usize);
    let mut data = vec![0u8; w * h * 4];
    for tile in 0..8usize {
        let ox = (tile % 16) * 8;
        let oy = (tile / 16) * 8;
        for py in 0..8usize {
            for px in 0..8usize {
                let dx = px as i32 * 2 - 7;
                let dy = py as i32 * 2 - 7;
                let d2 = dx * dx + dy * dy;
                if d2 <= 42 {
                    let brillo = (208 - d2 / 2 - (hash2(px, py, tile as u32 + 7) % 24) as i32).clamp(120, 235) as u8;
                    set_px(&mut data, w, h, ox + px, oy + py, [brillo, brillo, brillo, 220]);
                }
            }
        }
    }
    let ox = (16 % 16) * 8;
    let oy = (16 / 16) * 8;
    for py in 0..8usize {
        for px in 0..8usize {
            let dx = px as i32 * 2 - 7;
            let dy = py as i32 * 2 - 7;
            if dx * dx + dy * dy <= 16 {
                set_px(&mut data, w, h, ox + px, oy + py, [150, 200, 255, 230]);
            }
        }
    }
    (w as u32, h as u32, data)
}

fn subir_particulas(queue: &wgpu::Queue, buf: &wgpu::Buffer, verts: &[Vertex]) -> u32 {
    let n = verts.len().min(MAX_PART_QUADS as usize * 4);
    let quads = (n / 4) as u32;
    if quads == 0 {
        return 0;
    }
    queue.write_buffer(buf, 0, unsafe {
        std::slice::from_raw_parts(verts.as_ptr() as *const u8, n * std::mem::size_of::<Vertex>())
    });
    quads * 12
}

// Genera la malla de un chunk de 16x16 (x,y) x 64 (z). Solo caras visibles.
// Coordenadas de render: X=x, Y=z (arriba), Z=y.
// capa 0 = caras a plena luz, capa 1 = caras con bloque solido encima en su
// columna (Tile.render del original las parte con la comparacion `br == c`).
pub fn build_chunk_mesh(level: &Level, cx: usize, cy: usize, capa: u8) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts: Vec<Vertex> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    // (dx, dy, dz del vecino, factor de cara, posicion donde se muestrea getBrightness,
    //  4 esquinas en (x, z, y) locales del bloque)
    // Factores de Tile.render del original: el eje vertical vale 1.0 y los dos
    // horizontales 0.8 y 0.6. En el original el eje vertical es la "y"; aqui es la z.
    let faces: [(i32, i32, i32, f32, (i32, i32, i32), [[f32; 3]; 4]); 6] = [
        (0, 0, 1, 1.0, (0, 0, 0), [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]]),
        (0, 0, -1, 1.0, (0, 0, -1), [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
        (1, 0, 0, 0.6, (1, 0, 0), [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]]),
        (-1, 0, 0, 0.6, (-1, 0, 0), [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]]),
        (0, 1, 0, 0.8, (0, 1, 0), [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]]),
        (0, -1, 0, 0.8, (0, -1, 0), [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
    ];
    let uvs = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    for lx in 0..CHUNK {
        for ly in 0..CHUNK {
            let x = cx * CHUNK + lx;
            let y = cy * CHUNK + ly;
            for z in 0..crate::world::DEPTH as i32 {
                let b = level.get(x as i32, y as i32, z);
                if b == AIR {
                    continue;
                }
                // Tile por altura como el Chunk original: en rd-132211/rd-132328
                // es verde solo la cota fija depth*2/3 y gris todo lo demas (por
                // eso colocar encima no cambia el bloque de abajo); en rd-131655,
                // que no tuvo jar, manda la superficie de cada columna. En el
                // terrain.png original: tile 0 = verde, tile 1 = gris.
                let tile = level.tile_texture(x as i32, y as i32, z);
                // UV como el original: 0.0624375 (= 16/256 menos un pelo) en vez del
                // 1/16 exacto. Ese margen evita que, al muestrear, el borde de la cara
                // agarre la ultima columna del tile vecino del atlas (la roca gris),
                // que es lo que ensuciaba el pasto a distancia.
                let u0 = tile / 16.0;
                let u1 = u0 + 0.0624375;
                let v0 = 0.0;
                let v1 = 0.0624375;
                for (face, f) in faces.iter().enumerate() {
                    let (dx, dy, dz, factor, (ox, oy, oz), corners) = *f;
                    if level.get(x as i32 + dx, y as i32 + dy, z + dz) != AIR {
                        continue;
                    }
                    let brillo = level.brightness(x as i32 + ox, y as i32 + oy, z + oz);
                    if (capa == 0) != (brillo >= 1.0) {
                        continue;
                    }
                    let shade = factor * brillo;
                    let base = verts.len() as u32;
                    for (ci, c) in corners.iter().enumerate() {
                        let u = if uvs[ci][0] > 0.5 { u1 } else { u0 };
                        let v = if uvs[ci][1] > 0.5 { v1 } else { v0 };
                        verts.push(Vertex {
                            pos: [x as f32 + c[0], z as f32 + c[1], y as f32 + c[2]],
                            uv: [u, v],
                            shade,
                        });
                    }
                    let _ = face;
                    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
        }
    }
    (verts, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_builds_usan_el_id_del_jar_de_mojang() {
        assert_eq!(id_de_jar("0.24_SURVIVAL_TEST"), "c0.24_st_03");
        assert_eq!(id_de_jar("0.25_SURVIVAL_TEST"), "c0.25_05_st");
        assert_eq!(id_de_jar("c0.0.15a"), "c0.0.15a-05311904");
        assert_eq!(id_de_jar("c0.0.20a"), "c0.0.20a_01");
        assert_eq!(id_de_jar("c0.0.20a_02"), "c0.0.20a_02");
    }

    #[test]
    fn los_bloques_de_026_y_027_no_caen_en_el_cesped() {
        // El `_ => 0` de hud_textura pintaba hierba en todos los iconos nuevos.
        assert_eq!(hud_textura(42, 1), 23);
        assert_eq!(hud_textura(42, 0), 55);
        assert_eq!(hud_textura(42, 2), 39);
        assert_eq!(hud_textura(43, 1), 6);
        assert_eq!(hud_textura(44, 2), 5);
        assert_eq!(hud_textura(45, 1), 7);
        assert_eq!(hud_textura(46, 1), 9);
        assert_eq!(hud_textura(46, 2), 8);
        assert_eq!(hud_textura(47, 2), 35);
        assert_eq!(hud_textura(48, 1), 36);
        assert_eq!(hud_textura(49, 1), 37);
        for id in 42..=49u8 {
            assert_ne!(hud_textura(id, 1), 0, "el bloque {id} sigue en el cesped");
        }
    }

    #[test]
    fn las_plantas_de_la_barra_usan_los_tiles_del_atlas() {
        // En 0.25 el diente de leon/rosa/setas viven en 13/12/29/28. El
        // 83-86 de la barra de 0.0.20a caia en telas y salia magenta.
        assert_eq!(hud_textura(36, 1), 13);
        assert_eq!(hud_textura(37, 1), 12);
        assert_eq!(hud_textura(38, 1), 29);
        assert_eq!(hud_textura(39, 1), 28);
    }

    #[test]
    fn importa_agua_lava_y_bedrock_del_atlas_de_013a() {
        let mut src = vec![0u8; ATLAS_SIZE * ATLAS_SIZE * 4];
        let mut put = |tile: usize, px: usize, py: usize, p: [u8; 4]| {
            let x = (tile % TILES_PER_ROW) * TILE + px;
            let y = (tile / TILES_PER_ROW) * TILE + py;
            let i = (y * ATLAS_SIZE + x) * 4;
            src[i..i + 4].copy_from_slice(&p);
        };
        for py in 0..TILE {
            for px in 0..TILE {
                put(17, px, py, [87, 87, 87, 255]);
                put(14, px, py, [38, 92, 255, 135]);
                put(30, px, py, [252, 87, 0, 255]);
            }
        }
        put(30, 0, 0, [205, 0, 0, 255]);

        let mut dst = vec![0u8; ATLAS_SIZE * ATLAS_SIZE * 4];
        assert!(importar_tiles_desde_013a(&mut dst, &src));

        let get = |tile: usize, px: usize, py: usize| -> [u8; 4] {
            let x = (tile % TILES_PER_ROW) * TILE + px;
            let y = (tile / TILES_PER_ROW) * TILE + py;
            let i = (y * ATLAS_SIZE + x) * 4;
            [dst[i], dst[i + 1], dst[i + 2], dst[i + 3]]
        };
        assert_eq!(get(7, 3, 4), [87, 87, 87, 255]);
        assert_eq!(get(8, 3, 4), [38, 92, 255, 135]);
        // La lava normal de 0.0.12a era 148/255; el rojo oscuro, 201/255.
        assert_eq!(get(9, 3, 4)[3], 148);
        assert_eq!(get(9, 0, 0)[3], 201);
    }

    #[test]
    fn el_inventario_viejo_usa_ocho_columnas_y_select_block_nueve() {
        // b/d.java: 8 columnas de 24; e/d.java: 9 columnas de 24. Las dos
        // familias tienen cinco filas.
        let viejo = inventario_rects(854, 480, 5, false);
        assert_eq!(viejo.len(), 40);
        let nuevo = inventario_rects(854, 480, 5, true);
        assert_eq!(nuevo.len(), 45);
        // La caja tactil de 24x24 empieza 10 unidades a la izquierda y 17
        // arriba del centro del cubo, como n3/n4 del jar.
        assert!((viejo[0].0.0 - 235.0).abs() < 0.01, "viejo x {}", viejo[0].0.0);
        assert!((viejo[0].0.1 - 120.0).abs() < 0.01, "viejo y {}", viejo[0].0.1);
        assert!((nuevo[0].0.0 - 211.0).abs() < 0.01, "nuevo x {}", nuevo[0].0.0);
        assert!((nuevo[0].0.1 - 96.0).abs() < 0.01, "nuevo y {}", nuevo[0].0.1);
        // La novena casilla de Select block cae en la primera fila, no en la
        // segunda como con ocho columnas.
        assert!((nuevo[8].0.1 - nuevo[0].0.1).abs() < 0.01);
        assert!((nuevo[8].0.0 - (nuevo[0].0.0 + 8.0 * 48.0)).abs() < 0.01);
    }

    #[test]
    fn las_burbujas_solo_dibujan_las_que_quedan() {
        // Hud.a: ceil(airSupply * 10 / 300) sprites, no siempre diez.
        let mut lleno = Vec::new();
        hud_aire_tex(&mut lleno, 300, 854, 480, 256.0, 256.0);
        assert_eq!(lleno.len() / 6, 10);
        let mut medio = Vec::new();
        hud_aire_tex(&mut medio, 150, 854, 480, 256.0, 256.0);
        assert_eq!(medio.len() / 6, 5);
        let mut vacio = Vec::new();
        hud_aire_tex(&mut vacio, 0, 854, 480, 256.0, 256.0);
        assert!(vacio.is_empty());
    }

    #[test]
    fn mirar_en_vertical_conserva_el_rumbo() {
        let yaw = 0.7f32;
        for pitch in [-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2] {
            let m = look_at([0.0; 3], yaw, pitch, 0.0);
            // La columna 0 es el eje derecha: (cos yaw, 0, sin yaw).
            assert!((m[0][0] - yaw.cos()).abs() < 1e-5);
            assert!(m[1][0].abs() < 1e-5);
            assert!((m[2][0] - yaw.sin()).abs() < 1e-5);
        }
    }

    #[test]
    fn los_reemplazos_tienen_tamano_y_contenido() {
        let (fw, fh, fuente) = generate_fuente();
        assert_eq!((fw, fh), (128, 128));
        assert_eq!(fuente.len(), fw * fh * 4);
        let anchos = fuente_anchos_reserva(&fuente, fw, fh);
        assert_eq!(anchos[b' ' as usize], 4);
        // Reserva: el avance cubre el glifo entero y deja una columna libre.
        assert_eq!(anchos[b'i' as usize], 5, "ancho i={}", anchos[b'i' as usize]);
        assert_eq!(anchos[b'I' as usize], 5, "ancho I={}", anchos[b'I' as usize]);
        assert_eq!(anchos[b'M' as usize], 6, "ancho M={}", anchos[b'M' as usize]);
        assert_eq!(anchos[b'n' as usize], 6, "ancho n={}", anchos[b'n' as usize]);
        assert_eq!(anchos[b':' as usize], 5, "ancho :={}", anchos[b':' as usize]);
        assert_eq!(anchos[b'.' as usize], 5, "ancho .={}", anchos[b'.' as usize]);
        // Ningun glifo de reserva puede quedar pegado al siguiente: su avance
        // es al menos (ultima columna con pixel + 2) y no pasa de la celda.
        for (ch, filas) in FONT_CHARS {
            let ultima = (0..5usize)
                .rev()
                .find(|c| filas.iter().any(|bits| bits & (1u8 << (4 - *c)) != 0));
            if let Some(u) = ultima {
                let w = anchos[*ch as usize] as usize;
                assert!(w >= u + 2, "glifo {ch:?} avanza {w} y su ultima columna es {u}");
                assert!(w <= 8, "glifo {ch:?} avanza {w} y no cabe en la celda");
            }
        }
        // Fuente del jar: el algoritmo original avanza hasta la primera columna
        // vacia (la 'i' de 1 columna avanza 2, 'n' de 5 avanza 6).
        let mut gif = vec![0u8; 128 * 128 * 4];
        let (xi, yi) = ((b'i' as usize % 16) * 8, (b'i' as usize / 16) * 8);
        for y in 0..8usize {
            gif[((yi + y) * 128 + xi) * 4 + 2] = 255;
        }
        let (xn, yn) = ((b'n' as usize % 16) * 8, (b'n' as usize / 16) * 8 + 1);
        for x in 0..5usize {
            gif[(yn * 128 + xn + x) * 4 + 2] = 255;
        }
        let jarg = fuente_anchos(&gif, 128, 128);
        assert_eq!(jarg[b'i' as usize], 2, "ancho i del jar={}", jarg[b'i' as usize]);
        assert_eq!(jarg[b'n' as usize], 6, "ancho n del jar={}", jarg[b'n' as usize]);
        assert_eq!(jarg[b' ' as usize], 4);
        // Algún pixel encendido con azul y alfa (el shader de texto los exige).
        assert!(fuente.chunks_exact(4).any(|p| p[0] == 255 && p[2] == 255 && p[3] == 255));

        let (gw, gh, gui) = generate_gui_png();
        assert_eq!((gw, gh), (256, 256));
        assert_eq!(gui.len(), 256 * 256 * 4);
        // El boton normal (y=66..86) debe tener cuerpo opaco y el fondo de la
        // barra rapida alfa.
        let px = |data: &[u8], x: usize, y: usize| {
            let i = (y * 256 + x) * 4;
            [data[i], data[i + 1], data[i + 2], data[i + 3]]
        };
        assert_eq!(px(&gui, 100, 76)[3], 255);
        assert!(px(&gui, 100, 5)[3] > 100);

        let (iw, ih, icons) = generate_icons_png();
        assert_eq!((iw, ih), (256, 256));
        // Cruz en (7, 8) y corazon lleno en (52+4, 5).
        assert_eq!(px(&icons, 7, 8)[3], 255);
        assert_eq!(px(&icons, 52 + 4, 5)[3], 255);
        assert!(px(&icons, 52 + 4, 5)[0] > px(&icons, 52 + 4, 5)[1], "corazon rojo");
        assert_eq!(px(&icons, 16 + 4, 5)[3], 255);
        // El medio corazon es solo la mitad izquierda (la derecha deja ver el
        // corazon vacio de debajo) y el vacio parpadeando tiene el borde claro
        // con el relleno oscuro; el "lleno parpadeando" es rosa claro.
        assert_eq!(px(&icons, 61 + 6, 3)[3], 0, "media derecha del medio corazon");
        assert_eq!(px(&icons, 61 + 1, 3)[3], 255);
        assert!(px(&icons, 25 + 2, 1)[0] > 200, "borde claro del vacio parpadeando");
        assert!(px(&icons, 25 + 4, 5)[0] < 128, "relleno oscuro del vacio parpadeando");
        assert!(px(&icons, 70 + 4, 4)[0] > 200 && px(&icons, 70 + 4, 4)[1] > 140, "lleno parpadeando rosa");

        let (cw, ch, nubes) = generate_nubes_png();
        assert_eq!((cw, ch), (256, 256));
        let alfas: std::collections::HashSet<u8> = nubes.chunks_exact(4).map(|p| p[3]).collect();
        assert_eq!(alfas.len(), 2, "nubes deben ser binarias");
        assert!(alfas.contains(&0) && alfas.contains(&255));
        assert!(nubes.chunks_exact(4).any(|p| p[3] == 255));

        let (rw, rh, lluvia) = generate_lluvia_png();
        assert_eq!((rw, rh), (64, 256));
        assert!(lluvia.chunks_exact(4).any(|p| p[3] > 0));
        assert!(lluvia.chunks_exact(4).any(|p| p[3] == 0));

        let (pw, ph, part) = generate_particulas_png();
        assert_eq!((pw, ph), (128, 128));
        assert!(part.chunks_exact(4).any(|p| p[3] > 0));
        // El tile 16 (gota) ocupa (0..8, 8..16) en la rejilla de 16x16 celdas.
        let i_gota = ((8 + 3) * 128 + 3) * 4;
        assert!(part[i_gota + 3] > 0);
    }

    #[test]
    fn el_atlas_de_reemplazo_tiene_tiles_distintos() {
        let atlas = generate_atlas();
        assert_eq!(atlas.len(), ATLAS_SIZE * ATLAS_SIZE * 4);
        let get = |tile: usize, px: usize, py: usize| -> [u8; 4] {
            let x = (tile % TILES_PER_ROW) * TILE + px;
            let y = (tile / TILES_PER_ROW) * TILE + py;
            let i = (y * ATLAS_SIZE + x) * 4;
            [atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]]
        };
        assert!(get(0, 8, 8)[1] > get(0, 8, 8)[0], "cesped verde");
        assert!(get(18, 8, 8)[0] > 150, "arena clara");
        assert!(get(30, 8, 8)[0] > get(30, 8, 8)[2], "lava roja");
        assert_eq!(get(12, 0, 0)[3], 0, "flor con alfa transparente");
        assert_eq!(get(14, 8, 8)[3] < 255, true, "agua translucida");
        assert_ne!(get(64, 8, 8), get(79, 8, 8), "telas distintas");
        assert_eq!(get(1, 3, 3)[3], 255);
    }

    #[test]
    fn la_barra_tactil_coincide_con_su_dibujo_en_todas_las_escalas() {
        for k in [0.8f32, 1.0, 1.25, 1.5] {
            for (w, h) in [(2400u32, 1080u32), (1920, 1080), (1280, 720)] {
                let s = h as f32 / 240.0;
                let sw = w as f32 * 240.0 / h as f32;
                let rects = barra_rects_k(w, h, k);
                let x0 = sw / 2.0 - 91.0 * k;
                for (i, ((bx, by), (bw, bh))) in rects.iter().enumerate() {
                    // El hueco dibujado empieza en x0 + (1 + 20i)k y mide 20k.
                    let dib_x = (x0 + (1.0 + i as f32 * 20.0) * k) * s;
                    assert!((bx - dib_x).abs() < 0.01, "k={k} i={i} x={bx} dib={dib_x}");
                    assert!((bw - 20.0 * k * s).abs() < 0.01, "k={k} i={i} w={bw}");
                    // La caja del dedo cubre la barra (240-22k..240) y sube
                    // un poco por encima para que sea facil de pulsar.
                    assert!((by - (240.0 - 30.0 * k) * s).abs() < 0.01, "k={k} i={i} y={by}");
                    assert!((bh - 30.0 * k * s).abs() < 0.01, "k={k} i={i} h={bh}");
                    assert!(*by <= (240.0 - 22.0 * k) * s + 0.01);
                }
                for i in 1..9 {
                    assert!(rects[i].0.0 >= rects[i - 1].0.0 + rects[i - 1].1.0 - 0.01, "k={k} i={i}");
                }
                assert!(rects[0].0.0 >= 0.0, "k={k}");
                assert!(rects[8].0.0 + rects[8].1.0 <= w as f32, "k={k}");
            }
        }
    }

    #[test]
    fn escalar_la_gui_no_estira_la_textura_de_corazones_ni_barra() {
        // Un corazon de 9x9 dibujado a 13.5 (k=1.5) debe seguir leyendo 9 px
        // de icons.png, no 13.5.
        let mut out = Vec::new();
        hud_tex_quad(&mut out, 100.0, 200.0, 13.5, 13.5, 52.0, 0.0, 9.0, 9.0, 256.0, 256.0, 533.3333);
        let us: Vec<f32> = out.iter().map(|v| v.uv[0]).collect();
        let vs: Vec<f32> = out.iter().map(|v| v.uv[1]).collect();
        let (umin, umax) = (
            us.iter().cloned().fold(f32::MAX, f32::min),
            us.iter().cloned().fold(f32::MIN, f32::max),
        );
        let (vmin, vmax) = (
            vs.iter().cloned().fold(f32::MAX, f32::min),
            vs.iter().cloned().fold(f32::MIN, f32::max),
        );
        assert!((umax - umin - 9.0 / 256.0).abs() < 1e-5);
        assert!((vmax - vmin - 9.0 / 256.0).abs() < 1e-5);
        assert!((umin - 52.0 / 256.0).abs() < 1e-5);
        // La barra (182x22) a k=1.5 lee 182x22 px de gui.png.
        let mut bar = Vec::new();
        hud_tex_quad(&mut bar, 100.0, 200.0, 273.0, 33.0, 0.0, 0.0, 182.0, 22.0, 256.0, 256.0, 533.3333);
        let umax = bar.iter().map(|v| v.uv[0]).fold(f32::MIN, f32::max);
        let vmax = bar.iter().map(|v| v.uv[1]).fold(f32::MIN, f32::max);
        assert!((umax - 182.0 / 256.0).abs() < 1e-5);
        assert!((vmax - 22.0 / 256.0).abs() < 1e-5);
    }

    #[test]
    fn la_escala_de_la_gui_no_cambia_la_respuesta_del_stick() {
        let base = tactil_geometria_k(2400.0, 1080.0, 1.0);
        for k in [0.8f32, 1.25, 1.5] {
            let g = tactil_geometria_k(2400.0, 1080.0, k);
            assert!((g.stick_respuesta - base.stick_respuesta).abs() < 0.01, "k={k}");
            assert!((g.stick_r - base.stick_r * k).abs() < 0.01, "k={k}");
            for (cx, cy) in [g.stick, g.salto, g.romper, g.colocar] {
                assert!(cx > 0.0 && cx < 2400.0 && cy > 0.0 && cy < 1080.0, "k={k} ({cx},{cy})");
            }
            let r = g.stick_r;
            assert!(g.stick.0 - r >= 0.0 && g.stick.0 + r <= 2400.0, "k={k}");
            assert!(g.stick.1 - r >= 0.0 && g.stick.1 + r <= 1080.0, "k={k}");
            // El mismo desplazamiento desde el centro da la misma velocidad.
            for frac in [-1.0f32, -0.4, 0.25, 0.6] {
                let v1 = (base.stick_respuesta * frac / base.stick_respuesta).clamp(-1.0, 1.0);
                let vk = (g.stick_respuesta * frac / g.stick_respuesta).clamp(-1.0, 1.0);
                assert!((v1 - vk).abs() < 1e-5, "k={k}");
            }
            let teclas = teclas_geometria_k(2400.0, 1080.0, 5, k);
            let teclas_base = teclas_geometria_k(2400.0, 1080.0, 5, 1.0);
            for (t, b) in teclas.iter().zip(teclas_base.iter()) {
                assert!((t.2 - b.2 * k).abs() < 0.01, "k={k}");
                assert!(t.0 - t.2 >= 0.0 && t.0 + t.2 <= 2400.0, "k={k}");
                assert!(t.1 - t.2 >= 0.0 && t.1 + t.2 <= 1080.0, "k={k}");
            }
        }
    }

    #[test]
    fn los_texture_fx_de_agua_y_lava_animan_su_tile() {
        // Agua (b.a.b): azules con alfa variable (146..196) y contador h.
        let mut agua = TexturaAguaFx::new();
        assert_eq!(agua.h, 1, "new() consume un paso");
        let a0 = agua.rgba;
        assert!(a0.chunks_exact(4).all(|p| p[3] >= 146 && p[2] == 255));
        assert!(
            a0.chunks_exact(4).all(|p| p[0] <= 64 && p[1] <= 114),
            "el agua debe ser azul, no naranja"
        );
        let mut cambio_agua = false;
        for _ in 0..10 {
            agua.paso();
            if agua.rgba != a0 {
                cambio_agua = true;
                break;
            }
        }
        assert!(cambio_agua, "el agua debe cambiar por frame");
        assert!(agua.h >= 2);

        // Lava (b.a.a): naranjas opacos (r=155+100a, g=255a^2, b=128a^4).
        let mut lava = TexturaLavaFx::new();
        let l0 = lava.rgba;
        assert!(l0.chunks_exact(4).all(|p| p[3] == 255));
        assert!(l0.chunks_exact(4).any(|p| p[0] == 155 && p[1] == 0));
        assert!(
            l0.chunks_exact(4).all(|p| p[0] >= 155 && p[1] >= p[2]),
            "la lava debe ser naranja, no azul"
        );
        let mut cambio_lava = false;
        for _ in 0..40 {
            lava.paso();
            if lava.rgba != l0 {
                cambio_lava = true;
                break;
            }
        }
        assert!(cambio_lava, "la lava debe cambiar por frame");
    }
}
