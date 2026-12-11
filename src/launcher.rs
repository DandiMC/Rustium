//! Menu de arranque del telefono.
//!
//! Misma cara que el launcher de escritorio: fondo morado, tarjetas de cristal,
//! la portada real de cada build, el logo y las fuentes del launcher. La lista
//! tiene las 48 builds y un boton Jugar.
//!
//! El menu y el juego comparten el bucle de winit porque Android crea un solo
//! `EventLoop` por proceso: al pulsar Jugar se tira la ventana y la superficie
//! del menu y se arranca el `legacy::juego::App` en el mismo bucle.

use crate::versiones::{self, Build};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId};

/// Techo de frames del menu: no hace falta ir a 300 fps para una lista.
const MENU_FPS: f64 = 30.0;

// Paleta del launcher de escritorio (`src/bin/rustium.rs`, modulo `ui`).
const BG_TOP: egui::Color32 = egui::Color32::from_rgb(34, 16, 33);
const BG_BOTTOM: egui::Color32 = egui::Color32::from_rgb(9, 6, 12);
const RAIL: egui::Color32 = egui::Color32::from_rgb(21, 11, 22);
/// Cristal: blanco con poca alfa sobre el degradado.
const GLASS: egui::Color32 = egui::Color32::from_rgba_premultiplied(16, 16, 16, 16);
const GLASS_HI: egui::Color32 = egui::Color32::from_rgba_premultiplied(30, 30, 30, 30);
const EDGE: egui::Color32 = egui::Color32::from_rgba_premultiplied(26, 26, 26, 26);
const MUTED: egui::Color32 = egui::Color32::from_rgb(158, 144, 162);
const MAGENTA: egui::Color32 = egui::Color32::from_rgb(255, 61, 146);
const GREEN: egui::Color32 = egui::Color32::from_rgb(120, 220, 160);
const AMBER: egui::Color32 = egui::Color32::from_rgb(240, 192, 102);
const BLUE: egui::Color32 = egui::Color32::from_rgb(186, 168, 255);
const TEXT: egui::Color32 = egui::Color32::from_rgb(245, 238, 244);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(66, 27, 52);
/// Radio unico de tarjetas y paneles.
const RADIO: u8 = 16;
/// A partir de este ancho el menu pone la ficha a la izquierda y la lista a la
/// derecha, como la ventana del PC.
const DOS_PANELES: f32 = 620.0;

fn familia(nombre: &str) -> egui::FontFamily {
    egui::FontFamily::Name(Arc::from(nombre))
}

fn display(alto: f32) -> egui::FontId {
    egui::FontId::new(alto, familia("display"))
}

fn pixel(alto: f32) -> egui::FontId {
    egui::FontId::new(alto, familia("pixel"))
}

enum Estado {
    Menu,
    Juego(Box<crate::legacy::Juego>),
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    egui: egui::Context,
    estado_egui: egui_winit::State,
    pintor: egui_wgpu::Renderer,
}

pub struct Launcher {
    gpu: Option<Gpu>,
    estado: Estado,
    raiz_jars: String,
    seleccion: usize,
    /// Jar presente en la carpeta para cada build, en el orden de `BUILDS`.
    jars: Vec<bool>,
    /// Mensaje de la ultima comprobacion de carpeta.
    aviso: String,
    /// Cuando se reviso la carpeta por ultima vez (el pie enseña los segundos).
    ultimo_escaneo: std::time::Instant,
    /// Al abrir con una build recordada, la lista baja hasta ella una vez.
    scroll_a_seleccion: bool,
    /// Panel de informacion: cuentas, carpeta, builds que faltan y el nombre.
    info_abierto: bool,
    /// Nombre del jugador, guardado en config.txt.
    nombre: String,
    /// Sensibilidad tactil (grados por pixel), guardada como `sens=`.
    sens: f32,
    /// Texto del buscador de builds (no se guarda).
    filtro: String,
    /// Donde quedo el boton Escanear: RD_MENU_CLICK lo pulsa para probarlo.
    rect_escanear: Option<egui::Rect>,
    ultimo_frame: std::time::Instant,
    frames: u32,
    /// Fuentes, colores y texturas: se preparan una vez, no en cada frame.
    estilo: bool,
    texturas: HashMap<&'static str, egui::TextureHandle>,
    logo: Option<egui::TextureHandle>,
    /// RD_ABRIR=<id>: arranca esa build sola. Es el arnes que comprueba el
    /// cambio de ventana sin hacer clic (no puede haber clics en una captura).
    auto: Option<&'static Build>,
    /// Cuanta gente esta jugando ahora, segun el contador del proyecto.
    online: Option<u64>,
    online_rx: Option<std::sync::mpsc::Receiver<Option<u64>>>,
    online_t: std::time::Instant,
}

