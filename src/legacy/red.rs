//! Red local del juego: un jugador abre su mundo y los demas entran por la
//! misma red o por IP directa. Sin cuentas y sin servidores en la nube.
//!
//! Protocolo propio, de lineas de texto sobre TCP:
//!
//! - el cliente saluda con `HOLA <nombre>` y el anfitrion responde `TU <id>`;
//! - el anfitrion manda el mundo con `MUNDO <ancho> <alto> <fondo> <len>`,
//!   una linea y detras el array de bloques comprimido (deflate) en crudo;
//! - en caliente, al generar o cargar otro nivel, manda
//!   `MUNDO2 <ancho> <alto> <fondo> <len> <sx> <sy> <sz> <yaw>` y el mismo
//!   bloque comprimido, para que todos cambien al mundo del anfitrion a la vez;
//! - el cliente pide `NUEVO <tamano>` o `CARGA` y es el anfitrion quien genera
//!   o carga el nivel y reparte el resultado;
//! - la piel de cada jugador viaja como `PIEL <id> <len>` y detras `len`
//!   bytes RGBA 64x32 en crudo (0 = volver a la skin por defecto); el
//!   anfitrion la guarda y la reparte a todos, y al entrar un cliente nuevo
//!   le manda la foto de las pieles actuales;
//! - el chat viaja como `CHAT <texto>` del cliente al anfitrion y como
//!   `CHAT <id> <texto>` del anfitrion a todos (tambien al que lo escribio);
//! - despues van `ENTRA <id> <nombre>`, `M <id> <x> <y> <z> <yaw> <pitch>`,
//!   `B <x> <y> <z> <bloque>`, `SALUD <id> <salud>` y `SALE <id>`;
//! - el puerto de descubrimiento es UDP y solo sirve para que el cliente
//!   encuentre al anfitrion sin escribir ninguna IP.
//!
//! Las sesiones no guardan estado del juego: solo reparten eventos. El motor
//! (`legacy::juego`) los aplica a su nivel y dibuja a los demas jugadores.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Puerto TCP del anfitrion. `RD_RED_PORT` lo cambia (los tests usan 0).
pub const PUERTO: u16 = 45731;
/// Puerto UDP del descubrimiento. `RD_RED_UDP` lo cambia (los tests lo usan).
pub const PUERTO_UDP: u16 = 45732;
const SALUDO: &str = "RUSTIUM";
/// Una linea mas larga que esto es basura: se corta la conexion.
const MAX_LINEA: u64 = 4096;
/// Tope del mundo comprimido o descomprimido que se acepta por el cable.
/// El nivel mas grande del juego (Huge, 512x512x64) son 16 MiB.
const MAX_MUNDO: usize = 64 * 1024 * 1024;
/// Tamano de la piel RGBA 64x64 que viaja por el cable, y el clasico 64x32
/// que siguen mandando clientes antiguos.
const TAM_PIEL: usize = super::pieles::PIEL_RED_BYTES;
const TAM_PIEL_LEGADO: usize = super::pieles::PIEL_RED_BYTES_LEGADO;

fn tam_piel_valido(tam: usize) -> bool {
    tam == 0 || tam == TAM_PIEL || tam == TAM_PIEL_LEGADO
}
/// Tope de caracteres de un mensaje de chat (la entrada del juego ya corta en 100).
const MAX_CHAT: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rol {
    Anfitrion,
    Cliente,
}

/// Otro jugador de la partida. `x`/`y` son las dos coordenadas horizontales y
/// `z` la altura, como en el resto del motor.
#[derive(Clone, Debug, PartialEq)]
pub struct Jugador {
    pub id: u32,
    pub nombre: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// Lo que la red deja en la cola para el motor.
#[derive(Debug)]
pub enum Evento {
    /// Alguien acaba de entrar (o el anfitrion, para el cliente que llega).
    Entra(Jugador),
    /// Posicion y mirada nuevas de alguien.
    Mueve(Jugador),
    /// Un bloque puesto o quitado.
    Bloque((i32, i32, i32), u8),
    /// Alguien se fue.
    Sale(u32),
    /// Salud nueva de alguien (0 = muerto).
    Salud { id: u32, salud: i32 },
    /// Mundo del anfitrion, para reemplazar el del cliente.
    Mundo {
        ancho: usize,
        alto: usize,
        fondo: usize,
        bloques: Vec<u8>,
        /// Punto de aparicion para el cliente: x, y, altura (ojos), yaw.
        spawn: (f32, f32, f32, f32),
    },
    /// Un cliente pidio al anfitrion un nivel nuevo de este tamano (0-2).
    NuevoNivel(u32),
    /// Un cliente pidio al anfitrion cargar su level.dat.
    CargarNivel,
    /// Piel de un jugador: RGBA 64x64 (o 64x32 clasico) en crudo. Vacio = skin por defecto.
    Piel { id: u32, rgba: Vec<u8> },
    /// Mensaje de chat de un jugador (el anfitrion lo reenvia a todos).
    Chat { id: u32, texto: String },
}

struct Par {
    id: u32,
    nombre: String,
    escritura: Mutex<TcpStream>,
}

/// Foto viva del anfitrion: lo que se manda a cada cliente que entra, con el
/// mundo y la posicion actuales del anfitrion (no los del arranque).
struct EstadoAnfitrion {
    ancho: usize,
    alto: usize,
    fondo: usize,
    bloques: Vec<u8>,
    spawn: (f32, f32, f32, f32),
    /// Pieles custom actuales por id (0 = anfitrion). Las que no estan usan
    /// la skin por defecto del jar.
    pieles: HashMap<u32, Vec<u8>>,
}

fn indice_bloque(e: &EstadoAnfitrion, (x, y, z): (i32, i32, i32)) -> Option<usize> {
    if x < 0 || y < 0 || z < 0 {
        return None;
    }
    let (x, y, z) = (x as usize, y as usize, z as usize);
    if x >= e.ancho || y >= e.alto || z >= e.fondo {
        return None;
    }
    Some((z * e.alto + y) * e.ancho + x)
}

/// Envuelve una sesion abierta. Es `Send` y se queda quieta en el App.
pub struct Sesion {
    pub rol: Rol,
    pub id: u32,
    /// Puerto TCP donde escucha el anfitrion (0 en un cliente).
    puerto: u16,
    pares: Arc<Mutex<Vec<Arc<Par>>>>,
    propio: Option<Arc<Mutex<TcpStream>>>,
    rx: Receiver<Evento>,
    /// Copia del emisor para que los hilos del anfitrion puedan dejar eventos.
    tx: Sender<Evento>,
    estado: Option<Arc<Mutex<EstadoAnfitrion>>>,
}

impl Sesion {
    pub fn anfitrion(
        nombre: &str,
        bloques: Vec<u8>,
        ancho: usize,
        alto: usize,
        fondo: usize,
        spawn: (f32, f32, f32, f32),
    ) -> Result<Self, String> {
        let sesion = Self::abrir(puerto_tcp(), nombre, bloques, ancho, alto, fondo, spawn)?;
        anunciar(sesion.puerto);
        Ok(sesion)
    }

