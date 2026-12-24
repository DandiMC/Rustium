// Juego de la familia rd-160052 / rd-20090515 / rd-161348 (RubyDung).
//
// Es el mismo codigo para las tres: rd-161348 es el mismo jar que rd-20090515 y
// rd-160052 solo se diferencia en que no define el tile "Bush", que ni el
// generador ni el jugador colocan nunca.
//
// Fiel a RubyDung.java: 10 zombis al empezar, elegir bloque con 1/2/3/4/6,
// G suelta un zombi, Enter guarda level.dat, clic derecho rompe (con 64
// particulas) y el izquierdo coloca el bloque elegido.

use super::red;
use super::pieles::Piel;
use super::item::Item;
use super::level::Nivel;
use super::tnt::Tnt;
use super::mesh;
use super::particula::{self, Particula};
use super::sonido::Sonido;
use super::tiles;
use crate::entity::{randf, Fisica, TipoMob, Zombie};
use crate::render::{tamano_inicial, Renderer, Vertex};
use crate::world::{BlockBox, Mundo};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{
    DeviceEvent, ElementState, KeyEvent, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const SPAWN_SEED: i64 = 12345;
// Las Classic usan Timer(20.0f); cada tick es 1/20 de segundo, no 1/60.
const TPS: f32 = 20.0;

/// Cuantos ticks de 20 Hz toca simular en este frame. Mismo acumulador que
/// el Timer del jar: dt se suma en segundos y cada 0.05 s sale un tick, asi
/// que dibujar a 60 fps no acelera ni frena a los mobs.
fn pasos_de_tick(tick_acc: &mut f32, dt: f32, pausa: bool) -> i32 {
    if !pausa {
        *tick_acc += dt;
    }
    let mut steps = if pausa { 0 } else { (*tick_acc * TPS) as i32 };
    if steps > 100 {
        steps = 100;
    }
    *tick_acc -= steps as f32 / TPS;
    steps
}
// RD_SMOKE: abre una ventana pequena, coloca un zombi delante de la camara y
// cierra sola tras unos frames. Es el arnes del test de regresion del renderer.
const SMOKE_FRAMES: u32 = 12;

/// Frames del arnes de humo. RD_SMOKE_FRAMES lo alarga para capturas con los
/// mobs ya asentados; sin la variable se queda en los 12 de siempre.
fn smoke_frames() -> u32 {
    std::env::var("RD_SMOKE_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n >= 2)
        .unwrap_or(SMOKE_FRAMES)
}

/// Windows entrega tamanos virtualizados mientras el proceso no declara su
/// DPI: con el escritorio al 125 %, la ventana acaba midiendo 1218x1299
/// pixeles pero winit informa 974x1039, la swapchain solo cubre esa esquina
/// (franja muerta a la derecha y abajo) y el HUD queda recortado por arriba.
/// Declararse per-monitor hace que inner_size devuelva los pixeles reales.
pub fn declarar_dpi_aware() {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SetProcessDpiAwarenessContext(ctx: isize) -> i32;
            fn SetProcessDPIAware() -> i32;
        }
        // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
        const PER_MONITOR_V2: isize = -4;
        // Si el sistema es anterior a Windows 10 1703, cae a la API de Vista.
        unsafe {
            if SetProcessDpiAwarenessContext(PER_MONITOR_V2) == 0 {
                SetProcessDPIAware();
            }
        }
    }
}

/// Caja del recorrido de una flecha en un tick, para el impacto contra
/// entidades: Arrow se mueve en subpasos de 0.2 y usa `bb.expand`, asi que el
/// barrido es la caja de la flecha (0.1 de medio lado) estirada entre las dos
/// posiciones.
fn barrido(x0: f32, y0: f32, z0: f32, x1: f32, y1: f32, z1: f32) -> BlockBox {
    BlockBox {
        x0: x0.min(x1) - 0.1,
        x1: x0.max(x1) + 0.1,
        y0: y0.min(y1) - 0.1,
        y1: y0.max(y1) + 0.1,
        z0: z0.min(z1) - 0.1,
        z1: z0.max(z1) + 0.1,
    }
}

// Altura de la superficie de una columna (primer bloque no aire + 1). Los mobs
// de la familia legacy aparecen apoyados en el terreno.
/// Quien mato al mob, o sea la `Entity` que llega a `Mob.die(entity)`: solo el
/// jugador suma puntos (`Player.awardKillScore`); `Entity.awardKillScore` de un
/// mob esta vacio y `die(null)` (lava, ahogo) no da nada.
#[derive(Clone, Copy)]
enum Asesino {
    Nadie,
    Jugador,
    Mob,
}

fn altura_superficie(nivel: &Nivel, x: f32, y: f32) -> f32 {
    let (bx, by) = (x.floor() as i32, y.floor() as i32);
    let mut z = nivel.fondo as i32 - 1;
    while z > 0 && nivel.get(bx, by, z) == 0 {
        z -= 1;
    }
    (z + 1) as f32
}

/// Punto para las capturas del arnes (RD_SMOKE_FOTO): una columna seca, con el
/// cielo libre encima y una explanada alrededor. Devuelve (x, y, yaw) mirando
/// hacia la explanada. Antes la camara heredaba el punto de aparicion aleatorio
/// y salia dentro de una pared, bajo el agua o con el jugador hundido.
fn sitio_foto(nivel: &Nivel, x0: f32, y0: f32) -> Option<(f32, f32, f32)> {
    let seco = |x: f32, y: f32| -> Option<i32> {
        let (bx, by) = (x.floor() as i32, y.floor() as i32);
        if bx < 1 || by < 1 || bx >= nivel.ancho as i32 - 1 || by >= nivel.alto as i32 - 1 {
            return None;
        }
        let s = altura_superficie(nivel, x, y) as i32;
        if s < 2 || s + 3 >= nivel.fondo as i32 {
            return None;
        }
        if tiles::es_liquido(nivel.get(bx, by, s - 1)) {
            return None;
        }
        for dz in 0..3 {
            if nivel.get(bx, by, s + dz) != tiles::AIRE {
                return None;
            }
        }
        Some(s)
    };
    for r in 0..=24 {
        let pasos = (8 * r).max(1);
        for k in 0..pasos {
            let a = k as f32 * std::f32::consts::TAU / pasos as f32;
            let cx = x0 + a.cos() * r as f32 * 2.0 + 0.5;
            let cy = y0 + a.sin() * r as f32 * 2.0 + 0.5;
            let Some(s) = seco(cx, cy) else { continue };
            for d in 0..4 {
                let b = d as f32 * std::f32::consts::FRAC_PI_2;
                let (dx, dy) = (b.cos(), b.sin());
                let llano = (2..=5).all(|dist| {
                    match seco(cx + dx * dist as f32, cy + dy * dist as f32) {
                        Some(t) => (t - s).abs() <= 1,
                        None => false,
                    }
                });
                if llano {
                    return Some((cx, cy, dx.atan2(-dy).to_degrees()));
                }
            }
        }
    }
    None
}

// Chunks que hay que reconstruir al tocar un bloque (o dos: el apuntado y el
// de la cara donde se coloca). Se marca la celda y sus vecinas, como
// LevelRenderer.setDirty, y se recorta al mundo.
fn chunks_tocados(
    ancho: usize,
    alto: usize,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> (usize, usize, usize, usize) {
    let nx = ancho / mesh::CHUNK;
    let ny = alto / mesh::CHUNK;
    (
        ((x0.min(x1) - 1).max(0) as usize / mesh::CHUNK).min(nx - 1),
        ((x0.max(x1) + 1).max(0) as usize / mesh::CHUNK).min(nx - 1),
        ((y0.min(y1) - 1).max(0) as usize / mesh::CHUNK).min(ny - 1),
        ((y0.max(y1) + 1).max(0) as usize / mesh::CHUNK).min(ny - 1),
    )
}

// Teclas de seleccion de bloque de RubyDung: 1=piedra, 2=tierra, 3=ladrillo,
// 4=madera y 6=arbusto. El Java compara Keyboard.getEventKey() con 2,3,4,5,7,
// pero esos son los keycodes de LWJGL de las teclas fisicas 1,2,3,4,6
// (Keyboard.KEY_1=2 ... KEY_4=5, KEY_6=7). El arbusto entra en rd-161348 y
// la 6 sigue siendo suya en todo Classic hasta 0.0.13a: los jars de
// c0.0.12a-dev y c0.0.13a_03 hacen `paintTexture = 6` con KEY_6.
fn bloque_para_tecla(version: &str, tecla: &str) -> Option<u8> {
    // c0.0.14a estrena nueve teclas. El orden sale del jar (c.java: `q = C[j]`
    // con KEY_1..KEY_9 = 2..10): piedra(1), tierra(3), adoquin(4),
    // tablones(5), arbusto(6), tronco(17), hojas(18), arena(12) y grava(13).
    // O sea que la 6 pasa del arbusto al tronco y el arbusto baja a la 5.
    if es_familia_014(version) {
        return match tecla {
            "1" => Some(tiles::PIEDRA),
            "2" => Some(tiles::TIERRA),
            "3" => Some(tiles::LADRILLO),
            "4" => Some(tiles::MADERA),
            "5" => Some(tiles::ARBUSTO),
            "6" => Some(tiles::TRONCO),
            "7" => Some(tiles::HOJAS),
            "8" => Some(tiles::ARENA),
            "9" => Some(tiles::GRAVA),
            _ => None,
        };
    }
    match tecla {
        "1" => Some(tiles::PIEDRA),
        "2" => Some(tiles::TIERRA),
        "3" => Some(tiles::LADRILLO),
        "4" => Some(tiles::MADERA),
        "6" if version == "rd-161348"
            || version == "c0.0.11a"
            || es_clasico_con_liquidos(version) =>
        {
            Some(tiles::ARBUSTO)
        }
        _ => None,
    }
}

pub fn correr(version: &'static str) {
    correr_modo(version, Modo::Legacy);
}

/// Construye el `App` de una build sin abrir ventana. Lo usa el menu de
/// arranque del telefono: el bucle de winit ya existe y se le pasa despues.
/// La tabla repite lo que cada binario de `src/bin` pide a su `correr_*`.
pub fn preparar(version: &'static str) -> App {
    match version {
        "rd-20090515" | "rd-160052" | "rd-161348" => App::new(version, Modo::Legacy),
        "mc-161607" => preparar_reconstruida(version, true, false, false),
        "mc-161616" | "mc-161625" | "mc-161648" => {
            preparar_reconstruida(version, true, false, true)
        }
        "c0.0.3a" => preparar_reconstruida(version, false, true, false),
        "c0.0.9a" => preparar_clasico(version, 640, 480, false),
        "c0.0.10a" => preparar_clasico(version, 640, 480, true),
        "c0.0.11a" => preparar_clasico(version, 854, 480, true),
        "c0.0.12a" | "c0.0.12a_01" | "c0.0.12a_02" | "c0.0.12a_03" => {
            preparar_clasico(version, 640, 480, true)
        }
        "c0.0.13a" | "c0.0.13a_03" => preparar_clasico(version, 854, 480, true),
        "0.28_01" | "0.29" | "0.29_01" | "0.29_02" | "0.30-c" | "0.30_01c" => {
            preparar_tardio(version)
        }
        "0.30-s" => preparar_030s(),
        v if es_familia_014(v) => preparar_014(v),
        // Sin tabla (no deberia llegar): Classic con los valores por defecto.
        v => preparar_clasico(v, 854, 480, true),
    }
}

/// Nombre del jugador: lo escribe el menu del telefono en `RD_NOMBRE` (se
/// guarda en config.txt). Sin nombre, el de siempre.
pub fn nombre_jugador() -> String {
    std::env::var("RD_NOMBRE")
        .ok()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Jugador".to_string())
}

/// Nombres de los trozos de la tira base de pieles para una version: indice 0
/// = jugador (char.png), luego los mobs que dibuja esa build y la armadura al
/// final. Los jugadores remotos de la red ocupan trozos detras de esta base.
fn nombres_piel(version: &'static str) -> Vec<&'static str> {
    let mut nombres = vec![
        "char.png",
        "mob/zombie.png",
        "mob/skeleton.png",
        "mob/creeper.png",
        "mob/pig.png",
    ];
    // La arana aparece en 0.27; su piel va despues de las cinco de 0.25 para
    // que los desplazamientos de piel de los demas no cambien.
    if es_027_o_030_s(version) || es_tardia(version) {
        nombres.push("mob/spider.png");
    }
    // La oveja y su lana van al final; antes la tira se quedaba en cinco
    // pieles y la oveja muestreaba fuera de rango.
    if es_030_s(version) || es_tardia(version) {
        nombres.push("mob/sheep.png");
        nombres.push("mob/sheep_fur.png");
    }
    // HumanoidMob dibuja el modelo `humanoid.armor` con armor/plate.png.
    if es_supervivencia(version) || es_tardia(version) {
        nombres.push("armor/plate.png");
    }
    nombres
}

fn preparar_clasico(
    version: &'static str,
    ancho: u32,
    alto: u32,
    escape_libera: bool,
) -> App {
    let mut app = App::new(version, Modo::Clasico);
    app.tamano = tamano_inicial((ancho, alto));
    app.escape_libera = escape_libera;
    app
}

fn preparar_reconstruida(
    version: &'static str,
    escape_libera: bool,
    mostrar_version: bool,
    eje_y: bool,
) -> App {
    let mut app = preparar_clasico(version, 1024, 768, escape_libera);
    app.contador = false;
    app.modo_edicion = false;
    app.mostrar_version = mostrar_version;
    app.eje_y = eje_y;
    app
}

fn preparar_014(version: &'static str) -> App {
    tiles::usar_atlas_014();
    std::env::set_var("RD_ATLAS_VERSION", version);
    preparar_clasico(version, 854, 480, true)
}

fn preparar_tardio(version: &'static str) -> App {
    tiles::usar_atlas_014();
    tiles::usar_atlas_025();
    tiles::usar_crecimiento_arboles(version == "0.28_01");
    std::env::set_var("RD_ATLAS_VERSION", version);
    preparar_clasico(version, 854, 480, true)
}

fn preparar_030s() -> App {
    tiles::usar_atlas_014();
    tiles::usar_atlas_025();
    tiles::usar_crecimiento_arboles(true);
    std::env::set_var("RD_ATLAS_VERSION", "0.30-s");
    preparar_clasico("0.30-s", 854, 480, true)
}

/// c0.0.11a, la primera Classic: mismo motor, pero el mundo sale de LevelGen
/// con NoiseMap, y los clics funcionan como alli (el izquierdo rompe o pinta
/// segun el modo que cambia el derecho).
pub fn correr_clasico(version: &'static str) {
    // c0.0.11a abre a 854x480: el main del jar hace
    // `new Minecraft(null, 854, 480, false)`.
    // 0.0.12a y sus reuploads abren a 640x480: el applet de _03 crea el
    // lienzo con `new c(canvas, 640, 480, false)` y el constructor de c fija
    // a=640 y b=480 sin mirar los argumentos; el jar de desarrollo tambien
    // pide 640x480. (El main del jar de desarrollo usa 854x480, pero la
    // version publicada solo se servia como applet.)
    let app = preparar(version);
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut { app }).unwrap();
}

/// c0.0.14a: misma ventana que 0.0.13a (854x480), pero con el atlas nuevo,
/// las nueve teclas de bloque y los bloques que caen.
pub fn correr_clasico_014() {
    correr_clasico_014_familia("c0.0.14a");
}

/// 0.0.14a y sus continuaciones (0.0.14a_08 y la familia 0.0.15a): misma
/// ventana que 0.0.13a, atlas de 0.0.14a y selector de nueve bloques.
pub fn correr_clasico_014_familia(version: &'static str) {
    let app = preparar(version);
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut { app }).unwrap();
}

/// 0.28-0.30 creativo (Late Classic): el jar se publica en modo creativo, abre
/// a 854x480 y usa el atlas de 0.27/0.28 (agua 14, lava 30, bedrock 17). El
/// izquierdo quita el bloque y el derecho lo pone, sin alternar el modo de
/// 0.0.11a. Desde 0.29 `growTrees` queda desactivado en creativo.
pub fn correr_clasico_tardio(version: &'static str) {
    let app = preparar(version);
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut { app }).unwrap();
}

/// 0.30 survival: mismo mundo y ventana que 0.27, con el spawner del jar y las
/// ovejas. `growTrees` vuelve a estar activo (el `d/c` del jar no lo apaga).
pub fn correr_clasico_030_s() {
    let app = preparar("0.30-s");
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut { app }).unwrap();
}

/// Reconstruidas sin jar propio (mc-161607 a mc-161648 y c0.0.3a): comparten
/// motor con 0.0.11a, pero son anteriores al modo de construccion, al contador
/// de fps y al cambio a 640x480 de 0.0.9a. A 1024x768, el izquierdo coloca y
/// el derecho rompe. `escape_libera` separa las mc- (Escape suelta el raton) de
/// c0.0.3a (Escape cierra); `mostrar_version` deja el HUD vacio en las mc-, que
/// no tenian numero de version; `eje_y` es la Y que anadio mc-161616.
pub fn correr_clasico_reconstruida(
    version: &'static str,
    escape_libera: bool,
    mostrar_version: bool,
    eje_y: bool,
) {
    let app = preparar_reconstruida(version, escape_libera, mostrar_version, eje_y);
    let event_loop = EventLoop::new().unwrap();
    event_loop.run_app(&mut { app }).unwrap();
}

/// Reconstruidas sin jar propio: su piel sale de c0.0.11a, la primera Classic
/// que se conserva. Las reuploads 0.0.12a_03/0.0.13a_03 son oficiales y no
/// necesitan este respaldo.
fn es_reconstruida(version: &str) -> bool {
    matches!(
        version,
        "mc-161607"
            | "mc-161616"
            | "mc-161625"
            | "mc-161648"
            | "c0.0.3a"
            | "c0.0.9a"
            | "c0.0.10a"
            | "c0.0.12a"
            | "c0.0.12a_01"
            | "c0.0.12a_02"
            | "c0.0.13a"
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
            | "c0.0.20a"
            | "c0.0.21a"
            | "c0.0.22a"
            | "c0.0.23a"
    )
}

/// Las versiones que comparten el mundo clasico con liquidos. La 0.0.13a_03
/// usa el mismo generador, pero sin lagos de lava por encima del nivel del mar.
fn es_clasico_con_liquidos(version: &str) -> bool {
    matches!(
        version,
        "c0.0.12a"
            | "c0.0.12a_01"
            | "c0.0.12a_02"
            | "c0.0.12a_03"
            | "c0.0.13a"
            | "c0.0.13a_03"
    )
}

/// 0.0.12a y sus reuploads: el primer Classic con agua y lava. Su applet
/// abre a 640x480 y la niebla fina y naranja bajo la lava es de toda la
/// familia: la wiki ya la describe para el 0.0.12a base, no solo para el
/// reupload archivado.
fn es_012a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.12a" | "c0.0.12a_01" | "c0.0.12a_02" | "c0.0.12a_03"
    )
}

/// Niebla de lava de 0.0.12a: naranja y poco densa (0.5,0.3,0, densidad 0.2),
/// no la roja y densa (0.6,0.1,0, 2.0) de 0.0.13a y la familia 0.0.14a. Los
/// valores salen de _03, el unico jar de la familia que se conserva; la wiki
/// documenta la misma niebla para el 0.0.12a base ("underneath lava, the mist
/// is thin and orange in color").
fn fog_lava(version: &str) -> (f32, [f32; 4]) {
    if es_012a(version) {
        (0.2, [0.5, 0.3, 0.0, 1.0])
    } else {
        (2.0, [0.6, 0.1, 0.0, 1.0])
    }
}

/// Distancia de dibujado que aplica la F, en bloques. El jar cicla cuatro
/// pasos (FAR, NORMAL, SHORT, TINY) y culla los chunks a 256/(1<<paso):
/// 256, 128, 64 y 32 bloques (`LevelRenderer`, jar de c0.0.13a_03).
fn distancia_dibujo_012a(vista: u8) -> f32 {
    match vista & 3 {
        0 => 256.0,
        1 => 128.0,
        2 => 64.0,
        _ => 32.0,
    }
}

/// F cicla la distancia de dibujado desde c0.0.12a hasta c0.0.23a. En 0.24 y
/// 0.25 el jar ya no tiene la tecla; en 0.23a sigue (el menu de opciones
/// tambien la cambia).
fn tiene_f_distancia(version: &str) -> bool {
    !es_supervivencia(version)
        && (es_012a(version) || es_13a(version) || es_familia_014(version) || es_019a(version))
}

/// La Y de mc-161616 sigue en todas las Classic con jar: invierte el eje del
/// raton. c0.0.3a y las mc- no la tienen (las mc-161616+ la llevan aparte).
fn tiene_eje_y(version: &str) -> bool {
    // 0.24 y 0.25 no la tienen: su jar liga W/A/S/D, salto, B, T, F, Enter y R
    // (com/mojang/minecraft/j.java) y el eje se cambia en Options.
    version.starts_with("c0.0.") && version != "c0.0.3a"
}

/// R reaparece solo en 0.0.13a y 0.0.14a. Desde 0.0.15a el jar no liga R a
/// reaparecer, y en 0.19a/0.30 (y en 0.24/0.25, donde es "Load location") no
/// debe hacer nada: antes el puerto lanzaba el rayo en todas las no-supervivencia.
fn tiene_r_reinicio(version: &str) -> bool {
    es_13a(version) || matches!(version, "c0.0.14a" | "c0.0.14a_08")
}

/// M silencia el sonido en 0.0.22a y 0.0.23a. 0.24/0.25 no la tienen.
fn tiene_mute_m(version: &str) -> bool {
    matches!(version, "c0.0.22a" | "c0.0.23a")
}

/// G suelta un zombi (maximo 256) en todas las Classic con jar hasta 0.23a;
/// desde 0.16a solo si el chat esta cerrado. 0.24 y 0.25 ya no la tienen.
fn tiene_g_zombi(version: &str) -> bool {
    version.starts_with("c0.0.") && version != "c0.0.3a"
}

/// Enter fija el punto de aparicion desde c0.0.14a hasta c0.0.23a: el jar hace
/// setSpawnPos con la posicion del jugador y resetPos. Antes (0.11a-0.13a)
/// Enter guarda el nivel.
fn enter_fija_spawn(version: &str) -> bool {
    !es_supervivencia(version) && (es_familia_014(version) || es_019a(version))
}

/// Nombre del paso, para el aviso del chat (RenderDistance del jar).
fn nombre_distancia_012a(vista: u8) -> &'static str {
    match vista & 3 {
        0 => "FAR",
        1 => "NORMAL",
        2 => "SHORT",
        _ => "TINY",
    }
}

/// 0.0.13a volvio al salto de 0.0.11a y cambio la fisica de agua/lava y los
/// controles de R y salto. Se mantiene separado del resto de Classic para no
/// alterar las variantes de 0.0.12a.
fn es_13a(version: &str) -> bool {
    matches!(version, "c0.0.13a" | "c0.0.13a_03")
}

/// 0.0.14a y sus continuaciones comparten la paleta de nueve bloques, las
/// nubes, la niebla lineal y el clic repetido.
fn es_familia_014(version: &str) -> bool {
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

/// 0.0.21a: inventario gris, se puede andar y cambiar de casilla con el
/// inventario abierto, y el alcance de construccion sube a 5 bloques.
fn es_021a(version: &str) -> bool {
    matches!(version, "c0.0.21a" | "c0.0.22a" | "c0.0.23a")
}

/// 0.0.22a: sonido, musica y mute con M. La lava de 0.0.22a_05 baja a un tick
/// de cada tres.
fn es_022a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.22a" | "c0.0.23a" | "0.24_SURVIVAL_TEST" | "0.25_SURVIVAL_TEST"
    )
}

/// 0.0.23a: menu de opciones con Escape y controles configurables.
fn es_023a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.23a" | "0.24_SURVIVAL_TEST" | "0.25_SURVIVAL_TEST"
    )
}

/// nextGaussian de java.util.Random (Box-Muller), que usa la explosion para
/// repartir sus 500 particulas.
fn rand_gauss() -> f32 {
    let u = randf().max(1e-6);
    let v = randf();
    (-2.0 * u.ln()).sqrt() * (std::f32::consts::TAU * v).cos()
}

/// 0.24 y 0.25 Survival Test: salud, flechas, mobs hostiles, muerte y puntos.
fn es_supervivencia(version: &str) -> bool {
    matches!(
        version,
        "0.24_SURVIVAL_TEST"
            | "0.25_SURVIVAL_TEST"
            | "0.26_SURVIVAL_TEST"
            | "0.27_SURVIVAL_TEST"
            | "0.30-s"
    )
}

/// 0.27 SURVIVAL TEST: losas, TNT, hierro, ladrillos, libreria y adoquin con
/// musgo. La paleta de pruebas se activa con B, como la de 0.0.20a.
fn es_027(version: &str) -> bool {
    version == "0.27_SURVIVAL_TEST"
}

/// 0.26 SURVIVAL TEST es la version perdida que estreno los bloques nuevos, la
/// TNT, la arana, la lluvia y las particulas; su jar no se archivo y se
/// reconstruye sobre el de 0.27. Todo eso lo comparten las dos, asi que las
/// comprobaciones de funcionalidad usan esta familia y no solo 0.27.
fn es_026(version: &str) -> bool {
    version == "0.26_SURVIVAL_TEST"
}

fn es_027_familia(version: &str) -> bool {
    es_026(version) || es_027(version)
}

/// 0.28-0.30 creativo (Late Classic): el jar sale en modo creativo. 0.28_01
/// anade la obsidiana, la pantalla de seleccion de bloque y el clic izquierdo
/// que quita y el derecho que pone; 0.29 desactiva `growTrees` en creativo y
/// 0.30_01c es el reupload creativo de 0.30. Los reuploads 0.29 solo cambian
/// el protocolo multijugador y la lluvia.
fn es_tardia(version: &str) -> bool {
    matches!(
        version,
        "0.28_01" | "0.29" | "0.29_01" | "0.29_02" | "0.30-c" | "0.30_01c"
    )
}

/// 0.30 survival: el unico jar de la familia que publica el modo supervivencia.
fn es_030_s(version: &str) -> bool {
    version == "0.30-s"
}

/// La tecla Windows/Meta (keycode 219) solo salta en las RubyDung rd-*.
/// En el resto de versiones (las Classic/jars) Jump es la 57 (espacio) y la
/// 219 no esta en ninguna opcion: se ignora por completo.
fn super_salta(version: &str) -> bool {
    matches!(version, "rd-132211" | "rd-160052" | "rd-20090515")
}

/// 0.30 creativo (`0.30-c` y el reupload `0.30_01c`): su `level/b` ya sortea
/// los seis tipos, a diferencia de 0.28/0.29, que solo dejan ovejas.
fn es_030_c(version: &str) -> bool {
    matches!(version, "0.30-c" | "0.30_01c")
}

/// `step.` + SoundType nace en 0.0.22a y sigue en las Survival Test y en las
/// Late Classic. Antes la puerta de los pasos era `es_022a`, que no incluye
/// 0.26-0.30 y los dejaba mudos aunque el jar si dispara pasos.
fn hay_pasos(version: &str) -> bool {
    es_022a(version) || es_027_familia(version) || es_tardia(version) || es_030_s(version)
}

/// Nubes: `a/g.java` dibuja el plano de `clouds.png` a `depth + 2` desde
/// 0.0.14a y no lo quita en ninguna Survival Test (0.24-0.30-s) ni en las
/// Late Classic. La familia 0.24/0.25 ya entraba por `es_familia_014`; sin
/// `es_supervivencia` la 0.26 y la 0.27 se quedaban sin nubes.
fn hay_nubes(version: &str) -> bool {
    es_familia_014(version) || es_supervivencia(version) || es_tardia(version)
}

/// Color del plano de cielo de `a/g.java`: (0.5,0.8,1.0) en 0.0.14a-0.0.23a y
/// `Level.skyColor` (0x99CCFF) desde 0.24, incluidas las Late Classic.
fn color_cielo_plano(version: &str) -> [f32; 3] {
    if es_supervivencia(version) || es_tardia(version) {
        [0.6, 0.8, 1.0]
    } else {
        [0.5, 0.8, 1.0]
    }
}

/// 0.27-0.30 comparten la pantalla de opciones de dos columnas del jar
/// (8 ajustes + Controls... + Done). 0.24/0.25 conservan la lista corta.
fn es_opciones_largas(version: &str) -> bool {
    es_027_familia(version) || es_tardia(version) || es_030_s(version)
}

/// 0.24/0.25 tienen siete ajustes en dos columnas, Controls... y Done. Es la
/// misma pantalla que 0.27-0.30 sin "Limit framerate".
fn es_opciones_7(version: &str) -> bool {
    es_024(version) || es_025(version)
}

/// 0.27 y 0.30-s comparten los bloques y el HUD de Survival Test; 0.30-s no
/// hereda la paleta de pruebas (B), que es un anadido del port para 0.27.
fn es_027_o_030_s(version: &str) -> bool {
    es_027(version) || es_030_s(version)
}

/// La lluvia nace en 0.26 (la wiki: "Added splash, rain and smoke. Created by
/// pressing F5") y sigue en 0.27 y en 0.30-s. Antes estaba atada a 0.27/0.30-s
/// y dejaba fuera a 0.26, la build que la estreno.
fn hay_lluvia(version: &str) -> bool {
    es_027_familia(version) || es_030_s(version)
}

/// 0.0.21a sube el alcance de construccion a 5 bloques; 0.24 lo baja a 4.
/// Antes de 0.21a se conserva la caja de 3 del pick original.
fn alcance_construccion(version: &str) -> f32 {
    if es_tardia(version) {
        // 0.28 sube el alcance a 5 bloques en creativo.
        5.0
    } else if es_supervivencia(version) {
        4.0
    } else if es_021a(version) {
        5.0
    } else {
        3.0
    }
}

fn es_024(version: &str) -> bool {
    version == "0.24_SURVIVAL_TEST"
}

fn es_025(version: &str) -> bool {
    version == "0.25_SURVIVAL_TEST"
}

/// BasicAttackAI.doAttack: yRot usa el plano horizontal (x/y del port) y xRot
/// la diferencia de altura (z). Devolver la pareja en la convencion del port
/// evita repetir el error de usar z como si fuera una coordenada horizontal.
fn rumbo_hacia(dx: f32, dy: f32, dz: f32) -> (f32, f32) {
    let dist = (dx * dx + dy * dy + dz * dz).sqrt();
    (dx.atan2(dy), -(dz.atan2(dist)).to_degrees())
}

/// Titulo que enseña el HUD. El id interno del port no siempre coincide con
/// el texto del jar original (0.24 lleva el sufijo _03 y 0.25 el _05).
fn titulo_hud(version: &'static str) -> &'static str {
    match version {
        // El jar de 0.0.19a_04 se llama 0.0.19a en la carpeta del port.
        "c0.0.19a" => "0.0.19a_04",
        "c0.0.20a" => "0.0.20a_01",
        "c0.0.21a" => "0.0.21a_01",
        // 0.0.22a se conserva como 0.0.22a_05.
        "c0.0.22a" => "0.0.22a_05",
        "c0.0.23a" => "0.0.23a_01",
        "0.24_SURVIVAL_TEST" => "0.24_SURVIVAL_TEST_03",
        "0.25_SURVIVAL_TEST" => "0.25_05   SURVIVAL TEST",
        // El jar de 0.27 imprime "Minecraft 0.27   SURVIVAL TEST" y la esquina
        // lleva "0.27   SURVIVAL TEST" (tres espacios, como 0.25).
        "0.26_SURVIVAL_TEST" => "0.26   SURVIVAL TEST",
        "0.27_SURVIVAL_TEST" => "0.27   SURVIVAL TEST",
        // 0.28/0.29 imprimen su nombre exacto; los tres jars de 0.30 (creativo,
        // survival y el reupload 0.30_01c) imprimen solo "0.30".
        "0.28_01" => "0.28_01",
        "0.29" | "0.29_01" | "0.29_02" => version,
        "0.30-c" | "0.30-s" | "0.30_01c" => "0.30",
        // Las Classic se llaman c0.0.x en las carpetas del port, pero el jar
        // imprime 0.0.x. Los reuploads conservan su sufijo _01/_02/_03/_06.
        _ => version.strip_prefix('c').unwrap_or(version),
    }
}

/// 0.0.19a: cristal, esponja, barra rapida y animacion de liquidos.
fn es_019a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.19a"
            | "c0.0.19a_06"
            | "c0.0.20a"
            | "c0.0.20a_02"
            | "c0.0.21a"
            | "c0.0.22a"
            | "c0.0.23a"
    )
}

/// 0.0.20a: inventario con B, oro, telas, flores, setas, /solid y bedrock
/// irrompible.
fn es_020a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.20a" | "c0.0.20a_02" | "c0.0.21a" | "c0.0.22a" | "c0.0.23a"
    )
}

/// La paleta de la barra rapida de 0.0.19a, en el orden exacto de la wiki:
/// piedra, tierra, esponja, tablones, sapling, tronco, hojas, cristal, grava.
fn hotbar_019() -> [u8; 9] {
    [
        tiles::PIEDRA,
        tiles::TIERRA,
        tiles::ESPONJA,
        tiles::MADERA,
        tiles::ARBUSTO,
        tiles::TRONCO,
        tiles::HOJAS,
        tiles::CRISTAL,
        tiles::GRAVA,
    ]
}

/// La barra rapida de 0.0.20a_01 y siguientes, en el orden de la wiki
/// (Removed features: pre-loaded items, 0.0.20a-0.0.23a_01): piedra, adoquin,
/// tierra, tablones, tronco, hojas, arbusto, diente de leon y rosa. En 0.0.19a
/// el adoquin no estaba y la esponja ocupaba la tercera casilla.
fn hotbar_020() -> [u8; 9] {
    [
        tiles::PIEDRA,
        tiles::LADRILLO,
        tiles::TIERRA,
        tiles::MADERA,
        tiles::TRONCO,
        tiles::HOJAS,
        tiles::ARBUSTO,
        tiles::DENTELEON,
        tiles::ROSA,
    ]
}

/// Todos los bloques colocables de 0.0.20a, en el orden del inventario: los
/// nueve clasicos, cristal/esponja/oro, las dieciseis telas, las plantas y las
/// menas. El bedrock entra al final porque /solid lo desbloquea.
fn paleta_020() -> Vec<u8> {
    let mut v = vec![
        tiles::PIEDRA,
        tiles::CESPED,
        tiles::TIERRA,
        tiles::LADRILLO,
        tiles::MADERA,
        tiles::ARENA,
        tiles::GRAVA,
        tiles::TRONCO,
        tiles::HOJAS,
        tiles::CRISTAL,
        tiles::ESPONJA,
        tiles::ORO,
    ];
    v.extend(tiles::TELA_BLANCA..=tiles::TELA_ROSA);
    v.extend([
        tiles::DENTELEON,
        tiles::ROSA,
        tiles::CHAMPINON_MARRON,
        tiles::CHAMPINON_ROJO,
        tiles::MENA_ORO,
        tiles::MENA_HIERRO,
        tiles::MENA_CARBON,
        tiles::BEDROCK,
    ]);
    v
}

/// Paleta de 0.27 para probar los bloques nuevos: la de 0.20a mas el hierro,
/// las losas, los ladrillos, la TNT, la libreria y el adoquin con musgo.
fn paleta_027() -> Vec<u8> {
    let mut v = paleta_020();
    v.extend([
        tiles::HIERRO,
        tiles::LOSA,
        tiles::LOSA_MITAD,
        tiles::LADRILLOS,
        tiles::TNT,
        tiles::LIBROS,
        tiles::ADOQUIN_MUSGO,
    ]);
    v
}

/// RD_TECLA: nombre de tecla del arnes ("R", "space", "tab", "enter", "escape").
fn tecla_de(s: &str) -> Option<Key> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    match t.to_ascii_lowercase().as_str() {
        "space" | "espacio" => Some(Key::Named(NamedKey::Space)),
        "tab" => Some(Key::Named(NamedKey::Tab)),
        "enter" | "intro" => Some(Key::Named(NamedKey::Enter)),
        "escape" | "esc" => Some(Key::Named(NamedKey::Escape)),
        "f3" => Some(Key::Named(NamedKey::F3)),
        "f5" => Some(Key::Named(NamedKey::F5)),
        otra => Some(Key::Character(otra.into())),
    }
}

/// Paleta de 0.28-0.30 creativo: la de 0.27 mas la obsidiana (id 49). El jar la
/// lista en la pantalla "Select block" con el resto de bloques.
fn paleta_tardia() -> Vec<u8> {
    let mut v = paleta_027();
    v.push(tiles::OBSIDIANA);
    v
}

/// d/a.a(Player) de 0.28-0.30 creativo: la barra arranca con los nueve primeros
/// bloques del registro del jar (ids 1-9: piedra, cesped, tierra, adoquin, tablones,
/// arbusto, bedrock, agua y lava), una unidad de cada uno.
fn hotbar_tardia() -> [u8; 9] {
    // `d/a.a(Player)` toma los nueve primeros de la lista `com.mojang.minecraft.a.a`
    // de 0.28: piedra, adoquin, ladrillos, tierra, tablones, tronco, hojas,
    // cristal y losa de media altura. No son los ids 1-9 del registro.
    [
        tiles::PIEDRA,
        tiles::LADRILLO,
        tiles::LADRILLOS,
        tiles::TIERRA,
        tiles::MADERA,
        tiles::TRONCO,
        tiles::HOJAS,
        tiles::CRISTAL,
        tiles::LOSA_MITAD,
    ]
}

/// 0.0.16a estreno la consola de chat y los comandos de servidor. En el port
/// se conserva como consola de un solo jugador.
fn es_chat(version: &str) -> bool {
    matches!(
        version,
        "c0.0.16a"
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
    )
}

/// 0.0.17a: /setspawn y la lista de jugadores con Tab.
fn es_017a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.17a" | "c0.0.18a" | "c0.0.18a_02" | "c0.0.19a" | "c0.0.19a_06"
            | "c0.0.20a" | "c0.0.20a_02" | "c0.0.21a" | "c0.0.22a" | "c0.0.23a"
    )
}

/// 0.0.18a: /teleport.
fn es_018a(version: &str) -> bool {
    matches!(
        version,
        "c0.0.18a" | "c0.0.18a_02" | "c0.0.19a" | "c0.0.19a_06" | "c0.0.20a"
            | "c0.0.20a_02" | "c0.0.21a" | "c0.0.22a" | "c0.0.23a"
    )
}

fn es_lista_jugadores(version: &str) -> bool {
    es_017a(version)
}

/// Reconstrucciones (sus jars no se conservan): 0.0.9a y 0.0.10a se montan
/// sobre el codigo de c0.0.11a, que es el primero que queda. La wiki da dos
/// cambios: 0.0.9a corria a 640x480 y Escape cerraba el juego; 0.0.10a anadio
/// que Escape solo suelte el raton.
pub fn correr_clasico_con(
    version: &'static str,
    ancho: u32,
    alto: u32,
    escape_libera: bool,
) {
    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new(version, Modo::Clasico);
    app.tamano = tamano_inicial((ancho, alto));
    app.escape_libera = escape_libera;
    event_loop.run_app(&mut app).unwrap();
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Legacy,
    Clasico,
}

fn correr_modo(version: &'static str, modo: Modo) {
    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new(version, modo);
    event_loop.run_app(&mut app).unwrap();
}

struct Jugador {
    ancho: usize,
    alto: usize,
    fondo: usize,
    x: f32,
    y: f32,
    z: f32,
    // Posicion del tick anterior: la camara interpola con la fraccion que sobra
    // (moveCameraToPlayer(a) del original).
    xo: f32,
    yo: f32,
    zo: f32,
    xd: f32,
    yd: f32,
    zd: f32,
    y_rot: f32,
    x_rot: f32,
    on_ground: bool,
    // Entity.horizontalCollision: lo usa Mob.travel para subir 0.3 al tocar un
    // borde nadando (salir del agua hacia una orilla).
    colision_horizontal: bool,
    // La caja de colision se guarda, como en Entity del original. Antes se
    // recalculaba desde la altura del ojo en cada tick (z - 1.62) y el redondeo
    // de f32 la dejaba una milesima por debajo del suelo: el clip vertical ya no
    // la reconocia como apoyo y el jugador se hundia un bloque entero a ciertas
    // alturas.
    bb: BlockBox,
    // Entity.bbWidth/bbHeight y heightOffset. El jugador nace con 0.6 x 1.8 y el
    // ojo a 1.62; al morir pasa a 0.2 x 0.2 con el ojo a 0.1 (Player.die).
    bb_ancho: f32,
    bb_alto: f32,
    ojo: f32,
    // Player.aiStep de 0.24+: bob sube hacia la velocidad horizontal (max 0.1)
    // y tilt mira la velocidad vertical; a/d.b los interpola para la camara.
    bob: f32,
    bob_o: f32,
    tilt: f32,
    tilt_o: f32,
    // Entity.walkDist: distancia horizontal acumulada * 0.6. No es paso_dist:
    // ese solo avanza cuando suena el paso y se queda quieto con el sonido
    // apagado.
    walk_dist: f32,
    walk_dist_o: f32,
    // 0.28+: Entity.footSize sube el cuerpo hasta 0.5 al chocar de lado
    // (ySlideOffset). El ojo sube despacio mientras el offset baja a 0.4 por
    // tick, como el jar.
    escalon: bool,
    y_slide: f32,
    // 0.13a-0.23a nadan con el salto (+0.04); 0.24+ usan Mob.travel sin
    // impulso de salto dentro del agua o la lava.
    salto_en_liquido: bool,
}

impl Jugador {
    fn new(ancho: usize, alto: usize, fondo: usize) -> Self {
        // RD_ROT="yaw,pitch" fija la rotacion inicial (comodidad para capturas)
        let (mut y_rot, mut x_rot) = (0.0f32, 0.0f32);
        if let Ok(v) = std::env::var("RD_ROT") {
            let mut it = v.split(',');
            if let (Some(a), Some(b)) = (it.next(), it.next()) {
                y_rot = a.trim().parse().unwrap_or(0.0);
                x_rot = b.trim().parse().unwrap_or(0.0);
            }
        }
        // Como el resetPos del original: punto aleatorio del mapa. RD_SPAWN=f
        // fija la fraccion (careo) y RD_POS="x,fondo,alto" manda del todo.
        // Dos fracciones independientes, como los dos Math.random() del
        // resetPos original (x y fondo no tienen por que coincidir).
        let mut fraccion = || std::env::var("RD_SPAWN").ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .map(|v| v.clamp(0.0, 1.0))
            .unwrap_or_else(|| {
                let n = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos()).unwrap_or(0) as f32;
                n / 1_000_000_000.0
            });
        let (mut px, mut py, mut pz) =
            (ancho as f32 * fraccion(), alto as f32 * fraccion(), fondo as f32 + 10.0);
        if let Ok(v) = std::env::var("RD_POS") {
            let n: Vec<f32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 3 {
                px = n[0];
                py = n[1];
                pz = n[2];
            }
        }
        let mut j = Jugador {
            ancho,
            alto,
            fondo,
            x: px,
            y: py,
            z: pz,
            xo: px,
            yo: py,
            zo: pz,
            xd: 0.0, yd: 0.0, zd: 0.0,
            y_rot,
            x_rot,
            on_ground: false,
            colision_horizontal: false,
            bb: BlockBox { x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0, z0: 0.0, z1: 0.0 },
            bb_ancho: 0.6,
            bb_alto: 1.8,
            ojo: 1.62,
            bob: 0.0,
            bob_o: 0.0,
            tilt: 0.0,
            tilt_o: 0.0,
            walk_dist: 0.0,
            walk_dist_o: 0.0,
            escalon: false,
            y_slide: 0.0,
            salto_en_liquido: true,
        };
        j.set_pos(px, py, pz);
        j
    }

    // Entity.setPos: la caja se coloca con la posicion, no se deriva de ella
    // cada tick. Asi el borde superior de un bloque queda exacto al aterrizar.
    fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
        self.y_slide = 0.0;
        let w = self.bb_ancho / 2.0;
        self.bb = BlockBox {
            x0: x - w, x1: x + w,
            y0: y - w, y1: y + w,
            z0: z - self.ojo, z1: z + (self.bb_alto - self.ojo),
        };
    }

    /// Entity.resetPos con el punto de Level.findSpawn: x e y (fondo) al
    /// centro del bloque y la altura subiendo bloque a bloque hasta que la
    /// caja no choque con nada. La altura del jar es el centro del cuerpo; el
    /// ojo del port va 0.72 por encima del centro (1.62 - 0.9).
    fn nacer_en(&mut self, nivel: &Nivel, sx: i32, sy: i32, sz: i32) {
        let (px, py) = (sx as f32 + 0.5, sz as f32 + 0.5);
        if sy <= 0 {
            // findSpawn devuelve -100 cuando no hay sitio seco: el jar deja al
            // jugador donde estaba (el origen del Entity) sin subir.
            self.set_pos(0.5, 0.5, 0.72);
        } else {
            let mut z = sy as f32 + 0.72;
            loop {
                self.set_pos(px, py, z);
                if nivel.cubes(&self.bb).is_empty() {
                    break;
                }
                z += 1.0;
            }
        }
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        self.xd = 0.0;
        self.yd = 0.0;
        self.zd = 0.0;
        self.on_ground = false;
    }

    /// Player.die del jar: el cuerpo pasa a 0.2 x 0.2 (setSize), heightOffset
    /// 0.1, setPos con la posicion actual (la caja queda centrada en el ojo),
    /// salto de 0.1 y empujon de 0.1 en contra del agresor.
    fn morir(&mut self, desde: Option<(f32, f32)>) {
        self.bb_ancho = 0.2;
        self.bb_alto = 0.2;
        self.ojo = 0.1;
        self.set_pos(self.x, self.y, self.z);
        self.zd = 0.1;
        match desde {
            Some((dx, dy)) => {
                let l = (dx * dx + dy * dy).sqrt().max(0.001);
                self.xd = -(dx / l) * 0.1;
                self.yd = -(dy / l) * 0.1;
            }
            None => {
                self.xd = 0.0;
                self.yd = 0.0;
            }
        }
    }

    fn bbox(&self) -> BlockBox {
        self.bb
    }

    // Arnes de careo: RD_FIJA=1 fija la camara en cada frame, como el parche
    // del Java original que reescribe player.x/y/z antes de pick/render.
    fn careo_fijar(&mut self) {
        if std::env::var_os("RD_FIJA").is_none() {
            return;
        }
        if let Ok(v) = std::env::var("RD_POS") {
            let n: Vec<f32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 3 {
                self.set_pos(n[0], n[1], n[2]);
                self.xo = n[0];
                self.yo = n[1];
                self.zo = n[2];
                self.xd = 0.0;
                self.yd = 0.0;
                self.zd = 0.0;
            }
        }
        if let Ok(v) = std::env::var("RD_ROT") {
            let n: Vec<f32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                self.y_rot = n[0];
                self.x_rot = n[1];
            }
        }
    }

    fn mover(&mut self, xa: f32, ya: f32, za: f32, nivel: &Nivel) {
        let (xa0, ya0, za0) = (xa, ya, za);
        let (xd_antes, yd_antes) = (self.xd, self.yd);
        let bb_inicial = self.bb;
        let area = self.bbox().expanded(xa, ya, za);
        let cubes = nivel.cubes(&area);
        let mut bb = self.bb;

        let mut dz = za;
        // Al aterrizar, `z0 + (tope - z0)` deja la caja una milesima por debajo
        // del bloque y en el tick siguiente el suelo clava los clips
        // horizontales: el jugador se queda quieto o se hunde. Se guarda el
        // tope real y se ajusta la caja a el, como si el apoyo fuese exacto.
        let mut apoyo: Option<f32> = None;
        for c in &cubes {
            let antes = dz;
            dz = c.clip_z(&bb, dz);
            if dz != antes && za < 0.0 {
                apoyo = Some(apoyo.map_or(c.z1, |t: f32| t.max(c.z1)));
            }
        }
        bb.move_by(0.0, 0.0, dz);
        if let Some(tope) = apoyo {
            bb.move_by(0.0, 0.0, tope - bb.z0);
        }

        let mut dx = xa;
        for c in &cubes { dx = c.clip_x(&bb, dx); }
        bb.move_by(dx, 0.0, 0.0);

        let mut dy = ya;
        for c in &cubes { dy = c.clip_y(&bb, dy); }
        bb.move_by(0.0, dy, 0.0);

        self.on_ground = za0 != dz && za0 < 0.0;
        self.colision_horizontal = xa0 != dx || ya0 != dy;
        if xa0 != dx { self.xd = 0.0; }
        if za0 != dz { self.zd = 0.0; }
        if ya0 != dy { self.yd = 0.0; }

        // Entity.move de 0.28: si el movimiento horizontal choca y hay suelo,
        // reintenta el mismo desplazamiento subiendo hasta 0.5 (footSize). Si
        // cabe y avanza igual o mas, se queda arriba y ySlideOffset sube 0.5;
        // la camara recupera la altura a 0.4 por tick, sin el salto seco del
        // apoyo vertical.
        if self.escalon
            && self.on_ground
            && self.colision_horizontal
            && self.y_slide < 0.05
        {
            let mut paso = bb_inicial;
            let mut subir = 0.5f32;
            for c in nivel.cubes(&paso.expanded(0.0, 0.5, 0.0)) {
                subir = c.clip_z(&paso, subir);
            }
            if subir > 0.01 {
                paso.move_by(0.0, 0.0, subir);
                let mut sxa = xa0;
                let mut sya = ya0;
                let cubos_paso = nivel.cubes(&paso.expanded(sxa, 0.0, sya));
                for c in &cubos_paso {
                    sxa = c.clip_x(&paso, sxa);
                }
                paso.move_by(sxa, 0.0, 0.0);
                for c in &cubos_paso {
                    sya = c.clip_y(&paso, sya);
                }
                paso.move_by(0.0, sya, 0.0);
                let avance = (paso.x0 - bb_inicial.x0).powi(2)
                    + (paso.y0 - bb_inicial.y0).powi(2);
                let actual = (bb.x0 - bb_inicial.x0).powi(2)
                    + (bb.y0 - bb_inicial.y0).powi(2);
                // Estricto: con >= y rozar la cara el jugador subia 0.5 sin avanzar y daba micro saltos.
                let se_movio = paso.x0 != bb_inicial.x0 || paso.y0 != bb_inicial.y0;
                let libre = !nivel.cubes(&paso).iter().any(|c| c.intersects(&paso));
                if avance > actual && se_movio && libre {
                    bb = paso;
                    self.y_slide += 0.5;
                    self.colision_horizontal = false;
                    self.xd = xd_antes;
                    self.yd = yd_antes;
                }
            }
        }

        self.bb = bb;
        self.x = (bb.x0 + bb.x1) / 2.0;
        self.y = (bb.y0 + bb.y1) / 2.0;
        self.z = bb.z0 + self.ojo - self.y_slide;
    }

    // Posicion de la camara con la fraccion de tick `a`, como
    // moveCameraToPlayer(a); el pick usa esta misma posicion (0.3 detras del ojo).
    fn camara(&self, a: f32) -> [f32; 3] {
        [
            self.xo + (self.x - self.xo) * a,
            self.yo + (self.y - self.yo) * a,
            self.zo + (self.z - self.zo) * a,
        ]
    }

    // Entity.resetPos: posicion al azar en todo el mundo y velocidad a cero.
    // Lo usa la R del original en cada tick mientras se mantiene pulsada.
    fn reset_pos(&mut self) {
        self.set_pos(
            randf() * self.ancho as f32,
            randf() * self.alto as f32,
            self.fondo as f32 + 10.0,
        );
        // Entity.resetPos del original solo llama a setPos: conserva la
        // velocidad actual. No la pongas a cero aqui.
    }

    // Liquido que ocupa los pies del jugador. En 0.0.12a el agua y la lava se
    // atraviesan, pero frenan y permiten nadar.
    fn liquido(&self, nivel: &Nivel) -> Option<u8> {
        let x = self.x.floor() as i32;
        let y = self.y.floor() as i32;
        let z = (self.bb.z0 + 0.1).floor() as i32;
        let id = nivel.get(x, y, z);
        if tiles::es_liquido(id) { Some(id) } else { None }
    }

    /// Liquido a la altura de los ojos: la niebla del jar solo envuelve la
    /// camara cuando esta dentro del liquido, no por tener los pies mojados.
    fn liquido_en_ojos(&self, nivel: &Nivel) -> Option<u8> {
        let x = self.x.floor() as i32;
        let y = self.y.floor() as i32;
        // Entity.isUnderWater del jar: getTile(x, (int)(y + 0.12), z) sobre
        // la altura de los ojos. El agua se dibuja a 0.9 de alto; con el ojo
        // en el ultimo 10% del bloque la camara ya esta fuera del agua.
        let z = (self.z + 0.12).floor() as i32;
        let id = nivel.get(x, y, z);
        if tiles::es_liquido(id) { Some(id) } else { None }
    }

    /// Entity.isInWater/isInLava: `containsLiquid` sobre la caja encogida 0.4
    /// por arriba y por abajo, no sobre el tile de los pies. Con el tile suelto
    /// el borde de una orilla contaba como agua y el jugador se quedaba pegado
    /// o se colaba dentro del bloque.
    fn en_liquido(&self, nivel: &Nivel) -> (bool, bool) {
        nivel.liquidos(&self.bb.grown(0.0, 0.0, -0.4))
    }

    /// Entity.isFree: la caja desplazada no toca ni solidos ni liquido.
    fn es_libre(&self, x: f32, y: f32, z: f32, nivel: &Nivel) -> bool {
        let mut bb = self.bb;
        bb.move_by(x, y, z);
        let (agua, lava) = nivel.liquidos(&bb);
        nivel.cubes(&bb).is_empty() && !agua && !lava
    }

    fn move_relative(&mut self, xa: f32, za: f32, speed: f32) {
        let dist = (xa * xa + za * za).sqrt();
        if dist < 0.01 { return; }
        let d = speed / dist;
        let yr = self.y_rot.to_radians();
        self.xd += (xa * yr.sin() + za * yr.cos()) * d;
        self.yd += (-xa * yr.cos() + za * yr.sin()) * d;
    }

    // Player.tick de rd-160052/rd-20090515/rd-161348 (20 ticks por segundo).
    // Los valores de rd-132211 (0.12/0.005/0.8) no valen aqui: ese build usa
    // Timer(60) y constantes distintas.
    fn tick(&mut self, nivel: &Nivel, f: f32, s: f32, jump: bool, reset: bool) {
        self.tick_con(nivel, f, s, jump, jump, reset, false);
    }

    /// Entity.move/Player.aiStep de 0.24+: walkDist acumula el recorrido
    /// horizontal y bob/tilt siguen la velocidad con los factores 0.4/0.8. Se
    /// calcula con el movimiento real, no con la intencion de las teclas.
    fn terminar_tick(&mut self, px: f32, py: f32) {
        let dx = self.x - px;
        let dy = self.y - py;
        self.walk_dist += (dx * dx + dy * dy).sqrt() * 0.6;
        let mut velocidad = (self.xd * self.xd + self.yd * self.yd).sqrt();
        if velocidad > 0.1 {
            velocidad = 0.1;
        }
        if !self.on_ground {
            velocidad = 0.0;
        }
        let mut inclinacion = (-self.zd * 0.2).atan() * 15.0;
        if self.on_ground {
            inclinacion = 0.0;
        }
        self.bob += (velocidad - self.bob) * 0.4;
        self.tilt += (inclinacion - self.tilt) * 0.8;
        // Entity.move: ySlideOffset *= 0.4 despues de mover.
        self.y_slide *= 0.4;
    }

    // `jump_presionado` es el flanco de la tecla y `jump_mantenido` el estado
    // continuo: 0.0.13a consume el salto en tierra pero permite nadar mientras
    // se mantiene pulsado, como el Player.a() original. `reset` tambien es un
    // flanco en 0.0.13a para que R no reinicie la posicion en cada tick.
    fn tick_con(
        &mut self,
        nivel: &Nivel,
        f: f32,
        s: f32,
        jump_presionado: bool,
        jump_mantenido: bool,
        reset: bool,
        es_13a: bool,
    ) {
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        self.walk_dist_o = self.walk_dist;
        self.bob_o = self.bob;
        self.tilt_o = self.tilt;
        if reset {
            self.reset_pos();
        }
        let (px0, py0) = (self.x, self.y);
        if es_13a {
            // Mob.travel de 0.0.13a en adelante: salto 0.42, +0.04 por tick al
            // nadar, gravedad 0.08/0.02, roce 0.91 en el plano y 0.98 en la
            // vertical (0.8/0.5 dentro de agua/lava). Ojo con los ejes: en el
            // port `x`/`y` son el plano horizontal y `z` la altura, asi que la
            // friccion horizontal (0.91) va en xd/yd y la vertical (0.98) en zd.
            let (agua, lava) = self.en_liquido(nivel);
            let en_liquido = agua || lava;
            if en_liquido {
                if self.salto_en_liquido && jump_mantenido {
                    self.zd += 0.04;
                }
            } else if jump_presionado && self.on_ground {
                self.zd = 0.42;
            }
            let accel = if en_liquido { 0.02 } else if self.on_ground { 0.1 } else { 0.02 };
            self.move_relative(f, s, accel);
            let (xd, yd, zd) = (self.xd, self.yd, self.zd);
            let z_antes = self.z;
            self.mover(xd, yd, zd, nivel);
            if en_liquido {
                let roce = if lava { 0.5 } else { 0.8 };
                self.xd *= roce;
                self.yd *= roce;
                self.zd *= roce;
                self.zd -= 0.02;
                // Mob.travel: nadando contra una orilla, si hay hueco 0.6 mas
                // arriba se sube 0.3. Sin esto el jugador se queda pegado al
                // borde del agua y acaba metido en el bloque.
                // Mob.travel: usa la velocidad ya con friccion y la posicion
                // nueva (self.z) frente a la anterior (z_antes).
                if self.colision_horizontal
                    && self.es_libre(
                        self.xd,
                        self.yd,
                        self.zd + 0.6 - self.z + z_antes,
                        nivel,
                    )
                {
                    self.zd = 0.3;
                }
            } else {
                self.xd *= 0.91;
                self.yd *= 0.91;
                self.zd *= 0.98;
                self.zd -= 0.08;
                if self.on_ground {
                    self.xd *= 0.6;
                    self.yd *= 0.6;
                }
            }
            self.terminar_tick(px0, py0);
            return;
        }
        // c0.0.12a (d.java): tres ramas separadas. El salto solo empuja en
        // seco; en agua suma 0.06 por tick y en lava 0.04. La friccion es
        // 0.7/0.7/0.7 en agua, 0.5 en lava y 0.91/0.98 en seco; el suelo
        // frena 0.6, no 0.7.
        let (agua, lava) = self.en_liquido(nivel);
        if agua {
            if jump_mantenido {
                self.zd += 0.06;
            }
            self.move_relative(f, s, 0.02);
            let (xd, yd, zd) = (self.xd, self.yd, self.zd);
            self.mover(xd, yd, zd, nivel);
            self.xd *= 0.7;
            self.yd *= 0.7;
            self.zd *= 0.7;
            self.zd -= 0.02;
            self.terminar_tick(px0, py0);
            return;
        }
        if lava {
            if jump_mantenido {
                self.zd += 0.04;
            }
            self.move_relative(f, s, 0.02);
            let (xd, yd, zd) = (self.xd, self.yd, self.zd);
            self.mover(xd, yd, zd, nivel);
            self.xd *= 0.5;
            self.yd *= 0.5;
            self.zd *= 0.5;
            self.zd -= 0.02;
            self.terminar_tick(px0, py0);
            return;
        }
        if jump_mantenido && self.on_ground {
            self.zd = 0.5;
        }
        let accel = if self.on_ground { 0.1 } else { 0.02 };
        self.move_relative(f, s, accel);
        let (xd, yd, zd) = (self.xd, self.yd, self.zd);
        self.mover(xd, yd, zd, nivel);
        self.xd *= 0.91;
        self.yd *= 0.91;
        self.zd *= 0.98;
        self.zd -= 0.08;
        if self.on_ground {
            self.xd *= 0.6;
            self.yd *= 0.6;
        }
        self.terminar_tick(px0, py0);
    }
}

/// Zona de un dedo en la pantalla, con la misma geometria que dibuja
/// `render::tactil_geometria`.
#[derive(Clone, Copy, PartialEq)]
enum ZonaTactil {
    Stick,
    Salto,
    Romper,
    Colocar,
    Mirar,
    /// Boton de tecla extra (F3, G, TAB...): no hace clic en el mundo.
    Tecla,
}

/// Pose recibida de la red, ya en coordenadas del port: x, y horizontal,
/// z = pies, yaw/x_rot como los guarda Mob (yRot/xRot del jar).
#[derive(Clone, Copy, Debug, Default)]
struct PoseRed {
    x: f32,
    y: f32,
    z: f32,
    yaw: f32,
    pitch: f32,
}

/// Tira base de pieles ya resuelta al crear el renderer: indice 0 = skin por
/// defecto del jugador, 1.. = mobs. Se guarda para poder reconstruir la tira
/// cuando llega o cambia la piel de un jugador por red.
struct PielBase {
    fijas: Vec<Piel>,
    /// RD_MOBS_ALT: piel alternativa y los indices de creeper y arana en la
    /// tira, para volver a pegarla tras cada reconstruccion.
    mobs_alt: Option<(Piel, Option<usize>, Option<usize>)>,
}

/// Otro jugador de la red, con la misma cola de poses y el mismo Mob.tick que
/// NetworkPlayer en c0.30-s.
struct OtroJugador {
    j: red::Jugador,
    z: crate::entity::Zombie,
    /// Ultima pose recibida por red: la referencia para el punto medio.
    objetivo: PoseRed,
    /// Cada paquete encola dos poses (punto medio y final), como queue().
    cola: VecDeque<PoseRed>,
    /// El primer paquete ya coloco al jugador: no se interpola desde (0,0,0).
    visto: bool,
    /// Segundos que quedan de la inclinacion y el destello de dano.
    dolor_t: f32,
    /// Segundos desde que se sabe que esta muerto (para el desplome).
    muerte_t: f32,
}

fn normaliza_180(mut d: f32) -> f32 {
    while d < -180.0 {
        d += 360.0;
    }
    while d >= 180.0 {
        d -= 360.0;
    }
    d
}

/// `e/l.b(String)` del jar: quita los pares `&x` de los codigos de color.
fn limpiar_codigos_nombre(nombre: &str) -> String {
    let mut out = String::with_capacity(nombre.len());
    let mut it = nombre.chars();
    while let Some(c) = it.next() {
        if c == '&' {
            let _ = it.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// Conversion de un paquete de posicion del port a la pose que usaria el
/// NetworkPlayer del jar: +180 de yaw (el byte de yaw lleva +128), pitch
/// invertido (en el port x_rot positivo mira hacia arriba) y pies en z.
fn pose_de_red(j: &red::Jugador) -> PoseRed {
    PoseRed {
        x: j.x,
        y: j.y,
        z: j.z - 1.62,
        yaw: normaliza_180(j.yaw + 180.0),
        pitch: -j.pitch,
    }
}

/// NetworkPlayer.bb: el constructor del jar recibe y = ojo - 22/32 y setPos
/// centra una caja de 0.6x1.8 en ese punto. En pies eso deja
/// [pies + 0.0325, pies + 1.8325].
fn aplicar_pose_red(z: &mut crate::entity::Zombie, p: PoseRed) {
    z.e.x = p.x;
    z.e.y = p.y;
    z.e.z = p.z;
    z.e.bb = BlockBox {
        x0: p.x - 0.3,
        x1: p.x + 0.3,
        y0: p.y - 0.3,
        y1: p.y + 0.3,
        z0: p.z + 0.0325,
        z1: p.z + 1.8325,
    };
    z.yaw = p.yaw;
    z.x_rot = p.pitch;
}

fn colocar_otro(o: &mut OtroJugador, p: PoseRed) {
    aplicar_pose_red(&mut o.z, p);
    o.z.e.xo = p.x;
    o.z.e.yo = p.y;
    o.z.e.zo = p.z;
    o.z.yaw_o = p.yaw;
    o.z.yaw_cuerpo = p.yaw;
    o.z.yaw_cuerpo_o = p.yaw;
    o.z.x_rot_o = p.pitch;
    o.z.run = 0.0;
    o.z.run_o = 0.0;
    o.z.anim_step = 0.0;
    o.z.anim_step_o = 0.0;
    o.objetivo = p;
    o.cola.clear();
    o.visto = true;
}

/// Un tick de NetworkPlayer: super.tick, aiStep (consume la cola) y el bloque
/// de Mob.tick que mueve yBodyRot/run/animStep.
fn tick_otro(o: &mut OtroJugador) {
    o.z.e.tick_prev();
    o.z.anim_step_o = o.z.anim_step;
    o.z.yaw_cuerpo_o = o.z.yaw_cuerpo;
    o.z.yaw_o = o.z.yaw;
    o.z.x_rot_o = o.z.x_rot;
    o.z.run_o = o.z.run;
    o.z.tick_count += 1;
    // `int n2 = 5; do { if (size<=0) continue; pop; } while (n2-- > 0 && size > 10);`
    let mut n2 = 5i32;
    loop {
        let Some(p) = o.cola.pop_front() else { break };
        aplicar_pose_red(&mut o.z, p);
        let cond = n2 > 0;
        n2 -= 1;
        if !(cond && o.cola.len() > 10) {
            break;
        }
    }
    o.z.e.on_ground = true;
    let dx = o.z.e.x - o.z.e.xo;
    let dy = o.z.e.y - o.z.e.yo;
    let dist = (dx * dx + dy * dy).sqrt();
    let mut cuerpo = o.z.yaw_cuerpo;
    let mut paso = 0.0;
    let mut objetivo = 0.0;
    if dist > 0.05 {
        objetivo = 1.0;
        paso = dist * 3.0;
        cuerpo = -(dx.atan2(dy).to_degrees());
    }
    o.z.run += (objetivo - o.z.run) * 0.3;
    let d2 = normaliza_180(cuerpo - o.z.yaw_cuerpo);
    o.z.yaw_cuerpo += d2 * 0.1;
    let mut d3 = normaliza_180(o.z.yaw - o.z.yaw_cuerpo);
    let girado = d3 < -90.0 || d3 >= 90.0;
    d3 = d3.clamp(-75.0, 75.0);
    o.z.yaw_cuerpo = o.z.yaw - d3;
    o.z.yaw_cuerpo += d3 * 0.1;
    if girado {
        paso = -paso;
    }
    o.z.anim_step += paso;
}

/// Resultado del pick de entidades del jar (l.java:495-529).
#[derive(Clone, Copy, Debug, PartialEq)]
enum EntidadApuntada {
    Otro(usize),
    Mob(usize),
}

/// AABB.clip del jar: interseccion del segmento origen->fin con la caja.
/// Prueba las seis caras y devuelve la mas cercana al origen, como el
/// original (que elige por distancia al cuadrado).
fn clip_a_caja(origen: [f32; 3], fin: [f32; 3], caja: &BlockBox) -> Option<f32> {
    let d = [fin[0] - origen[0], fin[1] - origen[1], fin[2] - origen[2]];
    let mut mejor: Option<f32> = None;
    let mut probar = |t: f32, dentro: bool| {
        if t >= 0.0 && t <= 1.0 && dentro && mejor.map_or(true, |m| t < m) {
            mejor = Some(t);
        }
    };
    if d[0] * d[0] >= 1.0e-7 {
        for x in [caja.x0, caja.x1] {
            let t = (x - origen[0]) / d[0];
            let py = origen[1] + d[1] * t;
            let pz = origen[2] + d[2] * t;
            probar(t, py >= caja.y0 && py <= caja.y1 && pz >= caja.z0 && pz <= caja.z1);
        }
    }
    if d[1] * d[1] >= 1.0e-7 {
        for y in [caja.y0, caja.y1] {
            let t = (y - origen[1]) / d[1];
            let px = origen[0] + d[0] * t;
            let pz = origen[2] + d[2] * t;
            probar(t, px >= caja.x0 && px <= caja.x1 && pz >= caja.z0 && pz <= caja.z1);
        }
    }
    if d[2] * d[2] >= 1.0e-7 {
        for z in [caja.z0, caja.z1] {
            let t = (z - origen[2]) / d[2];
            let px = origen[0] + d[0] * t;
            let py = origen[1] + d[1] * t;
            probar(t, px >= caja.x0 && px <= caja.x1 && py >= caja.y0 && py <= caja.y1);
        }
    }
    let t = mejor?;
    let h = [d[0] * t, d[1] * t, d[2] * t];
    Some((h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt())
}

/// Proyecta un punto del mundo (x, altura, y) a la GUI de 240 de alto, con el
/// mismo campo de vision (70 grados) y los mismos ejes que `planea`/`render`.
/// Devuelve tambien la escala de la fuente (0.05 bloques por pixel del jar).
fn proyectar_nombre_escala(
    eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    p: [f32; 3],
    aspecto: f32,
    gui_ancho: f32,
) -> Option<(f32, f32, f32)> {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let fwd = [sy * cp, sp, -cy * cp];
    let der = [cy, 0.0, sy];
    let arr = [-sy * sp, cp, cy * sp];
    let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
    let zc = d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2];
    if zc < 0.5 {
        return None;
    }
    let xc = d[0] * der[0] + d[1] * der[1] + d[2] * der[2];
    let yc = d[0] * arr[0] + d[1] * arr[1] + d[2] * arr[2];
    let f = 1.0 / (35.0f32).to_radians().tan();
    let nx = (f / aspecto) * xc / zc;
    let ny = f * yc / zc;
    if nx.abs() > 1.15 || ny.abs() > 1.15 {
        return None;
    }
    // glScalef(0.05) sobre una GUI de 240: 0.05 * 120 = 6 unidades de GUI
    // por pixel de fuente y bloque proyectado a distancia zc.
    let esc = 6.0 * f / zc;
    Some((
        (nx * 0.5 + 0.5) * gui_ancho,
        (0.5 - ny * 0.5) * 240.0,
        esc,
    ))
}

fn proyectar_nombre(
    eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    p: [f32; 3],
    aspecto: f32,
    gui_ancho: f32,
) -> Option<(f32, f32)> {
    proyectar_nombre_escala(eye, yaw, pitch, p, aspecto, gui_ancho)
        .map(|(x, y, _)| (x, y))
}

/// Acumulador de tiempos del arnes RD_PERF, en microsegundos.
#[derive(Default)]
struct Perf {
    frames: u32,
    total: f64,
    tick: f64,
    mesh: f64,
    modelos: f64,
    render: f64,
    zombis: f64,
    particulas: f64,
    chunks: f64,
}

pub struct App {
    version: &'static str,
    modo: Modo,
    // Classic: 0 rompe (y el velo es liso), 1 pinta el bloque elegido. Lo
    // cambia el boton derecho, como Minecraft.editMode.
    edit_mode: u8,
    // Classic cuenta los chunk updates que enseña en el HUD (Chunk.updates).
    chunk_updates: u32,
    // Ventana de cada build y que hace Escape (antes de 0.0.10a cerraba).
    tamano: (u32, u32),
    escape_libera: bool,
    // 0.0.9a anadio el contador y el modo de construccion; c0.0.3a no los tiene.
    contador: bool,
    modo_edicion: bool,
    // Las mc- son aun mas antiguas: ni contador ni numero de version en pantalla.
    mostrar_version: bool,
    // mc-161616 anadio la Y para invertir el eje del raton.
    eje_y: bool,
    invertir_y: bool,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    /// Chunks con malla pendiente de reconstruir. La lista sobrevive entre
    /// frames: si una explosion deja cientos de columnas sucias, el remallado
    /// se reparte con un presupuesto de tiempo en vez de congelar un frame.
    malla_pendiente: VecDeque<usize>,
    nivel: Nivel,
    jugador: Jugador,
    zombis: Vec<Zombie>,
    particulas: Vec<Particula>,
    items: Vec<Item>,
    tnts: Vec<Tnt>,
    /// 0.26/0.27: F5 alterna la lluvia (LevelRenderer.H del jar).
    lluvia: bool,
    /// 0.24: distancia caida desde el ultimo apoyo, para el dano al aterrizar.
    caida: f32,
    keys: HashSet<String>,
    grabbed: bool,
    last: Instant,
    tick_acc: f32,
    pintura: u8,
    fps_frames: u32,
    fps_t: Instant,
    fps: u32,
    show_fps: bool,
    /// RD_PERF: tiempos por fotograma para medir el bucle en el arnes.
    perf: Option<Perf>,
    /// Chunks remallados en el fotograma actual (solo lo lee RD_PERF).
    perf_chunks: u32,
    // Classic ya enseña los fps en su propio HUD: F3 lo oculta en vez de abrir
    // otro contador. Empieza visible, como el original.
    hud_visible: bool,
    // Extras que el launcher activa por instancia (por defecto, todos menos G).
    extra_coords: bool,
    extra_shots: bool,
    extra_fullscreen: bool,
    g_repeat: bool,
    // 0.0.13a consume estos flancos una sola vez: mantener R ya no reinicia
    // la posicion y mantener salto no hace saltar al aterrizar.
    salto_presionado: bool,
    // Tactil (Android): un dedo por control, como en Pocket Edition. El stick
    // escribe las teclas w/a/s/d y los botones sintetizan el clic del raton de
    // la version, asi que las reglas de cada build no cambian.
    toques: Vec<(u64, ZonaTactil, (f32, f32))>,
    /// Cuanto se ha movido el dedo de "mirar": un toque quieto es un clic.
    mirar_movido: f32,
    /// Giro pendiente del dedo (grados) que consume `frame` con suavizado.
    mirar_dx: f32,
    mirar_dy: f32,
    /// RD_TAP_TEST=x,y;x,y: toques sinteticos, para probar los botones sin
    /// telefono (uno por frame).
    tap_prueba: Vec<(f64, f64)>,
    stick: (f32, f32),
    stick_activo: bool,
    dedo: (f32, f32),
    botones_tactiles: bool,
    /// Red local: None = un jugador. Se enciende con RD_RED (ver `arrancar_red`).
    red: Option<red::Sesion>,
    /// Los demas jugadores de la partida, con su modelo.
    otros: Vec<OtroJugador>,
    /// Piel propia ya decodificada (RD_SKIN); None = Steve de Rustium. Se
    /// envia por red y ocupa el trozo 0 de la tira.
    piel_propia: Option<Piel>,
    /// Ultima piel propia enviada por red (RGBA 64x32; vacio = por defecto).
    piel_enviada: Option<Vec<u8>>,
    /// Sesion de red para la que se calculo `piel_enviada`; al cambiar de
    /// sesion se reenvia la piel al nuevo anfitrion.
    piel_sesion: Option<(red::Rol, u32, u16)>,
    /// Pieles custom recibidas por red, por id de jugador.
    pieles_remotas: HashMap<u32, Piel>,
    /// Id de jugador remoto -> indice relativo de su trozo en la tira
    /// (despues de la tira base).
    piel_slots: HashMap<u32, usize>,
    /// Tira base resuelta al crear el renderer (solo existe con ventana).
    piel_base: Option<PielBase>,
    /// Segundos desde el ultimo paquete de posicion.
    red_t: f32,
    /// Segundos desde el ultimo latido de salud.
    red_salud_t: f32,
    /// Ultima salud enviada por la red.
    red_salud_enviada: i32,
    /// Aviso breve de la red en el HUD: (texto, segundos que quedan).
    red_aviso: Option<(String, f32)>,
    /// Ya se intento abrir/entrar una vez: no se repite en cada `resumed`.
    red_probado: bool,
    /// RD_CAPTURA: lista de PNG con sus segundos (ver `capturas`).
    captura_t: f32,
    captura_pedida: bool,
    /// Captura secreta de la primera entrada al mundo ya pedida.
    captura_mundo_hecha: bool,
    /// RD_CAPTURA admite varias rutas separadas por comas: (segundos, ruta).
    capturas: Vec<(f32, String)>,
    captura_i: usize,
    /// RD_BARRA: la barra ya se lleno (arnes).
    barra_puesta: bool,
    /// RD_TECLA: tecla del arnes con su segundo, tratada como la del teclado.
    tecla_arnes: Option<(Key, f32)>,
    tecla_hecha: bool,
    /// Cuanto se mantiene pulsada RD_TECLA, como una tecla de verdad.
    tecla_dur: f32,
    tecla_soltada: bool,
    salir: bool,
    /// Rayo del reinicio (1 a 0 en medio segundo).
    rayo_t: f32,
    /// Arnés: RD_PASEO avanza siempre y RD_PONER pone un bloque a los 2 s.
    paseo: bool,
    paseo_seg: f32,
    paseo_ini: f32,
    poner: bool,
    puesto: bool,
    /// Arnés: RD_DANO="seg,danio;seg,danio" aplica daño en esos instantes.
    dano_arnes: Vec<(f32, i32)>,
    /// Arnés: coloca al jugador a un lado del spawn mirando al otro lado.
    /// `Some(true)` = este (+x), `Some(false)` = oeste (-x), a 3 bloques.
    encuentro: Option<bool>,
    /// Arnés: deja una explanada de hierba alrededor del spawn.
    despejar: bool,
    despejado: bool,
    /// Arnés: mundo llano a la altura 32 para las capturas de red.
    plano: bool,
    reinicio_presionado: bool,
    fullscreen: bool,
    pedir_captura: bool,
    hit: Option<((i32, i32, i32), (i32, i32, i32))>,
    smoke_frames: u32,
    /// El arnes ya imprimio su linea: no repetirla mientras winit cierra.
    smoke_fin: bool,
    // 0.14a-0.30: mantener el boton repite la accion cada 5 ticks (0,25 s).
    mouse_repeat: Option<winit::event::MouseButton>,
    /// Ticks desde la ultima pulsacion o repeticion (l.java: M - P).
    repeat_ticks: i32,
    // 0.24/0.25: objeto en la mano (a/h del jar). `c`/`d` son la subida
    // interpolada, `e`/`f` el vaiven de 7 ticks y `mano_tile` el bloque que se
    // dibuja (0 = brazo).
    mano_c: f32,
    mano_d: f32,
    mano_e: i32,
    mano_f: bool,
    mano_tile: u8,
    // 0.24/0.25: romper a mano avanza un tick por vez (SurvivalMode.a(x,y,z,cara)).
    romper_pos: Option<(i32, i32, i32)>,
    romper_prog: i32,
    romper_espera: i32,
    // 0.0.16a: consola de chat y comandos adaptados a un solo jugador.
    chat_abierto: bool,
    chat_texto: String,
    chat_log: Vec<String>,
    chat_hasta: Option<Instant>,
    // 0.0.17a: lista de jugadores con Tab (en solitario, el jugador local).
    tab_lista: bool,
    // Punto de aparicion para /setspawn y /spawn.
    spawn: (f32, f32, f32),
    // 0.0.19a: barra rapida de nueve bloques y la casilla activa.
    hotbar: [u8; 9],
    hotbar_sel: usize,
    // Inventory.java de 0.24/0.25: bloque por casilla (-1 vacia), unidades que
    // hay en cada una y el popTime de la animacion al recoger (5 ticks).
    inv_slots: [i32; 9],
    inv_count: [u32; 9],
    inv_pop: [i32; 9],
    // 0.0.20a: inventario (B) y modo /solid.
    inventario_abierto: bool,
    inventario_sel: usize,
    inventario_ids: Vec<u8>,
    solid: bool,
    // 0.0.22a: sonido (M lo silencia) y 0.0.23a: menu de opciones con Escape.
    // 0.24/0.25 solo reproducen los pasos: se leen los OGG de los recursos
    // locales y no se inventan tonos para lo que el jar no llama.
    sonido: bool,
    audio: Sonido,
    // Entity.walkDist/nextStep: distancia acumulada * 0.6 y umbral del paso.
    paso_dist: f32,
    paso_siguiente: f32,
    pausa: bool,
    pausa_sel: usize,
    /// Pagina del menu de pausa: 0 = "Game menu" del jar, 1 = "Options".
    pausa_pagina: u8,
    /// Aviso bajo los botones de pausa: Save/Load no tienen pantalla propia
    /// en el port y sin esto el clic no daba ninguna senal visible.
    aviso_pausa: Option<String>,
    /// Ruta de level.dat que lee "Load level..". En el juego normal es
    /// `level.dat`; los tests la apuntan a un archivo temporal.
    ruta_level_dat: PathBuf,
    /// Posicion del cursor en pixeles de ventana (botones del menu 0.25).
    raton: (f32, f32),
    distancia_corta: bool,
    // 0.27-0.30: opciones que el jar guarda en options.txt. Music, View
    // bobbing, 3d anaglyph y Limit framerate se conservan como estado aunque el
    // port no tenga musica ni post-proceso; el texto y el toggle si coinciden.
    musica: bool,
    bobbing: bool,
    anaglifo: bool,
    limitar_fps: bool,
    /// Render distance del jar: 0 FAR, 1 NORMAL, 2 SHORT, 3 TINY. SHORT y TINY
    /// encienden la niebla corta que ya usaba el puerto.
    vista: u8,
    // 0.24/0.25 Survival Test.
    salud: i32,
    // lastHealth del jar: la vida que se tenia antes del golpe, para pintar los
    // corazones blancos de la vida perdida.
    salud_previa: i32,
    // airSupply de Mob.tick: 300 ticks (15 s) de aire; bajo el agua baja uno
    // por tick y al llegar a cero quita 2 de vida por tick.
    aire: i32,
    // invulnerableTime / hurtTime en ticks (Mob.hurt).
    invulnerable: i32,
    hurt_time: i32,
    // tickCount del Mob.tick del jar (semilla del temblor de los corazones).
    ticks: i32,
    flechas: i32,
    puntuacion: i32,
    muerto: bool,
    /// deathTime del jugador: la camara rueda con 40 - 8000/(deathTime+200).
    death_t: i32,
    golpe_t: f32,
    /// Ticks hasta el proximo intento de aparicion espontanea de mobs.
    spawn_mob_t: u32,
    setas_marrons: i32,
    bloques: [u32; 256],
    // 0.0.19a limita el bucle a 100 fps.
    ultimo_frame: Instant,
}

impl App {
    fn new(version: &'static str, modo: Modo) -> Self {
        declarar_dpi_aware();
        // El atlas es por build y tanto estas banderas como RD_ATLAS_VERSION
        // son globales del proceso. En el telefono se cambia de version sin
        // cerrar la app: sin reiniciar, la 0.30 heredaba el atlas de la build
        // anterior y la TNT y los iconos salian sin textura. RD_ATLAS_VERSION
        // solo lo fijaban algunas familias, asi que 0.26/0.27 y las
        // reconstruidas cargaban el terrain.png de otra version.
        tiles::reiniciar_atlas();
        std::env::set_var("RD_ATLAS_VERSION", version);
        // growTrees: 0.30-s lo deja activo y el creativo de 0.29+ lo apaga.
        tiles::usar_crecimiento_arboles(!es_tardia(version) || version == "0.28_01");
        if es_familia_014(version)
            || es_027_familia(version)
            || es_tardia(version)
            || es_030_s(version)
        {
            // 0.0.14a movio bedrock, agua y lava a 17/13/30. 0.26-0.30
            // conservan ese atlas, con el agua en el 14 (bandera 025).
            tiles::usar_atlas_014();
        }
        if es_supervivencia(version) || es_tardia(version) {
            // 0.24/0.25 y 0.26/0.27 traen el agua en el tile 14; 0.28-0.30-s
            // tambien heredan ese atlas.
            tiles::usar_atlas_025();
        }
        if es_020a(version) {
            // 0.0.20a..0.0.23a: el agua pasa al tile 14 y el 13 es la flor.
            tiles::usar_atlas_020();
        }
        if es_familia_014(version) {
            mesh::usar_sombras_liquidos(version != "c0.0.14a");
            // 0.0.15a estreno la lava mas brillante; las builds siguientes la
            // conservan. 0.0.14a y su _08 mantienen la lava original.
            mesh::usar_lava_brillante(
                es_familia_014(version)
                    && !matches!(version, "c0.0.14a" | "c0.0.14a_08"),
            );
        }
        // 0.24-0.30: el original sombrea cada cara con Level.getBrightness
        // (0.6 sin luz). En el port esas caras van en la capa 1 y aqui no
        // llevan niebla oscura, asi que el 0.6 se aplica en la malla.
        mesh::usar_luz_clasica(es_supervivencia(version) || es_tardia(version));
        // El original crea sus Random con la hora: el mundo cambia en cada
        // arranque. RD_SEEDS fija los cuatro filtros para el careo y
        // RD_SEED_FIJO conserva la semilla historica del port.
        let seed = if std::env::var_os("RD_SMOKE").is_some()
            || std::env::var_os("RD_SEED_FIJO").is_some()
        {
            SPAWN_SEED
        } else {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as i64)
                .unwrap_or(SPAWN_SEED)
        };
        // Level.a (generacion) llama al spawner inicial; Level.load no. El
        // puerto guarda solo los bloques, asi que al cargar se deja que el
        // spawner periodico vuelva a poblar el mundo, como el jar.
        let mut cargado = false;
        let mut nivel = match modo {
            Modo::Clasico if es_supervivencia(version) || es_tardia(version) => {
                Nivel::new_clasico_024(seed)
            }
            Modo::Clasico if es_023a(version) => Nivel::new_clasico_023(seed),
            Modo::Clasico if es_022a(version) => Nivel::new_clasico_022(seed),
            Modo::Clasico if es_021a(version) => Nivel::new_clasico_021(seed),
            Modo::Clasico if es_020a(version) => Nivel::new_clasico_020(seed),
            Modo::Clasico if es_019a(version) => Nivel::new_clasico_019(seed),
            Modo::Clasico if version == "c0.0.14a" => Nivel::new_clasico_014(seed),
            Modo::Clasico if version == "c0.0.14a_08" => Nivel::new_clasico_014a08(seed),
            Modo::Clasico
                if matches!(version, "c0.0.15a" | "c0.0.15a_01" | "c0.0.15a_02") =>
            {
                Nivel::new_clasico_015(seed)
            }
            // 0.0.16a-0.0.18a no cambian el mundo: siguen sobre el de 0.0.15a
            // (grava sumergida, roble pequeno y lava lenta).
            Modo::Clasico if es_familia_014(version) => Nivel::new_clasico_015(seed),
            Modo::Clasico if version == "c0.0.13a" => Nivel::new_013a_dev(seed),
            Modo::Clasico if version == "c0.0.13a_03" => Nivel::new_clasico_013a03(seed),
            Modo::Clasico if es_clasico_con_liquidos(version) => Nivel::new_clasico_012(seed),
            Modo::Clasico => Nivel::new_clasico(seed),
            Modo::Legacy => Nivel::new(seed),
        };
        // Level.load del jar: si en la carpeta del mundo hay un level.dat
        // guardado con "Save level..", la partida se retoma tal cual en vez
        // de regenerar el terreno con la semilla. El arnes de humo sigue
        // generando siempre un mundo limpio.
        if es_supervivencia(version) && std::env::var_os("RD_SMOKE").is_none() {
            cargado = nivel.load().is_some();
        }
        // El test necesita una cara de la capa de niebla: un techo sobre la
        // camara deja su columna a oscuras, como una casa del jugador.
        if std::env::var_os("RD_SMOKE").is_some()
            && std::env::var_os("RD_SMOKE_SIN_TECHO").is_none()
        {
            let cx = (nivel.ancho / 2) as i32;
            let cy = (nivel.alto / 2) as i32;
            for dx in -2..=2 {
                for dy in -2..=2 {
                    nivel.set(cx + dx, cy + dy, 50, tiles::PIEDRA);
                }
            }
        }
        // RubyDung.init: 10 zombis en (128,0,128) con resetPos (posicion al azar
        // en todo el mundo). RD_ZOMBIS_CERCA los pone delante para poder verlos;
        // RD_SMOKE_SIN_ZOMBIS deja la escena limpia para las capturas del velo.
        let cerca = std::env::var("RD_ZOMBIS_CERCA").is_ok();
        // La wiki de 0.0.13a_03 documenta que los mobs ya no aparecen de forma
        // natural. El arnes de humo puede seguir pidiendo uno con RD_SMOKE.
        let supervivencia = es_supervivencia(version);
        // 0.28 arranca en creativo y d/a borra las entidades del nivel: la
        // familia tardia no hereda los diez zombis del init de RubyDung, pero
        // SI usa su spawner inicial (ovejas en 0.28/0.29, seis tipos en 0.30).
        let sin_zombis = std::env::var_os("RD_SMOKE_SIN_ZOMBIS").is_some()
            || (!supervivencia
                && (version == "c0.0.13a_03" || es_familia_014(version))
                && std::env::var_os("RD_SMOKE").is_none());
        // Solo RubyDung crea diez zombis al cargar. Las Classic 0.15-0.23 solo
        // los sueltan con G; RD_ZOMBIS_CERCA sigue permitiendo la foto antigua.
        let mut zombis = Vec::new();
        if !sin_zombis
            && !supervivencia
            && !es_tardia(version)
            && (modo == Modo::Legacy || cerca)
        {
            let cx = (nivel.ancho / 2) as f32;
            let cy = (nivel.alto / 2) as f32;
            for i in 0..10 {
                let mut z = Zombie::new(&nivel, cx, 0.0, cy);
                // Classic: `character.a` deja la cabeza sin animar.
                z.cabeza_fija = true;
                if cerca {
                    z.e.set_pos(
                        cx + (i % 5) as f32 * 1.5 - 3.0,
                        cy - 6.0 - (i / 5) as f32 * 2.0,
                        nivel.fondo as f32 + 4.0,
                    );
                } else {
                    z.e.reset_pos(&nivel);
                }
                zombis.push(z);
            }
        }
        let (ancho_mundo, alto_mundo, fondo_mundo) = (nivel.ancho, nivel.alto, nivel.fondo);
        let mut jugador = Jugador::new(ancho_mundo, alto_mundo, fondo_mundo);
        // 0.28+ tiene Entity.footSize: el jugador sube escalones de hasta 0.5.
        jugador.escalon = es_027_familia(version) || es_tardia(version) || es_030_s(version);
        // Entity.move del jar sube nadando en todas estas builds (`z += 0.04`
        // con la tecla de salto dentro del agua). Desactivarlo en la familia
        // 0.24-0.30 dejaba al jugador pegado al fondo.
        jugador.salto_en_liquido = true;
        // 0.24/0.25: el spawn sale de Level.findSpawn() (mitad central, encima
        // del bloque mas alto y fuera del agua) y no del punto al azar viejo.
        // RD_POS y RD_SPAWN siguen mandando en el arnes de capturas.
        if supervivencia
            && std::env::var_os("RD_POS").is_none()
            && std::env::var_os("RD_SPAWN").is_none()
        {
            let (sx, sy, sz) = nivel.find_spawn();
            jugador.nacer_en(&nivel, sx, sy, sz);
        }
        // 0.14::Entity.resetPos usa Level.xSpawn/ySpawn/zSpawn, no la posicion
        // inicial (que cae desde depth+10). Antes R mandaba al jugador a 252.
        let spawn = if es_familia_014(version) {
            let (sx, sy, sz) = nivel.find_spawn();
            (sx as f32, sy as f32, sz as f32)
        } else {
            (jugador.x, jugador.y, jugador.z)
        };
        if supervivencia
            && !sin_zombis
            && std::env::var_os("RD_SMOKE_FOTO").is_some()
            && std::env::var_os("RD_SMOKE_ARANA").is_none()
        {
            // Escena de captura del arnes (solo RD_SMOKE_FOTO): busca una
            // llanura de cesped junto al spawn y pone un ejemplar de cada tipo
            // en arco delante de la camara. El juego normal no cambia.
            // El senuelo (creeper) va al frente y al centro; el resto se
            // reparte a 6 bloques sin taparse entre si.
            let fila = |i: usize, cx: f32, cy: f32| {
                // La foto puede llevar mas de tres mobs (arana en 0.27);
                // repetir posiciones evita el indice fuera de rango.
                let dx = [-3.4f32, -1.7, 3.4][i % 3];
                (cx + dx, cy - 6.0)
            };
            let mut foto = (jugador.x, jugador.y);
            'busca: for r in 1..=20 {
                let pasos = 8 * r;
                for k in 0..pasos {
                    let a = k as f32 * std::f32::consts::TAU / pasos as f32;
                    let cx = jugador.x + a.cos() * r as f32 * 2.0;
                    let cy = jugador.y + a.sin() * r as f32 * 2.0;
                    let suelo = altura_superficie(&nivel, cx, cy);
                    let hierba = |x: f32, y: f32| {
                        let s = altura_superficie(&nivel, x, y);
                        (s - suelo).abs() < 0.01
                            && nivel.get(x.floor() as i32, y.floor() as i32, s as i32 - 1)
                                == tiles::CESPED
                    };
                    if hierba(cx, cy) && (0..3).all(|i| { let (mx, my) = fila(i, cx, cy); hierba(mx, my) }) {
                        foto = (cx, cy);
                        break 'busca;
                    }
                }
            }
            let suelo = altura_superficie(&nivel, foto.0, foto.1);
            jugador.set_pos(foto.0, foto.1, suelo + 1.62);
            println!("FOTO cam={:.1},{:.1} suelo={:.1}", foto.0, foto.1, suelo);
            // Senuelo en el indice 0: el arnes de smoke coloca siempre el
            // primer mob a tres bloques de la camara y no lo dibuja, asi que se
            // lleva ese hueco y la fila queda limpia.
            zombis.push(Zombie::new_tipo(
                &nivel,
                foto.0,
                foto.1,
                altura_superficie(&nivel, foto.0, foto.1) + 0.1,
                TipoMob::Creeper,
            ));
            let mut fila_mobs = vec![TipoMob::Zombi, TipoMob::Esqueleto, TipoMob::Cerdo];
            if es_027_familia(version) {
                fila_mobs.push(TipoMob::Arana);
            }
            for (i, tipo) in fila_mobs.iter().enumerate() {
                let (mx, my) = fila(i, foto.0, foto.1);
                let mz = altura_superficie(&nivel, mx, my) + 0.1;
                let mut z = Zombie::new_tipo(&nivel, mx, my, mz, *tipo);
                z.e.set_pos(mx, my, mz);
                // El render interpola xo/yo/zo -> x/y/z con la fraccion de tick;
                // sin esto quedaban dibujados en el origen del mundo.
                z.e.xo = mx;
                z.e.yo = my;
                z.e.zo = mz;
                z.rot = (foto.0 - mx).atan2(foto.1 - my);
                z.yaw = -z.rot.to_degrees();
                z.yaw_o = z.yaw;
                z.yaw_cuerpo = z.yaw;
                z.yaw_cuerpo_o = z.yaw;
                z.x_rot = z.default_look_angle;
                z.x_rot_o = z.x_rot;
                zombis.push(z);
            }
        } else if supervivencia
            && !sin_zombis
            && !es_030_s(version)
            && std::env::var_os("RD_SMOKE_ARANA").is_some()
        {
            // Captura de la arana: despeja una explanada y la pone a tres
            // bloques de la camara. El resto de la escena lo pone el spawner
            // real del jar, no la corona de seis mobs que habia antes.
            let (px, py) = (jugador.x, jugador.y);
            let suelo = altura_superficie(&nivel, px, py) as i32;
            for dx in -7..=7 {
                for dy in -7..=7 {
                    for dz in 0..6 {
                        nivel.set(px as i32 + dx, py as i32 + dy, suelo + dz, tiles::AIRE);
                    }
                    nivel.set(px as i32 + dx, py as i32 + dy, suelo - 1, tiles::CESPED);
                }
            }
            jugador.set_pos(px, py, suelo as f32 + 1.62);
            // yaw 0 mira a -y (como la escena de la oveja); -90 mira a +x.
            jugador.y_rot = -90.0;
            jugador.x_rot = 0.0;
            let mx = px + 3.0;
            let my = py;
            let mz = suelo as f32 + 0.1;
            let mut z = Zombie::new_tipo(&nivel, mx, my, mz, TipoMob::Arana);
            z.e.set_pos(mx, my, mz);
            z.rot = std::f32::consts::FRAC_PI_2;
            z.yaw = -90.0;
            z.yaw_cuerpo = -90.0;
            zombis.push(z);
        }
        // RD_SMOKE_HERIDO hiere a los mobs de la fila desde +X para poder ver en
        // pantalla hacia donde inclina y hacia donde cae. RD_SMOKE_HERIDO=muerto
        // lo mata, para la captura del desplome.
        if let Ok(modo) = std::env::var("RD_SMOKE_HERIDO") {
            for z in zombis.iter_mut() {
                z.hurt(4, Some((1.0, 0.0)));
                if modo == "muerto" {
                    z.salud = 0;
                    z.death_time = 2;
                }
                println!(
                    "HERIDO x={:.2} y={:.2} yaw={:.1} hurtDir={:.1} salud={}",
                    z.e.x, z.e.y, z.yaw, z.hurt_dir, z.salud
                );
            }
        }
        // Capturas del arnes (RD_SMOKE_FOTO): la camara va a un punto seco y
        // llano, mirando a la explanada. RD_POS y RD_FIJA siguen mandando.
        if !supervivencia
            && std::env::var_os("RD_SMOKE_FOTO").is_some()
            && std::env::var_os("RD_POS").is_none()
            && std::env::var_os("RD_FIJA").is_none()
        {
            if let Some((sx, sy, yaw)) = sitio_foto(&nivel, jugador.x, jugador.y) {
                let suelo = altura_superficie(&nivel, sx, sy);
                jugador.set_pos(sx, sy, suelo + 1.62);
                jugador.xo = sx;
                jugador.yo = sy;
                jugador.zo = suelo + 1.62;
                jugador.y_rot = yaw;
                jugador.x_rot = -5.0;
                println!("FOTO cam={:.1},{:.1} suelo={:.1} yaw={:.1}", sx, sy, suelo, yaw);
            }
        }
        let hotbar = if es_tardia(version) {
            hotbar_tardia()
        } else if es_020a(version) {
            hotbar_020()
        } else if es_019a(version) {
            hotbar_019()
        } else {
            [0u8; 9]
        };
        let inventario_ids = if es_tardia(version) {
            paleta_tardia()
        } else if es_020a(version) {
            paleta_020()
        } else if es_027_familia(version) {
            paleta_027()
        } else {
            Vec::new()
        };
        let mut app = App {
            version,
            modo,
            // RD_SMOKE_PINTAR abre el arnes en modo construir para las capturas
            // del preview de colocacion.
            edit_mode: if std::env::var_os("RD_SMOKE_PINTAR").is_some() { 1 } else { 0 },
            chunk_updates: 0,
            tamano: tamano_inicial((1024, 768)),
            escape_libera: true,
            // 0.0.9a anadio el contador. 0.23a lo conserva detras de
            // Options.showFrameRate; 0.24-0.30 tambien lo encienden con F3.
            contador: true,
            modo_edicion: true,
            mostrar_version: true,
            eje_y: false,
            invertir_y: false,
            window: None,
            renderer: None,
            malla_pendiente: VecDeque::new(),
            nivel,
            jugador,
            spawn,
            zombis,
            particulas: Vec::new(),
            items: Vec::new(),
            tnts: Vec::new(),
            // `l.H` del jar nace en false: solo F5 (tecla 63) la enciende. El
            // arnes puede arrancar mojado con RD_SMOKE_LLUVIA.
            lluvia: std::env::var_os("RD_SMOKE_LLUVIA").is_some() && hay_lluvia(version),
            caida: 0.0,
            keys: HashSet::new(),
            grabbed: false,
            last: Instant::now(),
            tick_acc: 0.0,
            // 0.24/0.25 tambien arrancan con lo que haya en la casilla elegida
            // (Inventory.getSelected): barra vacia = mano vacia, no piedra.
            pintura: if es_019a(version) || es_supervivencia(version) || es_tardia(version) {
                hotbar[0]
            } else {
                tiles::PIEDRA
            },
            fps_frames: 0,
            fps_t: Instant::now(),
            fps: 0,
            show_fps: false,
            perf: std::env::var_os("RD_PERF").map(|_| Perf::default()),
            perf_chunks: 0,
            hud_visible: std::env::var_os("RD_SMOKE_SIN_HUD").is_none(),
            extra_coords: std::env::var_os("RD_F3_COORDS").is_some(),
            extra_shots: std::env::var_os("RD_F2_SHOTS").is_some(),
            extra_fullscreen: std::env::var_os("RD_F11_FULLSCREEN").is_some(),
            g_repeat: std::env::var_os("RD_G_REPEAT").is_some(),
            salto_presionado: false,
            toques: Vec::new(),
            mirar_movido: 0.0,
            mirar_dx: 0.0,
            mirar_dy: 0.0,
            tap_prueba: std::env::var("RD_TAP_TEST")
                .map(|v| {
                    v.split(';')
                        .filter_map(|p| {
                            let (x, y) = p.split_once(',')?;
                            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            stick: (0.0, 0.0),
            stick_activo: false,
            dedo: (0.0, 0.0),
            botones_tactiles: cfg!(target_os = "android")
                || std::env::var_os("RD_TACTIL").is_some(),
            red: None,
            otros: Vec::new(),
            piel_propia: std::env::var_os("RD_SKIN")
                .map(PathBuf::from)
                .and_then(|p| crate::render::cargar_png_de_ruta(&p)),
            piel_enviada: None,
            piel_sesion: None,
            pieles_remotas: HashMap::new(),
            piel_slots: HashMap::new(),
            piel_base: None,
            red_t: 0.0,
            red_salud_t: 0.0,
            red_salud_enviada: 20,
            red_aviso: None,
            red_probado: false,
            captura_t: 0.0,
            captura_pedida: false,
            captura_mundo_hecha: false,
            capturas: {
                let rutas: Vec<String> = std::env::var("RD_CAPTURA")
                    .map(|v| {
                        v.split(',')
                            .map(|x| x.trim().to_string())
                            .filter(|x| !x.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let segs: Vec<f32> = std::env::var("RD_CAPTURA_SEGUNDOS")
                    .map(|v| {
                        v.split(',')
                            .filter_map(|x| x.trim().parse::<f32>().ok())
                            .collect()
                    })
                    .unwrap_or_default();
                rutas
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| (segs.get(i).copied().unwrap_or(3.0), r))
                    .collect()
            },
            captura_i: 0,
            tecla_arnes: std::env::var("RD_TECLA")
                .ok()
                .and_then(|v| tecla_de(&v))
                .map(|k| {
                    let seg = std::env::var("RD_TECLA_SEG")
                        .ok()
                        .and_then(|v| v.trim().parse::<f32>().ok())
                        .unwrap_or(3.0);
                    (k, seg)
                }),
            barra_puesta: false,
            tecla_hecha: false,
            tecla_dur: std::env::var("RD_TECLA_DUR")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| *v >= 0.0)
                .unwrap_or(0.25),
            tecla_soltada: false,
            salir: false,
            rayo_t: 0.0,
            paseo: std::env::var_os("RD_PASEO").is_some(),
            paseo_seg: std::env::var("RD_PASEO_SEG")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| *v > 0.0)
                .unwrap_or(1.2),
            paseo_ini: std::env::var("RD_PASEO_INI")
                .ok()
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(2.0),
            poner: std::env::var_os("RD_PONER").is_some(),
            puesto: false,
            dano_arnes: std::env::var("RD_DANO")
                .map(|v| {
                    v.split(';')
                        .filter_map(|p| {
                            let (s, d) = p.split_once(',')?;
                            Some((s.trim().parse().ok()?, d.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            encuentro: std::env::var("RD_ENCUENTRO").ok().map(|v| v.trim() != "oeste"),
            despejar: std::env::var_os("RD_DESPEJAR").is_some(),
            despejado: false,
            plano: std::env::var_os("RD_PLANO").is_some(),
            reinicio_presionado: false,
            fullscreen: false,
            pedir_captura: false,
            hit: None,
            smoke_frames: 0,
            smoke_fin: false,
            mouse_repeat: None,
            repeat_ticks: 0,
            mano_c: 0.0,
            mano_d: 0.0,
            mano_e: 0,
            mano_f: false,
            mano_tile: 0,
            romper_pos: None,
            romper_prog: 0,
            romper_espera: 0,
            chat_abierto: false,
            chat_texto: String::new(),
            chat_log: Vec::new(),
            chat_hasta: None,
            tab_lista: false,
            hotbar,
            hotbar_sel: 0,
            inv_slots: [-1; 9],
            inv_count: [0; 9],
            inv_pop: [0; 9],
            inventario_abierto: false,
            inventario_sel: 0,
            inventario_ids,
            solid: false,
            sonido: true,
            // El motor solo se crea donde hay sonidos: las Survival Test y las
            // Late Classic. Antes solo `es_supervivencia`, y las creativas
            // 0.28-0.30 quedaban con `tx: None`: cada `tocar` se perdia.
            audio: Sonido::nuevo(es_supervivencia(version) || es_tardia(version)),
            paso_dist: 0.0,
            paso_siguiente: 0.0,
            pausa: false,
            pausa_sel: 0,
            pausa_pagina: 0,
            aviso_pausa: None,
            ruta_level_dat: PathBuf::from("level.dat"),
            raton: (0.0, 0.0),
            distancia_corta: false,
            musica: true,
            bobbing: true,
            anaglifo: false,
            limitar_fps: false,
            vista: 0,
            salud: 20,
            salud_previa: 20,
            aire: 300,
            invulnerable: 0,
            hurt_time: 0,
            ticks: 0,
            flechas: 20,
            puntuacion: 0,
            muerto: false,
            death_t: 0,
            golpe_t: 0.0,
            spawn_mob_t: 0,
            setas_marrons: 0,
            bloques: [0; 256],
            ultimo_frame: Instant::now(),
        };
        if es_030_s(version) {
            // d/c.b(Player): 10 TNT en la ultima casilla; el resto vacio.
            app.inv_slots[8] = tiles::TNT as i32;
            app.inv_count[8] = 10;
            app.hotbar[8] = tiles::TNT;
            app.pintura = app.hotbar[app.hotbar_sel];
        }
        // d/c.b(Level): el spawner inicial de 0.30 (seis tipos) tambien corre
        // en la variante creativa 0.30-c.
        if (es_030_s(version) || es_030_c(version))
            && !sin_zombis
            && std::env::var_os("RD_SMOKE_FOTO").is_none()
        {
            app.sembrar_inicial_030();
        }
        // Level.a de 0.24/0.25/0.27: el spawner inicial del jar, con
        // width*height*depth/800 intentos. Las versiones creativas no lo usan.
        if es_supervivencia(version)
            && !es_030_s(version)
            && !sin_zombis
            && !cargado
            && std::env::var_os("RD_SMOKE_FOTO").is_none()
            && std::env::var_os("RD_SMOKE_ARANA").is_none()
        {
            app.sembrar_inicial_survival();
        }
        // 0.28/0.29 creativo: su level/b siempre acaba creando una oveja. La
        // 0.30 creativa ya paso por el spawner de seis tipos.
        if es_tardia(version)
            && !es_030_c(version)
            && !sin_zombis
            && !cargado
            && std::env::var_os("RD_SMOKE_FOTO").is_none()
        {
            app.sembrar_inicial_ovejas();
        }
        // Censo oculto del arnes: cuenta los tipos que dejo el spawner. Sirve
        // para comprobar 0.28/0.29 (solo ovejas), 0.30 (seis tipos) y que
        // 0.15 no hereda los diez zombis de RubyDung.
        if std::env::var_os("RD_SMOKE").is_some()
            && std::env::var_os("RD_SMOKE_CENSO").is_some()
        {
            let mut n = [0usize; 6];
            for z in &app.zombis {
                n[match z.tipo {
                    TipoMob::Zombi => 0,
                    TipoMob::Esqueleto => 1,
                    TipoMob::Creeper => 2,
                    TipoMob::Cerdo => 3,
                    TipoMob::Arana => 4,
                    TipoMob::Oveja => 5,
                    TipoMob::Jugador => 0,
                }] += 1;
            }
            println!(
                "CENSO zombi={} esqueleto={} creeper={} cerdo={} arana={} oveja={}",
                n[0], n[1], n[2], n[3], n[4], n[5]
            );
        }
        // Escena de captura de la oveja: RD_SMOKE_OVEJA=1 deja dos ovejas
        // delante de la camara (la segunda esquilada con =2). No toca el
        // juego normal.
        if let Ok(oveja) = std::env::var("RD_SMOKE_OVEJA") {
            app.zombis.clear();
            let (px, py) = (app.jugador.x, app.jugador.y);
            // Despeja una explanada para que la hierba alta y los arbustos no
            // tapen el modelo en la captura.
            let suelo = altura_superficie(&app.nivel, px, py) as i32;
            for dx in -7..=7 {
                for dy in -7..=7 {
                    for dz in 0..6 {
                        app.nivel.set(px as i32 + dx, py as i32 + dy, suelo + dz, tiles::AIRE);
                    }
                    app.nivel.set(px as i32 + dx, py as i32 + dy, suelo - 1, tiles::CESPED);
                }
            }
            app.jugador.set_pos(px, py, suelo as f32 + 1.62);
            app.jugador.y_rot = 0.0;
            app.jugador.x_rot = 0.0;
            let mut sitio = |dx: f32, esquilada: bool| {
                let (sx, sy) = (px + dx, py - 4.0);
                let sz = suelo as f32 + 0.1;
                let mut z = Zombie::new_tipo(&app.nivel, sx, sy, sz, TipoMob::Oveja);
                z.e.set_pos(sx, sy, sz);
                z.has_fur = !esquilada;
                z.rot = std::f32::consts::PI;
                z.yaw = -180.0;
                z.yaw_cuerpo = -180.0;
                app.zombis.push(z);
            };
            sitio(0.0, false);
            if oveja == "2" {
                sitio(3.0, true);
            }
            println!("OVEJA escena=1");
        }
        // Arnés: abre el inventario (B) en cualquier version.
        if std::env::var_os("RD_INVENTARIO").is_some() {
            app.inventario_abierto = true;
            app.inventario_sel = 0;
        }
        // Arnés de captura: permite teclear/ejecutar un comando sin enviar
        // entrada sintética a la ventana. Solo existe con RD_SMOKE.
        if std::env::var_os("RD_SMOKE").is_some() {
            if let Ok(texto) = std::env::var("RD_SMOKE_CHAT") {
                app.chat_abierto = true;
                app.chat_texto = texto;
            }
            if let Ok(comando) = std::env::var("RD_SMOKE_COMANDO") {
                app.ejecutar_comando(&comando);
            }
            if std::env::var_os("RD_SMOKE_FPS").is_some() {
                app.show_fps = true;
            }
            // RD_SMOKE_RATON=x,y coloca el cursor en pixeles fisicos para
            // fotografiar el estado hover de los botones sin mover el raton.
            if let Ok(v) = std::env::var("RD_SMOKE_RATON") {
                if let Some((x, y)) = v.split_once(',') {
                    app.raton = (
                        x.trim().parse().unwrap_or(0.0),
                        y.trim().parse().unwrap_or(0.0),
                    );
                }
            }
            // RD_SMOKE_SALUD=N deja la vida a N corazones (0..20) para las
            // capturas de corazones llenos, medios y vacios.
            if let Ok(v) = std::env::var("RD_SMOKE_SALUD") {
                if let Ok(n) = v.trim().parse::<i32>() {
                    app.salud = n.clamp(0, 20);
                }
            }
            // RD_SMOKE_AIRE=N fija el airSupply (0..300) para las burbujas.
            if let Ok(v) = std::env::var("RD_SMOKE_AIRE") {
                if let Ok(n) = v.trim().parse::<i32>() {
                    app.aire = n.clamp(0, 300);
                }
            }
            if std::env::var_os("RD_SMOKE_CAMINA").is_some() {
                app.keys.insert("w".to_string());
            }
            if std::env::var_os("RD_SMOKE_PASOS").is_some() {
                let bx = app.jugador.x.floor() as i32;
                let by = app.jugador.y.floor() as i32;
                let bz = (app.jugador.z - 1.82).floor() as i32;
                // RD_SMOKE_BLOQUE permite probar el sonido de otro material.
                let bloque = std::env::var("RD_SMOKE_BLOQUE")
                    .ok()
                    .and_then(|v| v.parse::<u8>().ok())
                    .unwrap_or(tiles::PIEDRA);
                app.nivel.set(bx, by, bz, bloque);
                app.jugador.on_ground = true;
                app.paso_dist = 2.0;
                app.paso_siguiente = 1.0;
                app.actualizar_pasos();
            }
            // Verificacion del sonido de romper: pone una piedra bajo los pies
            // y llama al mismo `romper` del juego. Solo existe en el arnes.
            if std::env::var_os("RD_SMOKE_ROMPER").is_some() {
                let bx = app.jugador.x.floor() as i32;
                let by = app.jugador.y.floor() as i32;
                let bz = (app.jugador.z - 1.82).floor() as i32;
                app.nivel.set(bx, by, bz, tiles::PIEDRA);
                let roto = app.romper(bx, by, bz);
                println!(
                    "ROMPER pos={:.1},{:.1},{:.1} bloque=piedra ok={roto}",
                    app.jugador.x, app.jugador.y, app.jugador.z
                );
            }
            if std::env::var_os("RD_SMOKE_HOTBAR").is_some() {
                println!("HOTBAR ids={:?}", app.hotbar);
            }
            if std::env::var_os("RD_SMOKE_MANO_VACIA").is_some() {
                // Deja la mano sin bloque para ver el brazo y la piel.
                app.pintura = 0;
                app.mano_tile = 0;
                app.mano_c = 0.0;
                app.mano_d = 0.0;
                app.mano_e = 0;
                app.mano_f = false;
            }
            // Verificacion real del audio: decodifica un paso local y espera a
            // que waveOut lo reproduzca. Solo existe en el arnes.
            if std::env::var_os("RD_SMOKE_SONIDO").is_some() {
                match super::sonido::Sonido::probar() {
                    Some((muestras, canales, hz, true)) => println!(
                        "SONIDO OK muestras={muestras} canales={canales} hz={hz}"
                    ),
                    Some((muestras, canales, hz, false)) => println!(
                        "SONIDO FALLO muestras={muestras} canales={canales} hz={hz}"
                    ),
                    None => println!("SONIDO FALLO sin ficheros o sin decodificador"),
                }
            }
            // Verificacion del boton Save level: abre el menu y ejecuta la
            // misma accion que el clic/Enter. El level.dat se escribe en el
            // directorio de trabajo de la partida.
            if std::env::var_os("RD_SMOKE_GUARDAR").is_some() {
                app.abrir_pausa();
                app.pausa_sel = 3;
                app.accion_pausa();
                println!("GUARDAR accion=Save level");
            }
            // RD_SMOKE_POS="x,y,z" y RD_SMOKE_YAW para las capturas del borde
            // sin teletransporte (0.25 no tiene /tp).
            // RD_SMOKE_VISTA=0..3 fija la distancia de dibujado de c0.0.12a
            // para carear las capturas de la F (FAR, NORMAL, SHORT, TINY).
            if let Ok(v) = std::env::var("RD_SMOKE_VISTA") {
                app.vista = v.parse::<u8>().unwrap_or(0) & 3;
                app.distancia_corta = app.vista >= 2;
            }
            if let Ok(p) = std::env::var("RD_SMOKE_POS") {
                let n: Vec<f32> = p.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                if n.len() >= 3 {
                    app.jugador.set_pos(n[0], n[1], n[2]);
                }
            }
            if let Ok(y) = std::env::var("RD_SMOKE_YAW") {
                app.jugador.y_rot = y.parse().unwrap_or(app.jugador.y_rot);
            }
            if let Ok(p) = std::env::var("RD_SMOKE_PITCH") {
                app.jugador.x_rot = p.parse().unwrap_or(app.jugador.x_rot);
            }
            // Escena minima para mirar la punteria de un mob: uno delante,
            // a la misma altura de los pies, y la camara mirandolo.
            if std::env::var_os("RD_SMOKE_IA").is_some() {
                app.zombis.clear();
                let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
                app.zombis.push(Zombie::new_tipo(
                    &app.nivel,
                    px + 4.0,
                    py,
                    pz - 0.72,
                    TipoMob::Zombi,
                ));
                app.jugador.y_rot = 90.0;
                app.jugador.x_rot = 0.0;
            }
            // Dos flechas delante de la camara (una del jugador y otra de
            // esqueleto) para la captura del modelo de Arrow.render.
            if std::env::var_os("RD_SMOKE_FLECHA").is_some() {
                let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
                app.jugador.y_rot = 90.0;
                app.jugador.x_rot = 0.0;
                // Vuelan de lado (eje +y) para que la camara las vea de perfil.
                app.particulas.push(Particula::nueva_flecha(
                    px + 3.0,
                    py,
                    pz + 0.55,
                    0.0,
                    1.0,
                    0.0,
                    true,
                    None,
                    1.2,
                    7,
                ));
                app.particulas.push(Particula::nueva_flecha(
                    px + 3.0,
                    py,
                    pz - 0.55,
                    0.0,
                    1.0,
                    0.0,
                    false,
                    Some(99),
                    1.0,
                    3,
                ));
                for p in app.particulas.iter_mut() {
                    // Quietas en el sitio para la foto (Arrow.hasHit).
                    p.clavada = true;
                }
            }
            // Captura del menu de pausa sin tocar el teclado del equipo:
            // RD_SMOKE_PAUSA abre "Game menu" y RD_SMOKE_PAGINA=1, "Options".
            if std::env::var_os("RD_SMOKE_PAUSA").is_some() {
                app.abrir_pausa();
                match std::env::var("RD_SMOKE_PAGINA").ok().as_deref() {
                    Some("1") => {
                        app.pausa_pagina = 1;
                        app.pausa_sel = 0;
                    }
                    Some("3") => {
                        app.pausa_pagina = 3;
                        app.pausa_sel = 0;
                    }
                    _ => {}
                }
            }
            // Captura de Select block (0.28-0.30) sin entrada sintetica.
            if std::env::var_os("RD_SMOKE_INVENTARIO").is_some() {
                app.inventario_abierto = true;
                app.inventario_sel = 0;
            }
            // Pantalla de muerte de c/p.java para las capturas: RD_SMOKE_MUERTO=1.
            if std::env::var_os("RD_SMOKE_MUERTO").is_some() {
                app.salud = 0;
                app.muerto = true;
                app.puntuacion = 0;
            }
            // Barra rapida con contenido para las capturas: RD_SMOKE_BARRA=1.
            // Bloques, flores y setas para comprobar sus iconos.
            if std::env::var_os("RD_SMOKE_BARRA").is_some() {
                for (i, id) in [1u8, 3, 4, 5, 10, 36, 37, 38, 39].iter().enumerate() {
                    if let Some(s) = app.inv_add(*id) {
                        app.inv_count[s] = i as u32 + 2;
                    }
                }
                app.hotbar_sel = 0;
                app.sincronizar_barra();
            }
            // Barra VACIA para la captura de la mano sin bloque (el brazo):
            // RD_SMOKE_VACIA=1.
            if std::env::var_os("RD_SMOKE_VACIA").is_some() {
                app.inv_slots = [-1; 9];
                app.inv_count = [0; 9];
                app.hotbar_sel = 0;
                app.sincronizar_barra();
            }
        }
        // 0.27: paleta de pruebas con los bloques nuevos. El jar no tiene
        // inventario; se reutiliza el de 0.0.20a (B) para poder colocar TNT y
        // losas sin teclas ni comandos inventados.
        if es_027_familia(version) && std::env::var_os("RD_SMOKE_VACIA").is_none() {
            for id in [
                tiles::HIERRO,
                tiles::LOSA,
                tiles::LOSA_MITAD,
                tiles::LADRILLOS,
                tiles::TNT,
                tiles::LIBROS,
                tiles::ADOQUIN_MUSGO,
                tiles::ESPONJA,
                tiles::CRISTAL,
            ] {
                if let Some(s) = app.inv_add(id) {
                    app.inv_count[s] = 64;
                }
            }
            app.hotbar_sel = 0;
            app.sincronizar_barra();
        }
        // level.dat solo trae los bloques: si el mundo venia de un guardado,
        // el inventario y la casilla elegida salen de jugador.dat. Va despues
        // de la paleta de 0.27 para que el guardado mande sobre ella.
        if cargado {
            app.cargar_jugador();
        }
        // RD_SMOKE_HOJAS: un cubo de hojas y un sapling delante de la camara.
        // Solo existe con RD_SMOKE; sirve para ver que las hojas dibujan todas
        // sus caras y que el sapling no tapa el mundo como un bloque solido.
        if std::env::var_os("RD_SMOKE_HOJAS").is_some() {
            let (px, py) = (app.jugador.x, app.jugador.y);
            let s = altura_superficie(&app.nivel, px, py - 6.0) as i32;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in 1..=3 {
                        app.nivel.set(
                            (px + dx as f32) as i32,
                            (py - 6.0 + dy as f32) as i32,
                            s + dz,
                            tiles::HOJAS,
                        );
                    }
                }
            }
            app.nivel.set(px as i32, (py - 3.0) as i32, s, tiles::ARBUSTO);
            app.jugador.x_rot = 0.0;
            println!("HOJAS escena=1");
        }
        // RD_SMOKE_027 monta delante de la camara una losa de media altura,
        // una losa doble, ladrillos y una TNT encendida, para las capturas.
        if std::env::var_os("RD_SMOKE_TNT").is_some() {
            let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
            app.tnts.push(Tnt::new(px, py - 4.0, pz - 1.0));
            println!("TNT delante x={px:.1} y={:.1} z={:.1}", py - 4.0, pz - 1.0);
        }
        if std::env::var_os("RD_SMOKE_FLECHAS").is_some() {
            app.zombis.clear();
            let (px, py) = (app.jugador.x, app.jugador.y);
            // Mirar abajo y tener el esqueleto cerca para ver las flechas
            // sobre la hierba en la captura del arnes.
            app.jugador.x_rot = -35.0;
            let s = altura_superficie(&app.nivel, px, py - 2.0) as f32 + 0.1;
            let mut z = Zombie::new_tipo(&app.nivel, px, py - 2.0, s, TipoMob::Esqueleto);
            z.e.set_pos(px, py - 2.0, s);
            app.zombis.push(z);
            app.before_remove(0);
            app.zombis.clear();
            println!(
                "FLECHAS particulas={} contador={}",
                app.particulas.len(),
                app.flechas
            );
        }
        if std::env::var_os("RD_SMOKE_027").is_some() {
            let (px, py) = (app.jugador.x, app.jugador.y);
            let s = altura_superficie(&app.nivel, px - 2.0, py - 5.0) as i32;
            app.nivel
                .set((px - 4.0) as i32, (py - 5.0) as i32, s, tiles::LOSA_MITAD);
            app.nivel
                .set((px - 2.5) as i32, (py - 5.0) as i32, s, tiles::LOSA);
            app.nivel
                .set((px + 1.0) as i32, (py - 5.0) as i32, s, tiles::LADRILLOS);
            app.tnts
                .push(Tnt::new(px + 3.0, py - 8.0, s as f32 + 2.0));
            println!("TNT x={:.1} y={:.1} z={:.1}", px + 3.0, py - 8.0, s as f32 + 2.0);
        }
        if std::env::var_os("RD_SMOKE_FISICA").is_some() {
            // Arnes oculto de la ronda del jugador: imprime los valores que
            // salen de las mismas funciones del juego, no constantes escritas
            // a mano. Corre una sola vez y no toca la partida normal.
            let mut n = Nivel::new(12345);
            for x in 8..13 {
                for y in 8..13 {
                    for z in 0..n.fondo {
                        n.set(x, y, z as i32, if z <= 10 { tiles::PIEDRA } else { tiles::AIRE });
                    }
                }
            }
            let mut j = Jugador::new(64, 64, 64);
            j.set_pos(10.5, 10.5, 11.0 + 1.62);
            j.on_ground = true;
            j.tick_con(&n, 0.0, 0.0, true, true, false, true);
            let salto = j.zd;
            let mut sostenido = Jugador::new(64, 64, 64);
            sostenido.set_pos(10.5, 10.5, 11.0 + 1.62);
            sostenido.on_ground = true;
            sostenido.tick_con(&n, 0.0, 0.0, false, true, false, true);
            let sin_flanco = sostenido.zd;
            for z in 11..14 {
                n.set(10, 10, z, tiles::AGUA);
            }
            let mut agua = Jugador::new(64, 64, 64);
            agua.set_pos(10.5, 10.5, 11.0 + 1.62);
            agua.on_ground = true;
            agua.tick_con(&n, 0.0, 0.0, true, true, false, false);
            let nadar = agua.zd;
            n.set(10, 10, 11, tiles::AIRE);
            n.set(11, 10, 11, tiles::LOSA_MITAD);
            let mut paso = Jugador::new(64, 64, 64);
            paso.escalon = true;
            paso.set_pos(10.5, 10.5, 11.0 + 1.62);
            paso.on_ground = true;
            paso.mover(0.3, 0.0, -0.08, &n);
            let mut bob = Jugador::new(64, 64, 64);
            bob.on_ground = true;
            bob.xd = 0.1;
            bob.terminar_tick(10.5, 10.5);
            println!(
                "FISICA caja={:.1}x{:.1} ojo={:.2} alcance={:.1} pila=99 salto={:.3} sin_flanco={:.3} agua012={:.3} losa={:.3} bob={:.3}",
                j.bb_ancho,
                j.bb_alto,
                j.ojo,
                alcance_construccion(version),
                salto,
                sin_flanco,
                nadar,
                paso.bb.z0,
                bob.bob,
            );
        }
        app
    }

    fn actualizar_hud(&mut self) {
        if self.modo != Modo::Clasico {
            return;
        }
        let sin_version = std::env::var_os("RD_SMOKE_SIN_VERSION").is_some();
        let mut menu_lineas: Vec<(String, f32, f32)> = Vec::new();
        let mut lineas = if self.hud_visible
            && self.mostrar_version
            && !sin_version
            && !self.pausa
            && !self.inventario_abierto
        {
            let mut v = vec![(titulo_hud(self.version).to_string(), 2.0, 2.0)];
            // 0.0.9a anadio el contador de fps y chunk updates; c0.0.3a es anterior.
            if self.contador_visible() {
                v.push((
                    format!("{} fps, {} chunk updates", self.fps, self.chunk_updates),
                    2.0,
                    12.0,
                ));
            }
            v
        } else {
            Vec::new()
        };
        // Extra de instancia: coordenadas junto al HUD, actualizadas por frame.
        if self.hud_visible
            && self.mostrar_version
            && self.extra_coords
            && !self.pausa
            && !self.inventario_abierto
        {
            lineas.push((
                format!(
                    "x {:.1} y {:.1} z {:.1}",
                    self.jugador.x, self.jugador.z, self.jugador.y
                ),
                2.0,
                22.0,
            ));
        }
        // Aviso breve de la red (dano o muerte de otro jugador).
        if let Some((txt, _)) = &self.red_aviso {
            let (wg, _) = self.tamano_gui();
            let ancho = self.ancho_hud(txt);
            lineas.push((txt.clone(), (wg / 2.0 - ancho / 2.0).max(2.0), 36.0));
        }
        // Pantalla de muerte del jar (c/p.java): velo en gradiente, "Game over!"
        // a doble tamano en y=60 (30 con glScalef(2,2,2)), el Score en y=100 y
        // los botones a h/4+72 y h/4+96. 0.24 solo tiene Generate; 0.25 anade
        // Load, apagado sin sesion.
        let mut grande = Vec::new();
        if self.muerto && self.pausa_pagina != 2 && es_supervivencia(self.version) {
            let (wg, hg) = self.tamano_gui();
            grande.push(("Game over!".to_string(), wg / 2.0, 60.0));
            // c/p.java: "Score: &e" + puntos, centrado con la fuente real.
            let score = format!("Score: &e{}", self.puntuacion);
            let ancho = self.ancho_hud(&score);
            lineas.push((score, (wg / 2.0 - ancho / 2.0).max(2.0), 100.0));
            let generar = "Generate new level...".to_string();
            let ancho = self.ancho_hud(&generar);
            lineas.push((generar, wg / 2.0 - ancho / 2.0, hg / 4.0 + 78.0));
            if !es_024(self.version) {
                let cargar = "&7Load level..".to_string();
                let ancho = self.ancho_hud(&cargar);
                lineas.push((cargar, wg / 2.0 - ancho / 2.0, hg / 4.0 + 102.0));
            }
        }
        // 0.0.17a: la lista de jugadores aparece mientras se mantiene Tab.
        if self.tab_lista && es_lista_jugadores(self.version) {
            // Con red, la lista es la partida de verdad: el jugador local y los
            // demas, con el nombre que mando cada uno.
            let mut nombres = vec![nombre_jugador()];
            for otro in &self.otros {
                if !otro.j.nombre.is_empty() && !nombres.contains(&otro.j.nombre) {
                    nombres.push(otro.j.nombre.clone());
                }
            }
            lineas.push((
                format!("Jugadores ({}): {}", nombres.len(), nombres.join(", ")),
                2.0,
                32.0,
            ));
        }
        if self.inventario_abierto && (es_tardia(self.version) || es_020a(self.version)) {
            // e/d.java y b/d.java: la pantalla se llama "Select block" y el
            // titulo va centrado en y=40. No hay ayuda extra en el jar.
            let (wg, _) = self.tamano_gui();
            let ancho = self.ancho_hud("Select block");
            lineas.push(("Select block".to_string(), wg / 2.0 - ancho / 2.0, 40.0));
        }
        // 0.24/0.25: menu de pausa con los botones de gui.png (c/m.java).
        if self.pausa && (es_supervivencia(self.version) || es_opciones_largas(self.version)) {
            let (wg, _) = self.tamano_gui();
            let titulo = match self.pausa_pagina {
                1 => "Options",
                2 => "Generate new level",
                3 => "Controls",
                _ => "Game menu",
            };
            let ancho_titulo = self.ancho_hud(titulo);
            // Menu y Generate van a y=40; Options y Controls a y=20 en su jar.
            let y_titulo = if self.pausa_pagina == 1 || self.pausa_pagina == 3 {
                20.0
            } else {
                40.0
            };
            menu_lineas.push((titulo.to_string(), wg / 2.0 - ancho_titulo / 2.0, y_titulo));
            for (i, texto) in self.etiquetas_pausa().iter().enumerate() {
                let (bx, by) = self.boton_pausa_pos(i);
                let ancho = self.ancho_hud(texto);
                let caja = self.ancho_boton_pausa(i);
                menu_lineas.push((texto.clone(), bx + caja / 2.0 - ancho / 2.0, by + 6.0));
            }
            // Estado de Save/Load: el "Back to game" acaba en y=200, asi que
            // el aviso va pegado debajo; mas abajo cae sobre los corazones.
            if let Some(aviso) = &self.aviso_pausa {
                let ancho = self.ancho_hud(aviso);
                menu_lineas.push((aviso.clone(), wg / 2.0 - ancho / 2.0, 200.0));
            }
        }
        // 0.0.23a: menu de pausa con las opciones que la wiki documenta.
        if self.pausa && !es_supervivencia(self.version) && !es_opciones_largas(self.version) {
            let opciones = [
                "Continuar".to_string(),
                format!(
                    "Mostrar FPS: {}",
                    if self.show_fps { "Si" } else { "No" }
                ),
                format!(
                    "Invertir raton: {}",
                    if self.invertir_y { "Si" } else { "No" }
                ),
                format!(
                    "Distancia: {}",
                    if self.distancia_corta { "Corta" } else { "Larga" }
                ),
                format!(
                    "Sonido: {}",
                    if self.sonido { "Si" } else { "No" }
                ),
            ];
            lineas.push((
                if self.botones_tactiles {
                    "OPCIONES (toca una linea)".to_string()
                } else {
                    "OPCIONES (flechas + Enter)".to_string()
                },
                2.0,
                70.0,
            ));
            for (i, opcion) in opciones.iter().enumerate() {
                let marca = if i == self.pausa_sel { ">" } else { " " };
                lineas.push((format!("{marca} {opcion}"), 2.0, 84.0 + i as f32 * 10.0));
            }
            lineas.push((
                if self.botones_tactiles {
                    "Stick mover, dedo mirar, toca la barra".to_string()
                } else {
                    "WASD mover, raton mirar, 1-9 barra".to_string()
                },
                2.0,
                146.0,
            ));
        }
        // 0.0.16a: consola de chat. El registro se ve al escribir y unos
        // segundos despues de un comando; la linea de entrada va abajo. En
        // red tambien se muestra en las builds sin consola propia (0.24-0.30).
        if (es_chat(self.version) || self.red.is_some())
            && (self.chat_abierto
                || self
                    .chat_hasta
                    .map(|t| t.elapsed().as_secs_f32() < 8.0)
                    .unwrap_or(false))
        {
            // 0.19a-0.21a: 8 px por linea desde g-8-16; 0.22a-0.30: 9 px
            // desde g-8-20. El jar dibuja hasta diez lineas y la entrada en
            // (4, g-12).
            let (paso, base) = if es_022a(self.version)
                || es_024(self.version)
                || es_025(self.version)
                || es_027_familia(self.version)
                || es_tardia(self.version)
                || es_030_s(self.version)
            {
                (9.0, 212.0)
            } else {
                (8.0, 216.0)
            };
            let visibles = 10;
            let inicio = self.chat_log.len().saturating_sub(visibles);
            for (i, l) in self.chat_log[inicio..].iter().rev().enumerate() {
                lineas.push((l.clone(), 2.0, base - i as f32 * paso));
            }
            if self.chat_abierto {
                let cursor = if self.ticks / 6 % 2 == 0 { "_" } else { "" };
                lineas.push((format!("> {}{cursor}", self.chat_texto), 4.0, 228.0));
            }
        }
        // Hud.a: el contador de la casilla va en su esquina inferior derecha y
        // solo se dibuja cuando hay mas de una unidad.
        if es_supervivencia(self.version) && self.hud_visible {
            let (wg, _) = self.tamano_gui();
            // Misma escala que la barra rapida (RD_GUI_ESCALA).
            let k = crate::render::escala_interfaz();
            for i in 0..9usize {
                if self.inv_slots[i] > 0 && self.inv_count[i] > 1 {
                    let n = self.inv_count[i].to_string();
                    let ancho = self.ancho_hud(&n);
                    lineas.push((
                        n,
                        wg / 2.0 + (-90.0 + i as f32 * 20.0 + 19.0) * k - ancho,
                        240.0 - 10.0 * k,
                    ));
                }
            }
        }
        let botones_hud = if self.muerto
            && self.pausa_pagina != 2
            && es_supervivencia(self.version)
        {
            self.botones_muerte_hud()
        } else if self.pausa && (es_supervivencia(self.version) || es_opciones_largas(self.version)) {
            self.botones_pausa_hud()
        } else {
            Vec::new()
        };
        if let Some(r) = &mut self.renderer {
            r.hud_lineas = lineas;
            r.hud_menu_lineas = menu_lineas;
            // 0.25, 0.27 y 0.30-s son los HUD de supervivencia con Score y
            // Arrows; 0.24 solo tenia flechas, sin ese texto en el HUD.
            r.hud_derecha = if (es_025(self.version)
                || es_027_familia(self.version)
                || es_030_s(self.version))
                && self.hud_visible
                && !self.inventario_abierto
            {
                vec![format!("Score: &e{}", self.puntuacion)]
            } else {
                Vec::new()
            };
            // En pausa se calla: su fila superior asomaba por encima del boton
            // Done (y=207 frente a y=208) como texto fantasma gris.
            r.hud_abajo_derecha = if (es_025(self.version) || es_027_o_030_s(self.version))
                && self.hud_visible
                && !self.inventario_abierto
                && !self.pausa
            {
                vec![format!("Arrows: {}", self.flechas)]
            } else {
                Vec::new()
            };
            // skyColor de Level (0x99CCFF) para las Survival Test; las
            // Classic conservan el azul que ya tenian.
            r.cielo = if es_supervivencia(self.version) || es_tardia(self.version) {
                [153.0 / 255.0, 204.0 / 255.0, 1.0]
            } else {
                [0.5, 0.8, 1.0]
            };
            r.hud_botones = botones_hud;
            r.hud_grande = grande;
            r.hud_velo_muerte = self.muerto && es_supervivencia(self.version);
            // 0.26 quito el gradiente de las pantallas: su velo va de un color.
            r.hud_velo_plano = es_026(self.version);
            // 0.27-0.30 tambien usan gui.png para los botones y la barra
            // rapida del jar (0.28 ya no tiene el HUD de texto de 0.0.23a).
            r.hud_jar = es_supervivencia(self.version) || es_opciones_largas(self.version);
            // 0.19a-0.23a ya pintan la barra con gui.png (raiz del jar): mismo
            // sprite 182x22 y mismo marco 24x22 que 0.24/0.25.
            r.hud_barra_jar = es_019a(self.version) || r.hud_jar;
            r.hud_salud_previa = self.salud_previa;
            r.hud_invulnerable = self.invulnerable;
            r.hud_tick = self.ticks;
            r.hud_corazones = if es_supervivencia(self.version)
                && self.hud_visible
                && !self.inventario_abierto
            {
                self.salud
            } else {
                -1
            };
            r.hud_aire = if es_supervivencia(self.version)
                && self.hud_visible
                && !self.inventario_abierto
                && self.aire < 300
            {
                self.aire
            } else {
                -1
            };
        }
    }

    fn chat(&mut self, texto: String) {
        self.chat_log.push(texto);
        if self.chat_log.len() > 40 {
            self.chat_log.remove(0);
        }
        self.chat_hasta = Some(Instant::now());
    }

    /// Comandos de 0.0.16a-0.0.18a adaptados a un solo jugador. Los de
    /// servidor (/broadcast, /kick) se quedan como mensajes del registro; los
    /// de mundo (/setspawn, /spawn, /teleport) si cambian la partida.
    fn ejecutar_comando(&mut self, linea: &str) {
        let linea = linea.trim();
        if linea.is_empty() {
            return;
        }
        // En partida en red, una linea sin `/` es un mensaje de chat para el
        // resto de jugadores; los comandos (`/help`, ...) siguen siendo locales.
        if !linea.starts_with('/') && self.red.is_some() {
            self.enviar_chat_red(linea);
            return;
        }
        let (cmd, resto) = match linea.split_once(char::is_whitespace) {
            Some((c, r)) => (c, r.trim()),
            None => (linea, ""),
        };
        let cmd = cmd.trim_start_matches('/').to_ascii_lowercase();
        match cmd.as_str() {
            // /help entra con 0.0.18a; en 0.0.16a/0.0.17a el original no lo
            // tenia. /clear no existia: era una extension del port.
            "help" if es_018a(self.version) => {
                self.chat("Comandos: /help, /broadcast <texto>, /kick".to_string());
                if es_017a(self.version) {
                    self.chat("/setspawn, /spawn".to_string());
                }
                self.chat("/teleport <x> <y> <z>  (o /tp)".to_string());
                if es_020a(self.version) {
                    self.chat("/solid  (bedrock irrompible)".to_string());
                }
            }
            "broadcast" => {
                if resto.is_empty() {
                    self.chat("Uso: /broadcast <texto>".to_string());
                } else {
                    self.chat(format!("[Servidor] {resto}"));
                }
            }
            "kick" => self.chat(
                "En solitario no hay otros jugadores a los que expulsar.".to_string(),
            ),
            "setspawn" if es_017a(self.version) => {
                self.spawn = (self.jugador.x, self.jugador.y, self.jugador.z);
                self.chat(format!(
                    "Aparicion fijada en {:.1}, {:.1}, {:.1}.",
                    self.spawn.0, self.spawn.1, self.spawn.2
                ));
            }
            "spawn" if es_017a(self.version) => {
                let (x, y, z) = self.spawn;
                self.jugador.set_pos(x, y, z);
                self.jugador.xo = x;
                self.jugador.yo = y;
                self.jugador.zo = z;
                self.jugador.xd = 0.0;
                self.jugador.yd = 0.0;
                self.jugador.zd = 0.0;
                self.chat("De vuelta al punto de aparicion.".to_string());
            }
            "teleport" | "tp" if es_018a(self.version) => {
                let n: Vec<f32> = resto
                    .split_whitespace()
                    .filter_map(|t| t.parse().ok())
                    .collect();
                if n.len() != 3 {
                    self.chat("Uso: /teleport <x> <y> <z>".to_string());
                } else {
                    let x = n[0].clamp(0.0, self.nivel.ancho as f32 - 0.1);
                    let y = n[1].clamp(0.0, self.nivel.alto as f32 - 0.1);
                    let z = n[2].clamp(0.0, self.nivel.fondo as f32 + 20.0);
                    self.jugador.set_pos(x, y, z);
                    self.jugador.xo = x;
                    self.jugador.yo = y;
                    self.jugador.zo = z;
                    self.jugador.xd = 0.0;
                    self.jugador.yd = 0.0;
                    self.jugador.zd = 0.0;
                    self.chat(format!("Teleportado a {x:.1}, {y:.1}, {z:.1}."));
                }
            }
            "solid" if es_020a(self.version) => {
                self.solid = !self.solid;
                if self.solid {
                    self.pintura = tiles::BEDROCK;
                    self.chat("Modo solido activado: bedrock seleccionado.".to_string());
                } else {
                    self.chat("Modo solido desactivado.".to_string());
                }
            }
            _ => self.chat(format!("Comando desconocido: /{cmd}.")),
        }
    }

    /// Manda un mensaje de chat por la red. El cliente espera el eco del
    /// anfitrion para pintarlo; el anfitrion lo pinta el mismo al instante.
    fn enviar_chat_red(&mut self, texto: &str) {
        let limpio = red::limpiar_chat(texto);
        if limpio.is_empty() {
            return;
        }
        let es_host = match &self.red {
            Some(r) => {
                r.chat(&limpio);
                r.rol == red::Rol::Anfitrion
            }
            None => return,
        };
        if es_host {
            self.chat(format!("{} {}", nombre_jugador(), limpio));
        }
    }

    /// Abre o entra a una partida segun `RD_RED`:
    /// - `RD_RED=host` abre este mundo (el que ya se ha generado);
    /// - `RD_RED=join` entra; con `RD_RED_IP=192.168.1.40` va a esa IP y sin
    ///   ella busca al anfitrion en la red local.
    /// El nombre es el de siempre (`RD_NOMBRE`, el de la cuenta del launcher).
    /// Trata una tecla ya interpretada. La llama el teclado real y el arnes
    /// (RD_TECLA), asi que la tecla entra por el mismo sitio en los dos casos.
    fn tecla(&mut self, event_loop: &ActiveEventLoop, logical_key: Key, state: ElementState, repeat: bool) {
        let Some(window) = self.window.clone() else { return };
                    // Las teclas autorepetidas no deben disparar acciones: mantener G
                    // generaba un zombi por cada repeticion en vez de uno por pulsacion.
                    // Solo G puede repetir, y unicamente si la instancia lo pide.
                    // Windows repite una tecla mantenida con state=Pressed y
                    // repeat=true. Esas repeticiones no pueden caer en la rama de
                    // soltar: borraban "w" del conjunto medio segundo despues de
                    // empezar a andar y el jugador se paraba solo.
                    if state == ElementState::Released {
                        match &logical_key {
                            Key::Character(c) => {
                                self.keys.remove(c.to_ascii_lowercase().as_str());
                            }
                            Key::Named(NamedKey::Space) => {
                                self.keys.remove(" ");
                            }
                            Key::Named(NamedKey::Super) | Key::Named(NamedKey::Meta) => {
                                if super_salta(self.version) {
                                    self.keys.remove(" ");
                                }
                            }
                            Key::Named(NamedKey::ArrowUp) => { self.keys.remove("arrowup"); }
                            Key::Named(NamedKey::ArrowDown) => { self.keys.remove("arrowdown"); }
                            Key::Named(NamedKey::ArrowLeft) => { self.keys.remove("arrowleft"); }
                            Key::Named(NamedKey::ArrowRight) => { self.keys.remove("arrowright"); }
                            _ => {}
                        }
                        if matches!(&logical_key, Key::Named(NamedKey::Tab)) {
                            self.tab_lista = false;
                        }
                        return;
                    }
                    // 0.0.16a: con la consola abierta, el teclado escribe en ella.
                    if state == ElementState::Pressed && !repeat && self.chat_abierto {
                        match &logical_key {
                            Key::Named(NamedKey::Escape) => self.chat_abierto = false,
                            Key::Named(NamedKey::Enter) => {
                                let linea = std::mem::take(&mut self.chat_texto);
                                self.chat_abierto = false;
                                self.ejecutar_comando(&linea);
                            }
                            Key::Named(NamedKey::Backspace) => {
                                self.chat_texto.pop();
                            }
                            Key::Named(NamedKey::Space) => {
                                if self.chat_texto.chars().count() < 100 {
                                    self.chat_texto.push(' ');
                                }
                            }
                            Key::Character(c) => {
                                if self.chat_texto.chars().count() < 100 {
                                    self.chat_texto.push_str(c);
                                }
                            }
                            _ => {}
                        }
                        return;
                    }
                    // 0.0.23a: Escape abre el menu de opciones. 0.27-0.30 usan
                    // el mismo Game menu de su jar, no el cierre directo del juego.
                    if (es_023a(self.version) || es_opciones_largas(self.version))
                        && !self.inventario_abierto
                        && state == ElementState::Pressed
                        && !repeat
                        && matches!(&logical_key, Key::Named(NamedKey::Escape))
                    {
                        // c/r.java: la pantalla de muerte ya es un menu. Si se
                        // abre el Game menu encima, el titulo y los botones se
                        // pisan con "Game over!" y el Score. Escape se ignora;
                        // el menu de tamanos (Generate new level) si se cancela.
                        if self.muerto && !self.pausa {
                            return;
                        }
                        if self.pausa {
                            // En la pantalla de opciones, Escape vuelve al menu de
                            // pausa; solo desde el menu se sale al juego.
                            if self.pausa_pagina == 1 || self.pausa_pagina == 3 {
                                self.pausa_pagina = 0;
                                self.pausa_sel = 0;
                            } else {
                                self.cerrar_pausa();
                            }
                        } else {
                            self.abrir_pausa();
                        }
                        return;
                    }
                    if self.pausa {
                        if state == ElementState::Pressed && !repeat {
                            match &logical_key {
                                Key::Named(NamedKey::ArrowUp) => self.mover_pausa_sel(-1),
                                Key::Named(NamedKey::ArrowDown) => self.mover_pausa_sel(1),
                                Key::Named(NamedKey::Enter) => self.accion_pausa(),
                                Key::Named(NamedKey::ArrowLeft) => self.mover_pausa_col(-1),
                                Key::Named(NamedKey::ArrowRight) => self.mover_pausa_col(1),
                                _ => {}
                            }
                        }
                        return;
                    }
                    // Muerte en Survival Test: la pantalla de muerte (c/r.java)
                    // no procesa el teclado del jugador (l.java: o != null y
                    // !o.e). Bloquea 1-9, la paleta, las setas, Tab, inventario...
                    if self.input_muerto() {
                        return;
                    }
                    // 0.0.20a: el inventario se navega con las flechas y Enter; B o
                    // Escape lo cierran. Desde 0.0.21a se puede andar y cambiar de
                    // casilla mientras esta abierto.
                    if self.inventario_abierto {
                        if state == ElementState::Pressed && !repeat {
                            let total = self.inventario_ids.len().max(1);
                            // 0.0.20a-0.0.23a: 8 columnas; 0.28-0.30: 9. Las
                            // dos familias usan cinco filas.
                            let cols = if es_tardia(self.version) { 9 } else { 8 };
                            let filas = ((total + cols - 1) / cols).max(1);
                            let col = self.inventario_sel % cols;
                            let row = self.inventario_sel / cols;
                            match &logical_key {
                                Key::Named(NamedKey::Escape) => self.cerrar_inventario(),
                                Key::Character(c) if c.eq_ignore_ascii_case("b") => {
                                    self.cerrar_inventario()
                                }
                                Key::Named(NamedKey::ArrowLeft) => {
                                    self.inventario_sel = row * cols + (col + cols - 1) % cols;
                                }
                                Key::Named(NamedKey::ArrowRight) => {
                                    self.inventario_sel = row * cols + (col + 1) % cols;
                                }
                                Key::Named(NamedKey::ArrowUp) => {
                                    self.inventario_sel = ((row + filas - 1) % filas) * cols + col;
                                }
                                Key::Named(NamedKey::ArrowDown) => {
                                    self.inventario_sel = ((row + 1) % filas) * cols + col;
                                }
                                Key::Named(NamedKey::Enter) => self.elegir_del_inventario(),
                                // 0.28-0.30: el bucle de l.java cambia `selected`
                                // aunque la pantalla Select block este abierta.
                                Key::Character(c) if es_tardia(self.version) => {
                                    if let Ok(n) = c.parse::<usize>() {
                                        self.elegir_casilla(n);
                                    }
                                }
                                Key::Character(c) if es_021a(self.version) => {
                                    if let Ok(n) = c.parse::<usize>() {
                                        self.elegir_casilla(n);
                                    } else if matches!(
                                        c.to_ascii_lowercase().as_str(),
                                        "w" | "a" | "s" | "d"
                                    ) {
                                        // 0.0.21a deja andar con el inventario abierto.
                                        self.keys.insert(c.to_ascii_lowercase());
                                    }
                                }
                                _ => {}
                            }
                            self.inventario_sel = self.inventario_sel.min(total - 1);
                        }
                        return;
                    }
                    // 0.0.20a: B abre el inventario de bloques.
                    if state == ElementState::Pressed
                        && !repeat
                        && (es_020a(self.version) || es_tardia(self.version))
                        && matches!(&logical_key, Key::Character(c) if c.eq_ignore_ascii_case("b"))
                    {
                        self.abrir_inventario();
                        return;
                    }
                    // 0.0.16a: T abre la consola de chat. En red tambien en las
                    // builds sin consola propia para poder escribir al resto.
                    if state == ElementState::Pressed
                        && !repeat
                        && (es_chat(self.version) || self.red.is_some())
                        && matches!(&logical_key, Key::Character(c) if c.eq_ignore_ascii_case("t"))
                    {
                        self.chat_abierto = true;
                        self.chat_texto.clear();
                        let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                        window.set_cursor_visible(true);
                        self.grabbed = false;
                        return;
                    }
                    // 0.27: F5 alterna la lluvia, como la tecla 63 del jar
                    // (LevelRenderer.H). Solo con el juego activo, no en menus.
                    if state == ElementState::Pressed
                        && !repeat
                        && hay_lluvia(self.version)
                        && matches!(&logical_key, Key::Named(NamedKey::F5))
                    {
                        self.lluvia = !self.lluvia;
                        return;
                    }
                    // 0.24/0.25: Tab dispara una flecha (20 al empezar).
                    if state == ElementState::Pressed
                        && !repeat
                        && es_supervivencia(self.version)
                        && matches!(&logical_key, Key::Named(NamedKey::Tab))
                    {
                        self.disparar_jugador();
                        return;
                    }
                    // 0.0.17a: Tab muestra la lista de jugadores mientras se pulsa.
                    if state == ElementState::Pressed
                        && !repeat
                        && es_lista_jugadores(self.version)
                        && matches!(&logical_key, Key::Named(NamedKey::Tab))
                    {
                        self.tab_lista = true;
                        return;
                    }
                    let g_repite = self.g_repeat
                        && matches!(&logical_key, Key::Character(c) if c.eq_ignore_ascii_case("g"));
                    if state == ElementState::Pressed && (!repeat || g_repite) {
                        match &logical_key {
                            Key::Named(NamedKey::Escape) => {
                                if self.escape_libera {
                                    // 0.0.10a: Escape suelta el raton en vez de cerrar.
                                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                                    window.set_cursor_visible(true);
                                    self.grabbed = false;
                                } else {
                                    if let Err(e) = self.guardar_partida() {
                                        eprintln!("RubyDung RS: no se pudo guardar level.dat al salir: {e}");
                                    }
                                    event_loop.exit();
                                }
                            }
                            Key::Named(NamedKey::F3) => {
                                self.alternar_fps();
                            }
                            Key::Named(NamedKey::F2) => {
                                if self.extra_shots {
                                    self.pedir_captura = true;
                                }
                            }
                            Key::Named(NamedKey::F11) => {
                                if self.extra_fullscreen {
                                    self.fullscreen = !self.fullscreen;
                                    window.set_fullscreen(if self.fullscreen {
                                        Some(winit::window::Fullscreen::Borderless(None))
                                    } else {
                                        None
                                    });
                                }
                            }
                            // RubyDung: 1 -> piedra, 2 -> tierra, 3 -> ladrillo,
                            // 4 -> madera, 6 -> arbusto. El Java usa los keycodes
                            // 2/3/4/5/7, que en LWJGL son esas teclas fisicas.
                            Key::Named(NamedKey::Enter) => {
                                // Desde 0.14a Enter fija el spawn y reaparece ahi;
                                // antes (0.11a-0.13a) guardaba el nivel.
                                if enter_fija_spawn(self.version) {
                                    self.spawn = (self.jugador.x, self.jugador.y, self.jugador.z);
                                    self.reinicio_presionado = true;
                                } else {
                                    let _ = self.guardar_partida();
                                }
                            }
                            Key::Character(c) => {
                                // 0.0.13a y 0.0.14a: R reaparece. En 0.0.13a el
                                // punto es al azar; desde 0.0.14a es el fijo del
                                // mundo (ver el tick).
                                if c.eq_ignore_ascii_case("r") {
                                    if std::env::var_os("RD_SMOKE").is_some() {
                                        println!(
                                            "TECLA R efecto={} version={}",
                                            tiene_r_reinicio(self.version),
                                            self.version
                                        );
                                    }
                                    if tiene_r_reinicio(self.version) {
                                        self.reinicio_presionado = true;
                                    }
                                }
                                // 0.0.12a: F cicla las cuatro distancias de dibujado
                                // y N genera un nivel nuevo.
                                if tiene_f_distancia(self.version) && c.eq_ignore_ascii_case("f") {
                                    self.vista = (self.vista + 1) & 3;
                                    self.distancia_corta = self.vista >= 2;
                                    self.chat(format!(
                                        "Distancia: {}",
                                        nombre_distancia_012a(self.vista)
                                    ));
                                    return;
                                }
                                if es_012a(self.version) && c.eq_ignore_ascii_case("n") {
                                    self.generar_nivel_nuevo(1);
                                    return;
                                }
                                // Survival Test: H come una seta marron y cura 3.
                                if c.eq_ignore_ascii_case("h") && es_supervivencia(self.version) {
                                    if self.setas_marrons > 0 && self.salud < 20 {
                                        self.setas_marrons -= 1;
                                        self.salud = (self.salud + 3).min(20);
                                    } else if self.setas_marrons == 0 {
                                        self.chat("No tienes setas. Los cerdos sueltan 0-2.".to_string());
                                    }
                                    return;
                                }
                                // 0.0.22a: M silencia el sonido (no hay musica en el
                                // port, pero el ajuste se conserva).
                                if c.eq_ignore_ascii_case("m") && tiene_mute_m(self.version) {
                                    self.sonido = !self.sonido;
                                    self.audio.activar(self.sonido);
                                    self.chat(format!(
                                        "Sonido {}.",
                                        if self.sonido { "activado" } else { "desactivado" }
                                    ));
                                    return;
                                }
                                // 0.0.19a, 0.24/0.25 y 0.28-0.30: las teclas 1-9
                                // eligen casilla (l.java: inventory.selected = i4,
                                // tambien con una pantalla abierta).
                                if es_019a(self.version)
                                    || es_supervivencia(self.version)
                                    || es_tardia(self.version)
                                {
                                    if let Ok(n) = c.parse::<usize>() {
                                        if (1..=9).contains(&n) {
                                            self.elegir_casilla(n);
                                            return;
                                        }
                                    }
                                }
                                if let Some(id) = bloque_para_tecla(self.version, c.as_str()) {
                                    self.pintura = id;
                                } else if c.eq_ignore_ascii_case("y")
                                    && (self.eje_y
                                        || (self.modo == Modo::Clasico
                                            && tiene_eje_y(self.version)))
                                {
                                    // mc-161616: Y invierte el eje del raton. Sigue
                                    // en todas las Classic con jar.
                                    self.invertir_y = !self.invertir_y;
                                } else if c.eq_ignore_ascii_case("g")
                                    && !es_supervivencia(self.version)
                                    && (self.modo == Modo::Legacy
                                        || tiene_g_zombi(self.version))
                                    && !self.chat_abierto
                                    && self.zombis.len() < 256
                                {
                                    // RubyDung: G suelta un zombi en la posicion del jugador
                                    // (sin resetPos, a diferencia de los 10 iniciales).
                                    // La wiki data la tecla en rd-20090515 y sigue en
                                    // rd-160052, que va despues segun la fecha.
                                    let mut z = Zombie::new(&self.nivel, self.jugador.x, self.jugador.y, self.jugador.z);
                                    // El constructor del Java legacy llama a setPos, que
                                    // recoloca tambien la caja (bb). El constructor
                                    // compartido solo cambia x/y/z, asi que sin esto el
                                    // zombi de G conservaba la caja del resetPos aleatorio
                                    // y saltaba a otro punto en el primer tick.
                                    z.e.set_pos(self.jugador.x, self.jugador.y, self.jugador.z);
                                    z.cabeza_fija = true;
                                    self.zombis.push(z);
                                } else {
                                    // En minusculas: con Mayusculas pulsadas el
                                    // movimiento tambien tiene que seguir.
                                    self.keys.insert(c.to_ascii_lowercase());
                                }
                            }
                            // La tecla Windows/Meta solo salta en las rd
                            // (keycode 219); en el resto no hace nada.
                            Key::Named(NamedKey::Space) => {
                                self.keys.insert(" ".to_string());
                                self.salto_presionado = true;
                            }
                            Key::Named(NamedKey::Super) | Key::Named(NamedKey::Meta) => {
                                if super_salta(self.version) {
                                    self.keys.insert(" ".to_string());
                                    self.salto_presionado = true;
                                }
                            }
                            Key::Named(NamedKey::ArrowUp) => {
                                self.keys.insert("arrowup".to_string());
                            }
                            Key::Named(NamedKey::ArrowDown) => {
                                self.keys.insert("arrowdown".to_string());
                            }
                            Key::Named(NamedKey::ArrowLeft) => {
                                self.keys.insert("arrowleft".to_string());
                            }
                            Key::Named(NamedKey::ArrowRight) => {
                                self.keys.insert("arrowright".to_string());
                            }
                            _ => {}
                        }
                    }
    }

    /// Busca un sitio seco y libre junto al anfitrion para que aparezca el
    /// cliente que entra. Devuelve (x, y, altura de ojos, yaw) mirando hacia el
    /// anfitrion, para que los dos se vean al entrar.
    fn sitio_junto(
        nivel: &Nivel,
        px: f32,
        py: f32,
        pz: f32,
        yaw_host: f32,
    ) -> (f32, f32, f32, f32) {
        let pies = (pz - 1.62).floor() as i32;
        let bx = px.floor() as i32;
        let by = py.floor() as i32;
        let (sy_rot, cy_rot) = yaw_host.to_radians().sin_cos();
        let mut cands: Vec<(i32, i32, i32, i32, i32)> = Vec::new();
        for dx in -4..=4 {
            for dy in -4..=4 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let cx = bx + dx;
                let cy = by + dy;
                if cx < 1
                    || cy < 1
                    || cx >= nivel.ancho as i32 - 1
                    || cy >= nivel.alto as i32 - 1
                {
                    continue;
                }
                let mut h = nivel.fondo as i32 - 1;
                while h > 0 && nivel.get(cx, cy, h) == tiles::AIRE {
                    h -= 1;
                }
                let suelo = h + 1;
                if suelo < 1 || suelo + 2 >= nivel.fondo as i32 {
                    continue;
                }
                if (suelo - pies).abs() > 1 {
                    continue;
                }
                let bajo = nivel.get(cx, cy, suelo - 1);
                if bajo == tiles::AIRE || tiles::es_liquido(bajo) {
                    continue;
                }
                if nivel.get(cx, cy, suelo) != tiles::AIRE
                    || nivel.get(cx, cy, suelo + 1) != tiles::AIRE
                {
                    continue;
                }
                // Preferir un sitio delante del anfitrion para que lo vea al entrar.
                let delante = if sy_rot * dx as f32 - cy_rot * dy as f32 > 0.3 {
                    0
                } else {
                    1
                };
                cands.push((delante, dx * dx + dy * dy, cx, cy, suelo));
            }
        }
        cands.sort_by_key(|c| (c.0, c.1));
        for (_, _, cx, cy, suelo) in cands {
            let sx = cx as f32 + 0.5;
            let sy = cy as f32 + 0.5;
            let dxh = px - sx;
            let dyh = py - sy;
            if dxh.abs() + dyh.abs() < 0.2 {
                continue;
            }
            let yaw = dxh.atan2(-dyh).to_degrees();
            return (sx, sy, suelo as f32 + 1.62, yaw);
        }
        // Sin sitio cerca (cueva muy justa): aparece encima del anfitrion.
        (px, py, pz, yaw_host)
    }

    /// Indice relativo en la tira para un jugador remoto; reutiliza huecos
    /// libres para no crecer sin tope cuando entran y salen jugadores.
    fn slot_remoto_para(&mut self, id: u32) -> usize {
        if let Some(&rel) = self.piel_slots.get(&id) {
            return rel;
        }
        let usados: HashSet<usize> = self.piel_slots.values().copied().collect();
        let mut rel = 0usize;
        while usados.contains(&rel) {
            rel += 1;
        }
        self.piel_slots.insert(id, rel);
        rel
    }

    /// Trozo absoluto de la tira donde se pinta un jugador remoto.
    fn slot_absoluto(&self, rel: usize) -> usize {
        nombres_piel(self.version).len() + rel
    }

    /// Arma la tira completa: jugador local en el trozo 0, los mobs de la
    /// version detras y, al final, un trozo por jugador remoto. Cada jugador
    /// usa su piel custom si la tiene; si no, el Steve de Rustium.
    fn tira_de_piel(
        base: &PielBase,
        propia: Option<&Piel>,
        _id_local: u32,
        slots: &HashMap<u32, usize>,
        remotas: &HashMap<u32, Piel>,
    ) -> (u32, Vec<u8>) {
        let mut pieles: Vec<Option<Piel>> = base.fijas.iter().cloned().map(Some).collect();
        let steve = super::pieles::piel_steve_respaldo();
        let slot0 = propia.cloned().unwrap_or_else(|| steve.clone());
        if let Some(slot) = pieles.first_mut() {
            *slot = Some(slot0);
        } else {
            pieles.push(Some(slot0));
        }
        if let Some(max_rel) = slots.values().copied().max() {
            let por_rel: HashMap<usize, u32> =
                slots.iter().map(|(&id, &rel)| (rel, id)).collect();
            for rel in 0..=max_rel {
                let piel = match por_rel.get(&rel) {
                    Some(id) => remotas
                        .get(id)
                        .cloned()
                        .unwrap_or_else(|| steve.clone()),
                    None => steve.clone(),
                };
                pieles.push(Some(piel));
            }
        }
        let (ancho, mut tira) = super::pieles::construir_tira_de_pieles(&pieles);
        if let Some((alt, i_cre, i_ara)) = &base.mobs_alt {
            pegar_piel_humanoide(&mut tira, ancho, 1, alt);
            pegar_piel_humanoide(&mut tira, ancho, 2, alt);
            if let Some(i) = i_cre {
                pegar_cara(&mut tira, ancho, *i as u32, 8, 8, alt);
            }
            if let Some(i) = i_ara {
                pegar_cara(&mut tira, ancho, *i as u32, 40, 12, alt);
            }
        }
        (ancho, tira)
    }

    /// Id del jugador local en la sesion de red (0 si se juega en solitario).
    fn id_local_red(&self) -> u32 {
        self.red.as_ref().map(|r| r.id).unwrap_or(0)
    }

    /// Vuelve a subir la tira de pieles a la GPU tras un cambio de piel.
    fn refrescar_tira_piel(&mut self) {
        let id_local = self.id_local_red();
        let Some(base) = &self.piel_base else { return };
        if self.renderer.is_none() {
            return;
        }
        let (ancho, tira) = Self::tira_de_piel(
            base,
            self.piel_propia.as_ref(),
            id_local,
            &self.piel_slots,
            &self.pieles_remotas,
        );
        if let Some(r) = &mut self.renderer {
            r.pon_piel(ancho, 64, &tira);
            crate::entity::fijar_ancho_piel(ancho);
        }
    }

    /// Manda la piel propia si cambio o si aun no se ha mandado a esta sesion.
    fn red_piel(&mut self) {
        let Some(r) = &self.red else { return };
        let bytes = self
            .piel_propia
            .as_ref()
            .map(super::pieles::piel_a_red)
            .unwrap_or_default();
        if self.piel_enviada.as_deref() == Some(bytes.as_slice()) {
            return;
        }
        r.piel(r.id, &bytes);
        self.piel_enviada = Some(bytes);
    }

    /// Cambia la piel del jugador local en caliente: actualiza su trozo de la
    /// tira y, si hay red, manda la nueva piel a los demas (None = volver a
    /// la skin por defecto).
    pub fn cambiar_piel_propia(&mut self, piel: Option<Piel>) {
        self.piel_propia = piel;
        self.piel_enviada = None;
        self.refrescar_tira_piel();
        self.red_piel();
    }

    /// Devuelve `Err` si habia que entrar o abrir la red y fallo: quien llama
    /// cierra el juego con el mensaje, en vez de dejar una partida local que
    /// parece conectada pero no lo esta.
    fn arrancar_red(&mut self) -> Result<(), String> {
        if self.red_probado {
            return Ok(());
        }
        self.red_probado = true;
        let Ok(modo) = std::env::var("RD_RED") else {
            return Ok(());
        };
        let modo = modo.trim().to_ascii_lowercase();
        let nombre = nombre_jugador();
        let es_join = matches!(modo.as_str(), "join" | "cliente");
        let sesion = match modo.as_str() {
            "host" | "anfitrion" => red::Sesion::anfitrion(
                &nombre,
                self.nivel.blocks.clone(),
                self.nivel.ancho,
                self.nivel.alto,
                self.nivel.fondo,
                (
                    self.jugador.x,
                    self.jugador.y,
                    self.jugador.z,
                    self.jugador.y_rot,
                ),
            ),
            "join" | "cliente" => red::Sesion::unir(&nombre, red::direccion_manual()),
            _ => return Err(format!("RD_RED={modo} no vale (usa host o join).")),
        };
        match sesion {
            Ok(s) => {
                eprintln!("red: {} como {nombre}", if s.rol == red::Rol::Anfitrion { "anfitrion" } else { "cliente" });
                self.piel_sesion = None;
                self.piel_enviada = None;
                self.red = Some(s);
                self.red_piel();
                Ok(())
            }
            Err(e) => {
                if es_join {
                    let destino = std::env::var("RD_RED_IP")
                        .ok()
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| "la red local".to_string());
                    Err(format!(
                        "No se pudo conectar al servidor ({destino}).\n  Detalle: {e}\n  Comprueba la IP y el puerto, y que el anfitrion tenga la partida abierta."
                    ))
                } else {
                    Err(format!(
                        "No se pudo abrir el servidor en este PC.\n  Detalle: {e}\n  Si ya hay un anfitrion abierto, cierra primero este."
                    ))
                }
            }
        }
    }

    /// Aplica lo que llega de la red y manda la posicion propia. Se llama una
    /// vez por fotograma, antes de los ticks.
    fn red_paso(&mut self, dt: f32) {
        if let Some((_, t)) = &mut self.red_aviso {
            *t -= dt;
            if *t <= 0.0 {
                self.red_aviso = None;
            }
        }
        if let Some(r) = &self.red {
            let clave = (r.rol, r.id, r.puerto_local());
            if self.piel_sesion != Some(clave) {
                self.piel_sesion = Some(clave);
                self.piel_enviada = None;
            }
        }
        let eventos = match &self.red {
            Some(r) => r.eventos(),
            None => return,
        };
        for e in eventos {
            match e {
                red::Evento::Entra(j) => {
                    if self.otros.iter().any(|o| o.j.id == j.id) {
                        continue;
                    }
                    if std::env::var_os("RD_RED_DEBUG").is_some() {
                        eprintln!("red: entra evento {} id={} en ({:.1}, {:.1}, {:.1})", j.nombre, j.id, j.x, j.y, j.z);
                    }
                    let rel = self.slot_remoto_para(j.id);
                    let trozo = self.slot_absoluto(rel);
                    let mut z = crate::entity::Zombie::new_tipo(
                        &self.nivel,
                        j.x,
                        j.y,
                        j.z - 1.62,
                        TipoMob::Jugador,
                    );
                    z.cabeza_fija = !es_supervivencia(self.version);
                    // Cada remoto tiene su trozo: el 0 es la piel del jugador
                    // local y no debe verse en los demas.
                    z.piel = (trozo * 64) as f32;
                    let p0 = PoseRed::default();
                    aplicar_pose_red(&mut z, p0);
                    z.e.xo = p0.x;
                    z.e.yo = p0.y;
                    z.e.zo = p0.z;
                    z.yaw_o = p0.yaw;
                    z.yaw_cuerpo = p0.yaw;
                    z.yaw_cuerpo_o = p0.yaw;
                    z.x_rot_o = p0.pitch;
                    z.run = 0.0;
                    z.run_o = 0.0;
                    z.anim_step = 0.0;
                    z.anim_step_o = 0.0;
                    self.otros.push(OtroJugador {
                        j,
                        z,
                        objetivo: p0,
                        cola: VecDeque::new(),
                        visto: false,
                        dolor_t: 0.0,
                        muerte_t: 0.0,
                    });
                    // Su trozo ya existe en la tira (con su piel si llego
                    // antes que el ENTRA, o la de por defecto si no).
                    self.refrescar_tira_piel();
                }
                red::Evento::Mueve(j) => {
                    if let Some(o) = self.otros.iter_mut().find(|o| o.j.id == j.id) {
                        let pose = pose_de_red(&j);
                        // La linea M no lleva nombre: se conserva el de ENTRA.
                        let nombre = o.j.nombre.clone();
                        o.j = j;
                        o.j.nombre = nombre;
                        if !o.visto {
                            // Primer paquete: se coloca sin arrastrar desde el origen.
                            if std::env::var_os("RD_RED_DEBUG").is_some() {
                                eprintln!("red: primer M id={} en ({:.1}, {:.1}, {:.1}) yaw={:.1} pitch={:.1}", o.j.id, o.j.x, o.j.y, o.j.z, o.j.yaw, o.j.pitch);
                            }
                            colocar_otro(o, pose);
                            continue;
                        }
                        // NetworkPlayer.queue: punto medio (posicion y giro por el
                        // arco corto) y final, dos poses para los dos ticks que
                        // dura el intervalo de 0,1 s entre paquetes.
                        let dyaw = normaliza_180(pose.yaw - o.objetivo.yaw);
                        let dpitch = normaliza_180(pose.pitch - o.objetivo.pitch);
                        let mid = PoseRed {
                            x: (o.objetivo.x + pose.x) * 0.5,
                            y: (o.objetivo.y + pose.y) * 0.5,
                            z: (o.objetivo.z + pose.z) * 0.5,
                            yaw: normaliza_180(o.objetivo.yaw + dyaw * 0.5),
                            pitch: o.objetivo.pitch + dpitch * 0.5,
                        };
                        o.cola.push_back(mid);
                        o.cola.push_back(pose);
                        o.objetivo = pose;
                    }
                }
                red::Evento::Bloque((x, y, z), id) => {
                    if std::env::var_os("RD_RED_DEBUG").is_some() {
                        eprintln!("red: recibo bloque {x} {y} {z} = {id}");
                    }
                    self.nivel.set(x, y, z, id);
                }
                red::Evento::Salud { id, salud } => {
                    if std::env::var_os("RD_RED_DEBUG").is_some() {
                        eprintln!("red: recibo salud de {id} = {salud}");
                    }
                    let nueva = salud.clamp(0, 20);
                    let mut aviso = None;
                    if let Some(o) = self.otros.iter_mut().find(|o| o.j.id == id) {
                        let antes = o.z.salud;
                        if nueva < antes {
                            o.dolor_t = 0.5;
                            o.z.hurt_time = 10;
                            o.z.invulnerable = o.z.invulnerable_max;
                            if nueva <= 0 {
                                o.muerte_t = 0.0;
                                o.z.death_time = 0;
                                if antes > 0 {
                                    aviso = Some((format!("{} ha muerto", o.j.nombre), 5.0));
                                }
                            } else {
                                aviso = Some((
                                    format!("{} tiene {}/20 de vida", o.j.nombre, nueva),
                                    3.0,
                                ));
                            }
                        } else if nueva > antes && antes <= 0 {
                            // Reaparicion o curacion tras estar muerto.
                            o.muerte_t = 0.0;
                            o.z.death_time = 0;
                        }
                        o.z.salud = nueva;
                    }
                    if let Some((txt, seg)) = aviso {
                        if std::env::var_os("RD_RED_DEBUG").is_some() {
                            eprintln!("red: aviso {txt}");
                        }
                        self.red_aviso = Some((txt, seg));
                    }
                }
                red::Evento::Sale(id) => {
                    if id == 0 {
                        // El anfitrion cerro: se limpia la lista sin error.
                        self.otros.clear();
                        self.pieles_remotas.clear();
                        self.piel_slots.clear();
                    } else {
                        self.otros.retain(|o| o.j.id != id);
                        self.pieles_remotas.remove(&id);
                        self.piel_slots.remove(&id);
                    }
                    self.refrescar_tira_piel();
                }
                red::Evento::Piel { id, rgba } => {
                    let propio_id = self.red.as_ref().map(|r| r.id).unwrap_or(u32::MAX);
                    if id == propio_id {
                        // Eco de la piel propia confirmada por el anfitrion:
                        // se aplica al jugador local si cambio.
                        let actual = self
                            .piel_propia
                            .as_ref()
                            .map(super::pieles::piel_a_red)
                            .unwrap_or_default();
                        if actual != rgba {
                            let nueva = if rgba.is_empty() {
                                Some(None)
                            } else {
                                super::pieles::piel_desde_red(rgba.clone()).map(Some)
                            };
                            if let Some(nueva) = nueva {
                                self.piel_propia = nueva;
                                self.piel_enviada = Some(rgba);
                                self.refrescar_tira_piel();
                            }
                        }
                    } else {
                        // Otro jugador: se guarda su piel en su trozo y se
                        // actualiza su modelo si ya entro.
                        let rel = self.slot_remoto_para(id);
                        let trozo = self.slot_absoluto(rel);
                        if rgba.is_empty() {
                            self.pieles_remotas.remove(&id);
                        } else if let Some(piel) = super::pieles::piel_desde_red(rgba) {
                            self.pieles_remotas.insert(id, piel);
                        }
                        if let Some(o) = self.otros.iter_mut().find(|o| o.j.id == id) {
                            o.z.piel = (trozo * 64) as f32;
                        }
                        self.refrescar_tira_piel();
                    }
                }
                red::Evento::Chat { id, texto } => {
                    let propio_id = self.red.as_ref().map(|r| r.id).unwrap_or(u32::MAX);
                    let nombre = if id == propio_id {
                        nombre_jugador()
                    } else if let Some(o) = self.otros.iter().find(|o| o.j.id == id) {
                        o.j.nombre.clone()
                    } else if id == 0 {
                        "Anfitrion".to_string()
                    } else {
                        format!("Jugador {id}")
                    };
                    self.chat(format!("{nombre} {texto}"));
                }
                red::Evento::NuevoNivel(tamano) => {
                    // Solo lo pide un cliente al anfitrion; el anfitrion genera
                    // y reparte el mundo con `red_nuevo_mundo`.
                    self.generar_nivel_nuevo(tamano);
                }
                red::Evento::CargarNivel => {
                    self.cargar_nivel();
                }
                red::Evento::Mundo { ancho, alto, fondo, bloques, spawn } => {
                    let encaja = ancho > 0
                        && alto > 0
                        && fondo > 0
                        && bloques.len() == ancho.saturating_mul(alto).saturating_mul(fondo);
                    if encaja {
                        if (ancho, alto, fondo)
                            == (self.nivel.ancho, self.nivel.alto, self.nivel.fondo)
                        {
                            self.nivel.blocks.copy_from_slice(&bloques);
                            self.nivel.calc_light(0, 0, ancho, alto);
                        } else {
                            // El mundo local pudo generarse con otro tamano (Small
                            // 128, Normal 256...): manda el del anfitrion.
                            self.nivel = Nivel::de_red(ancho, alto, fondo, bloques);
                            self.jugador.ancho = ancho;
                            self.jugador.alto = alto;
                            self.jugador.fondo = fondo;
                        }
                        self.nivel.dirty.clear();
                        self.nivel.liquidos.clear();
                        // El mundo entero viene del anfitrion: fuera entidades y
                        // partida local que apuntaban al nivel viejo. Los demas
                        // jugadores siguen en la lista, pero su interpolacion se
                        // reinicia para que el primer M los coloque en el nivel
                        // nuevo sin arrastrarse desde el mundo anterior.
                        self.tnts.clear();
                        self.romper_pos = None;
                        self.romper_prog = 0;
                        self.romper_espera = 0;
                        self.inventario_abierto = false;
                        for o in self.otros.iter_mut() {
                            o.visto = false;
                            o.cola.clear();
                        }
                        self.reconstruir_todo();
                        // El cliente aparece junto al anfitrion, no en su mundo
                        // viejo: si no, cae desde otra altura y puede morir.
                        let (sx, sy, sz, yaw) = Self::sitio_junto(
                            &self.nivel, spawn.0, spawn.1, spawn.2, spawn.3,
                        );
                        self.spawn = (sx, sy, sz);
                        self.barra_inicial();
                        self.reiniciar_supervivencia();
                        self.jugador.set_pos(sx, sy, sz);
                        self.jugador.xo = sx;
                        self.jugador.yo = sy;
                        self.jugador.zo = sz;
                        self.jugador.xd = 0.0;
                        self.jugador.yd = 0.0;
                        self.jugador.zd = 0.0;
                        self.jugador.on_ground = false;
                        self.jugador.y_rot = yaw;
                        self.jugador.x_rot = 0.0;
                        // Anunciar cuanto antes la posicion nueva al anfitrion.
                        self.red_t = 0.1;
                        self.cerrar_pausa();
                    } else {
                        eprintln!(
                            "red: el mundo del anfitrion no encaja ({}x{}x{} de {} bytes)",
                            ancho, alto, fondo, bloques.len()
                        );
                    }
                }
            }
        }
        // Animacion de dano/muerte y envio del estado propio.
        for o in self.otros.iter_mut() {
            if o.dolor_t > 0.0 {
                o.dolor_t = (o.dolor_t - dt).max(0.0);
                o.z.hurt_time = ((o.dolor_t / 0.5) * 10.0).ceil() as i32;
                o.z.invulnerable = if o.dolor_t > 0.25 {
                    o.z.invulnerable_max
                } else {
                    0
                };
            } else {
                o.z.hurt_time = 0;
                o.z.invulnerable = 0;
            }
            if o.z.salud <= 0 {
                o.muerte_t += dt;
                o.z.death_time = (o.muerte_t * 20.0).min(20.0) as i32;
            }
        }
        self.red_t += dt;
        self.red_salud_t += dt;
        let id = self.red.as_ref().map(|r| r.id).unwrap_or(0);
        if self.red_t >= 0.1 {
            self.red_t = 0.0;
            let j = red::Jugador {
                id,
                nombre: nombre_jugador(),
                x: self.jugador.x,
                y: self.jugador.y,
                z: self.jugador.z,
                yaw: self.jugador.y_rot,
                pitch: self.jugador.x_rot,
            };
            if let Some(r) = &self.red {
                r.mueve(&j);
            }
        }
        let salud = self.salud;
        if salud != self.red_salud_enviada || self.red_salud_t >= 0.5 {
            if salud != self.red_salud_enviada
                && std::env::var_os("RD_RED_DEBUG").is_some()
            {
                eprintln!("red: mi salud {} -> {salud}", self.red_salud_enviada);
            }
            self.red_salud_t = 0.0;
            self.red_salud_enviada = salud;
            if let Some(r) = &self.red {
                r.salud(id, salud);
            }
        }
        // Primera piel propia en cuanto hay sesion; los cambios en caliente
        // los manda `cambiar_piel_propia`.
        if self.piel_enviada.is_none() {
            self.red_piel();
        }
    }

    /// Manda un bloque propio. El anfitrion lo reparte y el cliente lo manda
    /// al anfitrion, que es quien manda.
    fn red_bloque(&self, pos: (i32, i32, i32), id: u8) {
        if std::env::var_os("RD_RED_DEBUG").is_some() {
            eprintln!("red: mando bloque {:?} = {id}", pos);
        }
        if let Some(r) = &self.red {
            r.bloque(pos, id);
        }
    }

    fn red_mundo(&self) {
        if let Some(r) = &self.red {
            r.mundo(&self.nivel.blocks);
        }
    }

    /// El anfitrion cambio de nivel: publica la foto nueva para los que
    /// entren y reparte el mundo entero a los clientes conectados.
    fn red_nuevo_mundo(&self) {
        if let Some(r) = &self.red {
            if r.rol == red::Rol::Anfitrion {
                let spawn = (
                    self.jugador.x,
                    self.jugador.y,
                    self.jugador.z,
                    self.jugador.y_rot,
                );
                r.nuevo_mundo(
                    &self.nivel.blocks,
                    self.nivel.ancho,
                    self.nivel.alto,
                    self.nivel.fondo,
                    spawn,
                );
            }
        }
    }

    fn reconstruir_todo(&mut self) {
        // Una reconstruccion completa deja sin sentido cualquier chunk que
        // estuviera pendiente (y sus indices, si el nivel cambio de tamano).
        self.malla_pendiente.clear();
        let nx = self.nivel.ancho / mesh::CHUNK;
        let ny = self.nivel.alto / mesh::CHUNK;
        let mut capa0 = Vec::with_capacity(nx * ny);
        let mut capa1 = Vec::with_capacity(nx * ny);
        let mut recorte0 = Vec::with_capacity(nx * ny);
        let mut recorte1 = Vec::with_capacity(nx * ny);
        let mut liquidos0 = Vec::with_capacity(nx * ny);
        let mut liquidos1 = Vec::with_capacity(nx * ny);
        for cy in 0..ny {
            for cx in 0..nx {
                let m = mesh::construir_todo(&self.nivel, cx, cy);
                let [o0, o1] = m.opaco;
                let [r0, r1] = m.recorte;
                let [l0, l1] = m.liquido;
                capa0.push(o0);
                capa1.push(o1);
                recorte0.push(r0);
                recorte1.push(r1);
                liquidos0.push(l0);
                liquidos1.push(l1);
            }
        }
        if self.modo == Modo::Clasico {
            // Chunk.rebuild actualiza las dos capas y suma dos updates.
            self.chunk_updates += (2 * nx * ny) as u32;
        }
        // 0.24/0.25: LevelRenderer dibuja roca y agua fuera del mundo. Las
        // Classic anteriores no tienen ese borde.
        let (borde, borde_agua) = if es_supervivencia(self.version) || es_tardia(self.version) {
            (
                mesh::borde_025(&self.nivel),
                mesh::borde_agua_025(&self.nivel),
            )
        } else {
            ((Vec::new(), Vec::new()), (Vec::new(), Vec::new()))
        };
        if let Some(r) = &mut self.renderer {
            r.subir_chunks(capa0, capa1, recorte0, recorte1, nx, self.nivel.fondo);
            r.subir_liquidos(liquidos0, liquidos1);
            r.subir_borde(borde, borde_agua);
        }
    }

    // Consume los cambios que Level avisaba a LevelRenderer. Incluye tanto los
    // clics como el tick del nivel (hierba/arbustos); sin esto la malla se
    // quedaba con el bloque viejo hasta el siguiente clic.
    fn reconstruir_cambios(&mut self) {
        if self.renderer.is_none() {
            self.malla_pendiente.clear();
            return;
        }
        // Nivel::set apila la misma columna una vez por bloque tocado (una
        // explosion de radio 4 deja cientos de entradas repetidas). Antes se
        // remallaban 9 chunks x 4 mallas por columna y el frame se congelaba.
        // Ahora se pasa a nivel de chunk (cada chunk una sola vez) y se gasta
        // un presupuesto de tiempo por frame; lo que no entra se queda en
        // `malla_pendiente` y sale en el frame siguiente.
        const PRESUPUESTO_MS: u128 = 4;
        let nx = self.nivel.ancho / mesh::CHUNK;
        let mut vistas = HashSet::new();
        let mut nuevos = false;
        for (x, y) in self.nivel.tomar_cambios() {
            if !vistas.insert((x, y)) {
                continue;
            }
            let (cx0, cx1, cy0, cy1) =
                chunks_tocados(self.nivel.ancho, self.nivel.alto, x, y, x, y);
            for cy in cy0..=cy1 {
                for cx in cx0..=cx1 {
                    let k = cy * nx + cx;
                    if !self.malla_pendiente.contains(&k) {
                        self.malla_pendiente.push_back(k);
                        nuevos = true;
                    }
                }
            }
        }
        if nuevos {
            // Orden estable: el remallado avanza en el mismo sentido siempre.
            let mut v: Vec<usize> = self.malla_pendiente.drain(..).collect();
            v.sort_unstable();
            v.dedup();
            self.malla_pendiente.extend(v);
        }
        let inicio = Instant::now();
        let mut hechos = 0usize;
        while let Some(&k) = self.malla_pendiente.front() {
            // Al menos un chunk por frame, aunque el primero se coma el
            // presupuesto entero: asi el trabajo siempre avanza.
            if hechos > 0 && inicio.elapsed().as_millis() >= PRESUPUESTO_MS {
                break;
            }
            self.malla_pendiente.pop_front();
            self.remallar_chunk(k % nx, k / nx);
            hechos += 1;
        }
    }

    // LevelRenderer.setDirty del original: un bloque tocado marca las celdas de
    // alrededor (x-1..x+1, y-1..y+1). Cambiar la columna de luz altera caras que
    // pueden estar en un chunk vecino; antes solo se reconstruia el chunk del
    // bloque y quedaban caras viejas en las costuras de 16.
    fn tocar_zona(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (cx0, cx1, cy0, cy1) =
            chunks_tocados(self.nivel.ancho, self.nivel.alto, x0, y0, x1, y1);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                self.remallar_chunk(cx, cy);
            }
        }
    }

    /// Remalla un chunk: base y liquidos, las dos capas. Una sola vez por
    /// chunk aunque el cambio toque varias de sus columnas.
    fn remallar_chunk(&mut self, cx: usize, cy: usize) {
        let nx = self.nivel.ancho / mesh::CHUNK;
        let k = cy * nx + cx;
        let nivel = &self.nivel;
        let Some(r) = &mut self.renderer else { return };
        let m = mesh::construir_todo(nivel, cx, cy);
        let [o0, o1] = m.opaco;
        let [r0, r1] = m.recorte;
        let [l0, l1] = m.liquido;
        r.actualizar_chunk(k, o0, o1, r0, r1);
        r.actualizar_liquidos(k, l0, l1);
        if self.modo == Modo::Clasico {
            self.chunk_updates += 2;
        }
        self.perf_chunks += 1;
    }

    /// l.java de 0.28-0.30-s: solo se pone sobre aire o agua/lava
    /// (`a.l/m/n/o` son los cuatro tiles de liquido del jar), y la caja del
    /// bloque nuevo no puede cortar al jugador ni a una entidad. `Tile.b`
    /// devuelve null para liquidos y plantas: esos no comprueban caja. El
    /// margen es el de AABB.intersects, estricto (tocar el borde vale).
    fn colocacion_valida(&self, x: i32, y: i32, z: i32) -> bool {
        let id = self.pintura;
        if id == tiles::AIRE {
            return false;
        }
        if x < 0
            || y < 0
            || z < 0
            || x >= self.nivel.ancho as i32
            || y >= self.nivel.alto as i32
            || z >= self.nivel.fondo as i32
        {
            return false;
        }
        let actual = self.nivel.get(x, y, z);
        if actual != tiles::AIRE && !tiles::es_liquido(actual) {
            return false;
        }
        if !tiles::solido(id) {
            return true;
        }
        let caja = BlockBox {
            x0: x as f32,
            y0: y as f32,
            z0: z as f32,
            x1: x as f32 + 1.0,
            y1: y as f32 + 1.0,
            z1: z as f32 + tiles::altura(id),
        };
        let toca = |b: &BlockBox| {
            b.x1 > caja.x0 && b.x0 < caja.x1
                && b.y1 > caja.y0 && b.y0 < caja.y1
                && b.z1 > caja.z0 && b.z0 < caja.z1
        };
        if toca(&self.jugador.bb) {
            return false;
        }
        !self.zombis.iter().any(|z| toca(&z.e.bb))
            && !self.otros.iter().any(|o| toca(&o.z.e.bb))
    }

    // Minecraft.isFree: no se pinta encima de un bloque que ocupe el jugador o
    // un zombi. Desde 0.24 manda la caja real del tile nuevo y el objetivo
    // tiene que ser aire o liquido (l.java de 0.24-0.30-s).
    fn casilla_libre(&self, x: i32, y: i32, z: i32) -> bool {
        if es_supervivencia(self.version) || es_tardia(self.version) || es_030_s(self.version) {
            return self.colocacion_valida(x, y, z);
        }
        let caja = BlockBox {
            x0: x as f32,
            y0: y as f32,
            z0: z as f32,
            x1: x as f32 + 1.0,
            y1: y as f32 + 1.0,
            z1: z as f32 + 1.0,
        };
        let toca = |b: &BlockBox| {
            b.x1 > caja.x0 && b.x0 < caja.x1
                && b.y1 > caja.y0 && b.y0 < caja.y1
                && b.z1 > caja.z0 && b.z0 < caja.z1
        };
        if toca(&self.jugador.bb) {
            return false;
        }
        !self.zombis.iter().any(|z| toca(&z.e.bb))
            && !self.otros.iter().any(|o| toca(&o.z.e.bb))
    }

    /// Level.clip entre dos puntos: los bloques solidos cortan la linea de
    /// vision del BasicAttackAI (por eso un mob ya no golpea a traves de una
    /// pared). Se muestrea el segmento en pasos de 0.4 bloques.
    fn hay_linea_de_vista(&self, ax: f32, ay: f32, az: f32, bx: f32, by: f32, bz: f32) -> bool {
        let (dx, dy, dz) = (bx - ax, by - ay, bz - az);
        let l = (dx * dx + dy * dy + dz * dz).sqrt();
        if l < 0.001 {
            return true;
        }
        let pasos = (l / 0.4).ceil() as i32;
        for k in 1..pasos {
            let t = k as f32 / pasos as f32;
            let x = (ax + dx * t).floor() as i32;
            let y = (ay + dy * t).floor() as i32;
            let z = (az + dz * t).floor() as i32;
            let id = self.nivel.get(x, y, z);
            if id != tiles::AIRE && id != tiles::AGUA && id != tiles::LAVA {
                return false;
            }
        }
        true
    }

    fn raycast(&self, camara: [f32; 3]) -> Option<((i32, i32, i32), (i32, i32, i32))> {
        let (ex, ey, ez) = (camara[0], camara[1], camara[2]);
        let yaw = self.jugador.y_rot.to_radians();
        let pitch = self.jugador.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let mut d = [sy * cp, -cy * cp, sp];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d = [d[0] / l, d[1] / l, d[2] / l];
        // El pick del jar empieza en el ojo, no en la camara que dibuja la
        // mano: LevelRenderer.pick crea el Vec3 con (xo,yo,zo) y el alcance
        // termina en el extremo del rayo, no en una caja crecida.
        let mut pos = [ex, ey, ez];
        // 0.0.21a sube el alcance a 5 bloques; 0.24 lo baja a 4. La caja es
        // el limite real del pick: antes de 0.21a son los 3 del original.
        let alcance = alcance_construccion(self.version);
        let mut normal = [0i32, 0, 0];
        let mut t = 0.0f32;
        while t <= alcance {
            let bx = pos[0].floor() as i32;
            let by = pos[1].floor() as i32;
            let bz = pos[2].floor() as i32;
            // LevelRenderer.pick prueba todos los tiles no vacios, no solo los
            // solidos: el arbusto (isSolid=false) tambien se apunta y se rompe.
            // El agua y la lava no son apuntables en 0.24/0.25.
            let id = self.nivel.get(bx, by, bz);
            if id != tiles::AIRE && id != tiles::AGUA && id != tiles::LAVA {
                return Some(((bx, by, bz), (normal[0], normal[1], normal[2])));
            }
            let step = [
                if d[0] > 0.0 { 1 } else { -1 },
                if d[1] > 0.0 { 1 } else { -1 },
                if d[2] > 0.0 { 1 } else { -1 },
            ];
            let mut tmax = [f32::INFINITY; 3];
            for i in 0..3 {
                if d[i].abs() > 1e-6 {
                    tmax[i] = if step[i] > 0 {
                        (pos[i].floor() + 1.0 - pos[i]) / d[i]
                    } else {
                        (pos[i] - pos[i].floor()) / -d[i]
                    };
                }
            }
            let axis = if tmax[0] < tmax[1] && tmax[0] < tmax[2] {
                0
            } else if tmax[1] < tmax[2] {
                1
            } else {
                2
            };
            normal = [0, 0, 0];
            normal[axis] = -step[axis];
            let dt = tmax[axis].max(1e-4);
            for i in 0..3 {
                pos[i] += d[i] * dt;
            }
            t += dt;
        }
        None
    }

    /// Level.clip del jar para el limite de alcance del hover: distancia desde
    /// el ojo al primer bloque solido (con su forma; la losa mide 0.5).
    fn distancia_bloque_solido(&self, cam: [f32; 3], dir: [f32; 3], alcance: f32) -> Option<f32> {
        let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if l < 1e-6 {
            return None;
        }
        let d = [dir[0] / l, dir[1] / l, dir[2] / l];
        let fin = [
            cam[0] + d[0] * alcance,
            cam[1] + d[1] * alcance,
            cam[2] + d[2] * alcance,
        ];
        let mut pos = cam;
        let mut t = 0.0f32;
        while t <= alcance {
            let bx = pos[0].floor() as i32;
            let by = pos[1].floor() as i32;
            let bz = pos[2].floor() as i32;
            let id = self.nivel.get(bx, by, bz);
            if tiles::solido(id) {
                let alto = tiles::altura(id);
                let caja = BlockBox {
                    x0: bx as f32,
                    x1: bx as f32 + 1.0,
                    y0: by as f32,
                    y1: by as f32 + 1.0,
                    z0: bz as f32,
                    z1: bz as f32 + alto,
                };
                if let Some(dist) = clip_a_caja(cam, fin, &caja) {
                    return Some(dist);
                }
            }
            let step = [
                if d[0] > 0.0 { 1 } else { -1 },
                if d[1] > 0.0 { 1 } else { -1 },
                if d[2] > 0.0 { 1 } else { -1 },
            ];
            let mut tmax = [f32::INFINITY; 3];
            for i in 0..3 {
                if d[i].abs() > 1e-6 {
                    tmax[i] = if step[i] > 0 {
                        (pos[i].floor() + 1.0 - pos[i]) / d[i]
                    } else {
                        (pos[i] - pos[i].floor()) / -d[i]
                    };
                }
            }
            let axis = if tmax[0] < tmax[1] && tmax[0] < tmax[2] {
                0
            } else if tmax[1] < tmax[2] {
                1
            } else {
                2
            };
            let dt = tmax[axis].max(1e-4);
            for i in 0..3 {
                pos[i] += d[i] * dt;
            }
            t += dt;
        }
        None
    }

    /// Pick de entidades de l.java:495-529: el rayo de la camara (ojo, yaw y
    /// pitch interpolados) contra las cajas crecidas 0.1 de los demas
    /// jugadores y los mobs; gana la mas cercana y solo si queda delante del
    /// primer bloque (en supervivencia). En creativo el alcance es 32 sin
    /// recorte por bloques.
    fn entidad_apuntada(&self, a: f32) -> Option<EntidadApuntada> {
        let creativo = es_tardia(self.version) || es_030_c(self.version);
        let alcance = if creativo { 32.0 } else { 4.0 };
        let cam = self.jugador.camara(a);
        let yaw = self.jugador.y_rot.to_radians();
        let pitch = self.jugador.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let dir = [sy * cp, -cy * cp, sp];
        let alcance = if creativo {
            alcance
        } else {
            self.distancia_bloque_solido(cam, dir, alcance).unwrap_or(alcance)
        };
        let fin = [
            cam[0] + dir[0] * alcance,
            cam[1] + dir[1] * alcance,
            cam[2] + dir[2] * alcance,
        ];
        let mut mejor: Option<(EntidadApuntada, f32)> = None;
        for (i, z) in self.zombis.iter().enumerate() {
            let caja = z.e.bb.grown(0.1, 0.1, 0.1);
            if let Some(d) = clip_a_caja(cam, fin, &caja) {
                if mejor.map_or(true, |(_, m)| d < m) {
                    mejor = Some((EntidadApuntada::Mob(i), d));
                }
            }
        }
        for (i, o) in self.otros.iter().enumerate() {
            let caja = o.z.e.bb.grown(0.1, 0.1, 0.1);
            if let Some(d) = clip_a_caja(cam, fin, &caja) {
                if mejor.map_or(true, |(_, m)| d < m) {
                    mejor = Some((EntidadApuntada::Otro(i), d));
                }
            }
        }
        mejor.map(|(e, _)| e)
    }
}

impl App {
    /// Entity.move: walkDist += distancia horizontal * 0.6; cada umbral
    /// nextStep reproduce `step.` + SoundType del bloque bajo los pies.
    fn actualizar_pasos(&mut self) {
        // Los pasos no nacen con la supervivencia: 0.0.22a estreno
        // Entity.move con walkDist y `step.` + SoundType. La supervivencia
        // (0.24) los hereda, igual que 0.26-0.30.
        if !hay_pasos(self.version) || self.muerto || !self.sonido {
            return;
        }
        let dx = self.jugador.x - self.jugador.xo;
        let dy = self.jugador.y - self.jugador.yo;
        self.paso_dist += (dx * dx + dy * dy).sqrt() * 0.6;
        if !self.jugador.on_ground || self.paso_dist <= self.paso_siguiente {
            return;
        }
        // Entity.move del jar: el siguiente paso se marca en la distancia actual + 1.
        self.paso_siguiente = self.paso_dist + 1.0;
        let x = self.jugador.x.floor() as i32;
        let y = self.jugador.y.floor() as i32;
        let z = (self.jugador.z - 1.82).floor() as i32;
        let (tipo, vol, tono) = tiles::sonido(self.nivel.get(x, y, z));
        if !tipo.is_empty() {
            if std::env::var_os("RD_SMOKE_PASOS").is_some() {
                println!("PASO tipo={tipo} bloque={}", self.nivel.get(x, y, z));
            }
            // Entity.playSound: getVolume()*0.75 y getPitch() del jar.
            let v = tiles::volumen_soundtype(vol, randf()) * 0.75;
            let p = tiles::tono_soundtype(tono, randf());
            self.audio.tocar_con(&format!("step.{tipo}"), v, p);
        }
    }

    /// Mob.playStepSound: `Entity.move` deja el paso en `paso_pendiente` al
    /// cruzar nextStep y aqui se reproduce desde la posicion del mob
    /// (Level.playSound), con la caida por distancia de `tocar_desde`.
    fn sonar_paso_mob(&mut self, i: usize) {
        if !self.sonido || !hay_pasos(self.version) {
            self.zombis[i].paso_pendiente = None;
            return;
        }
        let Some((muestra, vol, tono)) = self.zombis[i].paso_pendiente.take() else {
            return;
        };
        // getVolume()*0.75 y getPitch() del jar.
        let v = tiles::volumen_soundtype(vol, randf()) * 0.75;
        let p = tiles::tono_soundtype(tono, randf());
        let (x, y, z) = (
            self.zombis[i].e.x,
            self.zombis[i].e.y,
            self.zombis[i].e.z + self.zombis[i].altura_jar(),
        );
        let oyente = [self.jugador.x, self.jugador.y, self.jugador.z];
        self.audio
            .tocar_desde(&format!("step.{muestra}"), v, p, x, y, z, oyente);
    }

    /// 0.24: Mob.fallDistance acumula la velocidad de bajada en el aire y al
    /// tocar el suelo quita 1 de vida por bloque pasado de los 3 seguros.
    fn actualizar_caida(&mut self) {
        if !es_supervivencia(self.version) || self.muerto {
            self.caida = 0.0;
            return;
        }
        if self.jugador.en_liquido(&self.nivel).0 {
            // Mob.tick: en agua fallDistance vuelve a cero.
            self.caida = 0.0;
            return;
        }
        if self.jugador.on_ground {
            if self.caida > 3.0 {
                // Mob.causeFallDamage: (int)Math.ceil(fallDistance - 3). Con
                // floor, una caida de 3,5 bloques no quitaba nada y el resto
                // quitaba uno de menos.
                let n = (self.caida - 3.0).ceil() as i32;
                if n > 0 {
                    self.dano_jugador_desde(n, None);
                }
            }
            self.caida = 0.0;
        } else if self.jugador.zd < 0.0 {
            self.caida += -self.jugador.zd;
        }
    }

    /// Mob.tick: airSupply de 300 ticks. `isUnderWater` del jar mira el
    /// bloque 0.12 por encima de los pies, no la altura de los ojos.
    fn actualizar_aire(&mut self) {
        // Arnés: RD_SMOKE_AIRE fija el aire para la foto de las burbujas.
        if std::env::var_os("RD_SMOKE_AIRE").is_some() {
            return;
        }
        if !es_supervivencia(self.version) || self.muerto {
            self.aire = 300;
            return;
        }
        let bx = self.jugador.x.floor() as i32;
        let by = self.jugador.y.floor() as i32;
        // Entity.isUnderWater mira getTile(x, (int)(y + 0.12), z) con la y del
        // jar, que es la altura de los ojos (en el port, jugador.z).
        let bz = (self.jugador.z + 0.12).floor() as i32;
        if self.nivel.get(bx, by, bz) == tiles::AGUA {
            if self.aire > 0 {
                self.aire -= 1;
            } else {
                self.dano_jugador_desde(2, None);
            }
        } else {
            self.aire = 300;
        }
        // Mob.tick: `if (this.isInLava()) this.hurt(null, 10)`, sin esperar a
        // que se agote el aire. Vale para el jugador igual que para los mobs.
        if self.jugador.en_liquido(&self.nivel).1 {
            self.dano_jugador(10);
        }
    }

    /// Mob.hurt del jar aplicado al jugador: invulnerableDuration 30 ticks,
    /// lastHealth para los corazones blancos, hurtTime 10 y empuje de 0.4 hacia
    /// atras (con el salto limitado a 0.4). Sin agresor, el jar solo sortea el
    /// hurtDir; aqui no hay inclinacion que aplicar.
    fn dano_jugador_desde(&mut self, n: i32, desde: Option<(f32, f32)>) {
        // Player.hurt de 0.28-0.30 comprueba level.creativeMode y no hace nada.
        if es_tardia(self.version) || self.muerto || n <= 0 {
            return;
        }
        let inv_max = if es_030_s(self.version) { 20 } else { 30 };
        if self.invulnerable as f32 > inv_max as f32 / 2.0 {
            // Golpe durante la invulnerabilidad: solo cuenta si quita mas vida
            // que la que ya se habia perdido.
            if self.salud_previa - n >= self.salud {
                return;
            }
            self.salud = self.salud_previa - n;
        } else {
            self.salud_previa = self.salud;
            self.invulnerable = inv_max;
            self.salud -= n;
            self.hurt_time = 10;
        }
        if let Some((sx, sy)) = desde {
            let dx = sx - self.jugador.x;
            let dy = sy - self.jugador.y;
            let l = (dx * dx + dy * dy).sqrt().max(0.001);
            self.jugador.xd = self.jugador.xd / 2.0 - dx / l * 0.4;
            self.jugador.yd = self.jugador.yd / 2.0 - dy / l * 0.4;
            self.jugador.zd = (self.jugador.zd / 2.0 + 0.4).min(0.4);
        }
        if self.salud <= 0 {
            if std::env::var_os("RD_RED_DEBUG").is_some() {
                eprintln!("red: jugador local muerto");
            }
            self.salud = 0;
            self.muerto = true;
            self.death_t = 0;
            // La pantalla de muerte es un menu (c/p.java): el raton queda libre
            // para poder pulsar "Generate new level...".
            if let Some(w) = self.window.clone() {
                let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
                w.set_cursor_visible(true);
            }
            self.grabbed = false;
            // Player.die: cuerpo diminuto que sale empujado y sigue cayendo.
            self.jugador.morir(desde);
            self.keys.clear();
            self.mouse_repeat = None;
            self.repeat_ticks = 0;
            self.romper_pos = None;
            self.romper_prog = 0;
            self.romper_espera = 0;
            self.stick = (0.0, 0.0);
            self.stick_activo = false;
            self.salto_presionado = false;
            self.mirar_dx = 0.0;
            self.mirar_dy = 0.0;
        }
    }

    fn dano_jugador(&mut self, n: i32) {
        self.dano_jugador_desde(n, None);
    }

    fn reiniciar_supervivencia(&mut self) {
        self.salud = 20;
        self.flechas = 20;
        self.puntuacion = 0;
        self.setas_marrons = 0;
        self.muerto = false;
        self.death_t = 0;
        self.golpe_t = 0.0;
        self.zombis.clear();
        let (sx, sy, sz) = self.spawn;
        self.jugador.bb_ancho = 0.6;
        self.jugador.bb_alto = 1.8;
        self.jugador.ojo = 1.62;
        self.jugador.set_pos(sx, sy, sz + 2.0);
        self.particulas.clear();
        self.items.clear();
    }

    /// Entity.isInWater/isInLava: `containsLiquid` sobre la caja encogida 0.4
    /// por arriba y por abajo (en el port el eje vertical es `z`).
    fn liquidos(&self, bb: &BlockBox) -> (bool, bool) {
        self.nivel.liquidos(&bb.grown(0.0, 0.0, -0.4))
    }

    /// BasicAI.tick: tras travel, empuja a las entidades (jugador incluido)
    /// que solapan su caja crecida 0.2 en horizontal. Entity.push separa 0.05
    /// por tick si estan a mas de 0.1; si coinciden no hace nada.
    fn empujar(&mut self, i: usize) {
        let bb = self.zombis[i].e.bb.grown(0.2, 0.2, 0.0);
        let (mx, my) = (self.zombis[i].e.x, self.zombis[i].e.y);
        let mut otros: Vec<(usize, f32, f32)> = Vec::new();
        for (j, o) in self.zombis.iter().enumerate() {
            if j == i || o.salud <= 0 || !o.e.bb.intersects(&bb) {
                continue;
            }
            let (dx, dy) = (o.e.x - mx, o.e.y - my);
            let d2 = dx * dx + dy * dy;
            if d2 < 0.01 {
                continue;
            }
            // Entity.push: los dos componentes se dividen por d2.
            otros.push((j, dx / d2 * 0.05, dy / d2 * 0.05));
        }
        // El jugador no override isPushable() (Entity devuelve false), asi
        // que Mob.push del jar NO empuja al jugador.
        for (j, ux, uy) in &otros {
            self.zombis[*j].e.xd += *ux;
            self.zombis[*j].e.yd += *uy;
            self.zombis[i].e.xd -= *ux;
            self.zombis[i].e.yd -= *uy;
        }
    }

    /// Player.aiStep: `findEntities(bb.grow(1, 0, 1))` y `Item.playerTouch`,
    /// que llama a `addResource` y crea el TakeEntityAnim de 3 ticks.
    fn recoger_items(&mut self) {
        if !es_supervivencia(self.version) {
            return;
        }
        let (px, py, pz) = (self.jugador.x, self.jugador.y, self.jugador.z);
        let area = self.jugador.bb.grown(1.0, 1.0, 0.0);
        // Item.playerTouch: `addResource` decide. Con la casilla a 99 devuelve
        // false y el objeto se queda en el suelo; antes el port lo borraba sin
        // sumar nada. El inventario se toca despues del bucle porque aqui
        // `self.items` esta prestado en exclusiva.
        let mut candidatos: Vec<(usize, u8)> = Vec::new();
        for (i, it) in self.items.iter_mut().enumerate() {
            // El TakeEntityAnim vuela igual aunque el jugador se muera.
            if it.tomando >= 0 {
                it.tick_tomar(px, py, pz);
                continue;
            }
            // Player.aiStep solo recoge con health > 0.
            if self.muerto || !it.caja().intersects(&area) {
                continue;
            }
            candidatos.push((i, it.recurso));
        }
        let mut recogidos = false;
        for (i, id) in candidatos {
            // Inventory.addResource: misma casilla si el bloque ya estaba y, si
            // no, la primera vacia; con 99 unidades no entra nada.
            if self.inv_add(id).is_none() {
                continue;
            }
            // 0.25: las setas tambien entran en la barra (Inventory.addResource),
            // para poder comerlas con el derecho. El contador antiguo se
            // conserva para el atajo H del port.
            if matches!(id, tiles::CHAMPINON_MARRON | tiles::CHAMPINON_ROJO) {
                self.setas_marrons += 1;
            }
            self.bloques[id as usize] = self.bloques[id as usize].saturating_add(1);
            // Inventory.addResource NO toca `selected`: recoger un bloque no
            // cambia la casilla activa de la barra.
            self.items[i].tomar();
            recogidos = true;
        }
        self.items.retain(|it| !it.borrado);
        if recogidos {
            self.sincronizar_barra();
        }
    }

    /// Inventory.a(id): casilla en la que ya esta ese bloque, si la hay.
    fn inv_slot(&self, id: u8) -> Option<usize> {
        self.inv_slots.iter().position(|s| *s == id as i32)
    }

    /// Inventory.addResource: misma casilla si el bloque ya estaba y, si no, la
    /// primera vacia; no entra nada sin hueco o con 99 unidades.
    fn inv_add(&mut self, id: u8) -> Option<usize> {
        let i = self
            .inv_slot(id)
            .or_else(|| self.inv_slots.iter().position(|s| *s < 0))?;
        if self.inv_count[i] >= 99 {
            return None;
        }
        self.inv_slots[i] = id as i32;
        self.inv_count[i] += 1;
        self.inv_pop[i] = 5;
        Some(i)
    }

    /// l.java: con el jugador muerto en Survival Test la pantalla de muerte
    /// (c/r.java) tiene activeEvents=false, asi que no se lee ni raton, ni
    /// rueda, ni teclado: ni romper, ni colocar, ni cambiar de casilla.
    fn input_muerto(&self) -> bool {
        self.muerto && es_supervivencia(self.version)
    }

    /// l.java: las teclas 1-9 ponen `inventory.selected` en cualquier build con
    /// barra (0.0.19a, 0.24/0.25 y 0.28-0.30), tambien con una pantalla abierta.
    fn elegir_casilla(&mut self, n: usize) {
        if self.input_muerto() {
            return;
        }
        if (1..=9).contains(&n) {
            self.hotbar_sel = n - 1;
            self.pintura = self.hotbar[self.hotbar_sel];
        }
    }

    /// Inventory.swapPaint: `selected -= signo(n)`, con vuelta de 9 en 9.
    fn swap_paint(&mut self, n: f32) {
        // l.java: la rueda tampoco se procesa con la pantalla de muerte.
        if self.input_muerto() {
            return;
        }
        let paso = if n > 0.0 { 1 } else { -1 };
        let mut sel = self.hotbar_sel as i32 - paso;
        while sel < 0 {
            sel += 9;
        }
        while sel >= 9 {
            sel -= 9;
        }
        self.hotbar_sel = sel as usize;
        self.pintura = self.hotbar[self.hotbar_sel];
    }

    /// Copia el inventario a la barra rapida que pinta el renderer y deja en la
    /// mano el bloque de la casilla elegida (Inventory.getSelected).
    fn sincronizar_barra(&mut self) {
        for i in 0..9 {
            self.hotbar[i] = if self.inv_slots[i] > 0 {
                self.inv_slots[i] as u8
            } else {
                0
            };
        }
        self.hotbar_sel = self.hotbar_sel.min(8);
        self.pintura = self.hotbar[self.hotbar_sel];
    }

    /// `Level.maybeSpawnMobs` de 0.24/0.25/0.27. El jar limpio NO es el stub
    /// que se documento antes: sortea 4 tipos (5 en 0.27, con la arana), elige
    /// una celda con `nextInt(ancho)`, `min(rand,rand)*fondo` y `nextInt(alto)`,
    /// descarta solidos/liquidos/luz y prueba 3 pasos aleatorios de 3 intentos
    /// desde ahi. Exige suelo solido, hueco para pies y cabeza, y 16 bloques
    /// de distancia del jugador (o del spawn en la pasada inicial).
    fn spawn_survival(&mut self, intentos: i32, usar_jugador: bool) {
        let (ancho, alto, fondo) = (
            self.nivel.ancho as i32,
            self.nivel.alto as i32,
            self.nivel.fondo as i32,
        );
        let (ox, oy, oz) = if usar_jugador {
            (self.jugador.x, self.jugador.y, self.jugador.z)
        } else {
            self.spawn
        };
        let tipos = if es_027_familia(self.version) { 5 } else { 4 };
        for _ in 0..intentos {
            let tipo = match self.nivel.random.next_int(tipos) {
                0 => TipoMob::Zombi,
                1 => TipoMob::Esqueleto,
                2 => TipoMob::Cerdo,
                3 => TipoMob::Creeper,
                _ => TipoMob::Arana,
            };
            let x = self.nivel.random.next_int(ancho);
            let y = (self.nivel.random.next_float().min(self.nivel.random.next_float())
                * fondo as f32) as i32;
            let z = self.nivel.random.next_int(alto);
            // Java (x, y vertical, z horizontal) -> port (x, y horizontal, z
            // vertical): get/isSolidTile/isLit llevan la altura al final.
            let id = self.nivel.get(x, z, y);
            if self.nivel.is_solid_tile(x, z, y)
                || tiles::es_liquido(id)
                || (self.nivel.is_lit(x, z, y) && self.nivel.random.next_int(5) != 0)
            {
                continue;
            }
            for _ in 0..3 {
                let (mut sx, mut sy, mut sz) = (x, y, z);
                for _ in 0..3 {
                    sx += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    sz += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    // El jar gasta dos nextInt(1) aunque siempre den 0; hay que
                    // consumirlos para que el orden del Random sea el mismo.
                    sy += self.nivel.random.next_int(1) - self.nivel.random.next_int(1);
                    if sx < 0
                        || sz < 1
                        || sy < 0
                        || sy >= fondo - 2
                        || sx >= ancho
                        || sz >= alto
                    {
                        continue;
                    }
                    if !self.nivel.is_solid_tile(sx, sz, sy - 1)
                        || self.nivel.is_solid_tile(sx, sz, sy)
                        || self.nivel.is_solid_tile(sx, sz, sy + 1)
                    {
                        continue;
                    }
                    let (fx, fy, fz) = (sx as f32 + 0.5, sz as f32 + 0.5, sy as f32 + 1.0);
                    let (dx, dy, dz) = (fx - ox, fy - oy, fz - oz);
                    if dx * dx + dy * dy + dz * dz < 256.0 {
                        continue;
                    }
                    let mut mob = Zombie::new_tipo(&self.nivel, fx, fy, fz, tipo);
                    mob.e.set_pos(fx, fy, fz);
                    // Mob.footSize de 0.27+ (tambien 0.26): sube losas de 0.5.
                    mob.e.foot_size = if es_027_familia(self.version) { 0.5 } else { 0.0 };
                    if es_024(self.version) {
                        // 0.24 no tiene runSpeed en su AI: todos los tipos
                        // sortean el mismo rango que el zombi, y el esqueleto
                        // hereda el defaultLookAngle 30 del zombi.
                        mob.run_speed = 1.0;
                        if tipo == TipoMob::Esqueleto {
                            mob.default_look_angle = 30.0;
                        }
                    }
                    if self.nivel.cajas(&mob.e.bb).is_empty()
                        && !self.nivel.liquido(&mob.e.bb)
                    {
                        self.zombis.push(mob);
                    }
                }
            }
        }
    }

    /// Level.a: width*height*depth/800 intentos al crear el mundo, con el
    /// punto de aparicion como referencia de distancia.
    fn sembrar_inicial_survival(&mut self) {
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 800) as i32;
        self.spawn_survival(n, false);
    }

    /// Level.tick: cada tick tira `nextInt(100) < n` (16 % en el mundo de
    /// 256x256x64) y, solo si sale, cuenta los mobs y llama a maybeSpawnMobs
    /// con la densidad n. El orden importa: el `nextInt(100)` se consume
    /// siempre, tambien con el tope lleno, para no desviar el Random.
    fn intentar_spawn_survival(&mut self) {
        // 0.24 solo puebla el mundo en Level.a (generacion); el spawner
        // periodico nace en 0.25. Antes la 0.24 seguia llenandose de mobs.
        if es_024(self.version) || std::env::var_os("RD_SMOKE_SIN_ZOMBIS").is_some() {
            return;
        }
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 64 / 64 / 64) as i32;
        if n > 0 && self.nivel.random.next_int(100) < n {
            if self.zombis.len() < (n * 20) as usize {
                self.spawn_survival(n, true);
            }
        }
    }

    /// Level.spawnMobs de 0.30: seis tipos, descarte por solido/liquido/luz y
    /// distancia minima de 16 bloques. `usar_jugador` distingue el spawn
    /// inicial (punto de aparicion) del periodico (jugador).
    fn spawn_030(&mut self, intentos: i32, usar_jugador: bool) {
        let (ancho, alto, fondo) = (
            self.nivel.ancho as i32,
            self.nivel.alto as i32,
            self.nivel.fondo as i32,
        );
        let (ox, oy, oz) = if usar_jugador {
            (self.jugador.x, self.jugador.y, self.jugador.z)
        } else {
            self.spawn
        };
        for _ in 0..intentos {
            let tipo = match self.nivel.random.next_int(6) {
                0 => TipoMob::Zombi,
                1 => TipoMob::Esqueleto,
                2 => TipoMob::Cerdo,
                3 => TipoMob::Creeper,
                4 => TipoMob::Arana,
                _ => TipoMob::Oveja,
            };
            let x = self.nivel.random.next_int(ancho);
            let y = (self.nivel.random.next_float().min(self.nivel.random.next_float())
                * fondo as f32) as i32;
            let z = self.nivel.random.next_int(alto);
            // Java (x, y vertical, z horizontal) -> port (x, y, z): `get`,
            // `isSolidTile` y `isLit` llevan la altura en el tercer argumento.
            let id = self.nivel.get(x, z, y);
            if self.nivel.is_solid_tile(x, z, y)
                || tiles::es_liquido(id)
                || (self.nivel.is_lit(x, z, y) && self.nivel.random.next_int(5) != 0)
            {
                continue;
            }
            for _ in 0..3 {
                let (mut sx, mut sy, mut sz) = (x, y, z);
                for _ in 0..3 {
                    sx += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    sz += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    sy += self.nivel.random.next_int(1) - self.nivel.random.next_int(1);
                    if sx < 0
                        || sz < 1
                        || sy < 0
                        || sy >= fondo - 2
                        || sx >= ancho
                        || sz >= alto
                    {
                        continue;
                    }
                    if !self.nivel.is_solid_tile(sx, sz, sy - 1)
                        || self.nivel.is_solid_tile(sx, sz, sy)
                        || self.nivel.is_solid_tile(sx, sz, sy + 1)
                    {
                        continue;
                    }
                    // Java (x, y vertical, z horizontal) -> port (x, y
                    // horizontal, z vertical).
                    let (fx, fy, fz) = (sx as f32 + 0.5, sz as f32 + 0.5, sy as f32 + 1.0);
                    let (dx, dy, dz) = (fx - ox, fz - oz, fy - oy);
                    if dx * dx + dy * dy + dz * dz < 256.0 {
                        continue;
                    }
                    let mut mob = Zombie::new_tipo(&self.nivel, fx, fy, fz, tipo);
                    mob.e.set_pos(fx, fy, fz);
                    // Mob.footSize = 0.5 en 0.28-0.30.
                    mob.e.foot_size = 0.5;
                    // 0.30 usa invulnerableDuration 20; en creativo Mob.hurt
                    // no hace dano, pero el campo queda igual que el jar.
                    mob.invulnerable_max = 20;
                    mob.creativo = es_tardia(self.version);
                    if self.nivel.cajas(&mob.e.bb).is_empty() && !self.nivel.liquido(&mob.e.bb) {
                        self.zombis.push(mob);
                    }
                }
            }
        }
    }

    /// 0.28-0.30 creativo: el spawner del jar solo deja ovejas, con la misma
    /// colocacion que el de 0.30 (suelo solido, hueco y 16 bloques de distancia).
    fn spawn_ovejas(&mut self, intentos: i32, usar_jugador: bool) {
        let (ancho, alto, fondo) = (
            self.nivel.ancho as i32,
            self.nivel.alto as i32,
            self.nivel.fondo as i32,
        );
        let (ox, oy, oz) = if usar_jugador {
            (self.jugador.x, self.jugador.y, self.jugador.z)
        } else {
            self.spawn
        };
        for _ in 0..intentos {
            // 0.28/0.29 gastan nextInt(5) aunque luego siempre creen una oveja;
            // hay que consumirlo para no desviar el Random del jar.
            let _ = self.nivel.random.next_int(5);
            let x = self.nivel.random.next_int(ancho);
            let y = (self.nivel.random.next_float().min(self.nivel.random.next_float())
                * fondo as f32) as i32;
            let z = self.nivel.random.next_int(alto);
            let id = self.nivel.get(x, z, y);
            if self.nivel.is_solid_tile(x, z, y)
                || tiles::es_liquido(id)
                || (self.nivel.is_lit(x, z, y) && self.nivel.random.next_int(5) != 0)
            {
                continue;
            }
            for _ in 0..3 {
                let (mut sx, mut sy, mut sz) = (x, y, z);
                for _ in 0..3 {
                    sx += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    sz += self.nivel.random.next_int(6) - self.nivel.random.next_int(6);
                    sy += self.nivel.random.next_int(1) - self.nivel.random.next_int(1);
                    if sx < 0
                        || sz < 1
                        || sy < 0
                        || sy >= fondo - 2
                        || sx >= ancho
                        || sz >= alto
                    {
                        continue;
                    }
                    if !self.nivel.is_solid_tile(sx, sz, sy - 1)
                        || self.nivel.is_solid_tile(sx, sz, sy)
                        || self.nivel.is_solid_tile(sx, sz, sy + 1)
                    {
                        continue;
                    }
                    let (fx, fy, fz) = (sx as f32 + 0.5, sz as f32 + 0.5, sy as f32 + 1.0);
                    let (dx, dy, dz) = (fx - ox, fz - oz, fy - oy);
                    if dx * dx + dy * dy + dz * dz < 256.0 {
                        continue;
                    }
                    let mut mob = Zombie::new_tipo(&self.nivel, fx, fy, fz, TipoMob::Oveja);
                    mob.e.set_pos(fx, fy, fz);
                    // Mob.footSize = 0.5 en 0.28-0.30.
                    mob.e.foot_size = 0.5;
                    mob.invulnerable_max = 20;
                    mob.creativo = true;
                    if self.nivel.cajas(&mob.e.bb).is_empty() && !self.nivel.liquido(&mob.e.bb) {
                        self.zombis.push(mob);
                    }
                }
            }
        }
    }

    fn sembrar_inicial_ovejas(&mut self) {
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 800) as i32;
        self.spawn_ovejas(n, false);
    }

    fn intentar_spawn_ovejas(&mut self) {
        if std::env::var_os("RD_SMOKE_SIN_ZOMBIS").is_some() {
            return;
        }
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 64 / 64 / 64) as i32;
        // El jar consume nextInt(100) antes de mirar el tope.
        let tirada = self.nivel.random.next_int(100);
        if n > 0 && tirada < n && self.zombis.len() < (n * 20) as usize {
            self.spawn_ovejas(n, true);
        }
    }

    /// d/c.b(Level): width*height*depth/800 intentos al crear el nivel.
    fn sembrar_inicial_030(&mut self) {
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 800) as i32;
        self.spawn_030(n, false);
    }

    /// d/c.e(): cada tick, 16% de probabilidad con el volumen actual y tope de
    /// 20 mobs por unidad de densidad (320 en el mundo de 256x256x64).
    fn intentar_spawn_030(&mut self) {
        // El arnes de capturas deja la escena quieta si se le pide.
        if std::env::var_os("RD_SMOKE_SIN_ZOMBIS").is_some() {
            return;
        }
        let n = (self.nivel.ancho * self.nivel.alto * self.nivel.fondo / 64 / 64 / 64) as i32;
        // El jar consume nextInt(100) antes de mirar el tope.
        let tirada = self.nivel.random.next_int(100);
        if n > 0 && tirada < n && self.zombis.len() < (n * 20) as usize {
            self.spawn_030(n, true);
        }
    }

    /// Flechas (item/Arrow.java): danan a la primera entidad que tocan y las
    /// clavadas del jugador se recogen al pasar por encima. Extraido del tick
    /// para poder probar el vuelo y el dano sin el bucle de ventana.
    fn resolver_flechas(&mut self) {
        // Flechas (item/Arrow.java): danan a la primera entidad que tocan
        // y las clavadas del jugador se recogen al pasar por encima.
        if es_supervivencia(self.version) {
            let mut k = 0;
            while k < self.particulas.len() {
                if !self.particulas[k].es_flecha || self.particulas[k].borrada {
                    k += 1;
                    continue;
                }
                let (fx, fy, fz, ox, oy, oz) = {
                    let p = &self.particulas[k];
                    (p.x, p.y, p.z, p.xo, p.yo, p.zo)
                };
                let (dano, de_jugador, dueno, clavada, tiempo) = {
                    let p = &self.particulas[k];
                    (p.dano, p.de_jugador, p.dueno, p.clavada, p.tiempo())
                };
                let caja = barrido(ox, oy, oz, fx, fy, fz);
                // Arrow.playerTouch: solo las del jugador, ya clavadas.
                if clavada
                    && de_jugador
                    && !self.muerto
                    && self.flechas < 99
                    && self.jugador.bb.intersects(&caja)
                {
                    self.flechas += 1;
                    self.particulas[k].borrada = true;
                    k += 1;
                    continue;
                }
                if clavada {
                    k += 1;
                    continue;
                }
                // Primer mob al que toca; Arrow ignora a su dueno durante
                // los 5 primeros ticks.
                let mut golpeado = None;
                for (j, z) in self.zombis.iter().enumerate() {
                    if z.salud <= 0 || (dueno == Some(z.id) && tiempo <= 5) {
                        continue;
                    }
                    if z.e.bb.intersects(&caja) {
                        golpeado = Some(j);
                        break;
                    }
                }
                if let Some(j) = golpeado {
                    let (zx, zy) = (self.zombis[j].e.x, self.zombis[j].e.y);
                    // hurt(flecha, damage): BasicAttackAI apunta al dueno.
                    self.zombis[j].hurt(dano, Some((fx - zx, fy - zy)));
                    let tipo_vic = self.zombis[j].tipo;
                    if !matches!(tipo_vic, TipoMob::Cerdo | TipoMob::Oveja) {
                        match dueno {
                            Some(id) => {
                                let tipo_at = self
                                    .zombis
                                    .iter()
                                    .find(|o| o.id == id)
                                    .map(|o| o.tipo);
                                if tipo_at != Some(tipo_vic) {
                                    self.zombis[j].atacando = true;
                                    self.zombis[j].objetivo = Some(id);
                                }
                            }
                            None => {
                                if !matches!(tipo_vic, TipoMob::Cerdo | TipoMob::Oveja) {
                                    self.zombis[j].atacando = true;
                                    self.zombis[j].objetivo = None;
                                }
                            }
                        }
                    }
                    if self.zombis[j].salud <= 0 {
                        // Arrow.awardKillScore se lo pasa a su dueno.
                        self.matar_mob(
                            j,
                            if dueno.is_some() {
                                Asesino::Mob
                            } else {
                                Asesino::Jugador
                            },
                        );
                    }
                    self.particulas[k].borrada = true;
                    k += 1;
                    continue;
                }
                // El jugador (Player.isShootable): le da cualquier flecha
                // menos la suya propia en los 5 primeros ticks.
                if !self.muerto
                    && !(de_jugador && tiempo <= 5)
                    && self.jugador.bb.intersects(&caja)
                {
                    self.dano_jugador_desde(dano, Some((fx, fy)));
                    self.particulas[k].borrada = true;
                }
                k += 1;
            }
        }
    }

    fn disparar_jugador(&mut self) {
        if self.muerto {
            return;
        }
        if self.flechas <= 0 {
            self.chat("No te quedan flechas. Los esqueletos sueltan 4-9.".to_string());
            return;
        }
        let cam = self.jugador.camara(1.0);
        let yaw = self.jugador.y_rot.to_radians();
        let pitch = self.jugador.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let d = [sy * cp, -cy * cp, sp];
        self.flechas -= 1;
        // Arrow del jugador: velocidad 1.2 y daño 7 (Arrow.java).
        self.particulas.push(Particula::nueva_flecha(
            cam[0] + d[0] * 0.6,
            cam[1] + d[1] * 0.6,
            cam[2] + d[2] * 0.6,
            d[0] * 1.2,
            d[1] * 1.2,
            d[2] * 1.2,
            true,
            None,
            1.2,
            7,
        ));
    }

    /// Skeleton.shootArrow: flecha desde `this.y` (los pies + 1.62) hacia
    /// `yRot + 180 +- 22.5` con inclinacion `xRot - (rnd*45 - 10)` y velocidad
    /// 1.0. El constructor de Arrow invierte el signo de yRot, asi que el port
    /// pasa (sin, cos) del giro ya con el signo bueno.
    fn disparar_mob(&mut self, i: usize) {
        if i >= self.zombis.len() {
            return;
        }
        let (mx, my, mz) = (
            self.zombis[i].e.x,
            self.zombis[i].e.y,
            self.zombis[i].e.z + self.zombis[i].altura_jar(),
        );
        let id = self.zombis[i].id;
        // yRot + 180 en el jar equivale a la direccion `rot - delta` del port.
        let giro = self.zombis[i].rot - (randf() * 45.0 - 22.5).to_radians();
        let incl = self.zombis[i].x_rot - (randf() * 45.0 - 10.0);
        let (sy, cy) = giro.sin_cos();
        let (sp, cp) = incl.to_radians().sin_cos();
        self.particulas.push(Particula::nueva_flecha(
            mx,
            my,
            mz,
            sy * cp,
            cy * cp,
            -sp,
            false,
            Some(id),
            1.0,
            3,
        ));
    }

    /// Devuelve el mob mas cercano que corta el rayo de la mirada (sin contar
    /// bloques: el llamante compara con el raycast del mundo).
    fn mob_apuntado(&self) -> Option<usize> {
        let cam = self.jugador.camara(1.0);
        let yaw = self.jugador.y_rot.to_radians();
        let pitch = self.jugador.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let d = [sy * cp, -cy * cp, sp];
        // 0.25: no se puede pegar a un mob detras de una pared. El primer
        // bloque del rayo marca la distancia maxima util.
        let pared_t = self
            .raycast(cam)
            .map(|((bx, by, bz), _)| {
                let dx = bx as f32 + 0.5 - cam[0];
                let dy = by as f32 + 0.5 - cam[1];
                let dz = bz as f32 + 0.5 - cam[2];
                (dx * d[0] + dy * d[1] + dz * d[2]).max(0.0)
            })
            .unwrap_or(f32::INFINITY);
        let mut mejor: Option<(usize, f32)> = None;
        for (i, z) in self.zombis.iter().enumerate() {
            let dx = z.e.x - cam[0];
            let dy = z.e.y - cam[1];
            let dz = z.e.z + 0.9 - cam[2];
            let t = dx * d[0] + dy * d[1] + dz * d[2];
            if t < 0.0 || t > 4.5 || t > pared_t - 0.05 {
                continue;
            }
            let px = dx - d[0] * t;
            let py = dy - d[1] * t;
            let pz = dz - d[2] * t;
            let dist2 = px * px + py * py + pz * pz;
            if dist2 < 0.8 * 0.8 && mejor.map_or(true, |(_, bt)| t < bt) {
                mejor = Some((i, t));
            }
        }
        mejor.map(|(i, _)| i)
    }

    /// TNT encendida mas cercana que corta el rayo de la mirada.
    fn tnt_apuntada(&self, a: f32) -> Option<usize> {
        let cam = self.jugador.camara(a);
        let yaw = self.jugador.y_rot.to_radians();
        let pitch = self.jugador.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let dir = [sy * cp, -cy * cp, sp];
        let alcance = 4.0f32;
        let fin = [
            cam[0] + dir[0] * alcance,
            cam[1] + dir[1] * alcance,
            cam[2] + dir[2] * alcance,
        ];
        let mut mejor: Option<(usize, f32)> = None;
        for (i, t) in self.tnts.iter().enumerate() {
            if t.borrado {
                continue;
            }
            if let Some(d) = clip_a_caja(cam, fin, t.caja()) {
                if mejor.map_or(true, |(_, m)| d < m) {
                    mejor = Some((i, d));
                }
            }
        }
        mejor.map(|(i, _)| i)
    }

    /// 0.30-s: golpear una TNT encendida la desactiva y suelta un item de TNT
    /// (PrimedTnt.hurt cuando la golpea un Player).
    fn tnt_recoger_apuntada(&mut self, a: f32) -> bool {
        let Some(i) = self.tnt_apuntada(a) else {
            return false;
        };
        if i >= self.tnts.len() {
            return false;
        }
        let t = self.tnts.remove(i);
        self.items.push(Item::nuevo(
            t.x,
            t.y,
            t.z,
            tiles::TNT,
            tiles::textura_item(tiles::TNT),
        ));
        true
    }

    fn golpear_mob(&mut self, i: usize) {
        if i >= self.zombis.len() {
            return;
        }
        // Sheep.hurt: el primer golpe del jugador solo esquila; suelta 1-3
        // unidades de lana y no hace dano ni empuje.
        if self.zombis[i].tipo == TipoMob::Oveja && self.zombis[i].has_fur {
            self.zombis[i].has_fur = false;
            let n = (randf() * 3.0 + 1.0) as i32;
            let (zx, zy, zz) = (
                self.zombis[i].e.x,
                self.zombis[i].e.y,
                self.zombis[i].e.z + self.zombis[i].altura_jar(),
            );
            let tex = tiles::textura_item(tiles::TELA_BLANCA);
            for _ in 0..n {
                self.items.push(Item::nuevo(
                    zx,
                    zy,
                    zz,
                    tiles::TELA_BLANCA,
                    tex,
                ));
            }
            return;
        }
        // Mob.hurt: 4 de daño del jugador, invulnerabilidad de 30 ticks y
        // empuje alejando al mob (misma direccion que usa para mirarle).
        let (dx, dy) = (
            self.jugador.x - self.zombis[i].e.x,
            self.jugador.y - self.zombis[i].e.y,
        );
        self.zombis[i].hurt(4, Some((dx, dy)));
        // BasicAttackAI.hurt: el jugador pasa a ser el objetivo. El cerdo y
        // la oveja usan BasicAI, que no fija attackTarget: no persiguen.
        if !matches!(self.zombis[i].tipo, TipoMob::Cerdo | TipoMob::Oveja) {
            self.zombis[i].atacando = true;
            self.zombis[i].objetivo = None;
        }
        self.zombis[i].golpe_t = 0.4;
        self.zombis[i].rot = dx.atan2(dy);
        if self.zombis[i].salud <= 0 {
            // Mob.hurt -> die(entity): el asesino es el jugador.
            self.matar_mob(i, Asesino::Jugador);
        }
    }

    /// Mob.die del jar: solo el premio; el mob sigue 20 ticks tendido y es
    /// `before_remove` el que explota o suelta flechas.
    fn matar_mob(&mut self, i: usize, asesino: Asesino) {
        if i >= self.zombis.len() || self.zombis[i].premiado {
            return;
        }
        let tipo = self.zombis[i].tipo;
        // Zombie/Pig/Creeper.die: `entity.awardKillScore(this, n)` y
        // `Player.awardKillScore` es el unico que suma.
        if matches!(asesino, Asesino::Jugador) {
            // 0.27 cambio la tabla: 80 zombi, 120 esqueleto, 200 creeper y
            // 105 arana (Minecraft Wiki, 0.27 SURVIVAL TEST). En 0.24/0.25
            // valian 100/100/250 y la arana aun no existia.
            let vieja = (100, 100, 250, 105);
            let nueva = (80, 120, 200, 105);
            let (zombi, esqueleto, creeper, arana) =
                if es_027_o_030_s(self.version) {
                    nueva
                } else {
                    vieja
                };
            self.puntuacion += match tipo {
                TipoMob::Zombi => zombi,
                TipoMob::Esqueleto => esqueleto,
                TipoMob::Creeper => creeper,
                TipoMob::Cerdo => 10,
                // Spider.deathScore = 105.
                TipoMob::Arana => arana,
                // Sheep.die: awardKillScore(this, 10).
                TipoMob::Oveja => 10,
                TipoMob::Jugador => 0,
            };
        }
        // Pig.die solo suelta setas desde 0.25; en 0.24_03 moria sin drop.
        if matches!(tipo, TipoMob::Cerdo | TipoMob::Oveja)
            && !(tipo == TipoMob::Cerdo && es_024(self.version))
        {
            // Pig.die y Sheep.die sueltan 1-3 setas marrones
            // ((int)(Math.random() + Math.random() + 1.0)).
            let n = (randf() + randf() + 1.0) as i32;
            // El jar usa `this.y` (pies + heightOffset), no los pies.
            let (zx, zy, zz) = (
                self.zombis[i].e.x,
                self.zombis[i].e.y,
                self.zombis[i].e.z + self.zombis[i].altura_jar(),
            );
            let tex = tiles::textura_item(tiles::CHAMPINON_MARRON);
            for _ in 0..n {
                self.items.push(Item::nuevo(zx, zy, zz, tiles::CHAMPINON_MARRON, tex));
            }
        }
        self.zombis[i].premiado = true;
        self.zombis[i].salud = 0;
    }

    /// AI.beforeRemove: Creeper$1 explota (radio 4) y Skeleton$1 suelta 4-9
    /// flechas al azar con velocidad 0.4.
    fn before_remove(&mut self, i: usize) {
        if i >= self.zombis.len() {
            return;
        }
        let tipo = self.zombis[i].tipo;
        let (mx, my, mz) = (self.zombis[i].e.x, self.zombis[i].e.y, self.zombis[i].e.z);
        let centro = mz + self.zombis[i].altura_jar();
        // 0.24 tiene la explosion del creeper (mob/a) pero no las flechas
        // del esqueleto; Skeleton$1 nace en 0.25.
        match tipo {
            TipoMob::Creeper => {
                self.explotar(mx, my, centro);
                // Creeper$1.beforeRemove: Level.explode no suelta particulas,
                // asi que el jar anade aparte 500 TerrainParticle con el tile
                // de hojas (a.v) en la posicion del mob. Cada una sale en
                // `pos + gaussiana * radio / 4` y con velocidad `g / |g|^2`;
                // la gravedad es `Tile.ak * 0.04` (hojas: 0.4 -> 0.016).
                let tex = tiles::textura_particula(tiles::HOJAS);
                for _ in 0..500 {
                    let gx = rand_gauss() * 4.0 / 4.0;
                    let gy = rand_gauss() * 4.0 / 4.0;
                    let gz = rand_gauss() * 4.0 / 4.0;
                    let l = (gx * gx + gy * gy + gz * gz).sqrt().max(1e-4);
                    self.particulas.push(Particula::nueva_terreno(
                        mx + gx,
                        my + gy,
                        mz + gz,
                        gx / l / l,
                        gy / l / l,
                        gz / l / l,
                        tex,
                        0.016,
                    ));
                }
            }
            TipoMob::Esqueleto if !es_024(self.version) => {
                let n = ((randf() + randf()) * 3.0 + 4.0) as i32;
                // Skeleton.access$000 crea las flechas en el mundo; el jugador
                // las recoge al clavarse (Arrow.playerTouch), no van directas
                // al inventario.
                for _ in 0..n.min(40) {
                    let giro = randf() * 360.0;
                    let incl = -randf() * 60.0;
                    let (sy, cy) = giro.to_radians().sin_cos();
                    let (sp, cp) = incl.to_radians().sin_cos();
                    self.particulas.push(Particula::nueva_flecha(
                        mx,
                        my,
                        // Skeleton: x, y - 0.2, z. `y` es pies + 1.62 (1.8
                        // de alto en el jar), asi que salen a pies + 1.42.
                        centro - 0.2,
                        sy * cp * 0.4,
                        cy * cp * 0.4,
                        -sp * 0.4,
                        true,
                        None,
                        0.4,
                        7,
                    ));
                }
            }
            _ => {}
        }
    }

    /// Level.explode del jar: radio 4, bloques cuyo centro cae dentro de la
    /// esfera (con drop 0.3), daño (1 - d/4)*15 + 1 y 500 particulas.
    /// LevelRenderer.d(float) de 0.27: dos quads verticales cruzados por cada
    /// columna del anillo 11x11. La UV vertical avanza con la altura y con el
    /// contador de ticks; el alfa cae con la distancia al jugador.
    fn vertices_lluvia(&self, a: f32, out: &mut Vec<Vertex>) {
        if !hay_lluvia(self.version) || !self.lluvia {
            return;
        }
        let px = self.jugador.x.floor() as i32;
        let py = self.jugador.y.floor() as i32;
        let pz = self.jugador.z.floor() as i32;
        for j in px - 5..=px + 5 {
            for i2 in py - 5..=py + 5 {
                let alto = self.nivel.get_highest_tile(j, i2);
                let z0 = (pz - 5).max(alto);
                let z1 = (pz + 5).max(alto);
                if z0 == z1 {
                    continue;
                }
                let anim = (((self.ticks + j * 3121 + i2 * 418711) % 32) as f32 + a) / 32.0;
                let dx = j as f32 + 0.5 - self.jugador.x;
                let dy = i2 as f32 + 0.5 - self.jugador.y;
                let d = (dx * dx + dy * dy).sqrt() / 5.0;
                let alfa = ((1.0 - d * d) * 0.7).max(0.0);
                let v0 = z0 as f32 * 2.0 / 8.0 + anim * 2.0;
                let v1 = z1 as f32 * 2.0 / 8.0 + anim * 2.0;
                let quads = [
                    [
                        [j, i2, z0],
                        [j + 1, i2 + 1, z0],
                        [j + 1, i2 + 1, z1],
                        [j, i2, z1],
                    ],
                    [
                        [j, i2 + 1, z0],
                        [j + 1, i2, z0],
                        [j + 1, i2, z1],
                        [j, i2 + 1, z1],
                    ],
                ];
                for q in quads {
                    for (k, p) in q.iter().enumerate() {
                        let u = if k == 1 || k == 2 { 2.0 } else { 0.0 };
                        let v = if k >= 2 { v1 } else { v0 };
                        out.push(Vertex {
                            // El motor usa [x, alto, fondo], no [x, fondo, alto].
                            pos: [p[0] as f32, p[2] as f32, p[1] as f32],
                            uv: [u, v],
                            shade: alfa,
                        });
                    }
                }
            }
        }
    }

    /// LevelRenderer.H + l.java: cada tick de lluvia lanza 50 WaterDropParticle
    /// en x/z +-4 y solo si la superficie de esa columna esta a +-4 de la
    /// altura del jugador.
    fn tick_lluvia(&mut self) {
        if !hay_lluvia(self.version) || !self.lluvia {
            return;
        }
        let px = self.jugador.x as i32;
        let py = self.jugador.y as i32;
        let pz = self.jugador.z as i32;
        for _ in 0..50 {
            let x = px + (randf() * 9.0) as i32 - 4;
            let y = py + (randf() * 9.0) as i32 - 4;
            let alto = self.nivel.get_highest_tile(x, y);
            if alto > pz + 4 || alto < pz - 4 {
                continue;
            }
            self.particulas.push(Particula::nueva_agua(
                x as f32 + randf(),
                y as f32 + randf(),
                alto as f32 + 0.1,
            ));
        }
    }

    /// `Tile.a(Level,x,y,z,prob)` de 0.30-s: por cada unidad de `f()` se tira
    /// una probabilidad `prob` y, si sale, suelta `g()` en un punto al azar del
    /// bloque. El tronco suelta 3-5 tablones, las hojas 1 arbusto al 10 %, la
    /// TNT nada y el resto su propio id (el cesped, tierra). Lo comparten
    /// romper a mano (prob 1.0) y la explosion (prob 0.3).
    fn soltar_drop(&mut self, id: u8, x: i32, y: i32, z: i32, prob: f32) {
        // El agua y la lava nunca sueltan item al romperse/absorberse.
        if matches!(id, tiles::AGUA | tiles::LAVA) {
            return;
        }
        let drop = match id {
            // 0.24/0.25: la piedra suelta piedra. 0.27+/0.30-s: adoquin.
            tiles::PIEDRA if es_027_o_030_s(self.version) => tiles::LADRILLO,
            tiles::CESPED => tiles::TIERRA,
            tiles::TRONCO => tiles::MADERA,
            tiles::HOJAS => tiles::ARBUSTO,
            tiles::LOSA if es_027_o_030_s(self.version) => tiles::LOSA_MITAD,
            tiles::MENA_ORO if es_030_s(self.version) => tiles::ORO,
            tiles::MENA_HIERRO if es_030_s(self.version) => tiles::HIERRO,
            tiles::MENA_CARBON if es_030_s(self.version) => tiles::LOSA_MITAD,
            _ => id,
        };
        let cuantos = match id {
            tiles::TRONCO => self.nivel.random.next_int(3) as u8 + 3,
            tiles::HOJAS => {
                let uno = if es_024(self.version) { 6 } else { 10 };
                if self.nivel.random.next_int(uno) == 0 {
                    1
                } else {
                    0
                }
            }
            tiles::TNT => 0,
            tiles::LIBROS if es_027_o_030_s(self.version) => 0,
            tiles::MENA_ORO | tiles::MENA_HIERRO | tiles::MENA_CARBON
                if es_030_s(self.version) =>
            {
                self.nivel.random.next_int(3) as u8 + 1
            }
            _ => 1,
        };
        for _ in 0..cuantos {
            if randf() > prob {
                continue;
            }
            let (ix, iy, iz) = (
                x as f32 + randf() * 0.7 + 0.15,
                y as f32 + randf() * 0.7 + 0.15,
                z as f32 + randf() * 0.7 + 0.15,
            );
            let tex = tiles::textura_item(drop);
            self.items.push(Item::nuevo(ix, iy, iz, drop, tex));
        }
    }

    fn explotar(&mut self, x: f32, y: f32, z: f32) {
        let r = 4.0f32;
        let (x0, x1) = ((x - r - 1.0) as i32, (x + r + 1.0) as i32);
        let (y0, y1) = ((y - r - 1.0) as i32, (y + r + 1.0) as i32);
        let (z0, z1) = ((z - r - 1.0) as i32, (z + r + 1.0) as i32);
        for bx in x0..x1 {
            for by in (y0..y1).rev() {
                for bz in z0..z1 {
                    // Level.explode descarta las celdas fuera del mundo antes
                    // de mirar el tile (getTile fuera de rango devuelve aire).
                    if bx < 0
                        || by < 0
                        || bz < 0
                        || bx as usize >= self.nivel.ancho
                        || by as usize >= self.nivel.alto
                        || bz as usize >= self.nivel.fondo
                    {
                        continue;
                    }
                    let dx = bx as f32 + 0.5 - x;
                    let dy = by as f32 + 0.5 - y;
                    let dz = bz as f32 + 0.5 - z;
                    if dx * dx + dy * dy + dz * dz >= r * r {
                        continue;
                    }
                    let id = self.nivel.get(bx, by, bz);
                    if !tiles::rompible_por_explosion(id) {
                        continue;
                    }
                    // 0.27/0.30-s: Level.explode llama a Tile.f de cada bloque
                    // roto y la TNT crea otra PrimedTnt. En 0.30-s la mecha es
                    // nextInt(10)+5; en creativo no se encadena.
                    if id == tiles::TNT {
                        if self.nivel.set(bx, by, bz, tiles::AIRE) {
                            self.red_bloque((bx, by, bz), tiles::AIRE);
                        }
                        if !es_tardia(self.version) {
                            let mecha = if es_030_s(self.version) {
                                self.nivel.random.next_int(10) + 5
                            } else {
                                crate::legacy::tnt::MECHA
                            };
                            self.tnts.push(Tnt::new_con_mecha(
                                bx as f32 + 0.5,
                                by as f32 + 0.5,
                                bz as f32 + 0.5,
                                mecha,
                            ));
                        }
                        continue;
                    }
                    // Level.explode: `Tile.a(this, x, y, z, 0.3f)` y despues
                    // setTile(0). El drop sigue g()/f() (tablones, arbustos...)
                    // y en creativo Tile.a no suelta nada.
                    let quitado = self.nivel.set(bx, by, bz, tiles::AIRE);
                    if quitado {
                        self.red_bloque((bx, by, bz), tiles::AIRE);
                        if !es_tardia(self.version) {
                            self.soltar_drop(id, bx, by, bz, 0.3);
                        }
                    }
                }
            }
        }
        let (px, py, pz) = (self.jugador.x, self.jugador.y, self.jugador.z);
        let d = ((px - x).powi(2) + (py - y).powi(2) + (pz - z).powi(2)).sqrt();
        if d / r <= 1.0 {
            let dano = ((1.0 - d / r) * 15.0 + 1.0) as i32;
            self.dano_jugador_desde(dano, Some((x, y)));
        }
        // Los mobs dentro del radio tambien reciben el golpe (findEntities).
        let n = self.zombis.len();
        for j in 0..n {
            let (zx, zy, zz) = (self.zombis[j].e.x, self.zombis[j].e.y, self.zombis[j].e.z);
            let dm = ((zx - x).powi(2) + (zy - y).powi(2) + (zz - z).powi(2)).sqrt();
            if dm / r <= 1.0 {
                self.zombis[j]
                    .hurt(((1.0 - dm / r) * 15.0 + 1.0) as i32, Some((x, y)));
            }
        }
        // El jar no crea particulas en Level.explode: las 100 de la TNT salen
        // en PrimedTnt.tick y las 500 de hojas en el creeper.
    }

    /// Inventory.removeResource: resta una unidad de la casilla del bloque y
    /// la deja vacia al llegar a cero. Sin unidades devuelve false.
    fn inv_quitar(&mut self, id: u8) -> bool {
        let Some(i) = self.inv_slot(id) else {
            return false;
        };
        self.inv_count[i] -= 1;
        if self.inv_count[i] <= 0 {
            self.inv_count[i] = 0;
            self.inv_slots[i] = -1;
        }
        // `bloques` es el espejo que usan la HUD vieja y los tests: se mantiene
        // a la par del inventario de 0.24/0.25.
        self.bloques[id as usize] = self.bloques[id as usize].saturating_sub(1);
        self.sincronizar_barra();
        true
    }

    /// Volumen y tono de colocar un bloque: mismo SoundType del jar que al
    /// romper, con `(getVolume()+1)/2` y `getPitch()*0.8`.
    fn sonar_colocar(&mut self, id: u8) {
        if !self.sonido || !(es_tardia(self.version) || es_030_s(self.version)) {
            return;
        }
        let (tipo, vol, tono) = tiles::sonido(id);
        if tipo.is_empty() {
            return;
        }
        let v = (tiles::volumen_soundtype(vol, randf()) + 1.0) / 2.0;
        let p = tiles::tono_soundtype(tono, randf()) * 0.8;
        self.audio.tocar_con(&format!("step.{tipo}"), v, p);
    }

    /// Coloca el bloque elegido. La esponja de 0.0.19a chupa el agua de un
    /// cubo de 5x5x5 y desaparece; si no hay agua, se queda puesta.
    fn colocar(&mut self, x: i32, y: i32, z: i32) -> bool {
        let id = self.pintura;
        if id == tiles::AIRE {
            return false;
        }
        // 0.24-0.30-s: la comprobacion va antes de tocar el inventario, como el
        // `if (!player.bb.intersects(caja) && isFree(caja))` del jar. Asi un
        // clic contra una esquina o dentro del cuerpo no gasta nada.
        if (es_supervivencia(self.version) || es_tardia(self.version) || es_030_s(self.version))
            && !self.colocacion_valida(x, y, z)
        {
            return false;
        }
        // 0.24/0.25: SurvivalMode.a(int) saca el bloque del inventario antes de
        // tocar el nivel (l.java:941) y sin unidades no se coloca nada. La
        // barra lee inv_slots/inv_count, no el contador global de `bloques`.
        if es_supervivencia(self.version) && !self.inv_quitar(id) {
            self.chat(format!("No tienes {}.", tiles::nombre(id)));
            return false;
        }
        if id == tiles::ESPONJA {
            let mut antes = Vec::with_capacity(125);
            let mut agua = 0usize;
            for dx in -2..=2 {
                for dy in -2..=2 {
                    for dz in -2..=2 {
                        let (bx, by, bz) = (x + dx, y + dy, z + dz);
                        let id0 = self.nivel.get(bx, by, bz);
                        if id0 == tiles::AGUA && (dx, dy, dz) != (0, 0, 0) {
                            agua += 1;
                        }
                        antes.push((bx, by, bz, id0));
                    }
                }
            }
            // Nivel.set llama al absorber de la esponja al colocarla: chupa el
            // agua del cubo 5x5x5 y la esponja se queda puesta.
            if !self.nivel.set(x, y, z, id) {
                return false;
            }
            for (bx, by, bz, id0) in antes {
                let id1 = self.nivel.get(bx, by, bz);
                if id1 != id0 {
                    self.red_bloque((bx, by, bz), id1);
                }
            }
            self.red_bloque((x, y, z), id);
            self.sonar_colocar(id);
            if agua > 0 {
                self.chat(format!("La esponja absorbe {agua} bloques de agua."));
            }
            return true;
        }
        // 0.27: una losa de media altura sobre otra se convierte en la losa
        // doble (p.a de p.class), tanto al apuntar al aire de encima como a la
        // propia losa.
        if id == tiles::LOSA_MITAD && es_027_o_030_s(self.version) {
            if self.nivel.get(x, y, z) == tiles::LOSA_MITAD {
                if self.nivel.set(x, y, z, tiles::LOSA) {
                    self.red_bloque((x, y, z), tiles::LOSA);
                    self.sonar_colocar(tiles::LOSA_MITAD);
                }
                return true;
            }
            if self.nivel.get(x, y, z) == tiles::AIRE
                && self.nivel.get(x, y, z - 1) == tiles::LOSA_MITAD
            {
                if self.nivel.set(x, y, z - 1, tiles::LOSA) {
                    self.red_bloque((x, y, z - 1), tiles::LOSA);
                    self.sonar_colocar(tiles::LOSA_MITAD);
                }
                return true;
            }
        }
        let puesto = self.nivel.set(x, y, z, id);
        if puesto {
            self.red_bloque((x, y, z), id);
            self.sonar_colocar(id);
        }
        puesto
    }

    /// Rompe un bloque. Desde 0.0.20a el bedrock es irrompible, incluso en el
    /// modo de construccion.
    /// SurvivalMode.a(Player, int): usar el bloque elegido con el derecho.
    /// La seta marron (Tile.T) cura 5 y la roja (Tile.U) hace 3 de dano; en
    /// los dos casos se consume una unidad y no se coloca nada.
    fn usar_seleccionado(&mut self) -> bool {
        let id = self.pintura;
        let cura = match id {
            tiles::CHAMPINON_MARRON => 5,
            tiles::CHAMPINON_ROJO => -3,
            _ => return false,
        };
        if !self.inv_quitar(id) {
            return false;
        }
        if cura > 0 {
            self.salud = (self.salud + cura).min(20);
        } else {
            self.dano_jugador(-cura);
        }
        // l.java b(1): al usar el objeto la mano baja (h.c = 0).
        self.mano_c = 0.0;
        true
    }

    /// Clic con el izquierdo sobre un bloque: l.java b(0) -> SurvivalMode.a(III).
    /// En 0.24/0.25 solo se rompe al instante si el tile no tiene dureza
    /// (Tile.h() == 0); el resto empieza a picarse y avanza con el boton
    /// mantenido en `avanzar_romper`.
    fn empezar_romper(&mut self, bx: i32, by: i32, bz: i32) {
        let id = self.nivel.get(bx, by, bz);
        if !es_supervivencia(self.version) || tiles::dureza(id) == 0 {
            self.romper(bx, by, bz);
        } else if self.romper_pos != Some((bx, by, bz)) {
            // l.java: la repeticion del izquierdo llama a b(0) ->
            // SurvivalMode.a(x,y,z), que no toca el progreso del pico. Solo
            // se reinicia al apuntar a otro bloque (o al soltar).
            self.romper_pos = Some((bx, by, bz));
            self.romper_prog = 0;
        }
    }

    /// Textura del overlay de rotura. El jar guarda h = (f + parcial - 1) / g
    /// (SurvivalMode.a(float)) y dibuja la grieta 240 + (int)(h * 10) mientras
    /// h > 0.
    fn grieta_textura(prog: i32, parcial: f32, dureza: i32) -> Option<u32> {
        let p = (prog as f32 + parcial - 1.0) / dureza.max(1) as f32;
        if p > 0.0 {
            Some(240 + (p * 10.0) as u32)
        } else {
            None
        }
    }

    /// Tile.a(Level,x,y,z,cara,ParticleEngine): una particula de polvo pegada
    /// a la cara que se pica, con d = 0.1 y el resto del bloque al azar.
    fn particula_picado(&mut self, (bx, by, bz): (i32, i32, i32), n: (i32, i32, i32), tex: u32) {
        let p = particula::polvo_en_cara(bx, by, bz, n, [randf(), randf(), randf()]);
        self.particulas
            .push(particula::Particula::nueva_grieta(p[0], p[1], p[2], tex));
    }

    /// SurvivalMode.a(x,y,z,cara) por cada tick con el boton izquierdo pulsado:
    /// suma uno al progreso sobre el mismo bloque, lo rompe al llegar a
    /// dureza+1 y deja 5 ticks de espera (campo h del jar).
    fn avanzar_romper(&mut self) {
        if self.romper_espera > 0 {
            self.romper_espera -= 1;
            return;
        }
        let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(1.0)) else {
            // El jar llama a SurvivalMode.a() cada tick en que no hay bloque
            // apuntado: f y la espera vuelven a cero.
            self.romper_pos = None;
            self.romper_prog = 0;
            self.romper_espera = 0;
            return;
        };
        if self.romper_pos != Some((bx, by, bz)) {
            self.romper_prog = 0;
            self.romper_pos = Some((bx, by, bz));
            return;
        }
        let id = self.nivel.get(bx, by, bz);
        if id == tiles::AIRE {
            return;
        }
        // Tile.a(Level,x,y,z,cara,particles): el polvo de cada tick de picado.
        self.particula_picado((bx, by, bz), normal, tiles::textura_particula(id));
        self.romper_prog += 1;
        if self.romper_prog == tiles::dureza(id) + 1 {
            self.romper(bx, by, bz);
            self.romper_prog = 0;
            self.romper_espera = 5;
        }
    }

    fn romper(&mut self, x: i32, y: i32, z: i32) -> bool {
        let id = self.nivel.get(x, y, z);
        // 0.24/0.25: el agua y la lava no se rompen.
        if id == tiles::AGUA || id == tiles::LAVA {
            return false;
        }
        // 0.27: golpear la TNT la enciende (Tile.destroy de j.class crea un
        // PrimedTnt en el centro) y el bloque desaparece sin soltar nada.
        if es_027_o_030_s(self.version) && id == tiles::TNT {
            if self.nivel.set(x, y, z, tiles::AIRE) {
                self.red_bloque((x, y, z), tiles::AIRE);
            }
            self.tnts.push(Tnt::new(
                x as f32 + 0.5,
                y as f32 + 0.5,
                z as f32 + 0.5,
            ));
            return true;
        }
        if (es_020a(self.version) || es_supervivencia(self.version) || es_tardia(self.version))
            && id == tiles::BEDROCK
        {
            self.chat("El bedrock es irrompible desde 0.0.20a.".to_string());
            return false;
        }
        if self.nivel.set(x, y, z, tiles::AIRE) {
            self.red_bloque((x, y, z), tiles::AIRE);
            // 0.24/0.25 no emite particulas al romper: Tile.a(Level,x,y,z,
            // ParticleEngine) y su variante de caras no tienen llamadores en el
            // jar; solo la explosion del creeper crea particulas. Las builds
            // anteriores conservan las 64 de siempre.
            // RubyDung rd-160052, rd-20090515 y rd-161348 ya traen
            // ParticleEngine y Tile.destroy suelta sus 4x4x4 = 64 particulas
            // (las de rd-132211/rd-132328 son otra pareja de ejecutables, que no
            // pasan por aqui).
            if !es_supervivencia(self.version) {
                particula::destruir(tiles::textura_particula(id), x, y, z, &mut self.particulas);
            }
            // d/b.b(x,y,z) de 0.28-0.30: al romper suena "step." + SoundType,
            // con volumen (v+1)/2 y tono p*0.8. El port solo tiene nombre, asi
            // que suena con el volumen/tono por defecto del paso.
            if es_tardia(self.version) || es_030_s(self.version) {
                let (tipo, vol, tono) = tiles::sonido(id);
                if !tipo.is_empty() {
                    // GameMode.b: (getVolume()+1)/2 y getPitch()*0.8.
                    let v = (tiles::volumen_soundtype(vol, randf()) + 1.0) / 2.0;
                    let p = tiles::tono_soundtype(tono, randf()) * 0.8;
                    self.audio.tocar_con(&format!("step.{tipo}"), v, p);
                }
            }
            if es_supervivencia(self.version) && id != tiles::AIRE {
                // a(Level,x,y,z,1.0f): mismas reglas g()/f() que la explosion.
                self.soltar_drop(id, x, y, z, 1.0);
            }
            true
        } else {
            false
        }
    }

    fn abrir_inventario(&mut self) {
        self.inventario_abierto = true;
        if let Some(w) = self.window.clone() {
            let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
            w.set_cursor_visible(true);
        }
        self.grabbed = false;
    }

    fn cerrar_inventario(&mut self) {
        self.inventario_abierto = false;
        if let Some(w) = self.window.clone() {
            if w.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
                w.set_cursor_visible(false);
                self.grabbed = true;
            }
        }
    }

    /// Elige la casilla del inventario y la copia a la barra rapida. Es lo que
    /// hace 0.0.20a: el inventario no es un cajon aparte, cambia el bloque de
    /// la casilla activa.
    fn abrir_pausa(&mut self) {
        self.pausa = true;
        self.pausa_sel = 0;
        self.pausa_pagina = 0;
        self.aviso_pausa = None;
        // l.java: al abrir una pantalla deja de repetir el clic (P = M+10000).
        self.mouse_repeat = None;
        self.repeat_ticks = 0;
        if let Some(w) = self.window.clone() {
            let _ = w.set_cursor_grab(winit::window::CursorGrabMode::None);
            w.set_cursor_visible(true);
        }
        self.grabbed = false;
    }

    fn cerrar_pausa(&mut self) {
        self.pausa = false;
        self.pausa_pagina = 0;
        self.pausa_sel = 0;
        // c/r.java: al cancelar "Generate new level" estando muerto se vuelve
        // a la pantalla de muerte, con el raton libre como en el jar; capturarlo
        // ahi dejaba el cursor invisible sobre el menu de muerte.
        if self.input_muerto() {
            self.grabbed = false;
            return;
        }
        if let Some(w) = self.window.clone() {
            if w.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
                w.set_cursor_visible(false);
                self.grabbed = true;
            }
        }
    }

    /// Ancho de un texto del HUD con la fuente real: los botones del jar van
    /// centrados en su caja con la anchura medida, no con 6 px por letra.
    fn ancho_hud(&self, texto: &str) -> f32 {
        self.renderer
            .as_ref()
            .map(|r| r.ancho_texto_gui(texto))
            .unwrap_or(texto.chars().count() as f32 * 6.0)
    }

    /// Tamano de la GUI del jar: alto 240 y ancho proporcional
    /// (`l.java`: b = ancho*240/alto, c = 240).
    fn tamano_gui(&self) -> (f32, f32) {
        match &self.renderer {
            Some(r) => {
                let w = r.config.width.max(1) as f32;
                let h = r.config.height.max(1) as f32;
                (w * 240.0 / h, 240.0)
            }
            None => (320.0, 240.0),
        }
    }

    /// Cursor en coordenadas de la GUI (el raton del jar se mide igual).
    fn raton_gui(&self) -> (f32, f32) {
        match &self.renderer {
            Some(r) => {
                let h = r.config.height.max(1) as f32;
                (self.raton.0 * 240.0 / h, self.raton.1 * 240.0 / h)
            }
            None => (0.0, 0.0),
        }
    }

    /// Botones del menu de pausa (c/m.java): 200x20 centrados, a h/4 y luego
    /// cada 24; el de volver al juego va en h/4+120.
    fn ancho_boton_pausa(&self, i: usize) -> f32 {
        if (self.pausa_pagina == 1
            && (es_opciones_largas(self.version) || es_opciones_7(self.version))
            && i >= 2)
            || (self.pausa_pagina == 3 && i < 10)
        {
            150.0
        } else {
            200.0
        }
    }

    fn boton_pausa_pos(&self, i: usize) -> (f32, f32) {
        let (wg, hg) = self.tamano_gui();
        // c/f.java: Small/Normal/Huge a h/4, +24 y +48, y Cancel a h/4+120.
        if self.pausa_pagina == 2 {
            let y = if i == 3 {
                hg / 4.0 + 120.0
            } else {
                hg / 4.0 + i as f32 * 24.0
            };
            return (wg / 2.0 - 100.0, y);
        }
        if self.pausa_pagina == 3 {
            // Controls: diez binds de 150x20 en dos columnas desde c/6 y Done
            // ancho abajo, como e/c.java / c/c.java.
            if i == 10 {
                return (wg / 2.0 - 100.0, hg / 6.0 + 168.0);
            }
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            return (wg / 2.0 - 155.0 + col * 160.0, hg / 6.0 + row * 24.0);
        }
        if self.pausa_pagina == 1
            && (es_opciones_largas(self.version) || es_opciones_7(self.version))
        {
            // e/f.java y c/e.java: ajustes de 150x20 en dos columnas,
            // Controls... en c/6+132 y Done en c/6+168.
            if i == 0 {
                return (wg / 2.0 - 100.0, hg / 6.0 + 168.0);
            }
            if i == 1 {
                return (wg / 2.0 - 100.0, hg / 6.0 + 132.0);
            }
            let j = i - 2;
            let col = (j % 2) as f32;
            let row = (j / 2) as f32;
            return (wg / 2.0 - 155.0 + col * 160.0, hg / 6.0 + row * 24.0);
        }
        let y = if i == 0 {
            hg / 4.0 + 120.0
        } else {
            hg / 4.0 + (i as f32 - 1.0) * 24.0
        };
        (wg / 2.0 - 100.0, y)
    }

    /// Etiquetas de los botones, copiadas del jar: c/m.java para el menu de
    /// pausa y c/k.java para su pantalla de opciones. La geometria pone el
    /// ultimo boton abajo del todo: indice 0.
    fn etiquetas_pausa(&self) -> Vec<String> {
        if self.pausa_pagina == 2 {
            // c/f.java: los tres tamanos del generador y Cancel.
            return vec![
                "Small".to_string(),
                "Normal".to_string(),
                "Huge".to_string(),
                "Cancel".to_string(),
            ];
        }
        if self.pausa_pagina == 3 {
            // e/c.java (0.28-0.30) y c/c.java (0.27): los diez binds del jar.
            // El puerto mantiene sus teclas fijas; esta pantalla reproduce el
            // listado y se cierra con Done.
            return vec![
                "Forward: W".to_string(),
                "Left: A".to_string(),
                "Back: S".to_string(),
                "Right: D".to_string(),
                "Jump: SPACE".to_string(),
                "Build: B".to_string(),
                "Chat: T".to_string(),
                "Toggle fog: F".to_string(),
                "Save location: ENTER".to_string(),
                "Load location: R".to_string(),
                "Done".to_string(),
            ];
        }
        if self.pausa_pagina == 1 && es_opciones_largas(self.version) {
            // e/f.java (0.28-0.30) y c/e.java (0.27): ocho ajustes en dos
            // columnas, Controls... y Done. El orden es el del jar.
            let distancias = ["FAR", "NORMAL", "SHORT", "TINY"];
            return vec![
                "Done".to_string(),
                "Controls...".to_string(),
                format!("Music: {}", if self.musica { "ON" } else { "OFF" }),
                format!("Sound: {}", if self.sonido { "ON" } else { "OFF" }),
                format!(
                    "Invert mouse: {}",
                    if self.invertir_y { "ON" } else { "OFF" }
                ),
                format!("Show FPS: {}", if self.show_fps { "ON" } else { "OFF" }),
                format!(
                    "Render distance: {}",
                    distancias[self.vista.min(3) as usize]
                ),
                format!(
                    "View bobbing: {}",
                    if self.bobbing { "ON" } else { "OFF" }
                ),
                format!("3d anaglyph: {}", if self.anaglifo { "ON" } else { "OFF" }),
                format!(
                    "Limit framerate: {}",
                    if self.limitar_fps { "ON" } else { "OFF" }
                ),
            ];
        }
        if self.pausa_pagina == 1 && es_opciones_7(self.version) {
            // c/e.java (0.24/0.25): siete ajustes, Controls... y Done.
            let distancias = ["FAR", "NORMAL", "SHORT", "TINY"];
            return vec![
                "Done".to_string(),
                "Controls...".to_string(),
                format!("Music: {}", if self.musica { "ON" } else { "OFF" }),
                format!("Sound: {}", if self.sonido { "ON" } else { "OFF" }),
                format!(
                    "Invert mouse: {}",
                    if self.invertir_y { "ON" } else { "OFF" }
                ),
                format!("Show FPS: {}", if self.show_fps { "ON" } else { "OFF" }),
                format!(
                    "Render distance: {}",
                    distancias[self.vista.min(3) as usize]
                ),
                format!(
                    "View bobbing: {}",
                    if self.bobbing { "ON" } else { "OFF" }
                ),
                format!("3d anaglyph: {}", if self.anaglifo { "ON" } else { "OFF" }),
            ];
        }
        if self.pausa_pagina == 1 {
            vec![
                "Done".to_string(),
                format!("Sound: {}", if self.sonido { "ON" } else { "OFF" }),
                format!(
                    "Invert mouse: {}",
                    if self.invertir_y { "ON" } else { "OFF" }
                ),
                format!(
                    "Render distance: {}",
                    if self.distancia_corta { "SHORT" } else { "FAR" }
                ),
                format!("Show FPS: {}", if self.show_fps { "ON" } else { "OFF" }),
            ]
        } else {
            vec![
                "Back to game".to_string(),
                "Options...".to_string(),
                "Generate new level...".to_string(),
                if es_024(self.version) {
                    "&7Save level..".to_string()
                } else {
                    "Save level..".to_string()
                },
                if es_opciones_largas(self.version) {
                    "Load level..".to_string()
                } else {
                    // 0.24/0.25 no guardaban un level.dat local jugable.
                    "&7Load level..".to_string()
                },
                "Save and quit".to_string(),
            ]
        }
    }

    fn boton_pausa_en(&self, mx: f32, my: f32) -> Option<usize> {
        for i in 0..self.etiquetas_pausa().len() {
            if self.pausa_boton_apagado(i) {
                continue;
            }
            let (bx, by) = self.boton_pausa_pos(i);
            let ancho = self.ancho_boton_pausa(i);
            if mx >= bx && mx < bx + ancho && my >= by && my < by + 20.0 {
                return Some(i);
            }
        }
        None
    }

    /// Geometria de los botones para el pase de GUI: (x, y, 200, 20) y estado
    /// de gui.png (1 normal, 2 con el raton encima).
    /// Botones de la pantalla de muerte (c/p.java): "Generate new level..." en
    /// h/4+72 y "Load level.." en h/4+96. Sin sesion de servidor el segundo va
    /// apagado, como en el menu de pausa.
    fn botones_muerte_hud(&self) -> Vec<([f32; 4], u8)> {
        let (mx, my) = self.raton_gui();
        let (wg, hg) = self.tamano_gui();
        // c/p.java: 0.24 solo tiene Generate; 0.25 anade Load, apagado.
        let dys: &[f32] = if es_024(self.version) {
            &[72.0]
        } else {
            &[72.0, 96.0]
        };
        dys.iter()
            .enumerate()
            .map(|(i, dy)| {
                let bx = wg / 2.0 - 100.0;
                let by = hg / 4.0 + *dy;
                let dentro = mx >= bx && mx < bx + 200.0 && my >= by && my < by + 20.0;
                let estado = if i == 1 {
                    0
                } else if dentro {
                    2
                } else {
                    1
                };
                ([bx, by, 200.0, 20.0], estado)
            })
            .collect()
    }

    /// Estado de gui.png de un boton con el cursor en (mx, my): 0 apagado,
    /// 1 normal y 2 resaltado. Se separa del raton real para poder probarlo.
    fn estado_boton_pausa(&self, i: usize, mx: f32, my: f32) -> u8 {
        let (bx, by) = self.boton_pausa_pos(i);
        let ancho = self.ancho_boton_pausa(i);
        let dentro = mx >= bx && mx < bx + ancho && my >= by && my < by + 20.0;
        if self.pausa_boton_apagado(i) {
            0
        } else if dentro {
            2
        } else {
            1
        }
    }

    fn botones_pausa_hud(&self) -> Vec<([f32; 4], u8)> {
        let (mx, my) = self.raton_gui();
        (0..self.etiquetas_pausa().len())
            .map(|i| {
                let (bx, by) = self.boton_pausa_pos(i);
                let ancho = self.ancho_boton_pausa(i);
                ([bx, by, ancho, 20.0], self.estado_boton_pausa(i, mx, my))
            })
            .collect()
    }

    /// Navegacion con flechas del menu de pausa. Salta el "Load level.."
    /// apagado (0.25 sin servidor) para que Enter no caiga en un boton muerto.
    /// F3: en las Classic de construccion oculta el HUD de depuracion; en
    /// 0.24-0.30 alterna solo la linea de fps/chunks, como showFrameRate.
    fn alternar_fps(&mut self) {
        if self.modo == Modo::Clasico
            && !es_supervivencia(self.version)
            && !es_tardia(self.version)
        {
            self.hud_visible = !self.hud_visible;
            self.actualizar_hud();
        } else {
            self.show_fps = !self.show_fps;
        }
    }

    /// La linea "N fps, N chunk updates" del jar: permanente en las Classic de
    /// construccion y encendida con F3 en 0.24-0.30.
    fn contador_visible(&self) -> bool {
        self.contador
            && if es_023a(self.version)
                || es_supervivencia(self.version)
                || es_tardia(self.version)
            {
                self.show_fps
            } else {
                self.hud_visible
            }
    }

    fn mover_pausa_sel(&mut self, delta: isize) {
        let n = self.etiquetas_pausa().len().max(1) as isize;
        for _ in 0..n {
            self.pausa_sel = ((self.pausa_sel as isize + delta + n) % n) as usize;
            if !self.pausa_boton_apagado(self.pausa_sel) {
                break;
            }
        }
    }

    /// Botones apagados del menu de pausa: Load en 0.24/0.25 y Save en 0.24.
    fn pausa_boton_apagado(&self, i: usize) -> bool {
        if self.pausa_pagina != 0 {
            return false;
        }
        (i == 4 && !es_opciones_largas(self.version)) || (i == 3 && es_024(self.version))
    }

    /// Flechas izquierda/derecha en las pantallas de dos columnas (Options y
    /// Controls de 0.27-0.30). En las listas de una columna se comportan como
    /// arriba/abajo para no dejar el cursor atrapado.
    fn mover_pausa_col(&mut self, delta: isize) {
        if self.pausa_pagina == 1
            && (es_opciones_largas(self.version) || es_opciones_7(self.version))
        {
            if self.pausa_sel >= 2 {
                let j = self.pausa_sel - 2;
                let row = j / 2;
                let col = (j % 2) as isize;
                let col = (col + delta + 2) % 2;
                self.pausa_sel = 2 + row * 2 + col as usize;
            }
            return;
        }
        if self.pausa_pagina == 3 && self.pausa_sel < 10 {
            let row = self.pausa_sel / 2;
            let col = (self.pausa_sel % 2) as isize;
            let col = (col + delta + 2) % 2;
            self.pausa_sel = row * 2 + col as usize;
            return;
        }
        self.mover_pausa_sel(delta);
    }

    fn accion_pausa(&mut self) {
        // Las Classic anteriores a Survival usan el menu de texto de 0.0.23a:
        // sus cinco lineas se activan con Enter/flechas, no con los botones del
        // jar. Sin esta rama, Enter ejecutaba acciones del menu de 0.25. Las
        // Classic tardias (0.27-0.30) si usan los botones de su jar.
        if !es_supervivencia(self.version) && !es_opciones_largas(self.version) {
            match self.pausa_sel {
                0 => self.cerrar_pausa(),
                1 => self.show_fps = !self.show_fps,
                2 => self.invertir_y = !self.invertir_y,
                3 => self.distancia_corta = !self.distancia_corta,
                4 => {
                    self.sonido = !self.sonido;
                    self.audio.activar(self.sonido);
                }
                _ => {}
            }
            return;
        }
        if self.pausa_pagina == 3 {
            // Controls: solo Done vuelve a Options; los binds no se reasignan
            // en el puerto (las teclas son fijas).
            if self.pausa_sel == 10 {
                self.pausa_pagina = 1;
                self.pausa_sel = 1;
            }
            return;
        }
        if self.pausa_pagina == 2 {
            match self.pausa_sel {
                0..=2 => self.generar_nivel_nuevo(self.pausa_sel as u32),
                3 => {
                    self.pausa_pagina = 0;
                    self.pausa_sel = 0;
                    if self.muerto {
                        self.pausa = false;
                    }
                }
                _ => {}
            }
            return;
        }
        if self.pausa_pagina == 1 {
            if es_opciones_largas(self.version) {
                match self.pausa_sel {
                    0 => {
                        self.pausa_pagina = 0;
                        self.pausa_sel = 0;
                    }
                    1 => {
                        self.pausa_pagina = 3;
                        self.pausa_sel = 0;
                    }
                    2 => self.musica = !self.musica,
                    3 => {
                        self.sonido = !self.sonido;
                        self.audio.activar(self.sonido);
                    }
                    4 => self.invertir_y = !self.invertir_y,
                    5 => self.show_fps = !self.show_fps,
                    6 => {
                        self.vista = (self.vista + 1) & 3;
                        self.distancia_corta = self.vista >= 2;
                    }
                    7 => self.bobbing = !self.bobbing,
                    8 => self.anaglifo = !self.anaglifo,
                    9 => self.limitar_fps = !self.limitar_fps,
                    _ => {}
                }
                return;
            }
            if es_opciones_7(self.version) {
                match self.pausa_sel {
                    0 => {
                        self.pausa_pagina = 0;
                        self.pausa_sel = 0;
                    }
                    1 => {
                        self.pausa_pagina = 3;
                        self.pausa_sel = 0;
                    }
                    2 => self.musica = !self.musica,
                    3 => {
                        self.sonido = !self.sonido;
                        self.audio.activar(self.sonido);
                    }
                    4 => self.invertir_y = !self.invertir_y,
                    5 => self.show_fps = !self.show_fps,
                    6 => {
                        self.vista = (self.vista + 1) & 3;
                        self.distancia_corta = self.vista >= 2;
                    }
                    7 => self.bobbing = !self.bobbing,
                    8 => self.anaglifo = !self.anaglifo,
                    _ => {}
                }
                return;
            }
            match self.pausa_sel {
                0 => {
                    self.pausa_pagina = 0;
                    self.pausa_sel = 0;
                }
                1 => {
                    self.sonido = !self.sonido;
                    self.audio.activar(self.sonido);
                }
                2 => self.invertir_y = !self.invertir_y,
                3 => self.distancia_corta = !self.distancia_corta,
                // "Show FPS" es el showFrameRate del jar: no apaga el resto
                // del HUD, solo el contador.
                4 => self.show_fps = !self.show_fps,
                _ => {}
            }
            return;
        }
        match self.pausa_sel {
            0 => self.cerrar_pausa(),
            1 => {
                self.pausa_pagina = 1;
                self.pausa_sel = 0;
            }
            // c/m.java -> c/p.java -> c/f.java: el boton abre la pantalla de
            // tamanos, no genera el mundo de golpe.
            2 => {
                self.pausa_pagina = 2;
                self.pausa_sel = 0;
            }
            3 => {
                self.guardar_nivel();
            }
            4 => self.cargar_nivel(),
            5 => {
                if self.guardar_nivel() {
                    self.salir = true;
                }
            }
            _ => {}
        }
    }

    /// Archivo del jugador junto a level.dat: el level.dat del jar solo guarda
    /// los bloques, asi que el inventario y la casilla elegida van aparte.
    fn ruta_jugador(&self) -> std::path::PathBuf {
        self.ruta_level_dat.with_file_name("jugador.dat")
    }

    /// Escribe level.dat y despues `jugador.dat`.
    fn guardar_partida(&self) -> std::io::Result<()> {
        self.nivel.save_at(&self.ruta_level_dat)?;
        self.guardar_jugador()
    }

    /// Escribe `jugador.dat`: version, casilla elegida, las casillas con
    /// bloque (`slotN=id:unidades`) y los nueve ids de la barra rapida.
    fn guardar_jugador(&self) -> std::io::Result<()> {
        self.guardar_jugador_en(&self.ruta_jugador())
    }

    fn guardar_jugador_en(&self, ruta: &std::path::Path) -> std::io::Result<()> {
        let mut out =
            String::from("# Rustium jugador: inventario, barra y casilla elegida\nversion=1\n");
        out.push_str(&format!("sel={}\n", self.hotbar_sel.min(8)));
        for i in 0..9 {
            if self.inv_slots[i] > 0 && self.inv_count[i] > 0 {
                out.push_str(&format!(
                    "slot{i}={}:{}\n",
                    self.inv_slots[i],
                    self.inv_count[i].min(99)
                ));
            }
        }
        for i in 0..9 {
            out.push_str(&format!("hotbar{i}={}\n", self.hotbar[i]));
        }
        std::fs::write(ruta, out)
    }

    /// Restaura inventario, barra y casilla elegida de `jugador.dat`. Sin
    /// archivo valido devuelve false y deja lo que puso barra_inicial().
    fn cargar_jugador(&mut self) -> bool {
        let ruta = self.ruta_jugador();
        self.cargar_jugador_de(&ruta)
    }

    fn cargar_jugador_de(&mut self, ruta: &std::path::Path) -> bool {
        let Ok(texto) = std::fs::read_to_string(ruta) else {
            return false;
        };
        if !texto.lines().any(|l| l.trim() == "version=1") {
            return false;
        }
        let mut sel = self.hotbar_sel.min(8);
        let mut slots = [-1i32; 9];
        let mut counts = [0u32; 9];
        let mut hotbar = self.hotbar;
        let mut leido = false;
        for linea in texto.lines() {
            let Some((clave, valor)) = linea.trim().split_once('=') else {
                continue;
            };
            let valor = valor.trim();
            if clave == "sel" {
                if let Ok(v) = valor.parse::<usize>() {
                    sel = v.min(8);
                    leido = true;
                }
            } else if let Some(n) = clave.strip_prefix("slot").and_then(|s| s.parse::<usize>().ok())
            {
                if n < 9 {
                    if let Some((id, cnt)) = valor.split_once(':') {
                        if let (Ok(id), Ok(cnt)) = (id.parse::<i32>(), cnt.parse::<u32>()) {
                            if id > 0 && id < 256 && cnt > 0 {
                                slots[n] = id;
                                counts[n] = cnt.min(99);
                                leido = true;
                            }
                        }
                    }
                }
            } else if let Some(n) = clave
                .strip_prefix("hotbar")
                .and_then(|s| s.parse::<usize>().ok())
            {
                if n < 9 {
                    if let Ok(id) = valor.parse::<u8>() {
                        hotbar[n] = id;
                        leido = true;
                    }
                }
            }
        }
        if !leido {
            return false;
        }
        self.hotbar_sel = sel;
        self.inv_slots = slots;
        self.inv_count = counts;
        self.inv_pop = [0; 9];
        self.hotbar = hotbar;
        self.pintura = self.hotbar[self.hotbar_sel];
        true
    }

    /// "Save level..": escribe level.dat y `jugador.dat` con el mundo y el
    /// jugador actuales. No cierra el menu; el aviso va a la consola del chat
    /// para que se vea al volver.
    fn guardar_nivel(&mut self) -> bool {
        match self.guardar_partida() {
            Ok(()) => {
                let aviso = "Nivel guardado en level.dat.".to_string();
                self.aviso_pausa = Some(aviso.clone());
                self.chat(aviso);
                true
            }
            Err(e) => {
                let aviso = format!("No se pudo guardar: {e}");
                self.aviso_pausa = Some(aviso.clone());
                self.chat(aviso);
                false
            }
        }
    }

    /// Estado inicial de la barra para la version: la paleta creativa de
    /// 0.28-0.30, o el inventario de supervivencia de 0.30-s (10 TNT en la
    /// ultima casilla, d/c.b(Player)). Lo usan tanto la carga como la
    /// generacion de un nivel nuevo; antes solo lo aplicaba App::new y los
    /// mundos creados desde el menu salian sin los items de serie.
    fn barra_inicial(&mut self) {
        self.inv_slots = [-1; 9];
        self.inv_count = [0; 9];
        self.inv_pop = [0; 9];
        self.hotbar_sel = 0;
        if es_tardia(self.version) {
            // d/a.a(Player): el creativo vuelve con su paleta de nueve bloques.
            self.hotbar = hotbar_tardia();
            self.pintura = self.hotbar[0];
        } else {
            self.hotbar = [0; 9];
            self.pintura = 0;
        }
        if es_030_s(self.version) {
            // d/c.b(Player): 10 TNT en la ultima casilla; el resto vacio.
            self.inv_slots[8] = tiles::TNT as i32;
            self.inv_count[8] = 10;
            self.hotbar[8] = tiles::TNT;
            self.pintura = self.hotbar[self.hotbar_sel];
        }
    }

    /// "Load level..": Level.load del jar. No se guardan entidades ni jugador
    /// en level.dat, asi que se reconstruyen como Minecraft.a(Level): jugador
    /// nuevo en findSpawn, inventario vacio y mobs/objetos fuera.
    fn cargar_nivel(&mut self) {
        if let Some(r) = &self.red {
            if r.rol == red::Rol::Cliente {
                r.pedir_carga();
                let aviso = "El anfitrion esta cargando level.dat...".to_string();
                self.aviso_pausa = Some(aviso.clone());
                self.chat(aviso);
                return;
            }
        }
        let ruta = self.ruta_level_dat.clone();
        if self.nivel.load_at(&ruta).is_none() {
            let aviso = "No se pudo cargar level.dat.".to_string();
            self.aviso_pausa = Some(aviso.clone());
            self.chat(aviso);
            return;
        }
        let (sx, sy, sz) = self.nivel.find_spawn();
        self.jugador = Jugador::new(self.nivel.ancho, self.nivel.alto, self.nivel.fondo);
        self.jugador.escalon = es_027_familia(self.version)
            || es_tardia(self.version)
            || es_030_s(self.version);
        self.jugador.salto_en_liquido = true;
        self.jugador.nacer_en(&self.nivel, sx, sy, sz);
        self.spawn = (self.jugador.x, self.jugador.y, self.jugador.z);
        self.zombis.clear();
        self.items.clear();
        self.tnts.clear();
        self.romper_pos = None;
        self.barra_inicial();
        // El level.dat del jar no guarda el inventario: se restaura el de
        // jugador.dat si existe; si no, queda la barra de serie.
        self.cargar_jugador();
        self.inventario_abierto = false;
        self.reiniciar_supervivencia();
        for o in self.otros.iter_mut() {
            o.visto = false;
            o.cola.clear();
        }
        self.reconstruir_todo();
        self.red_nuevo_mundo();
        // El menu se queda abierto con el aviso: el jar vuelve directo al
        // juego, pero sin pantalla propia el clic parecia no hacer nada.
        let aviso = "Nivel cargado desde level.dat.".to_string();
        self.aviso_pausa = Some(aviso.clone());
        self.chat(aviso);
    }

    /// c/f.java + Minecraft.a(int): "Generate new level" genera un mundo nuevo
    /// del tamano elegido (128 << n: Small 128, Normal 256, Huge 512) y su
    /// `a(Level)` construye un Player NUEVO: inventario vacio, 20 de vida, 20
    /// flechas y 0 puntos, en el findSpawn del mundo nuevo. Antes solo se
    /// cambiaba el terreno y se reaprovechaban posicion, objetos y vida.
    fn generar_nivel_nuevo(&mut self, tamano: u32) {
        let tamano = tamano.min(2);
        if let Some(r) = &self.red {
            if r.rol == red::Rol::Cliente {
                r.pedir_nivel(tamano);
                let aviso = "El anfitrion esta generando un nivel nuevo...".to_string();
                self.aviso_pausa = Some(aviso.clone());
                self.chat(aviso);
                return;
            }
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(SPAWN_SEED);
        let lado = 128usize << tamano;
        self.nivel = Nivel::new_clasico_024_con(seed, lado, lado);
        let (sx, sy, sz) = self.nivel.find_spawn();
        self.jugador = Jugador::new(self.nivel.ancho, self.nivel.alto, self.nivel.fondo);
        self.jugador.escalon = es_027_familia(self.version)
            || es_tardia(self.version)
            || es_030_s(self.version);
        self.jugador.salto_en_liquido = true;
        self.jugador.nacer_en(&self.nivel, sx, sy, sz);
        self.spawn = (self.jugador.x, self.jugador.y, self.jugador.z);
        // Player nuevo: Inventory() arranca con las nueve casillas vacias, mas
        // los items de serie de la version (TNT de 0.30-s, paleta creativa).
        self.tnts.clear();
        self.romper_pos = None;
        self.romper_prog = 0;
        self.romper_espera = 0;
        self.inventario_abierto = false;
        self.barra_inicial();
        self.reiniciar_supervivencia();
        for o in self.otros.iter_mut() {
            o.visto = false;
            o.cola.clear();
        }
        self.reconstruir_todo();
        self.cerrar_pausa();
        self.red_nuevo_mundo();
    }

    fn elegir_del_inventario(&mut self) {
        if let Some(&id) = self.inventario_ids.get(self.inventario_sel) {
            self.hotbar[self.hotbar_sel] = id;
            self.pintura = id;
            self.chat(format!("Casilla {}: {}.", self.hotbar_sel + 1, tiles::nombre(id)));
        }
        self.cerrar_inventario();
    }

    /// l.java: b(0)/b(1) repetidos con el boton mantenido. El izquierdo
    /// golpea al mob apuntado o pasa por SurvivalMode.a(x,y,z) (sin tocar
    /// el progreso del pico); el derecho prueba la seta y coloca.
    fn repetir_clic(&mut self) {
        if self.input_muerto() {
            return;
        }
        let a = (self.tick_acc * TPS).clamp(0.0, 1.0);
        // l.java b(1): cada repeticion vuelve a probar SurvivalMode.a(Player,
        // elegido); si es una seta se come y no se coloca nada.
        if es_supervivencia(self.version)
            && self.mouse_repeat == Some(MouseButton::Right)
            && self.usar_seleccionado()
        {
            self.reconstruir_cambios();
            return;
        }
        // l.java b(0): el golpe arranca el vaiven de la mano en cada llamada.
        if (es_supervivencia(self.version) || es_tardia(self.version))
            && self.mouse_repeat == Some(MouseButton::Left)
        {
            self.mano_e = -1;
            self.mano_f = true;
        }
        // 0.24/0.25: el izquierdo golpea al mob apuntado o rompe, y el derecho
        // coloca, igual que la pulsacion inicial.
        if es_supervivencia(self.version) && self.mouse_repeat == Some(MouseButton::Left) {
            if let Some(i) = self.mob_apuntado() {
                self.golpear_mob(i);
                self.reconstruir_cambios();
                return;
            }
        }
        if let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(a)) {
            let colocar = if es_supervivencia(self.version) || es_tardia(self.version) {
                self.mouse_repeat == Some(MouseButton::Right)
            } else {
                self.edit_mode != 0
            };
            if !colocar {
                self.empezar_romper(bx, by, bz);
            } else {
                let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
                if self.casilla_libre(nx, ny, nz) {
                    self.colocar(nx, ny, nz);
                }
            }
        }
        self.reconstruir_cambios();
    }

    /// l.java: con el boton mantenido, b(0)/b(1) se repite cuando pasan 5
    /// ticks desde la ultima pulsacion o repeticion: `(M - P) >= timer.a /
    /// 4.0f` con timer.a = 20 tps. Se llama una vez por tick.
    fn repetir_en_tick(&mut self) -> bool {
        // Con una pantalla delante (pausa, muerte, inventario, consola) el
        // jar deja de repetir porque no lee el raton.
        if self.pausa || self.muerto || self.chat_abierto || self.inventario_abierto {
            self.mouse_repeat = None;
            self.repeat_ticks = 0;
            return false;
        }
        if self.mouse_repeat.is_none() {
            return false;
        }
        self.repeat_ticks += 1;
        if self.repeat_ticks >= 5 {
            self.repeat_ticks = 0;
            self.repetir_clic();
            return true;
        }
        false
    }

    /// l.java b(0)/b(1) y el resto de acciones del raton dentro del juego.
    /// Va aparte de window_event (que captura el cursor) para poder probarlo
    /// sin ventana.
    fn raton_pulsado(&mut self, button: MouseButton) {
        // Muerte en Survival Test: la pantalla de muerte (c/r.java) no procesa
        // el raton del jugador; ni romper, ni colocar, ni repetir.
        if self.input_muerto() {
            self.mouse_repeat = None;
            self.repeat_ticks = 0;
            return;
        }
        let a = (self.tick_acc * TPS).clamp(0.0, 1.0);
        // 0.0.14a: el boton central copia el bloque apuntado si esta
        // en la paleta de las teclas 1-9.
        if button == MouseButton::Middle && self.modo == Modo::Clasico {
            if let Some(((bx, by, bz), _)) = self.raycast(self.jugador.camara(a)) {
                let id = self.nivel.get(bx, by, bz);
                if tiles::pintable_014(id) {
                    self.pintura = id;
                }
            }
        }
        // l.java: con el boton pulsado, b(0)/b(1) se repite cada
        // timer.a / 4.0f ticks = 20 / 4 = 5 ticks (0,25 s) en 0.24/0.25,
        // 0.27, 0.30-s y 0.28-0.30 creativo (`(M - P) >= J.a / 4.0f`).
        // 0.0.14a-0.23a tambien repiten cada 0,25 s, pero solo el izquierdo.
        let repite = match button {
            MouseButton::Left => {
                es_familia_014(self.version)
                    || es_supervivencia(self.version)
                    || es_tardia(self.version)
            }
            MouseButton::Right => es_supervivencia(self.version) || es_tardia(self.version),
            _ => false,
        };
        if self.modo == Modo::Clasico && repite {
            self.mouse_repeat = Some(button);
            self.repeat_ticks = 0;
        }
        // l.java b(0): el golpe arranca el vaiven del objeto en la
        // mano (e = -1 para que el primer tick lo suba a 0).
        if (es_supervivencia(self.version) || es_tardia(self.version))
            && button == MouseButton::Left
        {
            self.mano_e = -1;
            self.mano_f = true;
        }
        if self.modo == Modo::Clasico && !self.modo_edicion {
            // c0.0.3a, antes del modo que anadio 0.0.9a: el
            // izquierdo coloca (aun dentro del jugador, como el
            // fallo que 0.0.9a arreglo) y el derecho rompe.
            if let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(a)) {
                match button {
                    MouseButton::Left => {
                        let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
                        self.colocar(nx, ny, nz);
                    }
                    MouseButton::Right => {
                        self.romper(bx, by, bz);
                    }
                    _ => {}
                }
            }
            self.reconstruir_cambios();
        } else if self.modo == Modo::Clasico && es_tardia(self.version) {
            // 0.28/0.29 creativo (l.b(0)/l.b(1)): el izquierdo quita
            // el bloque al instante y el derecho pone el elegido. No
            // hay alternancia de modo como en 0.0.11a.
            match button {
                MouseButton::Left => {
                    if let Some(((bx, by, bz), _)) = self.raycast(self.jugador.camara(a)) {
                        self.romper(bx, by, bz);
                    }
                }
                MouseButton::Right => {
                    if let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(a)) {
                        let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
                        if self.casilla_libre(nx, ny, nz) {
                            self.colocar(nx, ny, nz);
                        }
                    }
                }
                _ => {}
            }
            self.reconstruir_cambios();
        } else if self.modo == Modo::Clasico && es_supervivencia(self.version) {
            if es_030_s(self.version)
                && button == MouseButton::Left
                && self.tnt_recoger_apuntada(a)
            {
                self.reconstruir_cambios();
                return;
            }
            match button {
                MouseButton::Left => {
                    if let Some(i) = self.mob_apuntado() {
                        self.golpear_mob(i);
                    } else if let Some(((bx, by, bz), _)) =
                        self.raycast(self.jugador.camara(a))
                    {
                        self.empezar_romper(bx, by, bz);
                    }
                }
                MouseButton::Right => {
                    // SurvivalMode.a(Player, elegido): si es una
                    // seta se usa en vez de colocar el bloque.
                    if !self.usar_seleccionado() {
                        if let Some(((bx, by, bz), normal)) =
                            self.raycast(self.jugador.camara(a))
                        {
                            let (nx, ny, nz) =
                                (bx + normal.0, by + normal.1, bz + normal.2);
                            // Solo gasta una unidad si la casilla esta
                            // libre, como GameMode.b del jar. Antes
                            // se llamaba a colocar siempre y mirando
                            // al suelo se consumia el stack entero.
                            if self.casilla_libre(nx, ny, nz) {
                                self.colocar(nx, ny, nz);
                            }
                        }
                    }
                }
                _ => {}
            }
            self.reconstruir_cambios();
        } else if self.modo == Modo::Clasico {
            // Minecraft.handleMouseClick: el izquierdo rompe o
            // pinta segun editMode y el derecho alterna el modo.
            match button {
                MouseButton::Right => {
                    self.edit_mode = (self.edit_mode + 1) % 2;
                }
                MouseButton::Left => {
                    if let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(a)) {
                        if self.edit_mode == 0 {
                            self.romper(bx, by, bz);
                        } else {
                            let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
                            if self.casilla_libre(nx, ny, nz) {
                                self.colocar(nx, ny, nz);
                            }
                        }
                    }
                }
                _ => {}
            }
            self.reconstruir_cambios();
        } else if let Some(((bx, by, bz), normal)) = self.raycast(self.jugador.camara(a)) {
            match button {
                // Boton derecho: romper + las 64 particulas del tile
                MouseButton::Right => {
                    self.romper(bx, by, bz);
                }
                // Boton izquierdo: colocar el bloque elegido
                MouseButton::Left => {
                    let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
                    // RubyDung no comprueba solidez al colocar: el
                    // setTile de la cara contigua sustituye lo que
                    // hubiera (tambien un arbusto).
                    self.colocar(nx, ny, nz);
                }
                _ => {}
            }
            // El set de arriba ya anoto la columna en Nivel; ahora
            // se reconstruyen los chunks afectados.
            self.reconstruir_cambios();
        }
    }
}

impl App {

    /// Un dedo. El stick escribe las teclas de andar, mirar gira la camara y
    /// los botones lanzan el mismo `MouseInput` que el raton, asi que cada build
    /// conserva sus reglas (romper/poner, modo de 0.0.11a, supervivencia...).
    fn toque(&mut self, event_loop: &ActiveEventLoop, id: WindowId, t: winit::event::Touch) {
        let (x, y) = (t.location.x as f32, t.location.y as f32);
        // El dedo llega en pixeles del lienzo: la geometria se mide con el
        // lienzo, no con `inner_size()`, que en Android no tiene en cuenta el giro.
        let (ancho, alto) = match &self.renderer {
            Some(r) => (r.config.width as f32, r.config.height as f32),
            None => (854.0, 480.0),
        };
        let g = crate::render::tactil_geometria(ancho, alto);
        let dist = |c: (f32, f32)| ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt();
        let muerto = self.muerto && es_supervivencia(self.version);
        match t.phase {
            TouchPhase::Started => {
                // Fila de teclas extra (F3, G, TAB...): manda sobre las zonas.
                // En pausa la fila de teclas se oculta (el titulo del menu del
                // jar ocupa ese mismo hueco); tampoco responde al toque.
                let etiquetas = if muerto || self.pausa {
                    Vec::new()
                } else {
                    self.teclas_tactiles()
                };
                let centros = crate::render::teclas_geometria(ancho, alto, etiquetas.len());
                if let Some(i) = centros
                    .iter()
                    .position(|c| dist((c.0, c.1)) < c.2 * 1.25)
                {
                    self.toques.push((t.id, ZonaTactil::Tecla, (x, y)));
                    self.tecla_tactil(event_loop, id, etiquetas[i]);
                    return;
                }
                let zona = if muerto {
                    // Muerto solo queda tocar la pantalla (Reaparecer/menu).
                    ZonaTactil::Mirar
                } else if dist(g.stick) < g.stick_r * 1.15 {
                    ZonaTactil::Stick
                } else if dist(g.salto) < g.boton_r * 1.2 {
                    ZonaTactil::Salto
                } else if dist(g.romper) < g.boton_r * 1.2 {
                    ZonaTactil::Romper
                } else if dist(g.colocar) < g.boton_r * 1.2 {
                    ZonaTactil::Colocar
                } else {
                    ZonaTactil::Mirar
                };
                match zona {
                    ZonaTactil::Stick => {
                        self.stick_activo = true;
                        self.dedo = (x, y);
                    }
                    ZonaTactil::Salto => {
                        self.keys.insert(" ".to_string());
                        self.salto_presionado = true;
                    }
                    ZonaTactil::Romper => {
                        self.pulsar_tactil(event_loop, id, true, ElementState::Pressed)
                    }
                    ZonaTactil::Colocar => {
                        self.pulsar_tactil(event_loop, id, false, ElementState::Pressed)
                    }
                    ZonaTactil::Mirar => {
                        self.mirar_movido = 0.0;
                    }
                    ZonaTactil::Tecla => {}
                }
                self.toques.push((t.id, zona, (x, y)));
            }
            TouchPhase::Moved => {
                let Some(i) = self.toques.iter().position(|q| q.0 == t.id) else {
                    return;
                };
                let (dx, dy, zona) = {
                    let q = &mut self.toques[i];
                    let d = (x - q.2.0, y - q.2.1);
                    q.2 = (x, y);
                    (d.0, d.1, q.1)
                };
                match zona {
                    ZonaTactil::Mirar => {
                        self.mirar_movido += dx.abs() + dy.abs();
                        // Grados por pixel segun la sensibilidad elegida:
                        // dedo hacia abajo, camara hacia abajo, como el raton.
                        // El giro se acumula y `frame` lo aplica suavizado.
                        let sens = App::sens_tactil();
                        self.mirar_dx += dx * sens;
                        self.mirar_dy += dy * sens;
                    }
                    ZonaTactil::Stick => {
                        // La respuesta usa el radio base: agrandar la GUI no
                        // cambia la velocidad para el mismo movimiento del dedo.
                        let radio = g.stick_respuesta.max(1.0);
                        let rx = ((x - g.stick.0) / radio).clamp(-1.0, 1.0);
                        let ry = (-(y - g.stick.1) / radio).clamp(-1.0, 1.0);
                        self.stick = (rx, ry);
                        self.dedo = (x, y);
                    }
                    _ => {}
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(i) = self.toques.iter().position(|q| q.0 == t.id) else {
                    return;
                };
                let (_, zona, _) = self.toques.remove(i);
                match zona {
                    ZonaTactil::Stick => {
                        self.stick = (0.0, 0.0);
                        self.stick_activo = false;
                    }
                    ZonaTactil::Salto => {
                        self.keys.remove(" ");
                    }
                    ZonaTactil::Romper => {
                        self.pulsar_tactil(event_loop, id, true, ElementState::Released)
                    }
                    ZonaTactil::Colocar => {
                        self.pulsar_tactil(event_loop, id, false, ElementState::Released)
                    }
                    // Un dedo quieto sobre la pantalla es un clic: asi se pulsan
                    // los botones del jar (Reaparecer, menu de pausa, inventario).
                    ZonaTactil::Mirar => {
                        if self.mirar_movido < 16.0 {
                            self.tocar_pantalla(event_loop, id, x, y);
                        }
                    }
                    ZonaTactil::Tecla => {}
                }
            }
        }
    }

    /// Grados de giro por pixel tactil. El menu del telefono guarda el valor
    /// en `RD_SENS_TACTIL`; sin el, 0.5 en vez de los 0.8 de antes.
    fn sens_tactil() -> f32 {
        std::env::var("RD_SENS_TACTIL")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .map(|v| v.clamp(0.05, 2.0))
            .unwrap_or(0.5)
    }

    /// Teclas extra que esta build entiende, para la fila de botones de arriba.
    fn teclas_tactiles(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = vec!["II", "F2", "F3"];
        if self.modo == Modo::Legacy {
            v.push("G");
        }
        if es_supervivencia(self.version) {
            v.push("TAB_FLECHA");
        } else if es_lista_jugadores(self.version) {
            v.push("TAB");
        }
        if tiene_mute_m(self.version) {
            v.push("M");
        }
        if tiene_r_reinicio(self.version) {
            v.push("R");
        }
        if hay_lluvia(self.version) {
            v.push("F5");
        }
        if es_020a(self.version) || es_tardia(self.version) {
            v.push("B");
        }
        v
    }

    /// Pulsa una tecla extra desde su boton de pantalla, con el mismo efecto que
    /// la tecla del teclado.
    fn tecla_tactil(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, etiqueta: &str) {
        match etiqueta {
            "II" => {
                if self.pausa {
                    self.cerrar_pausa();
                } else {
                    self.abrir_pausa();
                }
            }
            "F3" => self.alternar_fps(),
            // Captura: mismo efecto que F2 en el teclado, sin depender de
            // RD_F2_SHOTS (en el telefono no hay teclado).
            "F2" => self.pedir_captura = true,
            // RubyDung: G suelta un zombi donde esta el jugador.
            "G" => {
                let mut z = Zombie::new(
                    &self.nivel,
                    self.jugador.x,
                    self.jugador.y,
                    self.jugador.z,
                );
                z.e.set_pos(self.jugador.x, self.jugador.y, self.jugador.z);
                self.zombis.push(z);
            }
            "TAB" | "TAB_FLECHA" => {
                if es_supervivencia(self.version) {
                    self.disparar_jugador();
                } else if es_lista_jugadores(self.version) {
                    // En el telefono no hay tecla que soltar: el boton enciende
                    // y apaga la lista.
                    self.tab_lista = !self.tab_lista;
                }
            }
            "M" => {
                self.sonido = !self.sonido;
                self.audio.activar(self.sonido);
                self.chat(format!(
                    "Sonido {}.",
                    if self.sonido { "activado" } else { "desactivado" }
                ));
            }
            "R" => {
                if tiene_r_reinicio(self.version) {
                    self.reinicio_presionado = true;
                }
            }
            "F5" => self.lluvia = !self.lluvia,
            "B" => {
                if self.inventario_abierto {
                    self.cerrar_inventario();
                } else {
                    self.abrir_inventario();
                }
            }
            _ => {}
        }
    }

    /// Un toque quieto en la pantalla: si cae en la barra rapida, elige casilla;
    /// si no, manda un clic izquierdo donde esta el dedo, para que funcionen los
    /// botones del jar (Reaparecer, menu de pausa, inventario).
    fn tocar_pantalla(&mut self, event_loop: &ActiveEventLoop, id: WindowId, x: f32, y: f32) {
        if self.muerto && es_supervivencia(self.version) {
            self.clic_en(event_loop, id, x, y);
            return;
        }
        // El dedo llega en pixeles del lienzo; `inner_size()` no lleva el giro en
        // Android y dejaba la barra y el inventario fuera de su sitio.
        let (ancho, alto) = match &self.renderer {
            Some(r) => (r.config.width.max(1), r.config.height.max(1)),
            None => (854, 480),
        };
        if !self.inventario_abierto
            && !self.pausa
            && (es_019a(self.version) || es_supervivencia(self.version) || es_tardia(self.version))
        {
            for (i, ((bx, by), (bw, bh))) in crate::render::barra_rects(ancho, alto)
                .into_iter()
                .enumerate()
            {
                if x >= bx && x < bx + bw && y >= by && y < by + bh {
                    self.hotbar_sel = i;
                    self.pintura = self.hotbar[i];
                    return;
                }
            }
        }
        // Inventario de rejilla (0.0.20a): tocar una casilla elige ese bloque.
        if self.inventario_abierto && !es_tardia(self.version) {
            for (i, ((bx, by), (bw, bh))) in
                crate::render::inventario_rects(ancho, alto, 5, false)
                    .into_iter()
                    .enumerate()
            {
                if x >= bx && x < bx + bw && y >= by && y < by + bh {
                    if i < self.inventario_ids.len() {
                        self.inventario_sel = i;
                        self.elegir_del_inventario();
                    }
                    return;
                }
            }
        }
        self.clic_en(event_loop, id, x, y);
    }

    /// Clic izquierdo sintetico en un punto de la pantalla, como el del raton.
    fn clic_en(&mut self, event_loop: &ActiveEventLoop, id: WindowId, x: f32, y: f32) {
        // El clic sintetico de un dedo tiene que mover el cursor al dedo: los
        // botones del jar (pausa, muerte) se buscan con `raton_gui()`, y si el
        // cursor se queda donde estaba, el toque marca otro boton.
        self.raton = (x, y);
        self.window_event(
            event_loop,
            id,
            WindowEvent::CursorMoved {
                device_id: winit::event::DeviceId::dummy(),
                position: winit::dpi::PhysicalPosition::new(x as f64, y as f64),
            },
        );
        for state in [ElementState::Pressed, ElementState::Released] {
            self.window_event(
                event_loop,
                id,
                WindowEvent::MouseInput {
                    state,
                    button: MouseButton::Left,
                    device_id: winit::event::DeviceId::dummy(),
                },
            );
        }
    }

    /// Stick analogico con zona muerta radial y curva de respuesta suave:
    /// devuelve (adelante, derecha) en -1..1. El centro no tiembla y el borde
    /// da velocidad completa.
    fn stick_actual(&self) -> (f32, f32) {
        if !self.stick_activo {
            return (0.0, 0.0);
        }
        let (x, y) = self.stick;
        let mag = (x * x + y * y).sqrt();
        const ZONA_MUERTA: f32 = 0.12;
        if mag <= ZONA_MUERTA {
            return (0.0, 0.0);
        }
        let g = ((mag - ZONA_MUERTA) / (1.0 - ZONA_MUERTA)).clamp(0.0, 1.0);
        let curva = g * g * (3.0 - 2.0 * g);
        let escala = curva / mag;
        (y * escala, x * escala)
    }

    /// Boton de romper o poner: elige el boton del raton que hace eso en esta
    /// build y lo lanza por el mismo camino que un clic de verdad.
    fn pulsar_tactil(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        romper: bool,
        state: ElementState,
    ) {
        if self.muerto && es_supervivencia(self.version) {
            return;
        }
        let button = if self.modo == Modo::Legacy
            || (self.modo == Modo::Clasico && !self.modo_edicion)
        {
            if romper { MouseButton::Right } else { MouseButton::Left }
        } else if es_tardia(self.version) || es_supervivencia(self.version) {
            if romper { MouseButton::Left } else { MouseButton::Right }
        } else {
            // 0.0.9a-0.0.23a: el izquierdo rompe o pinta segun editMode.
            if state == ElementState::Pressed {
                self.edit_mode = if romper { 0 } else { 1 };
            }
            MouseButton::Left
        };
        self.window_event(
            event_loop,
            id,
            WindowEvent::MouseInput {
                state,
                button,
                device_id: winit::event::DeviceId::dummy(),
            },
        );
    }

}

impl ApplicationHandler for App {
    /// Android: al pasar a segundo plano se guarda la partida (mundo y
    /// jugador), por si el sistema cierra la app sin avisar.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if self.window.is_some() && std::env::var_os("RD_SMOKE").is_none() {
            let _ = self.guardar_partida();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let smoke = std::env::var_os("RD_SMOKE").is_some();
        // El test no depende de que el escritorio mande eventos de pintado.
        if smoke {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
        }
        // Las capturas del arnes pueden pedir un tamano 16:9 y una ventana
        // oculta, para generar imagenes sin tapar el escritorio del usuario.
        let oculto = smoke && std::env::var_os("RD_SMOKE_OCULTO").is_some();
        let (w, h) = if smoke {
            std::env::var("RD_SMOKE_SIZE")
                .ok()
                .and_then(|v| {
                    let (a, b) = v.split_once('x')?;
                    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
                })
                .filter(|(a, b)| *a >= 64 && *b >= 64)
                .unwrap_or((480, 360))
        } else {
            self.tamano
        };
        let mut attrs = Window::default_attributes()
            .with_title(format!("RubyDung RS ({})", self.version))
            .with_inner_size(winit::dpi::PhysicalSize::new(w, h))
            .with_window_icon(crate::render::icono_version(self.version))
            .with_visible(!oculto);
        // RD_PANTALLA=n: centra la ventana en el monitor n (0 el principal).
        if let Some(n) = std::env::var("RD_PANTALLA")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
        {
            if let Some(m) = event_loop.available_monitors().nth(n) {
                let pos = m.position();
                let size = m.size();
                let x = pos.x + (size.width as i32 - w as i32) / 2;
                let y = pos.y + (size.height as i32 - h as i32) / 2;
                attrs = attrs.with_position(winit::dpi::PhysicalPosition::new(x, y));
            }
        }
        let window = Arc::new(event_loop.create_window(attrs).unwrap());
        // Arnés: RD_FOCUS=1 pone la ventana en primer plano para reproducir el
        // paron que solo pasa con el foco en el juego.
        if std::env::var_os("RD_FOCUS").is_some() {
            window.focus_window();
        }
        // rd-20090515 y rd-160052 arrancan a pantalla completa: sus
        // RubyDung.java tienen FULLSCREEN_MODE = true y llaman a
        // Display.setFullscreen(true). rd-161348 vuelve a ventana. El arnes y
        // una instancia con tamano propio (RD_WIDTH/RD_HEIGHT) se quedan en
        // ventana.
        if matches!(self.version, "rd-20090515" | "rd-160052")
            && !smoke
            && std::env::var_os("RD_WIDTH").is_none()
            && std::env::var_os("RD_HEIGHT").is_none()
        {
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
        // Atlas y piel de ESTA version (los tiles no son los de rd-132211)
        std::env::set_var("RD_ATLAS_VERSION", self.version);
        let mut renderer = pollster::block_on(Renderer::new(window.clone()));
        if !smoke {
            window.focus_window();
        }
        // El jugador usa char.png, pero cada mob trae la suya en mob/*.png. Se
        // empaquetan en una tira horizontal de 5 pieles de 64x32 y el modelo
        // suma su trozo a la u (ver Zombie::piel): antes todos los mobs
        // compartian la piel de Steve, que es lo que se veia raro.
        let version = self.version;
        let pedir_piel = |nombre: &str| -> Option<(u32, u32, Vec<u8>)> {
            crate::render::cargar_png_del_jar(version, nombre).or_else(|| {
                if es_reconstruida(version) {
                    crate::render::cargar_png_del_jar("c0.0.11a", nombre)
                } else {
                    None
                }
            })
        };
        let nombres = nombres_piel(version);
        // El jugador usa su piel (RD_SKIN) y, si no hay, el Steve de Rustium.
        // Los mobs usan su textura del jar y, si falta, un respaldo de su
        // propio tipo; nunca la piel del jugador. Ver legacy/pieles.rs.
        let mut fijas: Vec<Piel> = Vec::with_capacity(nombres.len());
        for nombre in nombres.iter() {
            let piel = pedir_piel(nombre)
                .or_else(|| super::pieles::piel_mob_respaldo(nombre))
                .unwrap_or_else(super::pieles::piel_steve_respaldo);
            fijas.push(piel);
        }
        let armadura_piel = if es_supervivencia(version) || es_tardia(version) {
            nombres.iter().position(|n| *n == "armor/plate.png")
        } else {
            None
        };
        // Modo opcional del launcher: humanos con otra piel y cara cambiada
        // en creeper y arana. Apagado, la tira queda como el jar.
        let mobs_alt = if std::env::var_os("RD_MOBS_ALT").is_some() {
            crate::render::cargar_png_de_bytes(PIEL_MOBS_ALT).map(|piel| {
                let i_cre = nombres.iter().position(|n| *n == "mob/creeper.png");
                let i_ara = nombres.iter().position(|n| *n == "mob/spider.png");
                (piel, i_cre, i_ara)
            })
        } else {
            None
        };
        let piel_base = PielBase { fijas, mobs_alt };
        let id_local = self.id_local_red();
        let (ancho, tira) = Self::tira_de_piel(
            &piel_base,
            self.piel_propia.as_ref(),
            id_local,
            &self.piel_slots,
            &self.pieles_remotas,
        );
        self.piel_base = Some(piel_base);
        renderer.pon_piel(ancho, 64, &tira);
        crate::entity::fijar_ancho_piel(ancho);
        if let Some(i) = armadura_piel {
            // Cada trozo de la tira mide 64 texels: el modelo de armadura
            // suma este desplazamiento a su u como el resto de pieles.
            crate::entity::fijar_piel_armadura(64 * i as u32);
        }
        renderer.mostrar_cruz = true;
        // rd-160052 pinta la GUI en pixeles (glOrtho(0, width, height, 0)): el
        // cubo va en (width-48, 48) a escala 48 y la cruz mide 17 px, no los 9
        // del espacio de 240 de alto de rd-20090515/rd-161348.
        renderer.hud_rd160052 = self.version == "rd-160052";
        // rd-161348: cruz mas gruesa y preview de la esquina espejado.
        renderer.hud_rd161348 = self.version == "rd-161348";
        // 0.0.13a: contorno negro fino del bloque apuntado.
        renderer.contorno_seleccion = es_13a(self.version);
        // setupFog(1) de esta familia: GL_EXP densidad 0.06 con el color casi
        // negro para las caras a oscuras; su renderHit usa medio alfa.
        renderer.fog_densidad = 0.06;
        renderer.hit_alpha_escala = 0.5;
        renderer.hit_preview = None;
        self.renderer = Some(renderer);
        // Mouse.setGrabbed(true) del original: el primer clic debe romper o
        // colocar, no quedarse solo en capturar el cursor.
        // El test no puede secuestrar el raton del equipo que lo ejecuta.
        if !smoke && window.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
            window.set_cursor_visible(false);
            self.grabbed = true;
        }
        self.window = Some(window);
        self.reconstruir_todo();
        if let Err(e) = self.arrancar_red() {
            eprintln!();
            eprintln!("============================================================");
            eprintln!("  RUSTIUM - ERROR AL INICIAR LA PARTIDA");
            eprintln!("============================================================");
            eprintln!("  {e}");
            eprintln!("============================================================");
            std::process::exit(1);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else { return };
        match event {
            WindowEvent::RedrawRequested => {
                if std::env::var_os("RD_SMOKE").is_none() {
                    self.frame(event_loop);
                }
            }
            WindowEvent::CloseRequested => {
                if let Err(e) = self.guardar_partida() {
                    eprintln!("RubyDung RS: no se pudo guardar level.dat al cerrar: {e}");
                }
                event_loop.exit();
            }
            // Al perder el foco (alt-tab) no llega el "soltar" de las teclas:
            // sin limpiarlas el jugador seguia andando o rompiendo solo.
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.mouse_repeat = None;
                self.repeat_ticks = 0;
                self.grabbed = false;
            }
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.config.width = size.width.max(1);
                    r.config.height = size.height.max(1);
                    r.surface.configure(&r.device, &r.config);
                }
            }
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state, repeat, .. }, .. } => {
                // Mismo camino que la tecla del teclado y que RD_TECLA del arnes.
                self.tecla(event_loop, logical_key, state, repeat);
            }
            // 0.24/0.25: la rueda cambia de casilla en la barra rapida. El jar
            // llama a Inventory.swapPaint(getEventDWheel()), que resta el signo
            // y da la vuelta de 9 en 9 (`l.java`).
            WindowEvent::MouseWheel { delta, .. } => {
                // l.java: con la pantalla de muerte la rueda no llega al juego.
                if self.input_muerto() {
                    return;
                }
                // "Select block" de 0.28-0.30: la rueda mueve la seleccion
                // por filas, como las flechas; el jar solo tiene clic y 1-9.
                if self.inventario_abierto && es_tardia(self.version) {
                    let n = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32,
                    };
                    if n != 0.0 {
                        let tope = self.inventario_ids.len().max(1) as i32;
                        let paso = if n > 0.0 { -9 } else { 9 };
                        self.inventario_sel =
                            (self.inventario_sel as i32 + paso).clamp(0, tope - 1) as usize;
                    }
                    return;
                }
                if es_supervivencia(self.version)
                    && !self.pausa
                    && !self.muerto
                    && !self.chat_abierto
                {
                    let n = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32,
                    };
                    if n != 0.0 {
                        self.swap_paint(n);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.raton = (position.x as f32, position.y as f32);
            }
            WindowEvent::Touch(t) => self.toque(event_loop, id, t),
            WindowEvent::MouseInput { state, button, .. } => {
                // Menu de pausa de 0.24/0.25: los botones se pulsan con el
                // izquierdo, como c/n.java.
                if self.pausa
                    && (es_supervivencia(self.version) || es_opciones_largas(self.version))
                    && state == ElementState::Pressed
                    && button == MouseButton::Left
                {
                    let (mx, my) = self.raton_gui();
                    if let Some(i) = self.boton_pausa_en(mx, my) {
                        self.pausa_sel = i;
                        self.accion_pausa();
                    }
                    return;
                }
                // 0.0.23a: el menu de texto se elige tocando su linea, para que
                // no haga falta teclado en el telefono.
                if self.pausa
                    && !es_supervivencia(self.version)
                    && !es_opciones_largas(self.version)
                    && state == ElementState::Pressed
                    && button == MouseButton::Left
                {
                    let (mx, my) = self.raton_gui();
                    let fila = (my - 84.0) / 10.0;
                    if mx < 220.0 && (0.0..5.0).contains(&fila) {
                        self.pausa_sel = fila as usize;
                        self.accion_pausa();
                    }
                    return;
                }
                // Pantalla de muerte (c/p.java): "Generate new level..." a
                // h/4+72; el de cargar nivel va apagado.
                if self.muerto
                    && es_supervivencia(self.version)
                    && state == ElementState::Pressed
                    && button == MouseButton::Left
                {
                    let (mx, my) = self.raton_gui();
                    let (wg, hg) = self.tamano_gui();
                    let (bx, by) = (wg / 2.0 - 100.0, hg / 4.0 + 72.0);
                    if mx >= bx && mx < bx + 200.0 && my >= by && my < by + 20.0 {
                        // c/p.java abre la pantalla de tamanos (c/f.java).
                        self.pausa = true;
                        self.pausa_pagina = 2;
                        self.pausa_sel = 0;
                    }
                    return;
                }
                // Muerte en Survival Test: c/r.java no lee ningun boton del
                // jugador (l.java salta el raton con o != null && !o.e), asi
                // que aqui no se captura el cursor ni se coloca ni se rompe.
                if self.input_muerto() {
                    self.mouse_repeat = None;
                    self.repeat_ticks = 0;
                    return;
                }
                // e/d.java: en Select block el clic izquierdo elige el cubo y
                // lo copia a la casilla activa; la pantalla se cierra.
                if self.inventario_abierto
                    && es_tardia(self.version)
                    && state == ElementState::Pressed
                    && button == MouseButton::Left
                {
                    let (mx, my) = self.raton_gui();
                    let (wg, _) = self.tamano_gui();
                    let x0 = wg / 2.0 - 108.0;
                    // e/d.java: n4 = b/2 + col*24 -108 -3 y n5 = c/2 +
                    // row*24 -60 +3; la caja mide 24x24.
                    let col = ((mx - (x0 - 3.0)) / 24.0).floor();
                    let row = ((my - 51.0) / 24.0).floor();
                    if (0.0..9.0).contains(&col) && (0.0..5.0).contains(&row) {
                        let i = (row as usize) * 9 + col as usize;
                        if i < self.inventario_ids.len() {
                            self.inventario_sel = i;
                            self.elegir_del_inventario();
                        }
                    }
                    return;
                }
                if self.chat_abierto || self.inventario_abierto || self.pausa {
                    return;
                }
                if state == ElementState::Released && self.mouse_repeat == Some(button) {
                    self.mouse_repeat = None;
                    self.repeat_ticks = 0;
                    self.romper_pos = None;
                    self.romper_prog = 0;
                    self.romper_espera = 0;
                }
                if state == ElementState::Pressed {
                    if !self.grabbed {
                        if window
                            .set_cursor_grab(winit::window::CursorGrabMode::Locked)
                            .is_ok()
                        {
                            window.set_cursor_visible(false);
                            self.grabbed = true;
                        }
                        // El original arranca con el raton capturado: el primer
                        // clic tambien rompe o coloca.
                    }
                    self.raton_pulsado(button);
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _e: &ActiveEventLoop, _d: winit::event::DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.mirar_raton(delta.0 as f32, delta.1 as f32);
        }
    }


    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.salir {
            event_loop.exit();
            return;
        }
        // El dibujo va en RedrawRequested: con la ventana enfocada winit puede
        // no llegar a about_to_wait (el bucle sigue procesando eventos) y el
        // juego se quedaba congelado a 0 fps. RedrawRequested llega siempre.
        // El arnes de humo usa una ventana oculta, que no recibe WM_PAINT;
        // alli se conserva el dibujo por Poll.
        if std::env::var_os("RD_SMOKE").is_some() {
            self.frame(event_loop);
        } else if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

impl App {
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.salir {
            event_loop.exit();
            return;
        }
        if self.renderer.is_none() {
            return;
        }
        let t_perf0 = Instant::now();
        self.perf_chunks = 0;
        // Toque sintetico de prueba: se lanza una vez, con el juego ya montado.
        if !self.tap_prueba.is_empty() && self.renderer.is_some() {
            let (x, y) = self.tap_prueba.remove(0);
            if let Some(w) = self.window.clone() {
                let id = w.id();
                for phase in [winit::event::TouchPhase::Started, winit::event::TouchPhase::Ended] {
                    self.toque(
                        event_loop,
                        id,
                        winit::event::Touch {
                            device_id: winit::event::DeviceId::dummy(),
                            phase,
                            location: winit::dpi::PhysicalPosition::new(x, y),
                            force: None,
                            id: 0,
                        },
                    );
                }
            }
        }
        // 0.0.19a limita el bucle a 100 fps (10 ms por frame). El arnes de humo
        // se salta el limite para terminar rapido.
        if es_019a(self.version) && std::env::var_os("RD_SMOKE").is_none() {
            let objetivo = std::time::Duration::from_millis(10);
            let transcurrido = self.ultimo_frame.elapsed();
            if transcurrido < objetivo {
                std::thread::sleep(objetivo - transcurrido);
            }
            self.ultimo_frame = Instant::now();
        }
        let now = Instant::now();
        // 0.0.19a_06 corrigio el temporizador: un paron largo ya no se convierte
        // en una rafaga de ticks (se recorta a 100 ms). 0.0.19a conserva el
        // comportamiento anterior de recuperar hasta un segundo.
        let tope = if matches!(
            self.version,
            "c0.0.19a_06" | "c0.0.20a" | "c0.0.20a_02"
        ) {
            0.1
        } else {
            1.0
        };
        let dt = now.duration_since(self.last).as_secs_f32().min(tope);
        self.last = now;
        // Escena de borde: mantiene al jugador junto al limite sin que la
        // gravedad lo hunda mientras se toma la captura.
        if std::env::var_os("RD_SMOKE_BORDE").is_some() {
            let z = std::env::var("RD_SMOKE_BORDE_Z")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(29.0);
            self.jugador.set_pos(-6.0, 128.0, z);
            self.tick_acc = 0.0;
        }
        // Con la consola abierta el jugador no se mueve: las teclas son texto.
        let bloqueado = self.chat_abierto
            || (self.inventario_abierto && !es_021a(self.version))
            || self.pausa
            || (self.muerto && es_supervivencia(self.version));
        // Giro tactil suavizado: se consume la mayor parte del acumulado
        // segun el dt para que el arrastre del dedo no de tirones. Con una
        // pantalla delante se descarta el resto pendiente.
        if bloqueado {
            self.mirar_dx = 0.0;
            self.mirar_dy = 0.0;
        } else if self.mirar_dx != 0.0 || self.mirar_dy != 0.0 {
            let alpha = 1.0 - (-dt * 32.0).exp();
            let yaw = self.mirar_dx * alpha;
            let dy = self.mirar_dy * alpha;
            self.mirar_dx -= yaw;
            self.mirar_dy -= dy;
            if self.mirar_dx.abs() < 0.002 {
                self.mirar_dx = 0.0;
            }
            if self.mirar_dy.abs() < 0.002 {
                self.mirar_dy = 0.0;
            }
            self.jugador.y_rot += yaw;
            self.jugador.x_rot -= if self.invertir_y { -dy } else { dy };
            self.jugador.x_rot = self.jugador.x_rot.clamp(-90.0, 90.0);
        }
        let (stick_f, stick_s) = if bloqueado { (0.0, 0.0) } else { self.stick_actual() };
        let f: f32 = if bloqueado { 0.0 } else {
            (if self.keys.contains("w") || self.keys.contains("arrowup") { 1.0 } else { 0.0 })
                - (if self.keys.contains("s") || self.keys.contains("arrowdown") { 1.0 } else { 0.0 })
                + stick_f
        };
        let mut s: f32 = if bloqueado { 0.0 } else {
            (if self.keys.contains("d") || self.keys.contains("arrowright") { 1.0 } else { 0.0 })
                - (if self.keys.contains("a") || self.keys.contains("arrowleft") { 1.0 } else { 0.0 })
                + stick_s
        };
        let f = f.clamp(-1.0, 1.0);
        // Arnés de capturas: caminar sin teclado.
        let mut f = f;
        // RD_PASEO: camina unos segundos a partir del segundo 2.
        if self.paseo
            && !bloqueado
            && self.captura_t >= self.paseo_ini
            && self.captura_t < self.paseo_ini + self.paseo_seg
        {
            // RD_PASEO_LADO: anda de lado, para que el otro jugador se vea
            // cruzando la vista en vez de alejarse en linea recta.
            if std::env::var_os("RD_PASEO_LADO").is_some() {
                f = 0.0;
                s = 1.0;
            } else if std::env::var_os("RD_PASEO_ATRAS").is_some() {
                f = -1.0;
                s = 0.0;
            } else {
                f = 1.0;
                s = 0.0;
            }
        }
        let jump = !bloqueado && self.keys.contains(" ");
        // 0.24/0.25 ya no reinician con R: alli la R es "Save location".
        // 0.15a-0.23a tampoco la ligan; solo 0.13a y 0.14a.
        let reset_mantenido = (self.keys.contains("r") || self.keys.contains("R"))
            && tiene_r_reinicio(self.version);
        // Reaparicion: arranca el rayo (no cambia donde aparece el jugador).
        if reset_mantenido || self.reinicio_presionado {
            self.rayo_t = 1.0;
        }
        // 0.13a y todas las Classic siguientes (0.14a-0.25) usan la fisica
        // nueva: salto 0.42, aceleracion 0.1/0.02, gravedad 0.08 y friccion
        // 0.91/0.98/0.6. Las constantes RD solo valen para pre-Classic.
        let version_13a = es_13a(self.version)
            || es_familia_014(self.version)
            || es_027_o_030_s(self.version)
            || es_tardia(self.version);
        let steps = pasos_de_tick(&mut self.tick_acc, dt, self.pausa);
        self.red_paso(dt);
        self.captura_t += dt;
        // El rayo dura 0,55 s: potente y corto, sin tocar el movimiento.
        self.rayo_t = (self.rayo_t - dt / 0.55).max(0.0);
        // Arnés: RD_RATON="x,y" deja el cursor ahi para fotografiar el hover
        // de los botones (el raton real puede no estar sobre la ventana).
        if let Ok(v) = std::env::var("RD_RATON") {
            if let Some((x, y)) = v.split_once(',') {
                if let (Ok(x), Ok(y)) = (x.trim().parse::<f32>(), y.trim().parse::<f32>()) {
                    self.raton = (x, y);
                }
            }
        }
        // Arnés: RD_TECLA mete la tecla por el camino del teclado real.
        if let Some((clave, seg)) = self.tecla_arnes.clone() {
            if !self.tecla_hecha && self.captura_t >= seg {
                self.tecla_hecha = true;
                self.tecla(event_loop, clave.clone(), ElementState::Pressed, false);
            }
            if self.tecla_hecha && !self.tecla_soltada && self.captura_t >= seg + self.tecla_dur {
                self.tecla_soltada = true;
                self.tecla(event_loop, clave, ElementState::Released, false);
            }
        }
        // Arnés: deja el rayo a la vista para la captura.
        if std::env::var_os("RD_RAYO").is_some() && self.captura_t > 1.5 {
            self.rayo_t = 0.82;
        }
        // Arnés: el inventario se abre tras el arranque, no antes.
        if std::env::var_os("RD_INVENTARIO").is_some()
            && !self.inventario_abierto
            && self.captura_t > 0.5
            && (es_020a(self.version) || es_tardia(self.version))
        {
            self.abrir_inventario();
        }
        // Arnés: RD_BARRA llena la barra como si el jugador hubiera recogido
        // bloques, para fotografiar el inventario de 0.24/0.25.
        if std::env::var_os("RD_BARRA").is_some() && !self.barra_puesta && self.captura_t > 0.5 {
            self.barra_puesta = true;
            let paleta = paleta_027();
            let cuenta = [64u32, 64, 32, 16, 8, 4, 12, 3, 64];
            for i in 0..9 {
                if let Some(&id) = paleta.get(i) {
                    self.inv_slots[i] = id as i32;
                    self.inv_count[i] = cuenta[i];
                    self.inv_pop[i] = 0;
                }
            }
            self.sincronizar_barra();
            self.pintura = self.hotbar[self.hotbar_sel];
        }
        if self.plano && !self.despejado && self.captura_t > 0.6 {
            self.despejado = true;
            // Nivel guarda (altura * alto + fondo) * ancho + x: `alto` es la
            // profundidad y `fondo` la altura.
            let (ancho, alto, fondo) = (self.nivel.ancho, self.nivel.alto, self.nivel.fondo);
            for x in 0..ancho {
                for y in 0..alto {
                    for z in 0..fondo {
                        let id = match z {
                            0..=30 => tiles::PIEDRA,
                            31 => tiles::CESPED,
                            _ => tiles::AIRE,
                        };
                        self.nivel.blocks[(z * alto + y) * ancho + x] = id;
                    }
                }
            }
            self.nivel.dirty.clear();
            self.reconstruir_todo();
            self.red_mundo();
        }
        if self.despejar && !self.despejado && self.captura_t > 1.0 {
            self.despejado = true;
            let (sx, sy, _) = self.spawn;
            for dx in -12i32..=12 {
                for dy in -12i32..=12 {
                    let (x, y) = (sx as i32 + dx, sy as i32 + dy);
                    if x < 0 || y < 0 || x as usize >= self.nivel.ancho || y as usize >= self.nivel.fondo {
                        continue;
                    }
                    let h = altura_superficie(&self.nivel, x as f32, y as f32) as i32;
                    for z in (h + 1)..(h + 7) {
                        self.nivel.set(x, y, z, tiles::AIRE);
                    }
                    self.nivel.set(x, y, h, tiles::CESPED);
                }
            }
            self.reconstruir_todo();
            self.red_mundo();
        }
        // Arnés: los dos jugadores se colocan cara a cara, ya con el mundo del
        // anfitrion cargado y sin caerse desde el aire. El anfitrion usa su
        // spawn; el cliente se pone al lado del anfitrion cuando llega su
        // primer paquete.
        if let Some(este) = self.encuentro {
            if self.captura_t > 1.0 && !self.muerto {
                if self.plano {
                    // Posiciones absolutas: los dos salen del mismo sitio aunque
                    // el mundo del cliente traiga otro spawn.
                    let x = if este { 125.0 } else { 131.0 };
                    self.jugador.set_pos(x, 128.0, 32.0 + 1.0 + 1.62);
                    self.jugador.x_rot = 0.0;
                    self.jugador.y_rot = if este { 90.0 } else { -90.0 };
                    if self.captura_t > 4.5 {
                        self.encuentro = None;
                    }
                } else if este {
                    self.encuentro = None;
                    let (sx, sy, _) = self.spawn;
                    let (x, y) = (sx as f32 - 3.0, sy as f32);
                    let suelo = altura_superficie(&self.nivel, x, y) as f32;
                    self.jugador.set_pos(x, y, suelo + 1.0 + 1.62);
                    self.jugador.x_rot = 0.0;
                    self.jugador.y_rot = 90.0;
                } else if let Some(h) = self.otros.iter().find(|o| o.j.id == 0) {
                    self.encuentro = None;
                    let (x, y, z) = (h.j.x + 7.0, h.j.y, h.j.z);
                    self.jugador.set_pos(x, y, z);
                    self.jugador.x_rot = 0.0;
                    self.jugador.y_rot = -90.0;
                }
            }
        }
        // Arnés: RD_DANO aplica los daños programados una sola vez cada uno.
        if !self.dano_arnes.is_empty() {
            let mut quedan = Vec::new();
            let mut aplicar = Vec::new();
            for par in std::mem::take(&mut self.dano_arnes) {
                if self.captura_t >= par.0 {
                    aplicar.push(par.1);
                } else {
                    quedan.push(par);
                }
            }
            self.dano_arnes = quedan;
            for n in aplicar {
                if !self.muerto {
                    self.dano_jugador(n);
                }
            }
        }
        // Arnés: un bloque a 2 da al frente a los 2 s (RD_PONER_SEG lo cambia),
        // por el mismo camino que un clic (set en el nivel y aviso a la red).
        let poner_seg = std::env::var("RD_PONER_SEG")
            .ok()
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(2.0);
        if self.poner && !self.puesto && self.captura_t > poner_seg {
            self.puesto = true;
            let yaw = self.jugador.y_rot.to_radians();
            let (ax, ay) = (yaw.sin(), -yaw.cos());
            // 3 delante y 2 a la derecha: se ve sin tapar a nadie.
            let x = self.jugador.x.round() as i32
                + (3.0 * ax).round() as i32
                + (2.0 * ay).round() as i32;
            let y = self.jugador.y.round() as i32
                + (3.0 * ay).round() as i32
                - (2.0 * ax).round() as i32;
            let z = (self.jugador.z - 1.62).floor() as i32;
            let id = tiles::LADRILLO;
            if self.nivel.set(x, y, z, id) {
                self.red_bloque((x, y, z), id);
            }
        }
        for _ in 0..steps {
            self.nivel.tick();
            for o in self.otros.iter_mut() {
                tick_otro(o);
            }
            // Contadores de Mob.tick que usa el HUD (parpadeo y temblor).
            self.invulnerable = (self.invulnerable - 1).max(0);
            self.hurt_time = (self.hurt_time - 1).max(0);
            self.ticks = self.ticks.wrapping_add(1);
            // l.java: con el boton mantenido, b(0)/b(1) se repite cada
            // 5 ticks (timer.a / 4.0f = 20 / 4), sin depender de los fps.
            if es_familia_014(self.version) || es_supervivencia(self.version) || es_tardia(self.version) {
                self.repetir_en_tick();
            }
            // Inventory.tick: popTime baja uno por tick.
            for p in self.inv_pop.iter_mut() {
                if *p > 0 {
                    *p -= 1;
                }
            }
            // particulas
            for p in self.particulas.iter_mut() {
                p.tick(&self.nivel);
            }
            self.particulas.retain(|p| !p.borrada);
            // 0.27: con la lluvia activa el jar lanza 50 gotas por tick en un
            // cuadrado de +-4 bloques, solo si la superficie queda a +-4 de la
            // altura del jugador.
            self.tick_lluvia();
            // l.java: la mano sube o baja 0,4 por tick hasta 1/0 y el vaiven
            // dura 7 ticks; el bloque solo cambia cuando ya esta abajo.
            // Romper mantenido: un paso por tick sobre el bloque apuntado.
            if es_supervivencia(self.version)
                && self.mouse_repeat == Some(MouseButton::Left)
                && !self.pausa
                && !self.muerto
            {
                self.avanzar_romper();
                self.reconstruir_cambios();
            }
            if es_supervivencia(self.version) || es_tardia(self.version) {
                self.mano_d = self.mano_c;
                if self.mano_f {
                    self.mano_e += 1;
                    if self.mano_e == 7 {
                        self.mano_e = 0;
                        self.mano_f = false;
                    }
                }
                let objetivo = if self.pintura == self.mano_tile { 1.0 } else { 0.0 };
                self.mano_c += (objetivo - self.mano_c).clamp(-0.4, 0.4);
                if self.mano_c < 0.1 {
                    self.mano_tile = self.pintura;
                }
            }
            // 0.24/0.25: los objetos sueltos caen, giran y se recogen.
            for it in self.items.iter_mut() {
                if it.tomando < 0 {
                    it.tick(&self.nivel);
                }
            }
            self.items.retain(|it| !it.borrado);
            self.recoger_items();
            // 0.27: la mecha de la TNT. Al llegar a cero explota en su centro y
            // suelta 100 particulas de terreno con su propia textura.
            let mut tnts = std::mem::take(&mut self.tnts);
            let mut explotar = Vec::new();
            for t in tnts.iter_mut() {
                if t.tick(&self.nivel) {
                    explotar.push((t.x, t.y, t.z));
                } else {
                    // PrimedTnt.tick: cada tick que no explota suelta una
                    // SmokeParticle en y+0,6 (la vertical del port es z).
                    self.particulas
                        .push(Particula::nueva_humo(t.x, t.y, t.z + 0.6));
                }
            }
            for (x, y, z) in explotar {
                self.explotar(x, y, z);
                for _ in 0..100 {
                    let gx = rand_gauss() * 4.0 / 4.0;
                    let gy = rand_gauss() * 4.0 / 4.0;
                    let gz = rand_gauss() * 4.0 / 4.0;
                    let l = (gx * gx + gy * gy + gz * gz).sqrt().max(1e-4);
                    self.particulas.push(Particula::nueva_terreno(
                        x + gx,
                        y + gy,
                        z + gz,
                        gx / l / l,
                        gy / l / l,
                        gz / l / l,
                        tiles::textura_particula(tiles::TNT),
                        // Tile.am de la TNT: su constructor no llama a
                        // a(SoundType,...), asi que la gravedad es 0.
                        0.0,
                    ));
                }
            }
            // `explotar` encadena TNT nuevas en self.tnts; se suman a las que
            // venian del tick en vez de pisarlas.
            tnts.extend(std::mem::take(&mut self.tnts));
            tnts.retain(|t| !t.borrado);
            self.tnts = tnts;
            // zombis y mobs de Survival Test
            self.golpe_t = (self.golpe_t - 1.0 / TPS).max(0.0);
            let mut i = 0;
            while i < self.zombis.len() {
                // Escena de captura: los mobs se quedan donde y como se
                // colocaron, sin IA ni animacion de por medio.
                if std::env::var_os("RD_SMOKE_FOTO").is_some() {
                    i += 1;
                    continue;
                }
                if es_supervivencia(self.version) || es_tardia(self.version) {
                    // Mob.tick + BasicAI: agua/lava por la caja encogida y
                    // agua en la cara con el bloque a `y + 0.12` del jar.
                    let bb = self.zombis[i].e.bb;
                    let (agua, lava) = self.liquidos(&bb);
                    let (mx, my, mz) =
                        (self.zombis[i].e.x, self.zombis[i].e.y, self.zombis[i].e.z);
                    let off = self.zombis[i].altura_jar();
                    let bajo_agua = self.nivel.get(
                        mx.floor() as i32,
                        my.floor() as i32,
                        (mz + off + 0.12).floor() as i32,
                    ) == tiles::AGUA;
                    if !self.muerto {
                        let (px, py, pz) = (self.jugador.x, self.jugador.y, self.jugador.z);
                        // attackTarget del jar: None = el jugador, Some(id) =
                        // el mob que le pego. Si ya no existe, se suelta.
                        let mut obj_idx = self.zombis[i].objetivo.and_then(|id| {
                            self.zombis
                                .iter()
                                .position(|o| o.id == id && o.salud > 0)
                        });
                        if self.zombis[i].objetivo.is_some() && obj_idx.is_none() {
                            self.zombis[i].objetivo = None;
                            self.zombis[i].atacando = false;
                        }
                        let (tx, ty, tz, toff) = match obj_idx {
                            Some(j) => {
                                let o = &self.zombis[j];
                                (o.e.x, o.e.y, o.e.z, o.altura_jar())
                            }
                            None => (px, py, pz, 0.0),
                        };
                        let (tdx, tdy, tdz) = (tx - mx, ty - my, tz + toff - (mz + off));
                        let tdist2 = tdx * tdx + tdy * tdy + tdz * tdz;
                        let (pdx, pdy, pdz) = (px - mx, py - my, pz - (mz + off));
                        let pdist2 = pdx * pdx + pdy * pdy + pdz * pdz;
                        // 0.24 mide la deteccion solo en horizontal (mob/a/c.a).
                        let pdist_h2 = pdx * pdx + pdy * pdy;
                        // attack(): level.clip entre los dos cuerpos.
                        let vision =
                            self.hay_linea_de_vista(mx, my, mz + off, tx, ty, tz + toff);
                        let mut golpe: Option<i32> = None;
                        let mut flecha = false;
                        let mut huir = false;
                        {
                            let z = &mut self.zombis[i];
                            z.no_action_time += 1;
                            // BasicAI.tick: a los 600 ticks sin accion, uno de
                            // cada 800 lo retira si el jugador esta a mas de 32
                            // bloques; si esta cerca, reinicia el contador.
                            // La 0.24 no tiene este despawn.
                            if !es_024(self.version)
                                && z.no_action_time > 600
                                && randf() * 800.0 < 1.0
                            {
                                if pdist2 < 1024.0 {
                                    z.no_action_time = 0;
                                } else {
                                    huir = true;
                                }
                            }
                            if z.attack_delay > 0 {
                                z.attack_delay -= 1;
                            }
                            if z.salud <= 0 {
                                z.jumping = false;
                                z.xxa = 0.0;
                                z.yya = 0.0;
                                z.yrot_a = 0.0;
                            } else {
                                // Sheep$1.update: con la cabeza sobre cesped
                                // empieza a pastar; mientras pasta se queda
                                // quieta, baja la cabeza y a los 60 ticks
                                // convierte el bloque en tierra (20% de
                                // recuperar la lana).
                                let mut pastando = false;
                                if z.tipo == TipoMob::Oveja {
                                    let (sr, cr) = z.rot.sin_cos();
                                    let tx = (z.e.x + sr * 0.7).floor() as i32;
                                    let ty = (z.e.y + cr * 0.7).floor() as i32;
                                    let tz = (z.e.z + off - 2.0).floor() as i32;
                                    let hierba = self.nivel.get(tx, ty, tz) == tiles::CESPED;
                                    if z.grazing {
                                        pastando = true;
                                        if !hierba {
                                            z.grazing = false;
                                        } else {
                                            z.grazing_time += 1;
                                            if z.grazing_time == 60 {
                                                self.nivel.set(tx, ty, tz, tiles::TIERRA);
                                                if randf() < 0.2 {
                                                    z.has_fur = true;
                                                }
                                            }
                                            z.xxa = 0.0;
                                            z.yya = 0.0;
                                            z.x_rot = 40.0
                                                + ((z.grazing_time / 2) % 2) as f32 * 10.0;
                                        }
                                    } else if hierba {
                                        z.grazing = true;
                                        z.grazing_time = 0;
                                    }
                                }
                                if !pastando {
                                    // BasicAI.update
                                    if randf() < 0.07 {
                                        z.xxa = (randf() - 0.5) * z.run_speed;
                                        z.yya = randf() * z.run_speed;
                                    }
                                    z.jumping = randf() < 0.01;
                                    if randf() < 0.04 {
                                        z.yrot_a = (randf() - 0.5) * 60.0;
                                    }
                                    // yRot += yRotA (el port guarda -yRot en rot).
                                    z.rot -= z.yrot_a.to_radians();
                                    z.x_rot = z.default_look_angle;
                                    // 0.24 no persigue: su AI solo gira y
                                    // golpea al jugador si ya esta cerca.
                                    if z.atacando && !es_024(self.version) {
                                        z.yya = z.run_speed;
                                        z.jumping = randf() < 0.04;
                                    }
                                    // En agua o lava salta el 80% de los ticks.
                                    if agua || lava {
                                        z.jumping = randf() < 0.8;
                                    }
                                }
                                // BasicAttackAI.doAttack; el cerdo y la oveja
                                // solo tienen la IA basica, sin ataque.
                                if !matches!(z.tipo, TipoMob::Cerdo | TipoMob::Oveja)
                                    && z.salud > 0
                                {
                                    // f7 = 16: engancha al jugador a menos de
                                    // 16 bloques y suelta a mas de 32 con 1%.
                                    // 0.24: mob/a/c.a(entity) engancha a 8
                                    // bloques (f2*f2 < 64); 0.25 sube a 16.
                                    // 0.25+: engancha a menos de 16 bloques
                                    // (3D) y suelta a mas de 32 con 1%.
                                    // 0.24: solo a menos de 8 bloques en
                                    // horizontal y no suelta el objetivo.
                                    if !z.atacando
                                        && if es_024(self.version) {
                                            pdist_h2 < 64.0
                                        } else {
                                            pdist2 < 256.0
                                        }
                                    {
                                        z.atacando = true;
                                    }
                                    if !es_024(self.version)
                                        && z.atacando
                                        && tdist2 > 1024.0
                                        && randf() < 0.01
                                    {
                                        z.atacando = false;
                                        z.objetivo = None;
                                        obj_idx = None;
                                    }
                                    if z.atacando && (!es_024(self.version) || pdist_h2 < 64.0) {
                                        let dist = tdist2.sqrt();
                                        // yRot = atan2(dz,dx) - 90 y
                                        // xRot = -atan2(dy, dist3D). En el port
                                        // x/y son el plano horizontal y z la altura,
                                        // asi que el yaw sale de x/y y el pitch de z.
                                        let (rot, pitch) = rumbo_hacia(tdx, tdy, tdz);
                                        z.rot = rot;
                                        z.x_rot = pitch;
                                        if dist < 2.0 && z.attack_delay == 0 && vision {
                                            z.attack_time = 5;
                                            z.attack_delay = 10 + (randf() * 20.0) as i32;
                                            golpe = Some(if es_024(self.version) {
                                                // mob/a/c.b: nextInt(4)+nextInt(4)+1.
                                                (randf() * 4.0) as i32
                                                    + (randf() * 4.0) as i32
                                                    + 1
                                            } else {
                                                (((randf() + randf()) / 2.0) * z.damage as f32
                                                    + 1.0) as i32
                                            });
                                        }
                                    }
                                    // Skeleton$1.tick: flecha cada 30 ticks.
                                    if z.tipo == TipoMob::Esqueleto
                                        && !es_024(self.version)
                                        && z.salud > 0
                                        && z.atacando
                                        && randf() * 30.0 < 1.0
                                    {
                                        flecha = true;
                                    }
                                }
                            }
                        }
                        if flecha {
                            self.disparar_mob(i);
                        }
                        if let Some(dano) = golpe {
                            match obj_idx {
                                Some(j) => {
                                    let (ox, oy) = (self.zombis[j].e.x, self.zombis[j].e.y);
                                    self.zombis[j].hurt(dano, Some((mx - ox, my - oy)));
                                    let (id_at, tipo_at) =
                                        (self.zombis[i].id, self.zombis[i].tipo);
                                    let tipo_vic = self.zombis[j].tipo;
                                    // BasicAttackAI.hurt: si el agresor es de
                                    // otra clase pasa a ser el objetivo (los
                                    // esqueletos no se pelean entre si).
                                    if !es_024(self.version)
                                        && tipo_at != tipo_vic
                                        && !matches!(tipo_vic, TipoMob::Cerdo | TipoMob::Oveja)
                                    {
                                        self.zombis[j].atacando = true;
                                        self.zombis[j].objetivo = Some(id_at);
                                    }
                                    self.zombis[i].no_action_time = 0;
                                    if self.zombis[j].salud <= 0 {
                                        self.matar_mob(j, Asesino::Mob);
                                    }
                                }
                                None => {
                                    self.dano_jugador_desde(dano, Some((mx, my)));
                                    self.zombis[i].no_action_time = 0;
                                }
                            }
                            // Creeper$1.attack: ademas del golpe se hace 4 de
                            // dano en 0.24 y 6 desde 0.25, empujado lejos de
                            // la victima.
                            if self.zombis[i].tipo == TipoMob::Creeper {
                                let (ox, oy) = match obj_idx {
                                    Some(j) => (self.zombis[j].e.x, self.zombis[j].e.y),
                                    None => (self.jugador.x, self.jugador.y),
                                };
                                let auto_dano = if es_024(self.version) { 4 } else { 6 };
                                self.zombis[i].hurt(auto_dano, Some((ox - mx, oy - my)));
                                if self.zombis[i].salud <= 0 {
                                    // El agresor del autogolpe es la victima.
                                    self.matar_mob(
                                        i,
                                        if obj_idx.is_some() {
                                            Asesino::Mob
                                        } else {
                                            Asesino::Jugador
                                        },
                                    );
                                }
                            }
                        }
                        if huir {
                            self.zombis.swap_remove(i);
                            continue;
                        }
                    }
                    self.zombis[i].tick_survival(&self.nivel, agua, lava, bajo_agua);
                    self.sonar_paso_mob(i);
                    // Mob.hurt -> die: el premio se da al morir y el mob se
                    // queda 20 ticks tendido antes de beforeRemove.
                    if self.zombis[i].salud <= 0 && !self.zombis[i].premiado {
                        // Muerte por lava o ahogo: hurt(null, n).
                        self.matar_mob(i, Asesino::Nadie);
                    }
                    if self.zombis[i].salud <= 0 && self.zombis[i].death_time > 20 {
                        self.before_remove(i);
                        self.zombis.swap_remove(i);
                        continue;
                    }
                    // BasicAI.tick: el empuje va despues de travel.
                    self.empujar(i);
                } else {
                    self.zombis[i].tick_con(&self.nivel, Fisica::ZOMBI_LEGACY);
                    self.sonar_paso_mob(i);
                }
                if self.zombis[i].e.z < -100.0 {
                    self.zombis.swap_remove(i);
                } else {
                    i += 1;
                }
            }
            // Aparicion periodica: cada 4 s un intento, con el tope dentro de
            // `intentar_spawn_mobs`. La foto y el arnes de captura no la usan.
            if (es_030_s(self.version) || es_030_c(self.version))
                && std::env::var_os("RD_SMOKE_FOTO").is_none()
            {
                self.intentar_spawn_030();
            } else if es_tardia(self.version) && std::env::var_os("RD_SMOKE_FOTO").is_none() {
                // 0.28/0.29 creativo: solo ovejas.
                self.intentar_spawn_ovejas();
            } else if es_supervivencia(self.version)
                && std::env::var_os("RD_SMOKE_FOTO").is_none()
            {
                // Level.tick llama a maybeSpawnMobs todos los ticks, no cada 4 s.
                self.intentar_spawn_survival();
            }
            self.resolver_flechas();
            if self.muerto {
                // Player.die no para la fisica: el cadaver cae y se desliza, y
                // la camara lo sigue (con la caja de 0.2 y el ojo a 0.1).
                self.death_t += 1;
                self.jugador.tick_con(&self.nivel, 0.0, 0.0, false, false, false, true);
                if reset_mantenido {
                    self.reiniciar_supervivencia();
                }
            } else if version_13a {
                let reinicio = self.reinicio_presionado;
                // 0.13a-0.23a consumen el salto al pulsar (input.c): mantener
                // espacio no repite el salto. 0.24+ usan el `jumping` continuo
                // del AI y si vuelven a saltar al aterrizar con la tecla
                // apretada.
                let salto = if es_supervivencia(self.version) || es_tardia(self.version) {
                    jump
                } else {
                    self.salto_presionado
                };
                self.jugador.tick_con(
                    &self.nivel,
                    f,
                    s,
                    salto,
                    jump,
                    // 0.0.13a reinicia en un punto al azar; desde 0.0.14a el
                    // punto es siempre el spawn del mundo, asi que alli no se
                    // pasa por resetPos.
                    reinicio && es_13a(self.version),
                    true,
                );
                if reinicio && es_familia_014(self.version) {
                    let (sx, sy, sz) = self.spawn;
                    self.jugador
                        .nacer_en(&self.nivel, sx as i32, sy as i32, sz as i32);
                }
                self.salto_presionado = false;
                self.reinicio_presionado = false;
            } else {
                self.jugador.tick(
                    &self.nivel,
                    f,
                    s,
                    jump,
                    reset_mantenido,
                );
            }
            // Mob.tick: aire bajo el agua y dano al agotarse.
            self.actualizar_aire();
            // 0.24: dano por caida al aterrizar.
            self.actualizar_caida();
            // Entity.move: pasos sobre el bloque que hay bajo los pies.
            self.actualizar_pasos();
        }
        let t_perf1 = Instant::now();
        // LevelRenderer.updateDirtyChunks: una vez por frame, despues de todos
        // los ticks, para que la hierba/arbustos cambiados por el nivel se vean.
        self.reconstruir_cambios();
        let t_perf2 = Instant::now();
        // Careo: la camara fija manda antes del pick (igual que el parche del
        // original, que reescribe player.x/y/z dentro de render antes de pick).
        self.jugador.careo_fijar();
        // RubyDung.pick: se recalcula cada frame con la camara interpolada.
        let a = (self.tick_acc * TPS).clamp(0.0, 1.0);
        let camara = self.jugador.camara(a);
        self.hit = self.raycast(camara);

        self.fps_frames += 1;
        if self.fps_t.elapsed().as_millis() >= 500 {
            self.fps = (self.fps_frames as f64 * 1000.0 / self.fps_t.elapsed().as_millis() as f64).round() as u32;
            self.fps_frames = 0;
            if std::env::var_os("RD_LOG_FPS").is_some() {
                println!("FPS {} ticks={}", self.fps, self.ticks);
            }
            self.fps_t = Instant::now();
            if self.modo == Modo::Clasico {
                // Minecraft.run: "N fps, N chunk updates" y se pone a cero el
                // contador cada segundo. La version va encima, en (2,2).
                self.actualizar_hud();
                self.chunk_updates = 0;
            }
            if std::env::var("RD_LOG_POS").is_ok() {
                println!("POS {:.3} fondo={:.3} alto={:.3} yaw={:.3} pitch={:.3}",
                    self.jugador.x, self.jugador.y, self.jugador.z,
                    self.jugador.y_rot, self.jugador.x_rot);
            }
        }

        let (sy, cy) = self.jugador.y_rot.to_radians().sin_cos();
        let mut pitch = self.jugador.x_rot.to_radians();
        let yaw = self.jugador.y_rot.to_radians();
        let (sp, cp) = pitch.sin_cos();
        // Ejes de la camara en orden (x, arriba, fondo). La derecha depende solo
        // del yaw; con la proyeccion de fwd se degeneraba al mirar a 90 grados.
        let fwd = [sy * cp, sp, -cy * cp];
        let der = [cy, 0.0, sy];
        let arr = [
            der[1] * fwd[2] - der[2] * fwd[1],
            der[2] * fwd[0] - der[0] * fwd[2],
            der[0] * fwd[1] - der[1] * fwd[0],
        ];
        // El renderer ya resta 0.3 detras del ojo (glTranslatef(0,0,-0.3) del
        // original); no hay que adelantarlo aqui. La posicion va interpolada
        // entre el tick anterior y el actual, como moveCameraToPlayer(a).
        let mut eye = [camara[0], camara[2], camara[1]];
        // a/d.b de 0.24+: balanceo de la vista al andar y por la velocidad
        // vertical. La opcion bobView de 0.28+ lo apaga; en 0.24/0.25 no hay
        // pantalla de opciones, pero el valor nace encendido como el jar.
        let mut roll_bob = 0.0f32;
        if (es_supervivencia(self.version) || es_tardia(self.version)) && self.bobbing {
            let wd = self.jugador.walk_dist_o
                + (self.jugador.walk_dist - self.jugador.walk_dist_o) * a;
            let bob = self.jugador.bob_o + (self.jugador.bob - self.jugador.bob_o) * a;
            let tilt = self.jugador.tilt_o + (self.jugador.tilt - self.jugador.tilt_o) * a;
            let s = (wd * std::f32::consts::PI).sin();
            let c = (wd * std::f32::consts::PI).cos();
            let desplazamiento = s * bob * 0.5;
            let subida = -(c * bob).abs();
            eye[0] += der[0] * desplazamiento + arr[0] * subida;
            eye[1] += der[1] * desplazamiento + arr[1] * subida;
            eye[2] += der[2] * desplazamiento + arr[2] * subida;
            roll_bob = (s * bob * 3.0).to_radians();
            let pitch_bob = (wd * std::f32::consts::PI + 0.2).cos();
            pitch += ((pitch_bob * bob).abs() * 5.0).to_radians();
            pitch += tilt.to_radians();
        }

        // Particulas como quads de cara a la camara (malla dinamica)
        let mut pv: Vec<Vertex> = Vec::new();
        let mut pi: Vec<u32> = Vec::new();
        let mut pv_fondo: Vec<Vertex> = Vec::new();
        let mut pi_fondo: Vec<u32> = Vec::new();
        let mut pv_alfa: Vec<Vertex> = Vec::new();
        let mut pi_alfa: Vec<u32> = Vec::new();
        let mut pv_alfa_fondo: Vec<Vertex> = Vec::new();
        let mut pi_alfa_fondo: Vec<u32> = Vec::new();
        for p in &self.particulas {
            let lit = self.nivel.is_lit(p.x as i32, p.y as i32, p.z as i32);
            // Humo y gotas de 0.27 van a particles.png; el resto al atlas de
            // terreno. Cada grupo tiene su propio pase porque el alfa sale de
            // la textura.
            let (verts, idx) = if p.usa_particulas() {
                if lit {
                    (&mut pv_alfa, &mut pi_alfa)
                } else {
                    (&mut pv_alfa_fondo, &mut pi_alfa_fondo)
                }
            } else if lit {
                (&mut pv, &mut pi)
            } else {
                (&mut pv_fondo, &mut pi_fondo)
            };
            p.vertices(a, der, arr, verts, idx);
        }
        // Items: el cubo de 0.25 del jar, con su pase aditivo en otra lista.
        let mut pv_brillo: Vec<Vertex> = Vec::new();
        let mut pv_brillo_fondo: Vec<Vertex> = Vec::new();
        for it in &self.items {
            let (lista, lista_b) = if self.nivel.is_lit(it.x as i32, it.y as i32, it.z as i32) {
                (&mut pv, &mut pv_brillo)
            } else {
                (&mut pv_fondo, &mut pv_brillo_fondo)
            };
            it.vertices(a, false, lista);
            it.vertices(a, true, lista_b);
        }
        // TNT encendida: cubo de 0.98 con sus texturas, como PrimedTnt.render.
        // `vertices` da 4 vertices por cara; antes se metian en la lista de
        // particulas sin sus indices, asi que el cubo texturado no se dibujaba
        // y solo quedaba el pase aditivo (el "glow").
        for t in &self.tnts {
            let (lista, indices) = if self.nivel.is_lit(t.x as i32, t.y as i32, t.z as i32) {
                (&mut pv, &mut pi)
            } else {
                (&mut pv_fondo, &mut pi_fondo)
            };
            let base = lista.len() as u32;
            t.vertices(a, lista);
            for cara in 0..6u32 {
                let b = base + cara * 4;
                indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        }
        // Segundo pase aditivo de PrimedTnt.render: cubo blanco con alfa.
        let mut tnt_alfa: Vec<Vertex> = Vec::new();
        for t in &self.tnts {
            t.vertices_alfa(a, &mut tnt_alfa);
        }
        // Lluvia de 0.27: quads verticales en el anillo de 11x11.
        let mut lluvia_v: Vec<Vertex> = Vec::new();
        self.vertices_lluvia(a, &mut lluvia_v);

        // Zombis con el modelo de la piel, separados por luz como el original:
        // los claros van antes de la capa 1 y los oscuros dentro de su niebla.
        // La posicion se interpola con la fraccion de tick que sobra, como el
        // partialTicks del original.
        let smoke = std::env::var_os("RD_SMOKE").is_some();
        if smoke {
            // Un zombi a tres bloques de la camara, siempre en la lista clara:
            // asi el test recorre el camino que fallaba (modelo -> niebla).
            if let Some(z0) = self.zombis.first_mut() {
                let (x, y, z) = (
                    camara[0] + sy * cp * 3.0,
                    camara[1] - cy * cp * 3.0,
                    camara[2] + sp * 3.0 - 1.5,
                );
                z0.e.set_pos(x, y, z);
                z0.e.xo = x;
                z0.e.yo = y;
                z0.e.zo = z;
            }
        }
        // Un mob de 0.24/0.25 gasta como mucho 216 vertices (6 cubos x 6 caras
        // x 6 vertices). Reservar de antemano evita reasignar el vector en cada
        // fotograma cuando hay muchos mobs.
        let tope_mobs = self.zombis.len() * 216;
        let mut mv: Vec<[f32; 6]> = Vec::with_capacity(tope_mobs);
        let mut mv_fondo: Vec<[f32; 6]> = Vec::with_capacity(tope_mobs);
        // Destello de dano: el jar redibuja el mob herido en un segundo pase
        // aditivo. Van en sus propias listas porque el pase cambia el pipeline.
        let mut mv_brillo: Vec<[f32; 6]> = Vec::new();
        let mut mv_brillo_fondo: Vec<[f32; 6]> = Vec::new();
        // 0.24/0.25: el objeto en la mano. En el jar se dibuja despues del
        // mundo con la MISMA matriz de camara, que alli va 0.3 bloques detras
        // del ojo (glTranslatef(0,0,-0.3)), asi que se calcula desde `eye_gl`.
        // 0.28-0.30 comparten el mismo render de mano (`l.java`).
        if es_supervivencia(self.version) || es_tardia(self.version) {
            let eye_gl = [
                eye[0] - fwd[0] * 0.3,
                eye[1] - fwd[1] * 0.3,
                eye[2] - fwd[2] * 0.3,
            ];
            let cam = ManoCam::nuevo(self.mano_c, self.mano_d, self.mano_e, self.mano_f, a);
            let luz = if self.nivel.is_lit(
                self.jugador.x as i32,
                self.jugador.y as i32,
                self.jugador.z as i32,
            ) {
                1.0
            } else {
                0.5
            };
            if self.mano_tile == 0 {
                mano_brazo(&cam, eye_gl, der, arr, fwd, &mut mv);
            } else {
                mano_bloque(self.mano_tile, &cam, eye_gl, der, arr, fwd, luz, &mut pv, &mut pi);
            }
        }
        // Los demas jugadores de la red, con el modelo humanoide y su piel.
        // En 0.24-0.30 usan el mismo pase que los mobs: inclinacion y destello
        // al recibir dano, y desplome al morir.
        for o in self.otros.iter() {
            let claro = self.nivel.is_lit(o.z.e.x as i32, o.z.e.y as i32, o.z.e.z as i32);
            let destino = if claro { &mut mv } else { &mut mv_fondo };
            if es_supervivencia(self.version) || es_tardia(self.version) {
                o.z.vertices_survival(a, 1.0, destino);
                if o.z.invulnerable > o.z.invulnerable_max - 10 {
                    let brillo = if claro {
                        &mut mv_brillo
                    } else {
                        &mut mv_brillo_fondo
                    };
                    o.z.vertices_survival(a, 1.0, brillo);
                }
            } else {
                o.z.vertices(a, destino);
            }
        }
        // 0.24/0.25 dibujan el modelo del jar (Mob.render + d/h, d/d, d/c, d/k);
        // las preclasicas conservan la ruta de siempre.
        // 0.24-0.30 usan Mob.render; las Classic anteriores conservan la
        // ruta de `character.a`. La familia creativa tambien necesita el
        // modelo del jar para la oveja (graze, patas y lana).
        let superv = es_supervivencia(self.version) || es_tardia(self.version);
        for (i, z) in self.zombis.iter().enumerate() {
            let claro = (smoke && i == 0)
                || self.nivel.is_lit(z.e.x as i32, z.e.y as i32, z.e.z as i32);
            // `invulnerableTime > invulnerableDuration - 10` del jar: el
            // destello dura los 10 primeros ticks de invulnerabilidad (30 en
            // 0.24-0.27 y 20 en 0.28+).
            let destello = superv && z.invulnerable > z.invulnerable_max - 10;
            let destino = if claro { &mut mv } else { &mut mv_fondo };
            // Creeper.getBrightness existe en 0.24-0.30 (incluida la 0.27,
            // que antes se quedaba sin pulso).
            let pulso = if z.tipo == TipoMob::Creeper
                && (es_supervivencia(self.version) || es_tardia(self.version))
            {
                crate::entity::brillo_creeper(z.salud, z.tick_count as f32 + a)
            } else {
                1.0
            };
            if superv {
                z.vertices_survival(a, pulso, destino);
            } else {
                z.vertices(a, destino);
            }
            if destello {
                let brillo = if claro { &mut mv_brillo } else { &mut mv_brillo_fondo };
                z.vertices_survival(a, 1.0, brillo);
            }
        }
        let t_perf3 = Instant::now();

        // Classic renderHit: en modo pintar el velo va en la casilla donde
        // caeria el bloque, no en la apuntada.
        // renderHit con mode 1: el preview va en la casilla contigua y dibuja
        // el bloque elegido, no el velo blanco del modo romper.
        // 0.24/0.25 no dibujan la seleccion blanca: LevelRenderer.pick no
        // tiene renderHit y el HUD no resalta el bloque apuntado.
        let mut hit = if es_supervivencia(self.version) {
            None
        } else {
            self.hit
        };
        let mut preview = None;
        if self.modo == Modo::Clasico && self.modo_edicion && self.edit_mode == 1 {
            preview = Some(self.pintura);
            if let Some(((x, y, z), n)) = hit {
                hit = Some(((x + n.0, y + n.1, z + n.2), n));
            }
        }
        // En 0.24-0.30 la linea va en el HUD del jar; el overlay suelto "FPS N"
        // de las Classic no debe duplicarla.
        let fps = if self.show_fps && !es_supervivencia(self.version) && !es_tardia(self.version) {
            Some(self.fps)
        } else {
            None
        };
        // La swapchain y la GUI tienen que medir lo mismo que la ventana. Si el
        // evento Resized no llega (DPI al 125 %, maximizar, cambio de escala),
        // el HUD se colocaba con un alto que no era el del lienzo y la barra
        // rapida quedaba fuera de la pantalla. Aqui se corrige antes de pintar.
        // En Android la ventana miente: dice 1080x2400 con el telefono en
        // horizontal y el lienzo es 2400x1080. Alli manda el swapchain, y de eso
        // se encarga render(): copiar inner_size dejaba la GUI cortada.
        #[cfg(not(target_os = "android"))]
        if let (Some(r), Some(w)) = (&mut self.renderer, &self.window) {
            let size = w.inner_size();
            let (nw, nh) = (size.width.max(1), size.height.max(1));
            if nw != r.config.width || nh != r.config.height {
                r.config.width = nw;
                r.config.height = nh;
                r.surface.configure(&r.device, &r.config);
            }
        }
        // El HUD de Classic se refresca cada frame: las coordenadas del extra
        // tienen que seguir al jugador, no esperar al contador de medio segundo.
        if self.modo == Modo::Clasico {
            self.actualizar_hud();
        }
        // Nombre solo del jugador apuntado, como NetworkPlayer.renderHover del
        // jar: ancla en ojo + 0.8 (pies + 2.42), escala 0.05 por pixel de
        // fuente, sombra gris 0x505050 y amarillo puro solo para Notch.
        let mut nombres_hud: Vec<crate::render::NombreHud> = Vec::new();
        if let Some(EntidadApuntada::Otro(i)) = self.entidad_apuntada(a) {
            if let (Some(o), Some(r)) = (self.otros.get(i), &self.renderer) {
                let ww = r.config.width.max(1) as f32;
                let hh = r.config.height.max(1) as f32;
                let gui_ancho = ww * 240.0 / hh;
                let eye = [camara[0], camara[2], camara[1]];
                let yaw = self.jugador.y_rot.to_radians();
                let pitch = self.jugador.x_rot.to_radians();
                let px = o.z.e.xo + (o.z.e.x - o.z.e.xo) * a;
                let py = o.z.e.yo + (o.z.e.y - o.z.e.yo) * a;
                let pz = o.z.e.zo + (o.z.e.z - o.z.e.zo) * a + 2.42;
                if let Some((gx, gy, esc)) =
                    proyectar_nombre_escala(eye, yaw, pitch, [px, pz, py], ww / hh, gui_ancho)
                {
                    let texto = limpiar_codigos_nombre(&o.j.nombre);
                    let amarillo = texto.eq_ignore_ascii_case("Notch");
                    nombres_hud.push(crate::render::NombreHud {
                        sombra: texto.clone(),
                        texto,
                        x: gx,
                        y: gy,
                        esc,
                        amarillo,
                    });
                }
            }
        }
        if let Some(r) = &mut self.renderer {
            r.hud_nombres = nombres_hud;
        }
        // Botones del telefono: la geometria es la misma que usa `toque`, para
        // que el dedo pulse justo lo que se ve.
        if self.botones_tactiles {
            // Antes del prestamo mutable del renderer: la lista sale de self.
            // En pausa no se dibuja la fila de arriba: el titulo "Options" del
            // jar va en y=20 y antes tapaba esos botones.
            let teclas = if self.pausa {
                Vec::new()
            } else {
                self.teclas_tactiles()
            };
            if let Some(r) = &mut self.renderer {
                let g = crate::render::tactil_geometria(
                    r.config.width as f32,
                    r.config.height as f32,
                );
                let pulsado = |z: ZonaTactil, toques: &[(u64, ZonaTactil, (f32, f32))]| {
                    toques.iter().any(|t| t.1 == z)
                };
                r.tactil = Some(crate::render::Tactil {
                    geom: g,
                    knob: if self.stick_activo { self.dedo } else { g.stick },
                    stick_activo: self.stick_activo,
                    salto: self.keys.contains(" "),
                    romper: pulsado(ZonaTactil::Romper, &self.toques),
                    colocar: pulsado(ZonaTactil::Colocar, &self.toques),
                    teclas,
                    acciones: true,
                });
            }
        }
        if let (Some(r), Some(w)) = (&mut self.renderer, &self.window) {
            r.set_particulas(&pv, &pv_fondo, &pv_brillo, &pv_brillo_fondo);
            r.set_particulas_alpha(&pv_alfa, &pv_alfa_fondo);
            r.set_lluvia(&lluvia_v);
            r.set_tnt(&tnt_alfa);
            // 0.0.14a base: plano de nubes a nivel.alto+2 (Level.depth+2 en el
            // original, donde depth es la altura). La extension del plano usa
            // el fondo del mundo. _08 no cambio las nubes.
            r.nubes = hay_nubes(self.version)
                && std::env::var_os("RD_SMOKE_SIN_NUBES").is_none();
            // Plano de cielo de a/g.java, tambien a depth+10: (0.5,0.8,1.0) en
            // 0.0.14a-0.0.23a y Level.skyColor (0x99CCFF) desde 0.24.
            r.cielo_plano = hay_nubes(self.version);
            r.cielo_plano_color = color_cielo_plano(self.version);
            r.nubes_dim = [
                self.nivel.ancho as f32,
                self.nivel.alto as f32,
                self.nivel.fondo as f32,
            ];
            // 0.0.13a_03 elige GL_EXP: agua 0.02/0.02/0.2 con densidad 0.1,
            // lava 0.6/0.1/0 con densidad 2.0. Antes de 13a la niebla de lava
            // era naranja y menos densa; el resto de Classic conserva la niebla
            // oscura normal del port.
            // 0.0.14a base: niebla lineal azul 0->1024 en el pase iluminado
            // (K por defecto del original, c=0) y exponencial 0.01 con
            // (14,11,10) en el oscuro. Bajo agua/lava usa los mismos
            // colores/densidades que 0.0.13a, como setupFog del original.
            let es_014 = es_familia_014(self.version);
            let niebla_blanca =
                es_familia_014(self.version) && self.version != "c0.0.14a";
            if es_supervivencia(self.version) || es_tardia(self.version) {
                // 0.24/0.25 (l.java) y 0.28-0.30 (l.java): fogColor 0xFFFFFF mezclado hacia
                // skyColor 0x99CCFF con 1-(1/(4-e))^0.25, niebla lineal de 0 a
                // 512>>(e<<1) y el cielo pintado con ese mismo color
                // (glClearColor). Agua y lava: color propio y GL_EXP 0.1/2.0.
                let e = if self.distancia_corta { 1.0 } else { 0.0 };
                let fin = 512.0 / (1u32 << ((e as u32) << 1)) as f32;
                let f5 = 1.0 - (1.0f32 / (4.0 - e)).powf(0.25);
                let mut color = [
                    1.0 + (0.6 - 1.0) * f5,
                    1.0 + (0.8 - 1.0) * f5,
                    1.0,
                    1.0,
                ];
                let liquido = self.jugador.liquido_en_ojos(&self.nivel);
                if liquido == Some(tiles::AGUA) {
                    color = [0.02, 0.02, 0.2, 1.0];
                } else if liquido == Some(tiles::LAVA) {
                    color = [0.6, 0.1, 0.0, 1.0];
                }
                r.cielo = [color[0], color[1], color[2]];
                r.fog_color = color;
                r.fog_color_principal = color;
                if liquido.is_some() {
                    let densidad = if liquido == Some(tiles::AGUA) { 0.1 } else { 2.0 };
                    r.fog_densidad = densidad;
                    r.fog_densidad_principal = densidad;
                    r.fog_exp_principal = 1.0;
                    r.fog_linear_principal = 0.0;
                } else {
                    r.fog_densidad = 0.0;
                    r.fog_densidad_principal = 0.0;
                    r.fog_exp_principal = 0.0;
                    r.fog_linear_principal = 1.0;
                    r.fog_start_principal = 0.0;
                    r.fog_end_principal = fin;
                }
            } else if es_13a(self.version) || es_014 || es_012a(self.version) {
                match self.jugador.liquido_en_ojos(&self.nivel) {
                    Some(tiles::AGUA) => {
                        // 0.0.16a_02 cambio la niebla submarina de blanca a
                        // indigo; las builds anteriores conservan el azul oscuro.
                        let indigo = matches!(
                            self.version,
                            "c0.0.16a_02"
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
                        );
                        r.fog_color = if indigo {
                            [0.18, 0.08, 0.42, 1.0]
                        } else {
                            [0.02, 0.02, 0.2, 1.0]
                        };
                        r.fog_densidad = 0.1;
                        r.fog_densidad_principal = 0.1;
                        r.fog_color_principal = r.fog_color;
                        r.fog_exp_principal = 1.0;
                        r.fog_linear_principal = 0.0;
                    }
                    Some(tiles::LAVA) => {
                        let (densidad, color) = fog_lava(self.version);
                        r.fog_color = color;
                        r.fog_densidad = densidad;
                        r.fog_densidad_principal = densidad;
                        r.fog_color_principal = r.fog_color;
                        r.fog_exp_principal = 1.0;
                        r.fog_linear_principal = 0.0;
                    }
                    _ => {
                        r.fog_color = [14.0 / 255.0, 11.0 / 255.0, 10.0 / 255.0, 1.0];
                        // 0.0.13a_03 usa 0.01 en el pase iluminado (antes el
                        // port le ponia 0.06).
                        r.fog_densidad = 0.01;
                        r.fog_densidad_principal = 0.0;
                        if es_014 {
                            r.fog_color_principal = if niebla_blanca {
                                [1.0, 1.0, 1.0, 1.0]
                            } else {
                                [0.5, 0.8, 1.0, 1.0]
                            };
                            r.fog_exp_principal = 0.0;
                            r.fog_linear_principal = 1.0;
                            r.fog_start_principal = 0.0;
                            r.fog_end_principal = if self.distancia_corta { 96.0 } else { 1024.0 };
                        } else {
                            r.fog_color_principal = r.fog_color;
                            r.fog_exp_principal = 1.0;
                            r.fog_linear_principal = 0.0;
                        }
                    }
                }
            } else {
                r.fog_color = [14.0 / 255.0, 11.0 / 255.0, 10.0 / 255.0, 1.0];
                // setupFog(1) de c0.0.11a, c0.0.12a_03 y c0.0.13a_03: 0.01 (el
                // port usaba 0.06, la densidad de las builds RubyDung).
                r.fog_densidad = 0.01;
                r.fog_densidad_principal = 0.0;
                r.fog_color_principal = r.fog_color;
                r.fog_exp_principal = 1.0;
                r.fog_linear_principal = 0.0;
            }
            // c0.0.12a-0.23a: la F del jar recorta el mundo a la distancia
            // elegida (256/128/64/32, el 256/(1<<paso) de LevelRenderer).
            // El port acerca el plano lejano de la camara a esa distancia en
            // vez de descartar chunks enteros: los bordes de chunk no tienen
            // caras y saltarlos abriria agujeros. La niebla lineal del pase
            // iluminado termina en el mismo borde para que el corte no se vea;
            // FAR conserva la niebla de la build. Bajo agua o lava manda la
            // niebla del liquido.
            if tiene_f_distancia(self.version) {
                let dist = distancia_dibujo_012a(self.vista);
                r.far = dist;
                // FAR conserva la niebla normal de la build; los otros tres
                // pasos la acercan al corte.
                if self.vista & 3 != 0 && self.jugador.liquido_en_ojos(&self.nivel).is_none() {
                    r.fog_color_principal = [r.cielo[0], r.cielo[1], r.cielo[2], 1.0];
                    r.fog_exp_principal = 0.0;
                    r.fog_linear_principal = 1.0;
                    r.fog_start_principal = dist * 0.55;
                    r.fog_end_principal = dist;
                }
            } else {
                // 0.24-0.30: el plano lejano del jar es 512 >> (e << 1).
                r.far = if (es_supervivencia(self.version) || es_tardia(self.version))
                    && self.distancia_corta
                {
                    128.0
                } else {
                    512.0
                };
            }
            r.hit_preview = preview;
            // Overlay de rotura: la grieta es (f + parcial - 1) / dureza y el
            // jar dibuja la textura 240 + (int)(h * 10) mientras se pica.
            r.destroy = None;
            if es_supervivencia(self.version) {
                if let Some((dx, dy, dz)) = self.romper_pos {
                    let parcial = (self.tick_acc * TPS).clamp(0.0, 1.0);
                    let tex = App::grieta_textura(
                        self.romper_prog,
                        parcial,
                        tiles::dureza(self.nivel.get(dx, dy, dz)),
                    );
                    if let Some(t) = tex {
                        r.destroy = Some(((dx, dy, dz), t));
                    }
                }
            }
            // Extras de instancia: coordenadas en las versiones sin HUD propio
            // (F3) y captura de pantalla (F2).
            r.coords = if self.modo != Modo::Clasico && self.show_fps && self.extra_coords {
                Some(format!(
                    "x {:.1} y {:.1} z {:.1}",
                    self.jugador.x, self.jugador.z, self.jugador.y
                ))
            } else {
                None
            };
            r.pedir_captura = self.pedir_captura;
            self.pedir_captura = false;
            // Captura secreta de la primera entrada al mundo: a segundo y medio
            // de empezar, si el mundo aun no tiene `screenshot.png` y no corre
            // ningun arnes. El renderer la guarda sin aviso y sin pisar nada.
            if !self.captura_mundo_hecha
                && self.captura_t >= 1.5
                && std::env::var_os("RD_CAPTURA").is_none()
                && std::env::var_os("RD_SMOKE").is_none()
                && std::env::var_os("RD_SMOKE_FRAMES").is_none()
            {
                self.captura_mundo_hecha = true;
                r.captura_mundo = true;
            }
            r.rayo = self.rayo_t;
            // RD_CAPTURA: uno o varios PNG a rutas fijas; se sale tras el ultimo.
            if self.captura_i < self.capturas.len() {
                let (seg, ruta) = self.capturas[self.captura_i].clone();
                if !self.captura_pedida && self.captura_t >= seg {
                    self.captura_pedida = true;
                    r.captura_ruta = Some(ruta);
                    r.pedir_captura = true;
                }
            }
            if r.captura_hecha {
                r.captura_hecha = false;
                r.captura_ruta = None;
                self.captura_i += 1;
                self.captura_pedida = false;
                if self.captura_i >= self.capturas.len() {
                    self.salir = true;
                }
            }
            // RD_SMOKE_CAPTURA guarda un frame del arnes en screenshots/ para
            // comparar el resaltado con y sin RD_HIT_BIAS (reproduccion del
            // z-fighting). Misma camara y mismo frame en las dos capturas.
            // La captura va en el ultimo frame del arnes (RD_SMOKE_FRAMES), no en
            // el cuarto: asi los mobs ya tienen el cuerpo orientado y la animacion
            // asentada.
            if smoke
                && std::env::var_os("RD_SMOKE_CAPTURA").is_some()
                && self.smoke_frames + 1 == smoke_frames()
            {
                r.pedir_captura = true;
            }
            // RD_SMOKE_CAPTURA_CADA=N: serie de capturas cada N frames, para
            // ver la IA en movimiento (persecucion, golpes y flechas).
            if smoke && std::env::var_os("RD_SMOKE_CAPTURA_CADA").is_some() {
                let n = std::env::var("RD_SMOKE_CAPTURA_CADA")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                if n > 0 && self.smoke_frames % n == 0 {
                    r.pedir_captura = true;
                }
            }
            // El original siempre enseña el bloque elegido en la esquina; desde
            // 0.0.19a ese hueco lo ocupa la barra rapida.
            r.hud_bloque = if self.hud_visible
                && self.mostrar_version
                && !es_019a(self.version)
                && !es_supervivencia(self.version)
                && !es_tardia(self.version)
                && !self.pausa
                && !self.inventario_abierto
            {
                Some(self.pintura)
            } else {
                None
            };
            // El jar pinta la cruz dentro del HUD, debajo del velo de muerte; en
            // el telefono el "+" se veia a pleno brillo sobre "Game over!" y
            // tapaba el texto. Se oculta mientras hay pantalla de muerte.
            let cruz = !self.pausa && !self.inventario_abierto && !self.muerto;
            r.mostrar_cruz = cruz;
            // La barra rapida sigue en pantalla durante la pausa (el jar solo
            // pinta el velo encima); antes se vaciaba y el HUD desaparecia.
            if (es_019a(self.version) || es_supervivencia(self.version) || es_tardia(self.version))
                && std::env::var_os("RD_SMOKE_SIN_BARRA").is_none()
            {
                r.set_hotbar(&self.hotbar, self.hotbar_sel);
            } else {
                r.set_hotbar(&[], 0);
            }
            // 0.24/0.25 no dibujan bloque en primera persona: el jar solo
            // pinta la GUI (drawGui) y no tiene ItemRenderer.
            r.mano_bloque = None;
            if es_020a(self.version) || es_tardia(self.version) {
                r.inventario_gris = es_021a(self.version);
                r.set_select_block(es_tardia(self.version));
                r.set_inventario_filas(5);
                r.set_inventario(
                    &self.inventario_ids,
                    self.inventario_sel,
                    self.inventario_abierto,
                );
            } else {
                r.set_inventario(&[], 0, false);
            }
            // Player.die: la camara rueda 40 - 8000/(deathTime + a + 200) sobre
            // el eje de la vista (a/d.java, antes de las rotaciones de mirada).
            let roll = if self.muerto && es_supervivencia(self.version) {
                let d = self.death_t as f32 + a;
                (40.0 - 8000.0 / (d + 200.0)).to_radians() + roll_bob
            } else {
                roll_bob
            };
            // popTime del inventario con la fraccion de tick, como Hud.a.
            r.hotbar_pop = std::array::from_fn(|i| {
                if self.inv_pop[i] > 0 {
                    ((self.inv_pop[i] as f32 - a) / 5.0).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            });
            if es_supervivencia(self.version) || es_tardia(self.version) {
                r.animar_liquidos();
            }
            r.render(
                eye,
                yaw,
                pitch,
                roll,
                hit,
                fps,
                &mv,
                &mv_fondo,
                &mv_brillo,
                &mv_brillo_fondo,
            );
            let t_perf4 = Instant::now();
            w.request_redraw();
            if let Some(p) = &mut self.perf {
                p.frames += 1;
                let micro = |d: std::time::Duration| d.as_secs_f64() * 1e6;
                p.total += micro(t_perf4 - t_perf0);
                p.tick += micro(t_perf1 - t_perf0);
                p.mesh += micro(t_perf2 - t_perf1);
                p.modelos += micro(t_perf3 - t_perf2);
                p.render += micro(t_perf4 - t_perf3);
                p.zombis += self.zombis.len() as f64;
                p.particulas += self.particulas.len() as f64;
                p.chunks += self.perf_chunks as f64;
            }
            if smoke && !self.smoke_fin {
                self.smoke_frames += 1;
                if self.smoke_frames >= smoke_frames() {
                    // event_loop.exit() no corta ya este cuadro: sin esta marca
                    // la linea salia dos veces en el log.
                    self.smoke_fin = true;
                    let niebla = r.chunks_fog.iter().flatten().filter(|c| c.icount > 0).count();
                    println!("SMOKE OK lit={} fog={}", mv.len(), niebla);
                    if let Some(p) = &self.perf {
                        let f = p.frames.max(1) as f64;
                        println!(
                            "PERF frames={} fps={:.1} ms/frame={:.3} tick={:.3} mesh={:.3} modelos={:.3} render={:.3} zombis={:.1} particulas={:.1} chunks_remalla={:.2}",
                            p.frames,
                            1e6 / (p.total / f),
                            p.total / f / 1000.0,
                            p.tick / f / 1000.0,
                            p.mesh / f / 1000.0,
                            p.modelos / f / 1000.0,
                            p.render / f / 1000.0,
                            p.zombis / f,
                            p.particulas / f,
                            p.chunks / f
                        );
                    }
                    event_loop.exit();
                }
            }
        }
    }
}

// ------------------------------------------- 0.24/0.25: objeto en la mano

/// Estado de `a/h` interpolado para un frame: traslacion y giros en el espacio
/// de la camara, tal como los aplica l.java (glTranslatef/glRotatef).
struct ManoCam {
    tx: f32,
    ty: f32,
    tz: f32,
    rx: f32,
    ry: f32,
}

impl ManoCam {
    fn nuevo(c: f32, d: f32, e: i32, vaiven: bool, a: f32) -> Self {
        let parcial = d + (c - d) * a;
        let f22 = 0.8f32;
        let mut m = ManoCam {
            tx: 0.0,
            ty: 0.0,
            tz: 0.0,
            rx: 0.0,
            ry: 45.0,
        };
        if vaiven {
            let f23 = (e as f32 + a) / 7.0;
            let s1 = (f23 * std::f32::consts::PI).sin();
            let s2 = (f23.sqrt() * std::f32::consts::PI).sin();
            m.tx = -s2 * 0.4;
            m.ty = (f23.sqrt() * std::f32::consts::PI * 2.0).sin() * 0.2;
            m.tz = -s1 * 0.2;
            m.ry += s2 * 80.0;
            m.rx = -s1 * 20.0;
        }
        m.tx += 0.7 * f22;
        // El descenso de la mano (glTranslatef del jar) va en Y, no en Z:
        // 0.7*0.8, -0.65*0.8 - 0.6*(1-parcial), -0.9*0.8.
        m.ty += -0.65 * f22 - (1.0 - parcial) * 0.6;
        m.tz += -0.9 * f22;
        m
    }

    /// Punto del modelo -> espacio de camara (x derecha, y arriba, -z delante).
    fn punto(&self, p: [f32; 3]) -> [f32; 3] {
        let (sx, cx) = self.rx.to_radians().sin_cos();
        let y = p[1] * cx - p[2] * sx;
        let z = p[1] * sx + p[2] * cx;
        let (sy, cy) = self.ry.to_radians().sin_cos();
        [
            p[0] * cy + z * sy + self.tx,
            y + self.ty,
            -p[0] * sy + z * cy + self.tz,
        ]
    }
}

/// Espacio de camara -> coordenadas de render (x, arriba, fondo).
fn mano_a_mundo(
    p: [f32; 3],
    eye: [f32; 3],
    der: [f32; 3],
    arr: [f32; 3],
    fwd: [f32; 3],
) -> [f32; 3] {
    [
        eye[0] + der[0] * p[0] + arr[0] * p[1] - fwd[0] * p[2],
        eye[1] + der[1] * p[0] + arr[1] * p[1] - fwd[1] * p[2],
        eye[2] + der[2] * p[0] + arr[2] * p[1] - fwd[2] * p[2],
    ]
}

// Caras del cubo en el orden de Tile.render (arriba, abajo, +x, -x, +z, -z).
const MANO_ESQ: [[[f32; 3]; 4]; 6] = [
    [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
    [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
    [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
    [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0]],
    [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]],
    [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
];
const MANO_CARA_TILE: [usize; 6] = [1, 0, 5, 4, 3, 2];
const MANO_CARA_BRILLO: [f32; 6] = [1.0, 1.0, 0.6, 0.6, 0.8, 0.8];
const MANO_CARA_UV: [[[f32; 2]; 4]; 6] = [
    [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
    [[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [0.0, 1.0]],
];

/// El bloque de la mano: `glScalef(0.4); glTranslatef(-0.5,-0.5,-0.5)` y el
/// `Tile.render` de siempre con la textura del atlas del terreno.
#[allow(clippy::too_many_arguments)]
fn mano_bloque(
    tile: u8,
    cam: &ManoCam,
    eye: [f32; 3],
    der: [f32; 3],
    arr: [f32; 3],
    fwd: [f32; 3],
    luz: f32,
    verts: &mut Vec<Vertex>,
    idx: &mut Vec<u32>,
) {
    let duv = 0.0624375f32;
    // Flores, setas y arbusto: el jar dibuja sus dos planos cruzados tambien en
    // la mano (Tile.render de la clase l), no un cubo. Con el cubo, la ventana
    // de 8x8 px recortaba la flor y la dejaba pequena y descentrada.
    if tile == tiles::ARBUSTO || tiles::es_planta(tile) {
        let tex = tiles::textura_con_025(tile, 1);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        for r in 0..2usize {
            let ang = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
            let xa = ang.sin() * 0.5;
            let ya = ang.cos() * 0.5;
            // Modelo del bloque (0..1) bajo glScalef(0.4) + translate(-0.2).
            let q = [
                ([0.5 - xa, 1.0, 0.5 - ya], [u0 + duv, v0]),
                ([0.5 + xa, 1.0, 0.5 + ya], [u0, v0]),
                ([0.5 + xa, 0.0, 0.5 + ya], [u0, v0 + duv]),
                ([0.5 - xa, 0.0, 0.5 - ya], [u0 + duv, v0 + duv]),
            ];
            let base = verts.len() as u32;
            for (p, t) in q.iter() {
                let local = [p[0] * 0.4 - 0.2, p[1] * 0.4 - 0.2, p[2] * 0.4 - 0.2];
                verts.push(Vertex {
                    pos: mano_a_mundo(cam.punto(local), eye, der, arr, fwd),
                    uv: *t,
                    shade: luz,
                });
            }
            // Dos sentidos, como la cruz del mundo: el pipeline descarta las
            // caras traseras y un plano solo se veria por un lado.
            idx.extend_from_slice(&[
                base,
                base + 1,
                base + 2,
                base,
                base + 2,
                base + 3,
                base + 2,
                base + 1,
                base,
                base + 3,
                base + 2,
                base,
            ]);
        }
        return;
    }
    for (fi, cara) in MANO_ESQ.iter().enumerate() {
        let tex = tiles::textura_con_025(tile, MANO_CARA_TILE[fi]);
        let u0 = (tex % 16) as f32 / 16.0;
        let v0 = (tex / 16) as f32 / 16.0;
        let base = verts.len() as u32;
        for (vi, p) in cara.iter().enumerate() {
            let local = [p[0] * 0.4 - 0.2, p[1] * 0.4 - 0.2, p[2] * 0.4 - 0.2];
            let cc = cam.punto(local);
            verts.push(Vertex {
                pos: mano_a_mundo(cc, eye, der, arr, fwd),
                uv: [
                    u0 + MANO_CARA_UV[fi][vi][0] * duv,
                    v0 + MANO_CARA_UV[fi][vi][1] * duv,
                ],
                shade: luz * MANO_CARA_BRILLO[fi],
            });
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// El brazo cuando no hay bloque: `Player.getModel().f` (caja -1,-2,-2 de
/// 4x12x4 con piel en 40,16 y pivote 5,2,0) bajo glScalef(1,-1,-1),
/// glTranslatef(0,0.2,0) y glRotatef(-120,0,0,1).
fn mano_brazo(
    cam: &ManoCam,
    eye: [f32; 3],
    der: [f32; 3],
    arr: [f32; 3],
    fwd: [f32; 3],
    out: &mut Vec<[f32; 6]>,
) {
    let ancho = crate::entity::ancho_piel() as f32;
    let s = 0.0625f32;
    // d.h: brazo en la caja (-1,-2,-2) de 4x12x4 con piel en 40,16. El jar
    // llama directamente a la display list del brazo (glCallList(j2.g)), sin
    // pasar por j.a(), asi que NO aplica el pivote (5,2,0) del modelo: la mano
    // usa la caja centrada en el origen. Se arma con el mismo Cube.add_box que
    // el resto de modelos para que las UV y el sentido de las caras salgan como
    // en el jar: escritas a mano quedaban espejadas y el brazo del reves.
    let mut brazo = crate::entity::Cube::new(0.0, 0.0);
    // Skin 64x64 con modelo fino: el brazo mide 3 y su trozo empieza en 44.
    // Una 64x32 o el modelo clasico conservan las UV de 40,16.
    if std::env::var("RD_SKIN_MODEL")
        .map(|m| m.eq_ignore_ascii_case("slim"))
        .unwrap_or(false)
    {
        brazo.add_box(-1.0, -2.0, -2.0, 3, 12, 3, 44.0, 16.0);
    } else {
        brazo.add_box(-1.0, -2.0, -2.0, 4, 12, 4, 40.0, 16.0);
    }
    let (sr, cr) = (-120.0f32).to_radians().sin_cos();
    for poly in brazo.polygons.iter() {
        let mut pos = [[0.0f32; 3]; 4];
        let mut tex = [[0.0f32; 2]; 4];
        for (i, v) in poly.vertices.iter().enumerate() {
            // Orden del jar: Rz(-120) sobre el vertice*0.0625 (sin pivote),
            // despues glTranslatef(0,0.2,0) y por fuera glScalef(1,-1,-1).
            let (vx, vy, vz) = (v.pos.x * s, v.pos.y * s, v.pos.z * s);
            let rx = vx * cr - vy * sr;
            let ry = vx * sr + vy * cr;
            let m = [rx, -(ry + 0.2), -vz];
            pos[i] = mano_a_mundo(cam.punto(m), eye, der, arr, fwd);
            tex[i] = [v.u / ancho, v.v / 64.0];
        }
        // Los dos sentidos: glScalef(1,-1,-1) voltea la cara y el pipeline
        // descarta las traseras.
        for i in [0usize, 1, 2, 0, 2, 3] {
            out.push([pos[i][0], pos[i][1], pos[i][2], tex[i][0], tex[i][1], 1.0]);
        }
        for i in [2usize, 1, 0, 3, 2, 0] {
            out.push([pos[i][0], pos[i][1], pos[i][2], tex[i][0], tex[i][1], 1.0]);
        }
    }
}

impl App {
    /// Gira la camara con el raton. `dx`/`dy` en el convenio de winit: la y
    /// crece hacia abajo, asi que bajar el raton baja la vista (Entity.turn del
    /// jar hace `xRot -= dy`). `invertir_y` le da la vuelta, como Invert mouse.
    fn mirar_raton(&mut self, dx: f32, dy: f32) {
        if !self.grabbed || self.chat_abierto {
            return;
        }
        self.jugador.y_rot += dx * 0.15;
        let dy = dy * 0.15;
        self.jugador.x_rot -= if self.invertir_y { -dy } else { dy };
        self.jugador.x_rot = self.jugador.x_rot.clamp(-90.0, 90.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_f_de_0012a_recorta_la_distancia_de_dibujado() {
        // El jar culla los chunks a 256/(1<<paso): 256, 128, 64 y 32.
        assert_eq!(distancia_dibujo_012a(0), 256.0);
        assert_eq!(distancia_dibujo_012a(1), 128.0);
        assert_eq!(distancia_dibujo_012a(2), 64.0);
        assert_eq!(distancia_dibujo_012a(3), 32.0);
        assert_eq!(nombre_distancia_012a(0), "FAR");
        assert_eq!(nombre_distancia_012a(1), "NORMAL");
        assert_eq!(nombre_distancia_012a(2), "SHORT");
        assert_eq!(nombre_distancia_012a(3), "TINY");
    }

    #[test]
    fn un_bloque_en_la_costura_marca_los_chunks_vecinos() {
        // (15,15) esta en la esquina del chunk 0: la luz cambia caras de los
        // chunks 0, 1 y 4, asi que hay que reconstruir los cuatro de la esquina.
        assert_eq!(chunks_tocados(256, 256, 15, 15, 15, 15), (0, 1, 0, 1));
        // Un bloque en el centro solo toca su chunk.
        assert_eq!(chunks_tocados(256, 256, 8, 8, 8, 8), (0, 0, 0, 0));
        // Fuera del mundo se recorta al ultimo chunk.
        assert_eq!(chunks_tocados(256, 256, 300, 300, 300, 300), (15, 15, 15, 15));
    }

    #[test]
    fn los_titulos_del_hud_coinciden_con_el_jar_original() {
        assert_eq!(titulo_hud("c0.0.19a"), "0.0.19a_04");
        assert_eq!(titulo_hud("c0.0.20a"), "0.0.20a_01");
        assert_eq!(titulo_hud("c0.0.21a"), "0.0.21a_01");
        assert_eq!(titulo_hud("c0.0.22a"), "0.0.22a_05");
        assert_eq!(titulo_hud("c0.0.23a"), "0.0.23a_01");
        assert_eq!(titulo_hud("c0.0.11a"), "0.0.11a");
        assert_eq!(titulo_hud("c0.0.16a_02"), "0.0.16a_02");
        assert_eq!(titulo_hud("c0.0.17a"), "0.0.17a");
        assert_eq!(titulo_hud("c0.0.18a_02"), "0.0.18a_02");
        assert_eq!(titulo_hud("c0.0.19a_06"), "0.0.19a_06");
        assert_eq!(titulo_hud("c0.0.20a_02"), "0.0.20a_02");
        assert_eq!(titulo_hud("0.24_SURVIVAL_TEST"), "0.24_SURVIVAL_TEST_03");
        assert_eq!(
            titulo_hud("0.25_SURVIVAL_TEST"),
            "0.25_05   SURVIVAL TEST"
        );
        assert_eq!(titulo_hud("c0.0.12a_03"), "0.0.12a_03");
    }

    #[test]
    fn reset_pos_conserva_la_velocidad_como_el_original() {
        let mut j = Jugador::new(256, 256, 64);
        j.xd = 1.0;
        j.yd = 2.0;
        j.zd = 3.0;
        j.reset_pos();
        assert_eq!((j.xd, j.yd, j.zd), (1.0, 2.0, 3.0));
    }

    #[test]
    fn el_013a_usa_el_salto_corto_de_la_0_0_11a() {
        let nivel = Nivel::new(12345);
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(128.5, 128.5, 100.0);
        j.on_ground = true;
        // 0.0.13a_03: zd = 0.42 y despues 0.91 de roce menos 0.08 de gravedad.
        j.tick_con(&nivel, 0.0, 0.0, true, false, false, true);
        assert!(j.zd > 0.0 && j.zd < 0.35, "salto 13a inesperado: {}", j.zd);
    }

    fn plataforma_plana() -> Nivel {
        let mut nivel = Nivel::new(12345);
        for x in 64..192 {
            for y in 64..192 {
                for z in 0..nivel.fondo {
                    let id = if z <= 40 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x as i32, y as i32, z as i32, id);
                }
            }
        }
        nivel
    }

    #[test]
    fn el_salto_no_se_repite_al_mantener_espacio_en_013a() {
        // Player.a de 0.13a consume input.c: el segundo tick con la tecla
        // mantenida no vuelve a poner zd = 0.42.
        let nivel = plataforma_plana();
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(100.5, 170.5, 45.0);
        j.on_ground = true;
        j.tick_con(&nivel, 0.0, 0.0, false, true, false, true);
        assert!(j.zd <= 0.0, "salto repetido sin flanco: {}", j.zd);
        j.on_ground = true;
        j.tick_con(&nivel, 0.0, 0.0, true, true, false, true);
        assert!(j.zd > 0.1, "el flanco no salto: {}", j.zd);
    }

    #[test]
    fn el_agua_de_0012a_suma_006_y_frena_con_07() {
        let mut nivel = Nivel::new(12345);
        for x in 90..110 {
            for y in 90..110 {
                for z in 0..nivel.fondo {
                    nivel.set(x as i32, y as i32, z as i32, if z <= 30 { tiles::PIEDRA } else { tiles::AIRE });
                }
            }
        }
        for x in 95..105 {
            for y in 95..105 {
                for z in 31..34 {
                    nivel.set(x, y, z, tiles::AGUA);
                }
            }
        }
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(100.5, 100.5, 32.62);
        j.on_ground = true;
        j.tick_con(&nivel, 0.0, 0.0, true, true, false, false);
        // 0.06 del impulso, 0.7 de roce y 0.02 de gravedad.
        assert!(j.zd > 0.0 && j.zd < 0.05, "agua 0.0.12a: {}", j.zd);
    }

    #[test]
    fn el_024_no_salta_dentro_del_agua() {
        // Mob.travel de 0.24/0.25 no tiene el impulso vertical que si tiene
        // Player.a de las Classic: dentro del agua solo frena y baja.
        let mut nivel = Nivel::new(12345);
        for x in 90..110 {
            for y in 90..110 {
                for z in 0..nivel.fondo {
                    nivel.set(x as i32, y as i32, z as i32, if z <= 30 { tiles::PIEDRA } else { tiles::AIRE });
                }
            }
        }
        for x in 95..105 {
            for y in 95..105 {
                for z in 31..34 {
                    nivel.set(x, y, z, tiles::AGUA);
                }
            }
        }
        let mut j = Jugador::new(256, 256, 64);
        j.salto_en_liquido = false;
        j.set_pos(100.5, 100.5, 32.62);
        j.on_ground = true;
        j.tick_con(&nivel, 0.0, 0.0, true, true, false, true);
        assert!(j.zd < 0.0, "0.24 salto dentro del agua: {}", j.zd);
    }

    #[test]
    fn el_jugador_de_027_sube_una_losa_de_medio_bloque() {
        let mut nivel = Nivel::new(12345);
        for x in 90..110 {
            for y in 90..110 {
                for z in 0..nivel.fondo {
                    nivel.set(x as i32, y as i32, z as i32, if z <= 30 { tiles::PIEDRA } else { tiles::AIRE });
                }
            }
        }
        nivel.set(101, 100, 31, tiles::LOSA_MITAD);
        let mut j = Jugador::new(256, 256, 64);
        j.escalon = true;
        j.set_pos(100.5, 100.5, 31.001 + 1.62);
        j.on_ground = true;
        j.mover(0.3, 0.0, -0.08, &nivel);
        assert!(j.bb.z0 > 31.4, "no subio la losa: pie={}", j.bb.z0);
        // 0.24/0.25 no tienen footSize: la misma losa bloquea.
        let mut viejo = Jugador::new(256, 256, 64);
        viejo.set_pos(100.5, 100.5, 31.001 + 1.62);
        viejo.on_ground = true;
        viejo.mover(0.3, 0.0, -0.08, &nivel);
        assert!(viejo.bb.z0 < 31.4, "0.24 subio una losa que su jar no sube");
    }

    #[test]
    fn los_mobs_tienen_modelos_distintos() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        // El spawner real no garantiza que el mundo traiga los tres tipos en
        // una semilla concreta; el modelo se prueba con mobs explicitos.
        app.zombis.clear();
        for tipo in [TipoMob::Creeper, TipoMob::Cerdo, TipoMob::Esqueleto] {
            let z = Zombie::new_tipo(&app.nivel, 0.0, 0.0, 0.0, tipo);
            app.zombis.push(z);
        }
        let creeper = app.zombis.iter().find(|z| z.tipo == TipoMob::Creeper).unwrap();
        let cerdo = app.zombis.iter().find(|z| z.tipo == TipoMob::Cerdo).unwrap();
        let esqueleto = app.zombis.iter().find(|z| z.tipo == TipoMob::Esqueleto).unwrap();
        assert_eq!(creeper.extra.len(), 4);
        assert!(!creeper.arm0.visible && !creeper.arm1.visible);
        assert_eq!(cerdo.extra.len(), 4);
        // d/c y d/k del jar: las cuatro patas del creeper cuelgan de y=12 y el
        // cuerpo del cerdo va tumbado (90 grados sobre x).
        assert_eq!(creeper.extra[0].y, 12.0);
        assert_eq!(cerdo.cuerpo_xr, 90.0);
        // El esqueleto conserva brazos y piernas visibles, pero mas finos.
        assert!(esqueleto.arm0.visible && esqueleto.leg0.visible);
    }

    #[test]
    fn un_mob_que_cae_se_hace_dano_al_aterrizar() {
        // 0.24/0.25: Entity.move acumula fallDistance y Mob.causeFallDamage
        // quita ceil(caida - 3) al tocar el suelo. El zombi cae 30 bloques.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.zombis.clear();
        let (sx, sy, _sz) = app.spawn;
        let suelo = altura_superficie(&app.nivel, sx, sy) as f32;
        let mut z = Zombie::new_tipo(&app.nivel, sx, sy, suelo + 30.0, TipoMob::Zombi);
        let antes = z.salud;
        for _ in 0..400 {
            z.tick_survival(&app.nivel, false, false, false);
            if z.e.on_ground {
                break;
            }
        }
        assert!(z.e.on_ground, "el zombi no llego al suelo");
        assert!(z.salud < antes, "salud {} sin dano", z.salud);
        assert_eq!(z.caida, 0.0);
    }

    #[test]
    fn el_creativo_tardio_no_recibe_dano_y_la_030_s_usa_20_ticks() {
        let mut creativo = App::new("0.28_01", Modo::Clasico);
        creativo.salud = 20;
        creativo.invulnerable = 0;
        creativo.dano_jugador_desde(5, None);
        assert_eq!(creativo.salud, 20);
        assert!(creativo.zombis.iter().all(|z| z.creativo));
        let salud = creativo.zombis[0].salud;
        creativo.zombis[0].hurt(5, None);
        assert_eq!(creativo.zombis[0].salud, salud);

        let mut survival = App::new("0.30-s", Modo::Clasico);
        survival.salud = 20;
        survival.invulnerable = 0;
        survival.dano_jugador_desde(5, None);
        assert_eq!(survival.salud, 15);
        assert_eq!(survival.invulnerable, 20);
        assert!(survival.zombis.iter().all(|z| z.invulnerable_max == 20));
    }

    #[test]
    fn el_spawner_periodico_nace_en_025() {
        // 0.24 solo puebla al generar el nivel; su Level.tick no tiene
        // maybeSpawnMobs. 0.25 si, y con el tope vacio debe crear algun mob.
        let mut viejo = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        // mob/a/c de 0.24 no tiene runSpeed: todos usan 1.0, y el esqueleto
        // hereda el defaultLookAngle 30 del zombi.
        assert!(viejo.zombis.iter().all(|z| (z.run_speed - 1.0).abs() < 1e-6));
        assert!(viejo
            .zombis
            .iter()
            .filter(|z| z.tipo == TipoMob::Esqueleto)
            .all(|z| (z.default_look_angle - 30.0).abs() < 1e-6));
        viejo.zombis.clear();
        for _ in 0..200 {
            viejo.intentar_spawn_survival();
        }
        assert!(viejo.zombis.is_empty());
        let mut nuevo = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        nuevo.zombis.clear();
        // 2000 tiradas: con 16% y 16 intentos por tirada, un fallo aleatorio
        // es practicamente imposible; el arnes de humo no avanza ticks.
        for _ in 0..2000 {
            nuevo.intentar_spawn_survival();
        }
        assert!(!nuevo.zombis.is_empty());
    }

    #[test]
    fn el_creeper_del_24_explota_al_retirarse() {
        let mut app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        let (x, y) = ((app.nivel.ancho / 2) as i32, (app.nivel.alto / 2) as i32);
        let suelo = altura_superficie(&app.nivel, x as f32, y as f32) as i32;
        let zc = suelo as f32 + 1.0;
        let zb = (suelo + 1).clamp(1, app.nivel.fondo as i32 - 2);
        // La piedra tiene ap=false en el registro del jar: no la rompe.
        // La tierra si es rompible por Level.explode.
        app.nivel.set(x + 2, y, zb, tiles::TIERRA);
        app.nivel.set(x + 1, y, zb, tiles::PIEDRA);
        assert_eq!(app.nivel.get(x + 2, y, zb), tiles::TIERRA);
        let mut creeper = Zombie::new_tipo(&app.nivel, x as f32 + 0.5, y as f32 + 0.5, zc, TipoMob::Creeper);
        creeper.e.set_pos(x as f32 + 0.5, y as f32 + 0.5, zc);
        app.zombis.push(creeper);
        // Mob.tick llama a beforeRemove a los 20 ticks; ahi Creeper$a explota.
        app.before_remove(0);
        assert_eq!(app.nivel.get(x + 2, y, zb), tiles::AIRE);
        assert_eq!(app.nivel.get(x + 1, y, zb), tiles::PIEDRA, "la piedra no se rompe");
    }

    #[test]
    fn las_classic_015_no_heredan_los_diez_zombis_de_rubydung() {
        // El jar de 0.15 solo crea un zombi al pulsar G; RubyDung es el que
        // arranca con diez. RD_ZOMBIS_CERCA conserva la foto antigua.
        let app = App::new("c0.0.15a", Modo::Clasico);
        assert!(app.zombis.is_empty());
    }

    #[test]
    fn la_arana_del_27_usa_el_modelo_y_la_caja_del_jar() {
        let mut app = App::new("0.27_SURVIVAL_TEST", Modo::Clasico);
        app.zombis.clear();
        let arana = Zombie::new_tipo(&app.nivel, 0.0, 0.0, 0.0, TipoMob::Arana);
        app.zombis.push(arana);
        let arana = &app.zombis[0];
        // d/j: ocho patas de 16x2x2, cabeza 8x8x8, torax 6x6x6 y abdomen
        // 10x8x12.
        assert_eq!(arana.extra.len(), 8);
        assert!(arana.torax.is_some());
        assert_eq!((arana.e.ancho, arana.e.alto), (1.4, 0.9));
        assert!((arana.e.height_offset - 0.72).abs() < 1e-6);
        assert!((arana.piel - 320.0).abs() < 1e-6);
        assert!((arana.run_speed - 0.56).abs() < 1e-6);
        assert!((arana.altura_jar() - 0.72).abs() < 1e-6);
        // Spider.deathScore = 105.
        let mut app = app;
        let i = 0usize;
        app.zombis[i].salud = 0;
        app.matar_mob(i, Asesino::Jugador);
        assert_eq!(app.puntuacion, 105);
    }

    #[test]
    fn no_se_golpea_a_un_mob_detras_de_una_pared() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.jugador.set_pos(100.5, 100.5, 60.0);
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        app.zombis.clear();
        let mut z = Zombie::new_tipo(&app.nivel, 100.5, 96.5, 59.1, TipoMob::Zombi);
        z.e.set_pos(100.5, 96.5, 59.1);
        app.zombis.push(z);
        app.nivel.set(100, 98, 60, tiles::PIEDRA);
        assert!(app.mob_apuntado().is_none());
        app.nivel.set(100, 98, 60, tiles::AIRE);
        assert_eq!(app.mob_apuntado(), Some(0));
    }

    #[test]
    fn el_alcance_de_construccion_coincide_con_la_version() {
        assert_eq!(alcance_construccion("c0.0.20a"), 3.0);
        assert_eq!(alcance_construccion("c0.0.21a"), 5.0);
        assert_eq!(alcance_construccion("c0.0.23a"), 5.0);
        assert_eq!(alcance_construccion("0.24_SURVIVAL_TEST"), 4.0);
        assert_eq!(alcance_construccion("0.25_SURVIVAL_TEST"), 4.0);
    }

    #[test]
    fn el_raycast_no_pasa_del_alcance_de_su_version() {
        let mut app = App::new("c0.0.21a", Modo::Clasico);
        app.jugador.set_pos(100.5, 100.5, 60.0);
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        for y in 93..=101 {
            app.nivel.set(100, y, 60, tiles::AIRE);
        }
        // A 4 bloques del ojo: dentro de los 5 de 0.0.21a.
        app.nivel.set(100, 96, 60, tiles::PIEDRA);
        assert!(app.raycast(app.jugador.camara(1.0)).is_some());
        // A 5,5: fuera.
        app.nivel.set(100, 96, 60, tiles::AIRE);
        app.nivel.set(100, 94, 60, tiles::PIEDRA);
        assert!(app.raycast(app.jugador.camara(1.0)).is_none());

        // La misma distancia no llega en 0.0.20a, con alcance 3.
        let mut viejo = App::new("c0.0.20a", Modo::Clasico);
        viejo.jugador.set_pos(100.5, 100.5, 60.0);
        viejo.jugador.y_rot = 0.0;
        viejo.jugador.x_rot = 0.0;
        for y in 93..=101 {
            viejo.nivel.set(100, y, 60, tiles::AIRE);
        }
        viejo.nivel.set(100, 96, 60, tiles::PIEDRA);
        assert!(viejo.raycast(viejo.jugador.camara(1.0)).is_none());
    }

    #[test]
    fn el_bloque_roto_se_recoge() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y, z) = (
            app.jugador.x.floor() as i32 + 1,
            app.jugador.y.floor() as i32,
            (app.jugador.z.floor() as i32 - 1).clamp(1, 62),
        );
        app.nivel.set(x, y, z, tiles::PIEDRA);
        assert_eq!(app.nivel.get(x, y, z), tiles::PIEDRA);
        assert!(app.romper(x, y, z));
        assert!(app.items.iter().any(|p| p.recurso == tiles::PIEDRA));
        // El bloque suelto cae en la casilla rota; aqui se pone encima del
        // jugador para recorrer la recogida.
        let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
        app.items.clear();
        app.items.push(Item::nuevo(px, py, pz, tiles::PIEDRA, tiles::textura_particula(tiles::PIEDRA)));
        app.recoger_items();
        assert_eq!(app.bloques[tiles::PIEDRA as usize], 1);
        assert_eq!(app.pintura, tiles::PIEDRA);
    }

    /// El raton hacia abajo tiene que mirar hacia abajo. Se mide con la misma
    /// formula que la camara y el pick (`fwd.y = sin(x_rot)`).
    #[test]
    fn el_raton_hacia_abajo_mira_hacia_abajo() {
        let mut app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        app.grabbed = true;
        app.chat_abierto = false;
        app.jugador.x_rot = 0.0;
        app.mirar_raton(0.0, 40.0);
        let abajo = app.jugador.x_rot.to_radians().sin();
        assert!(abajo < 0.0, "raton abajo debe mirar abajo, fwd.y={abajo}");
        app.jugador.x_rot = 0.0;
        app.mirar_raton(0.0, -40.0);
        assert!(app.jugador.x_rot.to_radians().sin() > 0.0);
    }

    /// 0.24 no tiene R (su jar liga R a "Load location") ni M ni Y.
    #[test]
    fn la_024_no_tiene_r_m_ni_y() {
        let app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        let teclas = app.teclas_tactiles();
        assert!(!teclas.contains(&"R"), "R no debe estar en 0.24: {teclas:?}");
        assert!(!teclas.contains(&"M"), "M no debe estar en 0.24: {teclas:?}");
        assert!(!tiene_eje_y("0.24_SURVIVAL_TEST"));
        assert!(!tiene_r_reinicio("0.24_SURVIVAL_TEST"));
        // El jar de 0.23 no liga R a resetPos: R solo existe en 0.13a/0.14a.
        assert!(!tiene_r_reinicio("c0.0.23a"));
    }

    #[test]
    fn la_salud_mata_y_el_reinicio_la_recupera() {
        let mut app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        assert_eq!(app.salud, 20);
        assert_eq!(app.flechas, 20);
        app.dano_jugador(19);
        assert_eq!(app.salud, 1);
        assert!(!app.muerto);
        // Mob.hurt: 30 ticks de invulnerabilidad y un golpe que no quite mas vida
        // que la ya perdida no entra (lastHealth - n >= health).
        app.dano_jugador(3);
        assert_eq!(app.salud, 1);
        app.invulnerable = 0;
        app.dano_jugador(3);
        assert_eq!(app.salud, 0);
        assert!(app.muerto);
        app.reiniciar_supervivencia();
        assert_eq!((app.salud, app.flechas, app.puntuacion, app.muerto), (20, 20, 0, false));
    }

    #[test]
    fn tab_gasta_una_flecha_y_el_esqueleto_suelta_varias() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        app.disparar_jugador();
        assert_eq!(app.flechas, 19);
        assert!(app.particulas.last().unwrap().es_flecha);
        assert!(app.particulas.last().unwrap().de_jugador);
        let antes = app.flechas;
        app.zombis.clear();
        let mut esq = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 3.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Esqueleto,
        );
        esq.salud = 1;
        app.zombis.push(esq);
        let i = 0usize;
        app.golpear_mob(i);
        assert!(app.puntuacion >= 100);
        // Mob.die solo da el premio; el esqueleto suelta 4-9 flechas al mundo
        // cuando se retira 20 ticks despues (Skeleton$1.beforeRemove). No van
        // directas al inventario: Arrow.playerTouch las suma al recogerlas.
        let antes_part = app.particulas.len();
        app.before_remove(i);
        assert_eq!(app.flechas, antes);
        let nuevas = app.particulas.len() - antes_part;
        assert!((4..=9).contains(&nuevas), "flechas={nuevas}");
    }

    #[test]
    fn la_tabla_de_puntos_de_027_es_la_suya() {
        // 0.27: zombi 80, esqueleto 120, creeper 200.
        let mut app = App::new("0.27_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        let mut zombi = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 3.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Zombi,
        );
        zombi.salud = 1;
        app.zombis.push(zombi);
        app.golpear_mob(0);
        assert_eq!(app.puntuacion, 80);
        app.zombis.clear();
        let mut esqueleto = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 3.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Esqueleto,
        );
        esqueleto.salud = 1;
        app.zombis.push(esqueleto);
        app.golpear_mob(0);
        assert_eq!(app.puntuacion, 80 + 120);
    }

    #[test]
    fn la_026_conserva_la_tabla_de_puntos_de_025() {
        // La wiki fecha el cambio de puntuacion en 0.27; la 0.26 perdida sigue
        // con 100/100/250 y la arana con sus 105.
        let mut app = App::new("0.26_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        let mut zombi = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 3.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Zombi,
        );
        zombi.salud = 1;
        app.zombis.push(zombi);
        app.golpear_mob(0);
        assert_eq!(app.puntuacion, 100);
        app.zombis.clear();
        let mut creeper = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 3.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Creeper,
        );
        creeper.salud = 1;
        app.zombis.push(creeper);
        app.golpear_mob(0);
        assert_eq!(app.puntuacion, 100 + 250);
    }

    #[test]
    fn la_tecla_windows_solo_salta_en_las_rd() {
        assert!(super_salta("rd-132211"));
        assert!(super_salta("rd-160052"));
        assert!(super_salta("rd-20090515"));
        assert!(!super_salta("0.30-s"));
        assert!(!super_salta("c0.0.12a"));
        assert!(!super_salta("0.24_SURVIVAL_TEST"));
    }

    #[test]
    fn el_destello_de_un_cerdo_dura_10_ticks_y_se_reinicia() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        let mut cerdo = Zombie::new_tipo(
            &app.nivel,
            app.jugador.x + 2.0,
            app.jugador.y,
            app.jugador.z,
            TipoMob::Cerdo,
        );
        cerdo.invulnerable_max = 20;
        cerdo.creativo = false;
        cerdo.salud = 10;
        app.zombis.push(cerdo);
        app.golpear_mob(0);
        assert_eq!(app.zombis[0].salud, 6);
        assert_eq!(app.zombis[0].invulnerable, 20);
        assert!(app.zombis[0].invulnerable > app.zombis[0].invulnerable_max - 10);
        for _ in 0..9 {
            app.zombis[0].tick_survival(&app.nivel, false, false, false);
        }
        assert_eq!(app.zombis[0].invulnerable, 11);
        assert!(app.zombis[0].invulnerable > app.zombis[0].invulnerable_max - 10);
        app.zombis[0].tick_survival(&app.nivel, false, false, false);
        assert_eq!(app.zombis[0].invulnerable, 10);
        assert!(!(app.zombis[0].invulnerable > app.zombis[0].invulnerable_max - 10));
        // Pasada la mitad, el golpe vuelve a poner invulnerableTime a 20.
        app.golpear_mob(0);
        assert_eq!(app.zombis[0].invulnerable, 20);
        assert_eq!(app.zombis[0].salud, 2);
        assert!(app.zombis[0].invulnerable > app.zombis[0].invulnerable_max - 10);
    }

    #[test]
    fn el_esqueleto_dispara_flechas_que_vuelan_y_danan_tres() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        app.particulas.clear();
        app.muerto = false;
        app.salud = 20;
        let pxi = app.jugador.x.floor() as i32;
        let pyi = app.jugador.y.floor() as i32;
        let pzi = (app.jugador.z - 1.62).floor() as i32;
        for dx in -1..=7 {
            for dy in -2..=2 {
                for z in (pzi + 1)..=(pzi + 5) {
                    app.nivel.set(pxi + dx, pyi + dy, z, tiles::AIRE);
                }
                app.nivel.set(pxi + dx, pyi + dy, pzi, tiles::PIEDRA);
            }
        }
        let px = pxi as f32 + 0.5;
        let py = pyi as f32 + 0.5;
        let pie = pzi as f32 + 1.0;
        app.jugador.set_pos(px, py, pie + 1.62);
        let sx = px + 5.0;
        let mut esq = Zombie::new_tipo(&app.nivel, sx, py, pie, TipoMob::Esqueleto);
        esq.e.set_pos(sx, py, pie);
        esq.invulnerable_max = 20;
        esq.atacando = true;
        let (rot, pitch) = rumbo_hacia(
            app.jugador.x - sx,
            app.jugador.y - py,
            app.jugador.z - (pie + esq.altura_jar()),
        );
        esq.rot = rot;
        esq.x_rot = pitch;
        let id = esq.id;
        app.zombis.push(esq);
        app.disparar_mob(0);
        let f = app
            .particulas
            .iter()
            .find(|p| p.es_flecha)
            .expect("el esqueleto crea la flecha");
        assert!(!f.de_jugador);
        assert_eq!(f.dano, 3);
        assert_eq!(f.dueno, Some(id));
        assert_eq!((f.xo, f.yo, f.zo), (f.x, f.y, f.z));
        let (x0, y0, z0) = (f.x, f.y, f.z);
        app.particulas[0].tick(&app.nivel);
        let f = &app.particulas[0];
        assert!(!f.borrada, "la flecha no se borra al salir");
        assert!(!f.clavada, "la flecha no queda clavada en el sitio");
        assert!(
            (f.x - x0).abs() + (f.y - y0).abs() + (f.z - z0).abs() > 0.1,
            "la flecha se mueve en el primer tick"
        );
        // Vuelo recto hacia el jugador: impacta y quita 3 de vida.
        app.particulas.clear();
        app.particulas.push(Particula::nueva_flecha(
            px + 2.0,
            py,
            app.jugador.z,
            -1.0,
            0.0,
            0.0,
            false,
            Some(id),
            1.0,
            3,
        ));
        for _ in 0..10 {
            for p in app.particulas.iter_mut() {
                p.tick(&app.nivel);
            }
            app.resolver_flechas();
            if app.salud < 20 {
                break;
            }
        }
        assert_eq!(app.salud, 17, "la flecha del esqueleto hace 3 de dano");
    }

    #[test]
    fn la_flecha_se_dibuja_con_el_modelo_de_seis_quads() {
        // Arrow.render: cuatro planos largos girados 45 + 90k mas el cuadrado
        // de la cola. Nada de un cartel plano.
        let mut p = Particula::nueva_flecha(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, true, None, 1.2, 7);
        let (mut v, mut i) = (Vec::new(), Vec::new());
        p.vertices(1.0, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], &mut v, &mut i);
        // Cuatro planos largos + el cuadrado de la cola = cinco quads.
        assert_eq!(v.len(), 20, "cinco quads de cuatro vertices");
        // Doble cara: 12 indices por quad (dos triangulos por lado).
        assert_eq!(i.len(), 60);
        let mut span = [0.0f32; 3];
        for eje in 0..3 {
            let min = v.iter().map(|x| x.pos[eje]).fold(f32::INFINITY, f32::min);
            let max = v.iter().map(|x| x.pos[eje]).fold(f32::NEG_INFINITY, f32::max);
            span[eje] = max - min;
        }
        // 0,9 de largo y 0,225 de ancho: el modelo ocupa las tres dimensiones.
        assert!(span[0] > 0.85 && span[0] < 0.95, "largo {}", span[0]);
        assert!(span[1] > 0.1 && span[2] > 0.1, "plano: {span:?}");
        // Las UV caen dentro del tile 90 (`Arrow` usa 90 normal y 91 de
        // esqueleto): u en [10/16, 11/16] y v en las diez filas del tile.
        let (tu, tv) = (0.625f32, 0.3125f32);
        for vert in &v {
            assert!(
                vert.uv[0] >= tu - 0.001 && vert.uv[0] <= tu + 1.0 / 16.0 + 0.001,
                "u fuera del tile 90: {}",
                vert.uv[0]
            );
            assert!(
                vert.uv[1] >= tv - 0.001 && vert.uv[1] <= tv + 10.0 / 256.0 + 0.001,
                "v fuera del tile 90: {}",
                vert.uv[1]
            );
        }
    }

    #[test]
    fn la_lluvia_de_027_llena_el_anillo_y_dibuja_los_quads() {
        let mut app = App::new("0.27_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        let (px, py, pz) = (
            app.jugador.x.floor() as i32,
            app.jugador.y.floor() as i32,
            app.jugador.z.floor() as i32,
        );
        // Plataforma plana para que las 121 columnas tengan su superficie a la
        // altura del jugador y el jar lance las 50 gotas.
        for dx in -5..=5 {
            for dy in -5..=5 {
                for z in pz..app.nivel.fondo as i32 {
                    app.nivel.set(px + dx, py + dy, z, tiles::AIRE);
                }
                app.nivel.set(px + dx, py + dy, pz - 1, tiles::PIEDRA);
            }
        }
        app.particulas.clear();
        app.lluvia = true;
        app.tick_lluvia();
        assert_eq!(app.particulas.len(), 50);
        for p in &app.particulas {
            assert!(p.usa_particulas());
            assert!(p.x >= px as f32 - 4.0 && p.x <= px as f32 + 5.0);
            assert!(p.y >= py as f32 - 4.0 && p.y <= py as f32 + 5.0);
            assert!((p.z - (pz as f32 + 0.1)).abs() < 1e-4);
        }
        let mut v = Vec::new();
        app.vertices_lluvia(0.5, &mut v);
        assert_eq!(v.len(), 2 * 4 * 121);
        assert!(v.iter().any(|x| x.shade > 0.0));
    }

    #[test]
    fn la_tnt_de_027_se_enciende_al_romperla_y_la_losa_se_apila() {
        let mut app = App::new("0.27_SURVIVAL_TEST", Modo::Clasico);
        // TNT: golpearla la convierte en PrimedTnt y deja aire. Se limpia la
        // columna para que no caiga grava encima y tape el hueco.
        for z in 30..50 {
            app.nivel.set(10, 10, z, tiles::AIRE);
            app.nivel.set(12, 12, z, tiles::AIRE);
        }
        app.nivel.set(10, 10, 30, tiles::TNT);
        assert!(app.romper(10, 10, 30));
        assert_eq!(app.nivel.get(10, 10, 30), tiles::AIRE);
        assert_eq!(app.tnts.len(), 1);
        assert_eq!(app.tnts[0].life, crate::legacy::tnt::MECHA);
        // La mecha baja y a los 40 ticks explota (aqui solo el contador).
        let mut t = app.tnts.pop().unwrap();
        for _ in 0..crate::legacy::tnt::MECHA {
            let fin = t.tick(&app.nivel);
            assert_eq!(fin, t.life <= 0);
        }
        assert!(t.borrado);
        // Losa de media altura sobre losa de media altura -> losa doble.
        app.nivel.set(12, 12, 30, tiles::LOSA_MITAD);
        app.nivel.set(12, 12, 31, tiles::AIRE);
        app.pintura = tiles::LOSA_MITAD;
        assert!(app.colocar(12, 12, 31));
        assert_eq!(app.nivel.get(12, 12, 30), tiles::LOSA);
        assert_eq!(app.nivel.get(12, 12, 31), tiles::AIRE);
    }

    #[test]
    fn el_item_del_jar_cae_rebota_y_se_recoge() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        let tex = tiles::textura_particula(tiles::PIEDRA);
        let mut it = Item::nuevo(80.5, 80.5, 70.0, tiles::PIEDRA, tex);
        // Item: setSize(0.25, 0.25) y el cubo de 6 caras.
        assert!((it.caja().x1 - it.caja().x0 - 0.25).abs() < 1e-3);
        let mut verts = Vec::new();
        it.vertices(0.0, false, &mut verts);
        assert_eq!(verts.len(), 24);
        // El pase aditivo lleva el alfa del jar (sen^4 * 0.4), no el color plano.
        let mut brillo = Vec::new();
        it.vertices(0.0, true, &mut brillo);
        assert_eq!(brillo.len(), 24);
        assert!(brillo[0].shade <= 0.4 && verts[0].shade == 1.0);
        // Gravedad 0.04 y rebote en el suelo: acaba parado, sin hundirse.
        let z0 = it.z;
        for _ in 0..200 {
            it.tick(&app.nivel);
        }
        assert!(it.z < z0);
        let z1 = it.z;
        for _ in 0..40 {
            it.tick(&app.nivel);
        }
        assert!(it.z <= z1 + 1e-3 && !it.borrado);
        // Caduca a los 6000 ticks.
        for _ in 0..6000 {
            it.tick(&app.nivel);
        }
        assert!(it.borrado);

        // Recogida: solo dentro de bb.grow(1, 0, 1) del jugador.
        let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
        app.items.push(Item::nuevo(px + 3.0, py, pz, tiles::PIEDRA, tex));
        app.recoger_items();
        assert_eq!(app.bloques[tiles::PIEDRA as usize], 0);
        app.items.push(Item::nuevo(px + 1.2, py, pz, tiles::PIEDRA, tex));
        app.recoger_items();
        assert_eq!(app.bloques[tiles::PIEDRA as usize], 1);
        // TakeEntityAnim: 3 ticks volando al jugador antes de desaparecer.
        assert_eq!(app.items.len(), 2);
        assert_eq!(app.items[1].tomando, 0);
        app.recoger_items();
        assert_eq!(app.items[1].tomando, 1);
        app.recoger_items();
        assert_eq!(app.items[1].tomando, 2);
        app.recoger_items();
        assert!(app.items.len() == 1);
        // La seta del cerdo se come en vez de ir a la barra.
        app.items.push(Item::nuevo(
            px, py, pz,
            tiles::CHAMPINON_MARRON,
            tiles::textura_particula(tiles::CHAMPINON_MARRON),
        ));
        let setas = app.setas_marrons;
        app.recoger_items();
        assert_eq!(app.setas_marrons, setas + 1);
    }

    #[test]
    fn el_plano_de_cielo_usa_el_color_del_jar() {
        // a/g.java de 0.0.14a y 0.0.23a pinta (0.5,0.8,1.0).
        assert_eq!(color_cielo_plano("c0.0.14a"), [0.5, 0.8, 1.0]);
        assert_eq!(color_cielo_plano("c0.0.23a"), [0.5, 0.8, 1.0]);
        // Desde 0.24, Level.skyColor = 0x99CCFF.
        for v in [
            "0.24_SURVIVAL_TEST",
            "0.25_SURVIVAL_TEST",
            "0.26_SURVIVAL_TEST",
            "0.27_SURVIVAL_TEST",
            "0.30-s",
            "0.28_01",
        ] {
            assert_eq!(color_cielo_plano(v), [0.6, 0.8, 1.0], "{v}");
        }
    }

    #[test]
    fn las_survival_test_026_y_027_tienen_nubes() {
        // a/g.java: plano de clouds.png a depth + 2 en toda la familia.
        for v in [
            "c0.0.14a",
            "0.24_SURVIVAL_TEST",
            "0.25_SURVIVAL_TEST",
            "0.26_SURVIVAL_TEST",
            "0.27_SURVIVAL_TEST",
            "0.30-s",
            "0.28_01",
        ] {
            assert!(hay_nubes(v), "{v} deberia tener nubes");
        }
        // Antes de 0.0.14a no hay nubes en el jar.
        assert!(!hay_nubes("c0.0.13a"));
        assert!(!hay_nubes("rd-160052"));
    }

    #[test]
    fn la_cruz_de_una_planta_suelta_queda_centrada_en_su_vertical() {
        // Flores y setas: dos planos cruzados de 0.25 centrados en el item.
        for recurso in [tiles::DENTELEON, tiles::ROSA, tiles::CHAMPINON_ROJO] {
            let mut it = Item::nuevo(
                80.5,
                80.5,
                70.0,
                recurso,
                tiles::textura_particula(recurso),
            );
            let mut cruz = Vec::new();
            it.vertices(0.0, false, &mut cruz);
            assert_eq!(cruz.len(), 24);
            // El mismo item como cubo (mismo giro y mismo tick): su caja da el
            // centro dibujado sin repetir aqui la formula del seno.
            it.recurso = tiles::PIEDRA;
            it.tex = tiles::textura_particula(tiles::PIEDRA);
            let mut cubo = Vec::new();
            it.vertices(0.0, false, &mut cubo);
            let extremos = |vs: &[crate::render::Vertex]| {
                vs.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
                    (lo.min(v.pos[1]), hi.max(v.pos[1]))
                })
            };
            // La vertical es pos[1] (pos = [x, z, y]).
            let (cruz_lo, cruz_hi) = extremos(&cruz);
            let (cubo_lo, cubo_hi) = extremos(&cubo);
            assert!((cruz_hi - cruz_lo - 0.25).abs() < 1e-4);
            // Antes la cruz iba de 0 a 0.25 y flotaba 0.125 sobre el item.
            assert!(((cruz_lo + cruz_hi) / 2.0 - (cubo_lo + cubo_hi) / 2.0).abs() < 1e-4);
        }
    }

    #[test]
    fn el_bloque_roto_suelta_un_item_dentro_del_bloque() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y, z) = (
            app.jugador.x.floor() as i32 + 1,
            app.jugador.y.floor() as i32,
            (app.jugador.z.floor() as i32 - 1).clamp(1, 62),
        );
        app.items.clear();
        app.particulas.clear();
        app.nivel.set(x, y, z, tiles::PIEDRA);
        assert!(app.romper(x, y, z));
        // 0.25 no emite particulas al romper (solo la explosion del creeper).
        assert!(app.particulas.is_empty());
        let it = app.items.iter().find(|i| i.recurso == tiles::PIEDRA).unwrap();
        // Tile.e: el Item nace en un punto al azar dentro del bloque, nunca en
        // el centro fijo ni fuera de la casilla (0.15 .. 0.85).
        assert!(it.x > x as f32 + 0.15 && it.x < x as f32 + 0.85);
        assert!(it.y > y as f32 + 0.15 && it.y < y as f32 + 0.85);
        assert!(it.z > z as f32 + 0.15 && it.z < z as f32 + 0.85);
        // La caja mide 0.25 y el item no ha volado todavia.
        assert!((it.caja().z1 - it.caja().z0 - 0.25).abs() < 1e-3);
        assert_eq!(it.tomando, -1);
    }

    #[test]
    fn ruby_dung_suelta_las_64_particulas_del_jar() {
        // rd-160052, rd-20090515 y rd-161348 ya traen ParticleEngine: al romper,
        // Tile.destroy suelta 4x4x4 = 64 particulas con su this.tex y el color
        // 0.8 de ParticleEngine.render.
        let mut app = App::new("rd-20090515", Modo::Clasico);
        let (x, y, z) = (
            app.jugador.x.floor() as i32 + 1,
            app.jugador.y.floor() as i32,
            (app.jugador.z.floor() as i32 - 1).clamp(1, 62),
        );
        app.particulas.clear();
        app.nivel.set(x, y, z, tiles::PIEDRA);
        assert!(app.romper(x, y, z));
        assert_eq!(app.particulas.len(), 64);
        for p in &app.particulas {
            assert!(p.x >= x as f32 && p.x <= x as f32 + 1.0);
            assert!(p.y >= y as f32 && p.y <= y as f32 + 1.0);
            assert!(p.z >= z as f32 && p.z <= z as f32 + 1.0);
        }
        // La 0.25 no las suelta: Tile.a(...) no tiene llamadores en su jar.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.particulas.clear();
        app.nivel.set(x, y, z, tiles::PIEDRA);
        assert!(app.romper(x, y, z));
        assert!(app.particulas.is_empty());
    }

    #[test]
    fn colocar_gasta_la_unidad_del_inventario() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        // Aire sobre una columna alta del centro, lejos del agua y del spawn.
        let (x, y, z) = (128, 128, 58);
        app.nivel.set(x, y, z, tiles::AIRE);
        app.nivel.set(x, y + 1, z, tiles::AIRE);
        app.nivel.set(x, y + 2, z, tiles::AIRE);
        // SurvivalMode.a(int): sin unidades el setTile ni se llama.
        assert!(!app.colocar(x, y, z));
        assert_eq!(app.nivel.get(x, y, z), tiles::AIRE);
        // Dos tablones recogidos: uno por casilla en el inventario.
        app.bloques[tiles::MADERA as usize] = 2;
        assert_eq!(app.inv_add(tiles::MADERA), Some(0));
        app.inv_count[0] = 2;
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        assert!(app.colocar(x, y, z));
        assert_eq!(app.nivel.get(x, y, z), tiles::MADERA);
        assert_eq!(app.inv_count[0], 1);
        assert_eq!(app.bloques[tiles::MADERA as usize], 1);
        assert!(app.colocar(x, y + 1, z));
        assert_eq!(app.nivel.get(x, y + 1, z), tiles::MADERA);
        // Inventory.removeResource deja la casilla vacia al llegar a cero y
        // getSelected pasa a -1: ya no hay bloque en la mano.
        assert_eq!(app.inv_count[0], 0);
        assert_eq!(app.inv_slots[0], -1);
        assert_eq!(app.pintura, tiles::AIRE);
        assert!(!app.colocar(x, y + 2, z));
        assert_eq!(app.nivel.get(x, y + 2, z), tiles::AIRE);
    }

    #[test]
    fn la_puntuacion_solo_cuenta_si_mata_el_jugador() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.sonido = false;
        // Si la carpeta del usuario ya tiene un mundo de 0.25, App::new lo
        // carga y no siembra mobs: el test necesita los suyos.
        if app.zombis.is_empty() {
            app.sembrar_inicial_survival();
        }
        // El mundo es aleatorio: a veces no sale un creeper o un segundo zombi.
        // Se crean a mano para que el test no dependa de la semilla.
        fn mete(app: &mut App, tipo: TipoMob) -> usize {
            let mut z = Zombie::new_tipo(&app.nivel, 128.0, 128.0, 60.0, tipo);
            z.e.set_pos(128.0, 128.0, 60.0);
            app.zombis.push(z);
            app.zombis.len() - 1
        }
        // Muerte entre mobs: Zombie.die(entity) le pasa el premio al asesino,
        // pero Entity.awardKillScore de un mob esta vacio.
        let i = match app.zombis.iter().position(|z| z.tipo == TipoMob::Zombi) {
            Some(i) => i,
            None => mete(&mut app, TipoMob::Zombi),
        };
        app.zombis[i].salud = 1;
        app.zombis[i].invulnerable = 0;
        app.zombis[i].hurt(5, None);
        app.matar_mob(i, Asesino::Mob);
        assert_eq!(app.puntuacion, 0);
        // Lava o ahogo: hurt(null, n), nadie suma.
        let j = match app.zombis.iter().position(|z| z.tipo == TipoMob::Creeper) {
            Some(j) => j,
            None => mete(&mut app, TipoMob::Creeper),
        };
        app.zombis[j].salud = 1;
        app.zombis[j].invulnerable = 0;
        app.zombis[j].hurt(10, None);
        app.matar_mob(j, Asesino::Nadie);
        assert_eq!(app.puntuacion, 0);
        // El jugador si: Player.awardKillScore es el unico que suma.
        let k = match app
            .zombis
            .iter()
            .position(|z| z.tipo == TipoMob::Zombi && z.salud > 0 && !z.premiado)
        {
            Some(k) => k,
            None => mete(&mut app, TipoMob::Zombi),
        };
        app.matar_mob(k, Asesino::Jugador);
        assert_eq!(app.puntuacion, 100);
    }

    #[test]
    fn al_morir_el_cuerpo_pasa_a_0_2_y_el_ojo_baja() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        assert!((app.jugador.ojo - 1.62).abs() < 1e-6);
        let z0 = app.jugador.z;
        app.dano_jugador(20);
        assert!(app.muerto);
        // Player.die: setSize(0.2, 0.2), heightOffset 0.1 y salto de 0.1.
        assert!((app.jugador.bb_ancho - 0.2).abs() < 1e-6);
        assert!((app.jugador.bb_alto - 0.2).abs() < 1e-6);
        assert!((app.jugador.ojo - 0.1).abs() < 1e-6);
        // Tolerancia de milesima: a estas coordenadas el f32 redondea.
        assert!((app.jugador.bb.x1 - app.jugador.bb.x0 - 0.2).abs() < 1e-3);
        assert!((app.jugador.bb.z1 - app.jugador.bb.z0 - 0.2).abs() < 1e-3);
        assert!((app.jugador.zd - 0.1).abs() < 1e-6);
        assert!((app.jugador.z - z0).abs() < 1e-6);
        // El cadaver sigue cayendo: el primer tick sube los 0.1 del salto y a
        // partir de ahi la gravedad lo baja.
        let antes = app.jugador.z;
        for _ in 0..20 {
            app.jugador.tick_con(&app.nivel, 0.0, 0.0, false, false, false, true);
        }
        assert!(app.jugador.z < antes);
        // Player.die (40 - 8000/(deathTime+200)): plana al morir y rodando
        // despues, sin pasar de 40 grados.
        let rodar = |d: f32| 40.0 - 8000.0 / (d + 200.0);
        assert!(rodar(0.0).abs() < 1e-6);
        assert!(rodar(20.0) > 0.0 && rodar(20.0) < rodar(200.0));
        assert!(rodar(100000.0) < 40.0);
    }

    #[test]
    fn el_jugador_no_atraviesa_suelos_a_ninguna_altura() {
        for altura in [18, 24, 30, 36, 42, 48, 52, 56, 60] {
            let mut nivel = Nivel::new(12345);
            // Una plataforma ancha y despejada: el jugador cae y luego camina
            // por encima, sin colinas naturales de por medio.
            for x in 64..192 {
                for y in 64..192 {
                    for z in 0..nivel.fondo {
                        let id = if z <= altura { tiles::PIEDRA } else { tiles::AIRE };
                        nivel.set(x as i32, y as i32, z as i32, id);
                    }
                }
            }
            let mut j = Jugador::new(256, 256, 64);
            j.set_pos(100.5, 170.5, 63.0);
            j.xo = j.x;
            j.yo = j.y;
            j.zo = j.z;
            let mut peor = f32::INFINITY;
            // 300 ticks son ~30 bloques andando: sigue dentro de la plataforma.
            for i in 0..300 {
                j.tick(&nivel, 1.0, 0.0, false, false);
                if i > 80 {
                    peor = peor.min(j.bb.z0);
                }
            }
            println!("altura={altura} z={:.3} pie={:.3} peor={peor:.3} on={}", j.z, j.bb.z0, j.on_ground);
            assert!(
                peor >= altura as f32 + 1.0,
                "altura={altura}: el jugador se hundio hasta pie={peor:.3}"
            );
        }
    }

    #[test]
    fn el_jugador_anda_sobre_una_plataforma_plana() {
        // 0.25 usa la fisica de Mob.travel: sobre suelo firme el jugador tiene
        // que avanzar con w. Si la caja queda una milesima dentro del bloque,
        // los clips horizontales devuelven 0 y se queda clavado en el sitio.
        let mut nivel = Nivel::new(12345);
        for x in 64..192 {
            for y in 64..192 {
                for z in 0..nivel.fondo {
                    let id = if z <= 40 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x as i32, y as i32, z as i32, id);
                }
            }
        }
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(100.5, 170.5, 45.0);
        for _ in 0..100 {
            j.tick_con(&nivel, 0.0, 0.0, false, false, false, true);
        }
        println!("asentado x={:.4} y={:.4} pie={:.4} on={} v=({:.4},{:.4})",
            j.x, j.y, j.bb.z0, j.on_ground, j.xd, j.yd);
        let y0 = j.y;
        for i in 0..40 {
            j.tick_con(&nivel, 1.0, 0.0, false, false, false, true);
            if i % 10 == 0 {
                println!("  i={i} y={:.4} pie={:.4} on={} vy={:.4}", j.y, j.bb.z0, j.on_ground, j.yd);
            }
        }
        println!("tras andar x={:.4} y={:.4} pie={:.4}", j.x, j.y, j.bb.z0);
        assert!(y0 - j.y > 1.0, "no anduvo: {y0:.4} -> {:.4}", j.y);
        assert!(j.bb.z0 >= 40.999, "se hundio: pie={:.4}", j.bb.z0);
    }

    #[test]
    fn la_rueda_cambia_de_casilla_en_la_barra_rapida() {
        // Inventory.swapPaint: selected -= signo(n), de 9 en 9.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        for (i, id) in [tiles::PIEDRA, tiles::TIERRA, tiles::MADERA]
            .iter()
            .enumerate()
        {
            if let Some(s) = app.inv_add(*id) {
                app.inv_count[s] = 1;
                let _ = i;
            }
        }
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        app.swap_paint(-1.0);
        assert_eq!(app.hotbar_sel, 1);
        assert_eq!(app.pintura, tiles::TIERRA);
        app.swap_paint(1.0);
        assert_eq!(app.hotbar_sel, 0);
        assert_eq!(app.pintura, tiles::PIEDRA);
        // Hacia atras desde la primera da la vuelta a la ultima casilla.
        app.swap_paint(1.0);
        assert_eq!(app.hotbar_sel, 8);
    }

    #[test]
    fn el_nuevo_nivel_estrena_mundo_y_inventario() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.inv_add(tiles::PIEDRA);
        app.salud = 4;
        app.puntuacion = 17;
        let viejo = (app.nivel.ancho, app.nivel.alto);
        app.generar_nivel_nuevo(0);
        // Small = 128x128 y un jugador nuevo: inventario vacio, vida y flechas
        // a tope y en el spawn del mundo nuevo.
        assert_eq!((app.nivel.ancho, app.nivel.alto), (128, 128));
        assert_ne!((app.nivel.ancho, app.nivel.alto), viejo);
        assert!(app.inv_slots.iter().all(|s| *s < 0));
        assert_eq!(app.pintura, 0);
        assert_eq!(app.salud, 20);
        assert_eq!(app.flechas, 20);
        assert_eq!(app.puntuacion, 0);
        assert!(!app.muerto && !app.pausa);
        assert!(app.jugador.x >= 0.0 && app.jugador.x < 128.0);
    }

    #[test]
    fn la_pantalla_de_nuevo_nivel_ofrece_los_tres_tamanos() {
        // c/f.java: Small, Normal, Huge y Cancel.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 2;
        assert_eq!(
            app.etiquetas_pausa(),
            vec!["Small", "Normal", "Huge", "Cancel"]
        );
        app.pausa_sel = 3;
        app.accion_pausa();
        assert_eq!(app.pausa_pagina, 0);
    }

    #[test]
    fn el_jugador_sale_del_agua_por_la_orilla_sin_hundirse() {
        // Mob.travel: nadando contra un borde con hueco 0.6 mas arriba, sube
        // 0.3 por tick. Antes se quedaba pegado y acababa dentro del bloque.
        let mut nivel = Nivel::new(12345);
        for x in 90..120 {
            for y in 90..120 {
                for z in 0..nivel.fondo {
                    let id = if z <= 40 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x as i32, y as i32, z as i32, id);
                }
            }
        }
        // Orilla: columna de piedra hasta z=44 en y <= 100.
        for x in 90..120 {
            for y in 90..101 {
                for z in 41..=44 {
                    nivel.set(x, y, z, tiles::PIEDRA);
                }
            }
        }
        for x in 90..120 {
            for y in 101..120 {
                for z in 41..=44 {
                    nivel.set(x, y, z, tiles::AGUA);
                }
            }
        }
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(105.5, 108.5, 43.0);
        j.y_rot = 0.0; // mira hacia -y, donde esta la orilla
        let mut peor = f32::INFINITY;
        for _ in 0..160 {
            j.tick_con(&nivel, 1.0, 0.0, true, true, false, true);
            peor = peor.min(j.bb.z0);
            if j.y < 100.0 {
                break;
            }
        }
        println!("orilla y={:.2} pie={:.2} peor={peor:.2}", j.y, j.bb.z0);
        assert!(peor >= 40.99, "se hundio hasta pie={peor:.3}");
        assert!(j.y < 101.0, "no subio a la orilla: y={:.2}", j.y);
        assert!(j.bb.z0 >= 43.9, "no salio del agua: pie={:.2}", j.bb.z0);
    }

    #[test]
    fn el_jugador_cae_y_se_queda_sobre_el_suelo() {
        let nivel = Nivel::new(12345);
        let base = nivel.light[128 + 128 * nivel.ancho];
        let mut j = Jugador::new(256, 256, 64);
        j.set_pos(128.5, 128.5, 74.0);
        j.xo = j.x;
        j.yo = j.y;
        j.zo = j.z;
        for i in 0..400 {
            j.tick(&nivel, 0.0, 0.0, false, false);
            if i % 20 == 0 {
                println!("i={i} z={:.3} z0={:.3} on={}", j.z, j.z - 1.62, j.on_ground);
            }
        }
        println!("base={base} z={:.3}", j.z);
        assert!(j.z >= base as f32 + 1.0, "se hundio: z={} base={}", j.z, base);
    }

    #[test]
    fn el_jugador_cae_en_el_mundo_largo_de_013a() {
        let nivel = Nivel::new_013a_dev(12345);
        assert_eq!((nivel.ancho, nivel.alto, nivel.fondo), (32, 512, 64));
        let mut j = Jugador::new(32, 512, 64);
        j.set_pos(16.0, 256.0, 74.0);
        for _ in 0..400 {
            j.tick(&nivel, 0.0, 0.0, false, false);
        }
        // La superficie plana está en z=32; el jugador debe quedar encima, no
        // atravesarla ni caer fuera del mundo.
        assert!(j.z >= 33.0 && j.z < 35.0, "z inesperado en mundo largo: {}", j.z);
    }

    #[test]
    fn los_comandos_de_mundo_mueven_al_jugador() {
        let mut app = App::new("c0.0.18a", Modo::Clasico);
        app.ejecutar_comando("/teleport 10 20 30");
        assert!((app.jugador.x - 10.0).abs() < 0.01);
        assert!((app.jugador.y - 20.0).abs() < 0.01);
        assert!((app.jugador.z - 30.0).abs() < 0.01);
        assert!(app.chat_log.iter().any(|l| l.contains("Teleportado")));
        app.ejecutar_comando("/setspawn");
        app.ejecutar_comando("/teleport 1 2 3");
        app.ejecutar_comando("/spawn");
        assert!((app.jugador.x - 10.0).abs() < 0.01);
        assert!((app.jugador.y - 20.0).abs() < 0.01);
        assert!((app.jugador.z - 30.0).abs() < 0.01);
        app.ejecutar_comando("/broadcast hola");
        assert!(app.chat_log.iter().any(|l| l.contains("[Servidor] hola")));
        app.ejecutar_comando("/kick");
        assert!(app.chat_log.iter().any(|l| l.contains("solitario")));
    }

    #[test]
    fn las_teclas_de_bloque_son_las_teclas_fisicas_del_original() {
        assert_eq!(bloque_para_tecla("rd-20090515", "1"), Some(tiles::PIEDRA));
        assert_eq!(bloque_para_tecla("rd-20090515", "2"), Some(tiles::TIERRA));
        assert_eq!(bloque_para_tecla("rd-20090515", "3"), Some(tiles::LADRILLO));
        assert_eq!(bloque_para_tecla("rd-20090515", "4"), Some(tiles::MADERA));
        // El sapling llega en rd-161348: en rd-20090515 la 6 no hace nada.
        assert_eq!(bloque_para_tecla("rd-20090515", "6"), None);
        assert_eq!(bloque_para_tecla("rd-161348", "6"), Some(tiles::ARBUSTO));
        // La 5 y la 7 no seleccionan bloque en RubyDung.
        assert_eq!(bloque_para_tecla("rd-20090515", "5"), None);
        assert_eq!(bloque_para_tecla("rd-20090515", "7"), None);
        // rd-160052 no define Bush: la 6 no debe seleccionar nada.
        assert_eq!(bloque_para_tecla("rd-160052", "6"), None);
        // Hasta 0.0.13a_03 no hay teclas para agua, lava ni bedrock: el jar
        // solo asigna 1/2/3/4/6 a piedra, tierra, ladrillo, madera y arbusto.
        for version in [
            "c0.0.11a",
            "c0.0.12a",
            "c0.0.12a_01",
            "c0.0.12a_02",
            "c0.0.12a_03",
            "c0.0.13a",
            "c0.0.13a_03",
        ] {
            assert_eq!(bloque_para_tecla(version, "6"), Some(tiles::ARBUSTO), "{version}");
            assert_eq!(bloque_para_tecla(version, "5"), None, "{version}");
            assert_eq!(bloque_para_tecla(version, "7"), None, "{version}");
            assert_eq!(bloque_para_tecla(version, "8"), None, "{version}");
            assert_eq!(bloque_para_tecla(version, "9"), None, "{version}");
        }
        // 0.0.14a estrena las nueve teclas y la paleta con los bloques nuevos;
        // la 6 pasa al tronco y el arbusto baja a la 5 (c.java del jar).
        assert_eq!(bloque_para_tecla("c0.0.14a", "1"), Some(tiles::PIEDRA));
        assert_eq!(bloque_para_tecla("c0.0.14a", "2"), Some(tiles::TIERRA));
        assert_eq!(bloque_para_tecla("c0.0.14a", "3"), Some(tiles::LADRILLO));
        assert_eq!(bloque_para_tecla("c0.0.14a", "4"), Some(tiles::MADERA));
        assert_eq!(bloque_para_tecla("c0.0.14a", "5"), Some(tiles::ARBUSTO));
        assert_eq!(bloque_para_tecla("c0.0.14a", "6"), Some(tiles::TRONCO));
        assert_eq!(bloque_para_tecla("c0.0.14a", "7"), Some(tiles::HOJAS));
        assert_eq!(bloque_para_tecla("c0.0.14a", "8"), Some(tiles::ARENA));
        assert_eq!(bloque_para_tecla("c0.0.14a", "9"), Some(tiles::GRAVA));
    }
    #[test]
    fn la_niebla_de_lava_de_012a_sale_del_jar() {
        // _03 es el unico jar conservado de la familia; la wiki describe la
        // misma niebla fina y naranja para el 0.0.12a base.
        for v in ["c0.0.12a", "c0.0.12a_01", "c0.0.12a_02", "c0.0.12a_03"] {
            assert_eq!(fog_lava(v), (0.2, [0.5, 0.3, 0.0, 1.0]), "{v}");
        }
        assert_eq!(fog_lava("c0.0.13a_03"), (2.0, [0.6, 0.1, 0.0, 1.0]));
        assert_eq!(fog_lava("c0.0.14a"), (2.0, [0.6, 0.1, 0.0, 1.0]));
    }

    #[test]
    fn la_dureza_sale_del_jar() {
        // Tile.h() de 0.25: segundos * 20 en el constructor de cada tile.
        assert_eq!(tiles::dureza(tiles::PIEDRA), 20);
        assert_eq!(tiles::dureza(tiles::CESPED), 12);
        assert_eq!(tiles::dureza(tiles::TIERRA), 10);
        assert_eq!(tiles::dureza(tiles::GRAVA), 12);
        assert_eq!(tiles::dureza(tiles::HOJAS), 4);
        assert_eq!(tiles::dureza(tiles::CRISTAL), 6);
        assert_eq!(tiles::dureza(tiles::MADERA), 40);
        assert_eq!(tiles::dureza(tiles::TRONCO), 50);
        assert_eq!(tiles::dureza(tiles::MENA_CARBON), 60);
        assert_eq!(tiles::dureza(tiles::ROSA), 0);
    }

    #[test]
    fn la_piedra_no_se_rompe_de_un_clic() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y, z) = (128, 128, 60);
        app.nivel.set(x, y, z, tiles::PIEDRA);
        // SurvivalMode.a(III): con dureza solo fija el objetivo, no rompe.
        app.empezar_romper(x, y, z);
        assert_eq!(app.nivel.get(x, y, z), tiles::PIEDRA);
        assert_eq!(app.romper_pos, Some((x, y, z)));
        assert_eq!(app.romper_prog, 0);
        // Una seta (dureza 0) si cae al primer clic.
        app.nivel.set(x, y, z, tiles::CHAMPINON_MARRON);
        app.empezar_romper(x, y, z);
        assert_eq!(app.nivel.get(x, y, z), tiles::AIRE);
    }

    #[test]
    fn las_setas_se_usan_con_el_derecho() {
        // SurvivalMode.a(Player, elegido): marron cura 5, roja hace 3.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.inv_add(tiles::CHAMPINON_MARRON);
        app.inv_count[0] = 1;
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        app.salud = 10;
        assert!(app.usar_seleccionado());
        assert_eq!(app.salud, 15);
        assert_eq!(app.inv_count[0], 0);

        app.inv_add(tiles::CHAMPINON_ROJO);
        app.inv_count[0] = 1;
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        app.salud = 20;
        app.invulnerable = 0;
        assert!(app.usar_seleccionado());
        assert_eq!(app.salud, 17);

        // Sin setas en la mano no hay uso.
        app.sincronizar_barra();
        app.pintura = tiles::PIEDRA;
        assert!(!app.usar_seleccionado());
    }

    #[test]
    fn la_seta_recogida_entra_en_la_mano_y_se_puede_comer() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
        app.items.push(Item::nuevo(
            px,
            py,
            pz - 0.5,
            tiles::CHAMPINON_MARRON,
            tiles::textura_particula(tiles::CHAMPINON_MARRON),
        ));
        app.recoger_items();
        assert!(app.inv_slot(tiles::CHAMPINON_MARRON).is_some());
        assert_eq!(app.pintura, tiles::CHAMPINON_MARRON);
        app.salud = 10;
        assert!(app.usar_seleccionado());
        assert_eq!(app.salud, 15);
    }

    #[test]
    fn el_agua_no_se_puede_apuntar_ni_romper() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.jugador.set_pos(100.5, 100.5, 60.0);
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        app.nivel.set(100, 99, 60, tiles::AGUA);
        app.nivel.set(100, 97, 60, tiles::PIEDRA);
        // El pick atraviesa el agua y llega a la piedra de detras.
        let hit = app.raycast(app.jugador.camara(1.0)).unwrap();
        assert_eq!(hit.0, (100, 97, 60));
        assert!(!app.romper(100, 99, 60));
        assert_eq!(app.nivel.get(100, 99, 60), tiles::AGUA);
    }

    #[test]
    fn el_aire_baja_bajo_el_agua_y_se_recupera_fuera() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y) = (
            app.jugador.x.floor() as i32,
            app.jugador.y.floor() as i32,
        );
        let z = (app.jugador.z + 0.12).floor() as i32;
        app.nivel.set(x, y, z, tiles::AGUA);
        app.actualizar_aire();
        assert_eq!(app.aire, 299);
        app.nivel.set(x, y, z, tiles::AIRE);
        app.actualizar_aire();
        assert_eq!(app.aire, 300);
    }

    #[test]
    fn la_lava_quita_diez_de_vida_al_jugador() {
        // Mob.tick: isInLava() -> hurt(null, 10), sin esperar al aire.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let x = app.jugador.x.floor() as i32;
        let y = app.jugador.y.floor() as i32;
        let z = (app.jugador.bb.z0 + 0.1).floor() as i32;
        app.nivel.set(x, y, z, tiles::LAVA);
        app.actualizar_aire();
        assert_eq!(app.salud, 10);
    }

    #[test]
    fn la_caida_usa_ceil_como_cause_fall_damage() {
        // (int)Math.ceil(3,5 - 3) = 1: con floor no quitaba nada.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.caida = 3.5;
        app.jugador.on_ground = true;
        app.actualizar_caida();
        assert_eq!(app.salud, 19);
    }

    #[test]
    fn el_menu_viejo_togglea_mostrar_fps_y_no_oculta_el_hud() {
        let mut app = App::new("c0.0.23a", Modo::Clasico);
        app.pausa = true;
        app.pausa_sel = 1;
        let hud_antes = app.hud_visible;
        app.accion_pausa();
        assert!(app.show_fps);
        assert_eq!(app.hud_visible, hud_antes);
    }

    #[test]
    fn show_fps_del_menu_025_solo_cambia_el_contador() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 1;
        app.pausa_sel = 5;
        let hud_antes = app.hud_visible;
        app.accion_pausa();
        assert!(app.show_fps);
        assert_eq!(app.hud_visible, hud_antes);
    }

    #[test]
    fn los_toggles_del_menu_025_cambian_solo_su_opcion() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 1;
        let hud = app.hud_visible;
        app.pausa_sel = 3;
        let sonido = app.sonido;
        app.accion_pausa();
        assert_eq!(app.sonido, !sonido);
        app.pausa_sel = 4;
        let invertir = app.invertir_y;
        app.accion_pausa();
        assert_eq!(app.invertir_y, !invertir);
        app.pausa_sel = 6;
        let vista = app.vista;
        app.accion_pausa();
        assert_eq!(app.vista, (vista + 1) & 3);
        app.pausa_sel = 5;
        app.accion_pausa();
        assert!(app.show_fps);
        assert_eq!(app.hud_visible, hud);
        app.pausa_sel = 0;
        app.accion_pausa();
        assert_eq!(app.pausa_pagina, 0);
    }

    #[test]
    fn f3_no_oculta_el_hud_de_025_y_si_el_de_023a() {
        let mut survival = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let hud = survival.hud_visible;
        // La linea de fps/chunks empieza apagada y F3 la enciende entera; el
        // titulo de version sigue visible, como showFrameRate en el jar.
        assert!(!survival.contador_visible());
        survival.alternar_fps();
        assert!(survival.show_fps);
        assert!(survival.contador_visible());
        assert_eq!(survival.hud_visible, hud);
        survival.alternar_fps();
        assert!(!survival.show_fps);
        assert!(!survival.contador_visible());
        assert_eq!(survival.hud_visible, hud);
        let mut classic = App::new("c0.0.23a", Modo::Clasico);
        let fps = classic.show_fps;
        let hud_classic = classic.hud_visible;
        classic.alternar_fps();
        assert_eq!(classic.show_fps, fps);
        assert_ne!(classic.hud_visible, hud_classic);
    }

    #[test]
    fn el_rumbo_de_un_mob_usa_el_plano_x_y_y_la_altura_z() {
        let (rot, pitch) = rumbo_hacia(5.0, 0.0, 0.0);
        assert!((rot - std::f32::consts::FRAC_PI_2).abs() < 0.001);
        assert!(pitch.abs() < 0.001);
        let (rot, pitch) = rumbo_hacia(0.0, 5.0, 0.0);
        assert!(rot.abs() < 0.001);
        assert!(pitch.abs() < 0.001);
        // Objetivo por encima: el port mira hacia arriba (pitch negativo).
        let (_, arriba) = rumbo_hacia(5.0, 0.0, 5.0);
        let (_, abajo) = rumbo_hacia(5.0, 0.0, -5.0);
        assert!(arriba < 0.0);
        assert!(abajo > 0.0);
    }

    #[test]
    fn el_menu_de_024_tiene_siete_ajustes_y_save_apagado() {
        let mut app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 1;
        let e = app.etiquetas_pausa();
        // c/e.java: siete ajustes, Controls... y Done. No hay Limit framerate.
        assert_eq!(e.len(), 9);
        assert_eq!(e[0], "Done");
        assert_eq!(e[1], "Controls...");
        assert_eq!(e[8], "3d anaglyph: OFF");
        assert!(!e.iter().any(|l| l.contains("Limit framerate")));
        assert_eq!(app.ancho_boton_pausa(2), 150.0);
        assert_eq!(app.ancho_boton_pausa(0), 200.0);
        // Save level.. esta apagado en 0.24; Load tambien.
        app.pausa_pagina = 0;
        assert!(app.pausa_boton_apagado(3));
        assert!(app.pausa_boton_apagado(4));
        assert!(!app.pausa_boton_apagado(2));
        // 0.25 enciende Save y deja Load apagado.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.pausa = true;
        assert!(!app.pausa_boton_apagado(3));
        assert!(app.pausa_boton_apagado(4));
        // 0.28 tiene los dos activos.
        let mut app = App::new("0.28_01", Modo::Clasico);
        app.pausa = true;
        assert!(!app.pausa_boton_apagado(3));
        assert!(!app.pausa_boton_apagado(4));
    }

    #[test]
    fn la_muerte_de_024_solo_tiene_generate() {
        let mut app = App::new("0.24_SURVIVAL_TEST", Modo::Clasico);
        app.muerto = true;
        assert_eq!(app.botones_muerte_hud().len(), 1);
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.muerto = true;
        assert_eq!(app.botones_muerte_hud().len(), 2);
    }

    #[test]
    fn el_contador_de_023a_lo_enciende_show_fps() {
        let mut app = App::new("c0.0.23a", Modo::Clasico);
        assert!(!app.contador_visible());
        app.show_fps = true;
        assert!(app.contador_visible());
        app.hud_visible = false;
        assert!(app.contador_visible());
    }

    #[test]
    fn save_level_esta_activo_en_el_menu_de_pausa() {
        let app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let etiquetas = app.etiquetas_pausa();
        assert_eq!(etiquetas[3], "Save level..");
        assert_eq!(etiquetas[4], "&7Load level..");
    }

    #[test]
    fn la_grieta_avanza_con_el_progreso() {
        // h = (f + parcial - 1) / dureza, textura 240 + (int)(h * 10).
        assert_eq!(App::grieta_textura(0, 0.5, 20), None);
        assert_eq!(App::grieta_textura(1, 0.5, 20), Some(240));
        assert_eq!(App::grieta_textura(10, 0.5, 20), Some(244));
        assert_eq!(App::grieta_textura(19, 1.0, 20), Some(249));
        // En el ultimo tick de las hojas (4) h vale 1 y el jar llega a la 250.
        assert_eq!(App::grieta_textura(3, 0.5, 4), Some(246));
        assert_eq!(App::grieta_textura(4, 1.0, 4), Some(250));
    }

    #[test]
    fn los_drops_siguen_tile_f_y_g() {
        // Tile.e: suelta Tile.f() copias de Tile.g(). El tronco, 3-5 tablones
        // (d.f() = nextInt(3)+3); las hojas, 1 arbusto con 1/10 (1/6 en 0.24);
        // el cesped, una tierra.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y, z) = (128, 128, 60);
        app.items.clear();
        app.nivel.set(x, y, z, tiles::TRONCO);
        assert!(app.romper(x, y, z));
        assert!((3..=5).contains(&app.items.len()), "items={}", app.items.len());
        assert!(app.items.iter().all(|i| i.recurso == tiles::MADERA));

        // 200 hojas: alguna suelta arbusto (probabilidad de fallar 0,9^200) y
        // nunca suelta otra cosa.
        app.items.clear();
        for i in 0..200 {
            app.nivel.set(x, y, z, tiles::HOJAS);
            assert!(app.romper(x, y, z));
            let _ = i;
        }
        assert!(!app.items.is_empty());
        assert!(app.items.len() <= 200);
        assert!(app.items.iter().all(|i| i.recurso == tiles::ARBUSTO));

        app.items.clear();
        app.nivel.set(x, y, z, tiles::CESPED);
        assert!(app.romper(x, y, z));
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].recurso, tiles::TIERRA);
    }

}

#[cfg(test)]
mod tests_tardia {
    use super::*;

    #[test]
    fn la_familia_tardia_es_028_a_030_creativo() {
        for v in [
            "0.28_01",
            "0.29",
            "0.29_01",
            "0.29_02",
            "0.30-c",
            "0.30_01c",
        ] {
            assert!(es_tardia(v));
            assert!(!es_supervivencia(v));
            // 0.28 sube el alcance de construccion a 5 bloques en creativo.
            assert_eq!(alcance_construccion(v), 5.0);
        }
        // 0.30-s es el unico superviviente de la familia y no es creativo.
        assert!(es_030_s("0.30-s"));
        assert!(es_supervivencia("0.30-s"));
        assert!(!es_tardia("0.30-s"));
        assert_eq!(alcance_construccion("0.30-s"), 4.0);
        assert!(!es_tardia("0.27_SURVIVAL_TEST"));
        assert!(!es_tardia("0.24_SURVIVAL_TEST"));
        // Pasos y audio: el jar los dispara en 0.26-0.30, no solo en 0.24/0.25.
        assert!(hay_pasos("0.30-s"));
        assert!(hay_pasos("0.30-c"));
        assert!(hay_pasos("0.28_01"));
        assert!(hay_pasos("0.27_SURVIVAL_TEST"));
        assert!(hay_pasos("0.25_SURVIVAL_TEST"));
        assert!(!hay_pasos("rd-161348"));
        assert!(!hay_pasos("c0.0.14a"));
        // d/a.a(Player): los nueve primeros de la lista a del jar.
        assert_eq!(
            hotbar_tardia(),
            [
                tiles::PIEDRA,
                tiles::LADRILLO,
                tiles::LADRILLOS,
                tiles::TIERRA,
                tiles::MADERA,
                tiles::TRONCO,
                tiles::HOJAS,
                tiles::CRISTAL,
                tiles::LOSA_MITAD,
            ]
        );
        // 0.20a (36) + los siete de 0.27 + obsidiana = 44 bloques; caben en
        // las cinco filas de la rejilla (45 casillas).
        assert_eq!(paleta_tardia().len(), 44);
        assert_eq!(paleta_tardia().last(), Some(&tiles::OBSIDIANA));
    }

    #[test]
    fn la_028_arranca_en_creativo_con_su_paleta() {
        // App::new no crea ventana: solo prepara nivel, jugador y estado.
        let app = App::new("0.28_01", Modo::Clasico);
        assert_eq!(app.hotbar, hotbar_tardia());
        assert_eq!(app.inventario_ids, paleta_tardia());
        assert_eq!(app.pintura, tiles::PIEDRA);
        // Level.a de 0.28 llama a su spawner inicial; su unico tipo es oveja.
        assert!(!app.zombis.is_empty());
        assert!(app.zombis.iter().all(|z| z.tipo == TipoMob::Oveja));
        assert!(app.items.is_empty());
    }

    #[test]
    fn la_030_s_arranca_con_tnt_y_spawner() {
        // d/c.b(Player): TNT x10 en la ultima casilla; el spawner inicial del
        // jar llena el mundo con los seis tipos (incluida la oveja).
        let app = App::new("0.30-s", Modo::Clasico);
        assert_eq!(app.inv_slots[8], tiles::TNT as i32);
        assert_eq!(app.inv_count[8], 10);
        assert_eq!(app.hotbar[8], tiles::TNT);
        assert!(app.hotbar_sel < 8);
        assert!(!app.zombis.is_empty());
    }

    #[test]
    fn la_oveja_tiene_lana_y_el_modelo_del_jar() {
        let nivel = Nivel::new_clasico_024(12345);
        let oveja = Zombie::new_tipo(&nivel, 128.0, 128.0, 70.0, TipoMob::Oveja);
        assert_eq!(oveja.fur.len(), 6);
        assert!(oveja.has_fur);
        assert_eq!(oveja.altura_jar(), 1.72);
        assert_eq!(oveja.e.ancho, 1.4);
        assert_eq!(oveja.e.alto, 1.72);
    }

    #[test]
    fn los_titulos_del_hud_tardio_son_los_del_jar() {
        assert_eq!(titulo_hud("0.28_01"), "0.28_01");
        assert_eq!(titulo_hud("0.29"), "0.29");
        assert_eq!(titulo_hud("0.29_01"), "0.29_01");
        assert_eq!(titulo_hud("0.29_02"), "0.29_02");
        // Los tres jars de 0.30 imprimen solo "0.30".
        assert_eq!(titulo_hud("0.30-c"), "0.30");
        assert_eq!(titulo_hud("0.30-s"), "0.30");
        assert_eq!(titulo_hud("0.30_01c"), "0.30");
    }

    #[test]
    fn las_opciones_tardias_son_las_del_jar() {
        let mut app = App::new("0.28_01", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 1;
        let e = app.etiquetas_pausa();
        assert_eq!(e.len(), 10);
        assert_eq!(e[0], "Done");
        assert_eq!(e[1], "Controls...");
        assert_eq!(e[2], "Music: ON");
        assert_eq!(e[3], "Sound: ON");
        assert_eq!(e[4], "Invert mouse: OFF");
        assert_eq!(e[5], "Show FPS: OFF");
        assert_eq!(e[6], "Render distance: FAR");
        assert_eq!(e[7], "View bobbing: ON");
        assert_eq!(e[8], "3d anaglyph: OFF");
        assert_eq!(e[9], "Limit framerate: OFF");
        // Dos columnas de 150x20, Controls en c/6+132 y Done en c/6+168.
        let (x2, y2) = app.boton_pausa_pos(2);
        let (x3, y3) = app.boton_pausa_pos(3);
        let (x9, y9) = app.boton_pausa_pos(9);
        let (_, y0) = app.boton_pausa_pos(0);
        let (_, y1) = app.boton_pausa_pos(1);
        assert_eq!((x2, y2), (5.0, 40.0));
        assert_eq!((x3, y3), (165.0, 40.0));
        assert_eq!((x9, y9), (165.0, 112.0));
        assert_eq!(y1, 172.0);
        assert_eq!(y0, 208.0);
        assert_eq!(app.ancho_boton_pausa(2), 150.0);
        assert_eq!(app.ancho_boton_pausa(0), 200.0);
    }

    #[test]
    fn options_controls_y_done_recorren_las_paginas_del_jar() {
        let mut app = App::new("0.28_01", Modo::Clasico);
        app.pausa = true;
        app.pausa_pagina = 0;
        app.pausa_sel = 1; // Options...
        app.accion_pausa();
        assert_eq!((app.pausa_pagina, app.pausa_sel), (1, 0));
        app.pausa_sel = 1; // Controls...
        app.accion_pausa();
        assert_eq!((app.pausa_pagina, app.pausa_sel), (3, 0));
        assert_eq!(app.etiquetas_pausa().last().map(String::as_str), Some("Done"));
        app.pausa_sel = 10; // Done
        app.accion_pausa();
        assert_eq!((app.pausa_pagina, app.pausa_sel), (1, 1));
        app.pausa_sel = 6; // Render distance
        app.accion_pausa();
        assert_eq!(app.vista, 1);
        assert!(!app.distancia_corta);
        app.accion_pausa();
        assert_eq!(app.vista, 2);
        assert!(app.distancia_corta);
        app.pausa_sel = 2; // Music
        app.accion_pausa();
        assert!(!app.musica);
        // Izquierda/derecha cambian de columna, no ejecutan el ajuste.
        app.pausa_sel = 6;
        app.mover_pausa_col(1);
        assert_eq!(app.pausa_sel, 7);
        assert!(app.distancia_corta);
    }

    #[test]
    fn el_menu_tardio_activa_load_level() {
        let app = App::new("0.28_01", Modo::Clasico);
        let e = app.etiquetas_pausa();
        assert_eq!(e[3], "Save level..");
        assert_eq!(e[4], "Load level..");
    }

    #[test]
    fn esquilar_una_oveja_suelta_lana_y_no_hace_dano() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.zombis.clear();
        app.items.clear();
        let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
        let mut oveja = Zombie::new_tipo(&app.nivel, px + 2.0, py, pz, TipoMob::Oveja);
        oveja.e.set_pos(px + 2.0, py, pz);
        oveja.salud = 20;
        app.zombis.push(oveja);

        app.golpear_mob(0);
        assert!(!app.zombis[0].has_fur);
        assert_eq!(app.zombis[0].salud, 20, "esquilar no hace dano");
        assert!((1..=3).contains(&app.items.len()));
        assert!(app.items.iter().all(|i| i.recurso == tiles::TELA_BLANCA));
        // Sheep.hurt usa `this.y` (pies + 1.72), no los pies.
        assert!((app.items[0].z - (pz + 1.72)).abs() < 1e-5);

        // Sin lana, el siguiente golpe si hace los 4 de dano del jugador.
        app.golpear_mob(0);
        assert_eq!(app.zombis[0].salud, 16);
    }
}

/// Piel 64x64 empaquetada en el binario para el modo de mobs alternativo que
/// enciende el launcher con `RD_MOBS_ALT`. No se descarga ni se busca en disco.
const PIEL_MOBS_ALT: &[u8] = include_bytes!("../../assets/skins/alt.png");

/// Un humanoide (zombi, esqueleto) cambia la piel del jar por la empaquetada.
/// Se copian las regiones del formato 64x32 que entiende el modelo del jar
/// (cabeza 0,0; cuerpo 16,16; brazo 40,16; pierna 0,16) desde la piel 64x64;
/// las UV de la izquierda reusan las mismas, como en el formato antiguo.
/// Donde la piel no pinta (alfa 0) se queda el pixel del mob, asi el zombi
/// conserva su ropa verde si la piel no trae esa parte.
fn pegar_piel_humanoide(tira: &mut [u8], ancho: u32, trozo: u32, piel: &(u32, u32, Vec<u8>)) {
    let (pw, ph, px) = (piel.0, piel.1, &piel.2);
    if pw < 64 || ph < 32 {
        return;
    }
    for (rx, ry, rw, rh) in [(0u32, 0u32, 32u32, 16u32), (16, 16, 24, 16), (40, 16, 16, 16), (0, 16, 16, 16)] {
        for y in ry..ry + rh {
            for x in rx..rx + rw {
                let src = ((y * pw + x) * 4) as usize;
                if px[src + 3] < 8 {
                    continue;
                }
                let dst = ((y * ancho + trozo * 64 + x) * 4) as usize;
                tira[dst..dst + 3].copy_from_slice(&px[src..src + 3]);
                tira[dst + 3] = 255;
            }
        }
    }
}

/// Solo la cara de un mob (creeper, arana): los 8x8 frontales de la cabeza de
/// la piel (8,8) van al marco de la cara del mob, tambien 8x8, sin escalar.
/// El cuerpo y la forma no se tocan.
fn pegar_cara(tira: &mut [u8], ancho: u32, trozo: u32, fx: u32, fy: u32, piel: &(u32, u32, Vec<u8>)) {
    let (pw, ph, px) = (piel.0, piel.1, &piel.2);
    if pw < 16 || ph < 16 {
        return;
    }
    for y in 0..8u32 {
        for x in 0..8u32 {
            let src = (((8 + y) * pw + (8 + x)) * 4) as usize;
            if px[src + 3] < 8 {
                continue;
            }
            let dst = (((fy + y) * ancho + trozo * 64 + fx + x) * 4) as usize;
            tira[dst..dst + 3].copy_from_slice(&px[src..src + 3]);
            tira[dst + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests_casillas_y_pila {
    use super::*;

    fn app_030s_con_pila() -> (App, i32, i32, i32) {
        let mut app = App::new("0.30-s", Modo::Clasico);
        let (x, y, suelo) = (20, 20, 50);
        for z in suelo - 1..suelo + 5 {
            app.nivel.set(x, y, z, tiles::AIRE);
        }
        app.nivel.set(x, y, suelo - 1, tiles::PIEDRA);
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, suelo as f32 + 1.62);
        app.inv_slots = [-1; 9];
        app.inv_count = [0; 9];
        app.inv_slots[0] = tiles::PIEDRA as i32;
        app.inv_count[0] = 64;
        app.hotbar_sel = 0;
        app.pintura = tiles::PIEDRA;
        app.sincronizar_barra();
        (app, x, y, suelo)
    }

    #[test]
    fn no_se_coloca_un_bloque_dentro_del_jugador() {
        // l.java: player.bb.intersects(Tile.b(x,y,z)) cancela la colocacion
        // antes de gameMode.a, asi que el inventario no cambia.
        let (mut app, x, y, suelo) = app_030s_con_pila();
        assert!(!app.colocacion_valida(x, y, suelo));
        assert!(!app.colocar(x, y, suelo));
        assert_eq!(app.nivel.get(x, y, suelo), tiles::AIRE);
        assert_eq!(app.inv_count[0], 64);
    }

    #[test]
    fn colocar_en_agua_reemplaza_y_gasta_una() {
        // l.java de 0.28-0.30-s deja pintar sobre los cuatro tiles de liquido
        // (a.l/m/n/o); el agua del port se reduce a AGUA, pero la regla es la
        // misma: se sustituye y se gasta una unidad.
        let (mut app, x, y, suelo) = app_030s_con_pila();
        app.jugador.set_pos(x as f32 + 8.5, y as f32 + 8.5, suelo as f32 + 1.62);
        app.nivel.set(x, y, suelo, tiles::AGUA);
        assert!(app.colocacion_valida(x, y, suelo));
        assert!(app.colocar(x, y, suelo));
        assert_eq!(app.nivel.get(x, y, suelo), tiles::PIEDRA);
        assert_eq!(app.inv_count[0], 63);
    }

    #[test]
    fn apuntar_a_una_flor_no_gasta_ni_la_borra() {
        // La condicion del jar solo perdona aire y liquido. Una planta es un
        // tile no nulo y no liquido: no se puede sustituir de golpe.
        let (mut app, x, y, suelo) = app_030s_con_pila();
        app.jugador.set_pos(x as f32 + 8.5, y as f32 + 8.5, suelo as f32 + 1.62);
        app.nivel.set(x, y, suelo, tiles::DENTELEON);
        assert!(!app.colocacion_valida(x, y, suelo));
        assert!(!app.colocar(x, y, suelo));
        assert_eq!(app.nivel.get(x, y, suelo), tiles::DENTELEON);
        assert_eq!(app.inv_count[0], 64);
    }

    #[test]
    fn en_025_tampoco_se_gasta_si_el_objetivo_esta_lleno() {
        // l.java de 0.24/0.25 usa la misma condicion: aire o los cuatro tiles
        // de liquido. Apuntar a una esquina de piedra no puede gastar madera.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        app.jugador.set_pos(1.5, 1.5, 60.0);
        app.nivel.set(40, 40, 50, tiles::LADRILLO);
        app.inv_slots = [-1; 9];
        app.inv_count = [0; 9];
        app.inv_slots[0] = tiles::MADERA as i32;
        app.inv_count[0] = 5;
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        assert_eq!(app.pintura, tiles::MADERA);
        assert!(!app.colocar(40, 40, 50));
        assert_eq!(app.nivel.get(40, 40, 50), tiles::LADRILLO);
        assert_eq!(app.inv_count[0], 5);
        // Y sobre agua si reemplaza y gasta una.
        app.nivel.set(41, 40, 50, tiles::AGUA);
        assert!(app.colocar(41, 40, 50));
        assert_eq!(app.nivel.get(41, 40, 50), tiles::MADERA);
        assert_eq!(app.inv_count[0], 4);
    }

    #[test]
    fn el_boton_de_pausa_se_resalta_con_el_raton_encima() {
        // gui.png elige la fila por estado: 46 normal, 66 resaltado. El jar
        // resalta el boton bajo el raton (n.java: super.a(mouseX, mouseY)).
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.pausa = true;
        let i = 1; // Options...
        let (bx, by) = app.boton_pausa_pos(i);
        let ancho = app.ancho_boton_pausa(i);
        assert_eq!(app.estado_boton_pausa(i, bx + ancho / 2.0, by + 10.0), 2);
        assert_eq!(app.estado_boton_pausa(i, bx - 5.0, by + 10.0), 1);
        assert_eq!(app.estado_boton_pausa(i, bx + ancho / 2.0, by + 25.0), 1);
    }

    #[test]
    fn apuntar_a_un_bloque_lleno_no_gasta_ni_lo_sustituye() {
        // El jar solo deja colocar sobre aire o una planta: `object != null`
        // cancela antes de tocar el inventario. Un clic torcido a una esquina
        // no puede convertir piedra en madera ni gastar una unidad.
        let (mut app, x, y, suelo) = app_030s_con_pila();
        app.jugador.set_pos(x as f32 + 8.5, y as f32 + 8.5, suelo as f32 + 1.62);
        app.nivel.set(x, y, suelo, tiles::LADRILLO);
        assert!(!app.colocacion_valida(x, y, suelo));
        assert!(!app.colocar(x, y, suelo));
        assert_eq!(app.nivel.get(x, y, suelo), tiles::LADRILLO);
        assert_eq!(app.inv_count[0], 64);
    }

    #[test]
    fn las_teclas_de_casilla_cambian_la_barra_en_el_creativo_de_030() {
        // l.java de 0.28-0.30: `inventory.selected = i4` con las teclas 1-9.
        let mut app = App::new("0.30_01c", Modo::Clasico);
        app.elegir_casilla(3);
        assert_eq!(app.hotbar_sel, 2);
        assert_eq!(app.pintura, app.hotbar[2]);
        app.elegir_casilla(9);
        assert_eq!(app.hotbar_sel, 8);
        // Fuera de 1-9 no toca nada.
        app.elegir_casilla(0);
        assert_eq!(app.hotbar_sel, 8);
    }

    #[test]
    fn con_99_unidades_el_objeto_se_queda_en_el_suelo() {
        // Inventory.addResource devuelve false a las 99 y Item.playerTouch no
        // borra el objeto.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (px, py, pz) = (app.jugador.x, app.jugador.y, app.jugador.z);
        app.inv_slots[0] = tiles::PIEDRA as i32;
        app.inv_count[0] = 99;
        app.sincronizar_barra();
        let tex = tiles::textura_particula(tiles::PIEDRA);
        app.items.push(Item::nuevo(px + 1.2, py, pz, tiles::PIEDRA, tex));
        app.recoger_items();
        assert_eq!(app.inv_count[0], 99);
        assert_eq!(app.bloques[tiles::PIEDRA as usize], 0);
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].tomando, -1);
        // Con 98 si entra.
        app.inv_count[0] = 98;
        app.recoger_items();
        assert_eq!(app.inv_count[0], 99);
        assert_eq!(app.bloques[tiles::PIEDRA as usize], 1);
    }

    /// Muro de piedra en (100,96,60) y jugador en (100.5,100.5,60.5)
    /// mirando al norte (-y). El rayo pega en la cara +y: deja libres las
    /// casillas (100,97,60), (100,98,60) y (100,99,60).
    fn app_apuntando_al_muro(version: &'static str) -> App {
        let mut app = App::new(version, Modo::Clasico);
        for y in 94..=102 {
            for z in 57..=63 {
                app.nivel.set(100, y, z, tiles::AIRE);
            }
        }
        app.nivel.set(100, 96, 60, tiles::PIEDRA);
        app.jugador.set_pos(100.5, 100.5, 60.5);
        // La camara interpola con xo/yo/zo; sin un tick previo hay que
        // igualarlos a la posicion actual para que camara(0) sea la de ahora.
        app.jugador.xo = 100.5;
        app.jugador.yo = 100.5;
        app.jugador.zo = 60.5;
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        app.inv_slots = [-1; 9];
        app.inv_count = [0; 9];
        app.inv_slots[0] = tiles::MADERA as i32;
        app.inv_count[0] = 64;
        app.hotbar_sel = 0;
        app.sincronizar_barra();
        app.bloques[tiles::MADERA as usize] = 64;
        app
    }

    #[test]
    fn muerto_no_rompe_ni_coloca_ni_cambia_de_casilla() {
        // c/r.java: la pantalla de muerte tiene activeEvents=false y l.java
        // salta todo el input del jugador (o != null && !o.e). Antes, tras
        // varios Escape y clic derecho, se colocaba un bloque estando muerto.
        for version in [
            "0.24_SURVIVAL_TEST",
            "0.25_SURVIVAL_TEST",
            "0.27_SURVIVAL_TEST",
            "0.30-s",
        ] {
            let mut app = app_apuntando_al_muro(version);
            app.muerto = true;
            app.salud = 0;
            // Clic derecho: no coloca ni gasta.
            app.raton_pulsado(MouseButton::Right);
            assert_eq!(app.nivel.get(100, 97, 60), tiles::AIRE, "{version}");
            assert_eq!(app.inv_count[0], 64, "{version}");
            assert!(app.mouse_repeat.is_none(), "{version}");
            // Clic izquierdo: no empieza a romper el muro.
            app.raton_pulsado(MouseButton::Left);
            assert_eq!(app.nivel.get(100, 96, 60), tiles::PIEDRA, "{version}");
            assert!(app.romper_pos.is_none(), "{version}");
            assert!(app.mouse_repeat.is_none(), "{version}");
            // Teclas 1-9 y rueda: la casilla activa no cambia.
            app.hotbar_sel = 0;
            app.elegir_casilla(4);
            app.swap_paint(1.0);
            assert_eq!(app.hotbar_sel, 0, "{version}");
            assert_eq!(app.pintura, tiles::MADERA, "{version}");
            // Al revivir el mismo clic si coloca.
            app.muerto = false;
            app.raton_pulsado(MouseButton::Right);
            assert_eq!(app.nivel.get(100, 97, 60), tiles::MADERA, "{version}");
            assert_eq!(app.inv_count[0], 63, "{version}");
        }
    }

    #[test]
    fn mantener_el_derecho_coloca_cada_5_ticks_y_gasta_un_bloque() {
        // l.java: con el boton pulsado, b(1) se repite cuando (M - P) >=
        // timer.a / 4.0f = 20 / 4 = 5 ticks (0,25 s), y cada colocacion gasta
        // una unidad con Inventory.removeResource. Antes el port usaba 4 s
        // (80 ticks) en supervivencia y no colocaba nada al mantener.
        for version in ["0.25_SURVIVAL_TEST", "0.30-s"] {
            let mut app = app_apuntando_al_muro(version);
            app.mouse_repeat = Some(MouseButton::Right);
            app.repeat_ticks = 0;
            for tick in 1..=15 {
                let repitio = app.repetir_en_tick();
                assert_eq!(repitio, tick % 5 == 0, "{version} tick {tick}");
                assert_eq!(
                    app.inv_count[0],
                    64 - (tick / 5) as u32,
                    "{version} tick {tick}"
                );
            }
            assert_eq!(app.nivel.get(100, 97, 60), tiles::MADERA, "{version}");
            assert_eq!(app.nivel.get(100, 98, 60), tiles::MADERA, "{version}");
            assert_eq!(app.nivel.get(100, 99, 60), tiles::MADERA, "{version}");
            assert_eq!(app.inv_count[0], 61, "{version}");
        }
    }

    #[test]
    fn mantener_el_derecho_en_creativo_coloca_cada_5_ticks() {
        // 0.28-0.30 creativo (`l.java`): los dos botones tambien repiten cada
        // timer.a / 4.0f = 5 ticks; el creativo no gasta inventario.
        let mut app = app_apuntando_al_muro("0.30_01c");
        app.mouse_repeat = Some(MouseButton::Right);
        app.repeat_ticks = 0;
        for tick in 1..=10 {
            let repitio = app.repetir_en_tick();
            assert_eq!(repitio, tick % 5 == 0, "tick {tick}");
        }
        assert_eq!(app.nivel.get(100, 97, 60), tiles::MADERA);
        assert_eq!(app.nivel.get(100, 98, 60), tiles::MADERA);
        assert_eq!(app.inv_count[0], 64);
    }

    #[test]
    fn la_repeticion_del_izquierdo_no_reinicia_el_picado() {
        // l.java b(0) llama a SurvivalMode.a(x,y,z), que solo rompe al
        // instante los bloques de dureza 0; el progreso del pico solo se
        // reinicia al apuntar a otro bloque o al soltar.
        let mut app = app_apuntando_al_muro("0.25_SURVIVAL_TEST");
        app.nivel.set(100, 95, 60, tiles::PIEDRA);
        app.romper_pos = Some((100, 96, 60));
        app.romper_prog = 7;
        app.empezar_romper(100, 96, 60);
        assert_eq!(app.romper_pos, Some((100, 96, 60)));
        assert_eq!(app.romper_prog, 7);
        app.empezar_romper(100, 95, 60);
        assert_eq!(app.romper_pos, Some((100, 95, 60)));
        assert_eq!(app.romper_prog, 0);
    }
}

#[cfg(test)]
mod red_tests {
    use super::*;

    #[test]
    fn el_nombre_del_jar_se_escala_con_la_distancia() {
        let eye = [0.0, 1.62, 0.0];
        let (x, y, esc4) =
            proyectar_nombre_escala(eye, 0.0, 0.0, [0.0, 2.42, -4.0], 4.0 / 3.0, 320.0)
                .unwrap();
        let (_, _, esc8) =
            proyectar_nombre_escala(eye, 0.0, 0.0, [0.0, 2.42, -8.0], 4.0 / 3.0, 320.0)
                .unwrap();
        let f = 1.0 / (35.0f32).to_radians().tan();
        // glScalef(0.05) sobre GUI de 240: 120 * 0.05 = 6 unidades por pixel.
        assert!((esc4 - 6.0 * f / 4.0).abs() < 1e-4, "esc4 = {esc4}");
        assert!((esc8 - esc4 * 0.5).abs() < 1e-4, "esc8 = {esc8}");
        // El ancla del jar esta en ojo + 0.8: por encima del centro.
        assert!((x - 160.0).abs() < 0.5);
        assert!(y < 120.0);
        let y_esperado = 120.0 - (f * 0.8 / 4.0) * 120.0;
        assert!((y - y_esperado).abs() < 0.5, "y = {y}, esperado {y_esperado}");
    }

    #[test]
    fn el_nombre_de_frente_cae_en_el_centro() {
        // Mirando al norte (-y en el port), un jugador 4 bloques delante y a la
        // altura de los ojos debe salir en el centro de la pantalla.
        let p = [0.0, 1.62, -4.0];
        let (x, y) = proyectar_nombre([0.0, 1.62, 0.0], 0.0, 0.0, p, 4.0 / 3.0, 320.0).unwrap();
        assert!((x - 160.0).abs() < 0.5, "x = {x}");
        assert!((y - 120.0).abs() < 0.5, "y = {y}");
        // Algo mas alto sale mas arriba en la GUI (y menor).
        let (_, arriba) = proyectar_nombre([0.0, 1.62, 0.0], 0.0, 0.0, [0.0, 3.6, -4.0], 4.0 / 3.0, 320.0).unwrap();
        assert!(arriba < 120.0);
        // Detras de la camara no se dibuja nada.
        assert!(proyectar_nombre([0.0, 1.62, 0.0], 0.0, 0.0, [0.0, 1.62, 4.0], 4.0 / 3.0, 320.0).is_none());
    }

    fn otro_de_prueba(app: &App, id: u32, nombre: &str, pose: PoseRed) -> OtroJugador {
        let mut z = crate::entity::Zombie::new(&app.nivel, 0.0, 0.0, 0.0);
        z.piel = 0.0;
        z.salud = 20;
        let mut o = OtroJugador {
            j: red::Jugador {
                id,
                nombre: nombre.to_string(),
                x: pose.x,
                y: pose.y,
                z: pose.z + 1.62,
                yaw: pose.yaw,
                pitch: -pose.pitch,
            },
            z,
            objetivo: PoseRed::default(),
            cola: VecDeque::new(),
            visto: false,
            dolor_t: 0.0,
            muerte_t: 0.0,
        };
        colocar_otro(&mut o, pose);
        o
    }

    #[test]
    fn el_nombre_solo_sale_al_apuntar_dentro_del_alcance_del_jar() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.sonido = false;
        app.zombis.clear();
        for x in 4..20 {
            for y in 0..20 {
                for z in 38..46 {
                    app.nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        app.jugador.set_pos(10.5, 10.5, 41.62);
        app.jugador.xo = 10.5;
        app.jugador.yo = 10.5;
        app.jugador.zo = 41.62;
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        let base = PoseRed { x: 10.5, y: 7.5, z: 40.0, yaw: 0.0, pitch: 0.0 };
        app.otros.push(otro_de_prueba(&app, 1, "Dani", base));
        // Mirando al norte, a 3 bloques: el rayo lo toca (NetworkPlayer.bb).
        assert_eq!(app.entidad_apuntada(1.0), Some(EntidadApuntada::Otro(0)));
        // Mirando a otro lado no.
        app.jugador.y_rot = 90.0;
        assert_eq!(app.entidad_apuntada(1.0), None);
        // A 5 bloques supera el alcance 4 de supervivencia.
        app.jugador.y_rot = 0.0;
        app.otros[0] = otro_de_prueba(&app, 1, "Dani", PoseRed { y: 5.5, ..base });
        assert_eq!(app.entidad_apuntada(1.0), None);
        // Un bloque solido en medio lo tapa en supervivencia...
        app.otros[0] = otro_de_prueba(&app, 1, "Dani", base);
        app.nivel.set(10, 9, 41, tiles::PIEDRA);
        assert_eq!(app.entidad_apuntada(1.0), None);
        // ...pero en creativo el alcance es 32 sin recorte por bloques.
        app.version = "0.30-c";
        assert_eq!(app.entidad_apuntada(1.0), Some(EntidadApuntada::Otro(0)));
        // Un mob delante gana el pick: no hay nametag porque los mobs no
        // sobrescriben renderHover en el jar.
        app.version = "0.30-s";
        app.nivel.set(10, 9, 41, tiles::AIRE);
        let mut mob = crate::entity::Zombie::new_tipo(&app.nivel, 10.5, 8.5, 40.0, TipoMob::Zombi);
        mob.e.bb = BlockBox {
            x0: 10.2,
            x1: 10.8,
            y0: 8.2,
            y1: 8.8,
            z0: 40.0,
            z1: 41.8,
        };
        app.zombis.push(mob);
        assert_eq!(app.entidad_apuntada(1.0), Some(EntidadApuntada::Mob(0)));
    }

    #[test]
    fn la_cabeza_remota_usa_el_yaw_y_el_cuerpo_del_jar() {
        // Conversion del paquete: yaw + 180 (el byte del jar lleva +128) y
        // pitch invertido; los pies quedan en el ojo - 1.62.
        let j = red::Jugador {
            id: 7,
            nombre: "Dani".into(),
            x: 1.0,
            y: 2.0,
            z: 41.62,
            yaw: 30.0,
            pitch: 20.0,
        };
        let p = pose_de_red(&j);
        assert!((p.yaw - (-150.0)).abs() < 1e-4, "yaw = {}", p.yaw);
        assert!((p.pitch - (-20.0)).abs() < 1e-4);
        assert!((p.z - 40.0).abs() < 1e-4);
        assert_eq!(normaliza_180(180.0), -180.0);
        assert_eq!(limpiar_codigos_nombre("&eNotch&f_1"), "Notch_1");

        let nivel = crate::legacy::level::Nivel::new(12345);
        let mut z = crate::entity::Zombie::new(&nivel, 0.0, 0.0, 0.0);
        z.piel = 0.0;
        z.salud = 20;
        let mut o = OtroJugador {
            j: j.clone(),
            z,
            objetivo: PoseRed::default(),
            cola: VecDeque::new(),
            visto: false,
            dolor_t: 0.0,
            muerte_t: 0.0,
        };
        colocar_otro(
            &mut o,
            PoseRed { x: 0.0, y: 0.0, z: 40.0, yaw: 0.0, pitch: 0.0 },
        );
        // Un paquete de giro a 90 grados encola 45 y 90; Mob.tick avanza el
        // cuerpo un 10 % con el tope de 75 grados de separacion.
        o.cola.push_back(PoseRed { yaw: 45.0, ..PoseRed::default() });
        o.cola.push_back(PoseRed { yaw: 90.0, ..PoseRed::default() });
        tick_otro(&mut o);
        assert!((o.z.yaw - 45.0).abs() < 1e-4);
        assert!((o.z.yaw_o - 0.0).abs() < 1e-4);
        assert!((o.z.yaw_cuerpo - 4.5).abs() < 1e-4, "cuerpo = {}", o.z.yaw_cuerpo);
        tick_otro(&mut o);
        assert!((o.z.yaw - 90.0).abs() < 1e-4);
        assert!((o.z.yaw_cuerpo - 22.5).abs() < 1e-3, "cuerpo = {}", o.z.yaw_cuerpo);

        // Al moverse, el cuerpo apunta a la direccion de avance y run/animStep
        // suben como en Mob.tick.
        let mut m = otro_de_prueba(
            &App::new("0.30-s", Modo::Clasico),
            9,
            "Mueve",
            PoseRed { x: 0.0, y: 0.0, z: 40.0, yaw: 0.0, pitch: 0.0 },
        );
        m.cola.push_back(PoseRed { x: 0.3, y: 0.0, z: 40.0, yaw: 0.0, pitch: 0.0 });
        m.cola.push_back(PoseRed { x: 0.6, y: 0.0, z: 40.0, yaw: 0.0, pitch: 0.0 });
        tick_otro(&mut m);
        assert!((m.z.e.x - 0.3).abs() < 1e-4);
        assert!(m.z.run > 0.2, "run = {}", m.z.run);
        assert!(m.z.anim_step > 0.5, "anim = {}", m.z.anim_step);
        assert!((m.z.e.bb.z0 - (40.0 + 0.0325)).abs() < 1e-4);
        assert!((m.z.e.bb.z1 - (40.0 + 1.8325)).abs() < 1e-4);

        // Con mas de 10 poses en cola, aiStep consume hasta 6 por tick.
        let mut atras = otro_de_prueba(
            &App::new("0.30-s", Modo::Clasico),
            10,
            "Atras",
            PoseRed { x: 0.0, y: 0.0, z: 40.0, yaw: 0.0, pitch: 0.0 },
        );
        for i in 1..=20 {
            atras.cola.push_back(PoseRed {
                x: i as f32 * 0.1,
                y: 0.0,
                z: 40.0,
                yaw: 0.0,
                pitch: 0.0,
            });
        }
        tick_otro(&mut atras);
        assert_eq!(atras.cola.len(), 14);
        assert!((atras.z.e.x - 0.6).abs() < 1e-4);
    }
}

#[cfg(test)]
mod tests_paridad_tactil_y_pausa {
    use super::*;

    #[test]
    fn el_boton_tab_tactil_distingue_survival_de_lista() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        let teclas = app.teclas_tactiles();
        assert!(teclas.contains(&"TAB_FLECHA"));
        assert!(!teclas.contains(&"TAB"));
        let mut app = App::new("c0.0.17a", Modo::Clasico);
        let teclas = app.teclas_tactiles();
        assert!(teclas.contains(&"TAB"));
        assert!(!teclas.contains(&"TAB_FLECHA"));
        app.modo = Modo::Legacy;
        assert!(app.teclas_tactiles().contains(&"G"));
    }

    #[test]
    fn la_pausa_tiene_save_and_quit_en_la_sexta_casilla() {
        for v in ["0.24_SURVIVAL_TEST", "0.25_SURVIVAL_TEST", "0.30-s"] {
            let app = App::new(v, Modo::Clasico);
            let etiquetas = app.etiquetas_pausa();
            assert_eq!(etiquetas.len(), 6, "{v}");
            assert_eq!(etiquetas[5], "Save and quit", "{v}");
        }
        let app = App::new("0.0.23a", Modo::Clasico);
        let etiquetas = app.etiquetas_pausa();
        assert!(etiquetas.iter().any(|e| e == "Save and quit"));
    }

    #[test]
    fn el_stick_tiene_zona_muerta_y_curva_suave() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.stick_activo = false;
        app.stick = (1.0, 1.0);
        assert_eq!(app.stick_actual(), (0.0, 0.0));
        app.stick_activo = true;
        app.stick = (0.05, -0.05);
        assert_eq!(app.stick_actual(), (0.0, 0.0));
        app.stick = (0.0, 0.5);
        let (f, s) = app.stick_actual();
        assert!(f > 0.0 && f < 0.5, "f={f}");
        assert_eq!(s, 0.0);
        app.stick = (1.0, 0.0);
        let (f, s) = app.stick_actual();
        assert_eq!(f, 0.0);
        assert!((s - 1.0).abs() < 1e-5, "s={s}");
        app.stick = (0.0, 1.0);
        let (f, _) = app.stick_actual();
        assert!((f - 1.0).abs() < 1e-5, "f={f}");
    }
}

#[cfg(test)]
mod tests_tps {
    use super::pasos_de_tick;

    #[test]
    fn un_segundo_da_20_ticks_aunque_se_dibuje_a_60_fps() {
        // Un segundo de reloj son 20 ticks de 0.05 s.
        let mut acc = 0.0;
        assert_eq!(pasos_de_tick(&mut acc, 1.0, false), 20);
        assert!(acc.abs() < 1e-6, "acc={acc}");
        // A 64 fps (dt exacto en binario), tras 64 frames (1 s) salen 20 ticks
        // contando el que puede quedar pendiente en el acumulador para el
        // siguiente frame: el redondeo de 1/20 en f32 no pierde ticks.
        let mut acc = 0.0;
        let mut total = 0;
        for _ in 0..64 {
            total += pasos_de_tick(&mut acc, 1.0 / 64.0, false);
        }
        assert!(
            (total as f32 + acc * 20.0 - 20.0).abs() < 0.01,
            "total={total} pendiente={}",
            acc * 20.0
        );
        // A 60 fps en 10 s salen 200 ticks; el acumulador compensa el redondeo.
        let mut acc = 0.0;
        let mut total = 0;
        for _ in 0..600 {
            total += pasos_de_tick(&mut acc, 1.0 / 60.0, false);
        }
        assert!((total - 200).abs() <= 1, "600 frames a 60 fps dieron {total} ticks");
        // En pausa no avanza ni gasta el acumulador.
        let mut acc = 0.5;
        assert_eq!(pasos_de_tick(&mut acc, 1.0, true), 0);
        assert_eq!(acc, 0.5);
    }
}

#[cfg(test)]
mod tests_red {
    use super::*;
    use crate::legacy::red;

    fn app_red() -> App {
        let mut app = App::new("0.30_01c", Modo::Clasico);
        app.red_probado = true;
        app.zombis.clear();
        app
    }

    fn conectar_loopback(host: &mut App, cliente: &mut App) {
        let sesion_host = red::Sesion::anfitrion_en(
            0,
            "Anfitrion",
            host.nivel.blocks.clone(),
            host.nivel.ancho,
            host.nivel.alto,
            host.nivel.fondo,
            (
                host.jugador.x,
                host.jugador.y,
                host.jugador.z,
                host.jugador.y_rot,
            ),
        )
        .expect("anfitrion loopback");
        let destino = std::net::SocketAddr::from((
            std::net::Ipv4Addr::LOCALHOST,
            sesion_host.puerto_local(),
        ));
        let sesion_cliente = red::Sesion::unir("Cliente", Some(destino))
            .expect("unir al anfitrion loopback");
        host.red = Some(sesion_host);
        cliente.red = Some(sesion_cliente);
    }

    fn bombear_hasta(
        host: &mut App,
        cliente: &mut App,
        mut listo: impl FnMut(&App, &App) -> bool,
    ) -> bool {
        let inicio = std::time::Instant::now();
        loop {
            host.red_paso(0.016);
            cliente.red_paso(0.016);
            if listo(host, cliente) {
                return true;
            }
            if inicio.elapsed() > std::time::Duration::from_secs(15) {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn bloque_de_prueba(nivel: &Nivel) -> (i32, i32, i32, u8) {
        let (x, y) = (16, 16);
        for z in (1..nivel.fondo as i32).rev() {
            let id = nivel.get(x, y, z);
            if id != tiles::AIRE && id != tiles::BEDROCK && !tiles::es_liquido(id) {
                return (x, y, z, id);
            }
        }
        panic!("no hay bloque de prueba en {x},{y}");
    }

    fn jugadores_cerca(a: &App, b: &App) -> bool {
        let dx = a.jugador.x - b.jugador.x;
        let dy = a.jugador.y - b.jugador.y;
        let dz = a.jugador.z - b.jugador.z;
        (dx * dx + dy * dy).sqrt() <= 8.0 && dz.abs() <= 4.0
    }

    #[test]
    fn el_chat_de_red_se_ve_en_anfitrion_y_cliente() {
        let mut host = app_red();
        let mut cliente = app_red();
        // 0.30 no trae consola propia, pero en red debe poder escribir y ver.
        assert!(!es_chat("0.30_01c"));
        conectar_loopback(&mut host, &mut cliente);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                !c.otros.is_empty()
                    && (c.nivel.ancho, c.nivel.alto, c.nivel.fondo)
                        == (h.nivel.ancho, h.nivel.alto, h.nivel.fondo)
            }),
            "el cliente no recibio el mundo y el anfitrion"
        );
        host.ejecutar_comando("hola desde el host");
        assert!(
            host.chat_log.iter().any(|l| l.ends_with("hola desde el host")),
            "el anfitrion no pinta su propio chat: {:?}",
            host.chat_log
        );
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.chat_log.iter().any(|l| l.ends_with("hola desde el host"))
            }),
            "el chat del anfitrion no llego al cliente: {:?}",
            cliente.chat_log
        );
        cliente.ejecutar_comando("respuesta del cliente");
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.chat_log.iter().any(|l| l.ends_with("respuesta del cliente"))
                    && c.chat_log.iter().any(|l| l.ends_with("respuesta del cliente"))
            }),
            "el chat del cliente no llego a los dos: host={:?} cliente={:?}",
            host.chat_log,
            cliente.chat_log
        );
        assert!(
            host.chat_log.iter().any(|l| l.starts_with("Cliente ")),
            "el nombre del cliente no acompana al mensaje: {:?}",
            host.chat_log
        );
    }

    #[test]
    fn romper_y_colocar_se_sincronizan_en_los_dos_sentidos() {
        let mut host = app_red();
        let mut cliente = app_red();
        // Lejos del bloque (16,16) que se va a tocar.
        host.jugador.set_pos(230.5, 230.5, 50.0);
        cliente.jugador.set_pos(230.5, 230.5, 50.0);
        conectar_loopback(&mut host, &mut cliente);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                (c.nivel.ancho, c.nivel.alto, c.nivel.fondo)
                    == (h.nivel.ancho, h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
            }),
            "el cliente no recibio el mundo inicial del anfitrion"
        );

        let (x, y, z, inicial) = bloque_de_prueba(&host.nivel);
        assert_eq!(cliente.nivel.get(x, y, z), inicial);

        // Anfitrion rompe: el cliente lo ve.
        assert!(host.romper(x, y, z));
        assert_eq!(host.nivel.get(x, y, z), tiles::AIRE);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.nivel.get(x, y, z) == tiles::AIRE
            }),
            "romper del anfitrion no llego al cliente"
        );

        // Anfitrion coloca: el cliente lo ve.
        host.pintura = tiles::LADRILLO;
        assert!(host.colocar(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.nivel.get(x, y, z) == tiles::LADRILLO
            }),
            "colocar del anfitrion no llego al cliente"
        );

        // Cliente rompe: el anfitrion lo ve.
        assert!(cliente.romper(x, y, z));
        assert_eq!(cliente.nivel.get(x, y, z), tiles::AIRE);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                h.nivel.get(x, y, z) == tiles::AIRE
            }),
            "romper del cliente no llego al anfitrion"
        );

        // Cliente coloca: el anfitrion lo ve.
        cliente.pintura = tiles::MADERA;
        assert!(cliente.colocar(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                h.nivel.get(x, y, z) == tiles::MADERA
            }),
            "colocar del cliente no llego al anfitrion"
        );
        assert_eq!(host.nivel.get(x, y, z), tiles::MADERA);
        assert_eq!(cliente.nivel.get(x, y, z), tiles::MADERA);
    }

    #[test]
    fn nivel_nuevo_manda_el_anfitrion_y_el_cliente_lo_sigue() {
        let mut host = app_red();
        let mut cliente = app_red();
        conectar_loopback(&mut host, &mut cliente);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                (c.nivel.ancho, c.nivel.alto, c.nivel.fondo)
                    == (h.nivel.ancho, h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
            }),
            "el cliente no recibio el mundo inicial del anfitrion"
        );
        let ancho_inicial = host.nivel.ancho;
        let bloques_iniciales = host.nivel.blocks.clone();

        // El cliente pulsa Small en Generate new level: no genera en local,
        // se lo pide al anfitrion y espera con el menu abierto.
        cliente.pausa = true;
        cliente.pausa_pagina = 2;
        cliente.pausa_sel = 0;
        cliente.accion_pausa();
        assert_eq!(cliente.nivel.ancho, ancho_inicial);
        assert!(cliente.pausa);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.nivel.ancho == 128
                    && c.nivel.ancho == 128
                    && (c.nivel.alto, c.nivel.fondo) == (h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
                    && h.nivel.blocks != bloques_iniciales
            }),
            "el nivel nuevo pedido por el cliente no llego sincronizado"
        );
        assert!(!cliente.pausa, "el cliente debe volver al juego al recibir el mundo");
        assert!(
            jugadores_cerca(&host, &cliente),
            "posiciones separadas: host=({:.1},{:.1},{:.1}) cliente=({:.1},{:.1},{:.1})",
            host.jugador.x,
            host.jugador.y,
            host.jugador.z,
            cliente.jugador.x,
            cliente.jugador.y,
            cliente.jugador.z
        );

        // Ahora es el anfitrion el que pulsa Normal: su mundo manda para todos.
        let bloques_pequenos = host.nivel.blocks.clone();
        host.pausa = true;
        host.pausa_pagina = 2;
        host.pausa_sel = 1;
        host.accion_pausa();
        assert_eq!(host.nivel.ancho, 256);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.nivel.ancho == 256
                    && c.nivel.ancho == 256
                    && (c.nivel.alto, c.nivel.fondo) == (h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
                    && h.nivel.blocks != bloques_pequenos
            }),
            "el nivel nuevo del anfitrion no reemplazo el del cliente"
        );
        assert!(jugadores_cerca(&host, &cliente));

        // Los bloques siguen sincronizandose en los dos sentidos tras cambiar
        // de mundo.
        let (x, y, z, inicial) = bloque_de_prueba(&host.nivel);
        assert_eq!(cliente.nivel.get(x, y, z), inicial);
        assert!(host.romper(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.nivel.get(x, y, z) == tiles::AIRE
            }),
            "romper tras nivel nuevo no llego al cliente"
        );
        cliente.pintura = tiles::MADERA;
        assert!(cliente.colocar(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                h.nivel.get(x, y, z) == tiles::MADERA
            }),
            "colocar tras nivel nuevo no llego al anfitrion"
        );

        // Un cliente que entra tarde recibe ya el mundo nuevo del anfitrion,
        // no el que habia al abrir la partida.
        let destino = std::net::SocketAddr::from((
            std::net::Ipv4Addr::LOCALHOST,
            host.red.as_ref().unwrap().puerto_local(),
        ));
        let mut tarde = app_red();
        tarde.red = Some(red::Sesion::unir("Tarde", Some(destino)).expect("unir tarde"));
        for _ in 0..20 {
            tarde.red_paso(0.016);
            if tarde.nivel.blocks == host.nivel.blocks {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(tarde.nivel.ancho, 256);
        assert_eq!(tarde.nivel.blocks, host.nivel.blocks);
        assert!(jugadores_cerca(&host, &tarde));
    }

    struct LevelTemporal {
        dir: std::path::PathBuf,
        path: std::path::PathBuf,
    }

    impl Drop for LevelTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn level_dat_temporal(nombre: &str) -> LevelTemporal {
        let unico = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "rustium-red-{nombre}-{}-{unico}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("level.dat");
        LevelTemporal { dir, path }
    }

    /// Escribe un level.dat real con cabecera de 0.0.13a (gzip) y devuelve
    /// lo que se lee de vuelta del archivo, que es lo que debe llegar por red.
    fn guardar_level_dat(path: &std::path::Path) -> Nivel {
        let mut n = Nivel::nuevo_vacio(7, 64, 64, 64);
        n.formato = crate::legacy::level::Formato::Cabecera13a;
        for x in 0..64 {
            for y in 0..64 {
                n.set(x, y, 0, tiles::BEDROCK);
                for z in 1..=32 {
                    let id = if z == 32 { tiles::CESPED } else { tiles::PIEDRA };
                    n.set(x, y, z, id);
                }
            }
        }
        n.set(32, 32, 40, tiles::LADRILLO);
        n.set(33, 32, 40, tiles::MADERA);
        n.calc_light(0, 0, n.ancho, n.alto);
        n.save_at(path).unwrap();
        let mut leido = Nivel::nuevo_vacio(0, 1, 1, 1);
        leido.load_at(path).expect("level.dat temporal legible");
        assert_eq!((leido.ancho, leido.alto, leido.fondo), (64, 64, 64));
        assert_eq!(leido.get(32, 32, 40), tiles::LADRILLO);
        assert_eq!(leido.get(33, 32, 40), tiles::MADERA);
        leido
    }

    #[test]
    fn cargar_nivel_sin_red_sigue_igual() {
        let tmp = level_dat_temporal("solo");
        let esperado = guardar_level_dat(&tmp.path);
        let mut app = App::new("0.30_01c", Modo::Clasico);
        app.ruta_level_dat = tmp.path.clone();
        app.inv_add(tiles::PIEDRA);
        app.salud = 7;
        app.puntuacion = 9;
        app.pausa = true;
        app.pausa_pagina = 0;
        app.pausa_sel = 4;
        app.accion_pausa();
        assert_eq!(
            (app.nivel.ancho, app.nivel.alto, app.nivel.fondo),
            (64, 64, 64)
        );
        assert_eq!(app.nivel.blocks, esperado.blocks);
        assert!(app.pausa, "el menu sigue abierto con el aviso, como antes");
        assert_eq!(
            app.aviso_pausa.as_deref(),
            Some("Nivel cargado desde level.dat.")
        );
        // Mismo comportamiento de siempre: reiniciar_supervivencia deja al
        // jugador 2 bloques por encima del spawn guardado.
        assert_eq!(app.jugador.x, app.spawn.0);
        assert_eq!(app.jugador.y, app.spawn.1);
        assert!((app.jugador.z - (app.spawn.2 + 2.0)).abs() < 0.001);
        assert!(!app.muerto);
    }

    #[test]
    fn guardar_y_cargar_conserva_el_inventario_y_la_casilla() {
        let tmp = level_dat_temporal("inv");
        guardar_level_dat(&tmp.path);
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.ruta_level_dat = tmp.path.clone();
        app.barra_inicial();
        app.inv_add(tiles::PIEDRA);
        app.inv_add(tiles::PIEDRA);
        app.inv_add(tiles::LOSA_MITAD);
        app.sincronizar_barra();
        app.elegir_casilla(2);
        let esperado_slots = app.inv_slots;
        let esperado_count = app.inv_count;
        let esperado_sel = app.hotbar_sel;
        assert_eq!(esperado_slots[8], tiles::TNT as i32);
        assert!(app.guardar_nivel(), "Save level.. tiene que guardar");
        assert!(tmp.dir.join("jugador.dat").is_file());

        // Volver a entrar: App nuevo con barra de serie y Load level.. deja el
        // mismo inventario, las mismas unidades y la misma casilla elegida.
        let mut otro = App::new("0.30-s", Modo::Clasico);
        otro.ruta_level_dat = tmp.path.clone();
        otro.barra_inicial();
        assert_eq!(otro.inv_count[0], 0, "de serie la casilla 0 esta vacia");
        assert!(otro.cargar_jugador());
        assert_eq!(otro.inv_slots, esperado_slots);
        assert_eq!(otro.inv_count, esperado_count);
        assert_eq!(otro.inv_count[0], 2);
        assert_eq!(otro.inv_count[1], 1);
        assert_eq!(otro.inv_count[8], 10);
        assert_eq!(otro.hotbar_sel, esperado_sel);
        assert_eq!(otro.hotbar[1], tiles::LOSA_MITAD);
        assert_eq!(otro.pintura, tiles::LOSA_MITAD);

        // Por el mismo camino del juego: cargar_nivel() restaura el jugador.
        let mut tercero = App::new("0.30-s", Modo::Clasico);
        tercero.ruta_level_dat = tmp.path.clone();
        tercero.pausa = true;
        tercero.pausa_pagina = 0;
        tercero.pausa_sel = 4;
        tercero.accion_pausa();
        assert_eq!(tercero.inv_slots, esperado_slots);
        assert_eq!(tercero.inv_count, esperado_count);
        assert_eq!(tercero.hotbar_sel, esperado_sel);
    }

    #[test]
    fn cargar_nivel_restaura_la_casilla_elegida_en_creativo() {
        let tmp = level_dat_temporal("invcre");
        guardar_level_dat(&tmp.path);
        let mut app = App::new("0.30_01c", Modo::Clasico);
        app.ruta_level_dat = tmp.path.clone();
        app.hotbar_sel = 4;
        app.pintura = app.hotbar[4];
        assert!(app.guardar_nivel());
        let mut otro = App::new("0.30_01c", Modo::Clasico);
        otro.ruta_level_dat = tmp.path.clone();
        otro.pausa = true;
        otro.pausa_pagina = 0;
        otro.pausa_sel = 4;
        otro.accion_pausa();
        assert_eq!(otro.hotbar_sel, 4);
        assert_eq!(otro.hotbar, hotbar_tardia());
        assert_eq!(otro.pintura, hotbar_tardia()[4]);
    }

    #[test]
    fn cliente_pide_cargar_level_dat_y_ambos_quedan_iguales() {
        let tmp = level_dat_temporal("red");
        let esperado = guardar_level_dat(&tmp.path);
        let mut host = app_red();
        let mut cliente = app_red();
        host.ruta_level_dat = tmp.path.clone();
        conectar_loopback(&mut host, &mut cliente);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                (c.nivel.ancho, c.nivel.alto, c.nivel.fondo)
                    == (h.nivel.ancho, h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
            }),
            "el cliente no recibio el mundo inicial del anfitrion"
        );
        assert_ne!(host.nivel.ancho, 64);

        // El cliente pulsa Load level.. en el menu de pausa: no lee su
        // level.dat local, se lo pide al anfitrion.
        cliente.pausa = true;
        cliente.pausa_pagina = 0;
        cliente.pausa_sel = 4;
        cliente.accion_pausa();
        assert!(cliente.pausa);
        assert_eq!(cliente.nivel.ancho, host.nivel.ancho);
        assert!(
            cliente
                .aviso_pausa
                .as_deref()
                .unwrap_or("")
                .contains("cargando level.dat"),
            "aviso del cliente: {:?}",
            cliente.aviso_pausa
        );

        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                (h.nivel.ancho, h.nivel.alto, h.nivel.fondo) == (64, 64, 64)
                    && (c.nivel.ancho, c.nivel.alto, c.nivel.fondo) == (64, 64, 64)
                    && h.nivel.blocks == esperado.blocks
                    && c.nivel.blocks == esperado.blocks
            }),
            "el level.dat del anfitrion no llego igual a los dos"
        );
        assert_eq!(host.nivel.blocks, esperado.blocks);
        assert_eq!(cliente.nivel.blocks, esperado.blocks);
        // El anfitrion queda en el spawn del level.dat cargado (con el +2 de
        // reiniciar_supervivencia) y el cliente aparece junto a el, como al
        // entrar por primera vez.
        assert_eq!(host.jugador.x, host.spawn.0);
        assert_eq!(host.jugador.y, host.spawn.1);
        assert!((host.jugador.z - (host.spawn.2 + 2.0)).abs() < 0.001);
        assert_eq!(
            cliente.spawn,
            (cliente.jugador.x, cliente.jugador.y, cliente.jugador.z)
        );
        assert!(jugadores_cerca(&host, &cliente));
        assert!(!cliente.pausa, "el cliente vuelve al juego al recibir el mundo");
    }

    #[test]
    fn red_aguanta_dos_cambios_tardios_y_reconexion() {
        let mut host = app_red();
        let mut cliente = app_red();
        conectar_loopback(&mut host, &mut cliente);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                (c.nivel.ancho, c.nivel.alto, c.nivel.fondo)
                    == (h.nivel.ancho, h.nivel.alto, h.nivel.fondo)
                    && c.nivel.blocks == h.nivel.blocks
            }),
            "el cliente no recibio el mundo inicial del anfitrion"
        );
        let bloques_iniciales = host.nivel.blocks.clone();
        let puerto = host.red.as_ref().unwrap().puerto_local();
        let destino = std::net::SocketAddr::from((
            std::net::Ipv4Addr::LOCALHOST,
            puerto,
        ));

        // Primer cambio del anfitrion: Small (128).
        host.pausa = true;
        host.pausa_pagina = 2;
        host.pausa_sel = 0;
        host.accion_pausa();
        assert_eq!(host.nivel.ancho, 128);
        let bloques_128 = host.nivel.blocks.clone();
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.nivel.ancho == 128
                    && c.nivel.ancho == 128
                    && c.nivel.blocks == h.nivel.blocks
                    && c.nivel.blocks == bloques_128
            }),
            "el primer nivel nuevo no llego al cliente"
        );

        // Un cliente que entra entre los dos cambios ve el 128, no el viejo.
        let mut tardio = app_red();
        tardio.red = Some(red::Sesion::unir("Tardio", Some(destino)).expect("unir tardio"));
        assert!(
            bombear_hasta(&mut host, &mut tardio, |h, t| {
                t.nivel.ancho == 128
                    && t.nivel.blocks == h.nivel.blocks
                    && t.nivel.blocks == bloques_128
                    && t.nivel.blocks != bloques_iniciales
            }),
            "el tardio no recibio el mundo actual (128)"
        );
        drop(tardio);

        // Segundo cambio seguido: Normal (256), sin esperar al primero.
        host.pausa = true;
        host.pausa_pagina = 2;
        host.pausa_sel = 1;
        host.accion_pausa();
        assert_eq!(host.nivel.ancho, 256);
        let bloques_256 = host.nivel.blocks.clone();
        assert_ne!(bloques_256, bloques_128);
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.nivel.ancho == 256
                    && c.nivel.ancho == 256
                    && c.nivel.blocks == h.nivel.blocks
                    && c.nivel.blocks == bloques_256
            }),
            "el segundo nivel nuevo no llego al cliente"
        );

        // Un cliente nuevo tras el segundo cambio recibe el 256, no el 128 ni
        // el mundo de la apertura.
        let mut tardio2 = app_red();
        tardio2.red =
            Some(red::Sesion::unir("Tardio2", Some(destino)).expect("unir tardio2"));
        assert!(
            bombear_hasta(&mut host, &mut tardio2, |h, t| {
                t.nivel.ancho == 256
                    && t.nivel.blocks == h.nivel.blocks
                    && t.nivel.blocks == bloques_256
                    && t.nivel.blocks != bloques_128
                    && t.nivel.blocks != bloques_iniciales
            }),
            "el tardio2 recibio un mundo viejo"
        );
        drop(tardio2);

        // El cliente se cae (se suelta la sesion) y el anfitrion lo quita.
        let id_viejo = cliente.red.as_ref().unwrap().id;
        cliente.red = None;
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                !h.otros.iter().any(|o| o.j.id == id_viejo)
            }),
            "el anfitrion no solto al cliente caido"
        );

        // Reconecta con una sesion nueva: mundo actual, spawn junto al
        // anfitrion y bloques en ambos sentidos.
        cliente.red = Some(
            red::Sesion::unir("Reconectado", Some(destino)).expect("reconectar"),
        );
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                c.nivel.ancho == 256
                    && c.nivel.blocks == h.nivel.blocks
                    && c.nivel.blocks == bloques_256
                    && jugadores_cerca(h, c)
            }),
            "el cliente reconectado no recibio el mundo actual"
        );
        let (x, y, z, inicial) = bloque_de_prueba(&host.nivel);
        assert_eq!(cliente.nivel.get(x, y, z), inicial);
        assert!(host.romper(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.nivel.get(x, y, z) == tiles::AIRE
            }),
            "romper tras reconectar no llego al cliente"
        );
        cliente.pintura = tiles::MADERA;
        assert!(cliente.colocar(x, y, z));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                h.nivel.get(x, y, z) == tiles::MADERA
            }),
            "colocar tras reconectar no llego al anfitrion"
        );
    }

    fn piel_solida(c: [u8; 3]) -> Piel {
        let mut rgba = Vec::with_capacity(crate::legacy::pieles::PIEL_RED_BYTES);
        for _ in 0..(64 * 32) {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        (64, 32, rgba)
    }

    fn piel_red(p: &Piel) -> Vec<u8> {
        crate::legacy::pieles::piel_a_red(p)
    }

    fn color_en_trozo(tira: &[u8], ancho: u32, trozo: u32) -> [u8; 4] {
        let i = ((trozo * 64) * 4) as usize;
        assert!(trozo * 64 < ancho);
        [tira[i], tira[i + 1], tira[i + 2], tira[i + 3]]
    }

    #[test]
    fn la_tira_pone_cada_piel_en_su_trozo() {
        let trozo_completo = |tira: &[u8], ancho: u32, t: u32| -> Vec<u8> {
            let mut out = Vec::with_capacity(64 * 64 * 4);
            for y in 0..64u32 {
                let ini = ((y * ancho + t * 64) * 4) as usize;
                out.extend_from_slice(&tira[ini..ini + 64 * 4]);
            }
            out
        };
        let base_len = nombres_piel("0.30_01c").len();
        let base = PielBase {
            fijas: (0..base_len)
                .map(|i| piel_solida([i as u8, 0, 0]))
                .collect(),
            mobs_alt: None,
        };
        let propia = piel_solida([200, 10, 10]);
        let remota = piel_solida([10, 200, 10]);
        let mut slots = HashMap::new();
        slots.insert(7u32, 0usize);
        slots.insert(9u32, 2usize);
        let mut remotas = HashMap::new();
        remotas.insert(7u32, remota.clone());
        let (ancho, tira) = App::tira_de_piel(&base, Some(&propia), 5, &slots, &remotas);
        assert_eq!(ancho, 64 * (base_len as u32 + 3));
        // El jugador local ocupa el trozo 0; los mobs no se mueven.
        assert_eq!(color_en_trozo(&tira, ancho, 0), [200, 10, 10, 255]);
        assert_eq!(color_en_trozo(&tira, ancho, 1), [1, 0, 0, 255]);
        assert_eq!(
            color_en_trozo(&tira, ancho, base_len as u32),
            [10, 200, 10, 255]
        );
        // El hueco sin id y el remoto sin piel custom usan Steve.
        let steve = crate::legacy::pieles::piel_normalizada(
            &crate::legacy::pieles::piel_steve_respaldo(),
        );
        for hueco in [base_len as u32 + 1, base_len as u32 + 2] {
            assert_eq!(trozo_completo(&tira, ancho, hueco), steve.2);
        }
        // Al cambiar la piel propia se recoloca solo el trozo 0.
        let nueva = piel_solida([1, 2, 3]);
        let (ancho2, tira2) = App::tira_de_piel(&base, Some(&nueva), 5, &slots, &remotas);
        assert_eq!(ancho2, ancho);
        assert_eq!(color_en_trozo(&tira2, ancho2, 0), [1, 2, 3, 255]);
        assert_eq!(color_en_trozo(&tira2, ancho2, 1), [1, 0, 0, 255]);
        // Sin piel propia el trozo 0 usa el Steve de Rustium.
        let (ancho3, tira3) = App::tira_de_piel(&base, None, 5, &slots, &remotas);
        assert_eq!(trozo_completo(&tira3, ancho3, 0), steve.2);
        // Un remoto sin piel custom tambien usa el Steve de Rustium.
        remotas.remove(&7u32);
        let (ancho4, tira4) = App::tira_de_piel(&base, Some(&propia), 5, &slots, &remotas);
        assert_eq!(trozo_completo(&tira4, ancho4, base_len as u32), steve.2);
    }

    #[test]
    fn las_skins_custom_se_intercambian_y_el_propio_jugador_la_actualiza() {
        let mut host = app_red();
        let mut cliente = app_red();
        let piel_host = piel_solida([255, 0, 0]);
        let piel_cliente = piel_solida([0, 255, 0]);
        host.piel_propia = Some(piel_host.clone());
        cliente.piel_propia = Some(piel_cliente.clone());
        conectar_loopback(&mut host, &mut cliente);
        let id_cli = cliente.red.as_ref().unwrap().id;
        let base_len = nombres_piel("0.30_01c").len() as u32;

        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                let ve_cliente = h
                    .pieles_remotas
                    .get(&id_cli)
                    .map(piel_red)
                    .as_deref()
                    == Some(piel_red(&piel_cliente).as_slice());
                let ve_host = c
                    .pieles_remotas
                    .get(&0)
                    .map(piel_red)
                    .as_deref()
                    == Some(piel_red(&piel_host).as_slice());
                ve_cliente
                    && ve_host
                    && h.otros.iter().any(|o| o.j.id == id_cli)
                    && c.otros.iter().any(|o| o.j.id == 0)
            }),
            "las skins custom no llegaron a los dos lados"
        );
        // Cada uno conserva la suya propia en el trozo 0.
        assert_eq!(piel_red(cliente.piel_propia.as_ref().unwrap()), piel_red(&piel_cliente));
        assert_eq!(piel_red(host.piel_propia.as_ref().unwrap()), piel_red(&piel_host));

        // Los remotos usan trozos propios detras de la tira base; nunca el 0
        // (que es la piel del jugador local).
        let host_remoto = cliente.otros.iter().find(|o| o.j.id == 0).unwrap();
        let cli_remoto = host.otros.iter().find(|o| o.j.id == id_cli).unwrap();
        let rel_host = *cliente.piel_slots.get(&0).unwrap() as u32;
        let rel_cli = *host.piel_slots.get(&id_cli).unwrap() as u32;
        assert_eq!(host_remoto.z.piel, ((base_len + rel_host) * 64) as f32);
        assert_eq!(cli_remoto.z.piel, ((base_len + rel_cli) * 64) as f32);
        assert!(host_remoto.z.piel >= (base_len * 64) as f32);
        assert!(cli_remoto.z.piel >= (base_len * 64) as f32);

        // El cliente cambia su skin: se ve en su propio jugador y en el host.
        let piel_nueva = piel_solida([0, 0, 255]);
        cliente.cambiar_piel_propia(Some(piel_nueva.clone()));
        assert_eq!(piel_red(cliente.piel_propia.as_ref().unwrap()), piel_red(&piel_nueva));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                h.pieles_remotas.get(&id_cli).map(piel_red).as_deref()
                    == Some(piel_red(&piel_nueva).as_slice())
            }),
            "el cambio de piel del cliente no llego al anfitrion"
        );
        // El eco del anfitrion no pisa la piel nueva del propio cliente.
        assert_eq!(piel_red(cliente.piel_propia.as_ref().unwrap()), piel_red(&piel_nueva));

        // El host cambia su skin: llega al cliente.
        let piel_host2 = piel_solida([255, 255, 0]);
        host.cambiar_piel_propia(Some(piel_host2.clone()));
        assert!(
            bombear_hasta(&mut host, &mut cliente, |_, c| {
                c.pieles_remotas.get(&0).map(piel_red).as_deref()
                    == Some(piel_red(&piel_host2).as_slice())
            }),
            "el cambio de piel del anfitrion no llego al cliente"
        );

        // Volver a la skin por defecto quita la custom en el otro lado.
        cliente.cambiar_piel_propia(None);
        assert!(cliente.piel_propia.is_none());
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, _| {
                !h.pieles_remotas.contains_key(&id_cli)
            }),
            "la piel por defecto del cliente no limpio la custom en el anfitrion"
        );
    }

    #[test]
    fn la_skin_del_que_mira_no_se_cuela_en_el_otro() {
        let mut host = app_red();
        let mut cliente = app_red();
        let piel_host = piel_solida([90, 20, 200]);
        host.piel_propia = Some(piel_host.clone());
        // El cliente no tiene skin custom: debe ver la del host, y el host
        // debe ver al cliente con la skin por defecto, no con la suya.
        conectar_loopback(&mut host, &mut cliente);
        let id_cli = cliente.red.as_ref().unwrap().id;
        let base_len = nombres_piel("0.30_01c").len() as u32;
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.otros.iter().any(|o| o.j.id == id_cli)
                    && c.otros.iter().any(|o| o.j.id == 0)
                    && c.pieles_remotas.get(&0).map(piel_red).as_deref()
                        == Some(piel_red(&piel_host).as_slice())
            }),
            "el cliente sin skin no recibio la del anfitrion"
        );
        assert!(
            !host.pieles_remotas.contains_key(&id_cli),
            "el cliente sin skin no debe mandar piel custom"
        );
        let cli_remoto = host.otros.iter().find(|o| o.j.id == id_cli).unwrap();
        let host_remoto = cliente.otros.iter().find(|o| o.j.id == 0).unwrap();
        assert!(cli_remoto.z.piel >= (base_len * 64) as f32);
        assert!(host_remoto.z.piel >= (base_len * 64) as f32);
    }

    #[test]
    fn un_cliente_tardio_recibe_las_skins_actuales() {
        let mut host = app_red();
        let mut cliente = app_red();
        let piel_host = piel_solida([10, 20, 30]);
        let piel_cli = piel_solida([40, 50, 60]);
        let piel_tarde = piel_solida([70, 80, 90]);
        host.piel_propia = Some(piel_host.clone());
        cliente.piel_propia = Some(piel_cli.clone());
        conectar_loopback(&mut host, &mut cliente);
        let id_cli = cliente.red.as_ref().unwrap().id;
        assert!(
            bombear_hasta(&mut host, &mut cliente, |h, c| {
                h.pieles_remotas
                    .get(&id_cli)
                    .map(piel_red)
                    .as_deref()
                    == Some(piel_red(&piel_cli).as_slice())
                    && c.pieles_remotas
                        .get(&0)
                        .map(piel_red)
                        .as_deref()
                        == Some(piel_red(&piel_host).as_slice())
            }),
            "skins iniciales no sincronizadas"
        );

        let destino = std::net::SocketAddr::from((
            std::net::Ipv4Addr::LOCALHOST,
            host.red.as_ref().unwrap().puerto_local(),
        ));
        let mut tarde = app_red();
        tarde.piel_propia = Some(piel_tarde.clone());
        tarde.red = Some(red::Sesion::unir("Tardio", Some(destino)).expect("unir tardio"));
        let id_tarde = tarde.red.as_ref().unwrap().id;

        let mut ok = false;
        let inicio = std::time::Instant::now();
        while inicio.elapsed() < std::time::Duration::from_secs(15) {
            host.red_paso(0.016);
            cliente.red_paso(0.016);
            tarde.red_paso(0.016);
            let tarde_ve_a_todos = tarde
                .pieles_remotas
                .get(&0)
                .map(piel_red)
                .as_deref()
                == Some(piel_red(&piel_host).as_slice())
                && tarde
                    .pieles_remotas
                    .get(&id_cli)
                    .map(piel_red)
                    .as_deref()
                    == Some(piel_red(&piel_cli).as_slice());
            let host_ve_tarde = host
                .pieles_remotas
                .get(&id_tarde)
                .map(piel_red)
                .as_deref()
                == Some(piel_red(&piel_tarde).as_slice());
            let cliente_ve_tarde = cliente
                .pieles_remotas
                .get(&id_tarde)
                .map(piel_red)
                .as_deref()
                == Some(piel_red(&piel_tarde).as_slice());
            if tarde_ve_a_todos && host_ve_tarde && cliente_ve_tarde {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(ok, "el tardio o los demas no recibieron todas las skins");
        // El propio tardio conserva su skin.
        assert_eq!(piel_red(tarde.piel_propia.as_ref().unwrap()), piel_red(&piel_tarde));
    }

    #[test]
    fn caer_al_agua_frena_la_caida_y_no_hace_dano() {
        // Mob.tick: en agua fallDistance vuelve a cero y no hay dano de caida.
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y) = (10, 10);
        for z in 39..43 {
            app.nivel.set(x, y, z, tiles::AGUA);
        }
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, 41.62);
        assert!(app.jugador.en_liquido(&app.nivel).0);
        app.caida = 12.0;
        app.jugador.on_ground = false;
        app.jugador.zd = -1.5;
        app.actualizar_caida();
        assert_eq!(app.caida, 0.0, "Mob.tick: en agua fallDistance vuelve a cero");
        assert_eq!(app.salud, 20, "el agua no debe aplicar dano de caida");
    }

    #[test]
    fn la_niebla_usa_el_bloque_de_los_ojos_y_no_el_de_los_pies() {
        let mut app = App::new("0.25_SURVIVAL_TEST", Modo::Clasico);
        let (x, y) = (10, 10);
        for z in 39..43 {
            app.nivel.set(x, y, z, tiles::AIRE);
        }
        // Pies en agua (bloque 40), ojos en aire (bloque 41): cabeza fuera.
        app.nivel.set(x, y, 40, tiles::AGUA);
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, 41.62);
        assert!(app.jugador.en_liquido(&app.nivel).0, "sigue mojado");
        assert_eq!(
            app.jugador.liquido_en_ojos(&app.nivel),
            None,
            "con la cabeza fuera no debe taparse la pantalla"
        );
        // Ojos dentro del agua: si hay niebla.
        app.nivel.set(x, y, 41, tiles::AGUA);
        assert_eq!(app.jugador.liquido_en_ojos(&app.nivel), Some(tiles::AGUA));
        // El agua se dibuja a 0.9 de alto: con el ojo en el ultimo 10% del
        // bloque (41.95) la camara ya esta fuera, aunque (int)z sea 41.
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, 41.95);
        assert_eq!(
            app.jugador.liquido_en_ojos(&app.nivel),
            None,
            "isUnderWater del jar mira (int)(z + 0.12)"
        );
        // Justo por debajo de 41.88 sigue habiendo agua en los ojos.
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, 41.80);
        assert_eq!(app.jugador.liquido_en_ojos(&app.nivel), Some(tiles::AGUA));
        // Lava en los ojos: niebla de lava (sin agua tocando que la vuelva piedra).
        app.nivel.set(x, y, 40, tiles::AIRE);
        app.nivel.set(x, y, 41, tiles::LAVA);
        app.jugador.set_pos(x as f32 + 0.5, y as f32 + 0.5, 41.62);
        assert_eq!(app.jugador.liquido_en_ojos(&app.nivel), Some(tiles::LAVA));
    }

    #[test]
    fn agua_menas_y_troncos_siguen_las_reglas_de_030s() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.items.clear();
        app.soltar_drop(tiles::AGUA, 4, 4, 60, 1.0);
        app.soltar_drop(tiles::LAVA, 4, 4, 60, 1.0);
        assert!(app.items.is_empty(), "agua y lava no dropean item");
        for (mena, esperado) in [
            (tiles::MENA_ORO, tiles::ORO),
            (tiles::MENA_HIERRO, tiles::HIERRO),
            (tiles::MENA_CARBON, tiles::LOSA_MITAD),
        ] {
            app.items.clear();
            app.soltar_drop(mena, 4, 4, 60, 1.0);
            assert!(!app.items.is_empty() && app.items.len() <= 3);
            assert!(app.items.iter().all(|it| it.recurso == esperado));
        }
        app.items.clear();
        app.soltar_drop(tiles::TRONCO, 4, 4, 60, 1.0);
        assert!(app.items.len() >= 3 && app.items.len() <= 5);
        assert!(app.items.iter().all(|it| it.recurso == tiles::MADERA));
        app.items.clear();
        app.soltar_drop(tiles::TNT, 4, 4, 60, 1.0);
        assert!(app.items.is_empty(), "la TNT no dropea bloque");
        for (bloque, esperado) in [
            (tiles::PIEDRA, tiles::LADRILLO),
            (tiles::CESPED, tiles::TIERRA),
            (tiles::LOSA, tiles::LOSA_MITAD),
        ] {
            app.items.clear();
            app.soltar_drop(bloque, 4, 4, 60, 1.0);
            assert_eq!(app.items.len(), 1, "drop de {bloque}");
            assert_eq!(app.items[0].recurso, esperado);
        }
        app.items.clear();
        app.soltar_drop(tiles::LIBROS, 4, 4, 60, 1.0);
        assert!(app.items.is_empty(), "la libreria no dropea bloque");
    }

    #[test]
    fn la_tnt_encadenada_de_030s_usa_mecha_corta_y_el_creativo_no_encadena() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.items.clear();
        app.zombis.clear();
        let (cx, cy, cz) = (100, 100, 60);
        for x in 92..110 {
            for y in 92..110 {
                for z in 52..=64 {
                    app.nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        app.nivel.set(cx + 2, cy, cz, tiles::TNT);
        app.tnts.clear();
        app.particulas.clear();
        app.explotar(cx as f32 + 0.5, cy as f32 + 0.5, cz as f32 + 0.5);
        assert_eq!(app.nivel.get(cx + 2, cy, cz), tiles::AIRE);
        assert_eq!(app.tnts.len(), 1, "la TNT rota enciende otra PrimedTnt");
        let vida = app.tnts[0].life;
        assert!(vida >= 5 && vida <= 14, "mecha nextInt(10)+5, no 40: {vida}");
        assert!(app.particulas.is_empty(), "explotar ya no suelta 500 particulas");

        let mut cre = App::new("0.30-c", Modo::Clasico);
        cre.items.clear();
        cre.zombis.clear();
        for x in 92..110 {
            for y in 92..110 {
                for z in 52..=64 {
                    cre.nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        cre.nivel.set(cx + 2, cy, cz, tiles::TNT);
        cre.tnts.clear();
        cre.explotar(cx as f32 + 0.5, cy as f32 + 0.5, cz as f32 + 0.5);
        assert!(cre.tnts.is_empty(), "en creativo la TNT no encadena");
    }

    #[test]
    fn tnt_encendida_se_desactiva_y_suelta_item_al_golpearla() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.zombis.clear();
        app.jugador.y_rot = 0.0;
        app.jugador.x_rot = 0.0;
        let cam = app.jugador.camara(1.0);
        let (tx, ty, tz) = (cam[0], cam[1] - 2.0, cam[2]);
        app.tnts.push(Tnt::new_con_mecha(tx, ty, tz, 20));
        app.items.clear();
        assert_eq!(app.tnt_apuntada(1.0), Some(0));
        app.raton_pulsado(MouseButton::Left);
        assert!(app.tnts.is_empty(), "la TNT encendida se desactiva");
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].recurso, tiles::TNT);
    }

    #[test]
    fn la_explosion_respeta_los_tiles_no_rompibles_y_no_suelta_troncos_ni_agua() {
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.items.clear();
        app.zombis.clear();
        for x in 92..110 {
            for y in 92..110 {
                for z in 52..=64 {
                    app.nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        let cx = 100;
        let cy = 100;
        let cz = 60;
        app.nivel.set(cx, cy, cz, tiles::PIEDRA);
        app.nivel.set(cx + 1, cy, cz, tiles::TRONCO);
        app.nivel.set(cx + 2, cy, cz, tiles::AGUA);
        app.nivel.set(cx - 1, cy, cz, tiles::MENA_ORO);
        app.nivel.set(cx, cy + 1, cz, tiles::ORO);
        app.nivel.set(cx, cy - 1, cz, tiles::LOSA_MITAD);
        app.nivel.set(cx, cy, cz + 1, tiles::OBSIDIANA);
        app.nivel.set(cx, cy, cz - 1, tiles::BEDROCK);
        app.explotar(cx as f32 + 0.5, cy as f32 + 0.5, cz as f32 + 0.5);
        assert_eq!(app.nivel.get(cx, cy, cz), tiles::PIEDRA, "la piedra no se rompe");
        assert_eq!(app.nivel.get(cx - 1, cy, cz), tiles::MENA_ORO);
        assert_eq!(app.nivel.get(cx, cy + 1, cz), tiles::ORO);
        assert_eq!(app.nivel.get(cx, cy - 1, cz), tiles::LOSA_MITAD);
        assert_eq!(app.nivel.get(cx, cy, cz + 1), tiles::OBSIDIANA);
        assert_eq!(app.nivel.get(cx, cy, cz - 1), tiles::BEDROCK);
        assert_eq!(app.nivel.get(cx + 1, cy, cz), tiles::AIRE, "el tronco si se rompe");
        assert_eq!(app.nivel.get(cx + 2, cy, cz), tiles::AIRE, "el agua se rompe sin drop");
        assert!(
            app.items.iter().all(|it| it.recurso != tiles::TRONCO),
            "el tronco suelta tablones, nunca troncos"
        );
        assert!(
            app.items.iter().all(|it| it.recurso != tiles::AGUA && it.recurso != tiles::LAVA),
            "el agua no suelta item"
        );
        assert!(
            app.items.iter().all(|it| it.recurso == tiles::MADERA),
            "solo el tronco roto debe soltar algo: {:?}",
            app.items.iter().map(|it| it.recurso).collect::<Vec<_>>()
        );
    }

    #[test]
    fn no_se_coloca_un_bloque_en_la_cabeza_de_otro_jugador() {
        // Xray: la validacion local tambien mira las cajas de los demas
        // jugadores; no se puede poner un bloque dentro de su cuerpo/cabeza.
        let mut app = App::new("0.30-s", Modo::Clasico);
        app.pintura = tiles::PIEDRA;
        app.jugador.set_pos(5.5, 5.5, 45.62);
        for z in 39..43 {
            for x in 9..12 {
                for y in 9..12 {
                    app.nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        let base = PoseRed {
            x: 10.5,
            y: 10.5,
            z: 40.0,
            yaw: 0.0,
            pitch: 0.0,
        };
        let mut z = crate::entity::Zombie::new(&app.nivel, 0.0, 0.0, 0.0);
        z.piel = 0.0;
        z.salud = 20;
        let mut o = OtroJugador {
            j: red::Jugador {
                id: 1,
                nombre: "Dani".to_string(),
                x: base.x,
                y: base.y,
                z: base.z + 1.62,
                yaw: base.yaw,
                pitch: -base.pitch,
            },
            z,
            objetivo: PoseRed::default(),
            cola: VecDeque::new(),
            visto: false,
            dolor_t: 0.0,
            muerte_t: 0.0,
        };
        colocar_otro(&mut o, base);
        app.otros.push(o);
        assert!(!app.colocacion_valida(10, 10, 40), "caja de los pies");
        assert!(
            !app.colocacion_valida(10, 10, 41),
            "caja de la cabeza: el bloque nuevo la corta"
        );
        assert!(!app.casilla_libre(10, 10, 41), "casilla_libre tambien");
        // Un bloque dos casillas por encima de la cabeza si vale.
        app.nivel.set(10, 10, 42, tiles::AIRE);
        assert!(app.colocacion_valida(10, 10, 42));
    }

    #[test]
    fn el_jugador_de_030_s_sube_del_agua_por_la_orilla() {
        // 0.30-s usa la rama de 0.13a con salto en liquido activo y el empuje
        // de Mob.travel al chocar con la orilla.
        let app = App::new("0.30-s", Modo::Clasico);
        assert!(app.jugador.salto_en_liquido);
        let mut nivel = Nivel::new(12345);
        for x in 90..120 {
            for y in 90..120 {
                for z in 0..nivel.fondo {
                    let id = if z <= 40 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x as i32, y as i32, z as i32, id);
                }
            }
        }
        for x in 90..120 {
            for y in 90..101 {
                for z in 41..=44 {
                    nivel.set(x, y, z, tiles::PIEDRA);
                }
            }
        }
        for x in 90..120 {
            for y in 101..120 {
                for z in 41..=44 {
                    nivel.set(x, y, z, tiles::AGUA);
                }
            }
        }
        let mut j = Jugador::new(256, 256, 64);
        j.escalon = true;
        j.salto_en_liquido = app.jugador.salto_en_liquido;
        j.set_pos(105.5, 108.5, 43.0);
        j.y_rot = 0.0;
        let mut peor = f32::INFINITY;
        for _ in 0..200 {
            j.tick_con(&nivel, 1.0, 0.0, true, true, false, true);
            peor = peor.min(j.bb.z0);
            if j.y < 100.0 {
                break;
            }
        }
        assert!(peor >= 40.99, "se hundio hasta pie={peor:.3}");
        assert!(j.y < 101.0, "no subio a la orilla: y={:.2}", j.y);
        assert!(j.bb.z0 >= 43.9, "no salio del agua: pie={:.2}", j.bb.z0);
    }

}