impl Launcher {
    pub fn nuevo() -> Self {
        let raiz = raiz_por_defecto();
        let recordada = leer_build();
        let mut l = Launcher {
            gpu: None,
            estado: Estado::Menu,
            raiz_jars: raiz.to_string_lossy().to_string(),
            // La ultima build elegida se recuerda en config.txt.
            seleccion: recordada.unwrap_or_else(primera_disponible),
            jars: Vec::new(),
            aviso: String::new(),
            ultimo_escaneo: std::time::Instant::now(),
            scroll_a_seleccion: recordada.is_some(),
            info_abierto: std::env::var_os("RD_MENU_INFO").is_some(),
            nombre: leer_nombre(),
            sens: leer_sens(),
            filtro: String::new(),
            rect_escanear: None,
            ultimo_frame: std::time::Instant::now(),
            frames: 0,
            estilo: false,
            texturas: HashMap::new(),
            logo: None,
            auto: std::env::var("RD_ABRIR")
                .ok()
                .and_then(|id| versiones::BUILDS.iter().find(|b| b.id == id.trim())),
            online: None,
            online_rx: None,
            online_t: std::time::Instant::now() - std::time::Duration::from_secs(60),
        };
        // El juego corre en el mismo proceso: la sensibilidad guardada llega
        // por entorno a los dos motores tactiles.
        std::env::set_var("RD_SENS_TACTIL", format!("{:.2}", l.sens));
        l.escanear();
        l.contar_jugadores();
        l
    }

    /// Pregunta cuanta gente hay conectada, sin bloquear el menu: la respuesta
    /// llega por canal y se recoge en `recoger_jugadores`.
    fn contar_jugadores(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.online_rx = Some(rx);
        self.online_t = std::time::Instant::now();
        std::thread::spawn(move || {
            let _ = tx.send(crate::online::jugadores_online());
        });
    }

    fn recoger_jugadores(&mut self) {
        if let Some(rx) = self.online_rx.take() {
            match rx.try_recv() {
                Ok(n) => self.online = n,
                Err(std::sync::mpsc::TryRecvError::Empty) => self.online_rx = Some(rx),
                Err(_) => {}
            }
        }
        // Un minuto entre consultas: el contador no cambia por segundos.
        if self.online_rx.is_none() && self.online_t.elapsed().as_secs() >= 60 {
            self.contar_jugadores();
        }
    }

    fn escanear(&mut self) {
        let raiz = PathBuf::from(&self.raiz_jars);
        self.jars = versiones::BUILDS
            .iter()
            .map(|b| versiones::ruta_jar(&raiz, b.id).is_file())
            .collect();
        let n = self.jars.iter().filter(|v| **v).count();
        self.ultimo_escaneo = std::time::Instant::now();
        eprintln!("menu: carpeta revisada, {n} jars");
        self.aviso = if raiz.is_dir() {
            format!("{n} builds con jar en {}", raiz.display())
        } else {
            format!("La carpeta no existe: {}", raiz.display())
        };
    }

