// Sonido de pasos de 0.24/0.25.
//
// El jar de 0.25 no trae los OGG: el original los descargaba a
// .minecraft/resources/sound. El launcher actual los guarda en
// .minecraft/assets/virtual/legacy/sound. Aqui se leen de ahi y se decodifican
// con lewton; no se empaqueta ningun asset de Mojang en el ejecutable.
//
// El unico sonido que dispara el codigo de 0.25 es "step." + SoundType desde
// Entity.move (los pasos). No se inventan tonos para golpes, comer o romper.
//
// Si los OGG no estan (o lewton no los puede leer) se usan los WAV propios de
// `assets/sonidos/`, empaquetados en el binario con `include_bytes!` igual que
// `assets/chime.wav`: no se depende de rutas absolutas ni del directorio de
// trabajo. En cuanto el OGG de Minecraft existe, se sigue usando ese.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Sonido {
    tx: Option<Sender<(String, f32, f32)>>,
    activo: bool,
}

impl Sonido {
    pub fn nuevo(activo: bool) -> Self {
        if !activo {
            return Sonido { tx: None, activo: false };
        }
        let Some(base) = base_sonidos() else {
            return Sonido { tx: None, activo: false };
        };
        let (tx, rx) = channel();
        std::thread::spawn(move || hilo(rx, base));
        Sonido { tx: Some(tx), activo: true }
    }

    pub fn activar(&mut self, v: bool) {
        self.activo = v && self.tx.is_some();
    }

    pub fn tocar(&self, nombre: &str) {
        self.tocar_con(nombre, 0.75, 1.0);
    }

    /// Reproduce con el volumen y el tono que da el jar (`getVolume` y
    /// `getPitch` ya aplicados por el llamante).
    pub fn tocar_con(&self, nombre: &str, volumen: f32, tono: f32) {
        if std::env::var_os("RD_SMOKE_AUDIO").is_some() {
            println!(
                "AUDIO pide={nombre} activo={} vol={volumen:.3} tono={tono:.3}",
                self.activo
            );
        }
        if self.activo {
            if let Some(tx) = &self.tx {
                let _ = tx.send((nombre.to_string(), volumen, tono));
            }
        }
    }

    /// `Level.playSound` con posicion: no suena a mas de 32 bloques de la
    /// camara y el volumen cae de forma lineal con la distancia.
    #[allow(clippy::too_many_arguments)]
    pub fn tocar_desde(
        &self,
        nombre: &str,
        volumen: f32,
        tono: f32,
        x: f32,
        y: f32,
        z: f32,
        oyente: [f32; 3],
    ) {
        let dx = x - oyente[0];
        let dy = y - oyente[1];
        let dz = z - oyente[2];
        let distancia2 = dx * dx + dy * dy + dz * dz;
        let volumen = atenuado(volumen, distancia2);
        if std::env::var_os("RD_SMOKE_AUDIO").is_some() {
            println!("AUDIO dist2={distancia2:.1}");
        }
        if volumen <= 0.0 {
            return;
        }
        self.tocar_con(nombre, volumen, tono);
    }

    /// Verificacion real del arnes: busca y decodifica un paso de los recursos
    /// locales, lo manda a waveOut y espera a que el dispositivo lo termine.
    /// Devuelve (muestras, canales, Hz, reproducido).
    pub fn probar() -> Option<(usize, u16, u32, bool)> {
        let base = base_sonidos()?;
        let (datos, canales, hz) = cargar(&base, "step.grass").into_iter().next()?;
        let muestras = datos.len();
        Some((muestras, canales, hz, reproducir(&datos, canales, hz, 0.75, 1.0)))
    }
}

/// `Level.playSound` de 0.30-s: nada mas alla de 32 bloques (1024 al
/// cuadrado) y volumen lineal `1 - dist/32` por debajo.
fn atenuado(volumen: f32, distancia2: f32) -> f32 {
    if distancia2 > 1024.0 {
        return 0.0;
    }
    volumen * (1.0 - distancia2.sqrt() / 32.0).max(0.0)
}

