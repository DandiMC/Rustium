//! Pieles de respaldo de Rustium.
//!
//! El jugador usa la piel elegida (`RD_SKIN`) o el `char.png` del jar; si no
//! hay ninguna de las dos, cae en el placeholder propio de Rustium
//! (`assets/skins/rustium.png`). Cada mob que se quede sin su PNG del jar recibe
//! una textura de su tipo, nunca la piel del jugador: zombi y esqueleto salen
//! del mismo patron humanoide del placeholder con su paleta, y el resto se
//! dibuja aqui mismo sin depender de ningun recurso de Mojang.

use crate::render::cargar_png_de_bytes;

/// Textura RGBA decodificada, en el mismo formato que las del jar.
pub type Piel = (u32, u32, Vec<u8>);

/// Tamano del trozo de piel de jugador que viaja por la red: 64x64 RGBA,
/// con las capas exteriores (sombrero, chaqueta, mangas y pantalones).
pub const PIEL_RED_ANCHO: u32 = 64;
pub const PIEL_RED_ALTO: u32 = 64;
pub const PIEL_RED_BYTES: usize = (PIEL_RED_ANCHO * PIEL_RED_ALTO * 4) as usize;

/// Formato clasico 64x32 que todavia mandan clientes antiguos.
pub const PIEL_RED_ALTO_LEGADO: u32 = 32;
pub const PIEL_RED_BYTES_LEGADO: usize = (PIEL_RED_ANCHO * PIEL_RED_ALTO_LEGADO * 4) as usize;

/// Normaliza cualquier piel decodificada (64x32 o 64x64) a 64x64 RGBA con el
/// layout moderno. Las zonas de la mitad inferior que falten se rellenan
/// espejando brazo y pierna derechos solo si la izquierda esta transparente.
pub fn piel_normalizada(piel: &Piel) -> Piel {
    let (pw, ph, px) = (piel.0, piel.1, &piel.2);
    let mut out = vec![0u8; PIEL_RED_BYTES];
    let w = pw.min(PIEL_RED_ANCHO);
    let h = ph.min(PIEL_RED_ALTO);
    for y in 0..h {
        for x in 0..w {
            let src = ((y * pw + x) * 4) as usize;
            let dst = ((y * PIEL_RED_ANCHO + x) * 4) as usize;
            out[dst..dst + 4].copy_from_slice(&px[src..src + 4]);
        }
    }
    // La piel del usuario trae left_leg_base/left_arm_base opacas y se
    // conservan; solo las legacy o incompletas reciben el espejo.
    if region_vacia(&out, 16, 48, 16, 16) {
        espejar_region(&mut out, 0, 16, 16, 48);
    }
    if region_vacia(&out, 32, 48, 16, 16) {
        espejar_region(&mut out, 40, 16, 32, 48);
    }
    (PIEL_RED_ANCHO, PIEL_RED_ALTO, out)
}

fn region_vacia(rgba: &[u8], x0: u32, y0: u32, w: u32, h: u32) -> bool {
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let i = ((y * PIEL_RED_ANCHO + x) * 4 + 3) as usize;
            if rgba[i] != 0 {
                return false;
            }
        }
    }
    true
}

fn espejar_region(dst: &mut [u8], src_x: u32, src_y: u32, dst_x: u32, dst_y: u32) {
    for y in 0..16u32 {
        for x in 0..16u32 {
            let s = (((src_y + y) * PIEL_RED_ANCHO + (src_x + x)) * 4) as usize;
            let d = (((dst_y + y) * PIEL_RED_ANCHO + (dst_x + (15 - x))) * 4) as usize;
            let px = [dst[s], dst[s + 1], dst[s + 2], dst[s + 3]];
            dst[d..d + 4].copy_from_slice(&px);
        }
    }
}

/// Devuelve la piel normalizada a 64x64 RGBA lista para viajar por la red.
pub fn piel_a_red(piel: &Piel) -> Vec<u8> {
    piel_normalizada(piel).2
}

/// Vuelve a montar una `Piel` desde los bytes RGBA que llegan por red: acepta
/// el tamano actual 64x64 y el clasico 64x32, que se expande a 64x64.
pub fn piel_desde_red(rgba: Vec<u8>) -> Option<Piel> {
    if rgba.len() == PIEL_RED_BYTES {
        return Some((PIEL_RED_ANCHO, PIEL_RED_ALTO, rgba));
    }
    if rgba.len() == PIEL_RED_BYTES_LEGADO {
        let legado = (PIEL_RED_ANCHO, PIEL_RED_ALTO_LEGADO, rgba);
        return Some(piel_normalizada(&legado));
    }
    None
}