    /// Crea ventana, superficie y el pintor de egui.
    fn crear_gpu(&mut self, event_loop: &ActiveEventLoop) {
        // RD_MENU_SIZE=WxH: probar el menu en el PC con el tamano del telefono.
        let tamano = std::env::var("RD_MENU_SIZE")
            .ok()
            .and_then(|v| {
                let (w, h) = v.split_once('x')?;
                Some(winit::dpi::PhysicalSize::new(
                    w.trim().parse().ok()?,
                    h.trim().parse().ok()?,
                ))
            })
            .unwrap_or(winit::dpi::PhysicalSize::new(720, 480));
        let window = match event_loop.create_window(
            Window::default_attributes()
                .with_title("Rustium")
                .with_inner_size(tamano),
        ) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("no se pudo crear la ventana del menu: {e}");
                event_loop.exit();
                return;
            }
        };
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = match instance.create_surface(window.clone()) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("sin superficie para el menu: {e}");
                event_loop.exit();
                return;
            }
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }));
        let adapter = match adapter {
            Ok(a) => a,
            Err(e) => {
                eprintln!("sin adaptador de video para el menu: {e}");
                event_loop.exit();
                return;
            }
        };
        // Mismo limite que el juego: Android con GLES solo da 16 KB de uniform
        // buffer por binding.
        let mut limits = wgpu::Limits::default();
        limits.max_uniform_buffer_binding_size = limits
            .max_uniform_buffer_binding_size
            .min(adapter.limits().max_uniform_buffer_binding_size);
        let pedido = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("menu"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        });
        let (device, queue) = match pollster::block_on(pedido) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("sin dispositivo de video para el menu: {e}");
                event_loop.exit();
                return;
            }
        };
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            // COPY_SRC deja RD_MENU_SHOT copiar el frame a un PNG de prueba.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let egui = egui::Context::default();
        egui.set_visuals(egui::Visuals::dark());
        // Las fuentes se ponen antes del primer frame: egui no acepta textos con
        // una familia que aun no esta dada de alta.
        self.preparar_estilo(&egui);
        let estado_egui = egui_winit::State::new(
            egui.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let pintor = egui_wgpu::Renderer::new(&device, format, None, 1, false);
        self.gpu = Some(Gpu {
            window,
            surface,
            device,
            queue,
            config,
            egui,
            estado_egui,
            pintor,
        });
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    /// Tira la ventana y el pintor del menu y arranca la build elegida en este
    /// mismo bucle.
    fn arrancar(&mut self, event_loop: &ActiveEventLoop, build: &'static Build) {
        self.gpu = None;
        std::env::set_var("RD_MC", &self.raiz_jars);
        // Cada build guarda su level.dat en su propia carpeta. Los ids de bloque
        // cambian entre versiones: cargar el mundo de otra dejaba el terreno
        // lleno de piedra, porque cada numero pintaba otro bloque.
        if let Some(dir) = std::env::var_os("RD_ANDROID_FILES").map(PathBuf::from) {
            let mundo = dir.join("mundos").join(build.id);
            if std::fs::create_dir_all(&mundo).is_ok() && std::env::set_current_dir(&mundo).is_ok()
            {
                eprintln!("mundo: {}", mundo.display());
            }
        }
        if !self.nombre.trim().is_empty() {
            std::env::set_var("RD_NOMBRE", self.nombre.trim());
        }
        let app = crate::legacy::Juego::preparar(build.id);
        self.estado = Estado::Juego(Box::new(app));
        if let Estado::Juego(app) = &mut self.estado {
            app.resumed(event_loop);
        }
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mut gpu) = self.gpu.take() else { return };
        let ahora = std::time::Instant::now();
        if ahora.duration_since(self.ultimo_frame).as_secs_f64() < 1.0 / MENU_FPS {
            gpu.window.request_redraw();
            self.gpu = Some(gpu);
            return;
        }
        self.ultimo_frame = ahora;

        let mut entrada = gpu.estado_egui.take_egui_input(&gpu.window);
        // RD_MENU_CLICK=escanear: pulsa el boton desde el codigo para probarlo
        // sin raton (la captura sola no puede hacer clic).
        // egui necesita un frame para mover el puntero y otro para el clic, asi
        // que la prueba va en tres frames seguidos.
        let probar_clic = std::env::var_os("RD_MENU_CLICK").is_some();
        if probar_clic {
            if let Some(rect) = self.rect_escanear {
                let c = rect.center();
                match self.frames {
                    3 => entrada.events.push(egui::Event::PointerMoved(c)),
                    4 => entrada.events.push(egui::Event::PointerButton {
                        pos: c,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::default(),
                    }),
                    5 => entrada.events.push(egui::Event::PointerButton {
                        pos: c,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::default(),
                    }),
                    _ => {}
                }
            }
        }
        self.recoger_jugadores();
        let mut jugar: Option<&'static Build> = None;
        let mut escanear = false;
        let salida = gpu.egui.run(entrada, |ctx| {
            self.menu(ctx, &mut jugar, &mut escanear);
        });
        gpu.estado_egui
            .handle_platform_output(&gpu.window, salida.platform_output);
        // Antes de la captura: RD_MENU_CLICK pulsa Escanear y su aviso sale ya
        // en el mismo frame.
        if escanear {
            self.escanear();
            escanear = false;
        }
        let triangulos = gpu
            .egui
            .tessellate(salida.shapes, salida.pixels_per_point);
        let tam = gpu.window.inner_size();
        let descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [tam.width.max(1), tam.height.max(1)],
            pixels_per_point: salida.pixels_per_point,
        };
        for (id, delta) in &salida.textures_delta.set {
            gpu.pintor
                .update_texture(&gpu.device, &gpu.queue, *id, delta);
        }
        // Sin esto, las texturas que egui suelta (cada cambio de fuente o de
        // imagen) se quedan en la GPU para siempre.
        for id in &salida.textures_delta.free {
            gpu.pintor.free_texture(id);
        }
        let frame = match gpu.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                self.gpu = Some(gpu);
                return;
            }
            Err(e) => {
                eprintln!("menu: {e}");
                self.gpu = Some(gpu);
                return;
            }
        };
        let vista = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        // RD_MENU_SHOT: copia el frame a un PNG y cierra. Es el unico modo de
        // mirar el menu sin copiar la app al telefono.
        self.frames += 1;
        // egui asienta paneles y tamanos en el segundo frame: la captura espera
        // al tercero para no guardar el primer boceto.
        let captura = if self.frames >= if probar_clic { 7 } else { 3 } {
            std::env::var_os("RD_MENU_SHOT")
        } else {
            None
        };
        let mut copia = None;
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("menu") });
        gpu.pintor.update_buffers(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &triangulos,
            &descriptor,
        );
        {
            let mut pase = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &vista,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.06,
                            b: 0.09,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            gpu.pintor
                .render(&mut pase.forget_lifetime(), &triangulos, &descriptor);
        }
        if let Some(ruta) = &captura {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let fila = ((w * 4 + 255) / 256) * 256;
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("captura"),
                size: (fila * h) as u64,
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
                        bytes_per_row: Some(fila),
                        rows_per_image: Some(h),
                    },
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            copia = Some((buffer, fila, std::path::PathBuf::from(ruta)));
        }
        gpu.queue.submit(Some(encoder.finish()));
        frame.present();
        if let Some((buffer, fila, ruta)) = copia {
            let (w, h) = (gpu.config.width, gpu.config.height);
            let slice = buffer.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            let _ = gpu.device.poll(wgpu::PollType::Wait);
            let _ = rx.recv();
            let datos = slice.get_mapped_range();
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                let ini = (y * fila) as usize;
                for x in 0..w {
                    let p = ini + (x * 4) as usize;
                    // La superficie es Bgra8Unorm (sin sRGB).
                    rgba.extend_from_slice(&[datos[p + 2], datos[p + 1], datos[p], 255]);
                }
            }
            drop(datos);
            buffer.unmap();
            if let Ok(archivo) = std::fs::File::create(&ruta) {
                let mut enc = png::Encoder::new(
                    std::io::BufWriter::new(archivo),
                    w,
                    h,
                );
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                if let Ok(mut writer) = enc.write_header() {
                    let _ = writer.write_image_data(&rgba);
                }
            }
            eprintln!("menu guardado en {}", ruta.display());
            self.gpu = Some(gpu);
            event_loop.exit();
            return;
        }
        for id in &salida.textures_delta.free {
            gpu.pintor.free_texture(id);
        }
        gpu.window.request_redraw();
        self.gpu = Some(gpu);
        if escanear {
            self.escanear();
        }
        if jugar.is_none() && self.frames >= 3 {
            if let Some(b) = self.auto.take() {
                jugar = Some(b);
            }
        }
        if let Some(b) = jugar {
            if !b.disponible {
                self.aviso = format!("{} no entra en el APK", b.id);
                return;
            }
            self.arrancar(event_loop, b);
        }
    }

    // ------------------------------------------------------------- Interfaz

    /// Fuentes, colores y estilos una sola vez.
    fn preparar_estilo(&mut self, ctx: &egui::Context) {
        if self.estilo {
            return;
        }
        self.estilo = true;
        let mut fuentes = egui::FontDefinitions::default();
        fuentes.font_data.insert(
            "cuerpo".to_owned(),
            Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/VarelaRound-Regular.ttf"
            ))),
        );
        fuentes.font_data.insert(
            "titulo".to_owned(),
            Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/LilitaOne-Regular.ttf"
            ))),
        );
        fuentes.font_data.insert(
            "cuadro".to_owned(),
            Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/PressStart2P-Regular.ttf"
            ))),
        );
        if let Some(familia) = fuentes.families.get_mut(&egui::FontFamily::Proportional) {
            familia.insert(0, "cuerpo".to_owned());
        }
        fuentes.families.insert(
            familia("display"),
            vec!["titulo".to_owned(), "cuerpo".to_owned()],
        );
        fuentes.families.insert(
            familia("pixel"),
            vec!["cuadro".to_owned(), "cuerpo".to_owned()],
        );
        ctx.set_fonts(fuentes);

        let mut v = egui::Visuals::dark();
        v.override_text_color = Some(TEXT);
        v.panel_fill = egui::Color32::TRANSPARENT;
        v.window_fill = BG_TOP;
        v.extreme_bg_color = egui::Color32::from_rgb(12, 7, 15);
        v.faint_bg_color = egui::Color32::from_white_alpha(6);
        v.selection.bg_fill = SELECTED;
        v.selection.stroke = egui::Stroke::new(1.0_f32, MAGENTA);
        // La barra de titulo de las ventanas de egui usa este color: sin fijarlo
        // quedaba un gris claro que no es de la paleta.
        v.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 16, 30);
        v.widgets.noninteractive.weak_bg_fill = egui::Color32::from_rgb(32, 16, 30);
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, EDGE);
        v.window_stroke = egui::Stroke::new(1.0, EDGE);
        v.widgets.inactive.weak_bg_fill = GLASS;
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
        v.widgets.hovered.weak_bg_fill = GLASS_HI;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, MAGENTA);
        v.widgets.active.weak_bg_fill = SELECTED;
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0, MAGENTA);
        for estado in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            estado.corner_radius = egui::CornerRadius::same(12);
        }
        ctx.set_visuals(v);
    }

    /// Portada de una build, decodificada la primera vez y guardada en egui.
    fn textura(&mut self, ctx: &egui::Context, id: &'static str) -> Option<egui::TextureHandle> {
        if let Some(tex) = self.texturas.get(id) {
            return Some(tex.clone());
        }
        let (_, bytes) = crate::portadas::portada(id)?;
        let imagen = imagen_png(bytes)?;
        let tex = ctx.load_texture(id, imagen, egui::TextureOptions::LINEAR);
        self.texturas.insert(id, tex.clone());
        Some(tex)
    }

    fn textura_logo(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if let Some(tex) = &self.logo {
            return tex.clone();
        }
        let imagen = imagen_png(include_bytes!("../assets/logo_256.png"))
            .unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![MAGENTA]));
        let tex = ctx.load_texture("logo", imagen, egui::TextureOptions::LINEAR);
        self.logo = Some(tex.clone());
        tex
    }

    fn menu(&mut self, ctx: &egui::Context, jugar: &mut Option<&'static Build>, escanear: &mut bool) {
        fondo(ctx);

        let jars = self.jars.clone();
        let aviso = self.aviso.clone();
        let cuantos = jars.iter().filter(|v| **v).count();
        let logo = self.textura_logo(ctx);
        let mut seleccion = self.seleccion;
        let mut filtro = self.filtro.clone();
        let build = &versiones::BUILDS[seleccion];

        egui::TopBottomPanel::top("cabecera")
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(14, 12))
                    .fill(egui::Color32::TRANSPARENT),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Image::new(&logo)
                            .fit_to_exact_size(egui::vec2(38.0, 38.0))
                            .corner_radius(10),
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("RUSTIUM").font(display(28.0)).color(TEXT));
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(9.0)
                                .color(MUTED),
                        );
                        if let Some(n) = self.online {
                            ui.label(
                                egui::RichText::new(match n {
                                    1 => "1 jugando ahora".to_string(),
                                    n => format!("{n} jugando ahora"),
                                })
                                .size(9.0)
                                .color(GREEN),
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Todo lo que antes iba en la cabecera (48 builds, jars)
                        // vive aqui, para no llenar la pantalla.
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("i").font(display(20.0)).color(TEXT),
                                )
                                .fill(GLASS)
                                .stroke(egui::Stroke::new(1.0, EDGE))
                                .corner_radius(10)
                                .min_size(egui::vec2(38.0, 38.0)),
                            )
                            .clicked()
                        {
                            self.info_abierto = !self.info_abierto;
                        }
                    });
                });
            });

        // Android pinta la barra de gestos encima de la app: el pie deja sitio
        // para que los botones no queden debajo.
        let abajo = if cfg!(target_os = "android") { 26 } else { 10 };
        egui::TopBottomPanel::bottom("pie")
            .frame(
                egui::Frame::NONE
                    .fill(RAIL)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 10,
                        bottom: abajo,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let puede = build.disponible;
                        let boton = egui::Button::new(
                            egui::RichText::new(if puede { "JUGAR" } else { "NO DISPONIBLE" })
                                .font(display(22.0))
                                .color(if puede { egui::Color32::WHITE } else { MUTED }),
                        )
                        .fill(if puede { MAGENTA } else { GLASS })
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(14)
                        .min_size(egui::vec2(150.0, 52.0));
                        if ui.add_enabled(puede, boton).clicked() {
                            *jugar = Some(build);
                        }
                        let respuesta = ui.add(
                            egui::Button::new(egui::RichText::new("↻  Escanear").size(14.0))
                                .fill(GLASS)
                                .stroke(egui::Stroke::new(1.0, EDGE))
                                .corner_radius(12)
                                .min_size(egui::vec2(0.0, 52.0)),
                        );
                        self.rect_escanear = Some(respuesta.rect);
                        if respuesta.clicked() {
                            *escanear = true;
                        }
                    });
                });
                let segundos = self.ultimo_escaneo.elapsed().as_secs();
                let hace = if segundos < 60 {
                    format!("hace {segundos} s")
                } else if segundos < 3600 {
                    format!("hace {} min", segundos / 60)
                } else {
                    format!("hace {} h", segundos / 3600)
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{aviso} · {hace}"))
                            .size(10.5)
                            .color(MUTED),
                    )
                    .truncate(),
                );
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(14, 4))
                    .fill(egui::Color32::TRANSPARENT),
            )
            .show(ctx, |ui| {
                // Con 48 builds, un buscador ahorra mucho desplazamiento.
                ui.horizontal(|ui| {
                    let ancho = ui.available_width();
                    let busqueda = ui.add(
                        egui::TextEdit::singleline(&mut filtro)
                            .hint_text("Buscar build")
                            .desired_width(ancho - 44.0),
                    );
                    // Enter elige la primera build que coincide.
                    if busqueda.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Some(p) = versiones::BUILDS
                            .iter()
                            .position(|b| coincide(b.id, &filtro))
                        {
                            seleccion = p;
                        }
                    }
                    // Un dedo necesita un boton mas grande que un small_button.
                    if !filtro.is_empty()
                        && ui
                            .add(
                                egui::Button::new(egui::RichText::new("✕").size(14.0))
                                    .fill(GLASS)
                                    .stroke(egui::Stroke::new(1.0, EDGE))
                                    .min_size(egui::vec2(34.0, 34.0)),
                            )
                            .clicked()
                    {
                        filtro.clear();
                    }
                });
                ui.add_space(6.0);
                let ancho = ui.available_width();
                if ancho >= DOS_PANELES {
                    // Como el PC: ficha a la izquierda, lista a la derecha.
                    ui.horizontal_top(|ui| {
                        let alto = ui.available_height();
                        let izq = ancho * 0.42;
                        ui.allocate_ui_with_layout(
                            egui::vec2(izq, alto),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(izq - 12.0);
                                self.ficha(ui, &versiones::BUILDS[seleccion], jars[seleccion]);
                            },
                        );
                        ui.add_space(12.0);
                        // Menos el margen derecho del panel: si no, la tarjeta
                        // se sale por el borde de la pantalla.
                        let der = (ui.available_width() - 6.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(der, alto),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(der);
                                self.lista(ui, &jars, &mut seleccion, &filtro);
                            },
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            self.ficha(ui, &versiones::BUILDS[seleccion], jars[seleccion]);
                            ui.add_space(10.0);
                            self.lista(ui, &jars, &mut seleccion, &filtro);
                        });
                }
            });

        if self.info_abierto {
            let mut abierto = true;
            let mut nombre = self.nombre.clone();
            let mut sens = self.sens;
            let raiz = self.raiz_jars.clone();
            let faltan: Vec<&'static str> = versiones::BUILDS
                .iter()
                .filter(|b| !b.disponible)
                .map(|b| b.id)
                .collect();
            egui::Window::new(egui::RichText::new("Información").font(display(22.0)))
                .open(&mut abierto)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_max_width(300.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} builds en total",
                            versiones::BUILDS.len()
                        ))
                        .size(13.0),
                    );
                    let (texto, color) = if cuantos > 0 {
                        (format!("{cuantos} builds con jar"), GREEN)
                    } else {
                        ("La carpeta no tiene jars".to_owned(), AMBER)
                    };
                    ui.label(egui::RichText::new(texto).size(13.0).color(color));
                    ui.add(
                        egui::Label::new(egui::RichText::new(&raiz).size(10.5).color(MUTED))
                            .truncate(),
                    );
                    if !faltan.is_empty() {
                        ui.add_space(6.0);
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} builds no entran en el APK",
                                faltan.len()
                            ))
                            .size(12.0),
                        );
                        for id in &faltan {
                            ui.label(egui::RichText::new(*id).font(display(15.0)).color(MUTED));
                        }
                        ui.label(
                            egui::RichText::new("Usan otro motor: este port no los tiene.")
                                .size(10.5)
                                .color(MUTED),
                        );
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(egui::RichText::new("Nombre del jugador").size(12.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut nombre)
                            .hint_text("Jugador"),
                    );
                    ui.label(
                        egui::RichText::new("Se guarda en config.txt y sale en la lista con Tab.")
                            .size(10.5)
                            .color(MUTED),
                    );
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(egui::RichText::new("Sensibilidad táctil").size(12.0));
                    ui.add(
                        egui::Slider::new(&mut sens, 0.2..=1.5)
                            .fixed_decimals(2)
                            .show_value(true),
                    );
                    ui.label(
                        egui::RichText::new("Giro de la cámara por dedo. Menos es más lento.")
                            .size(10.5)
                            .color(MUTED),
                    );
                });
            if nombre != self.nombre {
                self.nombre = nombre;
                guardar_nombre(&self.nombre);
            }
            if (sens - self.sens).abs() > 0.001 {
                self.sens = sens;
                guardar_clave("sens", &format!("{sens:.2}"));
                std::env::set_var("RD_SENS_TACTIL", format!("{sens:.2}"));
            }
            self.info_abierto = abierto;
        }

        self.filtro = filtro;
        if seleccion != self.seleccion {
            self.seleccion = seleccion;
            guardar_clave("build", versiones::BUILDS[seleccion].id);
        }
    }

    /// Ficha grande de la build elegida: portada, nombre, etiquetas y estado.
    fn ficha(&mut self, ui: &mut egui::Ui, build: &'static Build, jar: bool) {
        // rd-131655 no tiene jar propio: si esta el de rd-132211, usa ese.
        let prestado = versiones::jar_prestado(build.id)
            .filter(|id| {
                versiones::ruta_jar(std::path::Path::new(&self.raiz_jars), *id).is_file()
            });
        egui::Frame::NONE
            .fill(GLASS)
            .stroke(egui::Stroke::new(1.0, EDGE))
            .corner_radius(RADIO)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let ancho = ui.available_width();
                let alto_total = ui.available_height();
                // La portada deja sitio al nombre y a las etiquetas: en apaisado
                // la pantalla es baja y hay que encogerla.
                let tope = (alto_total - 132.0).max(72.0);
                if let Some(tex) = self.textura(ui.ctx(), build.id) {
                    let alto = (ancho * 9.0 / 16.0).min(tope).clamp(72.0, 240.0);
                    ui.add(
                        egui::Image::new(&tex)
                            .fit_to_exact_size(egui::vec2(ancho, alto))
                            .corner_radius(10),
                    );
                }
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(egui::RichText::new(build.id).font(display(26.0)).color(TEXT))
                        .truncate(),
                );
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if build.recon {
                        chip(ui, "RECONSTRUIDA", AMBER);
                    }
                    if build.beta {
                        chip(ui, "BETA", BLUE);
                    }
                    if !build.disponible {
                        chip(ui, "NO ENTRA EN EL APK", MUTED);
                    } else if jar {
                        chip(ui, "TEXTURAS DEL JAR", GREEN);
                    } else if let Some(id) = prestado {
                        chip(ui, &format!("TEXTURAS {}", id.trim_start_matches("rd-")), BLUE);
                    } else {
                        chip(ui, "TEXTURAS DE RESERVA", AMBER);
                    }
                });
                // En apaisado la pantalla es baja: la ficha se queda en portada,
                // nombre y etiquetas, sin el parrafo de estado.
                if alto_total < 380.0 {
                    return;
                }
                ui.add_space(6.0);
                let texto = if !build.disponible {
                    "Su motor no esta en la biblioteca: elige otra build.".to_owned()
                } else if jar {
                    "El jar esta en la carpeta: usa sus texturas y sonidos.".to_owned()
                } else if let Some(id) = prestado {
                    format!("No tiene jar propio: usa las texturas de {id}.")
                } else {
                    "No hay jar en la carpeta: el juego usa texturas de reserva.".to_owned()
                };
                ui.label(egui::RichText::new(texto).size(12.0).color(MUTED));
            });
    }

    /// Lista de las 48 builds, con miniatura, etiquetas y estado del jar.
    fn lista(&mut self, ui: &mut egui::Ui, jars: &[bool], seleccion: &mut usize, filtro: &str) {
        let raiz = self.raiz_jars.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut visibles = 0usize;
                for (i, build) in versiones::BUILDS.iter().enumerate() {
                    if !coincide(build.id, filtro) {
                        continue;
                    }
                    visibles += 1;
                    let elegida = *seleccion == i;
                    let jar = jars.get(i).copied().unwrap_or(false);
                    let marco = egui::Frame::NONE
                        .fill(if elegida { SELECTED } else { GLASS })
                        .stroke(egui::Stroke::new(
                            if elegida { 1.5 } else { 1.0 },
                            if elegida { MAGENTA } else { EDGE },
                        ))
                        .corner_radius(13)
                        .inner_margin(egui::Margin::symmetric(9, 8));
                    let respuesta = marco
                        .show(ui, |ui| {
                            // La fila ocupa todo el ancho del panel, aunque su
                            // contenido sea corto (en apaisado quedaba dentada).
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                if let Some(tex) = self.textura(ui.ctx(), build.id) {
                                    ui.add(
                                        egui::Image::new(&tex)
                                            .fit_to_exact_size(egui::vec2(76.0, 43.0))
                                            .corner_radius(7),
                                    );
                                }
                                ui.add_space(9.0);
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(build.id)
                                                .font(display(18.0))
                                                .color(if build.disponible { TEXT } else { MUTED }),
                                        )
                                        .truncate(),
                                    );
                                    ui.add_space(2.0);
                                    ui.horizontal(|ui| {
                                        if build.recon {
                                            chip(ui, "REC", AMBER);
                                        }
                                        if build.beta {
                                            chip(ui, "BETA", BLUE);
                                        }
                                        let (texto, color) = if !build.disponible {
                                            ("NO EN EL APK", MUTED)
                                        } else if jar {
                                            ("JAR", GREEN)
                                        } else if let Some(id) = versiones::jar_prestado(build.id)
                                            .filter(|id| {
                                                versiones::ruta_jar(
                                                    std::path::Path::new(&raiz),
                                                    *id,
                                                )
                                                .is_file()
                                            })
                                        {
                                            // Sin jar propio: el texto lleva el id del que presta.
                                            (id.trim_start_matches("rd-"), BLUE)
                                        } else {
                                            ("RESERVA", AMBER)
                                        };
                                        chip(ui, texto, color);
                                    });
                                });
                            });
                        })
                        .response;
                    let clic = respuesta.interact(egui::Sense::click());
                    if clic.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if clic.clicked() {
                        *seleccion = i;
                    }
                    if elegida && self.scroll_a_seleccion {
                        // Primera pasada: deja a la vista la build recordada.
                        clic.scroll_to_me(Some(egui::Align::Center));
                        self.scroll_a_seleccion = false;
                    }
                    ui.add_space(6.0);
                }
                if visibles == 0 {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Ninguna build coincide.")
                            .size(12.0)
                            .color(MUTED),
                    );
                }
            });
    }
}