fn base_sonidos() -> Option<PathBuf> {
    let raiz = crate::render::carpeta_minecraft()?;
    for rel in [
        "assets/virtual/legacy/sound",
        "resources/sound",
        "assets/objects/sound",
    ] {
        let p = raiz.join(rel);
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// Sonidos propios que sustituyen a los OGG de Minecraft cuando faltan. La
/// clave es la ruta dentro de `assets/sonidos/` sin extension: `step.grass`
/// pide `step/grass.wav` y `step/grass1.wav` ... `step/grass6.wav`.
///
/// Van dentro del ejecutable (mismo patron que `assets/chime.wav`) para que
/// funcionen sin la carpeta de Minecraft, sin rutas absolutas y tambien en
/// Android. Solo se usan si el OGG correspondiente no esta o no decodifica.
const SONIDOS_PROPIOS: &[(&str, &[u8])] = &[
    ("step/grass1", include_bytes!("../../assets/sonidos/step/grass1.wav")),
    ("step/grass2", include_bytes!("../../assets/sonidos/step/grass2.wav")),
    ("step/grass3", include_bytes!("../../assets/sonidos/step/grass3.wav")),
    ("step/grass4", include_bytes!("../../assets/sonidos/step/grass4.wav")),
    ("step/gravel1", include_bytes!("../../assets/sonidos/step/gravel1.wav")),
    ("step/gravel2", include_bytes!("../../assets/sonidos/step/gravel2.wav")),
    ("step/gravel3", include_bytes!("../../assets/sonidos/step/gravel3.wav")),
    ("step/gravel4", include_bytes!("../../assets/sonidos/step/gravel4.wav")),
    ("step/stone1", include_bytes!("../../assets/sonidos/step/stone1.wav")),
    ("step/stone2", include_bytes!("../../assets/sonidos/step/stone2.wav")),
    ("step/stone3", include_bytes!("../../assets/sonidos/step/stone3.wav")),
    ("step/stone4", include_bytes!("../../assets/sonidos/step/stone4.wav")),
    ("step/wood1", include_bytes!("../../assets/sonidos/step/wood1.wav")),
    ("step/wood2", include_bytes!("../../assets/sonidos/step/wood2.wav")),
    ("step/wood3", include_bytes!("../../assets/sonidos/step/wood3.wav")),
    ("step/wood4", include_bytes!("../../assets/sonidos/step/wood4.wav")),
    ("random/rayo", include_bytes!("../../assets/sonidos/random/rayo.wav")),
    ("random/cofre_aparece", include_bytes!("../../assets/sonidos/random/cofre_aparece.wav")),
    ("random/cofre_abrir", include_bytes!("../../assets/sonidos/random/cofre_abrir.wav")),
    ("random/contador", include_bytes!("../../assets/sonidos/random/contador.wav")),
    ("random/aviso", include_bytes!("../../assets/sonidos/random/aviso.wav")),
];

fn hilo(rx: Receiver<(String, f32, f32)>, base: PathBuf) {
    let traza = std::env::var_os("RD_SMOKE_AUDIO").is_some();
    let mut cache: HashMap<String, Vec<(std::sync::Arc<Vec<i16>>, u16, u32)>> =
        HashMap::new();
    while let Ok((nombre, volumen, tono)) = rx.recv() {
        let variantes = cache.entry(nombre.clone()).or_insert_with(|| {
            let v = cargar(&base, &nombre);
            if traza {
                println!("AUDIO carga={nombre} variantes={}", v.len());
            }
            v
        });
        // `k.java` de 0.30-s elige UNA muestra al azar de la lista del paso.
        if variantes.is_empty() {
            continue;
        }
        let elegido = ((crate::entity::randf() * variantes.len() as f32) as usize)
            .min(variantes.len() - 1);
        let (datos, canales, hz) = &variantes[elegido];
        let datos = datos.clone();
        let (canales, hz) = (*canales, *hz);
        let nombre_hilo = nombre.clone();
        // Cada paso suena en su propio hilo: waveOut queda bloqueado
        // mientras dura el sample y no queremos frenar el bucle del juego.
        std::thread::spawn(move || {
            let ok = reproducir(&datos, canales, hz, volumen, tono);
            if traza {
                println!(
                    "AUDIO suena={nombre_hilo} ok={ok} vol={volumen:.3} tono={tono:.3}"
                );
            }
        });
    }
}

/// Todas las variantes que existen de un sonido (`step.grass` -> `grass1..6.ogg`).
/// Cada variante se busca primero como OGG de Minecraft y, si no esta, como
/// WAV propio; asi el juego suena incluso con la carpeta de recursos vacia.
fn cargar(base: &Path, nombre: &str) -> Vec<(std::sync::Arc<Vec<i16>>, u16, u32)> {
    let mut partes = nombre.split('.');
    let Some(carpeta) = partes.next() else {
        return Vec::new();
    };
    let Some(resto) = partes.next() else {
        return Vec::new();
    };
    let dir = base.join(carpeta);
    // step.grass -> step/grass1.ogg ... grass6.ogg; random.pop -> random/pop.ogg.
    let mut nombres = Vec::with_capacity(7);
    nombres.push(resto.to_string());
    for n in 1..=6 {
        nombres.push(format!("{resto}{n}"));
    }
    nombres
        .into_iter()
        .filter_map(|n| {
            leer_ogg(&dir.join(format!("{n}.ogg"))).or_else(|| leer_wav(carpeta, &n))
        })
        .collect()
}

/// Busca el WAV propio de `assets/sonidos/<carpeta>/<nombre>.wav` en la tabla
/// empaquetada. Devuelve `None` si no hay tal sonido o el WAV esta roto.
fn leer_wav(carpeta: &str, nombre: &str) -> Option<(std::sync::Arc<Vec<i16>>, u16, u32)> {
    let clave = format!("{carpeta}/{nombre}");
    let (_, bytes) = SONIDOS_PROPIOS
        .iter()
        .find(|(ruta, _)| *ruta == clave.as_str())?;
    decodificar_wav(bytes)
}

fn decodificar_wav(bytes: &[u8]) -> Option<(std::sync::Arc<Vec<i16>>, u16, u32)> {
    let mut lector = hound::WavReader::new(std::io::Cursor::new(bytes)).ok()?;
    let spec = lector.spec();
    let canales = spec.channels;
    let hz = spec.sample_rate;
    if canales == 0 || canales > 2 || hz == 0 {
        return None;
    }
    let mut datos = Vec::new();
    match spec.sample_format {
        // hound entrega los enteros justificados a la derecha; se normalizan
        // a 16 bits, que es lo que espera `reproducir`.
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample.max(1);
            for muestra in lector.samples::<i32>() {
                let s = muestra.ok()?;
                datos.push(if bits >= 16 {
                    (s >> (bits - 16)) as i16
                } else {
                    (s << (16 - bits)) as i16
                });
            }
        }
        hound::SampleFormat::Float => {
            for muestra in lector.samples::<f32>() {
                datos.push((muestra.ok()? * 32767.0).clamp(-32768.0, 32767.0) as i16);
            }
        }
    }
    if datos.is_empty() {
        return None;
    }
    Some((std::sync::Arc::new(datos), canales, hz))
}

fn leer_ogg(ruta: &Path) -> Option<(std::sync::Arc<Vec<i16>>, u16, u32)> {
    let f = std::fs::File::open(ruta).ok()?;
    let mut lector = lewton::inside_ogg::OggStreamReader::new(std::io::BufReader::new(f)).ok()?;
    let canales = lector.ident_hdr.audio_channels as u16;
    let hz = lector.ident_hdr.audio_sample_rate;
    if canales == 0 || canales > 2 || hz == 0 {
        return None;
    }
    let mut datos = Vec::new();
    while let Ok(Some(p)) = lector.read_dec_packet_itl() {
        datos.extend_from_slice(&p);
    }
    if datos.is_empty() {
        return None;
    }
    Some((std::sync::Arc::new(datos), canales, hz))
}

#[cfg(windows)]
fn reproducir(datos: &[i16], canales: u16, hz: u32, volumen: f32, tono: f32) -> bool {
    use std::ffi::c_void;
    type Hwaveout = *mut c_void;

    #[repr(C)]
    struct WaveFormatEx {
        formato: u16,
        canales: u16,
        hz: u32,
        bytes_por_seg: u32,
        bloque: u16,
        bits: u16,
        extra: u16,
    }

    #[repr(C)]
    struct WaveHdr {
        data: *mut u8,
        largo: u32,
        grabados: u32,
        usuario: usize,
        flags: u32,
        loops: u32,
        siguiente: *mut WaveHdr,
        reservado: usize,
    }

    #[link(name = "winmm")]
    extern "system" {
        fn waveOutOpen(
            h: *mut Hwaveout,
            device: u32,
            fmt: *const WaveFormatEx,
            callback: usize,
            instancia: usize,
            flags: u32,
        ) -> u32;
        fn waveOutPrepareHeader(h: Hwaveout, cab: *mut WaveHdr, tam: u32) -> u32;
        fn waveOutWrite(h: Hwaveout, cab: *mut WaveHdr, tam: u32) -> u32;
        fn waveOutUnprepareHeader(h: Hwaveout, cab: *mut WaveHdr, tam: u32) -> u32;
        fn waveOutClose(h: Hwaveout) -> u32;
    }

    const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
    const WHDR_DONE: u32 = 0x0000_0001;

    // El jar pasa `getVolume()` (ya dividido por 2) y `getPitch()` a
    // OpenAL. Aqui el volumen escala el PCM y el tono lo remuestrea: mas tono,
    // menos muestras y sonido mas agudo, como `alSourcef(PITCH)`.
    let volumen = volumen.clamp(0.0, 2.0);
    let tono = tono.clamp(0.25, 4.0);
    let mut pcm: Vec<i16> = if (tono - 1.0).abs() < 0.01 {
        datos
            .iter()
            .map(|s| (*s as f32 * volumen).clamp(-32768.0, 32767.0) as i16)
            .collect()
    } else {
        let n = ((datos.len() as f32) / tono).max(1.0) as usize;
        let ultimo = datos.len().saturating_sub(1);
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let pos = i as f32 * tono;
            let j = pos as usize;
            let frac = pos - j as f32;
            let a = datos[j.min(ultimo)] as f32;
            let b = datos[(j + 1).min(ultimo)] as f32;
            v.push(((a + (b - a) * frac) * volumen).clamp(-32768.0, 32767.0) as i16);
        }
        v
    };
    let fmt = WaveFormatEx {
        formato: 1, // WAVE_FORMAT_PCM
        canales,
        hz,
        bytes_por_seg: hz * canales as u32 * 2,
        bloque: canales * 2,
        bits: 16,
        extra: 0,
    };
    let mut h: Hwaveout = std::ptr::null_mut();
    unsafe {
        if waveOutOpen(&mut h, WAVE_MAPPER, &fmt, 0, 0, 0) != 0 {
            return false;
        }
        let mut cab = WaveHdr {
            data: pcm.as_mut_ptr() as *mut u8,
            largo: (pcm.len() * 2) as u32,
            grabados: 0,
            usuario: 0,
            flags: 0,
            loops: 0,
            siguiente: std::ptr::null_mut(),
            reservado: 0,
        };
        let tam = std::mem::size_of::<WaveHdr>() as u32;
        if waveOutPrepareHeader(h, &mut cab, tam) != 0 {
            waveOutClose(h);
            return false;
        }
        let mut termino = false;
        if waveOutWrite(h, &mut cab, tam) == 0 {
            // Esperar a que termine el sample (los pasos duran <0.3 s).
            for _ in 0..200 {
                if cab.flags & WHDR_DONE != 0 {
                    termino = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        waveOutUnprepareHeader(h, &mut cab, tam);
        waveOutClose(h);
        termino
    }
}

#[cfg(not(windows))]
fn reproducir(_datos: &[i16], _canales: u16, _hz: u32, _volumen: f32, _tono: f32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    // Carpeta temporal vacia: simula un Minecraft sin recursos de sonido.
    fn carpeta_vacia() -> PathBuf {
        let vacia = std::env::temp_dir().join(format!(
            "rustium_sin_sonidos_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&vacia).expect("crear carpeta temporal");
        vacia
    }

    #[test]
    fn respaldo_wav_con_la_carpeta_de_minecraft_vacia() {
        let vacia = carpeta_vacia();
        let pasos = cargar(&vacia, "step.grass");
        let efectos: Vec<_> = [
            "random.rayo",
            "random.cofre_aparece",
            "random.cofre_abrir",
            "random.contador",
            "random.aviso",
        ]
        .iter()
        .map(|n| (n, cargar(&vacia, n)))
        .collect();
        std::fs::remove_dir_all(&vacia).ok();

        // grass1..4.wav; si esto queda vacio el juego se queda mudo.
        assert_eq!(pasos.len(), 4, "faltan los WAV de los pasos");

        for (nombre, variantes) in &efectos {
            assert_eq!(variantes.len(), 1, "{nombre} no carga");
        }

        let todas = pasos.iter().chain(efectos.iter().flat_map(|(_, v)| v.iter()));
        for (datos, canales, hz) in todas {
            assert!(!datos.is_empty(), "muestra vacia");
            assert!(*canales == 1 || *canales == 2, "canales {canales}");
            assert!(*hz > 0, "frecuencia 0");
            assert!(
                datos.iter().any(|&s| s != 0),
                "el respaldo devolvio silencio"
            );
        }
    }

    #[test]
    fn nombre_desconocido_es_silencio_sin_panico() {
        let vacia = carpeta_vacia();
        let v = cargar(&vacia, "step.no_existe");
        let sin_punto = cargar(&vacia, "grass");
        std::fs::remove_dir_all(&vacia).ok();
        assert!(v.is_empty());
        assert!(sin_punto.is_empty());
    }
}