    /// Anfitrion en un puerto concreto (0 = el que libre el sistema) y sin
    /// responder por UDP: los tests de loopback no dependen de variables de
    /// entorno globales.
    pub fn anfitrion_en(
        puerto: u16,
        nombre: &str,
        bloques: Vec<u8>,
        ancho: usize,
        alto: usize,
        fondo: usize,
        spawn: (f32, f32, f32, f32),
    ) -> Result<Self, String> {
        Self::abrir(puerto, nombre, bloques, ancho, alto, fondo, spawn)
    }

    fn abrir(
        puerto: u16,
        nombre: &str,
        bloques: Vec<u8>,
        ancho: usize,
        alto: usize,
        fondo: usize,
        spawn: (f32, f32, f32, f32),
    ) -> Result<Self, String> {
        let oyente = TcpListener::bind((Ipv4Addr::UNSPECIFIED, puerto))
            .map_err(|e| format!("no puedo abrir el puerto {puerto}: {e}"))?;
        let puerto = oyente.local_addr().map_err(|e| e.to_string())?.port();
        let (tx, rx) = std::sync::mpsc::channel();
        let nombre_anfitrion = limpiar_nombre(nombre);
        let pares: Arc<Mutex<Vec<Arc<Par>>>> = Arc::new(Mutex::new(Vec::new()));
        let siguiente = Arc::new(Mutex::new(1u32));
        let estado = Arc::new(Mutex::new(EstadoAnfitrion {
            ancho,
            alto,
            fondo,
            bloques,
            spawn,
            pieles: HashMap::new(),
        }));

        // Hilo que acepta clientes.
        {
            let tx = tx.clone();
            let pares = pares.clone();
            let siguiente = siguiente.clone();
            let estado = estado.clone();
            std::thread::spawn(move || {
                for flujo in oyente.incoming() {
                    let Ok(flujo) = flujo else { continue };
                    let _ = flujo.set_nodelay(true);
                    let Ok(lectura) = flujo.try_clone() else { continue };
                    let mut lector = BufReader::new(lectura);
                    let mut linea = String::new();
                    if lector.by_ref().take(MAX_LINEA).read_line(&mut linea).is_err() {
                        continue;
                    }
                    let Some(nombre) = linea.trim().strip_prefix("HOLA ") else {
                        continue;
                    };
                    let nombre = limpiar_nombre(nombre);
                    let id = {
                        let mut n = siguiente.lock().unwrap();
                        let id = *n;
                        *n += 1;
                        id
                    };
                    remsg(format!("anfitrion: entra {nombre} id={id}"));
                    // El socket aceptado es el de escritura; el de lectura es el
                    // duplicado. Asi no queda ningun duplicado suelto que cerrar.
                    let escritura = flujo;
                    let par = Arc::new(Par {
                        id,
                        nombre: nombre.clone(),
                        escritura: Mutex::new(escritura),
                    });
                    // La foto actual y el alta en `pares` van bajo el mismo
                    // candado que `nuevo_mundo`: o el cliente recibe el mundo
                    // viejo y luego el MUNDO2, o directamente la foto nueva.
                    {
                        let e = estado.lock().unwrap();
                        let mundo = comprimir(&e.bloques);
                        let spawn_linea = format!(
                            "SPAWN {:.3} {:.3} {:.3} {:.2}\n",
                            e.spawn.0, e.spawn.1, e.spawn.2, e.spawn.3
                        );
                        let mut lista = pares.lock().unwrap();
                        // El nuevo recibe el mundo y los que ya estaban.
                        let cabecera = format!(
                            "TU {id}\nMUNDO {} {} {} {}\n",
                            e.ancho,
                            e.alto,
                            e.fondo,
                            mundo.len()
                        );
                        // El mundo va justo despues de su linea; las pieles
                        // actuales y los ENTRA, detras.
                        let mut pieles_bytes = Vec::new();
                        let mut entradas: Vec<(u32, &Vec<u8>)> =
                            e.pieles.iter().map(|(id, rgba)| (*id, rgba)).collect();
                        entradas.sort_by_key(|(id, _)| *id);
                        for (pid, rgba) in entradas {
                            pieles_bytes
                                .extend_from_slice(format!("PIEL {pid} {}\n", rgba.len()).as_bytes());
                            pieles_bytes.extend_from_slice(rgba);
                        }
                        let mut extra = format!("ENTRA 0 {nombre_anfitrion}\n");
                        for p in lista.iter() {
                            extra.push_str(&format!("ENTRA {} {}\n", p.id, p.nombre));
                        }
                        let mut flujo = par.escritura.lock().unwrap();
                        if flujo.write_all(cabecera.as_bytes()).is_err() {
                            continue;
                        }
                        if flujo.write_all(&mundo).is_err() {
                            continue;
                        }
                        // La aparicion va pegada al mundo, antes de las pieles
                        // y de los ENTRA.
                        if flujo.write_all(spawn_linea.as_bytes()).is_err() {
                            continue;
                        }
                        if flujo.write_all(&pieles_bytes).is_err() {
                            continue;
                        }
                        if flujo.write_all(extra.as_bytes()).is_err() {
                            continue;
                        }
                        let _ = flujo.flush();
                        // Y los demas saben que llego.
                        for p in lista.iter() {
                            let mut w = p.escritura.lock().unwrap();
                            let _ = writeln!(w, "ENTRA {id} {nombre}");
                        }
                        lista.push(par.clone());
                    }
                    let _ = tx.send(Evento::Entra(Jugador {
                        id,
                        nombre,
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                        yaw: 0.0,
                        pitch: 0.0,
                    }));
                    // Hilo que lee a este cliente.
                    let tx = tx.clone();
                    let pares = pares.clone();
                    let estado = estado.clone();
                    std::thread::spawn(move || {
                        let mut fin = "eof".to_string();
                        let mut m_n = 0u32;
                        let mut linea = String::new();
                        loop {
                            linea.clear();
                            match lector.read_line(&mut linea) {
                                Ok(0) => break,
                                Ok(_) => {}
                                Err(e) => {
                                    fin = format!("error {e}");
                                    break;
                                }
                            }
                            if linea.len() as u64 > MAX_LINEA {
                                fin = "linea demasiado larga".to_string();
                                break;
                            }
                            let texto = linea.trim();
                            // PIEL trae detras bytes binarios en crudo: se leen
                            // aqui antes de volver al modo de lineas.
                            if texto.starts_with("PIEL ") {
                                let Some((_, tam)) = leer_piel(texto) else {
                                    remsg("anfitrion: PIEL mal formado".to_string());
                                    continue;
                                };
                                if !tam_piel_valido(tam) {
                                    fin = format!("piel de tamano raro: {tam}");
                                    break;
                                }
                                let mut rgba = vec![0u8; tam];
                                if tam > 0 {
                                    if let Err(e) = lector.read_exact(&mut rgba) {
                                        fin = format!("error leyendo piel: {e}");
                                        break;
                                    }
                                }
                                if let Ok(mut e) = estado.lock() {
                                    if rgba.is_empty() {
                                        e.pieles.remove(&par.id);
                                    } else {
                                        e.pieles.insert(par.id, rgba.clone());
                                    }
                                }
                                remsg(format!(
                                    "anfitrion: piel de {} = {} bytes",
                                    par.id, tam
                                ));
                                difundir_piel(&pares, par.id, &rgba);
                                let _ = tx.send(Evento::Piel { id: par.id, rgba });
                                continue;
                            }
                            if let Some(resto) = texto.strip_prefix("CHAT ") {
                                let texto = limpiar_chat(resto);
                                if texto.is_empty() {
                                    continue;
                                }
                                let linea = format!("CHAT {} {}", par.id, texto);
                                difundir(&pares, par.id, &linea, true);
                                let _ = tx.send(Evento::Chat { id: par.id, texto });
                                continue;
                            }
                            match leer_linea(texto) {
                                Some(Linea::Mueve(j)) => {
                                    difundir(&pares, par.id, texto, false);
                                    m_n = m_n.wrapping_add(1);
                                    if m_n % 10 == 0 {
                                        remsg(format!(
                                            "anfitrion: M de {} en ({:.1}, {:.1}, {:.1})",
                                            par.id, j.x, j.y, j.z
                                        ));
                                    }
                                    let _ = tx.send(Evento::Mueve(j));
                                }
                                Some(Linea::Bloque(p, b)) => {
                                    difundir(&pares, par.id, texto, false);
                                    remsg(format!(
                                        "anfitrion: bloque de {} {:?} = {}",
                                        par.id, p, b
                                    ));
                                    if let Ok(mut e) = estado.lock() {
                                        if let Some(i) = indice_bloque(&e, p) {
                                            e.bloques[i] = b;
                                        }
                                    }
                                    let _ = tx.send(Evento::Bloque(p, b));
                                }
                                Some(Linea::Salud { id: _, salud }) => {
                                    remsg(format!(
                                        "anfitrion: salud de {} = {}",
                                        par.id, salud
                                    ));
                                    let linea = format!("SALUD {} {}", par.id, salud);
                                    difundir(&pares, par.id, &linea, false);
                                    let _ = tx.send(Evento::Salud { id: par.id, salud });
                                }
                                Some(Linea::Nuevo(tamano)) => {
                                    remsg(format!(
                                        "anfitrion: {} pide nivel nuevo ({tamano})",
                                        par.id
                                    ));
                                    let _ = tx.send(Evento::NuevoNivel(tamano));
                                }
                                Some(Linea::Carga) => {
                                    remsg(format!(
                                        "anfitrion: {} pide cargar level.dat",
                                        par.id
                                    ));
                                    let _ = tx.send(Evento::CargarNivel);
                                }
                                Some(Linea::Sale(_)) | None => break,
                                _ => {}
                            }
                        }
                        remsg(format!("anfitrion: fin del lector de {} ({fin})", par.id));
                        quitar(&pares, par.id);
                        let _ = tx.send(Evento::Sale(par.id));
                    });
                }
            });
        }
        Ok(Sesion {
            rol: Rol::Anfitrion,
            id: 0,
            puerto,
            pares,
            propio: None,
            rx,
            tx,
            estado: Some(estado),
        })
    }

