//! Genera los 21 WAV de pasos y efectos con solo la biblioteca estandar.
//!
//! No hay Python en el PC, asi que la sintesis se hace aqui: ruido blanco de
//! un LCG determinista, filtros de un polo, envolventes ataque+caida y un
//! suavizado final de 1 ms. El WAV se escribe a mano (RIFF/WAVE, PCM 16 bits,
//! mono, 22050 Hz, little endian). Los ficheros van a `assets/sonidos/`.

use std::f64::consts::PI;
use std::fs;
use std::io::Write;
use std::path::Path;

const SR: f64 = 22_050.0;

// ---------------------------------------------------------------- utilidades

/// Generador congruencial lineal: misma semilla, mismos bytes siempre.
struct Lcg {
    estado: u64,
}

impl Lcg {
    fn nuevo(semilla: u64) -> Self {
        Self {
            estado: semilla ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn siguiente(&mut self) -> f64 {
        self.estado = self
            .estado
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let x = ((self.estado >> 32) as u32) as f64 / u32::MAX as f64;
        x * 2.0 - 1.0
    }
}

fn ruido(n: usize, semilla: u64) -> Vec<f64> {
    let mut rng = Lcg::nuevo(semilla);
    (0..n).map(|_| rng.siguiente()).collect()
}

/// Pasa-bajo de un polo: a = 1 - exp(-2*pi*fc/22050).
fn pasa_bajo(x: &[f64], fc: f64) -> Vec<f64> {
    let a = 1.0 - (-2.0 * PI * fc / SR).exp();
    let mut y = 0.0;
    x.iter()
        .map(|&v| {
            y += a * (v - y);
            y
        })
        .collect()
}

/// Pasa-alto = senal menos su pasa-bajo.
fn pasa_alto(x: &[f64], fc: f64) -> Vec<f64> {
    let lp = pasa_bajo(x, fc);
    x.iter().zip(lp).map(|(a, b)| a - b).collect()
}

/// Ataque lineal hasta 1 y caida (1 - x)^potencia hasta el final.
fn envolvente(n: usize, ataque_s: f64, potencia: f64) -> Vec<f64> {
    let ataque = (ataque_s * SR).max(1.0);
    let total = n as f64;
    (0..n)
        .map(|i| {
            let t = i as f64;
            if t < ataque {
                t / ataque
            } else {
                let x = ((t - ataque) / (total - ataque)).clamp(0.0, 1.0);
                (1.0 - x).powf(potencia)
            }
        })
        .collect()
}

fn normalizar(x: &mut [f64], pico: f64) {
    let maximo = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if maximo > 0.0 {
        let ganancia = pico / maximo;
        for v in x.iter_mut() {
            *v *= ganancia;
        }
    }
}

/// Media movil centrada de 1 ms para que no chasquee el principio ni el final.
fn suavizar(x: &mut [f64]) {
    let ventana = (SR * 0.001).round() as usize;
    if ventana < 2 || x.len() <= ventana {
        return;
    }
    let original = x.to_vec();
    let mitad = ventana / 2;
    for i in 0..x.len() {
        let a = i.saturating_sub(mitad);
        let b = (i + mitad + 1).min(x.len());
        x[i] = original[a..b].iter().sum::<f64>() / (b - a) as f64;
    }
}

/// Golpe de seno (uno o varios parciales) pasado por un pasa-bajo.
fn golpe(n: usize, parciales: &[(f64, f64)], fc: f64) -> Vec<f64> {
    let seno: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            parciales
                .iter()
                .map(|&(f, ganancia)| ganancia * (2.0 * PI * f * t).sin())
                .sum()
        })
        .collect();
    pasa_bajo(&seno, fc)
}

/// Resonador de dos polos excitado con ruido: da cuerpo organico (madera,
/// piedra) sin el timbre metalico de un seno puro.
fn resonador(x: &[f64], fc: f64, radio: f64) -> Vec<f64> {
    let r = radio.clamp(0.80, 0.995);
    let w = 2.0 * PI * fc / SR;
    let a1 = 2.0 * r * w.cos();
    let a2 = r * r;
    let (mut y1, mut y2) = (0.0, 0.0);
    let mut out = Vec::with_capacity(x.len());
    for &v in x {
        let y = (1.0 - r) * v + a1 * y1 - a2 * y2;
        y2 = y1;
        y1 = y;
        out.push(y);
    }
    normalizar(&mut out, 1.0);
    out
}

