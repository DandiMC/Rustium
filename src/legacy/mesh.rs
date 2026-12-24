// Malla de un chunk para la familia B.
//
// A diferencia de rd-132211, aqui la luz no se muestrea: cada cara lleva solo su
// factor fijo (1.0 arriba/abajo, 0.8 profundidad, 0.6 lateral) y se dibuja si el
// vecino no es solido, repartida en las dos pasadas de `Tile.render`:
// capa 0 = caras que dan a aire iluminado, capa 1 = caras que dan a aire a
// oscuras (bajo un techo o dentro de una cueva). El original dibuja la capa 1
// con niebla exponencial densa y casi negra.
//
// Las esquinas y las UV son las de `Tile.renderFace`, cara por cara, en el mismo
// orden (importa: es lo que hace que la hierba salga con el fleco arriba).

use super::level::Nivel;
use super::tiles;
use crate::render::Vertex;
use std::sync::atomic::{AtomicBool, Ordering};

pub const CHUNK: usize = 16;

// 0.0.15a ilumino la lava: sus caras se dibujan mas claras.
static LAVA_BRIGHT: AtomicBool = AtomicBool::new(false);
// Hasta 0.0.14a las superficies de agua/lava no recibian sombra; 0.0.14a_08
// las estreno. El pase oscuro se salta cuando esta desactivado.
static LIQUID_SHADOWS: AtomicBool = AtomicBool::new(true);
// 0.24-0.30: la luz de Classic tiene dos niveles y `Tile.render` multiplica
// cada cara por `Level.getBrightness`: 1.0 con cielo y 0.6 si el bloque de
// encima la deja a oscuras (bajo un techo, un arco, una cueva). El port manda
// esas caras a la capa 1, que en esta familia va sin niebla oscura, asi que sin
// este 0.6 el suelo bajo un techo o un arco salia tan claro como el de fuera.
static LUZ_CLASICA: AtomicBool = AtomicBool::new(false);

pub fn usar_luz_clasica(v: bool) {
    LUZ_CLASICA.store(v, Ordering::Relaxed);
}

pub fn usar_lava_brillante(v: bool) {
    LAVA_BRIGHT.store(v, Ordering::Relaxed);
}

pub fn usar_sombras_liquidos(v: bool) {
    LIQUID_SHADOWS.store(v, Ordering::Relaxed);
}

// (vecino dx, dy=profundidad, dz=vertical, cara, esquinas [(x, z, y, u, v)])
const CARAS: [(i32, i32, i32, usize, [[f32; 5]; 4]); 6] = [
    // cara 0: abajo (y-1 en el Java)
    (0, 0, -1, 0, [
        [0.0, 0.0, 1.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 1.0, 0.0],
        [1.0, 0.0, 1.0, 1.0, 1.0],
    ]),
    // cara 1: arriba
    (0, 0, 1, 1, [
        [1.0, 1.0, 1.0, 1.0, 1.0],
        [1.0, 1.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 1.0, 0.0, 1.0],
    ]),
    // cara 2: fondo (z-1 en el Java = nuestro y-1)
    (0, -1, 0, 2, [
        [0.0, 1.0, 0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, 1.0, 1.0],
    ]),
    // cara 3: frente
    (0, 1, 0, 3, [
        [0.0, 1.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0, 1.0],
        [1.0, 0.0, 1.0, 1.0, 1.0],
        [1.0, 1.0, 1.0, 1.0, 0.0],
    ]),
    // cara 4: x-1
    (-1, 0, 0, 4, [
        [0.0, 1.0, 1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0, 1.0],
    ]),
    // cara 5: x+1
    (1, 0, 0, 5, [
        [1.0, 0.0, 1.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0, 1.0],
        [1.0, 1.0, 0.0, 1.0, 0.0],
        [1.0, 1.0, 1.0, 0.0, 0.0],
    ]),
];

/// Los dos planos cruzados del arbusto, tal cual los emite `Bush.render`: giros
/// de 45 y 135 grados, centro del bloque, de suelo a techo, textura 15 y blanco
/// (sin sombra). Devuelve 8 vertices: 4 por plano; el original los emite dos
/// veces, uno por sentido, porque hay back-face culling.
///
/// Ojo con los ejes: `Bush.render` usa (x, altura, fondo), pero aqui `x` e `y`
/// son horizontales (y = fondo) y `z` es la altura. El vertice se guarda como
/// [x, z, y], igual que las caras de `construir`.
pub fn arbusto(x: f32, y: f32, z: f32) -> [([f32; 3], [f32; 2]); 8] {
    cruz(x, y, z, 15)
}