    /// Entra a una partida. Sin direccion busca al anfitrion en la red local.
    pub fn unir(nombre: &str, destino: Option<SocketAddr>) -> Result<Self, String> {
        let destino = match destino {
            Some(d) => d,
            None => descubrir().ok_or_else(|| "no hay partidas en la red local".to_string())?,
        };
        let flujo = TcpStream::connect(destino).map_err(|e| format!("no puedo conectar a {destino}: {e}"))?;
        let _ = flujo.set_nodelay(true);
        let nombre = limpiar_nombre(nombre);
        // El socket conectado escribe; el de lectura es su duplicado. Antes se
        // duplicaban los dos y se soltaba el original, y en Windows ese cierre
        // con datos pendientes mandaba un RST que tiraba la partida.
        let mut escritura = flujo;
        escritura
            .set_nodelay(true)
            .map_err(|e| e.to_string())?;
        writeln!(escritura, "HOLA {nombre}").map_err(|e| e.to_string())?;
        let mut lector = BufReader::new(escritura.try_clone().map_err(|e| e.to_string())?);
        // TU <id>
        let mut linea = String::new();
        lector.read_line(&mut linea).map_err(|e| e.to_string())?;
        let id: u32 = linea
            .trim()
            .strip_prefix("TU ")
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| format!("respuesta inesperada: {}", linea.trim()))?;
        // MUNDO <ancho> <alto> <fondo> + bloques comprimidos.
        let mut linea = String::new();
        lector.read_line(&mut linea).map_err(|e| e.to_string())?;
        let campos: Vec<usize> = linea
            .trim()
            .strip_prefix("MUNDO ")
            .ok_or_else(|| format!("respuesta inesperada: {}", linea.trim()))?
            .split(' ')
            .filter_map(|v| v.parse().ok())
            .collect();
        if campos.len() != 4 {
            return Err("mundo sin dimensiones".to_string());
        }
        let (ancho, alto, fondo, tamano) = (campos[0], campos[1], campos[2], campos[3]);
        if ancho == 0 || alto == 0 || fondo == 0 || tamano > MAX_MUNDO {
            return Err("mundo sin dimensiones validas".to_string());
        }
        let esperado = ancho
            .checked_mul(alto)
            .and_then(|v| v.checked_mul(fondo))
            .filter(|&v| v > 0 && v <= MAX_MUNDO)
            .ok_or_else(|| "mundo de tamano desmedido".to_string())?;
        // El mundo llega comprimido y con su tamano delante, porque un flujo
        // deflate no dice donde acaba.
        let mut comprimido = vec![0u8; tamano];
        lector.read_exact(&mut comprimido).map_err(|e| e.to_string())?;
        let zip = descomprimir(&comprimido, esperado)?;
        // SPAWN x y z yaw: donde aparece este cliente en el mundo del anfitrion.
        let mut linea = String::new();
        lector.read_line(&mut linea).map_err(|e| e.to_string())?;
        let spawn = match leer_linea(linea.trim()) {
            Some(Linea::Spawn(x, y, z, yaw)) => (x, y, z, yaw),
            _ => return Err(format!("respuesta inesperada: {}", linea.trim())),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let salida = Arc::new(Mutex::new(escritura));
        {
            let tx = tx.clone();
            let salida = salida.clone();
            std::thread::spawn(move || {
                let mut fin = "eof".to_string();
                let mut linea = String::new();
                loop {
                    linea.clear();
                    match lector.read_line(&mut linea) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(e) => {
                            fin = format!("error {e}");
                            break;
                        }
                    }
                    if linea.len() as u64 > MAX_LINEA {
                        fin = "linea demasiado larga".to_string();
                        break;
                    }
                    let texto = linea.trim();
                    // MUNDO2 trae detras bytes binarios en crudo: se leen aqui
                    // antes de volver al modo de lineas.
                    if texto.starts_with("MUNDO2 ") {
                        let Some((ancho, alto2, fondo2, tamano, spawn)) = leer_mundo2(texto) else {
                            remsg("cliente: MUNDO2 mal formado".to_string());
                            continue;
                        };
                        if tamano > MAX_MUNDO {
                            fin = format!("mundo demasiado grande en el cable: {tamano}");
                            break;
                        }
                        let mut comprimido = vec![0u8; tamano];
                        if let Err(e) = lector.read_exact(&mut comprimido) {
                            fin = format!("error leyendo mundo: {e}");
                            break;
                        }
                        let esperado = ancho
                            .saturating_mul(alto2)
                            .saturating_mul(fondo2);
                        match descomprimir(&comprimido, esperado) {
                            Ok(bloques) => {
                                let _ = tx.send(Evento::Mundo {
                                    ancho,
                                    alto: alto2,
                                    fondo: fondo2,
                                    bloques,
                                    spawn,
                                });
                            }
                            Err(e) => remsg(format!("cliente: mundo nuevo malo: {e}")),
                        }
                        continue;
                    }
                    if texto.starts_with("PIEL ") {
                        let Some((id, tam)) = leer_piel(texto) else {
                            remsg("cliente: PIEL mal formado".to_string());
                            continue;
                        };
                        if !tam_piel_valido(tam) {
                            fin = format!("piel de tamano raro: {tam}");
                            break;
                        }
                        let mut rgba = vec![0u8; tam];
                        if tam > 0 {
                            if let Err(e) = lector.read_exact(&mut rgba) {
                                fin = format!("error leyendo piel: {e}");
                                break;
                            }
                        }
                        let _ = tx.send(Evento::Piel { id, rgba });
                        continue;
                    }
                    if let Some((id, texto)) = leer_chat(texto) {
                        let _ = tx.send(Evento::Chat { id, texto });
                        continue;
                    }
                    match leer_linea(texto) {
                        Some(Linea::Entra(j)) => {
                            let _ = tx.send(Evento::Entra(j));
                        }
                        Some(Linea::Mueve(j)) => {
                            let _ = tx.send(Evento::Mueve(j));
                        }
                        Some(Linea::Bloque(p, b)) => {
                            let _ = tx.send(Evento::Bloque(p, b));
                        }
                        Some(Linea::Salud { id, salud }) => {
                            let _ = tx.send(Evento::Salud { id, salud });
                        }
                        // SALE <id> es que otro jugador se fue: se le quita
                        // de la lista sin cortar la conexion con el anfitrion.
                        Some(Linea::Sale(Some(id))) => {
                            let _ = tx.send(Evento::Sale(id));
                        }
                        Some(Linea::Sale(None)) => {}
                        _ => {}
                    }
                }
                remsg(format!("cliente: fin del lector ({fin})"));
                // Si el anfitrion cierra, el cliente se queda sin partida pero
                // el juego sigue: no hay error que enseñar.
                drop(salida);
                let _ = tx.send(Evento::Sale(0));
            });
        }
        let sesion = Sesion {
            rol: Rol::Cliente,
            id,
            puerto: 0,
            pares: Arc::new(Mutex::new(Vec::new())),
            propio: Some(salida),
            rx,
            tx,
            estado: None,
        };
        let _ = sesion.tx.send(Evento::Mundo {
            ancho,
            alto,
            fondo,
            bloques: zip,
            spawn,
        });
        Ok(sesion)
    }