/// Degradado del fondo y un halo magenta, como la ventana del PC.
fn fondo(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let mut malla = egui::Mesh::default();
    for (pos, color) in [
        (rect.left_top(), BG_TOP),
        (rect.right_top(), egui::Color32::from_rgb(46, 18, 40)),
        (rect.right_bottom(), BG_BOTTOM),
        (rect.left_bottom(), BG_BOTTOM),
    ] {
        malla.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    malla.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    let pintor = ctx.layer_painter(egui::LayerId::background());
    pintor.add(egui::Shape::mesh(malla));
    pintor.circle_filled(
        egui::pos2(rect.right() * 0.88, rect.top() + 40.0),
        rect.width().max(rect.height()) * 0.42,
        egui::Color32::from_rgba_unmultiplied(255, 61, 146, 9),
    );
}

/// Etiqueta pequena de estado, con la fuente de pixel del launcher.
fn chip(ui: &mut egui::Ui, texto: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(egui::Color32::from_white_alpha(10))
        .stroke(egui::Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(texto).font(pixel(7.0)).color(color));
        });
}

/// PNG a imagen de egui (RGBA8). Las portadas son RGB; el logo lleva alfa.
fn imagen_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut decodificador = png::Decoder::new(bytes);
    decodificador.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut lector = decodificador.read_info().ok()?;
    let mut datos = vec![0; lector.output_buffer_size()];
    let info = lector.next_frame(&mut datos).ok()?;
    let (ancho, alto) = (info.width as usize, info.height as usize);
    let mut rgba = vec![0u8; ancho * alto * 4];
    match info.color_type {
        png::ColorType::Rgba => rgba.copy_from_slice(&datos[..ancho * alto * 4]),
        png::ColorType::Rgb => {
            for i in 0..ancho * alto {
                rgba[i * 4..i * 4 + 3].copy_from_slice(&datos[i * 3..i * 3 + 3]);
                rgba[i * 4 + 3] = 255;
            }
        }
        png::ColorType::Grayscale => {
            for i in 0..ancho * alto {
                let v = datos[i];
                rgba[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for i in 0..ancho * alto {
                let v = datos[i * 2];
                rgba[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, datos[i * 2 + 1]]);
            }
        }
        png::ColorType::Indexed => return None,
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [ancho, alto],
        &rgba,
    ))
}

