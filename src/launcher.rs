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

/// Orientacion de `ActivityInfo` que usa el port: el juego del jar solo tiene
/// sentido en horizontal (se pide al arrancar; el menu vive en vertical).
#[cfg(target_os = "android")]
const ORIENTACION_HORIZONTAL: i32 = 0;

/// Pide a la Activity una orientacion concreta desde Rust.
///
/// La Activity acepta las dos (el menu de arranque es un launcher de telefono y
/// se lee en vertical), pero el juego del jar solo tiene sentido en horizontal:
/// su GUI mide siempre 240 unidades de alto con el ancho que salga del lienzo.
/// Winit reexporta `android-activity`, no la API de Java, asi que se llama al
/// metodo de la Activity por JNI con el `JavaVM` y el `jobject` que expone.
#[cfg(target_os = "android")]
fn pedir_orientacion(event_loop: &ActiveEventLoop, cual: i32) {
    use winit::platform::android::ActiveEventLoopExtAndroid;
    let app = event_loop.android_app();
    // SAFETY: winit garantiza que ambos punteros son validos mientras el
    // EventLoop viva, y esto corre en el hilo de la UI de Android.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        eprintln!("orientacion: sin JavaVM");
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        eprintln!("orientacion: no pude entrar al hilo de Java");
        return;
    };
    let actividad =
        unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    if let Err(e) = env.call_method(
        actividad,
        "setRequestedOrientation",
        "(I)V",
        &[jni::objects::JValue::Int(cual)],
    ) {
        eprintln!("orientacion: {e}");
    }
}

/// Oculta las barras de navegacion y estado (modo inmersivo) para que el boton
/// III/Recents de Android no quede encima de los controles del juego al pulsar
/// Jump. En Android 11+ usa WindowInsetsController; antes, los flags clasicos.
#[cfg(target_os = "android")]
fn ocultar_barras_sistema(event_loop: &ActiveEventLoop) {
    use winit::platform::android::ActiveEventLoopExtAndroid;
    let app = event_loop.android_app();
    // SAFETY: winit garantiza que ambos punteros son validos mientras el
    // EventLoop viva, y esto corre en el hilo de la UI de Android.
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let actividad =
        unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    let res = (|| -> jni::errors::Result<()> {
        use jni::objects::JValue;
        let ventana = env.call_method(
            &actividad,
            "getWindow",
            "()Landroid/view/Window;",
            &[],
        )?.l()?;
        let sdk_clase = env.find_class("android/os/Build$VERSION")?;
        let sdk = env
            .get_static_field(sdk_clase, "SDK_INT", "I")?
            .i()
            .unwrap_or(0);
        if sdk >= 30 {
            let control = env.call_method(
                &ventana,
                "getInsetsController",
                "()Landroid/view/WindowInsetsController;",
                &[],
            )?.l()?;
            let tipos = env.find_class("android/view/WindowInsets$Type")?;
            let mascara = env.call_static_method(tipos, "systemBars", "()I", &[])?.i()?;
            // 2 = BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE.
            env.call_method(
                &control,
                "setSystemBarsBehavior",
                "(I)V",
                &[JValue::Int(2)],
            )?;
            env.call_method(&control, "hide", "(I)V", &[JValue::Int(mascara)])?;
        } else {
            let vista = env.call_method(
                &ventana,
                "getDecorView",
                "()Landroid/view/View;",
                &[],
            )?.l()?;
            // FULLSCREEN | HIDE_NAVIGATION | LAYOUT_STABLE |
            // LAYOUT_HIDE_NAVIGATION | LAYOUT_FULLSCREEN | IMMERSIVE_STICKY.
            let flags: i32 = 0x4 | 0x2 | 0x100 | 0x200 | 0x400 | 0x1000;
            env.call_method(
                &vista,
                "setSystemUiVisibility",
                "(I)V",
                &[JValue::Int(flags)],
            )?;
        }
        Ok(())
    })();
    if let Err(e) = res {
        eprintln!("barras del sistema: {e}");
    }
}

/// Abre el selector de archivos de Android (SAF) mediante RustiumActivity.
/// Llama al metodo de instancia sobre el jobject de la Activity: FindClass no
/// ve las clases de la app desde el hilo nativo de winit. Devuelve el error
/// para que el menu lo ensene si no hay selector.
#[cfg(target_os = "android")]
fn abrir_selector_jar(event_loop: &ActiveEventLoop) -> Result<(), String> {
    use winit::platform::android::ActiveEventLoopExtAndroid;
    let app = event_loop.android_app();
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) }
        .map_err(|e| format!("sin JavaVM: {e}"))?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|e| format!("hilo Java: {e}"))?;
    let actividad =
        unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
    match env.call_method(&actividad, "elegirJar", "()V", &[]) {
        Ok(_) => Ok(()),
        Err(e) => {
            // Sin limpiar la excepcion pendiente, el siguiente uso de JNI en
            // este hilo aborta el proceso.
            let _ = env.exception_clear();
            Err(format!("selector de archivos: {e}"))
        }
    }
}

#[cfg(not(target_os = "android"))]
fn abrir_selector_jar(_event_loop: &ActiveEventLoop) -> Result<(), String> {
    Err("el selector de archivos solo esta en Android".to_string())
}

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

/// Secciones del launcher movil, como las pestanas del launcher de escritorio.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seccion {
    Jugar,
    Mundos,
    Instancias,
    Capturas,
    Ajustes,
}

struct CapturaMovil {
    ruta: PathBuf,
    build: String,
    nombre: String,
    when: Option<std::time::SystemTime>,
    size: u64,
}

struct MundoMovil {
    id: String,
    #[allow(dead_code)]
    dir: PathBuf,
    level: Option<u64>,
    when: Option<std::time::SystemTime>,
}

/// Una instancia del telefono: un nombre, una build y su carpeta de mundo.
/// El id es el nombre de la carpeta dentro de `mundos/`; una instancia por
/// defecto usa el id de la build para conservar los mundos ya guardados.
#[derive(Clone)]
struct InstanciaMovil {
    id: String,
    nombre: String,
    build: String,
}

/// Un servidor guardado en `servers.txt`, igual que en el launcher de PC.
#[derive(Clone, Debug, PartialEq)]
struct ServidorMovil {
    nombre: String,
    host: String,
    puerto: u16,
}

/// Estado del perfil publico en Supabase (usuarios de Rustium Mobile).
enum EstadoPerfil {
    Cargando,
    Registrado(crate::online::Perfil),
    Error(String),
}

/// Jar elegido con el selector de Android y copiado a la carpeta privada.
#[derive(Clone)]
struct JarElegido {
    ruta: PathBuf,
    nombre: String,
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
    /// Build cuyo icono lleva la ventana del menu ahora mismo.
    icono_build: String,
    /// Jar presente en la carpeta para cada build, en el orden de `BUILDS`.
    jars: Vec<bool>,
    /// Jar elegido con el selector de Android (carpeta privada).
    jar_elegido: Option<JarElegido>,
    /// Sello (mtime, tamano) del ultimo jar elegido comprobado.
    jar_elegido_sello: Option<(u64, u64)>,
    /// Ultima comprobacion periodica del archivo copiado por RustiumActivity.
    ultimo_jar_check: std::time::Instant,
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
    /// Escala de la interfaz tactil (controles y barra rapida), `gui=`.
    escala_gui: f32,
    /// Instancias con nombre y la elegida ahora mismo.
    instancias: Vec<InstanciaMovil>,
    instancia_sel: usize,
    /// Formulario de instancia nueva.
    nueva_nombre: String,
    nueva_build: usize,
    /// Instancia marcada para borrar: el segundo toque confirma.
    borrar_instancia: Option<String>,
    /// Perfil publico en la base de datos del telefono.
    perfil: EstadoPerfil,
    perfil_rx: Option<std::sync::mpsc::Receiver<Result<crate::online::Perfil, String>>>,
    /// Texto del buscador de builds (no se guarda).
    filtro: String,
    /// Donde quedo el boton Escanear: RD_MENU_CLICK lo pulsa para probarlo.
    rect_escanear: Option<egui::Rect>,
    /// Pestana abierta (Jugar, Mundos, Capturas, Ajustes).
    seccion: Seccion,
    /// Modo de red para la partida: "" un jugador, "host" o "join".
    red_modo: String,
    red_ip: String,
    red_puerto: String,
    /// Categoria de Mundos: 0 = Solo jugador, 1 = Multijugador (como PC).
    mundos_cat: u8,
    /// Servidores guardados (servers.txt) y aviso del ultimo guardado.
    servidores: Vec<ServidorMovil>,
    srv_msg: Option<(String, bool)>,
    /// Capturas y mundos encontrados en la carpeta de datos.
    capturas: Vec<CapturaMovil>,
    tex_capturas: HashMap<String, egui::TextureHandle>,
    captura_abierta: Option<usize>,
    mundos: Vec<MundoMovil>,
    ultimo_frame: std::time::Instant,
    frames: u32,
    /// Fuentes, colores y texturas: se preparan una vez, no en cada frame.
    estilo: bool,
    /// Teclas que se inyectan a egui fuera de egui-winit (el retroceso del
    /// teclado blando de Android, que egui-winit descarta). Se vacian en el
    /// siguiente frame.
    teclas_egui: Vec<egui::Event>,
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
        // Red guardada: modo, IP y puerto, como en PC. La config vieja con
        // `red_ip=host:puerto` se separa al leer.
        let red_modo = leer_clave("red").unwrap_or_default();
        let mut red_ip = leer_clave("red_ip").unwrap_or_default();
        let mut red_puerto = leer_clave("red_puerto").unwrap_or_default();
        if red_puerto.is_empty() && red_ip.contains(':') {
            let partir = red_ip.rsplit_once(':').and_then(|(h, p)| {
                if !h.trim().is_empty() && p.parse::<u16>().ok().is_some_and(|p| p >= 1) {
                    Some((h.trim().to_string(), p.to_string()))
                } else {
                    None
                }
            });
            if let Some((h, p)) = partir {
                red_ip = h;
                red_puerto = p;
            }
        }
        let mut l = Launcher {
            gpu: None,
            estado: Estado::Menu,
            raiz_jars: raiz.to_string_lossy().to_string(),
            // La ultima build elegida se recuerda en config.txt.
            seleccion: recordada.unwrap_or_else(primera_disponible),
            icono_build: String::new(),
            jars: Vec::new(),
            jar_elegido: None,
            jar_elegido_sello: None,
            ultimo_jar_check: std::time::Instant::now() - std::time::Duration::from_secs(5),
            aviso: String::new(),
            ultimo_escaneo: std::time::Instant::now(),
            scroll_a_seleccion: recordada.is_some(),
            info_abierto: std::env::var_os("RD_MENU_INFO").is_some(),
            nombre: leer_nombre(),
            sens: leer_sens(),
            escala_gui: leer_escala(),
            instancias: Vec::new(),
            instancia_sel: 0,
            nueva_nombre: String::new(),
            nueva_build: recordada.unwrap_or_else(primera_disponible),
            borrar_instancia: None,
            perfil: EstadoPerfil::Cargando,
            perfil_rx: None,
            filtro: String::new(),
            rect_escanear: None,
            seccion: match std::env::var("RD_MENU_TAB").ok().as_deref() {
                Some("mundos") => Seccion::Mundos,
                Some("instancias") => Seccion::Instancias,
                Some("capturas") => Seccion::Capturas,
                Some("ajustes") => Seccion::Ajustes,
                _ => Seccion::Jugar,
            },
            red_modo,
            red_ip,
            red_puerto,
            mundos_cat: match std::env::var("RD_MENU_CAT").ok().as_deref() {
                Some("multi") | Some("multijugador") | Some("1") => 1,
                _ => 0,
            },
            servidores: cargar_servers_movil(),
            srv_msg: None,
            capturas: Vec::new(),
            tex_capturas: HashMap::new(),
            captura_abierta: None,
            mundos: Vec::new(),
            ultimo_frame: std::time::Instant::now(),
            frames: 0,
            estilo: false,
            teclas_egui: Vec::new(),
            texturas: HashMap::new(),
            logo: None,
            auto: std::env::var("RD_ABRIR")
                .ok()
                .and_then(|id| versiones::BUILDS.iter().find(|b| b.id == id.trim())),
            online: None,
            online_rx: None,
            online_t: std::time::Instant::now() - std::time::Duration::from_secs(60),
        };
        // El juego corre en el mismo proceso: la sensibilidad y la escala de
        // interfaz guardadas llegan por entorno a los motores tactiles.
        std::env::set_var("RD_SENS_TACTIL", format!("{:.2}", l.sens));
        std::env::set_var("RD_GUI_ESCALA", format!("{:.2}", l.escala_gui));
        l.escanear();
        l.escanear_mundos();
        l.escanear_capturas();
        l.cargar_instancias(recordada);
        // RD_SIN_PERFIL: el arnes de capturas del PC no llama a Supabase (no
        // crea ids ni perfiles de prueba en la base de datos).
        if std::env::var_os("RD_SIN_PERFIL").is_none() {
            l.iniciar_perfil();
            l.contar_jugadores();
        }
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
        if std::env::var_os("RD_SIN_PERFIL").is_some() {
            return;
        }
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

