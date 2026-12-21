//! Bucle del juego: ventana, eventos, entrada y simulacion.
//!
//! Vive en la biblioteca para que escritorio (`main.rs`) y Android
//! (`mobile/`) arranquen exactamente el mismo juego; lo unico que cambia es
//! quien crea el bucle de winit.

use crate::player::Player;
use crate::render::{self, Renderer};
use crate::world::{self, Level};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// La tecla Windows/Meta (keycode 219) solo salta en las RubyDung rd-*; en
/// las Classic/jars Jump es la 57 (espacio) y la 219 se ignora.
fn meta_salta(version: &str) -> bool {
    matches!(version, "rd-132211" | "rd-160052" | "rd-20090515")
}

pub struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    level: Level,
    player: Player,
    keys: HashSet<String>,
    grabbed: bool,
    last: Instant,
    log: Option<std::fs::File>,
    start: Instant,
    frame: u64,
    // Contador de FPS para el overlay de F3
    fps_frames: u32,
    fps_t: Instant,
    fps: u32,
    show_fps: bool,
    // Tiempo acumulado para los ticks fijos de simulacion
    tick_acc: f32,
    // Banco de pruebas: gira la camara por cuatro angulos y apunta los FPS
    bench: Option<Bench>,
    // Entrada tactil: un dedo por cada toque vivo (Android y pantallas tactiles).
    toques: Vec<Toque>,
    // Stick virtual: (lateral, adelante) en [-1, 1] y el dedo que lo lleva.
    stick: (f32, f32),
    stick_activo: bool,
    dedo: (f32, f32),
    salto_tactil: bool,
    // Botones mantenidos: el salto salta en cada tick mientras se aprieta.
    salto_presionado: bool,
    romper_tactil: bool,
    colocar_tactil: bool,
    pulsando_romper: bool,
    pulsando_colocar: bool,
    // En Android los botones se dibujan siempre; en escritorio, con RD_TACTIL=1.
    botones_tactiles: bool,
}

struct Bench {
    started: bool,
    next: Instant,
    left: usize,
}

/// Control que lleva un dedo. Son los botones que se dibujan en pantalla, como
/// en Pocket Edition: nada de mitades invisibles ni doble toque para colocar.
#[derive(Clone, Copy, PartialEq)]
enum Zona {
    Stick,
    Salto,
    Romper,
    Colocar,
    /// Fuera de los botones: arrastrar gira la camara.
    Mirar,
}

struct Toque {
    id: u64,
    zona: Zona,
    ultimo: (f64, f64),
}

/// Deltas de camara por pixel tactil. El raton ya trae su propia escala; el dedo
/// recorre la pantalla en mucho menos pixels, asi que se frena. Sale de
/// `RD_SENS_TACTIL` (0.05..2.0), que el menu del telefono guarda en config.txt;
/// sin valor queda en 0.35, mas bajo que los 0.6 de antes.
fn sens_tactil() -> f32 {
    std::env::var("RD_SENS_TACTIL")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map(|v| v.clamp(0.05, 2.0))
        .unwrap_or(0.35)
}
/// Zona muerta del stick, para que el pulgar apoyado no mueva al jugador.
const STICK_ZONA_MUERTA: f64 = 0.18;

/// Lleva el desplazamiento del stick a [-1, 1] quitando la zona muerta.
fn zona_muerta(v: f64) -> f64 {
    let a = v.abs();
    if a <= STICK_ZONA_MUERTA {
        return 0.0;
    }
    let escala = ((a - STICK_ZONA_MUERTA) / (1.0 - STICK_ZONA_MUERTA)).min(1.0);
    escala * v.signum()
}

impl App {
    fn log(&mut self, msg: &str) {
        // Log solo durante los primeros 5 minutos
        if self.start.elapsed().as_secs() > 300 {
            return;
        }
        if let Some(f) = &mut self.log {
            use std::io::Write;
            let t = self.start.elapsed().as_secs_f32();
            let _ = writeln!(f, "[{:7.2}] {}", t, msg);
        }
    }
}