/// config.txt guarda el nombre del jugador. En Android el directorio de
/// trabajo es de solo lectura: el archivo va junto a los jars, en la carpeta
/// de datos de la app. En escritorio sigue en el directorio de trabajo.
fn ruta_config() -> PathBuf {
    if let Ok(v) = std::env::var("RD_ANDROID_FILES") {
        return PathBuf::from(v).join("config.txt");
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("config.txt")
}

fn leer_nombre() -> String {
    std::fs::read_to_string(ruta_config())
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("nombre=").map(|v| v.trim().to_string()))
        })
        .unwrap_or_default()
}

/// Escribe `nombre=` sin tocar las demas lineas del archivo.
fn guardar_nombre(nombre: &str) {
    guardar_clave("nombre", nombre);
}

/// Sensibilidad tactil guardada como `sens=` (0.05..2.0). Sin linea, 0.5:
/// mas baja que los 0.8 que traia antes el motor.
fn leer_sens() -> f32 {
    std::fs::read_to_string(ruta_config())
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("sens=").map(|v| v.trim().to_string()))
        })
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v.clamp(0.05, 2.0))
        .unwrap_or(0.5)
}

/// Ultima build elegida en el menu, guardada como `build=<id>`.
fn leer_build() -> Option<usize> {
    build_del_texto(&std::fs::read_to_string(ruta_config()).ok()?)
}