    // ------------------------------------------------------------- Perfil

    /// Consulta (y registra si hace falta) el perfil publico al abrir el menu.
    fn iniciar_perfil(&mut self) {
        let nombre = self.nombre.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.perfil_rx = Some(rx);
        self.perfil = EstadoPerfil::Cargando;
        std::thread::spawn(move || {
            let _ = tx.send(crate::online::iniciar_perfil(&nombre));
        });
    }

    /// Guarda el nombre actual en el perfil publico (boton de Ajustes).
    fn registrar_perfil(&mut self) {
        if self.perfil_rx.is_some() {
            return;
        }
        let nombre = self.nombre.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.perfil_rx = Some(rx);
        self.perfil = EstadoPerfil::Cargando;
        std::thread::spawn(move || {
            let _ = tx.send(crate::online::registrar_perfil(&nombre));
        });
    }

    fn recoger_perfil(&mut self) {
        let Some(rx) = &self.perfil_rx else { return };
        match rx.try_recv() {
            Ok(Ok(p)) => {
                self.perfil = EstadoPerfil::Registrado(p);
                self.perfil_rx = None;
            }
            Ok(Err(e)) => {
                self.perfil = EstadoPerfil::Error(e);
                self.perfil_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => {
                self.perfil = EstadoPerfil::Error("offline".to_string());
                self.perfil_rx = None;
            }
        }
    }

    // --------------------------------------------------------- Instancias

    fn build_pos(&self, id: &str) -> Option<usize> {
        versiones::BUILDS.iter().position(|b| b.id == id)
    }

    /// Lee `instances.txt` o, si no existe, arma una instancia por cada mundo
    /// ya guardado con el id de su build. Las instancias no borran mundos.
    fn cargar_instancias(&mut self, recordada: Option<usize>) {
        let mut lista = leer_instancias();
        if lista.is_empty() {
            let base = base_mundos();
            let mut ids: Vec<String> = Vec::new();
            if let Ok(entradas) = std::fs::read_dir(&base) {
                for e in entradas.flatten() {
                    let dir = e.path();
                    if !dir.is_dir() || !dir.join("level.dat").is_file() {
                        continue;
                    }
                    if let Some(id) = e.file_name().to_str() {
                        ids.push(id.to_string());
                    }
                }
            }
            ids.sort();
            for id in ids {
                if let Some(b) = versiones::BUILDS.iter().find(|b| b.id == id) {
                    lista.push(InstanciaMovil {
                        id,
                        nombre: b.id.to_string(),
                        build: b.id.to_string(),
                    });
                } else if let Some(bid) = build_de_mundo(&id) {
                    lista.push(InstanciaMovil {
                        nombre: id.clone(),
                        id,
                        build: bid,
                    });
                }
            }
        }
        // La build recordada en config siempre tiene su instancia por defecto.
        if let Some(pos) = recordada {
            if let Some(b) = versiones::BUILDS.get(pos) {
                if !lista.iter().any(|i| i.id == b.id) {
                    lista.push(InstanciaMovil {
                        id: b.id.to_string(),
                        nombre: b.id.to_string(),
                        build: b.id.to_string(),
                    });
                }
            }
        }
        if lista.is_empty() {
            let pos = recordada.unwrap_or_else(primera_disponible);
            let b = versiones::BUILDS.get(pos).unwrap_or(&versiones::BUILDS[0]);
            lista.push(InstanciaMovil {
                id: b.id.to_string(),
                nombre: b.id.to_string(),
                build: b.id.to_string(),
            });
        }
        self.instancias = lista;
        let guardada = leer_clave("instancia");
        let pref = recordada
            .and_then(|i| versiones::BUILDS.get(i))
            .map(|b| b.id.to_string());
        let idx = guardada
            .as_deref()
            .and_then(|id| self.instancias.iter().position(|i| i.id == id))
            .or_else(|| {
                pref.as_deref()
                    .and_then(|id| self.instancias.iter().position(|i| i.id == id))
            })
            .unwrap_or(0);
        self.instancia_sel = idx;
        let build = self.instancias[idx].build.clone();
        if let Some(pos) = self.build_pos(&build) {
            self.seleccion = pos;
            self.nueva_build = pos;
        }
    }

    fn elegir_instancia(&mut self, idx: usize) {
        let Some(inst) = self.instancias.get(idx).cloned() else { return };
        self.instancia_sel = idx;
        if let Some(pos) = self.build_pos(&inst.build) {
            self.seleccion = pos;
            if leer_clave("build").as_deref() != Some(inst.build.as_str()) {
                guardar_clave("build", &inst.build);
            }
        }
        if leer_clave("instancia").as_deref() != Some(inst.id.as_str()) {
            guardar_clave("instancia", &inst.id);
        }
    }

    /// Elige una build desde la pestana Jugar: usa su instancia por defecto (o
    /// la primera de esa build) y, si no hay ninguna, crea la de por defecto.
    fn cambiar_build(&mut self, pos: usize) {
        if pos >= versiones::BUILDS.len() {
            return;
        }
        self.seleccion = pos;
        let bid = versiones::BUILDS[pos].id.to_string();
        if leer_clave("build").as_deref() != Some(bid.as_str()) {
            guardar_clave("build", &bid);
        }
        if versiones::BUILDS[pos].disponible {
            self.asegurar_instancia_build(&bid);
        }
    }

    fn asegurar_instancia_build(&mut self, build_id: &str) -> usize {
        if let Some(idx) = self.instancias.iter().position(|i| i.id == build_id) {
            self.elegir_instancia(idx);
            return idx;
        }
        if let Some(idx) = self.instancias.iter().position(|i| i.build == build_id) {
            self.elegir_instancia(idx);
            return idx;
        }
        self.instancias.push(InstanciaMovil {
            id: build_id.to_string(),
            nombre: build_id.to_string(),
            build: build_id.to_string(),
        });
        let idx = self.instancias.len() - 1;
        self.elegir_instancia(idx);
        guardar_instancias(&self.instancias);
        idx
    }

    /// Primer id libre para una instancia nueva: no pisa ninguna instancia ni
    /// carpeta de mundo existente.
    fn id_instancia_libre(&self, build_id: &str) -> String {
        let base = base_mundos();
        let libre = |cand: &str| {
            !self.instancias.iter().any(|i| i.id == cand) && !base.join(cand).exists()
        };
        if libre(build_id) {
            return build_id.to_string();
        }
        for n in 2..10_000u32 {
            let cand = format!("{build_id}-{n}");
            if libre(&cand) {
                return cand;
            }
        }
        format!("{build_id}-local")
    }

    /// Abre un mundo de la pestana Mundos con su instancia (la crea si el
    /// mundo venia de antes de las instancias).
    fn abrir_mundo_movil(&mut self, world_id: &str) {
        if let Some(idx) = self.instancias.iter().position(|i| i.id == world_id) {
            self.elegir_instancia(idx);
            self.seccion = Seccion::Jugar;
            return;
        }
        let Some(build) = build_de_mundo(world_id) else {
            self.aviso = format!("No se sabe que build usa el mundo {world_id}");
            return;
        };
        if !versiones::BUILDS
            .iter()
            .any(|b| b.id == build && b.disponible)
        {
            self.aviso = format!("{build} no entra en el APK");
            return;
        }
        let nombre = limpiar_nombre_instancia(world_id);
        self.instancias.push(InstanciaMovil {
            id: world_id.to_string(),
            nombre: if nombre.is_empty() { build.clone() } else { nombre },
            build,
        });
        guardar_instancias(&self.instancias);
        let idx = self.instancias.len() - 1;
        self.elegir_instancia(idx);
        self.seccion = Seccion::Jugar;
        self.escanear_mundos();
    }

    /// Borra la instancia de la lista sin tocar su carpeta de mundo.
    fn borrar_instancia_confirmada(&mut self, id: &str) {
        let Some(idx) = self.instancias.iter().position(|i| i.id == id) else {
            return;
        };
        let era_activa = idx == self.instancia_sel;
        let nombre = self.instancias[idx].nombre.clone();
        self.instancias.remove(idx);
        if self.instancias.is_empty() {
            let pos = self.seleccion.min(versiones::BUILDS.len() - 1);
            let b = &versiones::BUILDS[pos];
            self.instancias.push(InstanciaMovil {
                id: b.id.to_string(),
                nombre: b.id.to_string(),
                build: b.id.to_string(),
            });
        }
        if idx < self.instancia_sel {
            self.instancia_sel -= 1;
        }
        if era_activa || self.instancia_sel >= self.instancias.len() {
            let pos = self.instancia_sel.min(self.instancias.len() - 1);
            guardar_instancias(&self.instancias);
            self.elegir_instancia(pos);
        } else {
            guardar_instancias(&self.instancias);
        }
        self.aviso = format!("Instancia borrada: {nombre} (su mundo se conserva)");
        self.escanear_mundos();
    }

    /// Carpeta privada donde RustiumActivity deja el jar elegido.
    fn dir_jar_elegido() -> Option<PathBuf> {
        std::env::var_os("RD_ANDROID_PRIVADO")
            .map(PathBuf::from)
            .map(|d| d.join("jar_elegido"))
    }

    /// Lee el jar que copio el selector de Android. Solo recalcula cuando
    /// cambia el archivo o el nombre. Un jar sin terrain.png 256x256 se
    /// rechaza con un aviso y no tapa a los jars de RD_ANDROID_FILES/jars.
    fn revisar_jar_elegido(&mut self) {
        let Some(dir) = Self::dir_jar_elegido() else {
            return;
        };
        let ruta = dir.join("elegido.jar");
        let meta = dir.join("elegido.txt");
        let (Ok(rm), Ok(mm)) = (std::fs::metadata(&ruta), std::fs::metadata(&meta)) else {
            if self.jar_elegido.is_some() {
                self.jar_elegido = None;
            }
            return;
        };
        let sello = |m: &std::fs::Metadata| {
            m.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0)
        };
        let s = (sello(&rm), mm.len());
        if self.jar_elegido_sello == Some(s) && self.jar_elegido.is_some() {
            return;
        }
        let nombre = std::fs::read_to_string(&meta)
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "jar elegido".to_string());
        let valido = crate::render::cargar_atlas_de_ruta(&ruta.to_string_lossy())
            .map(|(w, h, _)| w == 256 && h == 256)
            .unwrap_or(false);
        self.jar_elegido_sello = Some(s);
        if valido {
            self.jar_elegido = Some(JarElegido {
                ruta,
                nombre: nombre.clone(),
            });
            self.aviso = format!("Jar elegido: {nombre} (texturas activas)");
        } else {
            self.jar_elegido = None;
            self.aviso = format!(
                "El archivo elegido no sirve (debe ser .jar o .zip con terrain.png): {nombre}"
            );
        }
    }

    fn quitar_jar_elegido(&mut self) {
        if let Some(dir) = Self::dir_jar_elegido() {
            let _ = std::fs::remove_file(dir.join("elegido.jar"));
            let _ = std::fs::remove_file(dir.join("elegido.txt"));
        }
        self.jar_elegido = None;
        self.jar_elegido_sello = None;
        self.aviso = "Jar elegido quitado: se usan los jars de la carpeta".to_string();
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
        self.revisar_jar_elegido();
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
        let icono_build = self
            .instancias
            .get(self.instancia_sel)
            .map(|i| i.build.clone())
            .or_else(|| versiones::BUILDS.get(self.seleccion).map(|b| b.id.to_string()))
            .unwrap_or_else(|| versiones::BUILDS[0].id.to_string());
        let window = match event_loop.create_window(
            Window::default_attributes()
                .with_title("Rustium")
                .with_window_icon(crate::render::icono_version(&icono_build))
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
        // una familia que aun no esta dada de alta. Cada llamada crea un
        // egui::Context nuevo, asi que el estilo se aplica siempre.
        self.estilo = false;
        self.preparar_estilo(&egui);
        let estado_egui = egui_winit::State::new(
            egui.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            Some(device.limits().max_texture_dimension_2d as usize),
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
        self.icono_build = icono_build;
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    /// Tira la ventana y el pintor del menu y arranca la build elegida en este
    /// mismo bucle.
    fn arrancar(&mut self, event_loop: &ActiveEventLoop, build: &'static Build, instancia_id: &str) {
        // El menu vive en vertical; el juego del jar necesita horizontal. Se
        // pide antes de montar la ventana para que el primer frame ya salga
        // apaisado (Android gira la Activity y winit avisa con un resize).
        #[cfg(target_os = "android")]
        pedir_orientacion(event_loop, ORIENTACION_HORIZONTAL);
        #[cfg(target_os = "android")]
        ocultar_barras_sistema(event_loop);
        self.gpu = None;
        std::env::set_var("RD_MC", &self.raiz_jars);
        // El jar elegido con el selector de Android manda para las texturas:
        // render lo lee como RD_ATLAS antes que el jar de la carpeta.
        match &self.jar_elegido {
            Some(j) => std::env::set_var("RD_ATLAS", &j.ruta),
            None => std::env::remove_var("RD_ATLAS"),
        }
        std::env::set_var("RD_GUI_ESCALA", format!("{:.2}", self.escala_gui));
        // Cada instancia guarda su level.dat en su propia carpeta. El id de la
        // carpeta es el de la instancia, no siempre el de la build: las
        // instancias nuevas van en `mundos/<id>` para no pisar otros mundos.
        if let Some(dir) = std::env::var_os("RD_ANDROID_FILES").map(PathBuf::from) {
            let mundo = dir.join("mundos").join(instancia_id);
            if std::fs::create_dir_all(&mundo).is_ok() && std::env::set_current_dir(&mundo).is_ok()
            {
                eprintln!("mundo: {}", mundo.display());
            }
        }
        if !self.nombre.trim().is_empty() {
            std::env::set_var("RD_NOMBRE", self.nombre.trim());
        }
        // Red elegida en Mundos > Multijugador: se pasa al motor por entorno
        // igual que en escritorio (RD_RED=host|join, RD_RED_IP). Al unirse,
        // IP y puerto viajan juntos como `host:puerto`, como en PC.
        match self.red_modo.as_str() {
            "host" => {
                std::env::set_var("RD_RED", "host");
                std::env::remove_var("RD_RED_IP");
            }
            "join" => {
                std::env::set_var("RD_RED", "join");
                let destino = parse_destino_movil(&self.red_ip, &self.red_puerto)
                    .map(|(h, p)| format!("{h}:{p}"))
                    .unwrap_or_else(|_| self.red_ip.trim().to_string());
                if destino.is_empty() {
                    std::env::remove_var("RD_RED_IP");
                } else {
                    std::env::set_var("RD_RED_IP", destino);
                }
            }
            _ => {
                std::env::remove_var("RD_RED");
                std::env::remove_var("RD_RED_IP");
            }
        }
        // La skin activa de la carpeta `skins` de la app viaja al juego igual
        // que en escritorio. Sin skin guardada se limpia RD_SKIN para que el
        // motor use la textura determinista por id.
        match ruta_skin_propia() {
            Some(ruta) => std::env::set_var("RD_SKIN", ruta),
            None => std::env::remove_var("RD_SKIN"),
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
        if self.ultimo_jar_check.elapsed().as_millis() >= 300 {
            self.ultimo_jar_check = std::time::Instant::now();
            self.revisar_jar_elegido();
        }
        let build_icono = self
            .instancias
            .get(self.instancia_sel)
            .map(|i| i.build.clone())
            .or_else(|| versiones::BUILDS.get(self.seleccion).map(|b| b.id.to_string()));
        if let Some(id) = build_icono {
            if self.icono_build != id {
                gpu.window
                    .set_window_icon(crate::render::icono_version(&id));
                self.icono_build = id;
            }
        }
        let ahora = std::time::Instant::now();
        if ahora.duration_since(self.ultimo_frame).as_secs_f64() < 1.0 / MENU_FPS {
            gpu.window.request_redraw();
            self.gpu = Some(gpu);
            return;
        }
        self.ultimo_frame = ahora;

        let mut entrada = gpu.estado_egui.take_egui_input(&gpu.window);
        if !self.teclas_egui.is_empty() {
            entrada.events.append(&mut self.teclas_egui);
        }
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
        self.recoger_perfil();
        let mut jugar: Option<usize> = None;
        let mut escanear = false;
        let salida = gpu.egui.run(entrada, |ctx| {
            self.menu(event_loop, ctx, &mut jugar, &mut escanear);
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
                if b.disponible {
                    let idx = self.asegurar_instancia_build(b.id);
                    jugar = Some(idx);
                } else {
                    self.aviso = format!("{} no entra en el APK", b.id);
                }
            }
        }
        if let Some(idx) = jugar {
            let Some(inst) = self.instancias.get(idx).cloned() else {
                return;
            };
            let Some(b) = versiones::BUILDS.iter().find(|b| b.id == inst.build) else {
                self.aviso = format!("Build desconocida: {}", inst.build);
                return;
            };
            if !b.disponible {
                self.aviso = format!("{} no entra en el APK", b.id);
                return;
            }
            self.elegir_instancia(idx);
            self.arrancar(event_loop, b, &inst.id);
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

    /// Textura de una captura del telefono, cargada una vez por ruta.
    fn textura_captura(
        &mut self,
        ctx: &egui::Context,
        ruta: &std::path::Path,
    ) -> Option<egui::TextureHandle> {
        let clave = ruta.to_string_lossy().to_string();
        if let Some(tex) = self.tex_capturas.get(&clave) {
            return Some(tex.clone());
        }
        let bytes = std::fs::read(ruta).ok()?;
        let imagen = imagen_png(&bytes)?;
        let tex = ctx.load_texture(clave.clone(), imagen, egui::TextureOptions::LINEAR);
        self.tex_capturas.insert(clave, tex.clone());
        Some(tex)
    }

    /// Relee las carpetas de mundos y capturas de la app.
    fn escanear_mundos(&mut self) {
        self.mundos = escanear_mundos_en(&base_mundos());
    }

    fn escanear_capturas(&mut self) {
        self.capturas = escanear_capturas_en(&base_mundos());
    }

    /// Mundos: dos categorias como en PC. Solo jugador lista los mundos
    /// guardados (una tarjeta por build con level.dat); Multijugador lleva los
    /// modos de servidor y los servidores guardados.
    fn seccion_mundos(&mut self, ui: &mut egui::Ui) {
        let base = base_mundos();
        let n = self.mundos.len();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Mundos")
                    .font(display(22.0))
                    .color(TEXT),
            );
            chip(
                ui,
                &format!("{n}"),
                if n > 0 { GREEN } else { MUTED },
            );
        });
        ui.label(
            egui::RichText::new(format!("Carpeta: {}", base.display()))
                .size(10.0)
                .color(MUTED),
        );
        ui.add_space(8.0);
        // Categorias: Solo jugador / Multijugador, como en el launcher de PC.
        let mut nueva_cat: Option<u8> = None;
        ui.horizontal(|ui| {
            let sep = 6.0;
            let w = ((ui.available_width() - sep) / 2.0).max(90.0);
            ui.spacing_mut().item_spacing.x = sep;
            for (id, label) in [(0u8, "Solo jugador"), (1u8, "Multijugador")] {
                let sel = self.mundos_cat == id;
                let b = egui::Button::new(
                    egui::RichText::new(label)
                        .font(display(15.0))
                        .color(if sel { egui::Color32::WHITE } else { TEXT }),
                )
                .fill(if sel { MAGENTA } else { GLASS })
                .stroke(egui::Stroke::new(1.0, if sel { MAGENTA } else { EDGE }))
                .corner_radius(11)
                .min_size(egui::vec2(w, 40.0));
                if ui.add(b).clicked() && !sel {
                    nueva_cat = Some(id);
                }
            }
        });
        if let Some(c) = nueva_cat {
            self.mundos_cat = c;
            self.srv_msg = None;
        }
        ui.add_space(8.0);
        if self.mundos_cat == 1 {
            self.seccion_multijugador(ui);
            return;
        }
        if self.mundos.is_empty() {
            card_aviso(
                ui,
                "Todavía no hay mundos guardados. Pulsa Jugar para crear uno.",
            );
            return;
        }
        let mut abrir_mundo: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut abrir = false;
                for m in &self.mundos {
                    let marco = egui::Frame::NONE
                        .fill(GLASS)
                        .stroke(egui::Stroke::new(1.0, EDGE))
                        .corner_radius(13)
                        .inner_margin(egui::Margin::symmetric(12, 10));
                    let resp = marco
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&m.id)
                                            .font(display(19.0))
                                            .color(TEXT),
                                    );
                                    let info = match (m.level, m.when) {
                                        (Some(tam), Some(w)) => format!(
                                            "{} · {}",
                                            tamano_txt(tam),
                                            hace_tiempo(w)
                                        ),
                                        (Some(tam), None) => tamano_txt(tam),
                                        (None, Some(w)) => hace_tiempo(w),
                                        (None, None) => "level.dat".to_owned(),
                                    };
                                    ui.label(
                                        egui::RichText::new(info).size(11.0).color(MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("Abrir")
                                                        .font(display(14.0))
                                                        .color(egui::Color32::WHITE),
                                                )
                                                .fill(MAGENTA)
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(10)
                                                .min_size(egui::vec2(74.0, 38.0)),
                                            )
                                            .clicked()
                                        {
                                            abrir = true;
                                        }
                                    },
                                );
                            });
                        })
                        .response;
                    if abrir {
                        abrir_mundo = Some(m.id.clone());
                        abrir = false;
                    }
                    let _ = resp;
                    ui.add_space(6.0);
                }
            });
        if let Some(id) = abrir_mundo {
            self.abrir_mundo_movil(&id);
        }
    }

    /// Multijugador dentro de Mundos (categoria como la de PC): modo de
    /// juego (Un jugador / Crear servidor / Unirse a servidor), IP y puerto,
    /// y servidores guardados en servers.txt. Se guarda en config.txt y se
    /// aplica al pulsar JUGAR (RD_RED, RD_RED_IP).
    fn seccion_multijugador(&mut self, ui: &mut egui::Ui) {
        let mut red_modo = self.red_modo.clone();
        let mut red_ip = self.red_ip.clone();
        let mut red_puerto = self.red_puerto.clone();
        let mut srv_msg = self.srv_msg.clone();
        let servidores = self.servidores.clone();
        let mut guardar_srv = false;
        let mut usar_srv: Option<usize> = None;
        let mut borrar_srv: Option<usize> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Elige cómo jugar. La opción se guarda y se aplica al pulsar JUGAR.",
                    )
                    .size(10.5)
                    .color(MUTED),
                );
                ui.add_space(6.0);
                for (valor, texto, detalle) in [
                    ("", "Un jugador", "Juega solo, sin conexión."),
                    (
                        "host",
                        "Crear servidor",
                        "Abre este mundo para que entren otros de tu red o por IP.",
                    ),
                    (
                        "join",
                        "Unirse a servidor",
                        "Entra al mundo de otro jugador de tu red o escribe su IP.",
                    ),
                ] {
                    let activa = red_modo == valor;
                    let b = egui::Button::new(
                        egui::RichText::new(texto)
                            .font(display(16.0))
                            .color(if activa {
                                egui::Color32::WHITE
                            } else {
                                TEXT
                            }),
                    )
                    .fill(if activa { MAGENTA } else { GLASS })
                    .stroke(egui::Stroke::new(1.0, if activa { MAGENTA } else { EDGE }))
                    .corner_radius(10)
                    .min_size(egui::vec2(ui.available_width(), 40.0));
                    if ui.add(b).clicked() {
                        red_modo = valor.to_owned();
                        srv_msg = None;
                    }
                    ui.label(egui::RichText::new(detalle).size(10.0).color(MUTED));
                    ui.add_space(4.0);
                }

                if red_modo == "host" {
                    card(ui, |ui| {
                        ui.label(
                            egui::RichText::new("TU IP LOCAL")
                                .size(10.0)
                                .color(MUTED),
                        );
                        let addr = format!("{}:{}", ip_local_movil(), PUERTO_RED);
                        ui.label(
                            egui::RichText::new(&addr)
                                .font(display(18.0))
                                .color(TEXT),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Los demás entran con esta dirección: {addr}"
                            ))
                            .size(10.5)
                            .color(MUTED),
                        );
                    });
                    ui.add_space(8.0);
                }

                if red_modo == "join" {
                    card(ui, |ui| {
                        ui.label(
                            egui::RichText::new("IP O HOST DEL SERVIDOR")
                                .size(10.0)
                                .color(MUTED),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut red_ip)
                                .char_limit(64)
                                .hint_text("192.168.1.10 o mi-servidor.net")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("PUERTO")
                                .size(10.0)
                                .color(MUTED),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut red_puerto)
                                .char_limit(5)
                                .hint_text("45731")
                                .desired_width(f32::INFINITY),
                        );
                        ui.label(
                            egui::RichText::new(
                                "IP vacía = buscar en la red local. Puerto por defecto 45731.",
                            )
                            .size(10.0)
                            .color(MUTED),
                        );
                        ui.add_space(6.0);
                        let b = egui::Button::new(
                            egui::RichText::new("Guardar servidor")
                                .font(display(14.0))
                                .color(TEXT),
                        )
                        .fill(GLASS)
                        .stroke(egui::Stroke::new(1.0, EDGE))
                        .corner_radius(10)
                        .min_size(egui::vec2(ui.available_width(), 38.0));
                        if ui.add(b).clicked() {
                            guardar_srv = true;
                        }
                        if let Some((msg, mal)) = &srv_msg {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(msg)
                                    .size(10.5)
                                    .color(if *mal { AMBER } else { GREEN }),
                            );
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("SERVIDORES GUARDADOS")
                            .size(10.0)
                            .color(MUTED),
                    );
                    ui.add_space(4.0);
                    if servidores.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Aún no hay servidores guardados. Escribe una dirección y pulsa Guardar servidor.",
                            )
                            .size(10.5)
                            .color(MUTED),
                        );
                    } else {
                        for (i, srv) in servidores.iter().enumerate() {
                            card(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(&srv.nombre)
                                                .font(display(15.0))
                                                .color(TEXT),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}:{}",
                                                srv.host, srv.puerto
                                            ))
                                            .size(10.5)
                                            .color(MUTED),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let borrar = egui::Button::new(
                                                egui::RichText::new("Borrar")
                                                    .size(12.0)
                                                    .color(TEXT),
                                            )
                                            .fill(GLASS)
                                            .stroke(egui::Stroke::new(1.0, EDGE))
                                            .corner_radius(9)
                                            .min_size(egui::vec2(62.0, 34.0));
                                            if ui.add(borrar).clicked() {
                                                borrar_srv = Some(i);
                                            }
                                            let usar = egui::Button::new(
                                                egui::RichText::new("Usar")
                                                    .font(display(13.0))
                                                    .color(egui::Color32::WHITE),
                                            )
                                            .fill(MAGENTA)
                                            .stroke(egui::Stroke::NONE)
                                            .corner_radius(9)
                                            .min_size(egui::vec2(58.0, 34.0));
                                            if ui.add(usar).clicked() {
                                                usar_srv = Some(i);
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(6.0);
                        }
                    }
                }
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(
                        "Puerto por defecto TCP/UDP 45731. Dentro de la partida, pulsa T (o el botón de chat) para hablar.",
                    )
                    .size(10.0)
                    .color(MUTED),
                );
            });

        if guardar_srv {
            match parse_destino_movil(&red_ip, &red_puerto) {
                Ok((host, puerto)) => {
                    let nombre = format!("{host}:{puerto}");
                    self.servidores.retain(|s| {
                        !(s.host.eq_ignore_ascii_case(&host) && s.puerto == puerto)
                    });
                    self.servidores.insert(
                        0,
                        ServidorMovil {
                            nombre,
                            host: host.clone(),
                            puerto,
                        },
                    );
                    self.servidores.truncate(40);
                    guardar_servers_movil(&self.servidores);
                    red_ip = host;
                    red_puerto = puerto.to_string();
                    srv_msg = Some(("Servidor guardado.".to_string(), false));
                }
                Err(e) => {
                    let texto = if e == "puerto" {
                        "El puerto debe estar entre 1 y 65535."
                    } else {
                        "Escribe una IP o un nombre de host (sin espacios)."
                    };
                    srv_msg = Some((texto.to_string(), true));
                }
            }
        }
        if let Some(i) = usar_srv {
            if let Some(s) = self.servidores.get(i) {
                red_modo = "join".to_string();
                red_ip = s.host.clone();
                red_puerto = s.puerto.to_string();
                srv_msg = None;
            }
        }
        if let Some(i) = borrar_srv {
            if i < self.servidores.len() {
                self.servidores.remove(i);
                guardar_servers_movil(&self.servidores);
            }
        }
        if red_modo != self.red_modo {
            self.red_modo = red_modo;
            guardar_clave("red", &self.red_modo);
        }
        if red_ip != self.red_ip {
            self.red_ip = red_ip;
            guardar_clave("red_ip", &self.red_ip.trim());
        }
        if red_puerto != self.red_puerto {
            self.red_puerto = red_puerto;
            guardar_clave("red_puerto", &self.red_puerto.trim());
        }
        self.srv_msg = srv_msg;
    }

    /// Instancias: copias con nombre de una build, cada una con su mundo.
    fn seccion_instancias(&mut self, ui: &mut egui::Ui, jugar: &mut Option<usize>) {
        let n = self.instancias.len();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Instancias")
                    .font(display(22.0))
                    .color(TEXT),
            );
            chip(ui, &format!("{n}"), if n > 0 { GREEN } else { MUTED });
        });
        ui.label(
            egui::RichText::new("Cada instancia tiene su build y su propia carpeta de mundo.")
                .size(10.5)
                .color(MUTED),
        );
        ui.add_space(8.0);

        // Formulario de instancia nueva.
        let mut nombre = self.nueva_nombre.clone();
        let mut build_idx = self
            .nueva_build
            .min(versiones::BUILDS.len().saturating_sub(1));
        let mut crear = false;
        card(ui, |ui| {
            ui.label(
                egui::RichText::new("Nueva instancia")
                    .size(12.0)
                    .color(MUTED),
            );
            ui.add(
                egui::TextEdit::singleline(&mut nombre)
                    .hint_text("Nombre (ej. Mi mundo)")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            egui::ComboBox::from_id_salt("instancia_build")
                .selected_text(
                    versiones::BUILDS
                        .get(build_idx)
                        .map(|b| b.id)
                        .unwrap_or(""),
                )
                .width(ui.available_width())
                .height(260.0)
                .show_ui(ui, |ui| {
                    for (i, b) in versiones::BUILDS.iter().enumerate() {
                        if !b.disponible {
                            continue;
                        }
                        ui.selectable_value(&mut build_idx, i, b.id);
                    }
                });
            ui.add_space(4.0);
            let limpio = limpiar_nombre_instancia(&nombre);
            let boton = egui::Button::new(
                egui::RichText::new("Crear instancia")
                    .font(display(16.0))
                    .color(egui::Color32::WHITE),
            )
            .fill(if limpio.is_empty() { GLASS } else { MAGENTA })
            .stroke(egui::Stroke::NONE)
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 40.0));
            if ui.add_enabled(!limpio.is_empty(), boton).clicked() {
                crear = true;
            }
            ui.label(
                egui::RichText::new(
                    "No borra mundos: la instancia nueva guarda su partida en su propia carpeta.",
                )
                .size(10.0)
                .color(MUTED),
            );
        });
        self.nueva_nombre = limpiar_nombre_instancia(&nombre);
        self.nueva_build = build_idx;
        if crear {
            let nombre = self.nueva_nombre.clone();
            if let Some(b) = versiones::BUILDS.get(self.nueva_build) {
                let build_id = b.id.to_string();
                let disponible = b.disponible;
                if disponible && !nombre.is_empty() {
                    let id = self.id_instancia_libre(&build_id);
                    self.instancias.push(InstanciaMovil {
                        id,
                        nombre: nombre.clone(),
                        build: build_id,
                    });
                    guardar_instancias(&self.instancias);
                    let idx = self.instancias.len() - 1;
                    self.borrar_instancia = None;
                    self.elegir_instancia(idx);
                    self.nueva_nombre.clear();
                    self.aviso = format!("Instancia creada: {nombre}");
                    self.escanear_mundos();
                }
            }
        }
        ui.add_space(8.0);

        let base = base_mundos();
        let activa = self.instancia_sel;
        let armado_actual = self.borrar_instancia.clone();
        let mut elegir: Option<usize> = None;
        let mut lanzar: Option<usize> = None;
        let mut borrar_armar: Option<String> = None;
        let mut borrar_hecho: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, inst) in self.instancias.iter().enumerate() {
                    let id = inst.id.clone();
                    let nombre = inst.nombre.clone();
                    let build = inst.build.clone();
                    let es_activa = idx == activa;
                    let level = base.join(&id).join("level.dat");
                    let info = match std::fs::metadata(&level) {
                        Ok(m) => match m.modified().ok() {
                            Some(w) => format!(
                                "Mundo: {} · {}",
                                tamano_txt(m.len()),
                                hace_tiempo(w)
                            ),
                            None => format!("Mundo: {}", tamano_txt(m.len())),
                        },
                        Err(_) => "Sin mundo guardado todavía".to_string(),
                    };
                    let armado = armado_actual.as_deref() == Some(id.as_str());
                    let marco = egui::Frame::NONE
                        .fill(if es_activa { SELECTED } else { GLASS })
                        .stroke(egui::Stroke::new(
                            if es_activa { 1.5 } else { 1.0 },
                            if es_activa { MAGENTA } else { EDGE },
                        ))
                        .corner_radius(13)
                        .inner_margin(egui::Margin::symmetric(12, 10));
                    marco.show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&nombre)
                                        .font(display(18.0))
                                        .color(TEXT),
                                )
                                .truncate(),
                            );
                            if es_activa {
                                chip(ui, "EN USO", GREEN);
                            }
                        });
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "Build {build} · carpeta {id}"
                                ))
                                .size(10.5)
                                .color(MUTED),
                            )
                            .truncate(),
                        );
                        ui.label(egui::RichText::new(info).size(10.5).color(MUTED));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let b_jugar = egui::Button::new(
                                egui::RichText::new("Jugar")
                                    .font(display(14.0))
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(MAGENTA)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(10)
                            .min_size(egui::vec2(78.0, 34.0));
                            if ui.add(b_jugar).clicked() {
                                lanzar = Some(idx);
                            }
                            if !es_activa {
                                let b_elegir = egui::Button::new(
                                    egui::RichText::new("Elegir")
                                        .font(display(14.0))
                                        .color(TEXT),
                                )
                                .fill(GLASS)
                                .stroke(egui::Stroke::new(1.0, EDGE))
                                .corner_radius(10)
                                .min_size(egui::vec2(78.0, 34.0));
                                if ui.add(b_elegir).clicked() {
                                    elegir = Some(idx);
                                }
                            }
                            let texto = if armado { "¿Seguro?" } else { "Borrar" };
                            let b_borrar = egui::Button::new(
                                egui::RichText::new(texto)
                                    .font(display(13.0))
                                    .color(if armado { AMBER } else { MUTED }),
                            )
                            .fill(GLASS)
                            .stroke(egui::Stroke::new(1.0, EDGE))
                            .corner_radius(10)
                            .min_size(egui::vec2(78.0, 34.0));
                            if ui.add(b_borrar).clicked() {
                                if armado {
                                    borrar_hecho = Some(id.clone());
                                } else {
                                    borrar_armar = Some(id.clone());
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
            });
        if let Some(id) = borrar_armar {
            self.borrar_instancia = Some(id);
        } else if borrar_hecho.is_some() || elegir.is_some() || lanzar.is_some() {
            self.borrar_instancia = None;
        }
        if let Some(id) = borrar_hecho {
            self.borrar_instancia = None;
            self.borrar_instancia_confirmada(&id);
        }
        if let Some(idx) = elegir {
            self.borrar_instancia = None;
            self.elegir_instancia(idx);
            self.aviso = format!("Instancia activa: {}", self.instancias[idx].nombre);
        }
        if let Some(idx) = lanzar {
            self.borrar_instancia = None;
            self.elegir_instancia(idx);
            *jugar = Some(idx);
        }
    }

    /// Capturas hechas con el boton de camara o F2: rejilla y visor.
    fn seccion_capturas(&mut self, ui: &mut egui::Ui) {
        let n = self.capturas.len();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Capturas")
                    .font(display(22.0))
                    .color(TEXT),
            );
            chip(ui, &format!("{n}"), if n > 0 { GREEN } else { MUTED });
        });
        ui.label(
            egui::RichText::new("Hechas con el botón de cámara (F2) dentro del juego.")
                .size(10.5)
                .color(MUTED),
        );
        ui.add_space(8.0);
        if self.capturas.is_empty() {
            card_aviso(
                ui,
                "Todavía no hay capturas. Entra a un mundo y toca el botón de cámara.",
            );
            return;
        }
        let ancho_disp = ui.available_width();
        let sep = 8.0;
        let col_w = ((ancho_disp - sep) * 0.5).max(110.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut abrir: Option<usize> = None;
                let mut i = 0usize;
                while i < self.capturas.len() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = sep;
                        for j in 0..2 {
                            let idx = i + j;
                            if idx >= self.capturas.len() {
                                break;
                            }
                            let ruta = self.capturas[idx].ruta.clone();
                            let build = self.capturas[idx].build.clone();
                            let size = self.capturas[idx].size;
                            let nombre = self.capturas[idx].nombre.clone();
                            let ctx = ui.ctx().clone();
                            let tex = self.textura_captura(&ctx, &ruta);
                            let marco = egui::Frame::NONE
                                .fill(GLASS)
                                .stroke(egui::Stroke::new(1.0, EDGE))
                                .corner_radius(12)
                                .inner_margin(egui::Margin::same(6));
                            let resp = marco
                                .show(ui, |ui| {
                                    ui.set_width(col_w - 12.0);
                                    // El marco hereda el layout horizontal del
                                    // rejilla: sin `vertical` la imagen y los
                                    // rotulos salian en fila y el texto se
                                    // cortaba a un par de letras.
                                    ui.vertical(|ui| {
                                        if let Some(tex) = &tex {
                                            let sz = tex.size_vec2();
                                            let esc = ((col_w - 12.0) / sz.x)
                                                .min(74.0 / sz.y)
                                                .max(0.01);
                                            ui.add(
                                                egui::Image::new(tex)
                                                    .fit_to_exact_size(sz * esc)
                                                    .corner_radius(8),
                                            );
                                        }
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(format!(
                                                    "{build} · {}",
                                                    tamano_txt(size)
                                                ))
                                                .size(10.5)
                                                .color(MUTED),
                                            )
                                            .truncate(),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&nombre)
                                                    .size(10.0)
                                                    .color(TEXT),
                                            )
                                            .truncate(),
                                        );
                                    });
                                })
                                .response
                                .interact(egui::Sense::click());
                            if resp.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() {
                                abrir = Some(idx);
                            }
                        }
                    });
                    ui.add_space(sep);
                    i += 2;
                }
                if let Some(idx) = abrir {
                    self.captura_abierta = Some(idx);
                }
            });
    }

    /// Ajustes: nombre, sensibilidad, escala y jars. Todo se guarda en config.txt.
    /// El multijugador vive ahora en Mundos > Multijugador, como en PC.
    fn seccion_ajustes(
        &mut self,
        ui: &mut egui::Ui,
        elegir_jar: &mut bool,
        quitar_jar: &mut bool,
    ) {
        let mut nombre = self.nombre.clone();
        let mut sens = self.sens;
        let mut escala = self.escala_gui;
        let mut registrar_perfil = false;
        let mut reescanear = false;
        let cuantos = self.jars.iter().filter(|v| **v).count();
        let raiz = self.raiz_jars.clone();
        let aviso = self.aviso.clone();
        let perfil_libre = self.perfil_rx.is_none();
        let (perfil_texto, perfil_color) = match &self.perfil {
            EstadoPerfil::Cargando => ("Base de datos: consultando…".to_string(), MUTED),
            EstadoPerfil::Registrado(p) => match &p.nombre {
                Some(n) => (format!("Base de datos: registrado como {n}"), GREEN),
                None => ("Base de datos: sin nombre registrado".to_string(), AMBER),
            },
            EstadoPerfil::Error(e) => (
                format!("Base de datos: sin registrar ({})", perfil_error_txt(e)),
                AMBER,
            ),
        };

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Ajustes")
                        .font(display(22.0))
                        .color(TEXT),
                );
                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.label(egui::RichText::new("Jugador").size(12.0).color(MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut nombre)
                            .hint_text("Tu nombre")
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(
                        egui::RichText::new("Aparece en la lista de jugadores (Tab).")
                            .size(10.5)
                            .color(MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(&perfil_texto)
                            .size(10.5)
                            .color(perfil_color),
                    );
                    if perfil_libre {
                        let b = egui::Button::new(
                            egui::RichText::new("Registrar nombre en la base de datos")
                                .font(display(13.0))
                                .color(TEXT),
                        )
                        .fill(GLASS)
                        .stroke(egui::Stroke::new(1.0, EDGE))
                        .corner_radius(10)
                        .min_size(egui::vec2(ui.available_width(), 34.0));
                        if ui.add(b).clicked() {
                            registrar_perfil = true;
                        }
                    }
                });
                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Sensibilidad táctil")
                            .size(12.0)
                            .color(MUTED),
                    );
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
                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Escala de la interfaz")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add(
                        egui::Slider::new(&mut escala, 0.8..=1.5)
                            .step_by(0.05)
                            .fixed_decimals(2)
                            .show_value(true),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Aumenta los controles táctiles y la barra rápida para poder tocar mejor las casillas.",
                        )
                        .size(10.5)
                        .color(MUTED),
                    );
                });
                ui.add_space(8.0);

                card(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Jars de Minecraft")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.label(
                        egui::RichText::new(format!("{cuantos} builds con jar"))
                            .size(13.0)
                            .color(if cuantos > 0 { GREEN } else { AMBER }),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&raiz).size(10.0).color(MUTED),
                        )
                        .truncate(),
                    );
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("↻  Escanear carpeta")
                                    .size(14.0),
                            )
                            .fill(GLASS)
                            .stroke(egui::Stroke::new(1.0, EDGE))
                            .corner_radius(10)
                            .min_size(egui::vec2(ui.available_width(), 40.0)),
                        )
                        .clicked()
                    {
                        reescanear = true;
                    }
                    ui.add_space(4.0);
                    if cfg!(target_os = "android") {
                        let b = egui::Button::new(
                            egui::RichText::new("Elegir jar de Descargas (.jar / .zip)")
                                .font(display(13.0))
                                .color(TEXT),
                        )
                        .fill(GLASS)
                        .stroke(egui::Stroke::new(1.0, MAGENTA))
                        .corner_radius(10)
                        .min_size(egui::vec2(ui.available_width(), 40.0));
                        if ui.add(b).clicked() {
                            *elegir_jar = true;
                        }
                        if let Some(j) = &self.jar_elegido {
                            ui.label(
                                egui::RichText::new(format!("Elegido: {}", j.nombre))
                                    .size(11.0)
                                    .color(GREEN),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Quitar jar elegido").size(13.0),
                                    )
                                    .fill(GLASS)
                                    .stroke(egui::Stroke::new(1.0, EDGE))
                                    .corner_radius(10)
                                    .min_size(egui::vec2(ui.available_width(), 36.0)),
                                )
                                .clicked()
                            {
                                *quitar_jar = true;
                            }
                        } else {
                            ui.label(
                                egui::RichText::new(
                                    "Abre el selector de Android (Descargas). Vale un .jar o .zip con terrain.png dentro; se copia a la carpeta privada de Rustium.",
                                )
                                .size(10.0)
                                .color(MUTED),
                            );
                        }
                        ui.add_space(4.0);
                    }
                    ui.label(
                        egui::RichText::new(&aviso)
                            .size(10.0)
                            .color(MUTED),
                    );
                });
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
        if (escala - self.escala_gui).abs() > 0.001 {
            self.escala_gui = escala;
            guardar_clave("gui", &format!("{escala:.2}"));
            std::env::set_var("RD_GUI_ESCALA", format!("{escala:.2}"));
        }
        if registrar_perfil && self.perfil_rx.is_none() {
            self.registrar_perfil();
        }
        if reescanear {
            self.escanear();
        }
    }

    fn menu(
        &mut self,
        event_loop: &ActiveEventLoop,
        ctx: &egui::Context,
        jugar: &mut Option<usize>,
        escanear: &mut bool,
    ) {
        fondo(ctx);

        let jars = self.jars.clone();
        let aviso = self.aviso.clone();
        let cuantos = jars.iter().filter(|v| **v).count();
        let logo = self.textura_logo(ctx);
        let mut seleccion = self.seleccion;
        let mut filtro = self.filtro.clone();
        let mut elegir_jar = false;
        let mut quitar_jar = false;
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
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("RUSTIUM").font(display(26.0)).color(TEXT),
                            );
                            chip(ui, "MOBILE", MAGENTA);
                        });
                        ui.label(
                            egui::RichText::new(format!(
                                "Rustium Mobile · v{}",
                                env!("CARGO_PKG_VERSION")
                            ))
                            .size(10.0)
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

        // Pestanas: Jugar, Mundos, Capturas, Ajustes, como en el launcher de PC.
        egui::TopBottomPanel::top("pestanas")
            .frame(
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .fill(egui::Color32::TRANSPARENT),
            )
            .show(ctx, |ui| {
                let ancho = ui.available_width();
                let sep = 3.0;
                let w = ((ancho - sep * 4.0) / 5.0).max(54.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = sep;
                    ui.spacing_mut().button_padding = egui::vec2(1.0, 6.0);
                    // Sin iconos de fuente: los glifos ▶▦▣⚙ no estan en las
                    // fuentes del launcher y egui los pintaba como "?".
                    for (sec, nombre) in [
                        (Seccion::Jugar, "Jugar"),
                        (Seccion::Mundos, "Mundos"),
                        (Seccion::Instancias, "Instancias"),
                        (Seccion::Capturas, "Capturas"),
                        (Seccion::Ajustes, "Ajustes"),
                    ] {
                        let activa = self.seccion == sec;
                        let boton = egui::Button::new(
                            egui::RichText::new(nombre)
                                .font(display(11.0))
                                .color(if activa { egui::Color32::WHITE } else { MUTED }),
                        )
                        .fill(if activa { MAGENTA } else { GLASS })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if activa { MAGENTA } else { EDGE },
                        ))
                        .corner_radius(12)
                        .min_size(egui::vec2(w, 38.0));
                        if ui.add(boton).clicked() && !activa {
                            self.seccion = sec;
                            match sec {
                                Seccion::Mundos => self.escanear_mundos(),
                                Seccion::Instancias => self.escanear_mundos(),
                                Seccion::Capturas => self.escanear_capturas(),
                                _ => {}
                            }
                        }
                    }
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
                            *jugar = Some(self.instancia_sel);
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
                if self.seccion != Seccion::Jugar {
                    match self.seccion {
                        Seccion::Mundos => self.seccion_mundos(ui),
                        Seccion::Instancias => self.seccion_instancias(ui, jugar),
                        Seccion::Capturas => self.seccion_capturas(ui),
                        Seccion::Ajustes => {
                            self.seccion_ajustes(ui, &mut elegir_jar, &mut quitar_jar)
                        }
                        Seccion::Jugar => {}
                    }
                    return;
                }
                if let Some(inst) = self.instancias.get(self.instancia_sel) {
                    if inst.build == versiones::BUILDS[seleccion].id {
                        ui.label(
                            egui::RichText::new(format!(
                                "Instancia: {} · {}",
                                inst.nombre, inst.build
                            ))
                            .size(10.5)
                            .color(MUTED),
                        );
                    }
                }
                // Selector de jar del sistema (SAF) en Android: queda a mano
                // en Jugar y sigue estando tambien en Ajustes.
                #[cfg(target_os = "android")]
                {
                    let ancho = ui.available_width();
                    let b = egui::Button::new(
                        egui::RichText::new("Elegir jar de Descargas (.jar / .zip)")
                            .font(display(13.0))
                            .color(TEXT),
                    )
                    .fill(GLASS)
                    .stroke(egui::Stroke::new(1.0, MAGENTA))
                    .corner_radius(10)
                    .min_size(egui::vec2(ancho, 36.0));
                    if ui.add(b).clicked() {
                        elegir_jar = true;
                    }
                    if let Some(j) = &self.jar_elegido {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("Texturas: {}", j.nombre))
                                    .size(10.5)
                                    .color(GREEN),
                            )
                            .truncate(),
                        );
                    }
                    ui.add_space(6.0);
                }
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
                if seleccion != self.seleccion {
                    self.cambiar_build(seleccion);
                }
            });

        if quitar_jar {
            self.quitar_jar_elegido();
        }
        if elegir_jar {
            if let Err(e) = abrir_selector_jar(event_loop) {
                self.aviso = format!("No se pudo abrir el selector: {e}");
            }
        }
        if let Some(i) = self.captura_abierta {
            if i < self.capturas.len() {
                let ruta = self.capturas[i].ruta.clone();
                let build = self.capturas[i].build.clone();
                let size = self.capturas[i].size;
                let mut abierto = true;
                let tex = self.textura_captura(ctx, &ruta);
                let pantalla = ctx.screen_rect();
                let max_w = (pantalla.width() - 48.0).clamp(160.0, 900.0);
                let max_h = (pantalla.height() - 180.0).clamp(120.0, 900.0);
                egui::Window::new(egui::RichText::new("Captura").font(display(20.0)))
                    .open(&mut abierto)
                    .collapsible(false)
                    .resizable(false)
                    .default_width(max_w)
                    .show(ctx, |ui| {
                        if let Some(tex) = &tex {
                            let sz = tex.size_vec2();
                            let esc = (max_w / sz.x).min(max_h / sz.y);
                            ui.add(
                                egui::Image::new(tex)
                                    .fit_to_exact_size(sz * esc)
                                    .corner_radius(10),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("No se pudo abrir la captura.")
                                    .color(AMBER),
                            );
                        }
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("{build} · {}", tamano_txt(size)))
                                .size(11.0)
                                .color(MUTED),
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(ruta.display().to_string())
                                    .size(9.5)
                                    .color(MUTED),
                            )
                            .truncate(),
                        );
                    });
                if !abierto {
                    self.captura_abierta = None;
                }
            } else {
                self.captura_abierta = None;
            }
        }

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
                    } else if self.jar_elegido.is_some() {
                        chip(ui, "TEXTURAS DEL JAR ELEGIDO", GREEN);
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
                } else if let Some(j) = &self.jar_elegido {
                    format!("Usa las texturas del jar elegido: {}.", j.nombre)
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

/// Tarjeta de cristal con el ancho del panel, como las del launcher de PC.
fn card(ui: &mut egui::Ui, contenido: impl FnOnce(&mut egui::Ui)) {
    let ancho = ui.available_width();
    egui::Frame::NONE
        .fill(GLASS)
        .stroke(egui::Stroke::new(1.0, EDGE))
        .corner_radius(RADIO)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width((ancho - 24.0).max(40.0));
            contenido(ui);
        });
}

