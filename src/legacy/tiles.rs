// Tiles de la familia rd-160052 / rd-20090515: cada bloque es un id con su
// textura por cara (el cesped usa una distinta arriba, abajo y en los lados),
// y sus propiedades de solidez y de bloqueo de luz.
//
// UV: el original calcula u0 = (tex % 16) / 16 y v0 = (tex / 16) / 16, o sea que
// el atlas es de 16x16 tiles de 16 px (256x256), y suma 0.0624375 (un tile).

pub const AIRE: u8 = 0;
pub const PIEDRA: u8 = 1;
pub const CESPED: u8 = 2;
pub const TIERRA: u8 = 3;
pub const LADRILLO: u8 = 4;
pub const MADERA: u8 = 5;
pub const ARBUSTO: u8 = 6;
// c0.0.12a: la capa que cierra el mundo, el agua y la lava. Los ids 1-6 ya
// existian en c0.0.11a, asi que un mundo viejo se sigue leyendo igual.
pub const BEDROCK: u8 = 7;
pub const AGUA: u8 = 8;
pub const LAVA: u8 = 9;
// c0.0.14a: arena, grava, las tres menas y la madera/hojas de los arboles.
// Los ids 1-9 no cambian para que un mundo viejo se siga leyendo igual; al
// guardar se traducen a los ids de Java (12-18).
pub const ARENA: u8 = 10;
pub const GRAVA: u8 = 11;
pub const MENA_ORO: u8 = 12;
pub const MENA_HIERRO: u8 = 13;
pub const MENA_CARBON: u8 = 14;
pub const TRONCO: u8 = 15;
pub const HOJAS: u8 = 16;

// 0.0.19a: cristal y esponja. 0.0.20a: bloque de oro, las dieciseis telas,
// denteleon, rosa y las dos setas. Los ids nuevos no pisan los antiguos, asi
// que un mundo de 0.0.18a se sigue leyendo igual.
pub const CRISTAL: u8 = 17;
pub const ESPONJA: u8 = 18;
pub const ORO: u8 = 19;
pub const TELA_BLANCA: u8 = 20;
pub const TELA_GRIS_CLARA: u8 = 21;
pub const TELA_GRIS_OSCURA: u8 = 22;
pub const TELA_ROJA: u8 = 23;
pub const TELA_NARANJA: u8 = 24;
pub const TELA_AMARILLA: u8 = 25;
pub const TELA_CHARTREUSE: u8 = 26;
pub const TELA_VERDE: u8 = 27;
pub const TELA_VERDE_PRIMAVERA: u8 = 28;
pub const TELA_CIAN: u8 = 29;
pub const TELA_CAPRI: u8 = 30;
pub const TELA_ULTRAMAR: u8 = 31;
pub const TELA_VIOLETA: u8 = 32;
pub const TELA_PURPURA: u8 = 33;
pub const TELA_MAGENTA: u8 = 34;
pub const TELA_ROSA: u8 = 35;
pub const DENTELEON: u8 = 36;
pub const ROSA: u8 = 37;
pub const CHAMPINON_MARRON: u8 = 38;
pub const CHAMPINON_ROJO: u8 = 39;