    /// Puerto TCP donde escucha este anfitrion (util para loopback y tests).
    pub fn puerto_local(&self) -> u16 {
        self.puerto
    }

    /// Saca todo lo que llego desde la ultima llamada.
    pub fn eventos(&self) -> Vec<Evento> {
        let mut out = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(e) => out.push(e),
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        out
    }

    /// Manda una linea a quien toque: el cliente a su anfitrion y el anfitrion
    /// a todos menos a `salvo`.
    fn repartir(&self, linea: &str, salvo: Option<u32>) {
        let bytes = format!("{linea}\n");
        match self.rol {
            Rol::Cliente => {
                if let Some(s) = &self.propio {
                    let mut w = s.lock().unwrap();
                    let r = w.write_all(bytes.as_bytes()).and_then(|_| w.flush());
                    if std::env::var_os("RD_RED_DEBUG").is_some() && r.is_err() {
                    }
                }
            }
            Rol::Anfitrion => {
                let lista = self.pares.lock().unwrap();
                for p in lista.iter() {
                    if Some(p.id) == salvo {
                        continue;
                    }
                    let mut w = p.escritura.lock().unwrap();
                    let r = w.write_all(bytes.as_bytes()).and_then(|_| w.flush());
                    if let Err(e) = r {
                        remsg(format!("anfitrion: no pude escribir a {}: {e}", p.id));
                    }
                }
            }
        }
    }

    pub fn mueve(&self, jugador: &Jugador) {
        // La posicion del anfitrion es la referencia para el SPAWN que recibe
        // el proximo cliente, aunque el anfitrion se haya movido mientras tanto.
        if self.rol == Rol::Anfitrion && jugador.id == self.id {
            if let Some(est) = &self.estado {
                if let Ok(mut e) = est.lock() {
                    e.spawn = (jugador.x, jugador.y, jugador.z, jugador.yaw);
                }
            }
        }
        self.repartir(
            &format!(
                "M {} {:.3} {:.3} {:.3} {:.2} {:.2}",
                jugador.id, jugador.x, jugador.y, jugador.z, jugador.yaw, jugador.pitch
            ),
            Some(jugador.id),
        );
    }

    pub fn bloque(&self, (x, y, z): (i32, i32, i32), id: u8) {
        if self.rol == Rol::Anfitrion {
            if let Some(est) = &self.estado {
                if let Ok(mut e) = est.lock() {
                    if let Some(i) = indice_bloque(&e, (x, y, z)) {
                        e.bloques[i] = id;
                    }
                }
            }
        }
        self.repartir(&format!("B {x} {y} {z} {id}"), None);
    }

    /// El anfitrion cambio muchos bloques de golpe (filtros del juego):
    /// actualiza la copia que se manda a los clientes que entren despues.
    pub fn mundo(&self, bloques: &[u8]) {
        if self.rol == Rol::Anfitrion {
            if let Some(est) = &self.estado {
                if let Ok(mut e) = est.lock() {
                    if e.bloques.len() == bloques.len() {
                        e.bloques.copy_from_slice(bloques);
                    }
                }
            }
        }
    }

    /// La salud propia viaja a los demas; el anfitrion la reenvia a todos sus
    /// clientes y el cliente se la manda al anfitrion.
    pub fn salud(&self, id: u32, salud: i32) {
        match self.rol {
            Rol::Cliente => self.repartir(&format!("SALUD {id} {salud}"), None),
            Rol::Anfitrion => self.repartir(&format!("SALUD {id} {salud}"), Some(id)),
        }
    }

    /// El cliente pide al anfitrion que genere un nivel nuevo; el anfitrion
    /// manda despues el mundo con `nuevo_mundo`.
    pub fn pedir_nivel(&self, tamano: u32) {
        if self.rol == Rol::Cliente {
            self.repartir(&format!("NUEVO {}", tamano.min(2)), None);
        }
    }

    /// El cliente pide al anfitrion que cargue su level.dat.
    pub fn pedir_carga(&self) {
        if self.rol == Rol::Cliente {
            self.repartir("CARGA", None);
        }
    }

    /// Manda un mensaje de chat. El cliente se lo pasa al anfitrion, que lo
    /// reparte a todos con su id; el anfitrion lo reparte directamente como
    /// `CHAT 0 <texto>`. El texto se limpia y se corta en `MAX_CHAT`.
    pub fn chat(&self, texto: &str) {
        let texto = limpiar_chat(texto);
        if texto.is_empty() {
            return;
        }
        match self.rol {
            Rol::Cliente => self.repartir(&format!("CHAT {texto}"), None),
            Rol::Anfitrion => self.repartir(&format!("CHAT 0 {texto}"), None),
        }
    }

