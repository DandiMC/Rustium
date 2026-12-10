//! Lista de builds del port, compartida por el launcher de escritorio y el
//! menu de arranque del telefono. El id es el nombre de 2009: es el que usan
//! las carpetas, los mundos y la linea de comandos.
//!
//! `recon` marca las builds cuyo jar no se conserva y `beta` las familias
//! aproximadas (ver `docs/VERIFICACION.md`). `rd-132211` y `rd-132328` usan el
//! motor RubyDung de `legacy::rubydung`; `rd-131655` usa el mundo del tech test
//! de `legacy::cavegame`. Las 48 builds arrancan desde el menu.

pub struct Build {
    pub id: &'static str,
    /// El jar de 2009 no se conserva: el port reconstruye la build.
    pub recon: bool,
    /// Familia aproximada (texturas, fisica, IA o interfaz sin carear).
    pub beta: bool,
    /// El id tiene motor dentro de la biblioteca y se puede arrancar.
    pub disponible: bool,
}

const fn b(id: &'static str, recon: bool, beta: bool, disponible: bool) -> Build {
    Build {
        id,
        recon,
        beta,
        disponible,
    }
}

/// Las 48 builds, en orden de fecha.
pub const BUILDS: [Build; 48] = [
    b("rd-131655", true, false, true),
    b("rd-132211", false, false, true),
    b("rd-132328", false, false, true),
    b("rd-20090515", false, false, true),
    b("rd-160052", false, false, true),
    b("rd-161348", false, false, true),
    b("mc-161607", true, false, true),
    b("mc-161616", true, false, true),
    b("mc-161625", true, false, true),
    b("mc-161648", true, false, true),
    b("c0.0.3a", true, false, true),
    b("c0.0.9a", true, false, true),
    b("c0.0.10a", true, false, true),
    b("c0.0.11a", false, false, true),
    b("c0.0.12a", true, false, true),
    b("c0.0.12a_01", true, false, true),
    b("c0.0.12a_02", true, false, true),
    b("c0.0.12a_03", false, false, true),
    b("c0.0.13a", true, false, true),
    b("c0.0.13a_03", false, false, true),
    b("c0.0.14a", true, false, true),
    b("c0.0.14a_08", false, false, true),
    b("c0.0.15a", true, false, true),
    b("c0.0.15a_01", true, false, true),
    b("c0.0.15a_02", true, false, true),
    b("c0.0.16a", true, false, true),
    b("c0.0.16a_02", true, false, true),
    b("c0.0.17a", true, false, true),
    b("c0.0.18a", true, false, true),
    b("c0.0.18a_02", true, false, true),
    b("c0.0.19a", true, false, true),
    b("c0.0.19a_06", false, false, true),
    b("c0.0.20a", true, false, true),
    b("c0.0.20a_02", false, false, true),
    b("c0.0.21a", true, false, true),
    b("c0.0.22a", true, false, true),
    b("c0.0.23a", true, false, true),
    b("0.24_SURVIVAL_TEST", true, false, true),
    b("0.25_SURVIVAL_TEST", false, true, true),
    b("0.26_SURVIVAL_TEST", true, false, true),
    b("0.27_SURVIVAL_TEST", false, false, true),
    b("0.28_01", false, true, true),
    b("0.29", false, true, true),
    b("0.29_01", false, true, true),
    b("0.29_02", false, true, true),
    b("0.30-c", false, true, true),
    b("0.30-s", false, true, true),
    b("0.30_01c", false, true, true),
];

/// Carpeta de la version dentro de `.minecraft/versions` o `versions`. Coincide
/// con `render::id_de_jar`: varias builds se archivaron con otro nombre.
pub fn carpeta(id: &str) -> String {
    crate::render::id_de_jar(id).to_string()
}

/// Jar del que copia las texturas una build que no tiene el suyo.
/// rd-131655 es anterior a su propio jar (solo hay video): usa el de rd-132211.
pub fn jar_prestado(id: &str) -> Option<&'static str> {
    match id {
        "rd-131655" => Some("rd-132211"),
        _ => None,
    }
}

/// Ruta del jar de una build dentro de una carpeta `.minecraft` (o de su
/// subcarpeta `versions`). Devuelve la ruta aunque el archivo no exista; el
/// menu comprueba `is_file`.
pub fn ruta_jar(raiz: &std::path::Path, id: &str) -> std::path::PathBuf {
    let c = carpeta(id);
    let versiones = if raiz.file_name().is_some_and(|n| n == "versions") {
        raiz.to_path_buf()
    } else {
        raiz.join("versions")
    };
    versiones.join(&c).join(format!("{c}.jar"))
}
