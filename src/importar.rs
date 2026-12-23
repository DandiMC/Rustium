//! Jars originales importados por el jugador.
//!
//! El launcher descarga (o abre un archivo que el jugador ya tiene) el jar de
//! una version original y guarda sus texturas y sonidos en la carpeta de datos
//! de Rustium (`importados/<grupo>/`). El juego lee esos archivos cuando el
//! interruptor esta encendido; apagado, vuelve a las texturas y sonidos de
//! siempre. Rustium no empaqueta ni redistribuye nada de Mojang: el archivo lo
//! trae el propio jugador.

use std::io::Read;
use std::path::{Path, PathBuf};

/// Una familia de builds que comparten jar (mismas texturas o casi).
#[derive(Clone, Copy)]
pub struct Grupo {
    /// Nombre de la carpeta dentro de `importados/` y clave estable.
    pub id: &'static str,
    /// Nombre que se ve en el launcher.
    pub nombre: &'static str,
    /// Builds del port que usan este jar.
    pub builds: &'static [&'static str],
    /// Nombre del archivo original en el archivo publico.
    pub jar: &'static str,
    /// "preclassic" o "classic" (Classic y Survival Test; Indev empieza en 0.31).
    pub era: &'static str,
}

impl Grupo {
    /// Enlace directo al jar original en el archivo publico de Omniarchive.
    pub fn url(&self) -> String {
        let base = if self.era == "preclassic" {
            "https://vault.omniarchive.uk/archive/java/client-preclassic/"
        } else {
            "https://vault.omniarchive.uk/archive/java/client-classic/"
        };
        format!("{base}{}", self.jar)
    }
}

macro_rules! g {
    ($id:expr, $nombre:expr, $builds:expr, $jar:expr, $base:expr, $era:expr) => {
        Grupo {
            id: $id,
            nombre: $nombre,
            builds: $builds,
            jar: $jar,
            era: $era,
        }
    };
}

/// Todos los grupos, en orden de fecha (como la lista de builds).
pub const GRUPOS: &[Grupo] = &[
    g!(
        "rd-132211",
        "rd-131655 / rd-132211 / rd-20090515",
        &["rd-131655", "rd-132211", "rd-20090515"],
        "rd-132211-launcher.jar",
        V_PRECLASSIC,
        "preclassic"
    ),
    g!(
        "rd-132328",
        "rd-132328",
        &["rd-132328"],
        "rd-132328-launcher.jar",
        V_PRECLASSIC,
        "preclassic"
    ),
    g!(
        "rd-160052",
        "rd-160052",
        &["rd-160052"],
        "rd-160052-launcher.jar",
        V_PRECLASSIC,
        "preclassic"
    ),
    g!(
        "rd-161348",
        "rd-161348",
        &["rd-161348"],
        "rd-161348-launcher.jar",
        V_PRECLASSIC,
        "preclassic"
    ),
    g!(
        "c0.0.11a",
        "mc-161607 a c0.0.12a_02",
        &[
            "mc-161607",
            "mc-161616",
            "mc-161625",
            "mc-161648",
            "c0.0.3a",
            "c0.0.9a",
            "c0.0.10a",
            "c0.0.11a",
            "c0.0.12a",
            "c0.0.12a_01",
            "c0.0.12a_02",
        ],
        "c0.0.11a-launcher.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.12a_03",
        "c0.0.12a_03",
        &["c0.0.12a_03"],
        "c0.0.12a_03-200018.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.13a_03",
        "c0.0.13a / c0.0.13a_03",
        &["c0.0.13a", "c0.0.13a_03"],
        "c0.0.13a_03.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.14a_08",
        "c0.0.14a / c0.0.14a_08",
        &["c0.0.14a", "c0.0.14a_08"],
        "c0.0.14a_08.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.15a",
        "c0.0.15a / _01 / _02",
        &["c0.0.15a", "c0.0.15a_01", "c0.0.15a_02"],
        "c0.0.15a-05311904.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.16a_02",
        "c0.0.16a / c0.0.16a_02",
        &["c0.0.16a", "c0.0.16a_02"],
        "c0.0.16a_02-081047.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.17a",
        "c0.0.17a",
        &["c0.0.17a"],
        "c0.0.17a-2014.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.18a_02",
        "c0.0.18a / c0.0.18a_02",
        &["c0.0.18a", "c0.0.18a_02"],
        "c0.0.18a_02.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.19a_04",
        "c0.0.19a",
        &["c0.0.19a"],
        "c0.0.19a_04.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.19a_06-0137",
        "c0.0.19a_06",
        &["c0.0.19a_06"],
        "c0.0.19a_06-0137.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.20a_01",
        "c0.0.20a",
        &["c0.0.20a"],
        "c0.0.20a_01.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.20a_02",
        "c0.0.20a_02",
        &["c0.0.20a_02"],
        "c0.0.20a_02.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.21a-2008",
        "c0.0.21a",
        &["c0.0.21a"],
        "c0.0.21a-2008.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.22a_05",
        "c0.0.22a",
        &["c0.0.22a"],
        "c0.0.22a_05.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.0.23a_01",
        "c0.0.23a",
        &["c0.0.23a"],
        "c0.0.23a_01.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.24_st_03",
        "0.24 Survival Test",
        &["0.24_SURVIVAL_TEST"],
        "c0.24_st_03.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.25_05_st",
        "0.25 Survival Test",
        &["0.25_SURVIVAL_TEST"],
        "c0.25_05_st.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.27_st",
        "0.26 / 0.27 Survival Test",
        &["0.26_SURVIVAL_TEST", "0.27_SURVIVAL_TEST"],
        "c0.27_st.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.28_01",
        "0.28_01",
        &["0.28_01"],
        "c0.28_01.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.29",
        "0.29",
        &["0.29"],
        "c0.29.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.29_01",
        "0.29_01",
        &["0.29_01"],
        "c0.29_01.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.29_02",
        "0.29_02",
        &["0.29_02"],
        "c0.29_02.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.30-c-1900",
        "0.30-c / 0.30_01c",
        &["0.30-c", "0.30_01c"],
        "c0.30-c-1900.jar",
        V_CLASSIC,
        "classic"
    ),
    g!(
        "c0.30-s-1858",
        "0.30-s",
        &["0.30-s"],
        "c0.30-s-1858.jar",
        V_CLASSIC,
        "classic"
    ),
];