/// Banda de ruido: pasa-alto y dos pasa-bajo suaves.
fn banda(x: &[f64], hp: f64, lp: f64) -> Vec<f64> {
    let y = pasa_alto(x, hp);
    pasa_bajo(&pasa_bajo(&y, lp), lp)
}

fn sumar(dest: &mut [f64], src: &[f64], ganancia: f64, inicio: usize) {
    for (i, &v) in src.iter().enumerate() {
        if inicio + i < dest.len() {
            dest[inicio + i] += v * ganancia;
        }
    }
}

fn ruido_aleatorio(rng: &mut Lcg) -> f64 {
    (rng.siguiente() + 1.0) * 0.5
}

/// Grano de ruido filtrado con ataque y caida propios.
fn grano_con(dest: &mut [f64], inicio_s: f64, dur_s: f64, fc: f64, semilla: u64, ganancia: f64) {
    let n = (dur_s * SR).round().max(1.0) as usize;
    let inicio = (inicio_s * SR).round() as usize;
    let mut r = banda(&ruido(n, semilla), (fc * 0.35).min(fc - 50.0).max(60.0), fc);
    for i in 0..n {
        let u = i as f64 / SR;
        let ataque = (u / 0.0015).min(1.0);
        let caida = (-u / (dur_s * 0.35).max(0.002)).exp();
        r[i] *= ataque * caida * ganancia;
    }
    sumar(dest, &r, 1.0, inicio);
}

