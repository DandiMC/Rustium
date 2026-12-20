//! rd-132211 y rd-132328 dentro de la biblioteca.
//!
//! Es el motor RubyDung y no usa el mundo de tiles del resto: el nivel es de
//! 256x256x64 y los modelos salen de `entity.rs`. rd-132211 es la build anterior,
//! sin moviles; rd-132328 anade el zombi. Antes vivian solo en binarios de
//! `src/bin`; ahora el menu del telefono los arranca en el mismo bucle de winit
//! que las otras builds, con los botones tactiles.
//!
//! El binario de escritorio de rd-132328 usa este mismo codigo.

use crate::entity::{PlayerE, Zombie};
use crate::render::{self, Renderer};
use crate::world::{self, Level};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const VERSION: &str = "rd-132328";

/// Builds que usan este motor.
pub const VERSIONES: [&str; 2] = ["rd-132211", "rd-132328"];

/// Frames del arnes de humo (RD_SMOKE).
const SMOKE_FRAMES: u32 = 12;

/// Superficie de una columna para las capturas: primer bloque solido desde
/// arriba, con tres bloques de aire encima. None si la columna sale del mapa o
/// esta tapada.
fn superficie_foto(level: &Level, x: f32, y: f32) -> Option<i32> {
    let (bx, by) = (x.floor() as i32, y.floor() as i32);
    if bx < 1 || by < 1 || bx >= world::WIDTH as i32 - 1 || by >= world::HEIGHT as i32 - 1 {
        return None;
    }
    let mut z = world::DEPTH as i32 - 1;
    while z > 0 && level.get(bx, by, z) == world::AIR {
        z -= 1;
    }
    for dz in 1..=3 {
        if level.get(bx, by, z + dz) != world::AIR {
            return None;
        }
    }
    Some(z)
}

/// Punto de la camara de capturas: una explanada despejada cerca del centro,
/// con el yaw mirando hacia ella. Antes era una altura fija (43) y en los
/// mapas altos quedaba dentro de la hierba, con el zombi enterrado.
fn sitio_captura(level: &Level) -> (f32, f32, f32) {
    let (x0, y0) = (128.5, 128.5);
    for r in 0..=24 {
        let pasos = (8 * r).max(1);
        for k in 0..pasos {
            let a = k as f32 * std::f32::consts::TAU / pasos as f32;
            let cx = x0 + a.cos() * r as f32 * 2.0;
            let cy = y0 + a.sin() * r as f32 * 2.0;
            let Some(s) = superficie_foto(level, cx, cy) else { continue };
            for d in 0..4 {
                let b = d as f32 * std::f32::consts::FRAC_PI_2;
                let (dx, dy) = (b.cos(), b.sin());
                let llano = (2..=5).all(|dist| {
                    match superficie_foto(level, cx + dx * dist as f32, cy + dy * dist as f32) {
                        Some(t) => (t - s).abs() <= 1,
                        None => false,
                    }
                });
                if llano {
                    return (cx, cy, dx.atan2(-dy).to_degrees());
                }
            }
        }
    }
    (x0, y0, 0.0)
}

/// Zona de un dedo en la pantalla, con la misma geometria que el resto del
/// port (`render::tactil_geometria`).
#[derive(Clone, Copy, PartialEq)]
enum Zona {
    Stick,
    Salto,
    Romper,
    Colocar,
    Mirar,
    Tecla,
}

pub struct App {
    version: &'static str,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    level: Level,
    player: PlayerE,
    zombis: Vec<Zombie>,
    keys: HashSet<String>,
    grabbed: bool,
    last: Instant,
    log: Option<std::fs::File>,
    start: Instant,
    frame: u64,
    fps_frames: u32,
    fps_t: Instant,
    fps: u32,
    show_fps: bool,
    tick_acc: f32,
    // Arnes de careo: congelar la simulacion y fijar el tiempo de animacion.
    freeze: bool,
    fixed_time: Option<f64>,
    // Solo careo: mantiene el rumbo de los zombis para comparar el caminar.
    fixed_zombie_rot: Option<f32>,
    smoke_frames: u32,
    // Tactil: un dedo por control. El stick da el movimiento analogico y los
    // botones lanzan el clic que espera esta build (derecho rompe, izquierdo
    // coloca), asi no cambian sus reglas.
    toques: Vec<(u64, Zona, (f32, f32))>,
    stick: (f32, f32),
    stick_activo: bool,
    dedo: (f32, f32),
    mirar_movido: f32,
    botones_tactiles: bool,
    reset_pedido: bool,
    /// II en el telefono: el original no tiene pausa y el boton Atras de
    /// Android no llega al juego, asi que II cierra la build.
    salir: bool,
}