    /// La piel del jugador viaja a los demas. El cliente la manda al
    /// anfitrion; el anfitrion la guarda en la foto y la reparte a todos los
    /// clientes, incluido el que la mando, para que el propio jugador tambien
    /// la aplique si cambia. `rgba` vacio vuelve a la skin por defecto.
    pub fn piel(&self, id: u32, rgba: &[u8]) {
        if !tam_piel_valido(rgba.len()) {
            return;
        }
        match self.rol {
            Rol::Cliente => {
                if let Some(s) = &self.propio {
                    let mut msg = format!("PIEL {id} {}\n", rgba.len()).into_bytes();
                    msg.extend_from_slice(rgba);
                    let mut w = s.lock().unwrap();
                    let _ = w.write_all(&msg).and_then(|_| w.flush());
                }
            }
            Rol::Anfitrion => {
                if let Some(est) = &self.estado {
                    if let Ok(mut e) = est.lock() {
                        if rgba.is_empty() {
                            e.pieles.remove(&id);
                        } else {
                            e.pieles.insert(id, rgba.to_vec());
                        }
                    }
                }
                difundir_piel(&self.pares, id, rgba);
            }
        }
    }

    /// El anfitrion cambio de nivel (New level / Load level): actualiza la
    /// foto para los que entren despues y manda el mundo entero a los que ya
    /// estan. El mundo del anfitrion es el que manda.
    pub fn nuevo_mundo(
        &self,
        bloques: &[u8],
        ancho: usize,
        alto: usize,
        fondo: usize,
        spawn: (f32, f32, f32, f32),
    ) {
        if self.rol != Rol::Anfitrion {
            return;
        }
        let Some(estado) = &self.estado else {
            return;
        };
        let esperado = ancho
            .checked_mul(alto)
            .and_then(|v| v.checked_mul(fondo))
            .unwrap_or(0);
        if esperado == 0 || esperado != bloques.len() {
            remsg(format!(
                "anfitrion: mundo nuevo invalido ({}x{}x{}, {} bytes)",
                ancho, alto, fondo, bloques.len()
            ));
            return;
        }
        // Mismo orden de candados que el hilo que acepta: estado y luego pares.
        let mut e = estado.lock().unwrap();
        e.ancho = ancho;
        e.alto = alto;
        e.fondo = fondo;
        e.bloques.clear();
        e.bloques.extend_from_slice(bloques);
        e.spawn = spawn;
        let mundo = comprimir(&e.bloques);
        let cabecera = format!(
            "MUNDO2 {ancho} {alto} {fondo} {} {:.3} {:.3} {:.3} {:.2}\n",
            mundo.len(),
            spawn.0,
            spawn.1,
            spawn.2,
            spawn.3
        );
        let lista = self.pares.lock().unwrap();
        for p in lista.iter() {
            let mut w = p.escritura.lock().unwrap();
            let r = w
                .write_all(cabecera.as_bytes())
                .and_then(|_| w.write_all(&mundo))
                .and_then(|_| w.flush());
            if let Err(err) = r {
                remsg(format!(
                    "anfitrion: no pude mandar el mundo nuevo a {}: {err}",
                    p.id
                ));
            }
        }
    }
}

impl Drop for Sesion {
    /// Al cerrar el juego se suelta el socket: si no, el hilo que lee sigue
    /// vivo con su copia y el otro lado nunca ve la desconexion.
    fn drop(&mut self) {
        remsg(format!("drop de la sesion {:?} id={}", self.rol, self.id));
        let apagar = |flujo: &Mutex<TcpStream>| {
            if let Ok(s) = flujo.lock() {
                let _ = s.shutdown(std::net::Shutdown::Both);
            }
        };
        if let Some(s) = &self.propio {
            apagar(s);
        }
        if let Ok(lista) = self.pares.lock() {
            for p in lista.iter() {
                apagar(&p.escritura);
            }
        }
    }
}

fn remsg(txt: String) {
    if std::env::var_os("RD_RED_DEBUG").is_some() {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        eprintln!("RED {ms} {txt}");
    }
}

fn limpiar_nombre(nombre: &str) -> String {
    let n: String = nombre
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(16)
        .collect();
    if n.is_empty() {
        "Jugador".to_string()
    } else {
        n
    }
}

/// Texto de chat seguro para una linea del protocolo: los controles (incluidos
/// `\n` y `\r`) pasan a espacio y se corta en `MAX_CHAT` caracteres.
pub fn limpiar_chat(texto: &str) -> String {
    let mut out: String = texto
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_CHAT)
        .collect();
    while out.ends_with(' ') {
        out.pop();
    }
    out.trim_start().to_string()
}

fn puerto_tcp() -> u16 {
    std::env::var("RD_RED_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(PUERTO)
}

fn puerto_udp() -> u16 {
    std::env::var("RD_RED_UDP")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(PUERTO_UDP)
}

/// Responde a los `RUSTIUM` de la red local con el puerto del anfitrion.
fn anunciar(puerto: u16) {
    let Ok(sock) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, puerto_udp())) else {
        return;
    };
    let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
    std::thread::spawn(move || {
        let mut buf = [0u8; 64];
        loop {
            let Ok((n, origen)) = sock.recv_from(&mut buf) else {
                continue;
            };
            if buf[..n].starts_with(SALUDO.as_bytes()) {
                let _ = sock.send_to(format!("{SALUDO} {puerto}").as_bytes(), origen);
            }
        }
    });
}

/// Pregunta a la red local quien tiene una partida. Devuelve el primero que
/// conteste, dentro de segundo y medio.
pub fn descubrir() -> Option<SocketAddr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.set_broadcast(true).ok()?;
    sock.set_read_timeout(Some(Duration::from_millis(500))).ok()?;
    let puerto = puerto_udp();
    for _ in 0..3 {
        let _ = sock.send_to(SALUDO.as_bytes(), (Ipv4Addr::BROADCAST, puerto));
        let inicio = std::time::Instant::now();
        let mut buf = [0u8; 64];
        while inicio.elapsed() < Duration::from_millis(1500) {
            let Ok((n, origen)) = sock.recv_from(&mut buf) else {
                break;
            };
            let texto = String::from_utf8_lossy(&buf[..n]);
            if let Some(p) = texto.strip_prefix(SALUDO) {
                let puerto_tcp: u16 = p.trim().parse().ok()?;
                return Some(SocketAddr::new(origen.ip(), puerto_tcp));
            }
        }
    }
    None
}

enum Linea {
    Mueve(Jugador),
    Bloque((i32, i32, i32), u8),
    Entra(Jugador),
    Salud { id: u32, salud: i32 },
    Spawn(f32, f32, f32, f32),
    Nuevo(u32),
    Carga,
    /// `SALE` sin id (un cliente se va) o `SALE <id>` que manda el anfitrion
    /// cuando otro jugador se desconecta.
    Sale(Option<u32>),
}

