//! Contador de jugadores y perfil publico del telefono.
//!
//! Es el mismo servicio que usa el launcher del PC (un proyecto de Supabase con
//! la tabla de presencia y las funciones `ping`/`players_online`/`get_profile`/
//! `set_profile`): no hay base de datos nueva. El telefono manda su id aleatorio
//! de instalacion y la hora, pregunta cuanta gente hay conectada y registra su
//! nombre publico igual que el launcher de escritorio.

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

/// Perfil publico de esta instalacion: el nombre elegido junto al id aleatorio.
/// No es una cuenta ni autenticacion; quien tenga el fichero del id puede usar
/// el nombre, igual que en el launcher de PC.
#[derive(Clone, Default)]
pub struct Perfil {
    pub nombre: Option<String>,
    pub cambios: u64,
}

/// Una respuesta RPC. `ok:false` se convierte en el codigo de error del
/// servidor, con la espera pegada si es `rate_limited`.
fn profile_call(rpc: &str, body: &str) -> Result<Perfil, String> {
    let result = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/{rpc}"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(Duration::from_secs(8))
        .send_string(body);
    let text = match result {
        Ok(r) => r.into_string().map_err(|_| "offline".to_string())?,
        Err(ureq::Error::Status(_, r)) => r.into_string().unwrap_or_default(),
        Err(_) => return Err("offline".to_string()),
    };
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.contains("\"ok\":true") {
        let code = json_field(&text, "error").unwrap_or_else(|| "unknown".to_string());
        return Err(match json_number(&text, "retry_after_seconds") {
            Some(secs) => format!("{code}:{secs}"),
            None => code,
        });
    }
    Ok(Perfil {
        nombre: json_field(&text, "username"),
        cambios: json_number(&text, "changes_left").unwrap_or(0),
    })
}

fn get_profile(id: &str) -> Result<Perfil, String> {
    profile_call("get_profile", &format!("{{\"p_id\":\"{id}\"}}"))
}

fn set_profile(id: &str, name: &str) -> Result<Perfil, String> {
    profile_call(
        "set_profile",
        &format!("{{\"p_id\":\"{id}\",\"p_name\":\"{name}\"}}"),
    )
}

/// Reglas del nombre compartidas con el servidor: 3..16 caracteres, empieza
/// por letra, letras/numeros/guion bajo, sin doble guion bajo ni al final.
fn nombre_valido(nombre: &str) -> bool {
    let b = nombre.as_bytes();
    (3..=16).contains(&b.len())
        && b[0].is_ascii_alphabetic()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
        && !nombre.contains("__")
        && !nombre.ends_with('_')
}

/// Nombres a probar con el id de esta instalacion. Si el nombre local esta
/// reservado o cogido (por ejemplo, el de la cuenta de PC), se prueba una
/// variante con sufijo propio del telefono antes de rendirse.
fn candidatos_perfil(nombre_local: &str) -> Vec<String> {
    let base = nombre_local.trim();
    let mut out = Vec::new();
    if nombre_valido(base) {
        out.push(base.to_string());
    }
    let raiz = base.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit());
    if (3..=10).contains(&raiz.len())
        && raiz.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        for sufijo in ["_Movil", "_Movil2", "_Movil3"] {
            let cand = format!("{raiz}{sufijo}");
            if nombre_valido(&cand) && !out.contains(&cand) {
                out.push(cand);
            }
        }
    }
    out
}

/// Prueba a registrar el nombre local (y sus variantes) en el perfil publico.
fn registrar_nombre(id: &str, nombre_local: &str) -> Result<Perfil, String> {
    let candidatos = candidatos_perfil(nombre_local);
    if candidatos.is_empty() {
        return Err("invalid_name".to_string());
    }
    let mut ultimo = Err("invalid_name".to_string());
    for cand in candidatos {
        match set_profile(id, &cand) {
            Ok(p) => return Ok(p),
            Err(e) if e == "reserved_name" || e == "name_taken" => {
                ultimo = Err(e);
            }
            Err(e) => return Err(e),
        }
    }
    ultimo
}

/// Al abrir el menu: lee el perfil de esta instalacion y, si aun no tiene
/// nombre, lo registra con el nombre del jugador (o una variante si el nombre
/// esta reservado u ocupado). Se llama desde un hilo aparte.
pub fn iniciar_perfil(nombre_local: &str) -> Result<Perfil, String> {
    let id = install_id().ok_or_else(|| "bad_id".to_string())?;
    let perfil = get_profile(&id)?;
    if perfil.nombre.is_some() {
        return Ok(perfil);
    }
    registrar_nombre(&id, nombre_local)
}

/// Guardar el nombre actual en el perfil publico (boton de Ajustes). Tambien
/// prueba las variantes si el nombre esta reservado u ocupado.
pub fn registrar_perfil(nombre_local: &str) -> Result<Perfil, String> {
    let id = install_id().ok_or_else(|| "bad_id".to_string())?;
    registrar_nombre(&id, nombre_local)
}

/// Saca un `"key": "value"` de un JSON pequeno sin depender de una libreria.
fn json_field(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next().unwrap_or('\\')),
            _ => out.push(c),
        }
    }
    None
}

/// Lee un numero sin comillas (`"changes_left": 3`) del mismo JSON.
fn json_number(body: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_candidatos_del_perfil_respetan_las_reglas() {
        let c = candidatos_perfil("DandiMC");
        assert_eq!(c[0], "DandiMC");
        assert!(c.contains(&"DandiMC_Movil".to_string()));
        assert!(c.iter().all(|n| nombre_valido(n)));
        assert!(candidatos_perfil("").is_empty());
        assert!(candidatos_perfil("ab").is_empty());
        assert!(candidatos_perfil("DandiMC").len() <= 4);
    }
}