impl App {
    /// Construye el juego de rd-132328 sin abrir ventana.
    pub fn nuevo(version: &'static str) -> Self {
        let mut level = Level::new();
        // El test necesita una cara de la capa de niebla: un techo sobre la
        // camara deja su columna a oscuras, como una casa del jugador.
        let smoke = std::env::var_os("RD_SMOKE").is_some();
        let foto = std::env::var_os("RD_SMOKE_FOTO").is_some();
        if smoke && !foto {
            for dx in -2..=2 {
                for dy in -2..=2 {
                    level.set(128 + dx, 128 + dy, 50, world::GRASS);
                }
            }
        }
        let mut player = PlayerE::new(&level);
        // Atajo de pruebas: RD132328_POS="x,fondo" aparece en esa columna
        // (cayendo); con tres valores "x,fondo,alto" se fija la posicion exacta.
        if let Ok(s) = std::env::var("RD132328_POS") {
            let n: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            match n.len() {
                2 => player.e.set_pos(n[0], n[1], world::DEPTH as f32 + 10.0),
                3 => player.e.set_pos(n[0], n[1], n[2]),
                _ => {}
            }
        }
        if let Ok(s) = std::env::var("RD132328_ROT") {
            let n: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                player.e.y_rot = n[0];
                player.e.x_rot = n[1];
            }
        }
        // El test de regresion usa una camara fija conocida. Las capturas van
        // a una explanada despejada, sobre la superficie de verdad.
        if foto {
            let (cx, cy, yaw) = sitio_captura(&level);
            let suelo = superficie_foto(&level, cx, cy).unwrap_or(world::DEPTH as i32) as f32;
            player.e.set_pos(cx, cy, suelo + 1.62);
            player.e.xo = cx;
            player.e.yo = cy;
            player.e.zo = suelo + 1.62;
            player.e.y_rot = yaw;
            player.e.x_rot = -5.0;
            println!("FOTO cam={:.1},{:.1} suelo={:.1} yaw={:.1}", cx, cy, suelo, yaw);
        } else if smoke {
            player.e.set_pos(128.5, 128.5, 43.0);
            player.e.xo = 128.5;
            player.e.yo = 128.5;
            player.e.zo = 43.0;
            player.e.y_rot = 0.0;
            player.e.x_rot = 0.0;
        }
        // RubyDung.init del original de rd-132328: 100 zombis en (128, 0, 128).
        // rd-132211 es anterior a los moviles: su mundo va sin zombis.
        let n_zombis = std::env::var("RD132328_ZOMBIES")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(if version == "rd-132328" { 100 } else { 0 });
        let mut zombis = Vec::with_capacity(n_zombis + 1);
        for _ in 0..n_zombis {
            zombis.push(Zombie::new(&level, 128.0, 128.0, 0.0));
        }
        if let Ok(s) = std::env::var("RD132328_ZOMBIE") {
            let n: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() >= 3 {
                let mut z = Zombie::new(&level, n[0], n[1], n[2]);
                z.e.set_pos(n[0], n[1], n[2]);
                // Sin esto el render interpola desde el resetPos aleatorio.
                z.e.xo = n[0];
                z.e.yo = n[1];
                z.e.zo = n[2];
                z.rot = n.get(3).copied().unwrap_or(0.0);
                z.time_offs = 0.0;
                if let Ok(v) = std::env::var("RD132328_ROT_A") {
                    if let Ok(a) = v.trim().parse::<f32>() {
                        z.rot_a = a;
                    }
                }
                zombis.push(z);
            }
        }
        App {
            version,
            window: None,
            renderer: None,
            level,
            player,
            zombis,
            keys: HashSet::new(),
            grabbed: false,
            last: Instant::now(),
            // En el telefono el cwd es la carpeta de la app: el registro solo se
            // escribe si se pide con RD132328_LOG.
            log: if std::env::var_os("RD132328_LOG").is_some() {
                std::fs::File::create("input_log_132328.txt").ok()
            } else {
                None
            },
            start: Instant::now(),
            frame: 0,
            fps_frames: 0,
            fps_t: Instant::now(),
            fps: 0,
            show_fps: false,
            tick_acc: 0.0,
            freeze: std::env::var_os("RD132328_FREEZE").is_some(),
            fixed_time: std::env::var("RD132328_TIME")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            fixed_zombie_rot: std::env::var("RD132328_ZOMBIE_ROT")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            smoke_frames: 0,
            toques: Vec::new(),
            stick: (0.0, 0.0),
            stick_activo: false,
            dedo: (0.0, 0.0),
            mirar_movido: 0.0,
            botones_tactiles: cfg!(target_os = "android")
                || std::env::var_os("RD_TACTIL").is_some(),
            reset_pedido: false,
            salir: false,
        }
    }

    fn log(&mut self, msg: &str) {
        if self.start.elapsed().as_secs() > 300 {
            return;
        }
        if let Some(f) = &mut self.log {
            use std::io::Write;
            let t = self.start.elapsed().as_secs_f32();
            let _ = writeln!(f, "[{:7.2}] {}", t, msg);
        }
    }

    // Posicion interpolada del jugador, como moveCameraToPlayer(a) del original.
    fn camera_player(&self) -> ([f32; 3], [f32; 3], f32, f32) {
        let e = &self.player.e;
        let a = (self.tick_acc * 60.0).clamp(0.0, 1.0);
        let px = e.xo + (e.x - e.xo) * a;
        let py = e.yo + (e.y - e.yo) * a;
        let pz = e.zo + (e.z - e.zo) * a;
        let yaw = e.y_rot.to_radians();
        let pitch = e.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        // Direccion en coordenadas de mundo: x, fondo, alto.
        let d = [sy * cp, -cy * cp, sp];
        ([px, py, pz], d, yaw, pitch)
    }

    // pick() del original: la camara va 0.3 bloques DETRAS del ojo y OpenGL solo
    // prueba los bloques dentro de player.bb.grow(3,3,3). Aqui se hace lo mismo
    // con un DDA que se para al salir de esa caja.
    fn raycast(&self) -> Option<((i32, i32, i32), (i32, i32, i32))> {
        let ([px, py, pz], d, _, _) = self.camera_player();
        let eye = [px - d[0] * 0.3, py - d[1] * 0.3, pz - d[2] * 0.3];
        self.raycast_from(eye, d)
    }

    fn raycast_from(
        &self,
        mut pos: [f32; 3],
        d: [f32; 3],
    ) -> Option<((i32, i32, i32), (i32, i32, i32))> {
        let bb = self.player.e.bb;
        let grow = 3.0f32;
        let x0 = (bb.x0 - grow).floor() as i32;
        let x1 = (bb.x1 + grow).floor() as i32;
        let y0 = (bb.y0 - grow).floor() as i32;
        let y1 = (bb.y1 + grow).floor() as i32;
        let z0 = (bb.z0 - grow).floor() as i32;
        let z1 = (bb.z1 + grow).floor() as i32;
        let mut normal = [0i32, 0, 0];
        let mut t = 0.0f32;
        loop {
            let bx = pos[0].floor() as i32;
            let by = pos[1].floor() as i32;
            let bz = pos[2].floor() as i32;
            if bx < x0 || bx > x1 || by < y0 || by > y1 || bz < z0 || bz > z1 {
                return None;
            }
            if self.level.is_solid(bx, by, bz) {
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
                    let next = if step[i] > 0 {
                        (pos[i].floor() + 1.0 - pos[i]) / d[i]
                    } else {
                        (pos[i] - pos[i].floor()) / -d[i]
                    };
                    tmax[i] = next;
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
            if t > 32.0 {
                return None;
            }
        }
    }

    // Arnes de careo: RD132328_FIJA=1 fija posicion y rotacion en cada frame.
    fn careo_fijar(&mut self) {
        if std::env::var_os("RD132328_FIJA").is_none() {
            return;
        }
        if let Ok(s) = std::env::var("RD132328_POS") {
            let n: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 3 {
                self.player.e.x = n[0];
                self.player.e.y = n[1];
                self.player.e.z = n[2];
                self.player.e.xo = n[0];
                self.player.e.yo = n[1];
                self.player.e.zo = n[2];
                self.player.e.xd = 0.0;
                self.player.e.yd = 0.0;
                self.player.e.zd = 0.0;
                self.player.e.bb = world::BlockBox {
                    x0: n[0] - 0.3,
                    x1: n[0] + 0.3,
                    y0: n[1] - 0.3,
                    y1: n[1] + 0.3,
                    z0: n[2] - 1.62,
                    z1: n[2] + 0.18,
                };
            }
        }
        if let Ok(s) = std::env::var("RD132328_ROT") {
            let n: Vec<f32> = s.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                self.player.e.y_rot = n[0];
                self.player.e.x_rot = n[1];
            }
        }
    }

    // --------------------------------------------------------------- Tactil

    fn teclas_tactiles(&self) -> Vec<&'static str> {
        vec!["II", "F3", "R"]
    }

    fn tecla_tactil(&mut self, etiqueta: &str) {
        match etiqueta {
            // Esta build no tiene menu de pausa: II cierra el juego (como
            // Escape) y R vuelve a la posicion de inicio.
            "II" => self.salir = true,
            "R" => self.reset_pedido = true,
            "F3" => self.show_fps = !self.show_fps,
            _ => {}
        }
    }

    fn toque(&mut self, event_loop: &ActiveEventLoop, id: WindowId, t: winit::event::Touch) {
        let (x, y) = (t.location.x as f32, t.location.y as f32);
        // El dedo llega en pixeles del lienzo; `inner_size()` no lleva el giro
        // en Android, asi que se mide con el lienzo del renderer.
        let (ancho, alto) = self
            .renderer
            .as_ref()
            .map(|r| (r.config.width as f32, r.config.height as f32))
            .unwrap_or((854.0, 480.0));
        let g = render::tactil_geometria(ancho, alto);
        let dist = |c: (f32, f32)| ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt();
        match t.phase {
            TouchPhase::Started => {
                let etiquetas = self.teclas_tactiles();
                let centros = render::teclas_geometria(ancho, alto, etiquetas.len());
                if let Some(i) = centros.iter().position(|c| dist((c.0, c.1)) < c.2 * 1.25) {
                    self.toques.push((t.id, Zona::Tecla, (x, y)));
                    self.tecla_tactil(etiquetas[i]);
                    return;
                }
                let zona = if dist(g.stick) < g.stick_r * 1.15 {
                    Zona::Stick
                } else if dist(g.salto) < g.boton_r * 1.2 {
                    Zona::Salto
                } else if dist(g.romper) < g.boton_r * 1.2 {
                    Zona::Romper
                } else if dist(g.colocar) < g.boton_r * 1.2 {
                    Zona::Colocar
                } else {
                    Zona::Mirar
                };
                match zona {
                    Zona::Stick => {
                        self.stick_activo = true;
                        self.dedo = (x, y);
                    }
                    Zona::Salto => {
                        self.keys.insert(" ".to_string());
                    }
                    Zona::Romper => self.pulsar_tactil(event_loop, id, true, ElementState::Pressed),
                    Zona::Colocar => {
                        self.pulsar_tactil(event_loop, id, false, ElementState::Pressed)
                    }
                    Zona::Mirar => self.mirar_movido = 0.0,
                    Zona::Tecla => {}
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
                    Zona::Mirar => {
                        self.mirar_movido += dx.abs() + dy.abs();
                        // Giro tactil: el dedo hacia abajo baja la camara.
                        // 0.8 grados por pixel, igual que en las demas builds
                        // (turn() aplica 0.15, que es la sensibilidad del raton).
                        self.player.e.y_rot += dx * 0.8;
                        self.player.e.x_rot =
                            (self.player.e.x_rot - dy * 0.8).clamp(-90.0, 90.0);
                    }
                    Zona::Stick => {
                        // Radio base para que la escala de GUI no cambie la respuesta.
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
                    Zona::Stick => {
                        self.stick = (0.0, 0.0);
                        self.stick_activo = false;
                    }
                    Zona::Salto => {
                        self.keys.remove(" ");
                    }
                    Zona::Romper => {
                        self.pulsar_tactil(event_loop, id, true, ElementState::Released)
                    }
                    Zona::Colocar => {
                        self.pulsar_tactil(event_loop, id, false, ElementState::Released)
                    }
                    Zona::Mirar | Zona::Tecla => {}
                }
            }
        }
    }

    /// Boton de romper o poner, con el clic que espera esta build.
    fn pulsar_tactil(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        romper: bool,
        state: ElementState,
    ) {
        let button = if romper {
            MouseButton::Right
        } else {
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
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let smoke = std::env::var_os("RD_SMOKE").is_some();
        let foto = std::env::var_os("RD_SMOKE_FOTO").is_some();
        if smoke {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);
        }
        let (w, h) = if foto {
            (960, 720)
        } else if smoke {
            (480, 360)
        } else {
            render::tamano_inicial((1024, 768))
        };
        let window = Arc::new(
            event_loop
                .create_window(
                    winit::window::WindowAttributes::default()
                        .with_title(format!("RubyDung RS ({})", self.version))
                        .with_window_icon(render::icono_version(self.version))
                        .with_inner_size(winit::dpi::PhysicalSize::new(w, h)),
                )
                .unwrap(),
        );
        // Mouse.setGrabbed(true) del original. En el telefono no hay raton y el
        // gestor puede negarlo; el toque va por su propio camino.
        if !smoke && window.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
            window.set_cursor_visible(false);
            self.grabbed = true;
        }
        // Esta version tiene su propio terrain.png (la hierba es un poco mas
        // clara que en rd-132211); sin esto el renderer usaria el atlas viejo.
        std::env::set_var("RD_ATLAS_VERSION", self.version);
        if !smoke {
            window.focus_window();
        }
        let mut renderer = pollster::block_on(Renderer::new(window.clone()));
        renderer.build_chunks(&self.level);
        // Estas dos builds no tenian HUD (ni cruz ni cubo). En el telefono la cruz
        // hace falta para saber a que bloque apuntan MINE y PLACE.
        renderer.mostrar_cruz = self.botones_tactiles;
        // Piel de los modelos: char.png de la version original instalada. Solo
        // hace falta si hay zombis (rd-132328); rd-132211 no dibuja modelos.
        if !self.zombis.is_empty() {
            match render::cargar_png_del_jar(self.version, "char.png") {
                Some((w, h, rgba)) => {
                    let piel = super::pieles::piel_normalizada(&(w, h, rgba));
                    renderer.pon_piel(piel.0, piel.1, &piel.2);
                    crate::entity::fijar_ancho_piel(piel.0);
                    println!("piel char.png cargada: {}x{}", piel.0, piel.1);
                }
                None => {
                    // Sin jar no hay char.png: los zombis usan la variante
                    // zombi del placeholder Rustium (mismo modelo humanoide)
                    // en vez de quedarse sin textura.
                    let piel = super::pieles::piel_normalizada(&super::pieles::piel_zombi_respaldo());
                    renderer.pon_piel(piel.0, piel.1, &piel.2);
                    crate::entity::fijar_ancho_piel(piel.0);
                    println!("piel de respaldo Rustium cargada: {}x{}", piel.0, piel.1);
                }
            }
        }
        self.renderer = Some(renderer);
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.config.width = size.width.max(1);
                    r.config.height = size.height.max(1);
                    r.surface.configure(&r.device, &r.config);
                }
            }
            WindowEvent::Touch(t) => self.toque(event_loop, id, t),
            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state, .. },
                ..
            } => {
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::Escape) {
                    event_loop.exit();
                    return;
                }
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::F3) {
                    self.show_fps = !self.show_fps;
                    return;
                }
                // Original: Return guarda el mundo en level.dat.
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::Enter) {
                    let _ = self.level.save();
                    self.log("SAVE level.dat");
                    return;
                }
                let name = match &logical_key {
                    Key::Character(c) => c.to_string(),
                    Key::Named(NamedKey::Space) => " ".to_string(),
                    // La tecla Windows izquierda (219) tambien salta.
                    Key::Named(NamedKey::Super) | Key::Named(NamedKey::Meta) => " ".to_string(),
                    // El original acepta flechas ademas de WASD.
                    Key::Named(NamedKey::ArrowUp) => "w".to_string(),
                    Key::Named(NamedKey::ArrowDown) => "s".to_string(),
                    Key::Named(NamedKey::ArrowLeft) => "a".to_string(),
                    Key::Named(NamedKey::ArrowRight) => "d".to_string(),
                    _ => return,
                };
                match state {
                    ElementState::Pressed => {
                        self.keys.insert(name);
                    }
                    ElementState::Released => {
                        self.keys.remove(&name);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed {
                    // El original agarra el raton en init(): el primer clic ya
                    // rompe o coloca.
                    if !self.grabbed && !self.botones_tactiles {
                        if window.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
                            window.set_cursor_visible(false);
                            self.grabbed = true;
                        }
                    }
                    if let Some(((bx, by, bz), normal)) = self.raycast() {
                        self.log(&format!(
                            "CLICK {:?} hit=({},{},{}) n=({},{},{})",
                            button, bx, by, bz, normal.0, normal.1, normal.2
                        ));
                        match button {
                            // Original: boton derecho rompe, izquierdo coloca.
                            MouseButton::Right => {
                                self.level.set(bx, by, bz, world::AIR);
                                self.log(&format!("BREAK ({},{},{})", bx, by, bz));
                            }
                            MouseButton::Left => {
                                let (nx, ny, nz) =
                                    (bx + normal.0, by + normal.1, bz + normal.2);
                                // Fiel al original: sin comprobar solidez ni
                                // colision con el jugador.
                                self.level.set(nx, ny, nz, world::GRASS);
                                self.log(&format!("PLACE ({},{},{})", nx, ny, nz));
                            }
                            _ => {}
                        }
                        if let Some(r) = &mut self.renderer {
                            let cx = (bx as usize) / render::CHUNK;
                            let cy = (by as usize) / render::CHUNK;
                            for dx in -1..=1i32 {
                                for dy in -1..=1i32 {
                                    let nx = cx as i32 + dx;
                                    let ny = cy as i32 + dy;
                                    if nx >= 0
                                        && ny >= 0
                                        && (nx as usize) < world::WIDTH / render::CHUNK
                                        && (ny as usize) < world::HEIGHT / render::CHUNK
                                    {
                                        r.rebuild_chunk(&self.level, nx as usize, ny as usize);
                                    }
                                }
                            }
                            let (tx, ty) = (bx + normal.0, by + normal.1);
                            let tcx = (tx.max(0) as usize) / render::CHUNK;
                            let tcy = (ty.max(0) as usize) / render::CHUNK;
                            if tcx < world::WIDTH / render::CHUNK
                                && tcy < world::HEIGHT / render::CHUNK
                            {
                                r.rebuild_chunk(&self.level, tcx, tcy);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.grabbed {
                self.player.e.turn(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    // Original: destroy() guarda el mundo al cerrar el juego.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        let _ = self.level.save();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.salir {
            event_loop.exit();
            return;
        }
        let smoke = std::env::var_os("RD_SMOKE").is_some();
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(1.0);
        self.last = now;

        let (f, s) = if self.stick_activo {
            (self.stick.1, self.stick.0)
        } else {
            let f = if self.keys.contains("w") { 1.0 } else { 0.0 }
                - if self.keys.contains("s") { 1.0 } else { 0.0 };
            let s = if self.keys.contains("d") { 1.0 } else { 0.0 }
                - if self.keys.contains("a") { 1.0 } else { 0.0 };
            (f, s)
        };
        let jump = self.keys.contains(" ");
        // Simulacion a ritmo fijo, como Timer(60) en el original.
        self.tick_acc += dt;
        let mut steps = (self.tick_acc * 60.0) as i32;
        if steps > 100 {
            steps = 100;
        }
        self.tick_acc -= steps as f32 / 60.0;
        for _ in 0..steps {
            if !self.freeze {
                for z in self.zombis.iter_mut() {
                    z.tick(&self.level);
                }
                if let Some(rot) = self.fixed_zombie_rot {
                    for z in self.zombis.iter_mut() {
                        z.rot = rot;
                        z.rot_a = 0.0;
                    }
                }
            }
            // El original comprueba la R en cada tick: mantenida teletransporta
            // sin parar, no solo al pulsarla.
            let reset = self.reset_pedido
                || self.keys.contains("r")
                || self.keys.contains("R");
            self.player.tick(&self.level, f, s, jump, reset);
            self.reset_pedido = false;
        }
        self.frame += 1;

        self.fps_frames += 1;
        let elapsed = self.fps_t.elapsed();
        if elapsed.as_millis() >= 500 {
            self.fps = (self.fps_frames as f64 * 1000.0 / elapsed.as_millis() as f64).round() as u32;
            self.fps_frames = 0;
            self.fps_t = Instant::now();
            self.log(&format!("FPS {}", self.fps));
        }
        if self.frame % 20 == 0 {
            let e = &self.player.e;
            self.log(&format!(
                "POS x={:.2} y={:.2} z={:.2} yRot={:.1} xRot={:.1} onGround={}",
                e.x, e.y, e.z, e.y_rot, e.x_rot, e.on_ground
            ));
            if let Some(z) = self.zombis.last() {
                self.log(&format!(
                    "Z x={:.2} y={:.2} z={:.2} rot={:.1} onGround={}",
                    z.e.x, z.e.y, z.e.z, z.rot, z.e.on_ground
                ));
            }
        }

        self.careo_fijar();
        // La camara del original interpola la posicion del jugador con `a`.
        let ([px, py, pz], dir, yaw, pitch) = self.camera_player();
        if smoke {
            // Un zombi a tres bloques de la camara, como el caso que crasheaba.
            if let Some(z0) = self.zombis.first_mut() {
                let (x, y, z) = (
                    px + dir[0] * 3.0,
                    py + dir[1] * 3.0,
                    pz + dir[2] * 3.0 - 1.5,
                );
                z0.e.set_pos(x, y, z);
                z0.e.xo = x;
                z0.e.yo = y;
                z0.e.zo = z;
            }
        }
        let hit = self.raycast_from(
            [px - dir[0] * 0.3, py - dir[1] * 0.3, pz - dir[2] * 0.3],
            dir,
        );
        let eye = [px, pz, py];

        // Modelos de todos los zombis en un solo lote.
        let a = (self.tick_acc * 60.0).clamp(0.0, 1.0);
        let mut verts: Vec<[f32; 6]> = Vec::with_capacity(self.zombis.len() * 216);
        for z in &self.zombis {
            if let Some(t) = self.fixed_time {
                z.vertices_at(t, a, &mut verts);
            } else {
                z.vertices(a, &mut verts);
            }
        }

        let fps = if self.show_fps { Some(self.fps) } else { None };
        // Los botones se preparan antes del prestamo mutable del renderer.
        let tactil = if self.botones_tactiles {
            let (aw, ah) = self
                .renderer
                .as_ref()
                .map(|r| (r.config.width as f32, r.config.height as f32))
                .unwrap_or((854.0, 480.0));
            let g = render::tactil_geometria(aw, ah);
            let pulsado = |z: Zona| self.toques.iter().any(|t| t.1 == z);
            Some(render::Tactil {
                geom: g,
                knob: if self.stick_activo { self.dedo } else { g.stick },
                stick_activo: self.stick_activo,
                salto: self.keys.contains(" "),
                romper: pulsado(Zona::Romper),
                colocar: pulsado(Zona::Colocar),
                teclas: self.teclas_tactiles(),
                acciones: true,
            })
        } else {
            None
        };
        if let (Some(r), Some(w)) = (&mut self.renderer, &self.window) {
            r.tactil = tactil;
            // rd-132328 no inclina la camara al recibir dano: roll 0.
            r.render(eye, yaw, pitch, 0.0, hit, fps, &verts, &[], &[], &[]);
            w.request_redraw();
            if smoke {
                self.smoke_frames += 1;
                if std::env::var_os("RD_SMOKE_FOTO").is_none()
                    && self.smoke_frames >= SMOKE_FRAMES
                {
                    let niebla = r.chunks_fog.iter().flatten().filter(|c| c.icount > 0).count();
                    println!("SMOKE OK lit={} fog={}", verts.len(), niebla);
                    event_loop.exit();
                }
            }
        }
    }
}

/// Construye y arranca rd-132328 en su propio bucle (binario de escritorio).
pub fn correr() -> App {
    App::nuevo(VERSION)
}