/// Misma cruz que el arbusto, pero con el tile que se le pase. La usan las
/// flores y las setas de 0.0.20a, que tambien son dos planos con alfa.
pub fn cruz(x: f32, y: f32, z: f32, tex: u32) -> [([f32; 3], [f32; 2]); 8] {
    let u0 = (tex % 16) as f32 / 16.0;
    let v0 = (tex / 16) as f32 / 16.0;
    let duv = 0.0624375f32;
    let mut out = [([0.0f32; 3], [0.0f32; 2]); 8];
    for r in 0..2usize {
        let a = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
        let xa = a.sin() * 0.5;
        let ya = a.cos() * 0.5;
        let (x0, x1) = (x + 0.5 - xa, x + 0.5 + xa);
        let (y0, y1) = (y + 0.5 - ya, y + 0.5 + ya);
        let (z0, z1) = (z, z + 1.0);
        let quad = [
            ([x0, z1, y0], [u0 + duv, v0]),
            ([x1, z1, y1], [u0, v0]),
            ([x1, z0, y1], [u0, v0 + duv]),
            ([x0, z0, y0], [u0 + duv, v0 + duv]),
        ];
        for (i, v) in quad.iter().enumerate() {
            out[r * 4 + i] = *v;
        }
    }
    out
}

/// Un bloque que necesita alpha-test en el shader (hojas, arbusto y plantas):
/// va en la malla recortada con el pipeline que hace discard.
pub fn es_recorte(id: u8) -> bool {
    id == tiles::HOJAS || id == tiles::ARBUSTO || tiles::es_planta(id)
}

/// Mallas de un chunk separadas por pipeline, cada una en sus dos capas de luz:
/// opaca (sin alpha-test), recorte (alpha-test) y liquido/cristal (blending).
pub struct MallasChunk {
    pub opaco: [(Vec<Vertex>, Vec<u32>); 2],
    pub recorte: [(Vec<Vertex>, Vec<u32>); 2],
    pub liquido: [(Vec<Vertex>, Vec<u32>); 2],
}

struct Acumulador {
    v: [Vec<Vertex>; 2],
    i: [Vec<u32>; 2],
}

impl Acumulador {
    fn nuevo() -> Self {
        Self {
            v: [Vec::new(), Vec::new()],
            i: [Vec::new(), Vec::new()],
        }
    }
}

