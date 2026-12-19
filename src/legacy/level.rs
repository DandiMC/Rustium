// Level de la familia rd-160052 / rd-20090515 y de Classic: mundo de ids de
// tile con profundidades de luz por columna. Los ejes del port son x e y
// horizontales (y = fondo) y z arriba; el array va indexado
// (z * alto + y) * ancho + x, igual que el original
// ((y * height + z) * width + x con y = vertical, z = fondo).
//
// Hasta 0.0.12a_03 el level.dat era solo el array de bloques comprimido con
// gzip. Desde 0.0.13a lleva una cabecera con nombre, autor, fecha y dimensiones;
// 0.0.13a-dev usa un mundo plano de 32x512x64. El port acepta los dos formatos.

use super::noisemap;
use super::perlin;
use super::tiles;
use crate::world::BlockBox;
use std::collections::HashSet;
use std::io;
use std::path::Path;

/// Dimensiones por defecto de Classic (x, fondo horizontal, altura).
pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 256;
pub const DEPTH: usize = 64;
/// Nivel del mar de c0.0.12a: el mundo queda rodeado de agua y las islas
/// sobresalen por encima de esta cota.
pub const SEA_LEVEL: i32 = (DEPTH as i32 * 5) / 8;

/// Formato de level.dat. `Crudo` es el de rd-132211..0.0.12a_03; `Cabecera13a`
/// es el que introdujo 0.0.13a y que también usa 0.0.13a_03.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Formato {
    Crudo,
    Cabecera13a,
}

/// Forma de la copa de los arboles segun la build.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Copa {
    /// 0.0.14a base: 5x5 con las esquinas recortadas y remate 3x3.
    Cuadrada,
    /// 0.0.14a_08: el remate pasa a forma de cruz.
    Cruz,
    /// 0.0.15a: roble pequeno, con dos capas de 5x5 y remate 3x3 con cruz.
    Roble,
}

// LevelIO: MAGIC_NUMBER = 656127880, CURRENT_VERSION = 1.
const MAGIC_LEVEL: i32 = 656_127_880;
const VERSION_LEVEL: u8 = 1;

pub struct Nivel {
    /// x: ancho.
    pub ancho: usize,
    /// z horizontal (el `height` del Level de Java).
    pub alto: usize,
    /// y vertical (el `depth` del Level de Java).
    pub fondo: usize,
    pub blocks: Vec<u8>,
    pub light: Vec<i32>,
    pub random: perlin::JavaRandom,
    // acumulador de Level.tick
    pub unprocessed: i32,
    // generador LCG de Level.tick (`this.c` del jar): c = c * 3 + 1013904223.
    pub tick_rand: i32,
    // Columnas (x, fondo) tocadas desde la ultima reconstruccion. Level avisaba
    // a LevelRenderer por cada setTile; el port necesita lo mismo para los
    // cambios que hace el tick (crecimiento de hierba, arbustos).
    pub dirty: Vec<(i32, i32)>,
    // Bloques de agua/lava pendientes de extenderse. Solo se llena cuando el
    // jugador coloca un liquido o cuando un cambio de bloque despierta a un
    // vecino liquido (como Level.updateNeighborsAt del jar). No se llena con
    // el oceano generado, para que el mundo no se inunde entero nada mas
    // empezar.
    pub liquidos: Vec<(i32, i32, i32, u8)>,
    /// Indice de deduplicacion de `liquidos` para no encolar la misma celda
    /// mil veces por tick.
    pub liquidos_vistos: HashSet<(i32, i32, i32)>,
    /// 0.0.15a: la lava espera un tick de cada dos antes de extenderse.
    pub lava_lenta: bool,
    /// 0.0.22a_05 bajo la lava a un tick de cada tres. Las builds anteriores
    /// conservan el dos de 0.0.15a.
    pub lava_cada: u64,
    /// 0.0.20a-0.0.23a: las flores y setas se marchitan a oscuras. 0.0.24 lo quita.
    pub plantas_no_decauen: bool,
    /// Ticks transcurridos, para el flujo lento de la lava.
    pub ticks: u64,
    /// 0.0.24/0.25: el borde del mundo lleva una pared que no se ve. La bedrock
    /// decorativa del borde se puede cruzar, y sin pared se caia al vacio.
    pub muro_invisible: bool,
    pub formato: Formato,
    pub nombre: String,
    pub creador: String,
    pub creado: i64,
}