/// Grupo que corresponde a una build del port.
pub fn grupo_de(version: &str) -> Option<&'static Grupo> {
    let v = match version {
        // La build de video comparte el jar de rd-132211.
        "rd-131655" => "rd-132211",
        _ => version,
    };
    GRUPOS.iter().find(|g| g.id == v || g.builds.contains(&v))
}

/// Carpeta de datos de Rustium, igual que la del launcher.
pub fn data_dir_rustium() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("RUSTIUM_DATA").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("Rustium"));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Rustium"),
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(xdg).join("Rustium"));
        }
        if let Some(home) = std::env::var_os("HOME") {
            return Some(
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("Rustium"),
            );
        }
    }
    std::env::current_dir().ok().map(|d| d.join("Rustium"))
}

/// Carpeta donde se guardan las importaciones.
pub fn dir_importados() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("RD_IMPORTADOS_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    Some(data_dir_rustium()?.join("importados"))
}

fn archivo_activo() -> Option<PathBuf> {
    Some(dir_importados()?.join("activo.txt"))
}

/// Interruptor general: usar o no las texturas y sonidos importados.
/// `RD_IMPORTADOS=0/1` lo fuerza (pruebas y arneses).
pub fn activo() -> bool {
    if let Some(v) = std::env::var_os("RD_IMPORTADOS") {
        let s = v.to_string_lossy();
        let s = s.trim().to_ascii_lowercase();
        return !(s == "0" || s == "false" || s == "no" || s == "off");
    }
    let Some(p) = archivo_activo() else {
        return false;
    };
    match std::fs::read_to_string(p) {
        Ok(t) => !matches!(t.trim(), "0" | "false" | "off" | "no"),
        // Sin archivo: encendido. El jugador puede apagarlo desde el launcher
        // para usar las texturas propias de Rustium.
        Err(_) => true,
    }
}

pub fn set_activo(on: bool) {
    let Some(dir) = dir_importados() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("activo.txt");
    let _ = std::fs::write(&p, if on { "1\n" } else { "0\n" });
}