fn leer_linea(linea: &str) -> Option<Linea> {
    let mut it = linea.split_whitespace();
    match it.next()? {
        "M" => {
            let id = it.next()?.parse().ok()?;
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            let z = it.next()?.parse().ok()?;
            let yaw = it.next()?.parse().ok()?;
            let pitch = it.next()?.parse().ok()?;
            Some(Linea::Mueve(Jugador {
                id,
                nombre: String::new(),
                x,
                y,
                z,
                yaw,
                pitch,
            }))
        }
        "B" => {
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            let z = it.next()?.parse().ok()?;
            let b = it.next()?.parse().ok()?;
            Some(Linea::Bloque((x, y, z), b))
        }
        "ENTRA" => {
            let id = it.next()?.parse().ok()?;
            let nombre = it.next().unwrap_or("Jugador").to_string();
            Some(Linea::Entra(Jugador {
                id,
                nombre,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                pitch: 0.0,
            }))
        }
        "SALUD" => {
            let id = it.next()?.parse().ok()?;
            let salud = it.next()?.parse().ok()?;
            Some(Linea::Salud { id, salud })
        }
        "SPAWN" => {
            let x = it.next()?.parse().ok()?;
            let y = it.next()?.parse().ok()?;
            let z = it.next()?.parse().ok()?;
            let yaw = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
            Some(Linea::Spawn(x, y, z, yaw))
        }
        "NUEVO" => {
            let tamano = it.next()?.parse::<u32>().ok()?;
            Some(Linea::Nuevo(tamano.min(2)))
        }
        "CARGA" => Some(Linea::Carga),
        "SALE" => Some(Linea::Sale(it.next().and_then(|v| v.parse().ok()))),
        _ => None,
    }
}

/// `CHAT <id> <texto>` tal y como lo reparte el anfitrion.
fn leer_chat(linea: &str) -> Option<(u32, String)> {
    let resto = linea.strip_prefix("CHAT ")?;
    let (id, texto) = resto.split_once(' ')?;
    let id: u32 = id.parse().ok()?;
    let texto = limpiar_chat(texto);
    if texto.is_empty() {
        return None;
    }
    Some((id, texto))
}

/// Cabecera `PIEL <id> <len>` (sin los bytes RGBA que van detras).
fn leer_piel(linea: &str) -> Option<(u32, usize)> {
    let mut it = linea.strip_prefix("PIEL ")?.split_whitespace();
    let id: u32 = it.next()?.parse().ok()?;
    let tam: usize = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((id, tam))
}

/// Cabecera `MUNDO2` (sin los bytes comprimidos que van detras).
fn leer_mundo2(linea: &str) -> Option<(usize, usize, usize, usize, (f32, f32, f32, f32))> {
    let mut it = linea.strip_prefix("MUNDO2 ")?.split_whitespace();
    let ancho: usize = it.next()?.parse().ok()?;
    let alto: usize = it.next()?.parse().ok()?;
    let fondo: usize = it.next()?.parse().ok()?;
    let tamano: usize = it.next()?.parse().ok()?;
    let x: f32 = it.next()?.parse().ok()?;
    let y: f32 = it.next()?.parse().ok()?;
    let z: f32 = it.next()?.parse().ok()?;
    let yaw: f32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if ancho == 0 || alto == 0 || fondo == 0 {
        return None;
    }
    Some((ancho, alto, fondo, tamano, (x, y, z, yaw)))
}

fn descomprimir(comprimido: &[u8], esperado: usize) -> Result<Vec<u8>, String> {
    if esperado == 0 || esperado > MAX_MUNDO {
        return Err(format!("mundo de tamano desmedido: {esperado}"));
    }
    let mut zip = Vec::with_capacity(esperado.min(1024 * 1024));
    let mut dec = flate2::read::DeflateDecoder::new(comprimido);
    dec.read_to_end(&mut zip).map_err(|e| e.to_string())?;
    if zip.len() != esperado {
        return Err(format!("mundo incompleto: {} de {esperado}", zip.len()));
    }
    Ok(zip)
}

fn difundir(pares: &Arc<Mutex<Vec<Arc<Par>>>>, de: u32, linea: &str, incluir: bool) {
    let lista = pares.lock().unwrap();
    for p in lista.iter() {
        if !incluir && p.id == de {
            continue;
        }
        let mut w = p.escritura.lock().unwrap();
        if let Err(e) = writeln!(w, "{linea}").and_then(|_| w.flush()) {
            remsg(format!("anfitrion: fallo al pasar a {}: {e}", p.id));
        }
    }
}

/// Manda una piel a todos los clientes conectados (tambien al que la mando,
/// para que reciba la suya propia confirmada por el anfitrion).
fn difundir_piel(pares: &Arc<Mutex<Vec<Arc<Par>>>>, id: u32, rgba: &[u8]) {
    let mut msg = format!("PIEL {id} {}\n", rgba.len()).into_bytes();
    msg.extend_from_slice(rgba);
    let lista = pares.lock().unwrap();
    for p in lista.iter() {
        let mut w = p.escritura.lock().unwrap();
        if let Err(e) = w.write_all(&msg).and_then(|_| w.flush()) {
            remsg(format!("anfitrion: fallo al pasar piel a {}: {e}", p.id));
        }
    }
}

fn quitar(pares: &Arc<Mutex<Vec<Arc<Par>>>>, id: u32) {
    let mut lista = pares.lock().unwrap();
    lista.retain(|p| p.id != id);
    for p in lista.iter() {
        let mut w = p.escritura.lock().unwrap();
        let _ = writeln!(w, "SALE {id}");
        let _ = w.flush();
    }
}

/// El mundo comprimido tal y como lo manda el anfitrion.
pub fn comprimir(bloques: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::fast());
    let _ = enc.write_all(bloques);
    let _ = enc.finish();
    out
}