/// Arranca el juego con un bucle de eventos ya creado. Escritorio lo crea con
/// `EventLoop::builder()`; Android necesita el suyo con el `AndroidApp`.
pub fn run(event_loop: EventLoop<()>) {
    let mut app = App::new();
    // Un error del bucle de ventanas no puede tumbar el proceso sin decir nada.
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("RubyDung RS: el bucle de la ventana fallo: {e}");
        std::process::exit(1);
    }
}

impl App {
    fn new() -> Self {
        let level = Level::new();
        let player = Player::new(&level);
        App {
            window: None,
            renderer: None,
            level,
            player,
            keys: HashSet::new(),
            grabbed: false,
            last: Instant::now(),
            // Traza de entrada solo para las mediciones (RD_INPUT_LOG=1): asi el
            // juego no deja ningun archivo suelto junto a los ejecutables.
            log: if std::env::var_os("RD_INPUT_LOG").is_some() {
                std::fs::File::create("input_log.txt").ok()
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
            bench: if std::env::var("RD_BENCH").is_ok() {
                Some(Bench { started: false, next: Instant::now(), left: 5 })
            } else {
                None
            },
            toques: Vec::new(),
            stick: (0.0, 0.0),
            stick_activo: false,
            dedo: (0.0, 0.0),
            salto_tactil: false,
            salto_presionado: false,
            romper_tactil: false,
            colocar_tactil: false,
            pulsando_romper: false,
            pulsando_colocar: false,
            botones_tactiles: cfg!(target_os = "android")
                || std::env::var_os("RD_TACTIL").is_some(),
        }
    }

    fn raycast(&self, eye: [f32; 3]) -> Option<((i32, i32, i32), (i32, i32, i32))> {
        // Coordenadas de mundo puras: (x, y horizontales, z arriba). La camara
        // del original va 0.3 detras del ojo y pick() solo prueba bb.grow(3).
        // eye_pos_at devuelve (x, alto, fondo) para el renderer; el DDA y la
        // caja usan (x, fondo, alto). Sin este cambio se lanzaba el rayo con la
        // altura en el eje horizontal y la seleccion no acertaba el suelo.
        let yaw = self.player.y_rot.to_radians();
        let pitch = self.player.x_rot.to_radians();
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let mut d = [sy * cp, -cy * cp, sp];
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d = [d[0] / l, d[1] / l, d[2] / l];
        let mut pos = [
            eye[0] - d[0] * 0.3,
            eye[1] - d[1] * 0.3,
            eye[2] - d[2] * 0.3,
        ];
        let limit = self.player.bbox().grown(3.0, 3.0, 3.0);
        let mut normal = [0i32, 0, 0];
        let mut t = 0.0f32;
        while t < 6.0 {
            if pos[0] < limit.x0 || pos[0] > limit.x1
                || pos[1] < limit.y0 || pos[1] > limit.y1
                || pos[2] < limit.z0 || pos[2] > limit.z1
            {
                return None;
            }
            let bx = pos[0].floor() as i32;
            let by = pos[1].floor() as i32;
            let bz = pos[2].floor() as i32;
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
            // avance garantizado: nunca 0 para no quedarnos atascados
            let dt = tmax[axis].max(1e-4);
            for i in 0..3 {
                pos[i] += d[i] * dt;
            }
            t += dt;
        }
        None
    }

    /// Clic del original: el derecho rompe y el izquierdo coloca. Lo comparten
    /// el raton y, en pantallas tactiles, los toques de la mitad derecha.
    fn golpear(&mut self, button: MouseButton) {
        let a = (self.tick_acc * 60.0).clamp(0.0, 1.0);
        let (ex, ey, ez) = self.player.eye_pos_at(a);
        let Some(((bx, by, bz), normal)) = self.raycast([ex, ez, ey]) else {
            return;
        };
        self.log(&format!(
            "CLICK {:?} hit=({},{},{}) n=({},{},{})",
            button, bx, by, bz, normal.0, normal.1, normal.2
        ));
        match button {
            // Original: boton derecho (1) rompe, izquierdo (0) coloca
            MouseButton::Right => {
                self.level.set(bx, by, bz, world::AIR);
                self.log(&format!("BREAK ({},{},{})", bx, by, bz));
            }
            MouseButton::Left => {
                // Fiel al original: coloca sin comprobar solidez ni
                // colision con el jugador; el setTile sustituye lo
                // que hubiera en la cara contigua.
                let (nx, ny, nz) = (bx + normal.0, by + normal.1, bz + normal.2);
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
                    if nx >= 0 && ny >= 0
                        && (nx as usize) < crate::world::WIDTH / render::CHUNK
                        && (ny as usize) < crate::world::HEIGHT / render::CHUNK
                    {
                        r.rebuild_chunk(&self.level, nx as usize, ny as usize);
                    }
                }
            }
            // también el chunk de la celda donde se colocó el bloque
            let (tx, ty) = (bx + normal.0, by + normal.1);
            let tcx = (tx.max(0) as usize) / render::CHUNK;
            let tcy = (ty.max(0) as usize) / render::CHUNK;
            if tcx < crate::world::WIDTH / render::CHUNK && tcy < crate::world::HEIGHT / render::CHUNK {
                r.rebuild_chunk(&self.level, tcx, tcy);
            }
        }
    }