/// 0.0.14a reordeno el atlas: bedrock, agua y lava dejaron de estar en 7/8/9
/// y pasaron a 17, 13 y 30. El resto de bloques que ya existian conservan su
/// tile (cesped 0/2/3, piedra 1, tierra 2, adoquin 16, tablones 4, arbusto 15).
static ATLAS_014: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ATLAS_SURVIVAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn usar_atlas_014() {
    ATLAS_014.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// 0.24/0.25 traen en su propio terrain.png las flores y setas originales;
/// no hay que sustituirlas por el pixel art que usan las Classic anteriores.
pub fn usar_atlas_survival(activo: bool) {
    ATLAS_SURVIVAL.store(activo, std::sync::atomic::Ordering::Relaxed);
}

fn atlas_014() -> bool {
    ATLAS_014.load(std::sync::atomic::Ordering::Relaxed)
}

fn atlas_survival() -> bool {
    ATLAS_SURVIVAL.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn es_liquido(id: u8) -> bool {
    id == AGUA || id == LAVA
}

/// Textura (indice de tile del atlas) de una cara concreta del bloque.
/// Caras como en el original: 0 = abajo, 1 = arriba, 2 = -y, 3 = +y, 4 = -x, 5 = +x.
/// (En nuestro motor: 0 = abajo, 1 = arriba, 2/3 = los dos lados del eje y,
/// 4/5 = los dos lados del eje x.)
pub fn textura(id: u8, cara: usize) -> u32 {
    textura_en_atlas(id, cara, atlas_014(), atlas_survival())
}

/// Igual que `textura`, pero con el atlas viejo y sin el de 0.24/0.25. Existe
/// para poder probar las disposiciones sin depender del estado global.
pub fn textura_con(id: u8, cara: usize, atlas014: bool) -> u32 {
    textura_en_atlas(id, cara, atlas014, false)
}

/// Textura con todos los atlas elegidos por el llamante. Las tests la usan
/// para comprobar tanto las Classic como la supervivencia de forma aislada.
pub fn textura_en_atlas(id: u8, cara: usize, atlas014: bool, survival: bool) -> u32 {
    match id {
        PIEDRA => 1,
        CESPED => match cara {
            1 => 0, // arriba: hierba
            0 => 2, // abajo: tierra
            _ => 3, // lados: hierba lateral
        },
        TIERRA => 2,
        LADRILLO => 16,
        MADERA => 4,
        ARBUSTO => 15,
        BEDROCK => if atlas014 { 17 } else { 7 },
        AGUA => if atlas014 { 13 } else { 8 },
        LAVA => if atlas014 { 30 } else { 9 },
        ARENA => 18,
        GRAVA => 19,
        MENA_ORO => 32,
        MENA_HIERRO => 33,
        MENA_CARBON => 34,
        // El tronco usa la cara de arriba/abajo (21, los anillos) y la lateral
        // (20, la corteza), como el tile 17 de Java.
        TRONCO => match cara {
            0 | 1 => 21,
            _ => 20,
        },
        HOJAS => 22,
        // 0.0.19a-0.0.20a: tiles propios en la cuarta y quinta fila del atlas.
        CRISTAL => 64,
        ESPONJA => 65,
        ORO => 66,
        TELA_BLANCA..=TELA_ROSA => 67 + (id - TELA_BLANCA) as u32,
        // En 0.24/0.25 el jar trae rosa (12), diente de leon (13), seta roja
        // (28) y seta marron (29). Las Classic de 0.0.19a-0.0.23a no las
        // tienen, asi que siguen usando los tiles propios 83-86.
        DENTELEON => if survival { 13 } else { 83 },
        ROSA => if survival { 12 } else { 84 },
        CHAMPINON_MARRON => if survival { 29 } else { 85 },
        CHAMPINON_ROJO => if survival { 28 } else { 86 },
        _ => 0,
    }
}

/// Flores y setas: se colocan sobre un bloque, no frenan al jugador y dejan
/// pasar la luz. En 0.0.20a se marchitan a oscuras; en 0.0.24 dejan de hacerlo.
pub fn es_planta(id: u8) -> bool {
    matches!(
        id,
        DENTELEON | ROSA | CHAMPINON_MARRON | CHAMPINON_ROJO
    )
}

/// Nombre que usa el inventario y la barra rapida. Sin acentos: la fuente del
/// jar y la de respaldo no siempre los tienen.
pub fn nombre(id: u8) -> &'static str {
    match id {
        PIEDRA => "Piedra",
        CESPED => "Cesped",
        TIERRA => "Tierra",
        LADRILLO => "Adoquin",
        MADERA => "Madera",
        ARBUSTO => "Arbusto",
        BEDROCK => "Bedrock",
        AGUA => "Agua",
        LAVA => "Lava",
        ARENA => "Arena",
        GRAVA => "Grava",
        MENA_ORO => "Mena de oro",
        MENA_HIERRO => "Mena de hierro",
        MENA_CARBON => "Mena de carbon",
        TRONCO => "Tronco",
        HOJAS => "Hojas",
        CRISTAL => "Cristal",
        ESPONJA => "Esponja",
        ORO => "Bloque de oro",
        TELA_BLANCA => "Tela blanca",
        TELA_GRIS_CLARA => "Tela gris clara",
        TELA_GRIS_OSCURA => "Tela gris osc.",
        TELA_ROJA => "Tela roja",
        TELA_NARANJA => "Tela naranja",
        TELA_AMARILLA => "Tela amarilla",
        TELA_CHARTREUSE => "Tela chart.",
        TELA_VERDE => "Tela verde",
        TELA_VERDE_PRIMAVERA => "Tela v. prim.",
        TELA_CIAN => "Tela cian",
        TELA_CAPRI => "Tela capri",
        TELA_ULTRAMAR => "Tela ultramar",
        TELA_VIOLETA => "Tela violeta",
        TELA_PURPURA => "Tela purpura",
        TELA_MAGENTA => "Tela magenta",
        TELA_ROSA => "Tela rosa",
        DENTELEON => "Diente de leon",
        ROSA => "Rosa",
        CHAMPINON_MARRON => "Seta marron",
        CHAMPINON_ROJO => "Seta roja",
        _ => "Bloque",
    }
}

/// Textura base del tile (`Tile.tex`), la que usa `Tile.destroy` para las
/// particulas. El cesped suelta su lateral (3), no la cara de abajo (2).
pub fn textura_particula(id: u8) -> u32 {
    match id {
        CESPED => 3,
        _ => textura(id, 1),
    }
}

pub fn solido(id: u8) -> bool {
    // Tile.isSolid() es true por defecto, pero Bush, Leaves y las plantas lo
    // sobrescriben a false: se atraviesan y no frenan al jugador. El cristal si
    // es solido: se choca con el aunque se vea a traves.
    id != AIRE && id != ARBUSTO && id != HOJAS && !es_liquido(id) && !es_planta(id)
}

/// Arena y grava caen: en 0.0.14a se asientan de golpe en el fondo de la
/// columna en cuanto se colocan sobre aire.
pub fn cae(id: u8) -> bool {
    id == ARENA || id == GRAVA
}

/// Bloques que el jugador puede elegir con las teclas en 0.0.14a (1-9).
pub fn pintable_014(id: u8) -> bool {
    matches!(
        id,
        PIEDRA | CESPED | TIERRA | LADRILLO | MADERA | ARENA | GRAVA | TRONCO | HOJAS
    )
}

/// Bloques que el jugador puede colocar desde 0.0.19a: la paleta vieja mas
/// cristal, esponja, oro, telas, flores y setas. El agua, la lava y el bedrock
/// no se eligen con las teclas (el bedrock se activa con /solid en 0.0.20a).
pub fn pintable(id: u8) -> bool {
    pintable_014(id)
        || matches!(
            id,
            CRISTAL
                | ESPONJA
                | ORO
                | TELA_BLANCA..=TELA_ROSA
                | DENTELEON
                | ROSA
                | CHAMPINON_MARRON
                | CHAMPINON_ROJO
                | MENA_ORO
                | MENA_HIERRO
                | MENA_CARBON
                | BEDROCK
        )
}

pub fn bloquea_luz(id: u8) -> bool {
    // Bush y Leaves.blocksLight() devuelven false: dejan pasar la luz. En el
    // Java las hojas son `solid=false` y `blocksLight=false` (clase a.b). El
    // cristal y las plantas tampoco bloquean la luz.
    id != AIRE
        && id != ARBUSTO
        && id != HOJAS
        && id != CRISTAL
        && !es_planta(id)
        && !es_liquido(id)
}

/// Factor de luz por cara, igual que Tile.render del original:
/// arriba/abajo 1.0, los dos lados del eje z 0.8 y los del eje x 0.6.
pub fn factor_cara(cara: usize) -> f32 {
    match cara {
        0 | 1 => 1.0,
        2 | 3 => 0.8,
        _ => 0.6,
    }
}

// Tile.tick de la familia B: solo el cesped y el arbusto lo implementan.
// `random` es el del nivel (java.util.Random) y el orden de las llamadas importa.
pub fn tick(nivel: &mut crate::legacy::level::Nivel, id: u8, x: i32, y: i32, z: i32) {
    match id {
        CESPED => {
            if !nivel.is_lit(x, y, z) {
                nivel.set(x, y, z, TIERRA);
            } else {
                for _ in 0..4 {
                    let rx = nivel.random.next_int(3) - 1;
                    let rz = nivel.random.next_int(5) - 3; // vertical
                    let ry = nivel.random.next_int(3) - 1; // profundidad
                    let (xt, zt, yt) = (x + rx, z + rz, y + ry);
                    if nivel.get(xt, yt, zt) == TIERRA && nivel.is_lit(xt, yt, zt) {
                        nivel.set(xt, yt, zt, CESPED);
                    }
                }
            }
        }
        ARBUSTO => {
            let abajo = nivel.get(x, y, z - 1);
            if !nivel.is_lit(x, y, z) || (abajo != TIERRA && abajo != CESPED) {
                nivel.set(x, y, z, AIRE);
            }
        }
        // 0.0.19a: la esponja se seca y desaparece al cabo de un rato.
        ESPONJA => {
            if nivel.random.next_int(4000) == 0 {
                nivel.set(x, y, z, AIRE);
            }
        }
        // 0.0.20a: las flores solo se marchitan a oscuras y pueden quedarse
        // flotando si se rompe el bloque de abajo, como en el original.
        DENTELEON | ROSA => {
            if !nivel.plantas_no_decauen && !nivel.is_lit(x, y, z) {
                nivel.set(x, y, z, AIRE);
            }
        }
        // Las setas, hasta 0.0.24, exigen tierra o hierba. Desde 0.0.24
        // exigen piedra, adoquin o grava y dejan de marchitarse a oscuras.
        CHAMPINON_MARRON | CHAMPINON_ROJO => {
            let abajo = nivel.get(x, y, z - 1);
            let soporte = nivel.soporte_seta(abajo);
            if !soporte || (!nivel.plantas_no_decauen && !nivel.is_lit(x, y, z)) {
                nivel.set(x, y, z, AIRE);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::legacy::level::Nivel;

    #[test]
    fn el_cesped_suelta_particulas_con_su_textura_lateral() {
        assert_eq!(textura_particula(CESPED), 3);
        assert_eq!(textura_particula(PIEDRA), 1);
        assert_eq!(textura_particula(TIERRA), 2);
    }

    #[test]
    fn el_arbusto_se_atraviesa_y_deja_pasar_la_luz() {
        // Bush sobrescribe isSolid() y blocksLight() a false; su getAABB() es
        // null, asi que tampoco genera cajas de colision.
        assert!(!solido(ARBUSTO));
        assert!(!bloquea_luz(ARBUSTO));
        assert!(!solido(AIRE));
        assert!(!bloquea_luz(AIRE));
        // El agua y la lava de 0.0.12a se atraviesan y dejan pasar la luz.
        assert!(!solido(AGUA));
        assert!(!bloquea_luz(LAVA));
        // Los bloques normales siguen siendo solidos y opacos.
        assert!(solido(PIEDRA));
        assert!(bloquea_luz(PIEDRA));
        assert!(solido(BEDROCK));
    }

    #[test]
    fn los_bloques_de_019a_y_020a_tienen_sus_tiles_y_propiedades() {
        assert_eq!(textura_con(CRISTAL, 1, true), 64);
        assert_eq!(textura_con(ESPONJA, 1, true), 65);
        assert_eq!(textura_con(ORO, 1, true), 66);
        assert_eq!(textura_con(TELA_BLANCA, 1, true), 67);
        assert_eq!(textura_con(TELA_ROSA, 1, true), 82);
        assert_eq!(textura_con(DENTELEON, 1, true), 83);
        assert_eq!(textura_con(ROSA, 1, true), 84);
        assert_eq!(textura_con(CHAMPINON_MARRON, 1, true), 85);
        assert_eq!(textura_con(CHAMPINON_ROJO, 1, true), 86);
        // El cristal se choca pero deja pasar la luz; las plantas no frenan.
        assert!(solido(CRISTAL));
        assert!(!bloquea_luz(CRISTAL));
        assert!(!solido(DENTELEON));
        assert!(!bloquea_luz(ROSA));
        assert!(pintable(CRISTAL) && pintable(TELA_ROSA) && pintable(CHAMPINON_ROJO));
    }

    #[test]
    fn la_supervivencia_usa_los_tiles_de_flores_del_jar_024() {
        assert_eq!(textura_en_atlas(ROSA, 1, true, true), 12);
        assert_eq!(textura_en_atlas(DENTELEON, 1, true, true), 13);
        assert_eq!(textura_en_atlas(CHAMPINON_ROJO, 1, true, true), 28);
        assert_eq!(textura_en_atlas(CHAMPINON_MARRON, 1, true, true), 29);
        // Las Classic anteriores conservan su pixel art propio.
        assert_eq!(textura_en_atlas(ROSA, 1, true, false), 84);
        assert_eq!(textura_en_atlas(DENTELEON, 1, true, false), 83);
    }

    #[test]
    fn la_014_tiene_sus_propios_tiles_y_la_grava_cae() {
        // Sin el atlas nuevo, bedrock/agua/lava conservan los indices de
        // 0.0.11a; con el, pasan a los del atlas de 0.0.14a.
        assert_eq!(textura_con(BEDROCK, 1, false), 7);
        assert_eq!(textura_con(AGUA, 1, false), 8);
        assert_eq!(textura_con(LAVA, 1, false), 9);
        assert_eq!(textura_con(BEDROCK, 1, true), 17);
        assert_eq!(textura_con(AGUA, 1, true), 13);
        assert_eq!(textura_con(LAVA, 1, true), 30);
        assert_eq!(textura_con(ARENA, 1, true), 18);
        assert_eq!(textura_con(GRAVA, 1, true), 19);
        assert_eq!(textura_con(MENA_ORO, 1, true), 32);
        assert_eq!(textura_con(MENA_HIERRO, 1, true), 33);
        assert_eq!(textura_con(MENA_CARBON, 1, true), 34);
        assert_eq!(textura_con(TRONCO, 0, true), 21);
        assert_eq!(textura_con(TRONCO, 2, true), 20);
        assert_eq!(textura_con(HOJAS, 1, true), 22);
        assert!(cae(ARENA) && cae(GRAVA) && !cae(PIEDRA));
        assert!(pintable_014(TRONCO) && !pintable_014(AGUA));
    }

    #[test]
    fn las_flores_flotan_y_decauen_a_oscuras_solo_hasta_024() {
        let mut n = Nivel::nuevo_vacio(1, 8, 8, 8);
        // Flor en el aire, sin apoyo, a plena luz.
        n.set(3, 3, 4, DENTELEON);
        n.light[3 + 3 * 8] = 0;
        tick(&mut n, DENTELEON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), DENTELEON, "la flor no debe necesitar apoyo");

        // Hasta 0.0.23a se marchita a oscuras.
        n.light[3 + 3 * 8] = 8;
        tick(&mut n, DENTELEON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), AIRE, "0.0.20a decae a oscuras");

        // 0.0.24 ya no decae.
        n.set(3, 3, 4, DENTELEON);
        n.plantas_no_decauen = true;
        tick(&mut n, DENTELEON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), DENTELEON, "0.0.24 ya no decae");
    }

    #[test]
    fn las_setas_cambian_de_apoyo_en_024() {
        let mut n = Nivel::nuevo_vacio(1, 8, 8, 8);
        n.light[3 + 3 * 8] = 0;

        // 0.0.20a: solo tierra o hierba.
        n.set(3, 3, 3, PIEDRA);
        n.set(3, 3, 4, CHAMPINON_MARRON);
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), AIRE, "0.0.20a no admite setas en piedra");

        n.set(3, 3, 3, TIERRA);
        n.set(3, 3, 4, CHAMPINON_MARRON);
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), CHAMPINON_MARRON, "en tierra si");

        // 0.0.24: piedra, adoquin o grava.
        n.plantas_no_decauen = true;
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), AIRE, "0.0.24 la quiere en piedra");

        n.set(3, 3, 3, PIEDRA);
        n.set(3, 3, 4, CHAMPINON_MARRON);
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), CHAMPINON_MARRON, "0.0.24 la admite en piedra");
    }
}