/// La fila pasa el buscador: sin texto, todas; con texto, el id contiene el
/// texto sin mirar mayusculas.
fn coincide(id: &str, filtro: &str) -> bool {
    let f = filtro.trim().to_lowercase();
    f.is_empty() || id.to_lowercase().contains(&f)
}

/// Id de build dentro del config (`build=<id>`), si esta en la lista.
fn build_del_texto(texto: &str) -> Option<usize> {
    let id = texto
        .lines()
        .find_map(|l| l.strip_prefix("build=").map(|v| v.trim().to_string()))?;
    versiones::BUILDS.iter().position(|b| b.id == id)
}

/// Escribe `clave=valor` sin tocar las demas lineas del archivo.
fn guardar_clave(clave: &str, valor: &str) {
    let ruta = ruta_config();
    let mut lineas: Vec<String> = std::fs::read_to_string(&ruta)
        .map(|t| t.lines().map(|l| l.to_string()).collect())
        .unwrap_or_default();
    lineas.retain(|l| !l.starts_with(&format!("{clave}=")));
    lineas.push(format!("{clave}={}", valor.trim()));
    let _ = std::fs::write(&ruta, lineas.join("\n") + "\n");
}

fn raiz_por_defecto() -> PathBuf {
    // Android pasa la carpeta de archivos de la app en RD_ANDROID_FILES.
    if let Ok(v) = std::env::var("RD_ANDROID_FILES") {
        return PathBuf::from(v).join("jars");
    }
    if let Ok(v) = std::env::var("RD_MC") {
        return PathBuf::from(v);
    }
    if let Ok(a) = std::env::var("APPDATA") {
        return PathBuf::from(a).join(".minecraft");
    }
    PathBuf::from(".minecraft")
}