/// Recorre el chunk una sola vez y reparte cada cara a su malla y su capa:
/// antes se hacian cuatro pasadas completas por chunk (dos capas y dos
/// categorias) y cada cambio de bloque pagaba las cuatro.
pub fn construir_todo(nivel: &Nivel, cx: usize, cy: usize) -> MallasChunk {
    let mut cats = [Acumulador::nuevo(), Acumulador::nuevo(), Acumulador::nuevo()];
    let x0 = cx * CHUNK;
    let y0 = cy * CHUNK;
    for x in x0..(x0 + CHUNK).min(nivel.ancho) {
        for y in y0..(y0 + CHUNK).min(nivel.alto) {
            for z in 0..nivel.fondo {
                let id = nivel.get(x as i32, y as i32, z as i32);
                if id == tiles::AIRE {
                    continue;
                }
                let transparente = tiles::es_liquido(id) || id == tiles::CRISTAL;
                if !transparente && (id == tiles::ARBUSTO || tiles::es_planta(id)) {
                    // Bush.render elige capa con su propio isLit; sus dos planos van
                    // y vuelven (culling) y la textura tiene alfa que el shader corta.
                    // Las flores y setas usan la misma cruz con su propio tile.
                    let capa = if nivel.is_lit(x as i32, y as i32, z as i32) {
                        0
                    } else {
                        1
                    };
                    let tex = if id == tiles::ARBUSTO {
                        15
                    } else {
                        tiles::textura(id, 1)
                    };
                    let verts = &mut cats[1].v[capa];
                    let idx = &mut cats[1].i[capa];
                    let base = verts.len() as u32;
                    for (pos, uv) in cruz(x as f32, y as f32, z as f32, tex) {
                        verts.push(Vertex { pos, uv, shade: 1.0 });
                    }
                    for q in 0..2u32 {
                        let b = base + q * 4;
                        idx.extend_from_slice(&[
                            b, b + 1, b + 2, b, b + 2, b + 3,
                            b + 2, b + 1, b, b + 3, b + 2, b,
                        ]);
                    }
                    continue;
                }
                let cat = if transparente {
                    2
                } else if es_recorte(id) {
                    1
                } else {
                    0
                };
                // 0.27: las losas dibujan su cubo con la altura de su caja, como
                // `Tile.render` (que usa ah/ak) y recortan la UV de los lados.
                let alto = tiles::altura(id);
                for (dx, dy, dz, cara, esquinas) in CARAS.iter() {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    let nz = z as i32 + dz;
                    if nivel.is_solid_tile(nx, ny, nz) {
                        let alto_vecino = tiles::altura(nivel.get(nx, ny, nz));
                        let oculta = match *cara {
                            // La cara de arriba solo queda tapada si esta a 1,0.
                            1 => alto >= 1.0,
                            // La de abajo siempre apoya en el bloque de abajo.
                            0 => true,
                            // Un lado queda tapado si el vecino es igual de alto
                            // o mas: la losa no dibuja su lado dentro del cubo
                            // (evita z-fighting) y el cubo si dibuja la mitad
                            // que asoma por encima de la losa. Un liquido nunca
                            // asoma dentro de un solido: su caja de 0,9 queda
                            // tapada por completo.
                            _ if tiles::es_liquido(id) => true,
                            _ => alto_vecino >= alto,
                        };
                        if oculta {
                            continue;
                        }
                    }
                    // Dos bloques del mismo liquido no dibujan la cara que los
                    // separa; si no, el oceano seria una pila de paredes azules.
                    if transparente && nivel.get(nx, ny, nz) == id {
                        continue;
                    }
                    // shouldRenderFace del original: `!isSolid && isLit ^ layer == 1`.
                    // En 0.0.14a base los liquidos se dibujan siempre iluminados;
                    // 0.0.14a_08 estreno la sombra sobre el agua y la lava.
                    let lit = if tiles::es_liquido(id) && !LIQUID_SHADOWS.load(Ordering::Relaxed) {
                        true
                    } else {
                        nivel.is_lit(nx, ny, nz)
                    };
                    let capa = if lit { 0 } else { 1 };
                    let tex = tiles::textura(id, *cara);
                    let u0 = (tex % 16) as f32 / 16.0;
                    let v0 = (tex / 16) as f32 / 16.0;
                    let duv = 0.0624375f32;
                    let factor = tiles::factor_cara(*cara);
                    let factor = if id == tiles::LAVA && LAVA_BRIGHT.load(Ordering::Relaxed) {
                        factor * 1.25
                    } else {
                        factor
                    };
                    // getBrightness del jar: 0.6 para lo que esta sin luz.
                    let factor = if !lit && LUZ_CLASICA.load(Ordering::Relaxed) {
                        factor * 0.6
                    } else {
                        factor
                    };
                    let verts = &mut cats[cat].v[capa];
                    let idx = &mut cats[cat].i[capa];
                    let base = verts.len() as u32;
                    for e in esquinas.iter() {
                        // En los lados la UV baja solo la parte de textura que
                        // ocupa la caja (0,5 en la losa); arriba/abajo, entera.
                        let vv = if *cara >= 2 { e[4] * alto } else { e[4] };
                        verts.push(Vertex {
                            pos: [
                                x as f32 + e[0],
                                z as f32 + e[1] * alto,
                                y as f32 + e[2],
                            ],
                            uv: [u0 + e[3] * duv, v0 + vv * duv],
                            shade: factor,
                        });
                    }
                    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                }
            }
        }
    }
    let [op, re, li] = cats;
    let convertir = |c: Acumulador| -> [(Vec<Vertex>, Vec<u32>); 2] {
        let [v0, v1] = c.v;
        let [i0, i1] = c.i;
        [(v0, i0), (v1, i1)]
    };
    MallasChunk {
        opaco: convertir(op),
        recorte: convertir(re),
        liquido: convertir(li),
    }
}

fn fusionar(
    a: (Vec<Vertex>, Vec<u32>),
    b: (Vec<Vertex>, Vec<u32>),
) -> (Vec<Vertex>, Vec<u32>) {
    let (mut va, mut ia) = a;
    let (vb, ib) = b;
    let base = va.len() as u32;
    va.extend_from_slice(&vb);
    ia.extend(ib.into_iter().map(|i| i + base));
    (va, ia)
}

