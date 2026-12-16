//! Red local del juego: un jugador abre su mundo y los demas entran por la
//! misma red o por IP directa. Sin cuentas y sin servidores en la nube.
//!
//! Protocolo propio, de lineas de texto sobre TCP:
//!
//! - el cliente saluda con `HOLA <nombre>` y el anfitrion responde `TU <id>`;
//! - el anfitrion manda el mundo con `MUNDO <ancho> <alto> <fondo>`, una linea
//!   y detras el array de bloques comprimido (deflate) en crudo;
//! - despues van `ENTRA <id> <nombre>`, `M <id> <x> <y> <z> <yaw> <pitch>`,
//!   `B <x> <y> <z> <bloque>` y `SALE <id>`;
//! - el puerto de descubrimiento es UDP y solo sirve para que el cliente
//!   encuentre al anfitrion sin escribir ninguna IP.
//!
//! Las sesiones no guardan estado del juego: solo reparten eventos. El motor
//! (`legacy::juego`) los aplica a su nivel y dibuja a los demas jugadores.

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
        let puerto = puerto_tcp();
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
        }));

        // UDP: responde a quien pregunte donde esta la partida.
        anunciar(puerto);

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
                    // Foto actual (el anfitrion pudo moverse o editar bloques
                    // desde que abrio la partida) antes de bloquear `pares`.
                    let (mundo, ancho, alto, fondo, spawn) = {
                        let e = estado.lock().unwrap();
                        (
                            comprimir(&e.bloques),
                            e.ancho,
                            e.alto,
                            e.fondo,
                            e.spawn,
                        )
                    };
                    let spawn_linea = format!(
                        "SPAWN {:.3} {:.3} {:.3} {:.2}\n",
                        spawn.0, spawn.1, spawn.2, spawn.3
                    );
                    {
                        let mut lista = pares.lock().unwrap();
                        // El nuevo recibe el mundo y los que ya estaban.
                        let cabecera = format!(
                            "TU {id}\nMUNDO {ancho} {alto} {fondo} {}\n",
                            mundo.len()
                        );
                        // El mundo va justo despues de su linea; los ENTRA, detras.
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
                        // La aparicion va pegada al mundo, antes de los ENTRA.
                        if flujo.write_all(spawn_linea.as_bytes()).is_err() {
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
                        for linea in lector.lines() {
                            let linea = match linea {
                                Ok(l) => l,
                                Err(e) => {
                                    fin = format!("error {e}");
                                    break;
                                }
                            };
                            match leer_linea(&linea) {
                                Some(Linea::Mueve(j)) => {
                                    difundir(&pares, par.id, &linea, false);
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
                                    difundir(&pares, par.id, &linea, false);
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
                                Some(Linea::Sale) | None => break,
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
        let esperado = ancho * alto * fondo;
        // El mundo va sin comprimir en el cable? No: llega comprimido y con su
        // tamano delante, porque un flujo deflate no dice donde acaba.
        let mut comprimido = vec![0u8; tamano];
        lector.read_exact(&mut comprimido).map_err(|e| e.to_string())?;
        let mut zip = Vec::new();
        let mut dec = flate2::read::DeflateDecoder::new(&comprimido[..]);
        dec.read_to_end(&mut zip).map_err(|e| e.to_string())?;
        if zip.len() != esperado {
            return Err(format!("mundo incompleto: {} de {esperado}", zip.len()));
        }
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
                for linea in lector.lines() {
                    let linea = match linea {
                        Ok(l) => l,
                        Err(e) => {
                            fin = format!("error {e}");
                            break;
                        }
                    };
                    match leer_linea(&linea) {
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
                        Some(Linea::Sale) => break,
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
    Sale,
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
        "SALE" => Some(Linea::Sale),
        _ => None,
    }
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
pub fn direccion_manual() -> Option<SocketAddr> {
    let v = std::env::var("RD_RED_IP").ok()?;
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    if let Ok(d) = v.parse::<SocketAddr>() {
        return Some(d);
    }
    if let Ok(ip) = v.parse::<IpAddr>() {
        return Some(SocketAddr::new(ip, PUERTO));
    }
    // `host:puerto`: se resuelve con el DNS del sistema.
    use std::net::ToSocketAddrs;
    (v, PUERTO).to_socket_addrs().ok()?.next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mundo_prueba() -> Vec<u8> {
        (0..(8 * 8 * 8)).map(|i| i as u8).collect()
    }

    fn espera(nombre: &str, sesion: &Sesion, quiero: fn(&Evento) -> bool, ms: u64) -> Evento {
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

    #[test]
    fn la_conexion_aguanta_un_rato() {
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
        let host = Sesion::anfitrion("Anfitrion", mundo_prueba(), 8, 8, 8, (4.5, 4.5, 7.5, 0.0)).unwrap();
        let destino = SocketAddr::from((Ipv4Addr::LOCALHOST, libre));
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
        let (a, b, c) = (256usize, 64usize, 256usize);
        let mundo: Vec<u8> = (0..a * b * c).map(|i| ((i / 7) % 5) as u8).collect();
        let host = Sesion::anfitrion("Anfitrion", mundo.clone(), a, b, c, (0.0, 0.0, 0.0, 0.0)).unwrap();
        let destino = SocketAddr::from((Ipv4Addr::LOCALHOST, libre));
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
}