    /// Tamano de la ventana en pixels fisicos, el mismo espacio en el que llegan
    /// los eventos tactiles.
    fn tamano_actual(&self) -> (f64, f64) {
        match self.window.as_ref().map(|w| w.inner_size()) {
            Some(s) => (s.width as f64, s.height as f64),
            None => (1024.0, 768.0),
        }
    }

    /// Entrada tactil. Sustituye al raton en Android: stick a la izquierda,
    /// botones de saltar/romper/colocar a la derecha y el resto de la pantalla
    /// gira la camara. La geometria sale de `render::tactil_geometria`, la misma
    /// que dibuja los botones, para que se pulse justo lo que se ve.
    fn toque(&mut self, t: &winit::event::Touch) {
        let (x, y) = (t.location.x, t.location.y);
        match t.phase {
            TouchPhase::Started => {
                let (ancho, alto) = self.tamano_actual();
                let g = render::tactil_geometria(ancho as f32, alto as f32);
                let dist = |c: (f32, f32)| {
                    let (dx, dy) = (x as f32 - c.0, y as f32 - c.1);
                    (dx * dx + dy * dy).sqrt()
                };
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
                        self.dedo = (x as f32, y as f32);
                    }
                    Zona::Salto => self.salto_presionado = true,
                    Zona::Romper => {
                        self.romper_tactil = true;
                        self.pulsando_romper = true;
                    }
                    Zona::Colocar => {
                        self.colocar_tactil = true;
                        self.pulsando_colocar = true;
                    }
                    Zona::Mirar => {}
                }
                self.toques.push(Toque { id: t.id, zona, ultimo: (x, y) });
            }
            TouchPhase::Moved => {
                let Some(i) = self.toques.iter().position(|q| q.id == t.id) else {
                    return;
                };
                let (ancho, alto) = self.tamano_actual();
                let (dx, dy, zona) = {
                    let q = &mut self.toques[i];
                    let d = (x - q.ultimo.0, y - q.ultimo.1);
                    q.ultimo = (x, y);
                    (d.0, d.1, q.zona)
                };
                match zona {
                    Zona::Mirar => {
                        let sens = sens_tactil();
                        self.player.turn(dx as f32 * sens, dy as f32 * sens)
                    }
                    Zona::Stick => {
                        let g = render::tactil_geometria(ancho as f32, alto as f32);
                        // El stick es fijo, como el de Pocket Edition: el dedo se
                        // mueve alrededor de su centro, no del punto de apoyo.
                        // Radio base: la escala de GUI no cambia la respuesta.
                        let radio = g.stick_respuesta.max(1.0);
                        let rx = (x as f32 - g.stick.0) / radio;
                        // La y de la pantalla crece hacia abajo: el dedo hacia
                        // arriba es avanzar.
                        let ry = -(y as f32 - g.stick.1) / radio;
                        self.stick = (
                            zona_muerta(rx.clamp(-1.0, 1.0) as f64) as f32,
                            zona_muerta(ry.clamp(-1.0, 1.0) as f64) as f32,
                        );
                        self.dedo = (x as f32, y as f32);
                    }
                    _ => {}
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(i) = self.toques.iter().position(|q| q.id == t.id) else {
                    return;
                };
                let q = self.toques.remove(i);
                match q.zona {
                    Zona::Stick => {
                        self.stick = (0.0, 0.0);
                        self.stick_activo = false;
                    }
                    Zona::Salto => self.salto_presionado = false,
                    Zona::Romper => self.pulsando_romper = false,
                    Zona::Colocar => self.pulsando_colocar = false,
                    Zona::Mirar => {}
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Android vuelve a llamar aqui al volver de segundo plano, y entonces ni
        // la ventana ni la superficie valen: se tiran y se crean otra vez. En
        // escritorio solo se llama una vez al arrancar.
        self.renderer = None;
        self.window = None;
        // El banco abre la misma ventana que el original (1024x768 de cliente) y se
        // queda encima, para que las dos cifras se midan en igualdad de condiciones.
        let bench = self.bench.is_some();
        let size = if bench {
            (1024, 768)
        } else {
            render::tamano_inicial((1024, 768))
        };
        let version = std::env::var("RUSTIUM_GAME_VERSION").unwrap_or_else(|_| "rd-132211".into());
        let icono = if version == "rd-132211" {
            render::icono_version_png(include_bytes!("../assets/iconos_version/rd-132211.png"))
        } else {
            render::icono_version(&version)
        };
        let window = Arc::new(
            event_loop
                .create_window(
                    winit::window::WindowAttributes::default()
                        .with_title("RubyDung RS")
                        .with_window_icon(icono)
                        .with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1)),
                )
                .expect("no se pudo crear la ventana del juego"),
        );
        if bench {
            window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
        }
        window.focus_window();
        let mut renderer = pollster::block_on(Renderer::new(window.clone()));
        renderer.build_chunks(&self.level);
        self.renderer = Some(renderer);
        // Mouse.setGrabbed(true) del original: si el gestor de ventanas lo
        // permite, el primer clic ya rompe o coloca en vez de solo capturar.
        if window.set_cursor_grab(winit::window::CursorGrabMode::Locked).is_ok() {
            window.set_cursor_visible(false);
            self.grabbed = true;
        }
        self.window = Some(window);
    }

