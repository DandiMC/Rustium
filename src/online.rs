//! Contador de jugadores del telefono.
//!
//! Es el mismo servicio que usa el launcher del PC (un proyecto de Supabase con
//! la tabla de presencia y la funcion `ping`/`players_online`): no hay base de
//! datos nueva. El telefono solo manda su id aleatorio de instalacion y la hora,
//! y pregunta cuanta gente hay conectada.

use std::path::PathBuf;
use std::time::Duration;

const SUPABASE_URL: &str = "https://qsjakzjbrbkhpgpgjzex.supabase.co";
const SUPABASE_KEY: &str = "sb_publishable_q4eAwFXmK_VcKyXkSzaIUw_8dphV5p8";

/// Fichero del id aleatorio. En Android el directorio de trabajo ya es la
/// carpeta privada de la app; en el PC, la carpeta de donde se lanza.
fn id_path() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RD_ANDROID_FILES") {
        return Some(PathBuf::from(dir).join("install_id.txt"));
    }
    std::env::current_dir().ok().map(|d| d.join("install_id.txt"))
}

/// Id aleatorio de esta instalacion, hecho una vez. No sale de la maquina, asi
/// que no dice nada del telefono; borrar el fichero empieza otro.
fn install_id() -> Option<String> {
    let p = id_path()?;
    if let Ok(s) = std::fs::read_to_string(&p) {
        let s = s.trim().to_ascii_lowercase();
        if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(s);
        }
    }
    use std::hash::{BuildHasher, Hasher};
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut a = std::collections::hash_map::RandomState::new().build_hasher();
    a.write_u128(now);
    a.write_u32(std::process::id());
    let mut b = std::collections::hash_map::RandomState::new().build_hasher();
    b.write_u128(now.rotate_left(64));
    b.write_u32(std::process::id());
    let id = format!("{:016x}{:016x}", a.finish(), b.finish());
    let _ = std::fs::write(&p, &id);
    Some(id)
}

/// Dice al servidor que esta instalacion sigue abierta. El servidor olvida los
/// ids que llevan 30 dias sin aparecer.
fn ping() {
    let Some(id) = install_id() else { return };
    let body = format!("{{\"p_id\":\"{id}\"}}");
    let _ = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/ping"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_string(&body);
}

/// Jugadores en Rustium ahora mismo. Las filas de mas de tres minutos no
/// cuentan, asi que una app cerrada deja de aparecer sola.
pub fn jugadores_online() -> Option<u64> {
    ping();
    let body = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/players_online"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_string("{}")
        .ok()?
        .into_string()
        .ok()?;
    body.trim().parse().ok()
}