/// Direccion pedida a mano (`RD_RED_IP=192.168.1.40` o `ip:puerto`).
/// Direccion pedida a mano (`RD_RED_IP=192.168.1.40`, `ip:puerto` o
/// `host:puerto`).
pub fn direccion_manual() -> Option<SocketAddr> {
    use std::net::ToSocketAddrs;
    let v = std::env::var("RD_RED_IP").ok()?;
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    // `ip:puerto` o `host:puerto`: el puerto va escrito y se resuelve tal cual.
    if let Ok(mut it) = v.to_socket_addrs() {
        if let Some(d) = it.next() {
            return Some(d);
        }
    }
    // IP suelta: el puerto del juego.
    if let Ok(ip) = v.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, PUERTO));
    }
    // `host` sin puerto: se resuelve con el DNS del sistema y el puerto del juego.
    (v, PUERTO).to_socket_addrs().ok()?.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo_prueba() -> Vec<u8> {
        (0..(8 * 8 * 8)).map(|i| i as u8).collect()
    }

    fn espera(nombre: &str, sesion: &Sesion, quiero: impl Fn(&Evento) -> bool, ms: u64) -> Evento {
        let inicio = std::time::Instant::now();
        loop {
            for e in sesion.eventos() {
                if quiero(&e) {
                    return e;
                }
            }
            if inicio.elapsed() > Duration::from_millis(ms) {
                panic!("no llego el evento a tiempo: {nombre}");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn host_loopback(
        bloques: Vec<u8>,
        ancho: usize,
        alto: usize,
        fondo: usize,
        spawn: (f32, f32, f32, f32),
    ) -> (Sesion, SocketAddr) {
        let host = Sesion::anfitrion_en(
            0,
            "Anfitrion",
            bloques,
            ancho,
            alto,
            fondo,
            spawn,
        )
        .unwrap();
        let destino = SocketAddr::from((Ipv4Addr::LOCALHOST, host.puerto_local()));
        (host, destino)
    }

    #[test]
    fn la_conexion_aguanta_un_rato() {
        let (host, destino) = host_loopback(mundo_prueba(), 8, 8, 8, (4.5, 4.5, 7.5, 0.0));
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();
        let mut host_vistos = 0;
        for i in 0..30 {
            cliente.mueve(&Jugador {
                id: cliente.id,
                nombre: "Dani".into(),
                x: i as f32,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                pitch: 0.0,
            });
            std::thread::sleep(Duration::from_millis(100));
            for e in host.eventos() {
                if let Evento::Mueve(j) = e {
                    assert_eq!(j.id, 1);
                    host_vistos += 1;
                }
            }
        }
        assert!(host_vistos >= 25, "solo llegaron {host_vistos} de 30");
    }

    #[test]
    fn mundo_grande_y_latido() {
        let (a, b, c) = (256usize, 64usize, 256usize);
        let mundo: Vec<u8> = (0..a * b * c).map(|i| ((i / 7) % 5) as u8).collect();
        let (host, destino) = host_loopback(mundo, a, b, c, (0.0, 0.0, 0.0, 0.0));
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();
        let mut host_vistos = 0;
        for i in 0..40 {
            cliente.mueve(&Jugador {
                id: cliente.id,
                nombre: "Dani".into(),
                x: i as f32,
                y: 0.0,
                z: 0.0,
                yaw: 0.0,
                pitch: 0.0,
            });
            std::thread::sleep(Duration::from_millis(100));
            for e in host.eventos() {
                if let Evento::Mueve(_) = e {
                    host_vistos += 1;
                }
            }
        }
        assert!(host_vistos >= 30, "solo llegaron {host_vistos} de 40");
    }

    #[test]
    fn comprimir_y_volver() {
        let datos = mundo_prueba();
        let c = comprimir(&datos);
        assert!(!c.is_empty(), "la compresion sale vacia");
        let mut out = Vec::new();
        flate2::read::DeflateDecoder::new(&c[..])
            .read_to_end(&mut out)
            .unwrap();
        assert_eq!(out, datos);
    }

    #[test]
    fn ida_y_vuelta_entre_dos_sesiones() {
        // Puerto libre: se pide al sistema con un oyente temporal y se cierra.
        let libre = {
            let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            l.local_addr().unwrap().port()
        };
        let udp = {
            let u = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
            u.local_addr().unwrap().port()
        };
        std::env::set_var("RD_RED_PORT", libre.to_string());
        std::env::set_var("RD_RED_UDP", udp.to_string());

        let host = Sesion::anfitrion(
            "Anfitrion",
            mundo_prueba(),
            8,
            8,
            8,
            (12.5, 20.5, 30.5, 90.0),
        )
        .unwrap();
        let destino = SocketAddr::from((Ipv4Addr::LOCALHOST, libre));
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();

        // El cliente recibe el mundo entero con su punto de aparicion.
        let mundo = espera("paso", &cliente, |e| matches!(e, Evento::Mundo { .. }), 2000);
        match mundo {
            Evento::Mundo { ancho, alto, fondo, bloques, spawn } => {
                assert_eq!((ancho, alto, fondo), (8, 8, 8));
                assert_eq!(bloques, mundo_prueba());
                assert_eq!(spawn, (12.5, 20.5, 30.5, 90.0));
            }
            _ => unreachable!(),
        }
        // Y el anfitrion ve el nombre del que entra.
        let entra = espera("paso", &host, |e| matches!(e, Evento::Entra(_)), 2000);
        match entra {
            Evento::Entra(j) => assert_eq!(j.nombre, "Dani"),
            _ => unreachable!(),
        }

        // Posicion del cliente al anfitrion.
        let cliente_id = cliente.id;
        cliente.mueve(&Jugador {
            id: cliente_id,
            nombre: "Dani".into(),
            x: 10.0,
            y: 20.0,
            z: 30.0,
            yaw: 45.0,
            pitch: -10.0,
        });
        let mov = espera("paso", &host, |e| matches!(e, Evento::Mueve(_)), 2000);
        match mov {
            Evento::Mueve(j) => {
                assert_eq!((j.x, j.y, j.z), (10.0, 20.0, 30.0));
                assert_eq!((j.yaw, j.pitch), (45.0, -10.0));
            }
            _ => unreachable!(),
        }

        // Bloque del anfitrion a los clientes.
        host.bloque((3, 4, 5), 2);
        let b = espera("paso", &cliente, |e| matches!(e, Evento::Bloque(..)), 2000);
        match b {
            Evento::Bloque(p, id) => assert_eq!((p, id), ((3, 4, 5), 2)),
            _ => unreachable!(),
        }

        // El bloque del cliente tambien llega al anfitrion.
        cliente.bloque((6, 7, 8), 3);
        let b = espera("paso", &host, |e| matches!(e, Evento::Bloque(..)), 2000);
        match b {
            Evento::Bloque(p, id) => assert_eq!((p, id), ((6, 7, 8), 3)),
            _ => unreachable!(),
        }

        // La salud del cliente llega al anfitrion y la del anfitrion al cliente.
        cliente.salud(cliente_id, 14);
        let s = espera("paso", &host, |e| matches!(e, Evento::Salud { .. }), 2000);
        match s {
            Evento::Salud { id, salud } => assert_eq!((id, salud), (cliente_id, 14)),
            _ => unreachable!(),
        }
        host.salud(0, 7);
        let s = espera("paso", &cliente, |e| matches!(e, Evento::Salud { .. }), 2000);
        match s {
            Evento::Salud { id, salud } => assert_eq!((id, salud), (0, 7)),
            _ => unreachable!(),
        }

        // Al irse, el anfitrion lo nota.
        drop(cliente);
        let sale = espera("paso", &host, |e| matches!(e, Evento::Sale(_)), 3000);
        match sale {
            Evento::Sale(id) => assert_eq!(id, cliente_id),
            _ => unreachable!(),
        }

        // Y el descubrimiento por red local encuentra al anfitrion mientras
        // siga abierto (el UDP responde desde el mismo puerto).
        let encontrado = descubrir();
        assert!(encontrado.is_some(), "la red local no encontro la partida");
    }

    #[test]
    fn peticiones_de_nivel_y_mundo_nuevo_por_red() {
        let (host, destino) = host_loopback(mundo_prueba(), 8, 8, 8, (4.5, 4.5, 7.5, 0.0));
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();
        let inicial = espera("mundo inicial", &cliente, |e| matches!(e, Evento::Mundo { .. }), 2000);
        match inicial {
            Evento::Mundo { ancho, alto, fondo, bloques, spawn } => {
                assert_eq!((ancho, alto, fondo), (8, 8, 8));
                assert_eq!(bloques, mundo_prueba());
                assert_eq!(spawn, (4.5, 4.5, 7.5, 0.0));
            }
            _ => unreachable!(),
        }
        let _ = espera("entra", &host, |e| matches!(e, Evento::Entra(_)), 2000);

        cliente.pedir_nivel(1);
        let pide = espera("peticion de nivel", &host, |e| matches!(e, Evento::NuevoNivel(_)), 2000);
        match pide {
            Evento::NuevoNivel(tamano) => assert_eq!(tamano, 1),
            _ => unreachable!(),
        }
        cliente.pedir_carga();
        let carga = espera("peticion de carga", &host, |e| matches!(e, Evento::CargarNivel), 2000);
        assert!(matches!(carga, Evento::CargarNivel));

        // El anfitrion cambia el mundo en caliente: el cliente conectado lo
        // recibe entero, con dimensiones, bloques y punto de aparicion.
        let nuevos: Vec<u8> = (0..(4 * 4 * 4)).map(|i| ((i * 3) % 7) as u8).collect();
        host.nuevo_mundo(&nuevos, 4, 4, 4, (1.5, 2.5, 3.5, 45.0));
        let mut recibido = None;
        let inicio = std::time::Instant::now();
        while inicio.elapsed() < Duration::from_millis(2000) {
            for e in cliente.eventos() {
                if let Evento::Mundo { ancho, alto, fondo, bloques, spawn } = e {
                    recibido = Some((ancho, alto, fondo, bloques, spawn));
                }
            }
            if recibido.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let (ancho, alto, fondo, bloques, spawn) = recibido.expect("no llego el MUNDO2");
        assert_eq!((ancho, alto, fondo), (4, 4, 4));
        assert_eq!(bloques, nuevos);
        assert_eq!(spawn, (1.5, 2.5, 3.5, 45.0));

        // Un cliente que entra despues recibe ya el mundo nuevo del anfitrion.
        let tarde = Sesion::unir("Tarde", Some(destino)).unwrap();
        let tardio = espera("mundo tardio", &tarde, |e| matches!(e, Evento::Mundo { .. }), 2000);
        match tardio {
            Evento::Mundo { ancho, alto, fondo, bloques, spawn } => {
                assert_eq!((ancho, alto, fondo), (4, 4, 4));
                assert_eq!(bloques, nuevos);
                assert_eq!(spawn, (1.5, 2.5, 3.5, 45.0));
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn las_pieles_custom_viajan_y_entran_en_la_foto_del_anfitrion() {
        let (host, destino) = host_loopback(mundo_prueba(), 8, 8, 8, (4.5, 4.5, 7.5, 0.0));
        let piel_host = vec![11u8; TAM_PIEL];
        let piel_cli = vec![22u8; TAM_PIEL];
        let piel_tarde = vec![33u8; TAM_PIEL];
        host.piel(0, &piel_host);

        // El cliente que entra recibe la piel del anfitrion en la foto.
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();
        let e = espera("piel host", &cliente, |e| matches!(e, Evento::Piel { id: 0, .. }), 2000);
        match e {
            Evento::Piel { id, rgba } => {
                assert_eq!(id, 0);
                assert_eq!(rgba, piel_host);
            }
            _ => unreachable!(),
        }

        // El cliente manda la suya: recibe el eco y el anfitrion tambien.
        let id_cli = cliente.id;
        cliente.piel(id_cli, &piel_cli);
        let eco = espera(
            "eco piel cliente",
            &cliente,
            |e| matches!(e, Evento::Piel { id, .. } if *id == id_cli),
            2000,
        );
        match eco {
            Evento::Piel { id, rgba } => {
                assert_eq!(id, id_cli);
                assert_eq!(rgba, piel_cli);
            }
            _ => unreachable!(),
        }
        let en_host = espera(
            "piel cliente host",
            &host,
            |e| matches!(e, Evento::Piel { id, .. } if *id == id_cli),
            2000,
        );
        match en_host {
            Evento::Piel { rgba, .. } => assert_eq!(rgba, piel_cli),
            _ => unreachable!(),
        }

        // Un cliente que entra despues recibe las dos pieles actuales.
        let tarde = Sesion::unir("Tarde", Some(destino)).unwrap();
        let mut pieles = HashMap::new();
        let inicio = std::time::Instant::now();
        while inicio.elapsed() < Duration::from_millis(2000) && pieles.len() < 2 {
            for e in tarde.eventos() {
                if let Evento::Piel { id, rgba } = e {
                    pieles.insert(id, rgba);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(pieles.get(&0), Some(&piel_host));
        assert_eq!(pieles.get(&id_cli), Some(&piel_cli));

        // Una piel de tamano invalido se ignora sin cortar la conexion.
        tarde.piel(tarde.id, &piel_tarde[..10]);
        tarde.piel(tarde.id, &piel_tarde);
        let bueno = espera(
            "piel tardia",
            &host,
            |e| matches!(e, Evento::Piel { id, .. } if *id == tarde.id),
            2000,
        );
        match bueno {
            Evento::Piel { rgba, .. } => assert_eq!(rgba, piel_tarde),
            _ => unreachable!(),
        }
    }

    #[test]
    fn el_chat_del_anfitrion_y_del_cliente_llega_a_todos() {
        let (host, destino) = host_loopback(mundo_prueba(), 8, 8, 8, (4.5, 4.5, 7.5, 0.0));
        let cliente = Sesion::unir("Dani", Some(destino)).unwrap();
        let _ = espera("mundo cliente", &cliente, |e| matches!(e, Evento::Mundo { .. }), 2000);
        let _ = espera("entra host", &host, |e| matches!(e, Evento::Entra(_)), 2000);

        // Anfitrion: el cliente lo recibe con id 0.
        host.chat("hola a todos");
        let eco = espera("chat host", &cliente, |e| matches!(e, Evento::Chat { .. }), 2000);
        match eco {
            Evento::Chat { id, texto } => {
                assert_eq!(id, 0);
                assert_eq!(texto, "hola a todos");
            }
            _ => unreachable!(),
        }

        // Cliente: llega al anfitrion y vuelve al propio cliente con su id.
        let id_cli = cliente.id;
        cliente.chat("  hola\nmundo  ");
        let en_host = espera(
            "chat cliente host",
            &host,
            |e| matches!(e, Evento::Chat { id, .. } if *id == id_cli),
            2000,
        );
        match en_host {
            Evento::Chat { texto, .. } => assert_eq!(texto, "hola mundo"),
            _ => unreachable!(),
        }
        let en_cli = espera(
            "eco chat cliente",
            &cliente,
            |e| matches!(e, Evento::Chat { id, .. } if *id == id_cli),
            2000,
        );
        match en_cli {
            Evento::Chat { texto, .. } => assert_eq!(texto, "hola mundo"),
            _ => unreachable!(),
        }

        // Un segundo cliente recibe tambien lo que escribe el primero.
        let tarde = Sesion::unir("Tarde", Some(destino)).unwrap();
        let _ = espera("mundo tarde", &tarde, |e| matches!(e, Evento::Mundo { .. }), 2000);
        cliente.chat("para todos");
        let en_tarde = espera(
            "chat en tarde",
            &tarde,
            |e| matches!(e, Evento::Chat { .. }),
            2000,
        );
        match en_tarde {
            Evento::Chat { id, texto } => {
                assert_eq!(id, id_cli);
                assert_eq!(texto, "para todos");
            }
            _ => unreachable!(),
        }

        // Vacio o solo espacios no viaja.
        let _ = host.eventos();
        cliente.chat("   ");
        let inicio = std::time::Instant::now();
        let mut sobra = false;
        while inicio.elapsed() < Duration::from_millis(150) {
            for e in host.eventos() {
                if let Evento::Chat { id, .. } = e {
                    if id == id_cli {
                        sobra = true;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!sobra, "un chat vacio no debe viajar");
        // El tope de 100 caracteres se respeta.
        let largo = "a".repeat(150);
        cliente.chat(&largo);
        let recortado = espera(
            "chat largo",
            &host,
            |e| matches!(e, Evento::Chat { id, .. } if *id == id_cli),
            2000,
        );
        match recortado {
            Evento::Chat { texto, .. } => assert_eq!(texto.chars().count(), MAX_CHAT),
            _ => unreachable!(),
        }
    }
}