fn primera_disponible() -> usize {
    versiones::BUILDS
        .iter()
        .position(|b| b.disponible)
        .unwrap_or(0)
}

impl ApplicationHandler for Launcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self.estado, Estado::Menu) && self.gpu.is_none() {
            self.crear_gpu(event_loop);
        } else if let Estado::Juego(app) = &mut self.estado {
            app.resumed(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Estado::Juego(app) = &mut self.estado {
            app.window_event(event_loop, id, event);
            return;
        }
        let Some(gpu) = &mut self.gpu else { return };
        // egui primero: se queda con los clics que caen en un boton.
        let respuesta = gpu.estado_egui.on_window_event(&gpu.window, &event);
        if respuesta.consumed {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                gpu.config.width = size.width.max(1);
                gpu.config.height = size.height.max(1);
                gpu.surface.configure(&gpu.device, &gpu.config);
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::Touch(_)
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::ModifiersChanged(_) => gpu.window.request_redraw(),
            _ => {}
        }
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: winit::event::DeviceId, event: DeviceEvent) {
        if let Estado::Juego(app) = &mut self.estado {
            app.device_event(event_loop, id, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Estado::Juego(app) = &mut self.estado {
            app.about_to_wait(event_loop);
        } else if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}

/// Arranca el menu. Android le pasa el bucle con su `AndroidApp`; escritorio lo
/// crea vacio (lo usa `src/bin/menu_movil.rs` para mirar el menu sin telefono).
pub fn run(event_loop: winit::event_loop::EventLoop<()>) {
    let mut app = Launcher::nuevo();
    let _ = event_loop.run_app(&mut app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_config_recuerda_la_build() {
        let id = "c0.0.23a";
        let texto = format!("nombre=Ana\nbuild={id}\n");
        let esperado = versiones::BUILDS.iter().position(|b| b.id == id);
        assert_eq!(build_del_texto(&texto), esperado);
        assert_eq!(build_del_texto("nombre=Ana\n"), None);
        assert_eq!(build_del_texto("build=no-existe\n"), None);
    }

    #[test]
    fn el_buscador_ignora_mayusculas_y_acepta_vacio() {
        assert!(coincide("c0.0.23a", ""));
        assert!(coincide("c0.0.23a", "   "));
        assert!(coincide("c0.0.23a", "23A"));
        assert!(coincide("0.25_SURVIVAL_TEST", "survival"));
        assert!(!coincide("c0.0.23a", "rd-"));
    }
}