fn ahora_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Nivel {
    fn vacio(seed: i64, ancho: usize, alto: usize, fondo: usize, formato: Formato) -> Self {
        Nivel {
            ancho,
            alto,
            fondo,
            blocks: vec![0; ancho * alto * fondo],
            light: vec![0; ancho * alto],
            random: perlin::JavaRandom::new(seed),
            unprocessed: 0,
            tick_rand: (seed as i32)
                .wrapping_mul(1664525)
                .wrapping_add(1013904223),
            dirty: Vec::new(),
            liquidos: Vec::new(),
            liquidos_vistos: HashSet::new(),
            lava_lenta: false,
            lava_cada: 2,
            plantas_no_decauen: false,
            ticks: 0,
            muro_invisible: false,
            formato,
            nombre: "A Nice World".to_string(),
            creador: "noname".to_string(),
            creado: ahora_millis(),
        }
    }

    /// Nivel vacío con dimensiones arbitrarias. Lo usan los tests y la carga de
    /// un level.dat con cabecera, antes de decidir su tamaño definitivo.
    pub fn nuevo_vacio(seed: i64, ancho: usize, alto: usize, fondo: usize) -> Self {
        Self::vacio(seed, ancho, alto, fondo, Formato::Crudo)
    }

    pub fn new(seed: i64) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Crudo);
        if n.load().is_none() {
            n.generar(seed);
        }
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    // Classic c0.0.11a: Level encarga el mapa a LevelGen, que en vez de Perlin
    // usa cuatro NoiseMap y cava cuevas con un Random propio.
    pub fn new_clasico(seed: i64) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Crudo);
        if n.load().is_none() {
            n.generar_clasico(seed);
        }
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    /// c0.0.12a: el mundo tiene una capa de bedrock, un oceano alrededor de las
    /// islas y lagos de lava. Es el primer Classic con liquidos.
    pub fn new_clasico_012(seed: i64) -> Self {
        Self::new_clasico_012_con(seed, true)
    }

    /// c0.0.13a_03 es oficial y usa el level.dat con cabecera de 0.0.13a.
    pub fn new_clasico_013a03(seed: i64) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        if n.load().is_none() {
            n.generar_clasico_012_con(seed, false);
        }
        // Desde 0.0.12a el borde del mapa es solido (`Level.isSolidTile`
        // devuelve true fuera del mundo): el jugador ya no se cae por el borde.
        n.muro_invisible = true;
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    /// c0.0.14a: el salto de familia. Sigue el mundo clasico de 256x256x64,
    /// pero el generador anade playas de arena y grava, menas de carbon,
    /// hierro y oro, y arboles de tronco y hojas. La arena y la grava caen.
    pub fn new_clasico_014(seed: i64) -> Self {
        Self::new_clasico_014_con(seed, Copa::Cuadrada, false, false)
    }

    /// c0.0.14a_08: ultima build de desarrollo de la familia, anterior al
    /// test multijugador. La copa de los arboles pasa a forma de cruz; el
    /// resto del mundo es el de 0.0.14a.
    pub fn new_clasico_014a08(seed: i64) -> Self {
        Self::new_clasico_014_con(seed, Copa::Cruz, false, false)
    }

    /// 0.0.15a: primer test multijugador. La grava ya solo aparece bajo el
    /// agua, los arboles cambian a la copa de roble pequeno y la lava fluye
    /// mas despacio.
    pub fn new_clasico_015(seed: i64) -> Self {
        Self::new_clasico_014_con(seed, Copa::Roble, true, true)
    }

    /// 0.0.19a: el mundo es el mismo de 0.0.15a; lo nuevo son los bloques
    /// (cristal, esponja) y la barra rapida.
    pub fn new_clasico_019(seed: i64) -> Self {
        Self::new_clasico_015(seed)
    }

    /// 0.0.20a: sobre el mundo de 0.0.15a se pueden colocar flores y setas,
    /// pero no generan de forma natural hasta 0.0.24 (ver `new_clasico_024`).
    /// 0.0.21a: mismo mundo y bloques que 0.0.20a; cambian la interfaz del
    /// inventario y el alcance de construccion.
    pub fn new_clasico_021(seed: i64) -> Self {
        Self::new_clasico_020(seed)
    }

    /// 0.0.22a: estrena sonido y musica; en el mundo solo cambia el brillo de la
    /// lava, que ya venia de 0.0.15a.
    pub fn new_clasico_022(seed: i64) -> Self {
        let mut n = Self::new_clasico_020(seed);
        n.lava_cada = 3;
        n
    }

    /// 0.0.23a: ultima Classic de construccion. La lava sigue lenta y el mundo
    /// es el mismo.
    pub fn new_clasico_023(seed: i64) -> Self {
        let mut n = Self::new_clasico_020(seed);
        n.lava_cada = 3;
        n
    }

    /// 0.0.24_SURVIVAL_TEST: el mundo de 0.0.24/0.25 con flores y setas
    /// naturales. Usa el generador propio de esa build (`generar_024`), el
    /// mismo que se carea contra el jar; antes era 0.0.23a + `sembrar_plantas`.
    pub fn new_clasico_024(seed: i64) -> Self {
        Self::generar_024(seed)
    }

    /// El mismo mundo de 0.24/0.25 con el tamano que pide la pantalla
    /// "Generate new level": Small 128x128, Normal 256x256 y Huge 512x512
    /// (`new LevelGenerator(seed).generate(nombre, 128 << n, 128 << n, 64)`).
    pub fn new_clasico_024_con(seed: i64, ancho: usize, alto: usize) -> Self {
        let mut n = Self::vacio(seed, ancho, alto, DEPTH, Formato::Cabecera13a);
        n.lava_cada = 3;
        n.plantas_no_decauen = true;
        super::gen025::generar(&mut n, seed);
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.muro_invisible = true;
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    /// Mundo que llega del anfitrion por la red, con las dimensiones que el
    /// anfitrion tenga (el cliente pudo estar en un mundo local de otro tamano).
    pub fn de_red(ancho: usize, alto: usize, fondo: usize, bloques: Vec<u8>) -> Self {
        let mut n = Self::vacio(1, ancho, alto, fondo, Formato::Cabecera13a);
        n.blocks = bloques;
        n.lava_cada = 3;
        n.plantas_no_decauen = true;
        n.muro_invisible = true;
        n.calc_light(0, 0, ancho, alto);
        n
    }

    /// El mundo de 0.0.24/0.25 generado desde la semilla, sin leer `level.dat`.
    /// Es el mismo que `new_clasico_024` cuando no hay nivel guardado; existe
    /// para que el careo contra el jar pueda fijar la semilla.
    pub fn generar_024(seed: i64) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        n.lava_cada = 3;
        n.plantas_no_decauen = true;
        super::gen025::generar(&mut n, seed);
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.muro_invisible = true;
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    pub fn new_clasico_020(seed: i64) -> Self {
        let mut n = Self::new_clasico_015(seed);
        n.plantas_no_decauen = false;
        n
    }

    fn new_clasico_014_con(
        seed: i64,
        copa: Copa,
        grava_sumergida: bool,
        lava_lenta: bool,
    ) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        n.lava_lenta = lava_lenta;
        if n.load().is_none() {
            n.generar_clasico_014_con(seed, copa, grava_sumergida);
        }
        n.muro_invisible = true;
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    /// Igual que `new_clasico_014_con` pero siempre genera desde la semilla, sin
    /// mirar `level.dat`. Lo usa el careo del terreno contra el jar 0.25.
    fn generar_014_con(seed: i64, copa: Copa, grava_sumergida: bool, lava_lenta: bool) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        n.lava_lenta = lava_lenta;
        n.generar_clasico_014_con(seed, copa, grava_sumergida);
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    /// c0.0.13a-dev, la build archivada en el launcher: mundo completamente
    /// plano de 32x512x64 (x, fondo, altura). `LevelGen` la genera con hierba en
    /// la cota depth/2, tierra debajo, piedra en depth/3 y tuneles en la roca.
    /// No hay lagos de lava en la superficie; la lava solo aparece en cuevas.
    pub fn new_013a_dev(seed: i64) -> Self {
        let mut n = Self::vacio(seed, 32, 512, 64, Formato::Cabecera13a);
        if n.load().is_none() {
            n.generar_013a_dev(seed);
        }
        n.muro_invisible = true;
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    fn new_clasico_012_con(seed: i64, lava_superficie: bool) -> Self {
        let mut n = Self::vacio(seed, WIDTH, HEIGHT, DEPTH, Formato::Crudo);
        if n.load().is_none() {
            n.generar_clasico_012_con(seed, lava_superficie);
        }
        // 0.0.12a cerro el borde: fuera del mundo `isSolidTile` es true, asi
        // que la pared invisible tambien vale aqui (no solo en 0.24/0.25).
        n.muro_invisible = true;
        // El oceano y los lagos generados son estaticos; solo los liquidos que
        // coloca el jugador entran en la cola de flujo.
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.calc_light(0, 0, n.ancho, n.alto);
        n.volcar_si_toca();
        n
    }

    // LevelGen.generateMap de 0.0.12a. La altura y las cuevas salen del mismo
    // NoiseMap que 0.0.11a; encima se anaden el oceano, la capa de bedrock y
    // algunos lagos de lava. No usa ningun asset de Mojang.
    fn generar_clasico_012(&mut self, seed: i64) {
        self.generar_clasico_012_con(seed, true);
    }

    fn generar_clasico_012_con(&mut self, seed: i64, lava_superficie: bool) {
        let (w, h, d) = (self.ancho, self.alto, self.fondo);
        let sem = semillas(seed);
        let h1 = noisemap::read(0, w, h, sem[0]);
        let h2 = noisemap::read(0, w, h, sem[1]);
        let cf = noisemap::read(1, w, h, sem[2]);
        let rock = noisemap::read(1, w, h, sem[3]);
        let lava = noisemap::read(2, w, h, seed ^ 0x012A_5EED);
        let mut superficie = vec![0i32; w * h];
        let d = d as i32;
        let mar = SEA_LEVEL;
        for x in 0..w {
            for y in 0..h {
                for z in 0..d as usize {
                    let k = x + y * w;
                    let dh1 = h1[k];
                    let mut dh2 = h2[k];
                    if cf[k] < 128 {
                        dh2 = dh1;
                    }
                    let mut dh = if dh2 > dh1 { dh2 } else { dh1 };
                    if dh2 <= dh1 {
                        dh2 = dh1;
                    }
                    let _ = dh2;
                    dh = dh / 8 + d / 3;
                    let mut rh = rock[k] / 8 + d / 3;
                    if rh > dh - 2 {
                        rh = dh - 2;
                    }
                    superficie[k] = dh;
                    let zz = z as i32;
                    let mut id = if zz == 0 {
                        tiles::BEDROCK
                    } else if zz <= rh {
                        tiles::PIEDRA
                    } else if zz < dh {
                        tiles::TIERRA
                    } else if zz == dh {
                        if dh >= mar { tiles::CESPED } else { tiles::TIERRA }
                    } else if zz <= mar {
                        tiles::AGUA
                    } else {
                        tiles::AIRE
                    };
                    // Lagos de lava pequenos en la superficie. Es raro a
                    // proposito: no queremos convertir el mapa en un infierno.
                    // En 0.0.13a_03 ya no aparecen por encima del nivel del mar.
                    if lava_superficie && id == tiles::CESPED && lava[k] > 252 {
                        id = tiles::LAVA;
                    }
                    let i = self.idx(x, y, z);
                    self.blocks[i] = id;
                }
            }
        }
        self.cavar_cuevas(seed);
        if lava_superficie {
            self.anadir_lagos_lava(seed, &superficie);
        }
        self.anadir_lava_en_cuevas(seed);
    }

    /// Generador de 0.0.14a. La wiki documenta el terreno nuevo con playas,
    /// menas y arboles, pero no su algoritmo exacto (el jar esta perdido), asi
    /// que se parte del relieve y las cuevas de 0.0.12a y se decoran encima.
    fn generar_clasico_014_con(&mut self, seed: i64, copa: Copa, grava_sumergida: bool) {
        self.generar_clasico_012_con(seed, false);
        self.sembrar_playas(seed, grava_sumergida);
        self.sembrar_menas(seed);
        self.sembrar_arboles(seed, copa);
    }

    /// Apoyo que acepta una seta segun la version: tierra o hierba hasta
    /// 0.0.24; piedra, adoquin o grava desde 0.0.24. Lo usan tanto el tick como
    /// la siembra para que no se contradigan.
    pub(crate) fn soporte_seta(&self, abajo: u8) -> bool {
        if self.plantas_no_decauen {
            matches!(abajo, tiles::PIEDRA | tiles::LADRILLO | tiles::GRAVA)
        } else {
            matches!(abajo, tiles::TIERRA | tiles::CESPED)
        }
    }

    /// Flores y setas naturales desde 0.0.24. Las flores buscan una columna de
    /// hierba con aire encima; las setas prefieren cuevas y zonas sin cielo.
    /// Usa un Random propio para no alterar el orden de las menas ni de los
    /// arboles.
    fn sembrar_plantas(&mut self, seed: i64) {
        let mut random = perlin::JavaRandom::new(seed ^ 0x5EED_2020);
        let (w, h, d) = (self.ancho as i32, self.alto as i32, self.fondo as i32);
        // Dienteleones y rosas: el generador original crea manchas. Por cada
        // centro (w*h/3000) elige un tipo y hace 10 ramas de 5 pasos; no
        // columnas sueltas por todo el mapa como hacia el port.
        for _ in 0..(w * h / 3000).max(1) {
            let tipo = random.next_int(2);
            let centro_x = random.next_int(w);
            let centro_y = random.next_int(h);
            for _ in 0..10 {
                let mut x = centro_x;
                let mut y = centro_y;
                for _ in 0..5 {
                    x += random.next_int(6) - random.next_int(6);
                    y += random.next_int(6) - random.next_int(6);
                    if x < 0 || y < 0 || x >= w || y >= h {
                        continue;
                    }
                    let Some(superficie) = self.altura_superficie(x, y) else {
                        continue;
                    };
                    if self.get(x, y, superficie) == tiles::CESPED
                        && self.get(x, y, superficie + 1) == tiles::AIRE
                    {
                        let flor = if tipo == 0 {
                            tiles::DENTELEON
                        } else {
                            tiles::ROSA
                        };
                        self.set(x, y, superficie + 1, flor);
                    }
                }
            }
        }
        // Setas: buscan un hueco a oscuras con suelo solido debajo.
        for _ in 0..(w * h / 8).max(1) {
            let x = random.next_int(w);
            let y = random.next_int(h);
            let z = 1 + random.next_int((d - 2).max(1));
            let abajo = self.get(x, y, z - 1);
            let suelo = self.soporte_seta(abajo);
            if suelo && self.get(x, y, z) == tiles::AIRE && !self.is_lit(x, y, z) {
                let seta = if random.next_int(4) == 0 {
                    tiles::CHAMPINON_ROJO
                } else {
                    tiles::CHAMPINON_MARRON
                };
                self.set(x, y, z, seta);
            }
        }
    }

    /// 0.0.19a: Tile.c de la esponja al colocarla. Chupa el agua del cubo de
    /// 5x5x5 (+/-2) sin tocar la esponja: la esponja se queda puesta. El jar
    /// limpia las celdas con setTileNoNeighborChange, sin despertar vecinos.
    pub fn absorber_esponja(&mut self, x: i32, y: i32, z: i32) -> usize {
        let mut absorbidos = 0usize;
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let (ax, ay, az) = (x + dx, y + dy, z + dz);
                    if self.get(ax, ay, az) == tiles::AGUA {
                        if ax < 0
                            || ay < 0
                            || az < 0
                            || ax as usize >= self.ancho
                            || ay as usize >= self.alto
                            || az as usize >= self.fondo
                        {
                            continue;
                        }
                        let i = self.idx(ax as usize, ay as usize, az as usize);
                        self.blocks[i] = tiles::AIRE;
                        self.dirty.push((ax, ay));
                        self.calc_light(ax as usize, ay as usize, 1, 1);
                        absorbidos += 1;
                    }
                }
            }
        }
        absorbidos
    }

    fn altura_superficie(&self, x: i32, y: i32) -> Option<i32> {
        let mut z = self.fondo as i32 - 1;
        while z >= 0 {
            let id = self.get(x, y, z);
            if id != tiles::AIRE && !tiles::es_liquido(id) {
                return Some(z);
            }
            z -= 1;
        }
        None
    }

    /// Level.getHighestTile de 0.25: la cota del primer bloque que no es aire
    /// ni liquido de la columna (el jar lo llama material `a`), o 0 si la
    /// columna esta vacia.
    pub fn get_highest_tile(&self, x: i32, y: i32) -> i32 {
        match self.altura_superficie(x, y) {
            Some(z) => z + 1,
            None => 0,
        }
    }

    /// Level.findSpawn de 0.25: punto al azar en la mitad central del mapa,
    /// encima del bloque mas alto de esa columna y solo si queda por encima
    /// del agua; se repite mientras la columna siga inundada. Devuelve
    /// (x, altura, y) con la altura del jar (el centro del cuerpo).
    ///
    /// El intento 10000 deja -100 sin mirar si esta seco: en el bytecode del
    /// jar el contador se compara con 10000 y se guarda -100 justo antes del
    /// `fcmpg` contra getWaterLevel, asi que el corte no es "no habia sitio"
    /// sino 10000 vueltas. Entity.resetPos ya no sube desde ahi.
    pub fn find_spawn(&self) -> (i32, i32, i32) {
        let (ancho, alto) = (self.ancho as i32, self.alto as i32);
        // El jar usa un Random nuevo (hora del sistema), no el del generador.
        let semilla = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        let mut rnd = perlin::JavaRandom::new(semilla);
        let medio_x = (ancho / 2).max(1);
        let medio_y = (alto / 2).max(1);
        let (mut sx, mut sy) = (ancho / 4, alto / 4);
        for intento in 1..=10_000 {
            sx = rnd.next_int(medio_x) + ancho / 4;
            sy = rnd.next_int(medio_y) + alto / 4;
            let sz = self.get_highest_tile(sx, sy);
            // Orden del jar: el corte de 10000 va antes de la prueba del agua.
            if intento == 10_000 {
                return (sx, -100, sy);
            }
            if (sz as f32) > SEA_LEVEL as f32 {
                return (sx, sz, sy);
            }
        }
        (sx, -100, sy)
    }

    /// Playas: la arena aparece en la orilla, a la altura del mar. La grava
    /// forma algunos bancos sueltos, como en las capturas de la version.
    fn sembrar_playas(&mut self, seed: i64, grava_sumergida: bool) {
        let (w, h) = (self.ancho as i32, self.alto as i32);
        for x in 0..w {
            for y in 0..h {
                let Some(z) = self.altura_superficie(x, y) else { continue };
                if self.get(x, y, z) != tiles::CESPED {
                    continue;
                }
                if z <= SEA_LEVEL + 1 && z >= SEA_LEVEL - 2 {
                    let i = self.idx(x as usize, y as usize, z as usize);
                    self.blocks[i] = tiles::ARENA;
                    if z > 0 && self.get(x, y, z - 1) == tiles::TIERRA {
                        let j = self.idx(x as usize, y as usize, (z - 1) as usize);
                        self.blocks[j] = tiles::ARENA;
                    }
                }
            }
        }
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x0E14_A9E5);
        for _ in 0..28 {
            let cx = 4 + rnd.next_int(w - 8);
            let cy = 4 + rnd.next_int(h - 8);
            let radio = 1 + rnd.next_int(4);
            for dx in -radio..=radio {
                for dy in -radio..=radio {
                    if dx * dx + dy * dy > radio * radio {
                        continue;
                    }
                    let (x, y) = (cx + dx, cy + dy);
                    let Some(z) = self.altura_superficie(x, y) else { continue };
                    if self.get(x, y, z) == tiles::CESPED {
                        // 0.0.15a: la grava de superficie desaparece; solo se
                        // queda la que el mar cubre.
                        if grava_sumergida && z > SEA_LEVEL {
                            continue;
                        }
                        let i = self.idx(x as usize, y as usize, z as usize);
                        self.blocks[i] = tiles::GRAVA;
                    }
                }
            }
        }
    }

    /// Menas de 10-30 bloques, como las documenta la wiki. El carbon sale a
    /// cualquier profundidad, el hierro en la mitad y el oro cerca del fondo.
    fn sembrar_menas(&mut self, seed: i64) {
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x014A_0E5);
        let (w, h, d) = (self.ancho as i32, self.alto as i32, self.fondo as i32);
        let capas: [(u8, usize, i32, i32); 3] = [
            (tiles::MENA_CARBON, 70, 24, d - 3),
            (tiles::MENA_HIERRO, 50, 8, d * 2 / 3),
            (tiles::MENA_ORO, 18, 2, d / 2),
        ];
        for (id, copias, zmin, zmax) in capas {
            for _ in 0..copias {
                let mut x = rnd.next_int(w);
                let mut y = rnd.next_int(h);
                let mut z = zmin + rnd.next_int((zmax - zmin).max(1));
                let n = 10 + rnd.next_int(21);
                for _ in 0..n {
                    if self.get(x, y, z) == tiles::PIEDRA {
                        let i = self.idx(x as usize, y as usize, z as usize);
                        self.blocks[i] = id;
                    }
                    x = (x + rnd.next_int(3) - 1).clamp(0, w - 1);
                    y = (y + rnd.next_int(3) - 1).clamp(0, h - 1);
                    z = (z + rnd.next_int(3) - 1).clamp(0, d - 1);
                }
            }
        }
    }

    /// Arboles de roble: tronco de 4-6 y copa de hojas, sobre cesped por
    /// encima del nivel del mar. No se plantan si no caben en el mundo.
    fn sembrar_arboles(&mut self, seed: i64, copa: Copa) {
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x00A7_7E55);
        let (w, h, d) = (self.ancho as i32, self.alto as i32, self.fondo as i32);
        for _ in 0..150 {
            let x = 4 + rnd.next_int(w - 8);
            let y = 4 + rnd.next_int(h - 8);
            let Some(z) = self.altura_superficie(x, y) else { continue };
            if self.get(x, y, z) != tiles::CESPED || z <= SEA_LEVEL {
                continue;
            }
            let alto = 4 + rnd.next_int(3);
            if z + alto + 2 >= d {
                continue;
            }
            for i in 1..=alto {
                let zi = z + i;
                if self.get(x, y, zi) == tiles::AIRE || self.get(x, y, zi) == tiles::HOJAS {
                    let j = self.idx(x as usize, y as usize, zi as usize);
                    self.blocks[j] = tiles::TRONCO;
                }
            }
            let cima = z + alto;
            let (dz_min, dz_max) = match copa {
                Copa::Roble => (-1, 2),
                _ => (-1, 1),
            };
            for dz in dz_min..=dz_max {
                let r: i32 = match (copa, dz) {
                    (Copa::Roble, 2) => 1,
                    (Copa::Roble, 1) => 1,
                    (Copa::Roble, _) => 2,
                    (_, 1) => 1,
                    _ => 2,
                };
                for dx in -r..=r {
                    for dy in -r..=r {
                        match copa {
                            Copa::Cuadrada => {
                                if dz != 1 && dx.abs() == r && dy.abs() == r {
                                    continue;
                                }
                            }
                            Copa::Cruz => {
                                if dz == 1 {
                                    if dx != 0 && dy != 0 {
                                        continue;
                                    }
                                } else if dx.abs() == r && dy.abs() == r {
                                    continue;
                                }
                            }
                            Copa::Roble => {
                                if dz == 2 && dx != 0 && dy != 0 {
                                    continue;
                                }
                            }
                        }
                        let (lx, ly, lz) = (x + dx, y + dy, cima + dz);
                        if lx < 0 || ly < 0 || lz < 0 || lx >= w || ly >= h || lz >= d {
                            continue;
                        }
                        if self.get(lx, ly, lz) == tiles::AIRE {
                            let j = self.idx(lx as usize, ly as usize, lz as usize);
                            self.blocks[j] = tiles::HOJAS;
                        }
                    }
                }
            }
        }
    }

    // Lagos de lava de superficie. El primer 0.0.12a tenia lagos, no solo
    // bloques sueltos; estos son pequenos y se colocan sobre tierra firme.
    fn anadir_lagos_lava(&mut self, seed: i64, superficie: &[i32]) {
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x1A2A_910B);
        let (w, h) = (self.ancho as i32, self.alto as i32);
        let fondo = self.fondo as i32;
        for _ in 0..16 {
            let cx = 4 + rnd.next_int(w - 8);
            let cy = 4 + rnd.next_int(h - 8);
            let k = cx as usize + cy as usize * self.ancho;
            let alto = superficie[k].clamp(SEA_LEVEL + 2, fondo - 3);
            for dx in -2..=2 {
                for dy in -2..=2 {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x < 1 || y < 1 || x >= w - 1 || y >= h - 1 {
                        continue;
                    }
                    let k = x as usize + y as usize * self.ancho;
                    let z = superficie[k].clamp(alto, fondo - 2);
                    self.set(x, y, z, tiles::LAVA);
                    if z + 1 < fondo {
                        self.set(x, y, z + 1, tiles::AIRE);
                    }
                }
            }
        }
    }

    // Algunas cuevas por debajo del nivel del mar se llenan de lava. Sirve para
    // que el jugador encuentre lava tambien al explorar, no solo en la superficie.
    fn anadir_lava_en_cuevas(&mut self, seed: i64) {
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x00C0_12A5);
        let (w, h) = (self.ancho as i32, self.alto as i32);
        for _ in 0..(w * h / 900) {
            let x = rnd.next_int(w);
            let y = rnd.next_int(h);
            let z = 1 + rnd.next_int((SEA_LEVEL - 2).max(1));
            let i = self.idx(x as usize, y as usize, z as usize);
            if self.blocks[i] == tiles::AIRE
                && self.get(x, y, z - 1) != tiles::AGUA
                && self.get(x, y, z - 1) != tiles::LAVA
            {
                self.blocks[i] = tiles::LAVA;
            }
        }
    }

    /// `LevelGen.generateLevel` de c0.0.13a-dev. La build que se conserva hace
    /// un mundo plano: en la cota `depth/2` hay hierba, debajo tierra y en el
    /// tercio inferior piedra. Después cava los túneles y siembra lava en las
    /// cuevas; el agua no llega a aparecer porque todas las columnas están
    /// cerradas hasta la superficie.
    fn generar_013a_dev(&mut self, seed: i64) {
        let (w, h, d) = (self.ancho, self.alto, self.fondo);
        for x in 0..w {
            for y in 0..d {
                for z in 0..h {
                    let id = if y == d / 2 && y >= d / 2 - 1 {
                        tiles::CESPED
                    } else if y <= d / 2 {
                        tiles::TIERRA
                    } else {
                        tiles::AIRE
                    };
                    let id = if y <= d / 3 { tiles::PIEDRA } else { id };
                    let i = self.idx(x, z, y);
                    self.blocks[i] = id;
                }
            }
        }
        self.cavar_cuevas(seed);
        self.anadir_lava_013a_dev(seed);
    }

    /// `LevelGen.addLava` de 0.0.13a-dev. El original lanza
    /// width*height*depth/10000 fuentes en la mitad inferior del mundo y las
    /// rellena con flood fill. Aquí se colocan en bloques de aire de las cuevas.
    fn anadir_lava_013a_dev(&mut self, seed: i64) {
        let (w, h, d) = (self.ancho, self.alto, self.fondo);
        let mut rnd = perlin::JavaRandom::new(seed ^ 0x013A_0001);
        let count = w * h * d / 10000;
        for _ in 0..count {
            let x = rnd.next_int(w as i32);
            let y = rnd.next_int((d / 2) as i32).max(1);
            let z = rnd.next_int(h as i32);
            if self.get(x, z, y) == tiles::AIRE {
                self.flood_lava(x, z, y);
            }
        }
    }

    /// Relleno de lava de `LevelGen.floodFillLiquid`: una balsa conectada en
    /// el mismo plano vertical. El original usa un flood fill de dos ejes a la
    /// altura de la fuente; aquí se recorre con una pila y se limita a las
    /// celdas de aire, para no atravesar roca.
    fn flood_lava(&mut self, x: i32, z: i32, y: i32) {
        let mut pila = vec![(x, z)];
        while let Some((px, pz)) = pila.pop() {
            if px < 0 || pz < 0 || px >= self.ancho as i32 || pz >= self.alto as i32 {
                continue;
            }
            if self.get(px, pz, y) != tiles::AIRE {
                continue;
            }
            self.set(px, pz, y, tiles::LAVA);
            pila.push((px + 1, pz));
            pila.push((px - 1, pz));
            pila.push((px, pz + 1));
            pila.push((px, pz - 1));
        }
    }

    // LevelGen.generateMap de c0.0.11a. Identico al de la familia B salvo los
    // cuatro NoiseMap y las cuevas (LevelGen se las hace aqui, no en Level).
    fn generar_clasico(&mut self, seed: i64) {
        let (w, h, d) = (self.ancho, self.alto, self.fondo);
        let sem = semillas(seed);
        let h1 = noisemap::read(0, w, h, sem[0]);
        let h2 = noisemap::read(0, w, h, sem[1]);
        let cf = noisemap::read(1, w, h, sem[2]);
        let rock = noisemap::read(1, w, h, sem[3]);
        let d = d as i32;
        for x in 0..w {
            for y in 0..h {
                for z in 0..d as usize {
                    let k = x + y * w;
                    let dh1 = h1[k];
                    let mut dh2 = h2[k];
                    if cf[k] < 128 {
                        dh2 = dh1;
                    }
                    let mut dh = if dh2 > dh1 { dh2 } else { dh1 };
                    if dh2 <= dh1 {
                        dh2 = dh1;
                    }
                    let _ = dh2;
                    dh = dh / 8 + d / 3;
                    let mut rh = rock[k] / 8 + d / 3;
                    if rh > dh - 2 {
                        rh = dh - 2;
                    }
                    let zz = z as i32;
                    let id = if zz == dh {
                        tiles::CESPED
                    } else if zz < dh {
                        tiles::TIERRA
                    } else {
                        tiles::AIRE
                    };
                    let id = if zz <= rh { tiles::PIEDRA } else { id };
                    let i = self.idx(x, y, z);
                    self.blocks[i] = id;
                }
            }
        }
        self.cavar_cuevas(seed);
    }

    // Segunda mitad de LevelGen.generateMap: gusanos de piedra que se comen la
    // roca. Los túneles salen de un Random que en el original se crea con la
    // hora; aqui va con semilla para que el mundo se reproduzca.
    fn cavar_cuevas(&mut self, seed: i64) {
        let mut random = perlin::JavaRandom::new(seed ^ 0xC0FFEE);
        let (w, h, d) = (self.ancho as i32, self.alto as i32, self.fondo as i32);
        let count = w * h * d / 256 / 64;
        for _ in 0..count {
            let mut x2 = random.next_float() * w as f32;
            let mut y = random.next_float() * d as f32;
            let mut z = random.next_float() * h as f32;
            let length = (random.next_float() + random.next_float() * 150.0) as i32;
            let mut dir1 = random.next_float() * std::f32::consts::PI * 2.0;
            let mut dira1 = 0.0f32;
            let mut dir2 = random.next_float() * std::f32::consts::PI * 2.0;
            let mut dira2 = 0.0f32;
            for l in 0..length {
                x2 = (x2 as f64 + (dir1 as f64).sin() * (dir2 as f64).cos()) as f32;
                z = (z as f64 + (dir1 as f64).cos() * (dir2 as f64).cos()) as f32;
                y = (y as f64 + (dir2 as f64).sin()) as f32;
                dir1 += dira1 * 0.2;
                dira1 *= 0.9;
                dira1 += random.next_float() - random.next_float();
                dir2 += dira2 * 0.5;
                dir2 *= 0.5;
                dira2 *= 0.9;
                dira2 += random.next_float() - random.next_float();
                let size = ((l as f64 * std::f64::consts::PI / length as f64).sin() * 2.5 + 1.0) as f32;
                let mut xx = (x2 - size) as i32;
                while xx as f32 <= x2 + size {
                    let mut yy = (y - size) as i32;
                    while yy as f32 <= y + size {
                        let mut zz = (z - size) as i32;
                        while zz as f32 <= z + size {
                            let xd = xx as f32 - x2;
                            let yd = yy as f32 - y;
                            let zd = zz as f32 - z;
                            let dd = xd * xd + yd * yd * 2.0 + zd * zd;
                            if dd < size * size
                                && xx >= 1
                                && yy >= 1
                                && zz >= 1
                                && xx < w - 1
                                && yy < d - 1
                                && zz < h - 1
                            {
                                let i = self.idx(xx as usize, zz as usize, yy as usize);
                                if self.blocks[i] == tiles::PIEDRA {
                                    self.blocks[i] = tiles::AIRE;
                                }
                            }
                            zz += 1;
                        }
                        yy += 1;
                    }
                    xx += 1;
                }
            }
        }
    }

    fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        // Java usa (alto * height + profundidad) * width + x; aqui x/y son
        // horizontales y z la altura, asi que el orden equivalente es este.
        (z * self.alto + y) * self.ancho + x
    }

    // generateMap() del original.
    fn generar(&mut self, seed: i64) {
        let (w, h, d) = (self.ancho, self.alto, self.fondo);
        let sem = semillas(seed);
        let h1 = perlin::read(0, w, h, sem[0]);
        let h2 = perlin::read(0, w, h, sem[1]);
        let cf = perlin::read(1, w, h, sem[2]);
        let rock = perlin::read(1, w, h, sem[3]);
        let d = d as i32;
        for x in 0..w {
            for y in 0..h {
                for z in 0..d as usize {
                    let k = x + y * w;
                    let dh1 = h1[k];
                    let mut dh2 = h2[k];
                    let cfh = cf[k];
                    if cfh < 128 {
                        dh2 = dh1;
                    }
                    let mut dh = if dh2 > dh1 { dh2 } else { dh1 };
                    if dh2 <= dh1 {
                        dh2 = dh1;
                    }
                    let _ = dh2;
                    dh = dh / 8 + d / 3;
                    let mut rh = rock[k] / 8 + d / 3;
                    if rh > dh - 2 {
                        rh = dh - 2;
                    }
                    let zz = z as i32;
                    let id = if zz == dh {
                        tiles::CESPED
                    } else if zz < dh {
                        tiles::TIERRA
                    } else {
                        tiles::AIRE
                    };
                    let id = if zz <= rh { tiles::PIEDRA } else { id };
                    let i = self.idx(x, y, z);
                    self.blocks[i] = id;
                }
            }
        }
    }

    pub fn calc_light(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        for x in x0..(x0 + x1).min(self.ancho) {
            for y in y0..(y0 + y1).min(self.alto) {
                let mut z = self.fondo - 1;
                while z > 0 && !self.is_light_blocker(x, z, y) {
                    z -= 1;
                }
                self.light[x + y * self.ancho] = z as i32;
            }
        }
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0
            || y < 0
            || z < 0
            || x as usize >= self.ancho
            || y as usize >= self.alto
            || z as usize >= self.fondo
        {
            return 0;
        }
        self.blocks[self.idx(x as usize, y as usize, z as usize)]
    }

    fn encolar_liquido(&mut self, x: i32, y: i32, z: i32) {
        if self.liquidos.len() >= 8192 {
            return;
        }
        if self.liquidos_vistos.insert((x, y, z)) {
            // Tile.e() del jar: el agua se procesa con retardo 0 y la lava
            // con 5 pasadas de cola (cada pasada es cada 5 ticks de nivel).
            let retardo = if self.get(x, y, z) == tiles::LAVA { 5 } else { 0 };
            self.liquidos.push((x, y, z, retardo));
        }
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, id: u8) -> bool {
        if x < 0
            || y < 0
            || z < 0
            || x as usize >= self.ancho
            || y as usize >= self.alto
            || z as usize >= self.fondo
        {
            return false;
        }
        let i = self.idx(x as usize, y as usize, z as usize);
        if self.blocks[i] == id {
            return false;
        }
        let antes = self.blocks[i];
        self.blocks[i] = id;
        self.dirty.push((x, y));
        // Tile.c de la esponja: al colocarla absorbe el agua del cubo +/-2 y
        // se queda puesta (el jar llama a c() dentro de setTile).
        if id == tiles::ESPONJA && antes != tiles::ESPONJA {
            self.absorber_esponja(x, y, z);
        }
        if tiles::es_liquido(id) {
            self.encolar_liquido(x, y, z);
        }
        if antes != id {
            // Level.setTile -> updateNeighborsAt: al abrir un hueco o cambiar
            // un bloque, los liquidos vecinos se despiertan y vuelven a fluir.
            for (dx, dy, dz) in [
                (1, 0, 0),
                (-1, 0, 0),
                (0, 1, 0),
                (0, -1, 0),
                (0, 0, 1),
                (0, 0, -1),
            ] {
                if tiles::es_liquido(self.get(x + dx, y + dy, z + dz)) {
                    self.encolar_liquido(x + dx, y + dy, z + dz);
                }
            }
            // Tile.d de la esponja: al quitarla despierta todos los liquidos
            // del cubo +/-2, no solo los seis vecinos de la cara.
            if antes == tiles::ESPONJA {
                for dx in -2..=2 {
                    for dy in -2..=2 {
                        for dz in -2..=2 {
                            let (bx, by, bz) = (x + dx, y + dy, z + dz);
                            if tiles::es_liquido(self.get(bx, by, bz)) {
                                self.encolar_liquido(bx, by, bz);
                            }
                        }
                    }
                }
            }
        }
        // g.b del jar: si el liquido recien puesto toca el contrario, el que
        // se acaba de poner se convierte en piedra (no el vecino).
        if tiles::es_liquido(id) && self.liquido_mezclado(x, y, z, id) {
            self.convertir_liquido_en_piedra(x, y, z);
            return true;
        }
        if tiles::cae(id) {
            self.asentar(x, y, z);
        } else if id == tiles::AIRE && antes != tiles::AIRE {
            self.asentar_columna(x, y, z + 1);
        }
        self.calc_light(x as usize, y as usize, 1, 1);
        true
    }

    /// True si el liquido de (x,y,z) toca el liquido contrario en cualquiera
    /// de las seis caras. Es la condicion de `g.b` del jar.
    fn liquido_mezclado(&self, x: i32, y: i32, z: i32, id: u8) -> bool {
        let opuesto = if id == tiles::AGUA {
            tiles::LAVA
        } else if id == tiles::LAVA {
            tiles::AGUA
        } else {
            return false;
        };
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            if self.get(x + dx, y + dy, z + dz) == opuesto {
                return true;
            }
        }
        false
    }

    /// Convierte el bloque actual en piedra sin pasar por `set` (evita volver
    /// a mirar la mezcla y encadenar el cambio).
    fn convertir_liquido_en_piedra(&mut self, x: i32, y: i32, z: i32) {
        let i = self.idx(x as usize, y as usize, z as usize);
        if self.blocks[i] == tiles::PIEDRA {
            return;
        }
        self.blocks[i] = tiles::PIEDRA;
        self.dirty.push((x, y));
        self.calc_light(x as usize, y as usize, 1, 1);
    }

    /// Arena y grava se asientan de golpe: mientras debajo haya aire o un
    /// liquido, el bloque baja. No usa `set` para no encadenar asentamientos.
    fn asentar(&mut self, x: i32, y: i32, z: i32) {
        let id = self.get(x, y, z);
        if !tiles::cae(id) {
            return;
        }
        let mut zz = z;
        while zz > 0 {
            let abajo = self.get(x, y, zz - 1);
            if abajo == tiles::AIRE || tiles::es_liquido(abajo) {
                let i = self.idx(x as usize, y as usize, zz as usize);
                let j = self.idx(x as usize, y as usize, (zz - 1) as usize);
                self.blocks[i] = tiles::AIRE;
                self.blocks[j] = id;
                self.dirty.push((x, y));
                zz -= 1;
            } else {
                break;
            }
        }
        if zz != z {
            self.calc_light(x as usize, y as usize, 1, 1);
        }
    }

    /// Si se quita el soporte, la arena/grava que tenga encima cae tambien.
    fn asentar_columna(&mut self, x: i32, y: i32, z0: i32) {
        for z in z0..self.fondo as i32 {
            if tiles::cae(self.get(x, y, z)) {
                self.asentar(x, y, z);
            }
        }
    }

    // LevelListener.tileChanged: el juego consume las columnas cambiadas y
    // reconstruye sus chunks (y los vecinos, por el cambio de luz).
    pub fn tomar_cambios(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.dirty)
    }

    pub fn is_solid(&self, x: i32, y: i32, z: i32) -> bool {
        tiles::solido(self.get(x, y, z))
    }

    /// Level.isSolidTile: culling de caras, no colision. Las hojas, el cristal
    /// y el sapling devuelven false aunque el jugador choque con las hojas.
    pub fn is_solid_tile(&self, x: i32, y: i32, z: i32) -> bool {
        tiles::solido_tile(self.get(x, y, z))
    }

    /// Level.containsLiquid del jar aplicado a una caja: recorre las celdas
    /// que toca y dice si hay agua y/o lava. Lo usan isInWater/isInLava (la
    /// caja encogida 0.4 por arriba y abajo) y la salida del agua.
    pub fn liquidos(&self, bb: &BlockBox) -> (bool, bool) {
        let (mut x0, mut y0, mut z0) =
            (bb.x0.floor() as i32, bb.y0.floor() as i32, bb.z0.floor() as i32);
        if bb.x0 < 0.0 {
            x0 -= 1;
        }
        if bb.y0 < 0.0 {
            y0 -= 1;
        }
        if bb.z0 < 0.0 {
            z0 -= 1;
        }
        let (mut agua, mut lava) = (false, false);
        let (x1, y1, z1) = (
            bb.x1.floor() as i32,
            bb.y1.floor() as i32,
            bb.z1.floor() as i32,
        );
        for z in z0..=z1 {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    let id = self.get(x, y, z);
                    if id == tiles::AGUA {
                        agua = true;
                    } else if id == tiles::LAVA {
                        lava = true;
                    }
                }
            }
        }
        (agua, lava)
    }

    pub fn is_light_blocker(&self, x: usize, z: usize, y: usize) -> bool {
        tiles::bloquea_luz(self.get(x as i32, y as i32, z as i32))
    }

    pub fn is_lit(&self, x: i32, y: i32, z: i32) -> bool {
        if x < 0
            || y < 0
            || z < 0
            || x as usize >= self.ancho
            || y as usize >= self.alto
            || z as usize >= self.fondo
        {
            return true;
        }
        z >= self.light[x as usize + y as usize * self.ancho]
    }

    // Cajas de colisión de los bloques que tocan la zona dada (Level.getCubes).
    pub fn cubes(&self, aabb: &BlockBox) -> Vec<BlockBox> {
        let mut out = Vec::new();
        let x0 = (aabb.x0.floor() as i32).max(0);
        let x1 = ((aabb.x1 + 1.0).floor() as i32).min(self.ancho as i32);
        let y0 = (aabb.y0.floor() as i32).max(0);
        let y1 = ((aabb.y1 + 1.0).floor() as i32).min(self.alto as i32);
        let z0 = (aabb.z0.floor() as i32).max(0);
        let z1 = ((aabb.z1 + 1.0).floor() as i32).min(self.fondo as i32);
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    if self.is_solid(x, y, z) {
                        let (fx, fy, fz) = (x as f32, y as f32, z as f32);
                        // La losa de 0.27 mide media altura: su caja llega a 0,5
                        // y el jugador puede subirse a ella.
                        let alto = tiles::altura(self.get(x, y, z));
                        out.push(BlockBox {
                            x0: fx,
                            x1: fx + 1.0,
                            y0: fy,
                            y1: fy + 1.0,
                            z0: fz,
                            z1: fz + alto,
                        });
                    }
                }
            }
        }
        // Pared invisible del borde: un plano de un bloque de grosor justo fuera
        // del mundo, en los cuatro lados y sin techo, para que la caida inicial
        // desde encima del mundo siga funcionando. Solo se anade cuando la caja
        // que se esta moviendo toca ese lado.
        if self.muro_invisible {
            let (w, l, h) = (self.ancho as f32, self.alto as f32, self.fondo as f32);
            let mut pared = |caja: BlockBox| {
                if caja.x0 < aabb.x1
                    && caja.x1 > aabb.x0
                    && caja.y0 < aabb.y1
                    && caja.y1 > aabb.y0
                    && caja.z0 < aabb.z1
                    && caja.z1 > aabb.z0
                {
                    out.push(caja);
                }
            };
            pared(BlockBox { x0: -1.0, x1: 0.0, y0: -64.0, y1: l + 64.0, z0: -64.0, z1: h + 64.0 });
            pared(BlockBox { x0: w, x1: w + 1.0, y0: -64.0, y1: l + 64.0, z0: -64.0, z1: h + 64.0 });
            pared(BlockBox { x0: -64.0, x1: w + 64.0, y0: -1.0, y1: 0.0, z0: -64.0, z1: h + 64.0 });
            pared(BlockBox { x0: -64.0, x1: w + 64.0, y0: l, y1: l + 1.0, z0: -64.0, z1: h + 64.0 });
        }
        out
    }
}