fn card_aviso(ui: &mut egui::Ui, texto: &str) {
    card(ui, |ui| {
        ui.label(egui::RichText::new(texto).size(12.0).color(MUTED));
    });
}

/// Carpeta de mundos de la app (`RD_ANDROID_FILES/mundos`), o `mundos` en el PC.
fn base_mundos() -> PathBuf {
    if let Ok(v) = std::env::var("RD_ANDROID_FILES") {
        PathBuf::from(v).join("mundos")
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("mundos")
    }
}

/// Mundos guardados: una carpeta por build con `level.dat` dentro.
fn escanear_mundos_en(base: &std::path::Path) -> Vec<MundoMovil> {
    let mut out = Vec::new();
    let Ok(entradas) = std::fs::read_dir(base) else {
        return out;
    };
    for e in entradas.flatten() {
        let dir = e.path();
        if !dir.is_dir() {
            continue;
        }
        let level = dir.join("level.dat");
        let Ok(meta) = std::fs::metadata(&level) else {
            continue;
        };
        let Some(id) = e.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        out.push(MundoMovil {
            id,
            dir,
            level: Some(meta.len()),
            when: meta.modified().ok(),
        });
    }
    out.sort_by(|a, b| b.when.cmp(&a.when));
    out
}

/// Capturas PNG bajo `base/<build>/screenshots/` y `cwd/screenshots/`.
fn escanear_capturas_en(base: &std::path::Path) -> Vec<CapturaMovil> {
    let mut out = Vec::new();
    let mut buscar = |dir: &std::path::Path, build: &str| {
        let Ok(entradas) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entradas.flatten() {
            let ruta = e.path();
            if !ruta.is_file() {
                continue;
            }
            let es_png = ruta
                .extension()
                .and_then(|x| x.to_str())
                .map(|x| x.eq_ignore_ascii_case("png"))
                .unwrap_or(false);
            if !es_png {
                continue;
            }
            let Ok(meta) = std::fs::metadata(&ruta) else {
                continue;
            };
            let nombre = ruta
                .file_name()
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_default();
            out.push(CapturaMovil {
                ruta,
                build: build.to_owned(),
                nombre,
                when: meta.modified().ok(),
                size: meta.len(),
            });
        }
    };
    if let Ok(entradas) = std::fs::read_dir(base) {
        for e in entradas.flatten() {
            let dir = e.path();
            if !dir.is_dir() {
                continue;
            }
            let build = e.file_name().to_string_lossy().to_string();
            buscar(&dir.join("screenshots"), &build);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let local = cwd.join("screenshots");
        if !local.starts_with(base) {
            buscar(&local, "local");
        }
    }
    out.sort_by(|a, b| b.when.cmp(&a.when));
    out
}

/// "hace 3 min", "hace 2 h", "hace 4 d" a partir de la fecha del archivo.
fn hace_tiempo(when: std::time::SystemTime) -> String {
    let segs = std::time::SystemTime::now()
        .duration_since(when)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if segs < 60 {
        format!("hace {segs} s")
    } else if segs < 3600 {
        format!("hace {} min", segs / 60)
    } else if segs < 86_400 {
        format!("hace {} h", segs / 3600)
    } else {
        format!("hace {} d", segs / 86_400)
    }
}

/// Tamano de archivo corto: "812 B", "14 KB", "2.3 MB".
fn tamano_txt(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Lee `clave=valor` de config.txt, si esta.
fn leer_clave(clave: &str) -> Option<String> {
    let prefijo = format!("{clave}=");
    std::fs::read_to_string(ruta_config())
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix(&prefijo).map(|v| v.trim().to_string()))
}

/// Campo de texto de un JSON plano como `skins.json` (`"active": "x.png"`).
fn skin_json_field(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let i = text.find(&pat)?;
    let rest = &text[i + pat.len()..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start();
    if rest.starts_with("null") {
        return None;
    }
    let rest = &rest[rest.find('"')? + 1..];
    let mut out = String::new();
    let mut esc = false;
    for c in rest.chars() {
        if esc {
            out.push(match c {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                c => c,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

/// PNG de una skin dentro de `dir`. Solo se acepta un nombre de archivo sin
/// separadores para que una entrada rara de `skins.json` no salga de la carpeta.
fn skin_png_en(dir: &std::path::Path, nombre: &str) -> Option<PathBuf> {
    let nombre = nombre.trim();
    let ruta = std::path::Path::new(nombre);
    if nombre.is_empty()
        || ruta.components().count() != 1
        || ruta.file_name().and_then(|s| s.to_str()) != Some(nombre)
    {
        return None;
    }
    let p = dir.join(nombre);
    (p.is_file()
        && p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("png"))
            .unwrap_or(false))
    .then_some(p)
}

/// Busca la skin activa en la carpeta `skins` de la app movil: primero
/// `skins.json` (`active`, o la primera entrada valida), despues el primer PNG
/// por orden alfabetico. Devuelve `None` si no hay ninguna.
fn skin_activa_en_carpeta(dir: &std::path::Path) -> Option<PathBuf> {
    if !dir.is_dir() {
        return None;
    }
    if let Ok(texto) = std::fs::read_to_string(dir.join("skins.json")) {
        if let Some(activo) = skin_json_field(&texto, "active") {
            if let Some(p) = skin_png_en(dir, &activo) {
                return Some(p);
            }
        }
        for linea in texto.lines() {
            if !linea.contains("\"file\"") {
                continue;
            }
            if let Some(archivo) = skin_json_field(linea, "file") {
                if let Some(p) = skin_png_en(dir, &archivo) {
                    return Some(p);
                }
            }
        }
    }
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("png"))
                    .unwrap_or(false)
        })
        .collect();
    pngs.sort();
    pngs.into_iter().next()
}

/// Ruta de la skin propia del telefono. Sin `RD_ANDROID_FILES` (pruebas de
/// escritorio) se respeta un `RD_SKIN` explicito si apunta a un PNG real.
fn ruta_skin_propia() -> Option<PathBuf> {
    if let Ok(files) = std::env::var("RD_ANDROID_FILES") {
        return skin_activa_en_carpeta(&PathBuf::from(files).join("skins"));
    }
    std::env::var_os("RD_SKIN")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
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

/// Lado maximo de una textura del launcher. Los moviles guardan capturas de
/// 2400x1080 o 1080x2400 y `load_texture` de egui no acepta texturas mayores
/// que su lado maximo (p. ej. 2048): entra en panico al abrir Capturas.
const MAX_LADO_TEXTURA: usize = 2048;

/// Reduce con muestra bilineal una imagen RGBA si algun lado pasa de `maximo`.
fn reducir_rgba(
    ancho: usize,
    alto: usize,
    rgba: Vec<u8>,
    maximo: usize,
) -> (usize, usize, Vec<u8>) {
    if ancho <= maximo && alto <= maximo {
        return (ancho, alto, rgba);
    }
    let escala = maximo as f32 / ancho.max(alto) as f32;
    let nw = ((ancho as f32 * escala).round() as usize).clamp(1, maximo);
    let nh = ((alto as f32 * escala).round() as usize).clamp(1, maximo);
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        let sy = (((y as f32 + 0.5) * alto as f32 / nh as f32) - 0.5)
            .clamp(0.0, (alto - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(alto - 1);
        let fy = sy - y0 as f32;
        for x in 0..nw {
            let sx = (((x as f32 + 0.5) * ancho as f32 / nw as f32) - 0.5)
                .clamp(0.0, (ancho - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(ancho - 1);
            let fx = sx - x0 as f32;
            let p = (y * nw + x) * 4;
            for c in 0..4 {
                let a = rgba[(y0 * ancho + x0) * 4 + c] as f32;
                let b = rgba[(y0 * ancho + x1) * 4 + c] as f32;
                let d = rgba[(y1 * ancho + x0) * 4 + c] as f32;
                let e = rgba[(y1 * ancho + x1) * 4 + c] as f32;
                let arriba = a + (b - a) * fx;
                let abajo = d + (e - d) * fx;
                out[p + c] = (arriba + (abajo - arriba) * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    (nw, nh, out)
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
    let (ancho, alto, rgba) = reducir_rgba(ancho, alto, rgba, MAX_LADO_TEXTURA);
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [ancho, alto],
        &rgba,
    ))
}

/// config.txt guarda el nombre del jugador. En Android el directorio de
/// trabajo es de solo lectura: el archivo va junto a los jars, en la carpeta
/// de datos de la app. En escritorio sigue en el directorio de trabajo.
/// Puerto TCP/UDP por defecto del multijugador (el mismo que red.rs).
const PUERTO_RED: u16 = 45731;

/// Lee IP/host y puerto del multijugador, como parse_destino del launcher de
/// PC. Admite `host:puerto` si el puerto va vacio; sin puerto usa 45731.
fn parse_destino_movil(host: &str, puerto: &str) -> Result<(String, u16), &'static str> {
    let mut host = host.trim().to_string();
    let mut puerto = puerto.trim().to_string();
    if puerto.is_empty() {
        let partir = host.rsplit_once(':').and_then(|(h, p)| {
            if !h.is_empty() && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) {
                Some((h.trim().to_string(), p.to_string()))
            } else {
                None
            }
        });
        if let Some((h, p)) = partir {
            host = h;
            puerto = p;
        }
    }
    if host.is_empty()
        || host.len() > 253
        || host.starts_with('.')
        || host.starts_with('-')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("host");
    }
    let puerto = if puerto.is_empty() {
        PUERTO_RED
    } else {
        puerto
            .parse::<u16>()
            .ok()
            .filter(|p| *p >= 1)
            .ok_or("puerto")?
    };
    Ok((host, puerto))
}

/// IP local del telefono para enseñarla al crear servidor (como ip_local de PC).
fn ip_local_movil() -> String {
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
        return "127.0.0.1".to_string();
    };
    for destino in ["8.8.8.8:80", "192.168.1.1:80", "10.0.0.1:80"] {
        if sock.connect(destino).is_ok() {
            if let Ok(a) = sock.local_addr() {
                if !a.ip().is_loopback() && !a.ip().is_unspecified() {
                    return a.ip().to_string();
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

/// `servers.txt` junto a config.txt (datos de la app en Android o cwd en PC).
fn servers_path_movil() -> PathBuf {
    ruta_config().with_file_name("servers.txt")
}

/// Lee `servers.txt`: `nombre|host|puerto` por linea, como en PC. Las lineas
/// rotas se saltan y los destinos repetidos se quedan una sola vez.
fn parse_servers_movil(txt: &str) -> Vec<ServidorMovil> {
    let mut out: Vec<ServidorMovil> = Vec::new();
    for linea in txt.lines() {
        let mut it = linea.splitn(3, '|');
        let (Some(nombre), Some(host), Some(puerto)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Ok((host, puerto)) = parse_destino_movil(host, puerto) else {
            continue;
        };
        if out
            .iter()
            .any(|s| s.host.eq_ignore_ascii_case(&host) && s.puerto == puerto)
        {
            continue;
        }
        let nombre: String = nombre
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .collect();
        let nombre = nombre.trim().to_string();
        let nombre = if nombre.is_empty() {
            format!("{host}:{puerto}")
        } else {
            nombre
        };
        out.push(ServidorMovil {
            nombre,
            host,
            puerto,
        });
    }
    out
}

fn servers_a_texto_movil(srvs: &[ServidorMovil]) -> String {
    let mut out = String::new();
    for s in srvs {
        let nombre: String = s
            .nombre
            .chars()
            .map(|c| {
                if c == '|' || c == '\n' || c == '\r' {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        out.push_str(&format!("{}|{}|{}\n", nombre.trim(), s.host, s.puerto));
    }
    out
}

fn cargar_servers_movil() -> Vec<ServidorMovil> {
    std::fs::read_to_string(servers_path_movil())
        .map(|t| parse_servers_movil(&t))
        .unwrap_or_default()
}

fn guardar_servers_movil(srvs: &[ServidorMovil]) {
    let ruta = servers_path_movil();
    if let Some(dir) = ruta.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let texto = servers_a_texto_movil(srvs);
    if std::fs::read_to_string(&ruta).ok().as_deref() != Some(texto.as_str()) {
        let _ = std::fs::write(ruta, texto);
    }
}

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

/// Escala de interfaz guardada como `gui=` (0.8..1.5). Sin linea, 1.0.
fn leer_escala() -> f32 {
    std::fs::read_to_string(ruta_config())
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("gui=").map(|v| v.trim().to_string()))
        })
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.8, 1.5))
        .unwrap_or(1.0)
}

/// `instances.txt`: mismo formato basico que el launcher de PC
/// (`id|nombre|build` por linea, se ignoran columnas extra). Vive junto a
/// config.txt; los mundos siguen en `mundos/<id>`.
fn instances_path() -> PathBuf {
    if let Ok(v) = std::env::var("RD_ANDROID_FILES") {
        return PathBuf::from(v).join("instances.txt");
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("instances.txt")
}

fn limpiar_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect::<String>()
        .trim_matches('.')
        .to_string()
}

fn limpiar_nombre_instancia(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && *c != '|')
        .collect::<String>()
        .trim()
        .chars()
        .take(24)
        .collect()
}

fn leer_instancias() -> Vec<InstanciaMovil> {
    let Ok(texto) = std::fs::read_to_string(instances_path()) else {
        return Vec::new();
    };
    let mut out: Vec<InstanciaMovil> = Vec::new();
    for linea in texto.lines().map(str::trim) {
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let mut f = linea.split('|');
        let (Some(id), Some(nombre), Some(build)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let id = limpiar_token(id);
        let build = build.trim();
        if id.is_empty() || out.iter().any(|i| i.id == id) {
            continue;
        }
        if !versiones::BUILDS.iter().any(|b| b.id == build) {
            continue;
        }
        let nombre = limpiar_nombre_instancia(nombre);
        out.push(InstanciaMovil {
            id,
            nombre: if nombre.is_empty() {
                build.to_string()
            } else {
                nombre
            },
            build: build.to_string(),
        });
    }
    out
}

fn guardar_instancias(lista: &[InstanciaMovil]) {
    let ruta = instances_path();
    if let Some(dir) = ruta.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut out = String::from("# id|nombre|build\n");
    for i in lista {
        out.push_str(&format!(
            "{}|{}|{}\n",
            limpiar_token(&i.id),
            limpiar_nombre_instancia(&i.nombre),
            i.build.trim()
        ));
    }
    let _ = std::fs::write(ruta, out);
}

/// Build de un mundo por el nombre de su carpeta: el id exacto o `<build>-N`
/// (las instancias nuevas usan ese sufijo).
fn build_de_mundo(id: &str) -> Option<String> {
    versiones::BUILDS
        .iter()
        .filter(|b| id == b.id || id.starts_with(&format!("{}-", b.id)))
        .max_by_key(|b| b.id.len())
        .map(|b| b.id.to_string())
}

/// Traduce el codigo de error del perfil a un texto corto para Ajustes.
fn perfil_error_txt(err: &str) -> String {
    let (code, secs) = err
        .split_once(':')
        .map(|(c, s)| (c, s.parse::<u64>().ok()))
        .unwrap_or((err, None));
    match code {
        "bad_id" => "id de instalación no válido".to_string(),
        "invalid_name" => {
            "el nombre debe tener 3–16 letras, números o _ (sin __ ni _ final)".to_string()
        }
        "reserved_name" => "ese nombre está reservado; elige otro".to_string(),
        "name_taken" => "ese nombre ya está ocupado; elige otro".to_string(),
        "rate_limited" => match secs {
            Some(s) => format!("demasiados cambios; espera {} min", (s / 60).max(1)),
            None => "demasiados cambios; prueba más tarde".to_string(),
        },
        _ => "sin conexión con el servidor".to_string(),
    }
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

/// Retroceso del teclado blando de Android (o de uno fisico que llega raro):
/// caracter de control U+0008/U+007F, Backspace nombrado, o el codigo fisico
/// Backspace cuando la tecla logica no es un NamedKey (winit la mapea entonces
/// a Character("\u{8}") y egui la descarta por no ser imprimible).
fn es_borrar(tecla: &winit::event::KeyEvent) -> bool {
    use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
    let texto = tecla.text.as_deref().unwrap_or("");
    if texto.chars().any(|c| c == '\u{8}' || c == '\u{7f}') {
        return true;
    }
    if matches!(tecla.logical_key, Key::Named(NamedKey::Backspace)) {
        return true;
    }
    matches!(tecla.physical_key, PhysicalKey::Code(KeyCode::Backspace))
        && !matches!(tecla.logical_key, Key::Named(_))
}

impl ApplicationHandler for Launcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "android")]
        ocultar_barras_sistema(event_loop);
        if matches!(self.estado, Estado::Menu) {
            self.revisar_jar_elegido();
        }
        if matches!(self.estado, Estado::Menu) {
            // En Android `resumed` vuelve tras el selector de archivos (SAF) o
            // tras pasar por segundo plano: la Activity recrea su superficie y
            // la wgpu::Surface antigua apunta a una ANativeWindow que ya no
            // existe; el menu se quedaba en negro. Se tira todo lo grafico y se
            // crea otra vez con la ventana actual (winit lee el native window
            // nuevo al pedir el handle).
            #[cfg(target_os = "android")]
            if self.gpu.is_some() {
                self.gpu = None;
                self.estilo = false;
                self.teclas_egui.clear();
            }
            if self.gpu.is_none() {
                self.crear_gpu(event_loop);
            }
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
        // En Android el teclado blando manda el retroceso como caracter de
        // control (U+0008) o como Del sin tecla nombrada; egui-winit lo descarta
        // y el campo de texto no borra. Se cambia por la tecla Backspace de egui
        // y no se pasa el evento original (evita doble borrado).
        if let WindowEvent::KeyboardInput { event: tecla, .. } = &event {
            if tecla.state == winit::event::ElementState::Pressed && es_borrar(tecla) {
                self.teclas_egui.push(egui::Event::Key {
                    key: egui::Key::Backspace,
                    physical_key: Some(egui::Key::Backspace),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::default(),
                });
                gpu.window.request_redraw();
                return;
            }
        }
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

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rustium-skin-{nombre}-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn la_skin_activa_sale_de_skins_json_y_cae_al_png() {
        let dir = carpeta_temporal("activa");
        std::fs::write(dir.join("primera.png"), b"png").unwrap();
        std::fs::write(dir.join("elegida.png"), b"png").unwrap();
        std::fs::write(
            dir.join("skins.json"),
            "{\n  \"active\": \"elegida.png\",\n  \"skins\": [\n    {\"name\": \"Otra\", \"file\": \"primera.png\", \"model\": \"classic\"}\n  ]\n}\n",
        )
        .unwrap();
        assert_eq!(skin_activa_en_carpeta(&dir), Some(dir.join("elegida.png")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn skin_sin_activo_usa_la_primera_listada_o_el_png() {
        let dir = carpeta_temporal("respaldo");
        std::fs::write(dir.join("b.png"), b"png").unwrap();
        std::fs::write(
            dir.join("skins.json"),
            "{\n  \"active\": \"no-existe.png\",\n  \"skins\": [\n    {\"name\": \"B\", \"file\": \"b.png\", \"model\": \"classic\"}\n  ]\n}\n",
        )
        .unwrap();
        assert_eq!(skin_activa_en_carpeta(&dir), Some(dir.join("b.png")));
        std::fs::remove_file(dir.join("skins.json")).unwrap();
        std::fs::write(dir.join("a.png"), b"png").unwrap();
        assert_eq!(skin_activa_en_carpeta(&dir), Some(dir.join("a.png")));
        std::fs::write(
            dir.join("skins.json"),
            "{\n  \"active\": \"../b.png\",\n  \"skins\": []\n}\n",
        )
        .unwrap();
        assert_eq!(skin_activa_en_carpeta(&dir), Some(dir.join("a.png")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sin_carpeta_de_skins_no_hay_skin_propia() {
        let dir = carpeta_temporal("vacia");
        assert_eq!(skin_activa_en_carpeta(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_destino_del_multijugador_acepta_host_puerto_y_puerto_suelto() {
        assert_eq!(
            parse_destino_movil("192.168.1.20", ""),
            Ok(("192.168.1.20".to_string(), 45731))
        );
        assert_eq!(
            parse_destino_movil("mi-servidor.net:46000", ""),
            Ok(("mi-servidor.net".to_string(), 46000))
        );
        assert_eq!(
            parse_destino_movil(" 10.0.0.5 ", "5000"),
            Ok(("10.0.0.5".to_string(), 5000))
        );
        assert_eq!(parse_destino_movil("", "45731"), Err("host"));
        assert_eq!(parse_destino_movil("mal host", "45731"), Err("host"));
        assert_eq!(parse_destino_movil("1.2.3.4", "0"), Err("puerto"));
        assert_eq!(parse_destino_movil("1.2.3.4", "99999"), Err("puerto"));
    }

    #[test]
    fn servers_txt_ida_y_vuelta_como_en_pc() {
        let srvs = vec![
            ServidorMovil {
                nombre: "Casa de Dani".to_string(),
                host: "192.168.1.20".to_string(),
                puerto: 45731,
            },
            ServidorMovil {
                nombre: "Online|mal".to_string(),
                host: "mi-servidor.net".to_string(),
                puerto: 46000,
            },
        ];
        let txt = servers_a_texto_movil(&srvs);
        assert_eq!(
            txt,
            "Casa de Dani|192.168.1.20|45731\nOnline mal|mi-servidor.net|46000\n"
        );
        let leidos = parse_servers_movil(&txt);
        assert_eq!(leidos.len(), 2);
        assert_eq!(leidos[0].nombre, "Casa de Dani");
        assert_eq!(leidos[1].nombre, "Online mal");
        assert_eq!(leidos[1].puerto, 46000);
        // Lineas rotas, hosts malos y repetidos se limpian.
        let raro = "rota\n|192.168.1.9|45731\n\n|mal host|45731\nRepetido|192.168.1.20|45731\nOtra|192.168.1.20|45731\n";
        let l = parse_servers_movil(raro);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].nombre, "192.168.1.9:45731");
        assert_eq!(l[1].nombre, "Repetido");
    }
}