/// Pasos sinteticos por tipo de bloque. Todo sale de ruido filtrado y
/// resonadores: nada de parciales de seno que suenen a metal.
fn generar_paso(tipo: &str, variante: usize) -> Vec<f64> {
    let semilla = 0x00A1_1000
        ^ (tipo.as_bytes()[0] as u64) << 24
        ^ (variante as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let dur_s = match tipo {
        "grass" => 0.150,
        "stone" => 0.105,
        "gravel" => 0.135,
        "wood" => 0.145,
        _ => 0.120,
    };
    let n = (dur_s * SR).round() as usize;
    let mut mezcla = vec![0.0; n];
    let mut rng = Lcg::nuevo(semilla ^ 0x5A5A_1234);

    match tipo {
        "grass" => {
            // Roce suave de hierba: ruido ancho, ataque rapido y cola corta.
            let mut r = banda(&ruido(n, semilla), 320.0, 3200.0);
            let env = envolvente(n, 0.008, 2.4);
            for i in 0..n {
                let temblor = 0.82 + 0.18 * (2.0 * PI * (38.0 + variante as f64 * 7.0) * i as f64 / SR).sin();
                r[i] *= env[i] * temblor;
            }
            sumar(&mut mezcla, &r, 0.62, 0);
            // Tres chispazos de brizna repartidos en la caida.
            for k in 0..3 {
                let t = 0.012 + 0.028 * k as f64 + 0.006 * ruido_aleatorio(&mut rng);
                grano_con(&mut mezcla, t, 0.016, 1700.0 + 500.0 * ruido_aleatorio(&mut rng), semilla ^ (0x91 * (k as u64 + 1)), 0.28);
            }
            // Cuerpo grave de tierra pisada.
            let mut b = pasa_bajo(&pasa_bajo(&ruido(n, semilla ^ 0x77AA), 240.0), 240.0);
            let eb = envolvente(n, 0.004, 4.0);
            for i in 0..n {
                b[i] *= eb[i];
            }
            sumar(&mut mezcla, &b, 0.30, 0);
        }
        "stone" => {
            // Golpe seco: chasquido de ruido medio-agudo y un golpe grave
            // resonante de piedra, sin cola.
            let mut click = banda(&ruido(n, semilla), 700.0, 4200.0);
            let ec = envolvente(n, 0.0008, 4.5);
            for i in 0..n {
                click[i] *= ec[i];
            }
            sumar(&mut mezcla, &click, 0.72, 0);
            let cuerpo = resonador(&ruido(n, semilla ^ 0x1111), 155.0 + variante as f64 * 8.0, 0.91);
            let eb = envolvente(n, 0.002, 5.5);
            for i in 0..n {
                mezcla[i] += cuerpo[i] * eb[i] * 0.62;
            }
            grano_con(&mut mezcla, 0.004, 0.012, 2600.0, semilla ^ 0x2222, 0.22);
        }
        "gravel" => {
            // Grava: varios granos crujientes de distinta altura y un fondo
            // aspero bajo.
            let mut r = banda(&ruido(n, semilla), 450.0, 2600.0);
            let env = envolvente(n, 0.005, 2.8);
            for i in 0..n {
                r[i] *= env[i];
            }
            sumar(&mut mezcla, &r, 0.32, 0);
            for k in 0..7 {
                let t = 0.002 + 0.014 * k as f64 + 0.006 * ruido_aleatorio(&mut rng);
                let fc = 1100.0 + 1800.0 * ruido_aleatorio(&mut rng);
                let d = 0.010 + 0.010 * ruido_aleatorio(&mut rng);
                grano_con(&mut mezcla, t, d, fc, semilla ^ (0x55 * (k as u64 + 3)), 0.34);
            }
            let mut bajo = pasa_bajo(&ruido(n, semilla ^ 0x3333), 260.0);
            let eb = envolvente(n, 0.004, 3.6);
            for i in 0..n {
                bajo[i] *= eb[i];
            }
            sumar(&mut mezcla, &bajo, 0.38, 0);
        }
        "wood" => {
            // Madera: golpe hueco (resonancias graves excitadas con ruido) y
            // un chasquido de fibra muy corto.
            let cuerpo = resonador(&ruido(n, semilla), 190.0 + variante as f64 * 6.0, 0.955);
            let eb = envolvente(n, 0.003, 3.4);
            for i in 0..n {
                mezcla[i] += cuerpo[i] * eb[i] * 0.70;
            }
            let cuerpo2 = resonador(&ruido(n, semilla ^ 0x4444), 390.0 + variante as f64 * 9.0, 0.93);
            let eb2 = envolvente(n, 0.002, 5.0);
            for i in 0..n {
                mezcla[i] += cuerpo2[i] * eb2[i] * 0.32;
            }
            let fibra = banda(&ruido(n, semilla ^ 0x5555), 800.0, 3000.0);
            let ef = envolvente(n, 0.001, 6.0);
            for i in 0..n {
                mezcla[i] += fibra[i] * ef[i] * 0.30;
            }
        }
        _ => {}
    }

    normalizar(&mut mezcla, 0.68);
    suavizar(&mut mezcla);
    mezcla
}

// ------------------------------------------------------------------- efectos

fn efecto_rayo(semilla: u64) -> Vec<f64> {
    let n = (3.2 * SR).round() as usize;
    let mut mezcla = vec![0.0; n];

    // Chasquido: ruido pasa-alto con caida fuerte (90 % en 220 ms).
    let mut crujido = pasa_alto(&ruido(n, semilla), 1200.0);
    for i in 0..n {
        let t = i as f64 / SR;
        crujido[i] *= (-t * 10f64.ln() / 0.22).exp() * 0.9;
    }

    // Retumbo: dos pasa-bajo (90 y 60), sube 350 ms, cae exp(-(t-0.35)/1.15).
    let mut retumbo = ruido(n, semilla ^ 0x55AA_1234);
    retumbo = pasa_bajo(&retumbo, 90.0);
    retumbo = pasa_bajo(&retumbo, 60.0);
    for i in 0..n {
        let t = i as f64 / SR;
        let subida = (t / 0.35).min(1.0);
        let caida = (-(t - 0.35).max(0.0) / 1.15).exp();
        let temblor = 1.0 + 0.4 * (2.0 * PI * 1.7 * t).sin();
        retumbo[i] *= subida * caida * temblor;
    }

    // Cuerpo medio: pasa-bajo 700 y pasa-alto 90, sube 250 ms y cae 1.5 s.
    let mut cuerpo = ruido(n, semilla ^ 0xA5A5_4321);
    cuerpo = pasa_bajo(&cuerpo, 700.0);
    cuerpo = pasa_alto(&cuerpo, 90.0);
    for i in 0..n {
        let t = i as f64 / SR;
        let subida = (t / 0.25).min(1.0);
        let caida = (-(t - 0.25).max(0.0) / 1.5).exp();
        cuerpo[i] *= subida * caida * 0.55;
    }

    for i in 0..n {
        mezcla[i] = crujido[i] + retumbo[i] + cuerpo[i];
    }
    normalizar(&mut mezcla, 0.9);
    suavizar(&mut mezcla);
    mezcla
}

fn efecto_cofre_aparece() -> Vec<f64> {
    let n = (1.0 * SR).round() as usize;
    let mut mezcla = vec![0.0; n];
    let dur = 0.75;
    let m = (dur * SR).round() as usize;
    let ataque = 0.004;

    for &(inicio_s, f) in &[(0.0, 784.0), (0.10, 1046.0), (0.20, 1318.0)] {
        let inicio = (inicio_s * SR).round() as usize;
        for i in 0..m {
            let t = i as f64 / SR;
            let env = if t < ataque {
                t / ataque
            } else {
                (1.0 - (t - ataque) / (dur - ataque)).max(0.0).powf(3.0)
            };
            let v = (2.0 * PI * f * t).sin()
                + 0.5 * (2.0 * PI * f * 2.01 * t).sin()
                + 0.25 * (2.0 * PI * f * 3.0 * t).sin();
            if inicio + i < n {
                mezcla[inicio + i] += v * env;
            }
        }
    }

    normalizar(&mut mezcla, 0.8);
    suavizar(&mut mezcla);
    mezcla
}

fn efecto_cofre_abrir(semilla: u64) -> Vec<f64> {
    let n = (0.55 * SR).round() as usize;
    let mut mezcla = vec![0.0; n];

    // Golpe de madera: 175 Hz mas 0.6 de 320 Hz, en los primeros 160 ms.
    let m_golpe = (0.160 * SR).round() as usize;
    let mut madera = golpe(m_golpe, &[(175.0, 1.0), (320.0, 0.6)], 900.0);
    let env_madera = envolvente(m_golpe, 0.002, 3.0);
    for i in 0..m_golpe {
        madera[i] *= env_madera[i] * 0.8;
        mezcla[i] += madera[i];
    }

    // Chirrido de bisagra: 420 -> 680 Hz durante 340 ms desde los 100 ms.
    let m_chirrido = (0.340 * SR).round() as usize;
    let inicio = (0.100 * SR).round() as usize;
    let mut fase = 0.0;
    let raspon = pasa_bajo(&ruido(m_chirrido, semilla ^ 0xB15A_7777), 2500.0);
    for i in 0..m_chirrido {
        let u = i as f64 / SR;
        let f = 420.0 + (680.0 - 420.0) * (u / 0.340);
        fase += 2.0 * PI * f / SR;
        let env = (u / 0.05).min(1.0) * (1.0 - u / 0.340).max(0.0).powf(1.5);
        let v = fase.sin() * 0.5 + raspon[i] * 0.2;
        if inicio + i < n {
            mezcla[inicio + i] += v * env;
        }
    }

    normalizar(&mut mezcla, 0.8);
    suavizar(&mut mezcla);
    mezcla
}

fn efecto_contador() -> Vec<f64> {
    let n = (0.22 * SR).round() as usize;
    let mut mezcla = vec![0.0; n];
    let dur = 0.100;
    let m = (dur * SR).round() as usize;
    let ataque = 0.001;

    // Dos tics de 100 ms: 1150 Hz en 0 s y 900 Hz en 90 ms.
    for &(inicio_s, f) in &[(0.0, 1150.0), (0.090, 900.0)] {
        let inicio = (inicio_s * SR).round() as usize;
        for i in 0..m {
            let u = i as f64 / SR;
            let env = if u < ataque {
                u / ataque
            } else {
                (1.0 - (u - ataque) / (dur - ataque)).max(0.0).powf(5.0)
            };
            let v = (2.0 * PI * f * u).sin();
            if inicio + i < n {
                mezcla[inicio + i] += v * env;
            }
        }
    }

    normalizar(&mut mezcla, 0.7);
    suavizar(&mut mezcla);
    mezcla
}

fn efecto_aviso() -> Vec<f64> {
    let n = (0.45 * SR).round() as usize;
    let mut mezcla = vec![0.0; n];
    let dur = 0.140;
    let m = (dur * SR).round() as usize;
    let ataque = 0.008;

    // Dos tonos de 140 ms con armonico a 2x al 25 %: 660 en 0 s, 990 en 160 ms.
    for &(inicio_s, f) in &[(0.0, 660.0), (0.160, 990.0)] {
        let inicio = (inicio_s * SR).round() as usize;
        for i in 0..m {
            let u = i as f64 / SR;
            let env = if u < ataque {
                u / ataque
            } else {
                (1.0 - (u - ataque) / (dur - ataque)).max(0.0).powf(1.6)
            };
            let v = (2.0 * PI * f * u).sin() + 0.25 * (2.0 * PI * 2.0 * f * u).sin();
            if inicio + i < n {
                mezcla[inicio + i] += v * env;
            }
        }
    }

    normalizar(&mut mezcla, 0.8);
    suavizar(&mut mezcla);
    mezcla
}

// --------------------------------------------------------------------- salida

/// WAV a mano: 44 bytes de cabecera, PCM 16 bits, mono, 22050 Hz.
fn escribir_wav(ruta: &Path, muestras: &[f64]) -> std::io::Result<u64> {
    if let Some(dir) = ruta.parent() {
        fs::create_dir_all(dir)?;
    }
    let datos: Vec<i16> = muestras
        .iter()
        .map(|v| (v.clamp(-1.0, 1.0) * 32_767.0).round() as i16)
        .collect();
    let bytes_datos = (datos.len() * 2) as u32;

    let mut fichero = fs::File::create(ruta)?;
    fichero.write_all(b"RIFF")?;
    fichero.write_all(&(36 + bytes_datos).to_le_bytes())?;
    fichero.write_all(b"WAVE")?;
    fichero.write_all(b"fmt ")?;
    fichero.write_all(&16u32.to_le_bytes())?;
    fichero.write_all(&1u16.to_le_bytes())?; // PCM
    fichero.write_all(&1u16.to_le_bytes())?; // mono
    fichero.write_all(&(SR as u32).to_le_bytes())?;
    fichero.write_all(&((SR as u32) * 2).to_le_bytes())?; // bytes por segundo
    fichero.write_all(&2u16.to_le_bytes())?; // alineacion de bloque
    fichero.write_all(&16u16.to_le_bytes())?;
    fichero.write_all(b"data")?;
    fichero.write_all(&bytes_datos.to_le_bytes())?;
    for s in &datos {
        fichero.write_all(&s.to_le_bytes())?;
    }
    fichero.flush()?;
    Ok(fichero.metadata()?.len())
}

fn main() -> std::io::Result<()> {
    let mut generados: Vec<(String, u64)> = Vec::new();

    // 16 pasos: cuatro tipos de bloque con cuatro variantes cada uno.
    for tipo in ["grass", "stone", "gravel", "wood"] {
        for variante in 1..=4 {
            let muestras = generar_paso(tipo, variante);
            let ruta = format!("assets/sonidos/step/{tipo}{variante}.wav");
            let tamano = escribir_wav(Path::new(&ruta), &muestras)?;
            generados.push((ruta, tamano));
        }
    }

    // 5 efectos.
    let efectos: Vec<(&str, Vec<f64>)> = vec![
        ("random/rayo.wav", efecto_rayo(0x00FA_1700)),
        ("random/cofre_aparece.wav", efecto_cofre_aparece()),
        ("random/cofre_abrir.wav", efecto_cofre_abrir(0xC0FE_0AB1)),
        ("random/contador.wav", efecto_contador()),
        ("random/aviso.wav", efecto_aviso()),
    ];

    for (nombre, muestras) in &efectos {
        let ruta = format!("assets/sonidos/{nombre}");
        let tamano = escribir_wav(Path::new(&ruta), muestras)?;
        generados.push((ruta, tamano));
    }

    for (ruta, tamano) in &generados {
        println!("{ruta:<36} {tamano:>8} bytes");
    }
    println!("\n{} ficheros generados en assets/sonidos/", generados.len());
    Ok(())
}
