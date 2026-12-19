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

// 0.27 SURVIVAL TEST: ids nuevos del jar, que ya no chocan con los del port.
// 42 hierro, 43/44 losas, 45 ladrillos, 46 TNT, 47 libreria y 48 adoquin con
// musgo (el 41, el oro, ya existia como 19 en el port). Se conservan los
// numeros de Java para que el guardado los escriba tal cual.
pub const HIERRO: u8 = 42;
/// 43 es la losa doble (cubo entero) y 44 la losa de media altura; el jar las
/// crea con `new p(43, true)` y `new p(44, false)`.
pub const LOSA: u8 = 43;
pub const LOSA_MITAD: u8 = 44;
pub const LADRILLOS: u8 = 45;
pub const TNT: u8 = 46;
pub const LIBROS: u8 = 47;
pub const ADOQUIN_MUSGO: u8 = 48;
// 0.28 anade la obsidiana (id 49, tile 37): el unico bloque nuevo de la
// familia Late Classic. 0.27 no la tiene.
pub const OBSIDIANA: u8 = 49;

/// 0.0.14a reordeno el atlas: bedrock, agua y lava dejaron de estar en 7/8/9
/// y pasaron a 17, 13 y 30. El resto de bloques que ya existian conservan su
/// tile (cesped 0/2/3, piedra 1, tierra 2, adoquin 16, tablones 4, arbusto 15).
static ATLAS_014: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn usar_atlas_014() {
    ATLAS_014.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// 0.24/0.25 sobre el atlas de 0.0.14a, con dos tiles movidos: el agua esta en
/// el 14 (el 13 es el diente de leon, de ahi la flor) y la lava en el 30. Lo
/// dice el jar: g.java pone W=14 para el agua y 30 para la lava.
static ATLAS_025: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn usar_atlas_025() {
    ATLAS_025.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// 0.0.20a movio el agua del tile 13 al 14: el 13 pasa a ser el diente de
/// leon. Medido en el terrain.png de cada jar (0.0.20a_01 y siguientes):
/// tile 13 = flor amarilla (alfa 31, verde), tile 14 = agua azul translucida.
/// Antes de 0.0.20a el 13 era el agua opaca y el 14 una segunda cara de agua.
static ATLAS_020: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn usar_atlas_020() {
    ATLAS_020.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Vuelve al atlas base antes de aplicar el de una build. Las banderas son
/// globales del proceso y en el telefono se cambia de version sin cerrar la
/// app: sin este reinicio, 0.24 dejaba el agua en el tile 14 en la 0.0.13a
/// siguiente, y la barra ensenaba el bloque equivocado.
pub fn reiniciar_atlas() {
    ATLAS_014.store(false, std::sync::atomic::Ordering::Relaxed);
    ATLAS_025.store(false, std::sync::atomic::Ordering::Relaxed);
    ATLAS_020.store(false, std::sync::atomic::Ordering::Relaxed);
}

fn atlas_020() -> bool {
    ATLAS_020.load(std::sync::atomic::Ordering::Relaxed)
}

fn atlas_014() -> bool {
    ATLAS_014.load(std::sync::atomic::Ordering::Relaxed)
}

fn atlas_025() -> bool {
    ATLAS_025.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn es_liquido(id: u8) -> bool {
    id == AGUA || id == LAVA
}

/// Level.explode del jar solo rompe tiles con `Tile.i()` (ap) verdadero.
/// Los registrados con `ap = false` son piedra, ladrillo, bedrock, las tres
/// menas, oro, hierro, las dos losas, ladrillos, adoquin musgoso y obsidiana.
pub fn rompible_por_explosion(id: u8) -> bool {
    !matches!(
        id,
        AIRE
            | PIEDRA
            | LADRILLO
            | BEDROCK
            | MENA_ORO
            | MENA_HIERRO
            | MENA_CARBON
            | ORO
            | HIERRO
            | LOSA
            | LOSA_MITAD
            | LADRILLOS
            | ADOQUIN_MUSGO
            | OBSIDIANA
    )
}

/// Textura (indice de tile del atlas) de una cara concreta del bloque.
/// Caras como en el original: 0 = abajo, 1 = arriba, 2 = -y, 3 = +y, 4 = -x, 5 = +x.
/// (En nuestro motor: 0 = abajo, 1 = arriba, 2/3 = los dos lados del eje y,
/// 4/5 = los dos lados del eje x.)
pub fn textura(id: u8, cara: usize) -> u32 {
    textura_en_atlas(id, cara, atlas_014(), atlas_025() || atlas_020())
}

/// Igual que `textura`, pero con el atlas elegido por el llamante. Existe para
/// poder probar las dos disposiciones sin depender del estado global.
pub fn textura_con(id: u8, cara: usize, atlas014: bool) -> u32 {
    textura_en_atlas(id, cara, atlas014, false)
}

/// Igual que `textura_con`, con el atlas de 0.24/0.25 (agua en el 14).
pub fn textura_con_025(id: u8, cara: usize) -> u32 {
    textura_en_atlas(id, cara, true, true)
}

/// Tile.h() de 0.25: dureza en ticks (segundos * 20, como `ab = (int)(d*20)`
/// en Tile.a(SoundType, vol, pitch, dureza)). 0 = se rompe al primer clic.
pub fn dureza(id: u8) -> i32 {
    match id {
        ARBUSTO | DENTELEON | ROSA | CHAMPINON_MARRON | CHAMPINON_ROJO => 0,
        HOJAS => 4,
        CRISTAL => 6,
        TIERRA | ARENA => 10,
        CESPED | GRAVA | ESPONJA => 12,
        TELA_BLANCA..=TELA_ROSA => 16,
        PIEDRA => 20,
        LADRILLO | MADERA => 40,
        TRONCO => 50,
        MENA_ORO | MENA_HIERRO | MENA_CARBON | ORO | HIERRO => 60,
        LADRILLOS | LOSA | LOSA_MITAD => 40,
        LIBROS => 30,
        ADOQUIN_MUSGO => 20,
        // k(49,37) hereda la dureza de piedra con 10.0 s (200 ticks).
        OBSIDIANA => 200,
        // j.class no llama a a(SoundType,...): la TNT se rompe al primer golpe
        // y ese golpe es el que enciende la mecha.
        TNT => 0,
        BEDROCK | AGUA | LAVA => 2000,
        _ => 0,
    }
}

pub fn textura_en_atlas(id: u8, cara: usize, atlas014: bool, atlas025: bool) -> u32 {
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
        AGUA => if atlas025 {
            // 0.24/0.25 y 0.0.20a en adelante: el agua vive en el 14.
            14
        } else if atlas014 {
            13
        } else {
            8
        },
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
        // 0.0.19a en adelante: los tiles que anadio el jar en el mismo sitio que
        // hoy (esponja 48, cristal 49; 0.0.20a suma oro 40, telas 64-79, rosa
        // 12, diente de leon 13, seta roja 28 y seta marron 29).
        CRISTAL => 49,
        ESPONJA => 48,
        ORO => 40,
        // Telas: el atlas las pone de la roja a la blanca; nuestros ids van de
        // la blanca a la rosa, asi que se traducen en los dos extremos.
        TELA_BLANCA => 79,
        TELA_GRIS_CLARA => 78,
        TELA_GRIS_OSCURA => 77,
        TELA_ROJA..=TELA_ROSA => 64 + (id - TELA_ROJA) as u32,
        DENTELEON => 13,
        ROSA => 12,
        CHAMPINON_MARRON => 29,
        CHAMPINON_ROJO => 28,
        // d.class de 0.27: el bloque de metal usa la cara de arriba 16 tiles
        // antes y la de abajo 16 despues (hierro 23/39/55).
        HIERRO => match cara {
            1 => 23,
            0 => 55,
            _ => 39,
        },
        LADRILLOS => 7,
        // p.class: las dos losas usan el 6 arriba/abajo y el 5 en los lados.
        LOSA | LOSA_MITAD => match cara {
            0 | 1 => 6,
            _ => 5,
        },
        // j.class: 8 en los lados, 9 arriba y 10 abajo.
        TNT => match cara {
            0 => 10,
            1 => 9,
            _ => 8,
        },
        // m.class: tablones arriba y abajo, libreria en los lados.
        LIBROS => match cara {
            0 | 1 => 4,
            _ => 35,
        },
        ADOQUIN_MUSGO => 36,
        OBSIDIANA => 37,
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
        HIERRO => "Bloque de hierro",
        LOSA => "Losa doble",
        LOSA_MITAD => "Losa",
        LADRILLOS => "Ladrillos",
        TNT => "TNT",
        LIBROS => "Libreria",
        ADOQUIN_MUSGO => "Adoquin musgoso",
        OBSIDIANA => "Obsidiana",
        _ => "Bloque",
    }
}

/// Textura base del tile (`Tile.tex`), la que usa `Tile.destroy` para las
/// particulas. El cesped suelta su lateral (3), no la cara de abajo (2).
/// SoundType del jar: (muestra, volumen base, tono base). `Entity.move` pide
/// `step.` + muestra con `getVolume()*0.75` y `getPitch()`; romper usa
/// `(getVolume()+1)/2` y `getPitch()*0.8`. `getVolume` del jar ya divides por
/// un factor aleatorio y por 2, asi que aqui se guardan los valores del enum.
/// La tela usa la muestra "grass" (su nombre en el jar es "grass"), no un
/// sample de tela; las flores, setas, arbusto, agua y lava son `none`.
pub fn sonido(id: u8) -> (&'static str, f32, f32) {
    match id {
        PIEDRA | LADRILLO | BEDROCK | MENA_ORO | MENA_HIERRO | MENA_CARBON | HIERRO
        | LOSA | LOSA_MITAD | LADRILLOS | ADOQUIN_MUSGO | OBSIDIANA => {
            ("stone", 1.0, 1.0)
        }
        CESPED | TIERRA | HOJAS => ("grass", 0.6, 1.0),
        MADERA | TRONCO | LIBROS => ("wood", 1.0, 1.0),
        GRAVA | ARENA => ("gravel", 1.0, 1.0),
        // Tile$SoundType.metal usa la muestra "stone" con tono 2.0: el oro
        // (x(20,49) de 0.30-s) y el cristal (h(20,49,false)) son metal.
        ORO | CRISTAL => ("stone", 1.0, 2.0),
        TELA_BLANCA | TELA_GRIS_CLARA | TELA_GRIS_OSCURA | TELA_ROJA | TELA_NARANJA
        | TELA_AMARILLA | TELA_CHARTREUSE | TELA_VERDE | TELA_VERDE_PRIMAVERA
        | TELA_CIAN | TELA_CAPRI | TELA_ULTRAMAR | TELA_VIOLETA | TELA_PURPURA
        | TELA_MAGENTA | TELA_ROSA | TNT | ESPONJA => ("grass", 0.7, 1.2),
        _ => ("", 0.0, 0.0),
    }
}

/// Tile$SoundType.getVolume() del jar 0.30-s: el volumen del enum se divide
/// por `random * 0.4 + 1.0` y por 2. El llamante multiplica por 0.75 en los
/// pasos o suma 1 y divide entre 2 al romper/colocar, como el jar.
pub fn volumen_soundtype(volumen: f32, azar: f32) -> f32 {
    volumen / (azar * 0.4 + 1.0) * 0.5
}

/// Tile$SoundType.getPitch(): el tono del enum se divide por
/// `random * 0.2 + 0.9`.
pub fn tono_soundtype(tono: f32, azar: f32) -> f32 {
    tono / (azar * 0.2 + 0.9)
}

pub fn textura_particula(id: u8) -> u32 {
    match id {
        CESPED => 3,
        _ => textura(id, 1),
    }
}

/// `Tile.ab` del jar: textura base del bloque para los items tirados
/// (`Item.initModels`: `a[id] = new a(tile.ab)`). Es la cara lateral
/// `textura(id, 2)` de todos los bloques; las losas (`p`, `super(var1, 6)`)
/// usan 6. Antes los drops usaban `textura_particula` (la cara de arriba) y
/// la TNT salia con la rejilla roja y negra en vez de las letras.
pub fn textura_item(id: u8) -> u32 {
    match id {
        LOSA | LOSA_MITAD => 6,
        _ => textura(id, 2),
    }
}

pub fn solido(id: u8) -> bool {
    // Lo que decide la colision en el jar es `Tile.a(x,y,z)`: la caja entera
    // para todo tile salvo aire, liquidos y plantas (clase l, que devuelve
    // null). Las hojas (clase b) heredan la caja entera y por eso se chocan,
    // aunque no tapen caras; el sapling (clase i, que hereda de l) NO la tiene
    // y se atraviesa. El cristal tambien es solido. Solo flores, setas y
    // saplings se atraviesan.
    id != AIRE && !es_liquido(id) && !es_planta(id) && id != ARBUSTO
}

/// `Level.isSolidTile` del jar (`Tile.c()`): decide si un bloque tapa la cara
/// del vecino. No es la colision: las hojas chocan pero no tapan caras, y el
/// cristal y el sapling tampoco. El jar devuelve false en hojas (clase b),
/// cristal (f), arbusto/plantas (l) y liquidos; el resto, true.
pub fn solido_tile(id: u8) -> bool {
    id != AIRE
        && !es_liquido(id)
        && !es_planta(id)
        && id != HOJAS
        && id != ARBUSTO
        && id != CRISTAL
        && id != LOSA_MITAD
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

/// Altura de la caja del bloque (Tile.render dibuja el cubo con los limites
/// `ag..al`). Todo es 1 salvo la losa de media altura y los liquidos, que en
/// el jar llegan a 0,9 (el agua y la lava dejan 0,1 libre arriba).
pub fn altura(id: u8) -> f32 {
    if id == LOSA_MITAD {
        0.5
    } else if id == AGUA || id == LAVA {
        0.9
    } else {
        1.0
    }
}

/// Paleta de 0.27 SURVIVAL TEST: la de 0.25 mas los bloques que anadio el jar
/// (hierro, las dos losas, ladrillos, TNT, libreria y adoquin con musgo).
pub fn pintable_027(id: u8) -> bool {
    pintable(id)
        || matches!(
            id,
            HIERRO | LOSA | LOSA_MITAD | LADRILLOS | TNT | LIBROS | ADOQUIN_MUSGO
        )
}

/// `Level.growTrees` del jar: en 0.28 el arbusto se seca sin apoyo o a
/// oscuras; 0.29 lo desactiva en creativo (`d/a` pone growTrees = false) y
/// entonces el tile sale antes de comprobar nada. Se fija al arrancar la
/// version, como `tiles::usar_atlas_014`.
static CRECEN_ARBOLES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

pub fn usar_crecimiento_arboles(activo: bool) {
    CRECEN_ARBOLES.store(activo, std::sync::atomic::Ordering::Relaxed);
}

fn crecen_arboles() -> bool {
    CRECEN_ARBOLES.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn bloquea_luz(id: u8) -> bool {
    // Bush y Leaves.blocksLight() devuelven false: dejan pasar la luz. En el
    // Java las hojas son `solid=false` y `blocksLight=false` (clase a.b). El
    // cristal y las plantas tampoco bloquean la luz.
    id != AIRE
        && id != ARBUSTO
        && id != HOJAS
        && id != CRISTAL
        && id != LOSA_MITAD
        && !es_planta(id)
        && !es_liquido(id)
}

/// Factor de luz por cara, igual que Tile.render del original:
/// arriba 1.0, abajo 0.5, los dos lados del eje z 0.8 y los del eje x 0.6.
pub fn factor_cara(cara: usize) -> f32 {
    match cara {
        0 => 0.5,
        1 => 1.0,
        2 | 3 => 0.8,
        _ => 0.6,
    }
}

/// `Level.maybeGrowTree` del jar: comprueba que el arbol quepa (tronco de 4 a
/// 6 bloques), cambia el cesped de abajo por tierra y coloca la copa de hojas
/// y el tronco. Coordenadas del port: x, y horizontal, z vertical.
fn maybe_grow_tree(nivel: &mut crate::legacy::level::Nivel, x: i32, y: i32, z: i32) -> bool {
    let h = nivel.random.next_int(3) + 4;
    let mut ok = true;
    let mut zv = z;
    while zv <= z + 1 + h && ok {
        let rad = if zv == z {
            0
        } else if zv >= z + 1 + h - 2 {
            2
        } else {
            1
        };
        let mut dx = -rad;
        while dx <= rad && ok {
            let mut dy = -rad;
            while dy <= rad && ok {
                let (px, py) = (x + dx, y + dy);
                if px >= 0
                    && py >= 0
                    && zv >= 0
                    && (px as usize) < nivel.ancho
                    && (py as usize) < nivel.alto
                    && (zv as usize) < nivel.fondo
                {
                    if nivel.get(px, py, zv) != AIRE {
                        ok = false;
                    }
                } else {
                    ok = false;
                }
                dy += 1;
            }
            dx += 1;
        }
        zv += 1;
    }
    if !ok {
        return false;
    }
    if nivel.get(x, y, z - 1) != CESPED || z >= nivel.fondo as i32 - h - 1 {
        return false;
    }
    nivel.set(x, y, z - 1, TIERRA);
    let mut zv = z - 3 + h;
    while zv <= z + h {
        let rel = zv - (z + h);
        let rad = 1 - rel / 2;
        let mut dx = -rad;
        while dx <= rad {
            let ox = dx;
            let mut dy = -rad;
            while dy <= rad {
                let oy = dy;
                let mut poner = true;
                if ox.abs() == rad
                    && oy.abs() == rad
                    && (nivel.random.next_int(2) == 0 || rel == 0)
                {
                    poner = false;
                }
                if poner {
                    nivel.set(x + ox, y + oy, zv, HOJAS);
                }
                dy += 1;
            }
            dx += 1;
        }
        zv += 1;
    }
    for k in 0..h {
        nivel.set(x, y, z + k, TRONCO);
    }
    true
}

// Tile.tick de la familia B: solo el cesped y el arbusto lo implementan.
// `random` es el del nivel (java.util.Random) y el orden de las llamadas importa.
pub fn tick(nivel: &mut crate::legacy::level::Nivel, id: u8, x: i32, y: i32, z: i32) {
    match id {
        CESPED => {
            // Tile.q: solo 1 de cada 4 ticks aleatorios hace algo.
            if nivel.random.next_int(4) != 0 {
                return;
            }
            if !nivel.is_lit(x, y, z) {
                nivel.set(x, y, z, TIERRA);
                return;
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
            if !crecen_arboles() {
                return;
            }
            let abajo = nivel.get(x, y, z - 1);
            if !nivel.is_lit(x, y, z) || (abajo != TIERRA && abajo != CESPED) {
                nivel.set(x, y, z, AIRE);
                return;
            }
            // Tile.n: con luz y sobre tierra/hierba, 1 de cada 5 intentos
            // llama a maybeGrowTree; si no cabe, el arbusto se queda.
            if nivel.random.next_int(5) == 0 {
                nivel.set(x, y, z, AIRE);
                if !maybe_grow_tree(nivel, x, y, z) {
                    nivel.set(x, y, z, ARBUSTO);
                }
            }
        }
        // La esponja no tiene tick aleatorio en el jar: se queda puesta.
        // 0.0.20a: las flores solo se marchitan a oscuras y pueden quedarse
        // flotando si se rompe el bloque de abajo, como en el original.
        DENTELEON | ROSA => {
            if !nivel.plantas_no_decauen && !nivel.is_lit(x, y, z) {
                nivel.set(x, y, z, AIRE);
            }
        }
        // 0.0.20a-0.0.23a: las setas exigen tierra o hierba y se marchitan a
        // oscuras. Desde 0.0.24 (Tile.t del jar): se quitan con luz o si el
        // bloque de abajo no es piedra, grava o adoquin (LADRILLO).
        CHAMPINON_MARRON | CHAMPINON_ROJO => {
            let abajo = nivel.get(x, y, z - 1);
            if nivel.plantas_no_decauen {
                if nivel.is_lit(x, y, z)
                    || !matches!(abajo, PIEDRA | GRAVA | LADRILLO)
                {
                    nivel.set(x, y, z, AIRE);
                }
            } else {
                let soporte = nivel.soporte_seta(abajo);
                if !soporte || !nivel.is_lit(x, y, z) {
                    nivel.set(x, y, z, AIRE);
                }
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
    fn las_hojas_chocan_pero_no_tapan_las_caras_y_el_sapling_se_atraviesa() {
        // Tile.a(x,y,z) devuelve la caja entera en las hojas (b): se choca con
        // ellas, pero isSolidTile (c()) es false, asi que no tapan la cara del
        // vecino. El sapling (i -> l) devuelve null en las dos: ni choca ni
        // tapa. blocksLight (b()) es false en ambos.
        assert!(solido(HOJAS));
        assert!(!solido_tile(HOJAS));
        assert!(!solido(ARBUSTO));
        assert!(!solido_tile(ARBUSTO));
        assert!(!bloquea_luz(HOJAS));
        assert!(!bloquea_luz(ARBUSTO));
        // El cristal se choca pero tampoco tapa caras, como `f` en el jar.
        assert!(solido(CRISTAL));
        assert!(!solido_tile(CRISTAL));
        assert!(solido_tile(PIEDRA));
        assert!(!solido(AIRE));
        assert!(!bloquea_luz(AIRE));
        // El agua y la lava de 0.0.12a se atraviesan y dejan pasar la luz.
        assert!(!solido(AGUA));
        assert!(!bloquea_luz(LAVA));
        // Los bloques normales siguen siendo solidos y opacos.
        assert!(solido(PIEDRA));
        assert!(bloquea_luz(PIEDRA));
        assert!(solido(BEDROCK));
        // Flores y setas son las unicas que se atraviesan (clase l).
        assert!(!solido(DENTELEON));
        assert!(!solido(CHAMPINON_ROJO));
    }

    #[test]
    fn las_caras_usan_los_factores_del_jar() {
        // Tile.render: abajo 0,5, arriba 1,0, frente/fondo 0,8 y lados 0,6.
        assert_eq!(factor_cara(0), 0.5);
        assert_eq!(factor_cara(1), 1.0);
        assert_eq!(factor_cara(2), 0.8);
        assert_eq!(factor_cara(3), 0.8);
        assert_eq!(factor_cara(4), 0.6);
        assert_eq!(factor_cara(5), 0.6);
    }

    #[test]
    fn los_bloques_de_019a_y_020a_tienen_sus_tiles_y_propiedades() {
        assert_eq!(textura_con(ESPONJA, 1, true), 48);
        assert_eq!(textura_con(CRISTAL, 1, true), 49);
        assert_eq!(textura_con(ORO, 1, true), 40);
        assert_eq!(textura_con(TELA_ROJA, 1, true), 64);
        assert_eq!(textura_con(TELA_NARANJA, 1, true), 65);
        assert_eq!(textura_con(TELA_AMARILLA, 1, true), 66);
        assert_eq!(textura_con(TELA_CHARTREUSE, 1, true), 67);
        assert_eq!(textura_con(TELA_VERDE, 1, true), 68);
        assert_eq!(textura_con(TELA_VERDE_PRIMAVERA, 1, true), 69);
        assert_eq!(textura_con(TELA_CIAN, 1, true), 70);
        assert_eq!(textura_con(TELA_CAPRI, 1, true), 71);
        assert_eq!(textura_con(TELA_ULTRAMAR, 1, true), 72);
        assert_eq!(textura_con(TELA_VIOLETA, 1, true), 73);
        assert_eq!(textura_con(TELA_PURPURA, 1, true), 74);
        assert_eq!(textura_con(TELA_MAGENTA, 1, true), 75);
        assert_eq!(textura_con(TELA_ROSA, 1, true), 76);
        assert_eq!(textura_con(TELA_GRIS_OSCURA, 1, true), 77);
        assert_eq!(textura_con(TELA_GRIS_CLARA, 1, true), 78);
        assert_eq!(textura_con(TELA_BLANCA, 1, true), 79);
        // Flores y setas: los mismos indices en todas las versiones que las
        // traen, porque son los que usa el terrain.png del jar.
        assert_eq!(textura_con(ROSA, 1, true), 12);
        assert_eq!(textura_con(DENTELEON, 1, true), 13);
        assert_eq!(textura_con(CHAMPINON_ROJO, 1, true), 28);
        assert_eq!(textura_con(CHAMPINON_MARRON, 1, true), 29);
        // El cristal se choca pero deja pasar la luz; las plantas no frenan.
        assert!(solido(CRISTAL));
        assert!(!bloquea_luz(CRISTAL));
        assert!(!solido(DENTELEON));
        assert!(!bloquea_luz(ROSA));
        assert!(pintable(CRISTAL) && pintable(TELA_ROSA) && pintable(CHAMPINON_ROJO));
    }

    #[test]
    fn la_027_anade_hierro_ladrillos_libreria_y_musgo() {
        // d.class: arriba 23, lados 39, abajo 55; ladrillos 7; libreria con
        // tablones 4 arriba/abajo y 35 en los lados; musgo 36.
        assert_eq!(textura_con(HIERRO, 1, true), 23);
        assert_eq!(textura_con(HIERRO, 2, true), 39);
        assert_eq!(textura_con(HIERRO, 0, true), 55);
        assert_eq!(textura_con(LADRILLOS, 1, true), 7);
        assert_eq!(textura_con(LIBROS, 1, true), 4);
        assert_eq!(textura_con(LIBROS, 3, true), 35);
        assert_eq!(textura_con(ADOQUIN_MUSGO, 1, true), 36);
        // Durezas del jar: 3,0 / 2,0 / 1,5 / 1,0 segundos.
        assert_eq!(dureza(HIERRO), 60);
        assert_eq!(dureza(LADRILLOS), 40);
        assert_eq!(dureza(LIBROS), 30);
        assert_eq!(dureza(ADOQUIN_MUSGO), 20);
        assert_eq!(nombre(HIERRO), "Bloque de hierro");
        // No aparecen en la paleta anterior a 0.27.
        assert!(pintable_027(HIERRO) && pintable_027(ADOQUIN_MUSGO));
        assert!(!pintable(HIERRO) && !pintable(ADOQUIN_MUSGO));
        assert!(solido(HIERRO) && bloquea_luz(LIBROS));
        // Losas y TNT: texturas del jar, dureza 2,0 s y media altura solo la 44.
        assert_eq!(textura_con(LOSA, 1, true), 6);
        assert_eq!(textura_con(LOSA, 3, true), 5);
        assert_eq!(textura_con(LOSA_MITAD, 1, true), 6);
        assert_eq!(dureza(LOSA_MITAD), 40);
        assert_eq!(altura(LOSA), 1.0);
        assert_eq!(altura(LOSA_MITAD), 0.5);
        assert_eq!(altura(AGUA), 0.9);
        assert_eq!(altura(LAVA), 0.9);
        assert_eq!(textura_con(TNT, 1, true), 9);
        assert_eq!(textura_con(TNT, 0, true), 10);
        assert_eq!(textura_con(TNT, 2, true), 8);
        assert_eq!(dureza(TNT), 0);
        // La losa de media altura se choca pero deja pasar la luz; la doble no.
        assert!(solido(LOSA_MITAD) && !bloquea_luz(LOSA_MITAD));
        assert!(bloquea_luz(LOSA));
        assert!(pintable_027(LOSA) && pintable_027(TNT));
    }

    #[test]
    fn la_025_mueve_el_agua_al_tile_14() {
        // g.java de 0.25: W = 14 para el agua y 30 para la lava; el 13 es el
        // diente de leon. Con el atlas de 0.0.14a el agua estaba en el 13.
        assert_eq!(textura_con_025(AGUA, 1), 14);
        assert_eq!(textura_con_025(LAVA, 1), 30);
        assert_eq!(textura_con_025(BEDROCK, 1), 17);
        assert_eq!(textura_con(AGUA, 1, true), 13);
        assert_eq!(textura_con(DENTELEON, 1, true), 13);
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

        // 0.0.24+: piedra, adoquin o grava y a oscuras; con luz se quita.
        n.plantas_no_decauen = true;
        n.set(3, 3, 3, TIERRA);
        n.set(3, 3, 4, CHAMPINON_MARRON);
        n.light[3 + 3 * 8] = 8;
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), AIRE, "0.0.24 la quiere en piedra");

        n.set(3, 3, 3, PIEDRA);
        n.set(3, 3, 4, CHAMPINON_MARRON);
        n.light[3 + 3 * 8] = 8;
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), CHAMPINON_MARRON, "0.0.24 la admite en piedra a oscuras");

        // Tile.t del jar 0.30-s: con luz (isLit) se quita aunque el apoyo sea valido.
        n.light[3 + 3 * 8] = 0;
        tick(&mut n, CHAMPINON_MARRON, 3, 3, 4);
        assert_eq!(n.get(3, 3, 4), AIRE, "con luz la seta se quita");

        // Grava y adoquin tambien son apoyos validos (la grava necesita
        // suelo debajo para no caer por asentar()).
        n.set(3, 3, 2, PIEDRA);
        for apoyo in [GRAVA, LADRILLO] {
            n.set(3, 3, 3, apoyo);
            n.set(3, 3, 4, CHAMPINON_ROJO);
            n.light[3 + 3 * 8] = 8;
            tick(&mut n, CHAMPINON_ROJO, 3, 3, 4);
            assert_eq!(n.get(3, 3, 4), CHAMPINON_ROJO);
        }
    }

    #[test]
    fn el_arbusto_crece_con_maybe_grow_tree_del_jar() {
        let mut n = Nivel::nuevo_vacio(3, 16, 16, 32);
        for x in 2..14 {
            for y in 2..14 {
                n.set(x, y, 10, CESPED);
            }
        }
        // Aire libre encima; maybe_grow_tree exige que todo el hueco sea aire.
        assert!(maybe_grow_tree(&mut n, 8, 8, 11));
        assert_eq!(n.get(8, 8, 10), TIERRA, "el cesped bajo el arbol pasa a tierra");
        let tronco = (11..=18).filter(|&z| n.get(8, 8, z) == TRONCO).count();
        assert!(tronco >= 4 && tronco <= 6, "tronco de {tronco} bloques");
        let hojas = n.blocks.iter().filter(|&&id| id == HOJAS).count();
        assert!(hojas > 0, "el arbol debe tener copa de hojas");
    }

    #[test]
    fn el_sonido_sigue_el_soundtype_del_jar() {
        // Tabla de Tile$SoundType de 0.30-s: enum (muestra, volumen, tono).
        assert_eq!(sonido(PIEDRA), ("stone", 1.0, 1.0));
        assert_eq!(sonido(CESPED), ("grass", 0.6, 1.0));
        assert_eq!(sonido(TIERRA), ("grass", 0.6, 1.0));
        assert_eq!(sonido(MADERA), ("wood", 1.0, 1.0));
        assert_eq!(sonido(TRONCO), ("wood", 1.0, 1.0));
        assert_eq!(sonido(ARENA), ("gravel", 1.0, 1.0));
        assert_eq!(sonido(GRAVA), ("gravel", 1.0, 1.0));
        // El cristal y el oro son metal: muestra de piedra con tono 2.0.
        assert_eq!(sonido(CRISTAL), ("stone", 1.0, 2.0));
        assert_eq!(sonido(ORO), ("stone", 1.0, 2.0));
        // La tela, la TNT y la esponja usan cloth ("grass", 0.7, 1.2).
        assert_eq!(sonido(TNT), ("grass", 0.7, 1.2));
        assert_eq!(sonido(ESPONJA), ("grass", 0.7, 1.2));
        assert_eq!(sonido(TELA_ROJA), ("grass", 0.7, 1.2));
        assert_eq!(sonido(AGUA), ("", 0.0, 0.0));
        // Formulas de getVolume/getPitch con los azar del jar.
        assert!((volumen_soundtype(1.0, 0.0) - 0.5).abs() < 1e-6);
        assert!((volumen_soundtype(1.0, 1.0) - 0.5 / 1.4).abs() < 1e-6);
        assert!((tono_soundtype(1.0, 0.0) - 1.0 / 0.9).abs() < 1e-6);
        assert!((tono_soundtype(2.0, 1.0) - 2.0 / 1.1).abs() < 1e-6);
    }

    #[test]
    fn textura_item_es_la_cara_lateral_como_tile_ab() {
        assert_eq!(textura_item(TNT), 8);
        assert_eq!(textura_item(CESPED), 3);
        assert_eq!(textura_item(TRONCO), 20);
        assert_eq!(textura_item(LIBROS), 35);
        assert_eq!(textura_item(ORO), 40);
        assert_eq!(textura_item(HIERRO), 39);
        assert_eq!(textura_item(ADOQUIN_MUSGO), 36);
        assert_eq!(textura_item(OBSIDIANA), 37);
        assert_eq!(textura_item(ARBUSTO), 15);
        assert_eq!(textura_item(DENTELEON), 13);
        assert_eq!(textura_item(ROSA), 12);
        assert_eq!(textura_item(CHAMPINON_MARRON), 29);
        assert_eq!(textura_item(CHAMPINON_ROJO), 28);
        assert_eq!(textura_item(LOSA), 6);
        assert_eq!(textura_item(LOSA_MITAD), 6);
        assert_eq!(textura_item(TELA_BLANCA), 79);
        assert_eq!(textura_item(TELA_ROJA), 64);
        assert_eq!(textura_item(TELA_ROSA), 76);
    }

    #[test]
    fn la_obsidiana_es_el_bloque_49() {
        // k(49,37) de 0.28: textura 37 y la dureza de piedra con 10 s.
        assert_eq!(OBSIDIANA, 49);
        assert_eq!(textura(OBSIDIANA, 2), 37);
        assert_eq!(dureza(OBSIDIANA), 200);
        // 0.27 no la tiene: su paleta no la incluye.
        assert!(!pintable_027(OBSIDIANA));
    }
}