// ------------------------------------------------------------ mundo comun

impl crate::world::Mundo for Nivel {
    fn cajas(&self, bb: &BlockBox) -> Vec<BlockBox> {
        self.cubes(bb)
    }

    // Level.containsAnyLiquid: recorre las celdas que toca la caja.
    fn liquido(&self, bb: &BlockBox) -> bool {
        let mut x0 = bb.x0.floor() as i32;
        let mut y0 = bb.y0.floor() as i32;
        let mut z0 = bb.z0.floor() as i32;
        if bb.x0 < 0.0 {
            x0 -= 1;
        }
        if bb.y0 < 0.0 {
            y0 -= 1;
        }
        if bb.z0 < 0.0 {
            z0 -= 1;
        }
        let x0 = x0.max(0);
        let y0 = y0.max(0);
        let z0 = z0.max(0);
        let x1 = (bb.x1.floor() as i32 + 1).min(self.ancho as i32);
        let y1 = (bb.y1.floor() as i32 + 1).min(self.alto as i32);
        let z1 = (bb.z1.floor() as i32 + 1).min(self.fondo as i32);
        for x in x0..x1 {
            for y in y0..y1 {
                for z in z0..z1 {
                    if tiles::es_liquido(self.get(x, y, z)) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn dimensiones(&self) -> (usize, usize, usize) {
        (self.ancho, self.alto, self.fondo)
    }

    fn tile(&self, x: i32, y: i32, z: i32) -> u8 {
        self.get(x, y, z)
    }
}

// ------------------------------------------------ tick de los tiles (Level.tick)

impl Nivel {
    // Level.tick: primero la cola de liquidos (solo cada 5 ticks, con el
    // retardo de cada entrada), despues un bloque al azar por cada 200
    // acumulados con el LCG del jar: c = c * 3 + 1013904223.
    pub fn tick(&mut self) {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks % 5 == 0 {
            self.fluir_liquidos(64);
        }
        self.unprocessed += (self.ancho * self.alto * self.fondo) as i32;
        let mut ticks = self.unprocessed / 200;
        self.unprocessed -= ticks * 200;
        // Level.tick del jar: shift y mascara de cada eje (potencias de dos).
        let mut sh_ancho = 1i32;
        while (1i32 << sh_ancho) < self.ancho as i32 {
            sh_ancho += 1;
        }
        let mut sh_alto = 1i32;
        while (1i32 << sh_alto) < self.alto as i32 {
            sh_alto += 1;
        }
        let mask_alto = self.alto as i32 - 1;
        let mask_ancho = self.ancho as i32 - 1;
        let mask_fondo = self.fondo as i32 - 1;
        while ticks > 0 {
            self.tick_rand = self.tick_rand.wrapping_mul(3).wrapping_add(1013904223);
            let n10 = self.tick_rand >> 2;
            let y = (n10 >> sh_ancho) & mask_alto;
            let x = n10 & mask_ancho;
            let z = (n10 >> (sh_ancho + sh_alto)) & mask_fondo;
            if x >= 0
                && y >= 0
                && z >= 0
                && (x as usize) < self.ancho
                && (y as usize) < self.alto
                && (z as usize) < self.fondo
            {
                let id = self.get(x, y, z);
                tiles::tick(self, id, x, y, z);
            }
            ticks -= 1;
        }
    }

    /// `g` del liquido de 0.0.19a: el agua no fluye a una celda con una
    /// esponja a menos de 2 bloques (cubo +/-2).
    fn hay_esponja_cerca(&self, x: i32, y: i32, z: i32) -> bool {
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    if self.get(x + dx, y + dy, z + dz) == tiles::ESPONJA {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Cola de liquidos de Level.tick: se procesa cada 5 ticks y solo las
    /// entradas que ya estaban al empezar la pasada (los vecinos nuevos van a
    /// la siguiente). El retardo de cada entrada baja una unidad por pasada:
    /// agua 0 (una capa cada 5 ticks) y lava 5 (una capa cada 30 ticks).
    /// `max` queda solo como tope de seguridad.
    fn fluir_liquidos(&mut self, max: usize) {
        let n = self.liquidos.len().min(max);
        let lote: Vec<(i32, i32, i32, u8)> = self.liquidos.drain(0..n).collect();
        for (x, y, z, retardo) in lote {
            self.liquidos_vistos.remove(&(x, y, z));
            if retardo > 0 {
                if self.liquidos.len() < 8192 && self.liquidos_vistos.insert((x, y, z)) {
                    self.liquidos.push((x, y, z, retardo - 1));
                }
                continue;
            }
            let id = self.get(x, y, z);
            if !tiles::es_liquido(id) {
                continue;
            }
            // Si ya toca el liquido contrario, se vuelve piedra y no fluye.
            if self.liquido_mezclado(x, y, z, id) {
                self.convertir_liquido_en_piedra(x, y, z);
                continue;
            }
            // Cae mientras tenga aire debajo. El agua se corta si la celda
            // esta a menos de 2 bloques de una esponja; la lava no.
            let mut base_z = z;
            let mut bajo = z - 1;
            loop {
                if bajo < 0 || self.get(x, y, bajo) != tiles::AIRE {
                    break;
                }
                if id == tiles::AGUA && self.hay_esponja_cerca(x, y, bajo) {
                    break;
                }
                if !self.set(x, y, bajo, id) {
                    break;
                }
                base_z = bajo;
                if bajo == 0 {
                    break;
                }
                bajo -= 1;
            }
            // El agua riega las cuatro caras laterales aunque haya caido; la
            // lava solo si no ha caido en esta pasada (g.a del jar).
            if id == tiles::AGUA || base_z == z {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if self.get(nx, ny, base_z) == tiles::AIRE {
                        if id == tiles::AGUA && self.hay_esponja_cerca(nx, ny, base_z) {
                            continue;
                        }
                        self.set(nx, ny, base_z, id);
                    }
                }
            }
        }
        // Si el jugador vacia un oceano entero, no dejamos una cola sin fin.
        if self.liquidos.len() > 8192 {
            self.liquidos.truncate(8192);
            self.liquidos_vistos = self
                .liquidos
                .iter()
                .map(|&(x, y, z, _)| (x, y, z))
                .collect();
        }
    }
}

// ------------------------------------------------------------ guardar/cargar
// Hasta 0.0.12a_03: GZIP del array de bloques tal cual. Desde 0.0.13a:
// GZIP( magic 0x271BB788, version 1, writeUTF(nombre), writeUTF(creador),
// writeLong(fecha), writeShort(width), writeShort(height), writeShort(depth),
// bloques ). El array sigue el orden (y * height + z) * width + x.

fn leer_utf(datos: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 2 > datos.len() {
        return None;
    }
    let len = u16::from_be_bytes([datos[*pos], datos[*pos + 1]]) as usize;
    *pos += 2;
    if *pos + len > datos.len() {
        return None;
    }
    let s = String::from_utf8(datos[*pos..*pos + len].to_vec()).ok()?;
    *pos += len;
    Some(s)
}

fn escribir_utf(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = u16::try_from(bytes.len()).expect("nombre de mundo demasiado largo");
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
}

// El jar usa ids separados para el agua/lava en reposo (9/11) y para sus
// versiones animadas (8/10). El motor del port solo tiene un agua y una lava,
// asi que al leer un level.dat de Java se normalizan y al escribir se vuelven
// a codificar como las variantes en reposo.
fn id_desde_java(id: u8) -> u8 {
    match id {
        9 => tiles::AGUA,
        10 | 11 => tiles::LAVA,
        12 => tiles::ARENA,
        13 => tiles::GRAVA,
        14 => tiles::MENA_ORO,
        15 => tiles::MENA_HIERRO,
        16 => tiles::MENA_CARBON,
        17 => tiles::TRONCO,
        18 => tiles::HOJAS,
        37 => tiles::DENTELEON,
        38 => tiles::ROSA,
        39 => tiles::CHAMPINON_MARRON,
        40 => tiles::CHAMPINON_ROJO,
        _ => id,
    }
}

fn id_a_java(id: u8) -> u8 {
    match id {
        tiles::AGUA => 9,
        tiles::LAVA => 11,
        tiles::ARENA => 12,
        tiles::GRAVA => 13,
        tiles::MENA_ORO => 14,
        tiles::MENA_HIERRO => 15,
        tiles::MENA_CARBON => 16,
        tiles::TRONCO => 17,
        tiles::HOJAS => 18,
        tiles::DENTELEON => 37,
        tiles::ROSA => 38,
        tiles::CHAMPINON_MARRON => 39,
        tiles::CHAMPINON_ROJO => 40,
        _ => id,
    }
}

/// Decodifica la cabecera de 0.0.13a. Devuelve None si el fichero no la tiene
/// o si el array de bloques no mide width*height*depth.
fn decodificar_cabecera(
    datos: &[u8],
) -> Option<(usize, usize, usize, Vec<u8>, String, String, i64)> {
    if datos.len() < 4 + 1 + 2 + 2 + 8 + 6 {
        return None;
    }
    let mut pos = 0usize;
    let magic = i32::from_be_bytes(datos[pos..pos + 4].try_into().ok()?);
    pos += 4;
    if magic != MAGIC_LEVEL {
        return None;
    }
    if datos[pos] != VERSION_LEVEL {
        return None;
    }
    pos += 1;
    let nombre = leer_utf(datos, &mut pos)?;
    let creador = leer_utf(datos, &mut pos)?;
    let creado = i64::from_be_bytes(datos[pos..pos + 8].try_into().ok()?);
    pos += 8;
    let ancho = u16::from_be_bytes([datos[pos], datos[pos + 1]]) as usize;
    pos += 2;
    let alto = u16::from_be_bytes([datos[pos], datos[pos + 1]]) as usize;
    pos += 2;
    let fondo = u16::from_be_bytes([datos[pos], datos[pos + 1]]) as usize;
    pos += 2;
    let largo = ancho.checked_mul(alto)?.checked_mul(fondo)?;
    if datos.len() - pos != largo {
        return None;
    }
    let mut blocks = datos[pos..].to_vec();
    for b in &mut blocks {
        *b = id_desde_java(*b);
    }
    Some((ancho, alto, fondo, blocks, nombre, creador, creado))
}

impl Nivel {
    fn codificar_cabecera(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(4 + 1 + 2 + 2 + 8 + 6 + self.blocks.len());
        out.extend_from_slice(&MAGIC_LEVEL.to_be_bytes());
        out.push(VERSION_LEVEL);
        escribir_utf(&mut out, &self.nombre);
        escribir_utf(&mut out, &self.creador);
        out.extend_from_slice(&self.creado.to_be_bytes());
        out.extend_from_slice(&(self.ancho as u16).to_be_bytes());
        out.extend_from_slice(&(self.alto as u16).to_be_bytes());
        out.extend_from_slice(&(self.fondo as u16).to_be_bytes());
        out.extend(self.blocks.iter().map(|b| id_a_java(*b)));
        out
    }

    pub(crate) fn save_at(&self, path: &Path) -> io::Result<()> {
        let datos = match self.formato {
            Formato::Crudo => self.blocks.clone(),
            Formato::Cabecera13a => self.codificar_cabecera(),
        };
        crate::world::save_gzip_atomic(path, &datos)
    }

    // GZIP normal, como el DataOutputStream(GZIPOutputStream) del original.
    pub fn save(&self) -> io::Result<()> {
        self.save_at(Path::new("level.dat"))
    }

    pub(crate) fn load_at(&mut self, path: &Path) -> Option<()> {
        let datos = crate::world::load_gzip_any(path)?;
        if let Some((ancho, alto, fondo, blocks, nombre, creador, creado)) =
            decodificar_cabecera(&datos)
        {
            self.ancho = ancho;
            self.alto = alto;
            self.fondo = fondo;
            self.blocks = blocks;
            // La luz no se guarda en level.dat: se recalcula como al generar, o
            // el mundo cargado saldria a oscuras. El mapa se redimensiona antes
            // porque el Nivel que carga pudo crearse con otro tamano.
            self.light = vec![0; ancho * alto];
            self.calc_light(0, 0, ancho, alto);
            self.nombre = nombre;
            self.creador = creador;
            self.creado = creado;
            self.formato = Formato::Cabecera13a;
            return Some(());
        }
        // Formato antiguo: solo bloques, sin dimensiones. Solo vale para el
        // tamaño con el que se construyó este Nivel.
        if datos.len() == self.ancho * self.alto * self.fondo {
            self.blocks.copy_from_slice(&datos);
            self.calc_light(0, 0, self.ancho, self.alto);
            return Some(());
        }
        None
    }

    // Lee cualquier level.dat gzip (también los del Java original): primero
    // prueba la cabecera de 0.0.13a y, si no, el formato crudo antiguo.
    pub fn load(&mut self) -> Option<()> {
        self.load_at(Path::new("level.dat"))
    }
}

// Semillas de los cuatro filtros. El original crea un Random distinto por filtro
// (semilla del reloj), asi que su mundo cambia en cada arranque; con RD_SEEDS se
// fijan para el careo contra el Java, que se parchea con las mismas.
fn semillas(seed: i64) -> [i64; 4] {
    if let Ok(v) = std::env::var("RD_SEEDS") {
        let n: Vec<i64> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
        if n.len() == 4 {
            return [n[0], n[1], n[2], n[3]];
        }
    }
    [
        seed,
        seed ^ 0x1234_5678,
        seed ^ 0x2468_ACE0,
        seed ^ 0x0F0F_0F0F,
    ]
}

#[cfg(test)]
mod tests_012 {
    use super::*;

    fn generar(seed: i64) -> Nivel {
        let mut n = Nivel::nuevo_vacio(seed, WIDTH, HEIGHT, DEPTH);
        n.generar_clasico_012(seed);

        n
    }

    #[test]
    fn el_agua_colocada_se_extiende() {
        let mut n = Nivel::nuevo_vacio(1, WIDTH, HEIGHT, DEPTH);
        for x in 8..13 {
            for y in 8..13 {
                n.set(x, y, 10, tiles::PIEDRA);
            }
        }
        n.set(10, 10, 11, tiles::AGUA);
        assert!(!n.liquidos.is_empty());
        n.fluir_liquidos(8);
        let agua = (8..13)
            .flat_map(|x| (8..13).map(move |y| (x, y)))
            .filter(|(x, y)| n.get(*x, *y, 11) == tiles::AGUA)
            .count();
        assert!(agua >= 2, "el agua no se extendio: {agua}");
    }

    #[test]
    fn el_agua_vecina_se_despierta_al_romper_un_bloque() {
        let mut n = Nivel::nuevo_vacio(1, WIDTH, HEIGHT, DEPTH);
        for x in 8..14 {
            for y in 8..14 {
                n.set(x, y, 10, tiles::PIEDRA);
            }
        }
        n.set(11, 10, 11, tiles::AGUA);
        n.set(12, 10, 11, tiles::PIEDRA);
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        // Romper la pared de al lado debe encolar el agua y hacerla entrar.
        n.set(12, 10, 11, tiles::AIRE);
        assert!(!n.liquidos.is_empty(), "romper al lado no despierta el agua");
        for _ in 0..4 {
            n.fluir_liquidos(8);
        }
        assert_eq!(n.get(12, 10, 11), tiles::AGUA);
    }

    #[test]
    fn el_agua_y_la_lava_se_convierten_en_piedra_al_tocarse() {
        // g.b del jar: el bloque que se acaba de poner es el que se vuelve
        // piedra, no el vecino que ya estaba.
        let mut n = Nivel::nuevo_vacio(1, 32, 32, 32);
        n.set(10, 10, 10, tiles::LAVA);
        n.set(11, 10, 10, tiles::AGUA);
        assert_eq!(n.get(11, 10, 10), tiles::PIEDRA);
        assert_eq!(n.get(10, 10, 10), tiles::LAVA);

        n.set(20, 20, 20, tiles::AGUA);
        n.set(21, 20, 20, tiles::LAVA);
        assert_eq!(n.get(21, 20, 20), tiles::PIEDRA);
        assert_eq!(n.get(20, 20, 20), tiles::AGUA);
    }

    #[test]
    fn la_024_siembra_flores_y_la_esponja_absorbe_agua() {
        // Flores sobre una pradera plana de hierba.
        let mut n = Nivel::nuevo_vacio(7, 64, 64, 32);
        for x in 0..64 {
            for y in 0..64 {
                n.set(x, y, 10, tiles::CESPED);
            }
        }
        n.sembrar_plantas(7);
        let flores = n
            .blocks
            .iter()
            .filter(|id| matches!(**id, tiles::DENTELEON | tiles::ROSA))
            .count();
        assert!(flores > 0, "la 0.0.24 no sembro ninguna flor");

        // Esponja: un cubo de agua de 5x5x5 desaparece con ella.
        let mut n = Nivel::nuevo_vacio(1, 16, 16, 16);
        for x in 5..10 {
            for y in 5..10 {
                for z in 5..10 {
                    n.set(x, y, z, tiles::AGUA);
                }
            }
        }
        n.set(7, 7, 7, tiles::ESPONJA);
        assert_eq!(n.get(7, 7, 7), tiles::ESPONJA, "la esponja se queda puesta");
        assert_eq!(n.get(5, 5, 5), tiles::AIRE);
        assert_eq!(n.get(9, 9, 9), tiles::AIRE);
    }

    #[test]
    fn los_liquidos_solo_avanzan_cada_cinco_ticks_de_nivel() {
        let mut n = Nivel::nuevo_vacio(1, 32, 32, 32);
        for x in 8..13 {
            for y in 8..13 {
                n.set(x, y, 10, tiles::PIEDRA);
            }
        }
        n.set(10, 10, 11, tiles::AGUA);
        for _ in 0..4 {
            n.tick();
        }
        let vecinos = [(9, 10), (11, 10), (10, 9), (10, 11)]
            .iter()
            .filter(|(x, y)| n.get(*x, *y, 11) == tiles::AGUA)
            .count();
        assert_eq!(vecinos, 0, "el agua no debe regarse antes del quinto tick");
        n.tick();
        let vecinos = [(9, 10), (11, 10), (10, 9), (10, 11)]
            .iter()
            .filter(|(x, y)| n.get(*x, *y, 11) == tiles::AGUA)
            .count();
        assert!(vecinos > 0, "al quinto tick la cola de Level.tick avanza");
    }

    #[test]
    fn la_lava_espera_cinco_pasadas_de_cola() {
        let mut n = Nivel::nuevo_vacio(1, 32, 32, 32);
        for x in 8..13 {
            for y in 8..13 {
                n.set(x, y, 10, tiles::PIEDRA);
            }
        }
        n.set(10, 10, 11, tiles::LAVA);
        for _ in 0..5 {
            n.fluir_liquidos(64);
        }
        assert!(
            (8..13).all(|x| (8..13).all(|y| (x, y) == (10, 10)
                || n.get(x, y, 11) != tiles::LAVA)),
            "la lava no debe extenderse en las primeras 5 pasadas (25 ticks)"
        );
        n.fluir_liquidos(64);
        let vecinos = [(9, 10), (11, 10), (10, 9), (10, 11)]
            .iter()
            .filter(|(x, y)| n.get(*x, *y, 11) == tiles::LAVA)
            .count();
        assert!(vecinos > 0, "a la sexta pasada (30 ticks) la lava avanza");
    }

    #[test]
    fn el_agua_no_entra_a_menos_de_dos_bloques_de_una_esponja() {
        let mut n = Nivel::nuevo_vacio(1, 32, 32, 32);
        for x in 0..20 {
            for y in 8..13 {
                n.set(x, y, 10, tiles::PIEDRA);
            }
        }
        n.set(1, 10, 11, tiles::AGUA);
        n.set(9, 10, 11, tiles::ESPONJA);
        for _ in 0..8 {
            n.fluir_liquidos(64);
        }
        // El agua avanza hasta (6,10,11); (7,10,11) esta a 2 bloques de la
        // esponja en (9,10,11) y el jar g() corta el flujo ahi.
        assert_eq!(n.get(6, 10, 11), tiles::AGUA);
        assert_eq!(n.get(7, 10, 11), tiles::AIRE, "la esponja corta el agua a 2 bloques");
    }

    #[test]
    fn quitar_la_esponja_despierta_los_liquidos_de_alrededor() {
        let mut n = Nivel::nuevo_vacio(1, 32, 32, 32);
        n.set(8, 10, 11, tiles::ESPONJA);
        n.set(10, 10, 11, tiles::AGUA);
        n.liquidos.clear();
        n.liquidos_vistos.clear();
        n.set(8, 10, 11, tiles::AIRE);
        assert!(
            !n.liquidos.is_empty(),
            "quitar la esponja despierta el agua a menos de 2 bloques"
        );
    }

    #[test]
    fn el_tick_aleatorio_usa_el_lcg_del_jar_y_una_de_cada_200_partes() {
        let mut n = Nivel::nuevo_vacio(1, 8, 8, 8);
        n.tick_rand = 12345;
        // 8*8*8 = 512 bloques: 512/200 = 2 elecciones aleatorias por tick.
        let mut esperado = 12345i32;
        for _ in 0..2 {
            esperado = esperado.wrapping_mul(3).wrapping_add(1013904223);
        }
        n.tick();
        assert_eq!(n.tick_rand, esperado, "LCG c = c*3 + 1013904223");
        assert_eq!(n.unprocessed, 512 - 400, "unprocessed/200, no /400");
    }

    #[test]
    fn la_siembra_024_solo_deja_setas_sobre_apoyos_validos() {
        // Pisos alternos de piedra y tierra, a oscuras: la siembra debe usar
        // la misma regla que el tick y no dejar setas sobre tierra.
        let mut n = Nivel::nuevo_vacio(11, 64, 64, 32);
        n.plantas_no_decauen = true;
        for l in n.light.iter_mut() {
            *l = 0;
        }
        for x in 0..64 {
            for y in 0..64 {
                for z in [10, 15, 20, 25] {
                    let suelo = if (x + y) % 2 == 0 {
                        tiles::PIEDRA
                    } else {
                        tiles::TIERRA
                    };
                    n.set(x, y, z, suelo);
                }
            }
        }
        n.sembrar_plantas(11);
        let mut setas = 0;
        for x in 0..64 {
            for y in 0..64 {
                for z in 1..32 {
                    if matches!(
                        n.get(x, y, z),
                        tiles::CHAMPINON_MARRON | tiles::CHAMPINON_ROJO
                    ) {
                        setas += 1;
                        assert!(
                            matches!(
                                n.get(x, y, z - 1),
                                tiles::PIEDRA | tiles::LADRILLO | tiles::GRAVA
                            ),
                            "seta en 0.24 sobre un apoyo que el tick no acepta"
                        );
                    }
                }
            }
        }
        assert!(setas > 0, "la siembra de 0.24 no dejo ninguna seta");
    }

    #[test]
    fn el_012_tiene_bedrock_agua_y_lava() {
        let n = generar(12345);
        let mut agua = 0usize;
        let mut lava = 0usize;
        let mut agua_pos = None;
        let mut lava_pos = None;
        let mut agua_playa = Vec::new();
        let mut lava_aire = Vec::new();
        for x in 0..n.ancho {
            for y in 0..n.alto {
                assert_eq!(n.get(x as i32, y as i32, 0), tiles::BEDROCK);
                for z in 0..n.fondo {
                    match n.get(x as i32, y as i32, z as i32) {
                        tiles::AGUA => {
                            agua += 1;
                            if agua_pos.is_none()
                                && z + 1 < n.fondo
                                && n.get(x as i32, y as i32, z as i32 + 1) == tiles::AIRE
                            {
                                agua_pos = Some((x, y, z));
                            }
                            if agua_playa.len() < 8
                                && z + 1 < n.fondo
                                && n.get(x as i32, y as i32, z as i32 + 1) == tiles::AIRE
                                && (x > 20 && x < 236 && y > 20 && y < 236)
                            {
                                agua_playa.push((x, y, z));
                            }
                        }
                        tiles::LAVA => {
                            lava += 1;
                            if lava_pos.is_none() {
                                lava_pos = Some((x, y, z));
                            }
                            if lava_aire.len() < 8
                                && z + 1 < n.fondo
                                && n.get(x as i32, y as i32, z as i32 + 1) == tiles::AIRE
                            {
                                lava_aire.push((x, y, z));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        println!("012 agua_playa={agua_playa:?} lava_aire={lava_aire:?}");
        println!("012 agua={agua} lava={lava} agua_pos={agua_pos:?} lava_pos={lava_pos:?}");
        assert!(agua > 10_000, "muy poca agua: {agua}");
        assert!(lava > 100, "muy poca lava: {lava}");
        assert!(agua_pos.is_some());
        assert!(lava_pos.is_some());
    }

    #[test]
    fn el_013a03_no_genera_lava_sobre_el_mar() {
        let mut n = Nivel::nuevo_vacio(12345, WIDTH, HEIGHT, DEPTH);
        n.generar_clasico_012_con(12345, false);
        let mut lava_bajo = 0usize;
        for x in 0..n.ancho {
            for y in 0..n.alto {
                for z in 0..n.fondo {
                    if n.get(x as i32, y as i32, z as i32) == tiles::LAVA {
                        assert!((z as i32) < SEA_LEVEL, "lava sobre el mar en {x},{y},{z}");
                        lava_bajo += 1;
                    }
                }
            }
        }
        assert!(lava_bajo > 0, "no queda lava en las cuevas: {lava_bajo}");
    }

    #[test]
    fn el_013a_dev_es_plano_largo_y_sin_lava_superficial() {
        let n = Nivel::new_013a_dev(12345);
        assert_eq!((n.ancho, n.alto, n.fondo), (32, 512, 64));
        let mut lava = 0;
        for x in 0..n.ancho {
            for y in 0..n.alto {
                assert_eq!(n.get(x as i32, y as i32, 32), tiles::CESPED);
                assert_eq!(n.get(x as i32, y as i32, 31), tiles::TIERRA);
                assert_eq!(n.get(x as i32, y as i32, 22), tiles::TIERRA);
                for z in 0..n.fondo {
                    let id = n.get(x as i32, y as i32, z as i32);
                    if z > 32 {
                        assert_eq!(id, tiles::AIRE, "bloque sobre el plano en {x},{y},{z}");
                    }
                    if id == tiles::LAVA {
                        lava += 1;
                    }
                }
            }
        }
        assert!(lava > 0, "la build documenta lava en las cuevas");
    }

    #[test]
    fn la_cabecera_013a_guarda_dimensiones_y_bloques() {
        let dir = std::env::temp_dir().join(format!(
            "rustium-cabecera-{}-{}",
            std::process::id(),
            ahora_millis()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("level.dat");
        let mut n = Nivel::nuevo_vacio(7, 32, 512, 64);
        n.formato = Formato::Cabecera13a;
        n.nombre = "A Nice World".to_string();
        n.creador = "noname".to_string();
        n.blocks[0] = tiles::PIEDRA;
        let ultimo = n.blocks.len() - 1;
        n.blocks[ultimo] = tiles::CESPED;
        n.save_at(&path).unwrap();

        let mut leido = Nivel::nuevo_vacio(0, 1, 1, 1);
        leido.load_at(&path).unwrap();
        assert_eq!((leido.ancho, leido.alto, leido.fondo), (32, 512, 64));
        assert_eq!(leido.formato, Formato::Cabecera13a);
        assert_eq!(leido.nombre, "A Nice World");
        assert_eq!(leido.creador, "noname");
        assert_eq!(leido.get(0, 0, 0), tiles::PIEDRA);
        assert_eq!(leido.blocks, n.blocks);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_cabecera_normaliza_los_ids_de_liquidos_del_jar() {
        let mut n = Nivel::nuevo_vacio(0, 2, 2, 2);
        n.formato = Formato::Cabecera13a;
        let agua = n.blocks.len() - 2;
        let lava = n.blocks.len() - 1;
        n.blocks[agua] = tiles::AGUA;
        n.blocks[lava] = tiles::LAVA;
        let datos = n.codificar_cabecera();
        let (_, _, _, bloques, _, _, _) = decodificar_cabecera(&datos).unwrap();
        assert_eq!(bloques[agua], tiles::AGUA);
        assert_eq!(bloques[lava], tiles::LAVA);
        // En el archivo viajan como calmWater/calmLava del jar.
        let inicio = datos.len() - n.blocks.len();
        assert_eq!(datos[inicio + agua], 9);
        assert_eq!(datos[inicio + lava], 11);
    }

    #[test]
    fn la_014_siembra_playas_menas_y_arboles() {
        // Generar sin pasar por load(): en el directorio del proyecto puede
        // haber un level.dat de pruebas que taparia el mundo nuevo.
        let mut n = Nivel::vacio(12_345, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        n.generar_clasico_014_con(12_345, Copa::Cuadrada, false);
        let mut arena = 0;
        let mut menas = 0;
        let mut troncos = 0;
        let mut hojas = 0;
        for &b in &n.blocks {
            match b {
                tiles::ARENA => arena += 1,
                tiles::MENA_ORO | tiles::MENA_HIERRO | tiles::MENA_CARBON => menas += 1,
                tiles::TRONCO => troncos += 1,
                tiles::HOJAS => hojas += 1,
                _ => {}
            }
        }
        assert!(arena > 0, "la 0.0.14a tiene playas de arena");
        assert!(menas > 0, "la 0.0.14a tiene menas");
        assert!(troncos > 0, "la 0.0.14a tiene arboles");
        assert!(hojas > troncos, "cada tronco lleva su copa de hojas");
    }

    #[test]
    fn la_arena_y_la_grava_caen_hasta_el_fondo() {
        let mut n = Nivel::nuevo_vacio(0, 4, 4, 8);
        n.set(1, 1, 0, tiles::PIEDRA);
        n.set(1, 1, 6, tiles::ARENA);
        assert_eq!(n.get(1, 1, 1), tiles::ARENA);
        assert_eq!(n.get(1, 1, 6), tiles::AIRE);
        // La grava tambien, y al quitar el soporte cae lo que tenga encima.
        n.set(2, 2, 0, tiles::PIEDRA);
        n.set(2, 2, 1, tiles::GRAVA);
        n.set(2, 2, 2, tiles::GRAVA);
        assert_eq!(n.get(2, 2, 1), tiles::GRAVA);
        n.set(2, 2, 0, tiles::AIRE);
        assert_eq!(n.get(2, 2, 0), tiles::GRAVA);
    }

    #[test]
    fn la_copa_de_los_arboles_de_014a_es_cuadrada() {
        let mut n = Nivel::vacio(12_345, WIDTH, HEIGHT, DEPTH, Formato::Cabecera13a);
        n.generar_clasico_014_con(12_345, Copa::Cuadrada, false);
        let mut copas = 0;
        for x in 1..(n.ancho - 1) {
            for y in 1..(n.alto - 1) {
                for z in 1..(n.fondo - 1) {
                    if n.get(x as i32, y as i32, z as i32) != tiles::HOJAS {
                        continue;
                    }
                    if n.get(x as i32, y as i32, z as i32 + 1) != tiles::AIRE {
                        continue;
                    }
                    let mut completa = true;
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            if n.get((x as i32) + dx, (y as i32) + dy, z as i32) != tiles::HOJAS {
                                completa = false;
                            }
                        }
                    }
                    if completa {
                        copas += 1;
                    }
                }
            }
        }
        assert!(copas > 0, "la copa superior debe ser un 3x3 completo");
    }

    #[test]
    fn el_spawn_de_la_025_sale_de_find_spawn() {
        // getHighestTile es la cota del primer hueco encima del suelo: el agua
        // no cuenta como suelo y una columna vacia da 0, como el jar.
        let mut n = Nivel::nuevo_vacio(3, 64, 64, 32);
        for x in 0..64 {
            for y in 0..64 {
                n.set(x, y, 8, tiles::TIERRA);
            }
        }
        assert_eq!(n.get_highest_tile(10, 10), 9);
        n.set(10, 10, 9, tiles::AGUA);
        assert_eq!(n.get_highest_tile(10, 10), 9);
        n.set(10, 10, 8, tiles::AIRE);
        assert_eq!(n.get_highest_tile(10, 10), 0);

        // Un mapa generado: el punto cae en el cuarto central y nunca por
        // debajo del nivel del mar (findSpawn repite hasta encontrar seco).
        let mut m = generar(11);
        for _ in 0..20 {
            let (x, z, y) = m.find_spawn();
            assert!(x >= WIDTH as i32 / 4 && x < (WIDTH as i32 * 3) / 4);
            assert!(y >= HEIGHT as i32 / 4 && y < (HEIGHT as i32 * 3) / 4);
            assert!(z > SEA_LEVEL);
            assert_eq!(m.get_highest_tile(x, y), z);
        }

        // Con la mitad central inundada no hay sitio seco y deja -100. Se
        // escribe directo para que la regla de mezcla agua/lava no deje
        // columnas de piedra en medio del lago.
        for x in WIDTH as i32 / 4..(WIDTH as i32 * 3) / 4 {
            for y in HEIGHT as i32 / 4..(HEIGHT as i32 * 3) / 4 {
                for z in 0..DEPTH as i32 {
                    let i = m.idx(x as usize, y as usize, z as usize);
                    m.blocks[i] = tiles::AGUA;
                }
            }
        }
        m.calc_light(0, 0, m.ancho, m.alto);
        let (_, z, _) = m.find_spawn();
        assert_eq!(z, -100);
    }

}

impl Nivel {
    // RD_DUMP=1 escribe bloques y luces como los vuelca el Java parcheado.
    fn volcar_si_toca(&self) {
        if std::env::var("RD_DUMP").is_err() {
            return;
        }
        let _ = std::fs::write("bloques_port.raw", &self.blocks);
        let mut luces = Vec::with_capacity(self.light.len() * 4);
        for l in &self.light {
            luces.extend_from_slice(&l.to_be_bytes());
        }
                let _ = std::fs::write("luces_port.raw", &luces);
    }
}

/// Careo del terreno 0.25 contra el jar original, bloque a bloque.
///
/// Los volcados se generan con `tmp/careo025/Dump025.java` (ver ese archivo) y
/// se leen de `tmp/careo025/jar_a.bin` y `jar_b.bin`; sin ellos el test no
/// falla, solo avisa. El jar parcheado con `SeedLevel.java` fija tambien el
/// `Random` del Level (los arboles), asi que las dos corridas dan lo mismo y se
/// puede exigir `RD_CAREO025_STRICT=1` al 100%. Los ids del jar se normalizan
/// con `id_desde_java` (agua y lava en reposo/en movimiento, plantas).
#[cfg(test)]
mod careo_025_jar {
    use super::*;
    use std::path::Path;

    /// Formato de Dump025.java: "J025", ancho, alto, fondo, agua, n, bloques.
    fn leer_jar(ruta: &Path) -> (usize, usize, usize, i32, Vec<u8>) {
        let d = std::fs::read(ruta).unwrap_or_else(|e| panic!("{}: {e}", ruta.display()));
        assert_eq!(&d[0..4], b"J025");
        let le = |o: usize| i32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]);
        let (w, h, p) = (le(4) as usize, le(8) as usize, le(12) as usize);
        let agua = le(16);
        assert_eq!(le(20) as usize, d.len() - 24);
        (w, h, p, agua, d[24..].to_vec())
    }

    #[test]
    fn el_terreno_025_se_compara_con_el_jar_bloque_a_bloque() {
        let dir = std::env::var("RD_CAREO025").unwrap_or_else(|_| "tmp/careo025".into());
        let (ra, rb) = (Path::new(&dir).join("jar_a.bin"), Path::new(&dir).join("jar_b.bin"));
        if !ra.exists() || !rb.exists() {
            eprintln!("careo 0.25: faltan los volcados del jar en {dir}");
            return;
        }
        let (w, h, p, agua, ja) = leer_jar(&ra);
        let (_, _, _, _, jb) = leer_jar(&rb);
        let jb: Vec<u8> = jb.iter().map(|&b| id_desde_java(b)).collect();
        let semilla: i64 = std::env::var("RD_CAREO025_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1234567);
        let nivel = Nivel::generar_024(semilla);
        assert_eq!((nivel.ancho, nivel.alto, nivel.fondo), (w, h, p));
        assert_eq!(ja.len(), nivel.blocks.len());
        let ja: Vec<u8> = ja.iter().map(|&b| id_desde_java(b)).collect();
        if std::env::var("RD_CAREO025_DEBUG").is_ok() {
            let _ = std::fs::write(Path::new(&dir).join("port.bin"), &nivel.blocks);
        }

        let mut nucleo = 0usize;
        let mut iguales = 0usize;
        let mut distintos = 0usize;
        let mut pares: std::collections::HashMap<(u8, u8), usize> = Default::default();
        let mut capas = vec![(0usize, 0usize); p];
        let mut muestra = Vec::new();
        for i in 0..ja.len() {
            if ja[i] != jb[i] {
                continue;
            }
            nucleo += 1;
            capas[i / (w * h)].0 += 1;
            if ja[i] == nivel.blocks[i] {
                iguales += 1;
            } else {
                distintos += 1;
                capas[i / (w * h)].1 += 1;
                *pares.entry((ja[i], nivel.blocks[i])).or_insert(0) += 1;
                if muestra.len() < 12 {
                    muestra.push((i % w, (i / w) % h, i / (w * h), ja[i], nivel.blocks[i]));
                }
            }
        }

        let pct = |n: usize| n as f64 * 100.0 / nucleo as f64;
        println!("careo 0.25, semilla {semilla}: jar {w}x{h}x{p}, agua {agua}");
        println!(
            "nucleo determinista (igual en las 2 corridas del jar): {nucleo} de {} ({:.2}%)",
            ja.len(),
            nucleo as f64 * 100.0 / ja.len() as f64
        );
        println!("bloques iguales al jar: {iguales} ({:.2}%)", pct(iguales));
        println!("bloques distintos: {distintos} ({:.2}%)", pct(distintos));

        let mut top: Vec<_> = pares.iter().collect();
        top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for ((jar, port), n) in top.iter().take(10) {
            println!("  jar {jar:3} -> port {port:3}: {n} celdas ({:.2}%)", pct(**n));
        }
        println!("primeras diferencias (x, y, z, jar, port): {muestra:?}");

        // Columnas enteras identicas y desvio de la cota superior: un bloque de
        // desnivel cambia 2 celdas por columna, y eso no es "otro terreno".
        let mut col_iguales = 0usize;
        let mut cota_iguales = 0usize;
        let mut suma_desvio = 0i64;
        for x in 0..w {
            for z in 0..h {
                let mut igual = true;
                let (mut cj, mut cp) = (-1i32, -1i32);
                for y in (0..p).rev() {
                    let i = (y * h + z) * w + x;
                    igual &= ja[i] == nivel.blocks[i];
                    if cj < 0 && ja[i] != 0 {
                        cj = y as i32;
                    }
                    if cp < 0 && nivel.blocks[i] != 0 {
                        cp = y as i32;
                    }
                }
                col_iguales += igual as usize;
                let d = (cj - cp).abs();
                cota_iguales += (d == 0) as usize;
                suma_desvio += d as i64;
            }
        }
        println!(
            "columnas de {}x{}: {col_iguales} identicas ({:.2}%), cota igual en {cota_iguales} ({:.2}%), desvio medio de cota {:.2} bloques",
            w, h,
            col_iguales as f64 * 100.0 / (w * h) as f64,
            cota_iguales as f64 * 100.0 / (w * h) as f64,
            suma_desvio as f64 / (w * h) as f64
        );
        for (z, (n, m)) in capas.iter().enumerate() {
            if *m > 0 {
                println!("  capa {z:2}: {n} celdas del nucleo, {m} distintas ({:.2}%)", pct(*m));
            }
        }

        if std::env::var("RD_CAREO025_STRICT").is_ok() {
            assert_eq!(distintos, 0, "el terreno del port no coincide con el jar 0.25");
        }
    }

    // 0.0.12a: `Level.isSolidTile` devuelve true fuera del mundo, asi que el
    // jugador ya no puede salir por el borde (wiki Java Edition Classic 0.0.12a).
    #[test]
    fn el_borde_del_mundo_es_solido_desde_la_012a() {
        for mut n in [Nivel::new_clasico_012(1), Nivel::new_clasico_014a08(1)] {
            n.blocks.iter_mut().for_each(|b| *b = 0);
            let bb = BlockBox { x0: -0.3, x1: 0.3, y0: 8.0, y1: 9.8, z0: 8.0, z1: 8.6 };
            let cajas = n.cubes(&bb);
            assert!(!cajas.is_empty(), "falta la pared invisible en el borde");
            let pared = &cajas[0];
            assert!(pared.x1 <= 0.0 && bb.x0 < pared.x1, "la pared no cubre el borde");
        }
    }

    #[test]
    fn la_losa_de_027_devuelve_media_caja_de_colision() {
        let mut n = Nivel::nuevo_vacio(0, 8, 8, 8);
        n.set(2, 2, 2, tiles::LOSA_MITAD);
        let bb = BlockBox { x0: 2.0, x1: 2.9, y0: 2.0, y1: 2.9, z0: 2.0, z1: 2.9 };
        let cajas = n.cubes(&bb);
        assert_eq!(cajas.len(), 1);
        assert!((cajas[0].z1 - 2.5).abs() < 1e-5);
        // La losa doble ocupa el cubo entero.
        n.set(2, 2, 2, tiles::LOSA);
        let cajas = n.cubes(&bb);
        assert!((cajas[0].z1 - 3.0).abs() < 1e-5);
    }
}