fn dir_grupo(id: &str) -> Option<PathBuf> {
    Some(dir_importados()?.join(id))
}

/// True si el jar de este grupo ya se importo.
pub fn instalado(grupo_id: &str) -> bool {
    let Some(d) = dir_grupo(grupo_id) else {
        return false;
    };
    d.join("manifest.txt").is_file() && d.join("terrain.png").is_file()
}

/// True si el grupo se puede usar ahora mismo (importado e interruptor encendido).
pub fn disponible(version: &str) -> bool {
    activo() && grupo_de(version).is_some_and(|g| instalado(g.id))
}

/// Linea corta con lo que trajo el jar, para enseñarla en el launcher.
pub fn manifiesto(grupo_id: &str) -> Option<String> {
    let p = dir_grupo(grupo_id)?.join("manifest.txt");
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// Lee un recurso (PNG o GIF) del jar importado que corresponde a la version.
/// Devuelve `None` si el interruptor esta apagado o no hay copia importada.
pub fn recurso(version: &str, nombre: &str) -> Option<Vec<u8>> {
    if !activo() {
        return None;
    }
    let g = grupo_de(version)?;
    let rel = nombre.trim_start_matches(['/', '\\']);
    let p = dir_grupo(g.id)?.join(rel);
    if !p.is_file() {
        return None;
    }
    std::fs::read(p).ok()
}

/// Carpeta de sonidos importados de esta version, si los hay.
pub fn dir_sonidos(version: &str) -> Option<PathBuf> {
    if !activo() {
        return None;
    }
    let g = grupo_de(version)?;
    let p = dir_grupo(g.id)?.join("sound");
    p.is_dir().then_some(p)
}

/// Borra lo importado de un grupo.
pub fn quitar(grupo_id: &str) -> Result<(), String> {
    let Some(d) = dir_grupo(grupo_id) else {
        return Err("sin carpeta de datos".to_string());
    };
    if d.exists() {
        std::fs::remove_dir_all(&d).map_err(|e| format!("no se pudo borrar: {e}"))?;
    }
    Ok(())
}

/// Lo que trajo un jar al importarlo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Informe {
    pub imagenes: usize,
    pub sonidos: usize,
    pub archivo: String,
}

impl Informe {
    pub fn resumen(&self) -> String {
        let mut partes = Vec::new();
        if self.imagenes > 0 {
            partes.push(format!(
                "{} imagen{}",
                self.imagenes,
                if self.imagenes == 1 { "" } else { "es" }
            ));
        }
        if self.sonidos > 0 {
            partes.push(format!(
                "{} sonido{}",
                self.sonidos,
                if self.sonidos == 1 { "" } else { "s" }
            ));
        }
        if partes.is_empty() {
            partes.push("texturas".to_string());
        }
        partes.join(" y ")
    }
}

const MAX_JAR: usize = 64 * 1024 * 1024;
const MAX_ARCHIVO: usize = 16 * 1024 * 1024;