    /// Android pasa a segundo plano: se suelta la superficie y se guarda el
    /// mundo, porque el sistema puede matar el proceso sin avisar.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        let _ = self.level.save();
        self.renderer = None;
        self.window = None;
        self.stick = (0.0, 0.0);
        self.stick_activo = false;
        self.salto_presionado = false;
        self.pulsando_romper = false;
        self.pulsando_colocar = false;
        self.toques.clear();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(window) = &self.window else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.config.width = size.width.max(1);
                    r.config.height = size.height.max(1);
                    r.surface.configure(&r.device, &r.config);
                }
            }
            WindowEvent::KeyboardInput {
                event: KeyEvent { logical_key, state, .. },
                ..
            } => {
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::Escape) {
                    event_loop.exit();
                    return;
                }
                // F2: guarda una captura en screenshots/, como el original. El
                // launcher la habilita por instancia con RD_F2_SHOTS.
                if state == ElementState::Pressed
                    && logical_key == Key::Named(NamedKey::F2)
                    && std::env::var_os("RD_F2_SHOTS").is_some()
                {
                    if let Some(r) = &mut self.renderer {
                        r.pedir_captura = true;
                    }
                    self.log("SCREENSHOT");
                    return;
                }
                // F3: muestra/oculta el contador de FPS (como el depurador del original)
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::F3) {
                    self.show_fps = !self.show_fps;
                    self.log(&format!("FPS OVERLAY {}", self.show_fps));
                    return;
                }
                // Original: Return guarda el mundo en level.dat.
                if state == ElementState::Pressed && logical_key == Key::Named(NamedKey::Enter) {
                    match self.level.save() {
                        Ok(()) => self.log("SAVE level.dat"),
                        Err(e) => {
                            eprintln!("RubyDung RS: no se pudo guardar level.dat: {e}");
                            self.log(&format!("SAVE ERROR {e}"));
                        }
                    }
                    return;
                }
                let name = match &logical_key {
                    Key::Character(c) => c.to_string(),
                    Key::Named(NamedKey::Space) => " ".to_string(),
                    Key::Named(NamedKey::ArrowUp) => "arrowup".to_string(),
                    Key::Named(NamedKey::ArrowDown) => "arrowdown".to_string(),
                    Key::Named(NamedKey::ArrowLeft) => "arrowleft".to_string(),
                    Key::Named(NamedKey::ArrowRight) => "arrowright".to_string(),
                    // La tecla Windows izquierda (219) solo salta en las rd.
                    Key::Named(NamedKey::Super) | Key::Named(NamedKey::Meta) => {
                        let version =
                            std::env::var("RUSTIUM_GAME_VERSION").unwrap_or_default();
                        if !meta_salta(&version) {
                            return;
                        }
                        " ".to_string()
                    }
                    _ => return,
                };
                match state {
                    ElementState::Pressed => {
                        if logical_key == Key::Named(NamedKey::Escape) {
                            event_loop.exit();
                            return;
                        }
                        if self.keys.insert(name.clone()) {
                            self.log(&format!("KEY DOWN {:?}", logical_key));
                        }
                    }
                    ElementState::Released => {
                        if self.keys.remove(&name) {
                            self.log(&format!("KEY UP {:?}", logical_key));
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if state == ElementState::Pressed {
                    if !self.grabbed {
                        if window
                            .set_cursor_grab(winit::window::CursorGrabMode::Locked)
                            .is_ok()
                        {
                            window.set_cursor_visible(false);
                            self.grabbed = true;
                        }
                        // El original ya tiene el raton capturado al arrancar: el
                        // primer clic tambien rompe/coloca, no solo agarra.
                    }
                    self.golpear(button);
                }
            }
            WindowEvent::Touch(t) => self.toque(&t),
            // Al perder el foco (alt-tab, clic en otra ventana) Windows no manda
            // el "soltar" de las teclas que estaban pulsadas: sin limpiarlas el
            // jugador seguia andando solo. Tambien se suelta el raton, que ya no
            // esta capturado; el siguiente clic lo vuelve a agarrar.
            WindowEvent::Focused(false) => {
                if !self.keys.is_empty() {
                    self.log("FOCUS LOST: se sueltan las teclas");
                }
                self.keys.clear();
                self.salto_presionado = false;
                self.romper_tactil = false;
                self.colocar_tactil = false;
                self.grabbed = false;
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: winit::event::DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if self.grabbed {
                self.log(&format!("MOUSE dx={:.1} dy={:.1}", delta.0, delta.1));
                self.player.turn(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    // Original: destroy() guarda el mundo al cerrar el juego.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Err(e) = self.level.save() {
            eprintln!("RubyDung RS: no se pudo guardar level.dat al salir: {e}");
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(1.0);
        self.last = now;

        let f_teclado: f32 = if self.keys.contains("w") || self.keys.contains("arrowup") { 1.0 } else { 0.0 }
            - if self.keys.contains("s") || self.keys.contains("arrowdown") { 1.0 } else { 0.0 };
        let s_teclado: f32 = if self.keys.contains("d") || self.keys.contains("arrowright") { 1.0 } else { 0.0 }
            - if self.keys.contains("a") || self.keys.contains("arrowleft") { 1.0 } else { 0.0 };
        // En Android no hay teclas: el stick se suma a lo que llegue del teclado.
        let f = (f_teclado + self.stick.1).clamp(-1.0, 1.0);
        let s = (s_teclado + self.stick.0).clamp(-1.0, 1.0);
        let jump = self.keys.contains(" ") || self.salto_tactil || self.salto_presionado;
        // El original simula a ritmo FIJO: Timer(60.0f) y en run() hace
        // "for (t = 0; t < timer.ticks; t++) tick();". Un tick por frame hacia que
        // a 450 fps la fisica fuera 7.5 veces mas rapida (el "speedhack").
        self.tick_acc += dt;
        let mut steps = (self.tick_acc * 60.0) as i32;
        if steps > 100 {
            steps = 100;
        }
        self.tick_acc -= steps as f32 / 60.0;
        let reset = self.keys.contains("r") || self.keys.contains("R");
        for _ in 0..steps {
            // El original comprueba la R en cada tick: mantenida teletransporta
            // sin parar, no solo al pulsarla.
            self.player.tick(&self.level, f, s, jump, reset);
        }
        // El salto tactil es de un solo tick.
        self.salto_tactil = false;
        self.frame += 1;
        // FPS: media sobre ventanas de medio segundo, para que no baile el numero
        self.fps_frames += 1;
        let elapsed = self.fps_t.elapsed();
        if elapsed.as_millis() >= 500 {
            self.fps = (self.fps_frames as f64 * 1000.0 / elapsed.as_millis() as f64).round() as u32;
            self.fps_frames = 0;
            self.fps_t = Instant::now();
            // Util para medir sin depender del overlay (el log dura el primer minuto)
            self.log(&format!("FPS {}", self.fps));
        }
        // Banco: se queda en la vista de aparicion (el mismo sitio y el mismo
        // angulo que el original) y publica una unica medida, para que los dos
        // numeros del launcher sean comparables.
        if let Some(b) = &mut self.bench {
            if !b.started {
                b.started = true;
                b.next = Instant::now() + std::time::Duration::from_millis(1000);
            } else if Instant::now() >= b.next {
                println!("BENCH step={} yaw={:.0} fps={}", 5 - b.left, self.player.y_rot, self.fps);
                b.left -= 1;
                if b.left == 0 {
                    println!("BENCH DONE");
                    std::process::exit(0);
                }
                b.next = Instant::now() + std::time::Duration::from_millis(700);
            }
        }
        if self.frame % 20 == 0 {
            self.log(&format!(
                "POS x={:.2} y={:.2} z={:.2} yRot={:.1} xRot={:.1} onGround={} keys={:?}",
                self.player.x, self.player.y, self.player.z, self.player.y_rot, self.player.x_rot, self.player.on_ground, self.keys
            ));
        }

        // Toques tactiles pendientes: derecho rompe, izquierdo coloca (igual que
        // el raton). Se aplican antes de calcular el resaltado para que la
        // seleccion salga ya con el bloque nuevo.
        if self.romper_tactil {
            self.romper_tactil = false;
            self.golpear(MouseButton::Right);
        }
        if self.colocar_tactil {
            self.colocar_tactil = false;
            self.golpear(MouseButton::Left);
        }

        self.player.careo_fijar();
        let a = (self.tick_acc * 60.0).clamp(0.0, 1.0);
        let (ex, ey, ez) = self.player.eye_pos_at(a);
        let hit = self.raycast([ex, ez, ey]);
        let yaw = self.player.y_rot.to_radians();
        let pitch = self.player.x_rot.to_radians();
        if let (Some(r), Some(w)) = (&mut self.renderer, &self.window) {
            let fps = if self.show_fps { Some(self.fps) } else { None };
            if self.botones_tactiles {
                let (w_px, h_px) = (r.config.width as f32, r.config.height as f32);
                r.tactil = Some(render::Tactil {
                    geom: render::tactil_geometria(w_px, h_px),
                    knob: self.dedo,
                    stick_activo: self.stick_activo,
                    salto: self.salto_presionado,
                    romper: self.pulsando_romper,
                    colocar: self.pulsando_colocar,
                    teclas: Vec::new(),
                    acciones: true,
                });
            } else {
                r.tactil = None;
            }
            // Cruz de mira solo en pantalla tactil: sin raton no hay otra forma
            // de ver a que bloque apuntan MINE y PLACE. En escritorio sigue
            // apagada, como en el original.
            r.mostrar_cruz = self.botones_tactiles;
            // RubyDung no inclina la camara al recibir dano: roll 0.
            // Captura secreta de la primera entrada al mundo: a los 90 frames de
            // empezar, si el mundo aun no tiene `screenshot.png` y no corre el
            // banco ni un arnes. El renderer la guarda sin aviso y sin pisar.
            if self.frame == 90
                && std::env::var_os("RD_BENCH").is_none()
                && std::env::var_os("RD_CAPTURA").is_none()
                && std::env::var_os("RD_SMOKE").is_none()
            {
                r.captura_mundo = true;
            }
            r.render([ex, ey, ez], yaw, pitch, 0.0, hit, fps, &[], &[], &[], &[]);
            w.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::meta_salta;

    #[test]
    fn la_tecla_windows_solo_salta_en_las_rd() {
        assert!(meta_salta("rd-132211"));
        assert!(meta_salta("rd-160052"));
        assert!(meta_salta("rd-20090515"));
        assert!(!meta_salta("0.30-s"));
        assert!(!meta_salta("c0.0.12a"));
        assert!(!meta_salta("0.24_SURVIVAL_TEST"));
    }
}