/// Malla unica con todas las caras solidas (opacas y recortadas) de una capa.
/// Se conserva para el arnes y los motores antiguos.
pub fn construir(nivel: &Nivel, cx: usize, cy: usize, capa: u8) -> (Vec<Vertex>, Vec<u32>) {
    let m = construir_todo(nivel, cx, cy);
    let mut op = m.opaco;
    let mut re = m.recorte;
    let c = capa as usize & 1;
    fusionar(
        std::mem::take(&mut op[c]),
        std::mem::take(&mut re[c]),
    )
}

/// Malla solo con las caras de agua/lava/cristal. Va en un pase aparte con
/// blending, porque en c0.0.12a los dos liquidos son transparentes.
pub fn construir_liquidos(nivel: &Nivel, cx: usize, cy: usize, capa: u8) -> (Vec<Vertex>, Vec<u32>) {
    let m = construir_todo(nivel, cx, cy);
    let [l0, l1] = m.liquido;
    if capa == 0 { l0 } else { l1 }
}

// ---------------------------------------------------------------- borde 0.25
// LevelRenderer del jar dibuja fuera del mundo un plano de roca a la altura
// del suelo, paredes de roca en los cuatro bordes y un plano de agua 0.1
// bloques por debajo del nivel del mar. Sin esto el borde se veia como vacio.

fn quad_borde(
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u32>,
    p: [[f32; 3]; 4],
    uv: [(f32, f32); 4],
    shade: f32,
) {
    // El renderer del borde usa una textura de 16x16 con sampler Repeat y
    // recibe UV en bloques (0..128), no en fracciones del atlas. Asi la roca y
    // el agua repiten una vez por bloque como rock.png/water.png en el jar.
    let base = verts.len() as u32;
    for i in 0..4 {
        verts.push(Vertex {
            pos: p[i],
            uv: [uv[i].0, uv[i].1],
            shade,
        });
    }
    // Las paredes se ven desde dentro: se emiten las dos orientaciones para
    // que el back-face culling deje la cara correcta en cada lado.
    idx.extend_from_slice(&[
        base, base + 1, base + 2, base, base + 2, base + 3,
        base, base + 2, base + 1, base, base + 3, base + 2,
    ]);
}

/// Plano de roca exterior y paredes de los cuatro bordes.
pub fn borde_025(nivel: &Nivel) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    let w = nivel.ancho as f32;
    let h = nivel.alto as f32;
    let agua = nivel.fondo as f32 * 0.5;
    let suelo = agua - 2.0;
    // El jar usa quads de 128 (n4 = min(128, ancho, fondo)), no de 16: con
    // 16 el borde añadia ~74.000 quads a cada frame. El interior va a y=0 y
    // queda tapado por el terreno.
    const BORDE: f32 = 128.0;
    let mut x = -2048.0f32;
    while x < w + 2048.0 {
        let mut z = -2048.0f32;
        while z < h + 2048.0 {
            let dentro = x >= 0.0 && z >= 0.0 && x < w && z < h;
            if !dentro {
                quad_borde(
                    &mut verts,
                    &mut idx,
                    [[x, suelo, z + BORDE], [x + BORDE, suelo, z + BORDE], [x + BORDE, suelo, z], [x, suelo, z]],
                    [(0.0, BORDE), (BORDE, BORDE), (BORDE, 0.0), (0.0, 0.0)],
                    0.5,
                );
            }
            z += BORDE;
        }
        x += BORDE;
    }
    // Paredes: x=0/x=w y z=0/z=h, de y=0 al suelo.
    let mut a = 0.0f32;
    while a < w {
        let b = (a + BORDE).min(w);
        quad_borde(
            &mut verts,
            &mut idx,
            [[a, 0.0, 0.0], [b, 0.0, 0.0], [b, suelo, 0.0], [a, suelo, 0.0]],
            [(0.0, 0.0), (BORDE, 0.0), (BORDE, suelo), (0.0, suelo)],
            0.8,
        );
        quad_borde(
            &mut verts,
            &mut idx,
            [[b, 0.0, h], [a, 0.0, h], [a, suelo, h], [b, suelo, h]],
            [(0.0, 0.0), (BORDE, 0.0), (BORDE, suelo), (0.0, suelo)],
            0.8,
        );
        a += BORDE;
    }
    let mut a = 0.0f32;
    while a < h {
        let b = (a + BORDE).min(h);
        quad_borde(
            &mut verts,
            &mut idx,
            [[0.0, 0.0, a], [0.0, 0.0, b], [0.0, suelo, b], [0.0, suelo, a]],
            [(0.0, 0.0), (BORDE, 0.0), (BORDE, suelo), (0.0, suelo)],
            0.6,
        );
        quad_borde(
            &mut verts,
            &mut idx,
            [[w, 0.0, b], [w, 0.0, a], [w, suelo, a], [w, suelo, b]],
            [(0.0, 0.0), (BORDE, 0.0), (BORDE, suelo), (0.0, suelo)],
            0.6,
        );
        a += BORDE;
    }
    (verts, idx)
}