/// Importa un jar (bytes ya leidos de disco o descargados) a la carpeta del
/// grupo. Valida que sea un jar con `terrain.png`, saca imagenes y audios y
/// escribe el manifiesto. No deja restos si falla a medias.
pub fn importar_bytes(grupo_id: &str, bytes: &[u8], nombre_archivo: &str) -> Result<Informe, String> {
    let Some(grupo) = GRUPOS.iter().find(|g| g.id == grupo_id) else {
        return Err("version desconocida".to_string());
    };
    if bytes.len() > MAX_JAR {
        return Err("el archivo es demasiado grande para un jar de esta epoca".to_string());
    }
    if !bytes.starts_with(b"PK") {
        return Err("el archivo no es un jar (no es un ZIP)".to_string());
    }
    let mut archivo = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("jar ilegible: {e}"))?;
    let base = dir_importados().ok_or_else(|| "sin carpeta de datos".to_string())?;
    std::fs::create_dir_all(&base).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
    let temp = base.join(format!(".nuevo_{grupo_id}"));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;

    let mut imagenes = 0usize;
    let mut sonidos = 0usize;
    let mut tiene_terrain = false;
    let mut total = 0usize;
    let resultado = (|| -> Result<(), String> {
        for i in 0..archivo.len() {
            let mut entry = match archivo.by_index(i) {
                Ok(e) => e,
                Err(_) => continue,
            };
            if entry.is_dir() {
                continue;
            }
            let nombre = entry.name().replace('\\', "/");
            if nombre.starts_with("META-INF/") || nombre.starts_with("META-INF") {
                continue;
            }
            let limpio = nombre.trim_start_matches('/');
            let ext = Path::new(limpio)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let es_img = matches!(ext.as_str(), "png" | "gif");
            let es_audio = matches!(ext.as_str(), "ogg" | "wav");
            if !es_img && !es_audio {
                continue;
            }
            // Nada de rutas que se escapen de la carpeta destino.
            if limpio.is_empty()
                || limpio.split('/').any(|c| c == ".." || c == "")
                || Path::new(limpio).is_absolute()
            {
                continue;
            }
            if entry.size() as usize > MAX_ARCHIVO {
                continue;
            }
            let mut data = Vec::with_capacity(entry.size() as usize);
            entry
                .read_to_end(&mut data)
                .map_err(|e| format!("no se pudo leer {limpio}: {e}"))?;
            total += data.len();
            if total > MAX_JAR * 2 {
                return Err("el jar trae demasiados recursos".to_string());
            }
            let destino = if es_img {
                if limpio.eq_ignore_ascii_case("terrain.png") {
                    tiene_terrain = true;
                }
                temp.join(limpio)
            } else {
                // Los audios van a `sound/`, sin repetir el prefijo si ya lo trae.
                let rel = limpio.strip_prefix("sound/").unwrap_or(limpio);
                temp.join("sound").join(rel)
            };
            if let Some(padre) = destino.parent() {
                std::fs::create_dir_all(padre)
                    .map_err(|e| format!("no se pudo crear la carpeta: {e}"))?;
            }
            std::fs::write(&destino, &data)
                .map_err(|e| format!("no se pudo escribir {limpio}: {e}"))?;
            if es_img {
                imagenes += 1;
            } else {
                sonidos += 1;
            }
        }
        if !tiene_terrain {
            return Err("este jar no tiene terrain.png: no es un jar de esta epoca".to_string());
        }
        let mut texto = format!(
            "{} · {} y {}",
            grupo.jar,
            imagenes,
            if sonidos == 0 {
                "sin sonidos".to_string()
            } else {
                format!("{sonidos} sonidos")
            }
        );
        if !nombre_archivo.trim().is_empty() && nombre_archivo != grupo.jar {
            texto.push_str(&format!(" · {}", nombre_archivo.trim()));
        }
        std::fs::write(temp.join("manifest.txt"), format!("{texto}\n"))
            .map_err(|e| format!("no se pudo escribir el manifiesto: {e}"))?;
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = std::fs::remove_dir_all(&temp);
        return Err(e);
    }
    let final_dir = base.join(grupo_id);
    let _ = std::fs::remove_dir_all(&final_dir);
    if let Err(e) = std::fs::rename(&temp, &final_dir) {
        let _ = std::fs::remove_dir_all(&temp);
        return Err(format!("no se pudo guardar el jar importado: {e}"));
    }
    Ok(Informe {
        imagenes,
        sonidos,
        archivo: nombre_archivo.to_string(),
    })
}

/// Importa un jar desde una ruta del disco (boton "Abrir fichero JAR").
pub fn importar_archivo(grupo_id: &str, ruta: &Path) -> Result<Informe, String> {
    let nombre = ruta
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("jar")
        .to_string();
    let bytes = std::fs::read(ruta).map_err(|e| format!("no se pudo leer el archivo: {e}"))?;
    importar_bytes(grupo_id, &bytes, &nombre)
}