/// Placeholder original de Rustium (64x32, formato clasico). Va dentro del
/// binario: no se copia ni se descarga ningun recurso de Mojang.
pub const PIEL_RUSTIUM: &[u8] = include_bytes!("../../assets/skins/rustium.png");

// Paleta del logo de Rustium. El placeholder solo usa estos colores planos,
// asi que los tintes de zombi y esqueleto pueden recolorearlos sin ambiguedad.
const ROSA: [u8; 3] = [255, 61, 146];
const ROSA_CLARO: [u8; 3] = [255, 96, 170];
const ROSA_PALO: [u8; 3] = [255, 150, 200];
const BLANCO: [u8; 3] = [255, 247, 251];
const CIRUELA: [u8; 3] = [112, 20, 70];
const VINO: [u8; 3] = [58, 8, 38];
const PIEL_CLARA: [u8; 3] = [255, 228, 238];
const PIEL_SOMBRA: [u8; 3] = [235, 183, 205];

const PALETA_RUSTIUM: [[u8; 3]; 8] = [
    ROSA, ROSA_CLARO, ROSA_PALO, BLANCO, CIRUELA, VINO, PIEL_CLARA, PIEL_SOMBRA,
];

// Mismo dibujo que el placeholder, con la paleta de cada humanoide: piel verde
// y pantalon morado para el zombi; hueso gris para el esqueleto. La R del pecho
// y de la espalda sigue leyendose en los dos.
const PALETA_ZOMBI: [[u8; 3]; 8] = [
    [54, 107, 46],
    [94, 156, 75],
    [143, 199, 122],
    [205, 232, 181],
    [70, 60, 156],
    [43, 36, 100],
    [130, 181, 107],
    [97, 143, 78],
];

const PALETA_ESQUELETO: [[u8; 3]; 8] = [
    [138, 138, 138],
    [166, 166, 166],
    [196, 196, 196],
    [236, 236, 236],
    [92, 92, 92],
    [58, 58, 58],
    [224, 224, 224],
    [184, 184, 184],
];

/// Placeholder original de Rustium: capucha y chaqueta rosa, placa blanca con
/// una R rosa en el pecho (y otra en la espalda), pantalon ciruela y botas
/// oscuras con suela rosa. No usa nada de Steve ni de Alex.
pub fn placeholder_rustium() -> Piel {
    cargar_png_de_bytes(PIEL_RUSTIUM).expect("assets/skins/rustium.png debe ser un PNG valido")
}

/// Textura de respaldo del jugador cuando no hay jar ni skin elegida.
pub fn piel_jugador_respaldo() -> Piel {
    placeholder_rustium()
}

