// Sonido de pasos de 0.24/0.25.
//
// El jar de 0.25 no trae los OGG: el original los descargaba a
// .minecraft/resources/sound. El launcher actual los guarda en
// .minecraft/assets/virtual/legacy/sound. Aqui se leen de ahi y se decodifican
// con lewton; no se empaqueta ningun asset de Mojang en el ejecutable.
//
// El unico sonido que dispara el codigo de 0.25 es "step." + SoundType desde
// Entity.move (los pasos). No se inventan tonos para golpes, comer o romper.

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

    /// Verificacion real del arnes: busca y decodifica un paso de los recursos
    /// locales, lo manda a waveOut y espera a que el dispositivo lo termine.
    /// Devuelve (muestras, canales, Hz, reproducido).
    pub fn probar() -> Option<(usize, u16, u32, bool)> {
        let base = base_sonidos()?;
        let (datos, canales, hz) = cargar(&base, "step.grass")?;
        let muestras = datos.len();
        Some((muestras, canales, hz, reproducir(&datos, canales, hz, 0.75, 1.0)))
    }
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

fn hilo(rx: Receiver<(String, f32, f32)>, base: PathBuf) {
    let traza = std::env::var_os("RD_SMOKE_AUDIO").is_some();
    let mut cache: HashMap<String, Option<(std::sync::Arc<Vec<i16>>, u16, u32)>> =
        HashMap::new();
    while let Ok((nombre, volumen, tono)) = rx.recv() {
        let entrada = cache.entry(nombre.clone()).or_insert_with(|| {
            let v = cargar(&base, &nombre);
            if traza {
                println!("AUDIO carga={nombre} ok={}", v.is_some());
            }
            v
        });
        if let Some((datos, canales, hz)) = entrada {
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
}

fn cargar(base: &Path, nombre: &str) -> Option<(std::sync::Arc<Vec<i16>>, u16, u32)> {
    let mut partes = nombre.split('.');
    let carpeta = partes.next()?;
    let resto = partes.next()?;
    let dir = base.join(carpeta);
    // step.grass -> step/grass1.ogg ... grass4.ogg; random.pop -> random/pop.ogg.
    let mut candidatos = Vec::new();
    candidatos.push(dir.join(format!("{resto}.ogg")));
    for n in 1..=6 {
        candidatos.push(dir.join(format!("{resto}{n}.ogg")));
    }
    for ruta in candidatos {
        if let Some(v) = leer_ogg(&ruta) {
            return Some(v);
        }
    }
    None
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