/// Nombre legible de una era.
pub fn era_nombre(era: &str) -> &'static str {
    match era {
        "preclassic" => "Preclásicas",
        "classic" => "Classic (Survival Test)",
        _ => "Indev (0.31+)",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Las 48 builds del launcher (ver `versiones.rs`). Se repiten aqui
    /// porque este modulo tambien se compila dentro del binario `rustium`.
    const BUILDS: [&str; 48] = [
        "rd-131655", "rd-132211", "rd-132328", "rd-20090515", "rd-160052", "rd-161348",
        "mc-161607", "mc-161616", "mc-161625", "mc-161648", "c0.0.3a", "c0.0.9a",
        "c0.0.10a", "c0.0.11a", "c0.0.12a", "c0.0.12a_01", "c0.0.12a_02",
        "c0.0.12a_03", "c0.0.13a", "c0.0.13a_03", "c0.0.14a", "c0.0.14a_08",
        "c0.0.15a", "c0.0.15a_01", "c0.0.15a_02", "c0.0.16a", "c0.0.16a_02",
        "c0.0.17a", "c0.0.18a", "c0.0.18a_02", "c0.0.19a", "c0.0.19a_06",
        "c0.0.20a", "c0.0.20a_02", "c0.0.21a", "c0.0.22a", "c0.0.23a",
        "0.24_SURVIVAL_TEST", "0.25_SURVIVAL_TEST", "0.26_SURVIVAL_TEST",
        "0.27_SURVIVAL_TEST", "0.28_01", "0.29", "0.29_01", "0.29_02", "0.30-c",
        "0.30-s", "0.30_01c",
    ];

    #[test]
    fn cada_build_tiene_grupo() {
        for b in BUILDS {
            assert!(
                grupo_de(b).is_some(),
                "la build {b} no tiene jar importable"
            );
        }
    }

    #[test]
    fn las_survival_test_son_classic_e_indev_empieza_en_031() {
        for g in GRUPOS {
            for b in g.builds {
                // 0.24 a 0.30 (incluidas las Survival Test) son Classic.
                if *b == "0.24_SURVIVAL_TEST"
                    || *b == "0.25_SURVIVAL_TEST"
                    || *b == "0.26_SURVIVAL_TEST"
                    || *b == "0.27_SURVIVAL_TEST"
                    || *b == "0.28_01"
                    || *b == "0.29"
                    || *b == "0.29_01"
                    || *b == "0.29_02"
                    || *b == "0.30-c"
                    || *b == "0.30-s"
                    || *b == "0.30_01c"
                {
                    assert_eq!(g.era, "classic", "{b} debe estar en Classic (Survival Test)");
                }
            }
            assert_ne!(g.era, "indev", "el grupo {} no puede ser Indev", g.id);
        }
    }

    #[test]
    fn los_grupos_no_se_pisan() {
        let mut vistos = Vec::new();
        for g in GRUPOS {
            assert!(!vistos.contains(&g.id), "grupo repetido {}", g.id);
            vistos.push(g.id);
            for b in g.builds {
                let primero = GRUPOS
                    .iter()
                    .find(|x| x.id == *b || x.builds.contains(b))
                    .unwrap();
                assert_eq!(primero.id, g.id, "la build {b} esta en dos grupos");
            }
        }
    }

    #[test]
    fn importar_saca_terrain_y_sonido() {
        let dir = std::env::temp_dir().join(format!(
            "rustium_importar_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::env::set_var("RD_IMPORTADOS_DIR", &dir);
        // Jar minimo en memoria: terrain.png y un ogg.
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("terrain.png", opts).unwrap();
        std::io::Write::write_all(&mut zip, b"\x89PNG\r\n\x1a\nfake").unwrap();
        zip.start_file("sound/step/grass1.ogg", opts).unwrap();
        std::io::Write::write_all(&mut zip, b"OggSfake").unwrap();
        zip.start_file("META-INF/MANIFEST.MF", opts).unwrap();
        std::io::Write::write_all(&mut zip, b"x").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let info = importar_bytes("c0.30-s-1858", &bytes, "prueba.jar").unwrap();
        assert_eq!(info.imagenes, 1);
        assert_eq!(info.sonidos, 1);
        assert!(instalado("c0.30-s-1858"));
        std::env::remove_var("RD_IMPORTADOS");
        assert!(recurso("0.30-s", "terrain.png").is_some());
        assert!(dir_sonidos("0.30-s").is_some());
        set_activo(false);
        assert!(recurso("0.30-s", "terrain.png").is_none());
        set_activo(true);
        assert!(recurso("0.30-s", "terrain.png").is_some());
        let malo = importar_bytes("c0.30-s-1858", b"no es zip", "malo.jar");
        assert!(malo.is_err());
        let _ = std::fs::remove_dir_all(&dir);
        std::env::remove_var("RD_IMPORTADOS_DIR");
    }
}