/// Plano de agua exterior en getWaterLevel() - 0.1.
pub fn borde_agua_025(nivel: &Nivel) -> (Vec<Vertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut idx = Vec::new();
    let w = nivel.ancho as f32;
    let h = nivel.alto as f32;
    let y = nivel.fondo as f32 * 0.5 - 0.1;
    // Mismo paso de 128 que el plano de roca, como el jar.
    const BORDE: f32 = 128.0;
    let mut x = -2048.0f32;
    while x < w + 2048.0 {
        let mut z = -2048.0f32;
        while z < h + 2048.0 {
            let dentro = x >= 0.0 && z >= 0.0 && x < w && z < h;
            if !dentro {
                quad_borde(
                    &mut verts,
                    &mut idx,
                    [[x, y, z + BORDE], [x + BORDE, y, z + BORDE], [x + BORDE, y, z], [x, y, z]],
                    [(0.0, BORDE), (BORDE, BORDE), (BORDE, 0.0), (0.0, 0.0)],
                    1.0,
                );
            }
            z += BORDE;
        }
        x += BORDE;
    }
    (verts, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_borde_de_025_usa_los_quads_de_128_del_jar() {
        let n = Nivel::nuevo_vacio(0, 256, 256, 64);
        let (verts, _) = borde_025(&n);
        // Plano exterior 34x34 menos el hueco del mundo, mas las paredes.
        // Con paso 16 salian ~74.000 quads; con 128, ~1.160.
        assert!(verts.len() / 4 < 2_000, "{} quads", verts.len() / 4);
        // La textura del borde es 16x16 con Repeat: las UV van en bloques y
        // deben llegar a 128, no quedarse en el 0..1 de un tile del atlas.
        assert!(verts.iter().any(|v| v.uv[0] >= 128.0));
        assert!(verts.iter().all(|v| (0.0..=128.0).contains(&v.uv[0])));
        let (agua, _) = borde_agua_025(&n);
        assert!(agua.iter().any(|v| v.uv[1] >= 128.0));
    }

    #[test]
    fn el_cristal_va_en_la_malla_transparente_y_no_dibuja_caras_entre_cristales() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        n.blocks[0] = tiles::CRISTAL;
        n.light[0] = 0;
        let (_, opacos) = construir(&n, 0, 0, 0);
        let (_, transparentes) = construir_liquidos(&n, 0, 0, 0);
        assert!(opacos.is_empty());
        // Seis caras hacia el aire iluminado del borde del mapa.
        assert_eq!(transparentes.len(), 36);
    }

    #[test]
    fn los_liquidos_van_en_la_malla_de_liquidos() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        n.blocks[0] = tiles::AGUA;
        n.light[0] = 2;
        let (_, opacos) = construir(&n, 0, 0, 0);
        let (_, liquidos) = construir_liquidos(&n, 0, 0, 0);
        assert!(opacos.is_empty());
        assert!(!liquidos.is_empty());
    }

    #[test]
    fn el_agua_mide_0_9_y_no_dibuja_caras_dentro_de_la_piedra() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        // En z=1 para que la cara de abajo tambien de a aire.
        n.set(0, 0, 1, tiles::AGUA);
        n.set(1, 0, 1, tiles::PIEDRA); // pegado al lado +x
        n.light[0] = 0;
        n.light[1] = 0;
        let (verts, indices) = construir_liquidos(&n, 0, 0, 0);
        let max_z = verts.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max);
        assert!((max_z - 1.9).abs() < 1e-5, "max_z={max_z}");
        // Cinco caras: la del lado +x queda tapada por la piedra.
        assert_eq!(indices.len(), 5 * 6);
    }

    #[test]
    fn la_capa_1_dibuja_las_caras_que_dan_a_aire_a_oscuras() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        // Piedra en (0,0,0) con la columna a oscuras desde z=1: la cara de
        // arriba da a aire sin luz (solo capa 1); las otras cinco dan a aire
        // iluminado (capa 0, incluidos los bordes del mapa).
        n.blocks[0] = tiles::PIEDRA;
        n.light[0] = 2;
        let (_, i0) = construir(&n, 0, 0, 0);
        let (_, i1) = construir(&n, 0, 0, 1);
        assert_eq!(i0.len(), 5 * 6);
        assert_eq!(i1.len(), 6);
    }

    #[test]
    fn la_losa_de_027_dibuja_medio_cubo_y_recorta_la_uv() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        n.blocks[0] = tiles::LOSA_MITAD;
        n.light[0] = 0;
        let (verts, indices) = construir(&n, 0, 0, 0);
        assert!(!verts.is_empty());
        // La caja llega a 0,5: ninguna cara sube mas.
        let max_z = verts.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max);
        assert!((max_z - 0.5).abs() < 1e-5, "max_z={max_z}");
        // Los lados usan medio tile de alto (0,0312) y arriba/abajo el tile
        // entero (0,0624). El vertice 0 es de la cara de abajo.
        assert!((verts[0].uv[1] - 0.0624375).abs() < 1e-6);
        assert!(verts.iter().any(|v| (v.uv[1] - 0.03121875).abs() < 1e-6));
        assert_eq!(indices.len() % 6, 0);
    }

    #[test]
    fn la_losa_no_dibuja_su_lado_dentro_de_un_cubo() {
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        n.blocks[0] = tiles::LOSA_MITAD;
        n.blocks[1] = tiles::PIEDRA; // (1, 0, 0)
        n.light[0] = 0;
        n.light[1] = 0;
        let (_, indices) = construir(&n, 0, 0, 0);
        // Losa: 5 caras (su lado +x queda dentro del cubo). Piedra: 6 caras
        // (su lado -x si asoma por encima de la losa).
        assert_eq!(indices.len(), 11 * 6);
    }

    #[test]
    fn las_hojas_dibujan_las_caras_entre_ellas() {
        // El jar devuelve isSolidTile=false en hojas: dos hojas pegadas no se
        // tapan. Se comprueban las 12 caras (6 por hoja), no las 10 que
        // saldrian si el culling las tratase como piedra.
        let mut n = Nivel::nuevo_vacio(0, 256, 256, 64);
        n.blocks[0] = tiles::HOJAS;
        n.blocks[1] = tiles::HOJAS; // (1, 0, 0)
        n.light[0] = 15;
        n.light[1] = 15;
        let (_, i0) = construir(&n, 0, 0, 0);
        let (_, i1) = construir(&n, 0, 0, 1);
        assert_eq!(i0.len() + i1.len(), 12 * 6);
    }

    #[test]
    fn el_arbusto_son_dos_planos_cruzados() {
        let v = arbusto(10.0, 20.0, 30.0);
        let d = std::f32::consts::FRAC_1_SQRT_2 * 0.5;
        // Primer plano a 45 grados: vertical de z=30 a z=31, diagonal por el
        // centro del bloque en x=10.5 y fondo=20.5.
        assert!((v[0].0[0] - (10.5 - d)).abs() < 1e-5);
        assert!((v[0].0[1] - 31.0).abs() < 1e-5);
        assert!((v[0].0[2] - (20.5 - d)).abs() < 1e-5);
        assert!((v[2].0[1] - 30.0).abs() < 1e-5);
        // UV: tile 15, u de 0.9375 a 0.9999375, v de 0 a 0.0624375
        assert!((v[0].1[0] - 0.9999375).abs() < 1e-6);
        assert!((v[0].1[1] - 0.0).abs() < 1e-6);
        assert!((v[2].1[1] - 0.0624375).abs() < 1e-6);
        // Segundo plano, a 135 grados: el mismo cuadrado cruzado
        assert!((v[4].0[2] - (20.5 + d)).abs() < 1e-5);
        assert!((v[6].0[2] - (20.5 - d)).abs() < 1e-5);
    }
}