fn hsl_a_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [
        ((r + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((g + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((b + m).clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// Paleta estable a partir del id: mismo jugador, misma piel en todos los
/// clientes y partidas, sin depender de `RD_SKIN` ni del `char.png`.
fn paleta_jugador(id: u32) -> [[u8; 3]; 8] {
    let h = mezcla(id, 0x51ED, 0xA11CE);
    let h1 = (h % 360) as f32;
    let h2 = (h1 + 120.0 + ((h >> 9) % 120) as f32) % 360.0;
    let sat = 0.55 + ((h >> 17) % 25) as f32 / 100.0;
    let sat_piel = 0.35 + ((h >> 23) % 20) as f32 / 100.0;
    [
        hsl_a_rgb(h1, sat, 0.55),
        hsl_a_rgb(h1, sat, 0.65),
        hsl_a_rgb(h1, sat * 0.7, 0.78),
        hsl_a_rgb(h1, 0.25, 0.94),
        hsl_a_rgb(h2, sat * 0.8, 0.34),
        hsl_a_rgb(h2, sat * 0.8, 0.20),
        hsl_a_rgb(h1 + 20.0, sat_piel, 0.86),
        hsl_a_rgb(h1 + 20.0, sat_piel, 0.72),
    ]
}

/// Piel determinista por id de jugador: placeholder Rustium recoloreado con
/// una paleta derivada del id. Evita que todos los jugadores sin skin custom
/// (incluidos bots y movil) se vean como el mismo Steve.
pub fn piel_jugador_por_id(id: u32) -> Piel {
    recolorear(&placeholder_rustium(), &paleta_jugador(id))
}

/// Humanoide sin textura en el jar: variante zombi del placeholder.
pub fn piel_zombi_respaldo() -> Piel {
    recolorear(&placeholder_rustium(), &PALETA_ZOMBI)
}

/// Humanoide sin textura en el jar: variante esqueleto del placeholder.
pub fn piel_esqueleto_respaldo() -> Piel {
    recolorear(&placeholder_rustium(), &PALETA_ESQUELETO)
}

fn recolorear(piel: &Piel, paleta: &[[u8; 3]; 8]) -> Piel {
    let mut rgba = piel.2.clone();
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let color = [px[0], px[1], px[2]];
        if let Some(i) = PALETA_RUSTIUM.iter().position(|c| *c == color) {
            let nuevo = paleta[i];
            px[0] = nuevo[0];
            px[1] = nuevo[1];
            px[2] = nuevo[2];
        }
    }
    (piel.0, piel.1, rgba)
}

fn pixel(rgba: &mut [u8], x: u32, y: u32, color: [u8; 3]) {
    if x >= 64 || y >= 32 {
        return;
    }
    let i = ((y * 64 + x) * 4) as usize;
    rgba[i] = color[0];
    rgba[i + 1] = color[1];
    rgba[i + 2] = color[2];
    rgba[i + 3] = 255;
}

fn mezcla(x: u32, y: u32, semilla: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8da6_b343)
        ^ y.wrapping_mul(0xd816_3841)
        ^ semilla.wrapping_mul(0xcb1a_b1df);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h
}

fn lienzo_ruido(colores: &[[u8; 3]], semilla: u32) -> Piel {
    let mut rgba = vec![0u8; 64 * 32 * 4];
    for y in 0..32u32 {
        for x in 0..64u32 {
            let c = colores[(mezcla(x, y, semilla) as usize) % colores.len()];
            pixel(&mut rgba, x, y, c);
        }
    }
    (64, 32, rgba)
}

/// Creeper de respaldo: verde moteado con la cara de ojos y boca negros en el
/// frontal de la cabeza (8,8)-(16,16), como la UV del modelo del jar.
pub fn piel_creeper_respaldo() -> Piel {
    let verdes = [
        [47, 125, 43],
        [79, 175, 63],
        [106, 201, 84],
        [138, 219, 99],
        [196, 242, 154],
    ];
    let (w, h, mut rgba) = lienzo_ruido(&verdes, 0xC0FFEE);
    let cara = [
        "........",
        "........",
        ".KK..KK.",
        ".KK..KK.",
        "...KK...",
        "..KKKK..",
        "..KKKK..",
        "..K..K..",
    ];
    for (j, fila) in cara.iter().enumerate() {
        for (i, ch) in fila.bytes().enumerate() {
            if ch == b'K' {
                pixel(&mut rgba, 8 + i as u32, 8 + j as u32, [16, 22, 14]);
            }
        }
    }
    (w, h, rgba)
}

/// Cerdo de respaldo: rosa moteado, ojos blancos y negros y hocico claro con
/// dos fosas nasales en la cara (8,8)-(16,16).
pub fn piel_cerdo_respaldo() -> Piel {
    let rosas = [
        [236, 154, 151],
        [240, 168, 165],
        [222, 132, 130],
        [247, 180, 176],
        [228, 143, 142],
    ];
    let (w, h, mut rgba) = lienzo_ruido(&rosas, 0xCE2D0);
    // Ojos en la fila 3 de la cara: negro, blanco, blanco, negro.
    pixel(&mut rgba, 8, 11, [20, 12, 12]);
    pixel(&mut rgba, 9, 11, [250, 250, 250]);
    pixel(&mut rgba, 14, 11, [250, 250, 250]);
    pixel(&mut rgba, 15, 11, [20, 12, 12]);
    // Hocico claro (filas 4-6, columnas 2-5) y fosas nasales.
    for y in 12..15 {
        for x in 10..14 {
            pixel(&mut rgba, x, y, [242, 190, 192]);
        }
    }
    pixel(&mut rgba, 10, 13, [145, 75, 74]);
    pixel(&mut rgba, 13, 13, [145, 75, 74]);
    (w, h, rgba)
}

/// Arana de respaldo: cuerpo oscuro moteado y ojos rojos en la cara frontal
/// de la cabeza, que en el modelo esta en (40,12)-(48,20).
pub fn piel_arana_respaldo() -> Piel {
    let tonos = [
        [38, 34, 30],
        [48, 42, 37],
        [30, 27, 24],
        [58, 51, 44],
        [43, 38, 32],
    ];
    let (w, h, mut rgba) = lienzo_ruido(&tonos, 0xA9A9);
    let ojos = [
        (2, 2, [160, 22, 20]),
        (5, 2, [160, 22, 20]),
        (1, 3, [220, 32, 28]),
        (2, 3, [220, 32, 28]),
        (4, 3, [220, 32, 28]),
        (5, 3, [220, 32, 28]),
        (3, 4, [24, 20, 18]),
        (4, 4, [24, 20, 18]),
        (2, 5, [24, 20, 18]),
        (5, 5, [24, 20, 18]),
    ];
    for (dx, dy, c) in ojos {
        pixel(&mut rgba, 40 + dx, 12 + dy, c);
    }
    (w, h, rgba)
}

/// Oveja de respaldo: lana clara moteada, cara tostada de 6x6 en (8,8) con
/// ojos blancos y negros, y hocico rosa.
pub fn piel_oveja_respaldo() -> Piel {
    let lana = [
        [236, 236, 236],
        [222, 222, 222],
        [245, 245, 245],
        [214, 214, 214],
    ];
    let (w, h, mut rgba) = lienzo_ruido(&lana, 0x0E4A);
    let tostado = [176, 146, 122];
    let tostado_oscuro = [162, 132, 108];
    for y in 0..6u32 {
        for x in 0..6u32 {
            let c = if (x + y) % 3 == 0 { tostado_oscuro } else { tostado };
            pixel(&mut rgba, 8 + x, 8 + y, c);
        }
    }
    // La fila superior de la cabeza es lana.
    for x in 0..6u32 {
        pixel(&mut rgba, 8 + x, 8, [220, 220, 220]);
    }
    // Ojos: negro, blanco, blanco, negro.
    pixel(&mut rgba, 8, 10, [12, 10, 10]);
    pixel(&mut rgba, 9, 10, [250, 250, 250]);
    pixel(&mut rgba, 12, 10, [250, 250, 250]);
    pixel(&mut rgba, 13, 10, [12, 10, 10]);
    // Hocico rosa de 2x2.
    for y in 12..14u32 {
        for x in 10..12u32 {
            pixel(&mut rgba, x, y, [255, 181, 181]);
        }
    }
    pixel(&mut rgba, 10, 13, [218, 157, 157]);
    pixel(&mut rgba, 11, 13, [218, 157, 157]);
    (w, h, rgba)
}

/// Lana de la oveja de respaldo: ruido blanco y gris claro.
pub fn piel_lana_oveja_respaldo() -> Piel {
    let tonos = [
        [255, 255, 255],
        [242, 242, 242],
        [228, 228, 228],
        [250, 250, 250],
        [214, 214, 214],
    ];
    lienzo_ruido(&tonos, 0x5EE9)
}

/// Armadura de respaldo (`armor/plate.png`): acero moteado con remaches
/// claros, para que el casco o el peto de un zombi nunca salgan con la piel
/// del jugador cuando falta el PNG del jar.
pub fn piel_armadura_respaldo() -> Piel {
    let acero = [
        [150, 154, 162],
        [126, 130, 138],
        [176, 180, 188],
        [102, 106, 114],
        [196, 200, 208],
    ];
    let (w, h, mut rgba) = lienzo_ruido(&acero, 0xA4A0);
    for y in 0..32u32 {
        for x in 0..64u32 {
            if x % 8 == 0 || y % 6 == 0 {
                pixel(&mut rgba, x, y, [88, 92, 100]);
            } else if x % 8 == 2 && y % 6 == 2 {
                pixel(&mut rgba, x, y, [224, 228, 234]);
            }
        }
    }
    (w, h, rgba)
}

/// Respaldo por nombre de textura del jar. `char.png` es el jugador; cada
/// mob tiene la suya y no se reutiliza la piel del jugador para ninguno.
pub fn piel_mob_respaldo(nombre: &str) -> Option<Piel> {
    match nombre {
        "char.png" => Some(piel_jugador_respaldo()),
        "mob/zombie.png" => Some(piel_zombi_respaldo()),
        "mob/skeleton.png" => Some(piel_esqueleto_respaldo()),
        "mob/creeper.png" => Some(piel_creeper_respaldo()),
        "mob/pig.png" => Some(piel_cerdo_respaldo()),
        "mob/spider.png" => Some(piel_arana_respaldo()),
        "mob/sheep.png" => Some(piel_oveja_respaldo()),
        "mob/sheep_fur.png" => Some(piel_lana_oveja_respaldo()),
        "armor/plate.png" => Some(piel_armadura_respaldo()),
        _ => None,
    }
}

/// Arma la tira horizontal de pieles (un trozo de 64x64 por nombre).
///
/// El indice 0 es el jugador: `propia` (RD_SKIN) manda; si no hay, se usa la
/// textura que devuelva `pedir` (el jar) y, si tampoco esta, el placeholder
/// Rustium. Para los mobs solo cuenta `pedir`; si falta su textura se usa el
/// respaldo de SU tipo. La skin del jugador nunca se copia a un mob.
pub fn construir_tira(
    nombres: &[&str],
    propia: Option<Piel>,
    pedir: &dyn Fn(&str) -> Option<Piel>,
) -> (u32, Vec<u8>) {
    let mut pieles: Vec<Option<Piel>> = Vec::with_capacity(nombres.len());
    for (i, nombre) in nombres.iter().enumerate() {
        let piel = if i == 0 {
            propia
                .clone()
                .or_else(|| pedir(nombre))
                .or_else(|| piel_mob_respaldo(nombre))
        } else {
            pedir(nombre).or_else(|| piel_mob_respaldo(nombre))
        };
        pieles.push(piel);
    }
    construir_tira_de_pieles(&pieles)
}

/// Arma la tira horizontal a partir de una textura ya resuelta por trozo
/// (64x64 normalizado cada una). Un `None` deja ese trozo en transparente.
pub fn construir_tira_de_pieles(pieles: &[Option<Piel>]) -> (u32, Vec<u8>) {
    let ancho = 64 * pieles.len() as u32;
    let mut tira = vec![0u8; (ancho * 64 * 4) as usize];
    for (i, piel) in pieles.iter().enumerate() {
        let Some(piel) = piel else { continue };
        let norm = piel_normalizada(piel);
        for y in 0..64u32 {
            let src = (y * 64 * 4) as usize;
            let dst = ((y * ancho + i as u32 * 64) * 4) as usize;
            tira[dst..dst + 64 * 4].copy_from_slice(&norm.2[src..src + 64 * 4]);
        }
    }
    (ancho, tira)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOMBRES_030S: [&str; 9] = [
        "char.png",
        "mob/zombie.png",
        "mob/skeleton.png",
        "mob/creeper.png",
        "mob/pig.png",
        "mob/spider.png",
        "mob/sheep.png",
        "mob/sheep_fur.png",
        "armor/plate.png",
    ];

    fn color(piel: &Piel, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * piel.0 + x) * 4) as usize;
        [piel.2[i], piel.2[i + 1], piel.2[i + 2], piel.2[i + 3]]
    }

    fn trozo(tira: &[u8], ancho: u32, i: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u32 {
            let ini = ((y * ancho + i * 64) * 4) as usize;
            out.extend_from_slice(&tira[ini..ini + 64 * 4]);
        }
        out
    }

    fn solida(c: [u8; 3]) -> Piel {
        let mut rgba = Vec::with_capacity(64 * 64 * 4);
        for _ in 0..64 * 64 {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        (64, 64, rgba)
    }

    fn es_de_un_solo_color(trozo: &[u8], c: [u8; 3]) -> bool {
        trozo.chunks_exact(4).all(|p| p == [c[0], c[1], c[2], 255])
    }

    #[test]
    fn el_placeholder_rustium_es_original_y_valido_para_humanoides() {
        let p = placeholder_rustium();
        assert_eq!((p.0, p.1), (64, 32));
        assert_eq!(p.2.len(), 64 * 32 * 4);
        // Colores del logo en capucha, cara, placa blanca y R del pecho.
        assert_eq!(color(&p, 8, 8), [ROSA[0], ROSA[1], ROSA[2], 255]);
        assert_eq!(color(&p, 9, 10), [PIEL_CLARA[0], PIEL_CLARA[1], PIEL_CLARA[2], 255]);
        assert_eq!(color(&p, 21, 22), [BLANCO[0], BLANCO[1], BLANCO[2], 255]);
        assert_eq!(color(&p, 22, 23), [ROSA[0], ROSA[1], ROSA[2], 255]);
        // El hueco interior de la R es blanco: no es un bloque rosa macizo.
        assert_eq!(color(&p, 24, 24), [BLANCO[0], BLANCO[1], BLANCO[2], 255]);
        // R blanca en la espalda de la capucha (24,8)-(32,16).
        assert_eq!(color(&p, 26, 10), [BLANCO[0], BLANCO[1], BLANCO[2], 255]);
        // Las caras que usan las cajas del modelo humanoide (cabeza, cuerpo,
        // brazos y piernas) estan opacas.
        for (rx, ry, rw, rh) in [
            (8u32, 0u32, 16u32, 8u32),
            (0, 8, 32, 8),
            (20, 16, 16, 4),
            (16, 20, 24, 12),
            (44, 16, 8, 4),
            (40, 20, 16, 12),
            (4, 16, 8, 4),
            (0, 20, 16, 12),
        ] {
            for y in ry..ry + rh {
                for x in rx..rx + rw {
                    let i = ((y * 64 + x) * 4 + 3) as usize;
                    assert_eq!(p.2[i], 255, "alfa 0 en ({x},{y})");
                }
            }
        }
        // Las zonas que ningun modelo muestrea quedan transparentes.
        assert_eq!(color(&p, 0, 0)[3], 0);
    }

    #[test]
    fn sin_jar_ni_skin_el_jugador_usa_el_placeholder_y_cada_mob_el_suyo() {
        let placeholder = piel_normalizada(&placeholder_rustium());
        let (ancho, tira) = construir_tira(&NOMBRES_030S, None, &|_| None);
        assert_eq!(ancho, 64 * NOMBRES_030S.len() as u32);
        assert_eq!(tira.len(), ancho as usize * 64 * 4);
        assert_eq!(trozo(&tira, ancho, 0), placeholder.2);

        let mut vistos: Vec<(usize, Vec<u8>)> = Vec::new();
        for i in 1..NOMBRES_030S.len() {
            let t = trozo(&tira, ancho, i as u32);
            assert_ne!(t, placeholder.2, "{} usa el placeholder del jugador", NOMBRES_030S[i]);
            assert!(t.chunks_exact(4).any(|p| p[3] == 255), "{} salio transparente", NOMBRES_030S[i]);
            for (j, otro) in &vistos {
                assert_ne!(&t, otro, "{} repite la textura de {}", NOMBRES_030S[i], NOMBRES_030S[*j]);
            }
            vistos.push((i, t));
        }
        // Cada tipo tiene su color de referencia.
        let zombi = trozo(&tira, ancho, 1);
        assert_eq!(&zombi[((10 * 64 + 9) * 4) as usize..][..4], &[130, 181, 107, 255]);
        let esqueleto = trozo(&tira, ancho, 2);
        assert_eq!(&esqueleto[((10 * 64 + 9) * 4) as usize..][..3], &PALETA_ESQUELETO[6]);
        let creeper = trozo(&tira, ancho, 3);
        assert_eq!(&creeper[((10 * 64 + 9) * 4) as usize..][..4], &[16, 22, 14, 255]);
        assert!(creeper[1] > creeper[0] && creeper[1] > creeper[2], "creeper no es verde");
        let cerdo = trozo(&tira, ancho, 4);
        assert_eq!(&cerdo[((11 * 64 + 8) * 4) as usize..][..4], &[20, 12, 12, 255]);
        assert!(cerdo[1] > cerdo[2], "cerdo no es rosado");
        let arana = trozo(&tira, ancho, 5);
        assert_eq!(&arana[((15 * 64 + 41) * 4) as usize..][..4], &[220, 32, 28, 255]);
        let oveja = trozo(&tira, ancho, 6);
        assert_eq!(&oveja[((10 * 64 + 8) * 4) as usize..][..4], &[12, 10, 10, 255]);
        assert_eq!(&oveja[((12 * 64 + 10) * 4) as usize..][..4], &[255, 181, 181, 255]);
        let lana = trozo(&tira, ancho, 7);
        assert!(lana[..64 * 32 * 4]
            .chunks_exact(4)
            .all(|p| p[0] >= 214 && p[1] >= 214 && p[2] >= 214 && p[3] == 255));
        let armadura = trozo(&tira, ancho, 8);
        assert!(armadura[..64 * 32 * 4]
            .chunks_exact(4)
            .all(|p| p[0] >= 88 && p[0] <= 224 && p[3] == 255));
    }

    #[test]
    fn la_skin_elegida_del_jugador_no_llega_a_ningun_mob() {
        let cyan = [0, 220, 240];
        let propia = solida(cyan);
        let (ancho, tira) = construir_tira(&NOMBRES_030S, Some(propia.clone()), &|_| None);
        assert_eq!(trozo(&tira, ancho, 0), piel_normalizada(&propia).2);
        for i in 1..NOMBRES_030S.len() {
            let t = trozo(&tira, ancho, i as u32);
            assert_ne!(t, piel_normalizada(&propia).2, "{} recibio la skin del jugador", NOMBRES_030S[i]);
            assert!(!es_de_un_solo_color(&t, cyan), "{} copio la skin del jugador", NOMBRES_030S[i]);
        }
    }

    #[test]
    fn si_falta_una_textura_del_jar_solo_ese_mob_usa_su_respaldo() {
        let colores = [
            ("char.png", [10, 20, 30]),
            ("mob/zombie.png", [30, 40, 50]),
            ("mob/skeleton.png", [60, 70, 80]),
            ("mob/creeper.png", [90, 100, 110]),
            ("mob/pig.png", [120, 130, 140]),
            ("mob/spider.png", [150, 160, 170]),
            ("mob/sheep.png", [180, 190, 200]),
            ("mob/sheep_fur.png", [210, 220, 230]),
            ("armor/plate.png", [240, 10, 20]),
        ];
        // Faltan el creeper y la armadura; el resto si esta en el "jar".
        let pedir = |nombre: &str| -> Option<Piel> {
            if nombre == "mob/creeper.png" || nombre == "armor/plate.png" {
                return None;
            }
            colores
                .iter()
                .find(|(n, _)| *n == nombre)
                .map(|(_, c)| solida(*c))
        };
        let (ancho, tira) = construir_tira(&NOMBRES_030S, None, &pedir);
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 0), [10, 20, 30]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 1), [30, 40, 50]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 2), [60, 70, 80]));
        let creeper = trozo(&tira, ancho, 3);
        assert_eq!(&creeper[((10 * 64 + 9) * 4) as usize..][..4], &[16, 22, 14, 255]);
        assert!(creeper[1] > creeper[0] && creeper[1] > creeper[2]);
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 4), [120, 130, 140]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 5), [150, 160, 170]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 6), [180, 190, 200]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 7), [210, 220, 230]));
        let armadura = trozo(&tira, ancho, 8);
        assert!(armadura[..64 * 32 * 4]
            .chunks_exact(4)
            .all(|p| p[0] >= 88 && p[0] <= 224 && p[3] == 255));
        assert!(!armadura[..64 * 32 * 4]
            .chunks_exact(4)
            .any(|p| p == [240, 10, 20, 255]));
    }

    #[test]
    fn sin_char_en_el_jar_el_jugador_usa_el_placeholder_y_los_mobs_sus_texturas() {
        let pedir = |nombre: &str| -> Option<Piel> {
            if nombre == "char.png" {
                None
            } else {
                Some(solida([40, 50, 60]))
            }
        };
        let (ancho, tira) = construir_tira(&NOMBRES_030S, None, &pedir);
        assert_eq!(trozo(&tira, ancho, 0), piel_normalizada(&placeholder_rustium()).2);
        for i in 1..NOMBRES_030S.len() {
            assert!(
                es_de_un_solo_color(&trozo(&tira, ancho, i as u32), [40, 50, 60]),
                "{} no uso su textura del jar",
                NOMBRES_030S[i]
            );
        }
    }

    #[test]
    fn la_piel_de_red_es_64x64_y_acepta_el_legado_64x32() {
        // Una piel 64x64 conserva su mitad inferior y sus capas al viajar.
        let mut px = vec![0u8; 64 * 64 * 4];
        px[((8 * 64 + 8) * 4)..((8 * 64 + 8) * 4 + 4)].copy_from_slice(&[9, 8, 7, 255]);
        // Capa del sombrero (32,0) y pierna izquierda (16,48) opacas.
        px[((0 * 64 + 40) * 4)..((0 * 64 + 40) * 4 + 4)].copy_from_slice(&[1, 2, 3, 200]);
        px[((48 * 64 + 20) * 4)..((48 * 64 + 20) * 4 + 4)].copy_from_slice(&[4, 5, 6, 255]);
        let piel64 = (64, 64, px);
        let red = piel_a_red(&piel64);
        assert_eq!(red.len(), PIEL_RED_BYTES);
        assert_eq!(&red[((8 * 64 + 8) * 4)..][..4], &[9, 8, 7, 255]);
        assert_eq!(&red[((0 * 64 + 40) * 4)..][..4], &[1, 2, 3, 200]);
        assert_eq!(&red[((48 * 64 + 20) * 4)..][..4], &[4, 5, 6, 255]);
        assert_eq!(piel_desde_red(red).map(|p| (p.0, p.1)), Some((64, 64)));
        assert!(piel_desde_red(vec![0; 10]).is_none());

        // Un 64x32 legacy se expande a 64x64 espejando brazo y pierna.
        let mut legado = vec![0u8; 64 * 32 * 4];
        // Pierna derecha (0,16) y brazo derecho (40,16), con marcas asimetricas.
        legado[((16 * 64 + 0) * 4)..((16 * 64 + 0) * 4 + 4)].copy_from_slice(&[10, 20, 30, 255]);
        legado[((16 * 64 + 15) * 4)..((16 * 64 + 15) * 4 + 4)].copy_from_slice(&[40, 50, 60, 255]);
        legado[((16 * 64 + 40) * 4)..((16 * 64 + 40) * 4 + 4)].copy_from_slice(&[70, 80, 90, 255]);
        let expandida = piel_desde_red(legado).expect("64x32 aceptado");
        assert_eq!((expandida.0, expandida.1), (64, 64));
        // La pierna izquierda (16,48) es el espejo horizontal de la derecha.
        assert_eq!(color(&expandida, 16 + 15, 48), [10, 20, 30, 255]);
        assert_eq!(color(&expandida, 16 + 0, 48), [40, 50, 60, 255]);
        // El brazo izquierdo (32,48) es el espejo horizontal del derecho.
        assert_eq!(color(&expandida, 32 + 15, 48), [70, 80, 90, 255]);

        // Si la piel 64x64 ya trae la izquierda pintada, NO se pisa.
        let mut completa = vec![0u8; 64 * 64 * 4];
        completa[((16 * 64 + 0) * 4)..((16 * 64 + 0) * 4 + 4)].copy_from_slice(&[10, 20, 30, 255]);
        completa[((48 * 64 + 20) * 4)..((48 * 64 + 20) * 4 + 4)].copy_from_slice(&[99, 98, 97, 255]);
        completa[((16 * 64 + 45) * 4)..((16 * 64 + 45) * 4 + 4)].copy_from_slice(&[1, 1, 1, 255]);
        completa[((48 * 64 + 40) * 4)..((48 * 64 + 40) * 4 + 4)].copy_from_slice(&[2, 2, 2, 255]);
        let norm = piel_normalizada(&(64, 64, completa));
        assert_eq!(color(&norm, 20, 48), [99, 98, 97, 255]);
        assert_eq!(color(&norm, 40, 48), [2, 2, 2, 255]);
        assert_eq!(color(&norm, 16 + 15, 48), [0, 0, 0, 0]);

        // La tira base resuelve jugador y mobs; los trozos extra van detras y
        // no pisan a los mobs.
        let mut partes: Vec<Option<Piel>> = vec![
            Some(solida([1, 2, 3])),
            Some(solida([4, 5, 6])),
            Some(solida([7, 8, 9])),
        ];
        partes.push(Some(solida([20, 21, 22])));
        partes.push(Some(solida([30, 31, 32])));
        let (ancho, tira) = construir_tira_de_pieles(&partes);
        assert_eq!(ancho, 64 * 5);
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 0), [1, 2, 3]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 1), [4, 5, 6]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 2), [7, 8, 9]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 3), [20, 21, 22]));
        assert!(es_de_un_solo_color(&trozo(&tira, ancho, 4), [30, 31, 32]));
    }

    #[test]
    fn la_piel_por_id_es_estable_y_distinta_entre_jugadores() {
        let a = piel_jugador_por_id(7);
        let b = piel_jugador_por_id(7);
        let c = piel_jugador_por_id(42);
        assert_eq!(a, b, "el mismo id debe dar siempre la misma piel");
        assert_ne!(a.2, c.2, "ids distintos deben verse distintos");
        assert_ne!(a.2, placeholder_rustium().2);
        assert!((64, 32) == (a.0, a.1));
        assert_eq!(a.2.len(), 64 * 32 * 4);
        // Siguen siendo humanoides validos: las caras opacas del modelo.
        for (rx, ry, rw, rh) in [(8u32, 0u32, 16, 8), (0, 8, 32, 8), (16, 20, 24, 12)] {
            for y in ry..ry + rh {
                for x in rx..rx + rw {
                    let i = ((y * 64 + x) * 4 + 3) as usize;
                    assert_eq!(a.2[i], 255, "alfa 0 en ({x},{y})");
                }
            }
        }
    }
}
