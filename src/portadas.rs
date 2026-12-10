//! Portadas de las 48 builds para el menu del telefono.
//!
//! Son las mismas capturas que usa el launcher de escritorio
//! (`assets/covers/`), reducidas a 320x180 y metidas en el binario: en Android
//! el APK no puede leer la carpeta del proyecto. Las genera `tmp/portadas.py`.

/// Bytes PNG de la portada de una build, si la tiene.
pub fn portada(id: &str) -> Option<(&'static str, &'static [u8])> {
    let tabla: &[(&'static str, &'static [u8])] = &[
    ("rd-131655", include_bytes!("../mobile/assets/covers/rd131655.png")),
    ("rd-132211", include_bytes!("../mobile/assets/covers/rubydung-rs.png")),
    ("rd-132328", include_bytes!("../mobile/assets/covers/rd132328.png")),
    ("rd-20090515", include_bytes!("../mobile/assets/covers/rd20090515.png")),
    ("rd-160052", include_bytes!("../mobile/assets/covers/rd160052.png")),
    ("rd-161348", include_bytes!("../mobile/assets/covers/rd161348.png")),
    ("mc-161607", include_bytes!("../mobile/assets/covers/mc161607.png")),
    ("mc-161616", include_bytes!("../mobile/assets/covers/mc161616.png")),
    ("mc-161625", include_bytes!("../mobile/assets/covers/mc161625.png")),
    ("mc-161648", include_bytes!("../mobile/assets/covers/mc161648.png")),
    ("c0.0.3a", include_bytes!("../mobile/assets/covers/classic003a.png")),
    ("c0.0.9a", include_bytes!("../mobile/assets/covers/classic009a.png")),
    ("c0.0.10a", include_bytes!("../mobile/assets/covers/classic010a.png")),
    ("c0.0.11a", include_bytes!("../mobile/assets/covers/classic011a.png")),
    ("c0.0.12a", include_bytes!("../mobile/assets/covers/classic012a.png")),
    ("c0.0.12a_01", include_bytes!("../mobile/assets/covers/classic012a01.png")),
    ("c0.0.12a_02", include_bytes!("../mobile/assets/covers/classic012a02.png")),
    ("c0.0.12a_03", include_bytes!("../mobile/assets/covers/classic012a03.png")),
    ("c0.0.13a", include_bytes!("../mobile/assets/covers/classic013a.png")),
    ("c0.0.13a_03", include_bytes!("../mobile/assets/covers/classic013a03.png")),
    ("c0.0.14a", include_bytes!("../mobile/assets/covers/classic014a.png")),
    ("c0.0.14a_08", include_bytes!("../mobile/assets/covers/classic014a08.png")),
    ("c0.0.15a", include_bytes!("../mobile/assets/covers/classic015a.png")),
    ("c0.0.15a_01", include_bytes!("../mobile/assets/covers/classic015a01.png")),
    ("c0.0.15a_02", include_bytes!("../mobile/assets/covers/classic015a02.png")),
    ("c0.0.16a", include_bytes!("../mobile/assets/covers/classic016a.png")),
    ("c0.0.16a_02", include_bytes!("../mobile/assets/covers/classic016a02.png")),
    ("c0.0.17a", include_bytes!("../mobile/assets/covers/classic017a.png")),
    ("c0.0.18a", include_bytes!("../mobile/assets/covers/classic018a.png")),
    ("c0.0.18a_02", include_bytes!("../mobile/assets/covers/classic018a02.png")),
    ("c0.0.19a", include_bytes!("../mobile/assets/covers/classic019a.png")),
    ("c0.0.19a_06", include_bytes!("../mobile/assets/covers/classic019a06.png")),
    ("c0.0.20a", include_bytes!("../mobile/assets/covers/classic020a.png")),
    ("c0.0.20a_02", include_bytes!("../mobile/assets/covers/classic020a02.png")),
    ("c0.0.21a", include_bytes!("../mobile/assets/covers/classic021a.png")),
    ("c0.0.22a", include_bytes!("../mobile/assets/covers/classic022a.png")),
    ("c0.0.23a", include_bytes!("../mobile/assets/covers/classic023a.png")),
    ("0.24_SURVIVAL_TEST", include_bytes!("../mobile/assets/covers/classic024.png")),
    ("0.25_SURVIVAL_TEST", include_bytes!("../mobile/assets/covers/classic025.png")),
    ("0.26_SURVIVAL_TEST", include_bytes!("../mobile/assets/covers/classic026.png")),
    ("0.27_SURVIVAL_TEST", include_bytes!("../mobile/assets/covers/classic027.png")),
    ("0.28_01", include_bytes!("../mobile/assets/covers/classic028.png")),
    ("0.29", include_bytes!("../mobile/assets/covers/classic029.png")),
    ("0.29_01", include_bytes!("../mobile/assets/covers/classic02901.png")),
    ("0.29_02", include_bytes!("../mobile/assets/covers/classic02902.png")),
    ("0.30-c", include_bytes!("../mobile/assets/covers/classic030c.png")),
    ("0.30-s", include_bytes!("../mobile/assets/covers/classic030s.png")),
    ("0.30_01c", include_bytes!("../mobile/assets/covers/classic03001c.png")),
    ];
    tabla
        .iter()
        .find(|(nombre, _)| *nombre == id)
        .copied()
}
