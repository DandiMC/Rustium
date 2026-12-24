//! Rustium: launcher for RubyDung RS.
//!
//! It does not download or redistribute Minecraft: it looks for the player's own
//! copy of rd-132211, checks that its jar carries `terrain.png`, and starts our
//! Rust game with those textures. If no copy is found the player can paste a path
//! by hand or play with the replacement texture the game draws itself.
//!
//! It makes two network requests: an optional read of the project's release
//! list, to tell the user when a newer launcher exists, and an anonymous ping
//! with a random install id for the player counter. Nothing else leaves the
//! computer, and the card in the Legal notice says so.
//!
//! Usage:
//!   rustium                     detect the installed version and play
//!   rustium --status            print which textures will be used and exit
//!   rustium --atlas <path>      use a specific .jar or .png
//!   rustium --dir <folder>      look inside another .minecraft folder
//!   rustium --lang <code>       en, es, pt, fr, de
//!   rustium --console           no window, everything in the terminal
//!   rustium --help

// A window of its own, so opening it does not leave a console behind. Launched
// from a terminal, --console still writes to that terminal as before.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[path = "../crash.rs"]
mod crash;

#[path = "../importar.rs"]
#[allow(dead_code)]
mod importar;

#[path = "../portadas_noticias.rs"]
mod portadas_noticias;

use flate2::read::GzDecoder;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

// --------------------------------------------------------------------- output
// The launcher never prints directly: everything goes through `say!`, which sends
// the line to the window when a UI is attached and to stdout otherwise.
static REPORT: Mutex<Option<Box<dyn Fn(&str) + Send + Sync>>> = Mutex::new(None);

pub fn set_report(f: Box<dyn Fn(&str) + Send + Sync>) {
    if let Ok(mut g) = REPORT.lock() {
        *g = Some(f);
    }
}

pub fn clear_report() {
    if let Ok(mut g) = REPORT.lock() {
        *g = None;
    }
}

fn emit(s: &str) {
    if let Ok(g) = REPORT.lock() {
        if let Some(f) = g.as_ref() {
            f(s);
            return;
        }
    }
    println!("{s}");
}

macro_rules! say {
    () => {
        emit("")
    };
    ($($t:tt)*) => {{
        let _s = format!($($t)*);
        emit(&_s);
    }};
}

const NAME: &str = "Rustium";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The original version the game needs (RubyDung / Minecraft rd-132211).
const GAME_VERSION: &str = "rd-132211";
/// Where we ask whether a newer launcher exists. Override with RUSTIUM_UPDATE_URL
/// (useful for testing against a local file server).
const UPDATE_URL: &str = "https://api.github.com/repos/DandiMC/Rustium/releases/latest";
/// The project's own Supabase, which keeps the player counter (see `send_ping`).
/// The key is the publishable one and travels in the client on purpose: row-level
/// security leaves it only `execute` on the two functions, never a read of the table.
/// RUSTIUM_ONLINE_URL still points the count at a static `{"online": 3}` file, and
/// when neither answers the chip simply does not appear.
const SUPABASE_URL: &str = "https://qsjakzjbrbkhpgpgjzex.supabase.co";
const SUPABASE_KEY: &str = "sb_publishable_q4eAwFXmK_VcKyXkSzaIUw_8dphV5p8";
/// Where the two games are compared: the fraction of the map their spawn is pinned
/// to (the middle, above the terrain). The original gets it as -Drustium.spawn and
/// the port as RD_SPAWN, so the spot is stated once here and each side works out
/// the coordinates from the size of its own world.
const BENCH_SPAWN: f32 = 0.5;

type R<T> = Result<T, String>;

/// Las versiones que trae el launcher, en orden de fecha: las pre-clasicas, la
/// Classic private alpha y las primeras Classics, conservadas o reconstruidas.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GameVersion {
    Rd131655,
    Rd132211,
    Rd132328,
    Rd20090515,
    Rd160052,
    Rd161348,
    Mc161607,
    Mc161616,
    Mc161625,
    Mc161648,
    C003a,
    C009a,
    C010a,
    C0011a,
    C0012a,
    C0012a01,
    C0012a02,
    C0012a03,
    C0013a,
    C0013a03,
    C0014a,
    C0014a08,
    C0015a,
    C0015a01,
    C0015a02,
    C0016a,
    C0016a02,
    C0017a,
    C0018a,
    C0018a02,
    C0019a,
    C0019a06,
    C0020a,
    C0020a02,
    C0021a,
    C0022a,
    C0023a,
    C0024,
    C0025,
    C0026,
    C0027,
    C0028,
    C0029,
    C0029_01,
    C0029_02,
    C0030C,
    C0030S,
    C0030_01C,
}

impl GameVersion {
    const ALL: [GameVersion; 48] = [
        GameVersion::Rd131655,
        GameVersion::Rd132211,
        GameVersion::Rd132328,
        GameVersion::Rd20090515,
        GameVersion::Rd160052,
        GameVersion::Rd161348,
        GameVersion::Mc161607,
        GameVersion::Mc161616,
        GameVersion::Mc161625,
        GameVersion::Mc161648,
        GameVersion::C003a,
        GameVersion::C009a,
        GameVersion::C010a,
        GameVersion::C0011a,
        GameVersion::C0012a,
        GameVersion::C0012a01,
        GameVersion::C0012a02,
        GameVersion::C0012a03,
        GameVersion::C0013a,
        GameVersion::C0013a03,
        GameVersion::C0014a,
        GameVersion::C0014a08,
        GameVersion::C0015a,
        GameVersion::C0015a01,
        GameVersion::C0015a02,
        GameVersion::C0016a,
        GameVersion::C0016a02,
        GameVersion::C0017a,
        GameVersion::C0018a,
        GameVersion::C0018a02,
        GameVersion::C0019a,
        GameVersion::C0019a06,
        GameVersion::C0020a,
        GameVersion::C0020a02,
        GameVersion::C0021a,
        GameVersion::C0022a,
        GameVersion::C0023a,
        GameVersion::C0024,
        GameVersion::C0025,
        GameVersion::C0026,
        GameVersion::C0027,
        GameVersion::C0028,
        GameVersion::C0029,
        GameVersion::C0029_01,
        GameVersion::C0029_02,
        GameVersion::C0030C,
        GameVersion::C0030S,
        GameVersion::C0030_01C,
    ];

    /// The build name, as the original version is called everywhere else.
    fn id(self) -> &'static str {
        match self {
            GameVersion::Rd131655 => "rd-131655",
            GameVersion::Rd132211 => "rd-132211",
            GameVersion::Rd132328 => "rd-132328",
            GameVersion::Rd20090515 => "rd-20090515",
            GameVersion::Rd160052 => "rd-160052",
            GameVersion::Rd161348 => "rd-161348",
            GameVersion::Mc161607 => "mc-161607",
            GameVersion::Mc161616 => "mc-161616",
            GameVersion::Mc161625 => "mc-161625",
            GameVersion::Mc161648 => "mc-161648",
            GameVersion::C003a => "c0.0.3a",
            GameVersion::C009a => "c0.0.9a",
            GameVersion::C010a => "c0.0.10a",
            GameVersion::C0011a => "c0.0.11a",
            GameVersion::C0012a => "c0.0.12a",
            GameVersion::C0012a01 => "c0.0.12a_01",
            GameVersion::C0012a02 => "c0.0.12a_02",
            GameVersion::C0012a03 => "c0.0.12a_03",
            GameVersion::C0013a => "c0.0.13a",
            GameVersion::C0013a03 => "c0.0.13a_03",
            GameVersion::C0014a => "c0.0.14a",
            GameVersion::C0014a08 => "c0.0.14a_08",
            GameVersion::C0015a => "c0.0.15a",
            GameVersion::C0015a01 => "c0.0.15a_01",
            GameVersion::C0015a02 => "c0.0.15a_02",
            GameVersion::C0016a => "c0.0.16a",
            GameVersion::C0016a02 => "c0.0.16a_02",
            GameVersion::C0017a => "c0.0.17a",
            GameVersion::C0018a => "c0.0.18a",
            GameVersion::C0018a02 => "c0.0.18a_02",
            GameVersion::C0019a => "c0.0.19a",
            GameVersion::C0019a06 => "c0.0.19a_06",
            GameVersion::C0020a => "c0.0.20a",
            GameVersion::C0020a02 => "c0.0.20a_02",
            GameVersion::C0021a => "c0.0.21a",
            GameVersion::C0022a => "c0.0.22a",
            GameVersion::C0023a => "c0.0.23a",
            GameVersion::C0024 => "0.24_SURVIVAL_TEST",
            GameVersion::C0025 => "0.25_SURVIVAL_TEST",
            GameVersion::C0026 => "0.26_SURVIVAL_TEST",
            GameVersion::C0027 => "0.27_SURVIVAL_TEST",
            GameVersion::C0028 => "0.28_01",
            GameVersion::C0029 => "0.29",
            GameVersion::C0029_01 => "0.29_01",
            GameVersion::C0029_02 => "0.29_02",
            GameVersion::C0030C => "0.30-c",
            GameVersion::C0030S => "0.30-s",
            GameVersion::C0030_01C => "0.30_01c",
        }
    }

    /// Las seis preclasicas son el bloque 1:1 que ya estaba careado contra el
    /// original; no deben llevar el aviso beta de las reconstrucciones Classic.
    fn preclassic(self) -> bool {
        matches!(
            self,
            GameVersion::Rd131655
                | GameVersion::Rd132211
                | GameVersion::Rd132328
                | GameVersion::Rd20090515
                | GameVersion::Rd160052
                | GameVersion::Rd161348
        )
    }

    /// Classic and 0.25 are the approximate families. The pre-classics stay
    /// out of beta (1:1 block already compared), 0.24 keeps its older status
    /// and 0.27 was ported from its jar. 0.25 is beta again: its models, AI,
    /// HUD, mining and sky were audited against the 0.25 jar, but sound, mob
    /// aim, saving and the menus are still reconstructions that can differ.
    fn beta(self) -> bool {
        !self.preclassic()
            && !matches!(self, GameVersion::C0024 | GameVersion::C0026 | GameVersion::C0027)
    }

    /// G auto-repeat: only where the jar gives G a job. The port spawns a
    /// zombie with G in c0.0.11a-0.23a (`tiene_g_zombi` in juego.rs, key 34 in
    /// the jars) and in rd-20090515/rd-160052 (legacy engine). The Survival
    /// jars read no G at all, 0.26/0.27 drive G themselves and 0.28-0.30 do not
    /// bind it, so the option is hidden there and forced off.
    fn supports_g_repeat(self) -> bool {
        matches!(self, GameVersion::Rd20090515 | GameVersion::Rd160052)
            || (self.id().starts_with("c0.0.") && !matches!(self, GameVersion::C003a))
    }

    /// F3 coordinates: the line hangs on the build's own HUD (`mostrar_version`
    /// in juego.rs) or, in RubyDung, on the F3 file/position overlay. The mc-
    /// builds and c0.0.3a leave the HUD empty on purpose and rd-131655 has no
    /// F3 at all (cavegame.rs: "El original no tenia F3 ni pausa").
    fn supports_coords(self) -> bool {
        !matches!(
            self,
            GameVersion::Rd131655
                | GameVersion::Mc161607
                | GameVersion::Mc161616
                | GameVersion::Mc161625
                | GameVersion::Mc161648
                | GameVersion::C003a
        )
    }

    /// F2 screenshot: the classic loop and the RubyDung app copy the frame
    /// (RD_F2_SHOTS). The rd-131655 tech test has no capture path.
    fn supports_shots(self) -> bool {
        !matches!(self, GameVersion::Rd131655)
    }

    /// F11 fullscreen: every build the launcher starts runs on winit, except
    /// the rd-131655 tech test, which fixes its own window.
    fn supports_fullscreen(self) -> bool {
        !matches!(self, GameVersion::Rd131655)
    }

    /// Own skin: RD_SKIN only reaches the player's arm, and the port draws that
    /// arm for `es_supervivencia` (0.24, 0.25, 0.26, 0.27 and 0.30-s). Earlier
    /// builds never show the player model, and RubyDung keeps the jar's
    /// char.png for its zombies.
    fn supports_skin(self) -> bool {
        matches!(
            self,
            GameVersion::C0024
                | GameVersion::C0025
                | GameVersion::C0026
                | GameVersion::C0027
                | GameVersion::C0030S
        )
    }

    /// Mobs con otra piel: solo donde el port pinta zombi, esqueleto y creeper
    /// con la tira de pieles de `juego.rs` (`es_supervivencia`: 0.24, 0.25,
    /// 0.26, 0.27 y 0.30-s). La arana entra en 0.27 y 0.30-s. Las pre-clasicas
    /// y el creativo 0.28-0.30 no tienen esos mobs.
    fn supports_alt_mobs(self) -> bool {
        self.supports_skin()
    }

    /// Builds whose 2009 jar is not archived. The launcher labels their
    /// display name; their id and world folder stay untouched.
    fn reconstructed(self) -> bool {
        matches!(
            self,
            GameVersion::Rd131655
                | GameVersion::Mc161607
                | GameVersion::Mc161616
                | GameVersion::Mc161625
                | GameVersion::Mc161648
                | GameVersion::C003a
                | GameVersion::C009a
                | GameVersion::C010a
                | GameVersion::C0012a
                | GameVersion::C0012a01
                | GameVersion::C0012a02
                | GameVersion::C0013a
                | GameVersion::C0014a
                | GameVersion::C0015a
                | GameVersion::C0015a01
                | GameVersion::C0015a02
                | GameVersion::C0016a
                | GameVersion::C0016a02
                | GameVersion::C0017a
                | GameVersion::C0018a
                | GameVersion::C0018a02
                | GameVersion::C0019a
                | GameVersion::C0020a
                | GameVersion::C0021a
                | GameVersion::C0022a
                | GameVersion::C0023a
                | GameVersion::C0024
                | GameVersion::C0026
        )
    }

    /// The executable that runs this build.
    fn exe(self) -> &'static str {
        let win = cfg!(windows);
        match self {
            GameVersion::Rd131655 => {
                if win { "rd131655.exe" } else { "rd131655" }
            }
            GameVersion::Rd132211 => {
                if win { "rubydung-rs.exe" } else { "rubydung-rs" }
            }
            GameVersion::Rd132328 => {
                if win { "rd132328.exe" } else { "rd132328" }
            }
            GameVersion::Rd20090515 => {
                if win { "rd20090515.exe" } else { "rd20090515" }
            }
            GameVersion::Rd160052 => {
                if win { "rd160052.exe" } else { "rd160052" }
            }
            GameVersion::Rd161348 => {
                if win { "rd161348.exe" } else { "rd161348" }
            }
            GameVersion::Mc161607 => {
                if win { "mc161607.exe" } else { "mc161607" }
            }
            GameVersion::Mc161616 => {
                if win { "mc161616.exe" } else { "mc161616" }
            }
            GameVersion::Mc161625 => {
                if win { "mc161625.exe" } else { "mc161625" }
            }
            GameVersion::Mc161648 => {
                if win { "mc161648.exe" } else { "mc161648" }
            }
            GameVersion::C003a => {
                if win { "classic003a.exe" } else { "classic003a" }
            }
            GameVersion::C009a => {
                if win { "classic009a.exe" } else { "classic009a" }
            }
            GameVersion::C010a => {
                if win { "classic010a.exe" } else { "classic010a" }
            }
            GameVersion::C0011a => {
                if win { "classic011a.exe" } else { "classic011a" }
            }
            GameVersion::C0012a => {
                if win { "classic012a.exe" } else { "classic012a" }
            }
            GameVersion::C0012a01 => {
                if win { "classic012a01.exe" } else { "classic012a01" }
            }
            GameVersion::C0012a02 => {
                if win { "classic012a02.exe" } else { "classic012a02" }
            }
            GameVersion::C0012a03 => {
                if win { "classic012a03.exe" } else { "classic012a03" }
            }
            GameVersion::C0013a => {
                if win { "classic013a.exe" } else { "classic013a" }
            }
            GameVersion::C0013a03 => {
                if win { "classic013a03.exe" } else { "classic013a03" }
            }
            GameVersion::C0014a => {
                if win { "classic014a.exe" } else { "classic014a" }
            }
            GameVersion::C0014a08 => {
                if win { "classic014a08.exe" } else { "classic014a08" }
            }
            GameVersion::C0015a => {
                if win { "classic015a.exe" } else { "classic015a" }
            }
            GameVersion::C0015a01 => {
                if win { "classic015a01.exe" } else { "classic015a01" }
            }
            GameVersion::C0015a02 => {
                if win { "classic015a02.exe" } else { "classic015a02" }
            }
            GameVersion::C0016a => {
                if win { "classic016a.exe" } else { "classic016a" }
            }
            GameVersion::C0016a02 => {
                if win { "classic016a02.exe" } else { "classic016a02" }
            }
            GameVersion::C0017a => {
                if win { "classic017a.exe" } else { "classic017a" }
            }
            GameVersion::C0018a => {
                if win { "classic018a.exe" } else { "classic018a" }
            }
            GameVersion::C0018a02 => {
                if win { "classic018a02.exe" } else { "classic018a02" }
            }
            GameVersion::C0019a => {
                if win { "classic019a.exe" } else { "classic019a" }
            }
            GameVersion::C0019a06 => {
                if win { "classic019a06.exe" } else { "classic019a06" }
            }
            GameVersion::C0020a => {
                if win { "classic020a.exe" } else { "classic020a" }
            }
            GameVersion::C0020a02 => {
                if win { "classic020a02.exe" } else { "classic020a02" }
            }
            GameVersion::C0021a => {
                if win { "classic021a.exe" } else { "classic021a" }
            }
            GameVersion::C0022a => {
                if win { "classic022a.exe" } else { "classic022a" }
            }
            GameVersion::C0023a => {
                if win { "classic023a.exe" } else { "classic023a" }
            }
            GameVersion::C0024 => {
                if win { "classic024.exe" } else { "classic024" }
            }
            GameVersion::C0025 => {
                if win { "classic025.exe" } else { "classic025" }
            }
            GameVersion::C0026 => {
                if win { "classic026.exe" } else { "classic026" }
            }
            GameVersion::C0027 => {
                if win { "classic027.exe" } else { "classic027" }
            }
            GameVersion::C0028 => {
                if win { "classic028.exe" } else { "classic028" }
            }
            GameVersion::C0029 => {
                if win { "classic029.exe" } else { "classic029" }
            }
            GameVersion::C0029_01 => {
                if win { "classic02901.exe" } else { "classic02901" }
            }
            GameVersion::C0029_02 => {
                if win { "classic02902.exe" } else { "classic02902" }
            }
            GameVersion::C0030C => {
                if win { "classic030c.exe" } else { "classic030c" }
            }
            GameVersion::C0030S => {
                if win { "classic030s.exe" } else { "classic030s" }
            }
            GameVersion::C0030_01C => {
                if win { "classic03001c.exe" } else { "classic03001c" }
            }
        }
    }

    fn from_id(s: &str) -> Option<Self> {
        GameVersion::ALL.iter().copied().find(|v| v.id() == s.trim())
    }
}

/// Visible label for a build. `REC` is only presentation: `GameVersion::id()`
/// remains the exact 2009 name used by folders, saves and command lines.
fn version_display(v: GameVersion) -> String {
    let mut label = v.id().to_string();
    if v.reconstructed() && !v.preclassic() {
        label.push_str("  ·  REC");
    }
    if v.beta() {
        label.push_str("  ·  BETA");
    }
    label
}

/// Clasificacion honesta: las seis preclasicas son el bloque 1:1; Classic y
/// Survival son las familias reconstruidas y aproximadas.
fn beta_note(l: Lang) -> &'static str {
    match l {
        Lang::En => "Classic and 0.25 are BETA: reconstructions with textures, physics, AI, sound and UI that can differ from 2009. The six pre-classic builds, 0.24 and 0.27 are not in beta: the pre-classics are the 1:1 block already compared, 0.24 keeps its older status, and 0.27's slabs, TNT, spider, rain, particles and blink are ported from its jar. 0.25 is beta again: its steps, mob aim, saving and menu toggles are still reconstructed. The 0.28-0.30 builds are beta too: their creative mode is ported from the jar, 0.30-s adds the jar's sheep and spawner, and the block grid is the port's UI.",
        Lang::Es => "Classic y la 0.25 están en BETA: reconstrucciones con texturas, físicas, IA, sonido e interfaz que pueden diferir de 2009. Las seis preclásicas, la 0.24 y la 0.27 no están en beta: las primeras son el bloque 1:1 ya careado, la 0.24 conserva su estado anterior y la 0.27 tiene portadas del jar: sus losas, TNT, araña, lluvia, partículas y parpadeo. La 0.25 vuelve a beta: sus pasos, puntería de mobs, guardado y toggles del menú siguen siendo reconstruidos. Las builds 0.28-0.30 también están en beta: su modo creativo está portado del jar, la 0.30-s añade la oveja y el spawner del jar, y la rejilla de bloques es la interfaz del port.",
        Lang::Pt => "Classic e a 0.25 estão em BETA: reconstruções com texturas, física, IA, som e interface que podem diferir de 2009. As seis pré-clássicas, a 0.24 e a 0.27 não estão em beta: as primeiras são o bloco 1:1 já comparado, a 0.24 mantém o estado anterior e a 0.27 tem portadas do jar as suas lajes, TNT, aranha, chuva, partículas e piscar. A 0.25 volta a beta: os seus passos, pontaria dos mobs, gravação e toggles do menu continuam reconstruídos. As builds 0.28-0.30 também estão em beta: o seu modo criativo está portado, a 0.30-s acrescenta a ovelha e o spawner do jar, e a grelha de blocos é a interface do port.",
        Lang::Fr => "Classic et la 0.25 sont en BÊTA : des reconstructions avec des textures, une physique, une IA, un son et une interface qui peuvent différer de 2009. Les six pré-classiques, la 0.24 et la 0.27 ne sont pas en bêta : les premières sont le bloc 1:1 déjà comparé, la 0.24 garde son ancien statut, et la 0.27 a ses dalles, TNT, araignée, pluie, particules et clignotement portés depuis son jar. La 0.25 repasse en bêta : ses pas, la visée des mobs, la sauvegarde et les toggles du menu restent reconstruits. Les versions 0.28-0.30 sont aussi en bêta : leur mode créatif est porté, la 0.30-s ajoute le mouton et le spawner du jar, et la grille de blocs est l'interface du port.",
        Lang::De => "Classic und 0.25 sind BETA: Rekonstruktionen mit Texturen, Physik, KI, Sound und UI, die von 2009 abweichen können. Die sechs Pre-Classic-Builds, 0.24 und 0.27 sind nicht in Beta: Erstere sind der bereits geprüfte 1:1-Block, 0.24 behält seinen älteren Status, und 0.27 hat Platten, TNT, Spinne, Regen, Partikel und Blinken aus seinem Jar portiert. 0.25 ist wieder Beta: Schritte, Mob-Zielen, Speichern und Menü-Toggles bleiben rekonstruiert. Die Builds 0.28-0.30 sind ebenfalls Beta: ihr Kreativmodus ist portiert, 0.30-s ergänzt das Schaf und den Spawner aus dem Jar, und das Blockraster ist die UI des Ports.",
    }
}

fn reconstructed_note(l: Lang) -> &'static str {
    match l {
        Lang::En => "REC = reconstructed build; not the original 2009 jar",
        Lang::Es => "REC = build reconstruida; no es el jar original de 2009",
        Lang::Pt => "REC = build reconstruída; não é o jar original de 2009",
        Lang::Fr => "REC = version reconstruite ; ce n'est pas le jar original de 2009",
        Lang::De => "REC = rekonstruierter Build; nicht die Original-JAR von 2009",
    }
}

/// One named copy of a build: its own world folder and its own extras. The
/// default instance keeps the old per-version folder, so worlds saved before
/// instances existed are picked up as they are.
#[derive(Clone)]
struct Instance {
    id: String,
    name: String,
    game: GameVersion,
    coords: bool,
    shots: bool,
    fullscreen: bool,
    g_repeat: bool,
    /// Pieles alternativas para zombi, esqueleto, creeper y arana.
    alt_mobs: bool,
    /// Custom game folder; None keeps the default `worlds/<id>`.
    dir: Option<PathBuf>,
    /// Initial window size; 0 on a side means that build's original size.
    width: u32,
    height: u32,
    /// Own PNG skin for this instance; None uses the build's `char.png`.
    skin: Option<PathBuf>,
    /// Instancia fija del evento: usa `rustium_evento.exe` y RD_EVENTO=1.
    evento: bool,
}

impl Instance {
    fn fresh(game: GameVersion) -> Self {
        Instance {
            id: game.id().to_string(),
            name: game.id().to_string(),
            game,
            // Sensible defaults: the extras are opt-out, except the G repeat,
            // which changes how the original behaves.
            coords: true,
            shots: true,
            fullscreen: true,
            g_repeat: false,
            alt_mobs: false,
            dir: None,
            width: 0,
            height: 0,
            skin: None,
            evento: false,
        }
    }
}

/// Draft for the "new instance" dialog: nothing is written to disk until the
/// player presses Create, so the + button never creates a surprise copy.
#[derive(Clone)]
struct NewInstance {
    name: String,
    game: GameVersion,
    coords: bool,
    shots: bool,
    fullscreen: bool,
    g_repeat: bool,
    alt_mobs: bool,
    /// Empty means the default folder. Kept as text while editing.
    dir: String,
    width: String,
    height: String,
    /// Own PNG skin chosen in the dialog; empty means the build's own.
    skin: Option<PathBuf>,
}

impl NewInstance {
    fn fresh(game: GameVersion, name: String) -> Self {
        NewInstance {
            name,
            game,
            coords: true,
            shots: true,
            fullscreen: true,
            g_repeat: false,
            alt_mobs: false,
            dir: String::new(),
            width: String::new(),
            height: String::new(),
            skin: None,
        }
    }
}

/// What the launcher passes to the game for the current instance.
/// Red y nombre que se pasan al juego por entorno (`RD_RED`, `RD_RED_IP`,
/// `RD_NOMBRE`). Vacio en `modo` = un jugador.
#[derive(Clone, Default)]
struct RedOpts {
    modo: String,
    ip: String,
    nombre: String,
}

/// What the launcher passes to the game for the current instance.
#[derive(Clone, Default)]
struct Extras {
    coords: bool,
    shots: bool,
    fullscreen: bool,
    g_repeat: bool,
    alt_mobs: bool,
    width: u32,
    height: u32,
    skin: Option<PathBuf>,
    red: RedOpts,
    evento: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkinModel {
    Classic,
    Slim,
}

impl SkinModel {
    fn key(self) -> &'static str {
        match self {
            SkinModel::Classic => "classic",
            SkinModel::Slim => "slim",
        }
    }

    fn parse(s: &str) -> Self {
        if s.eq_ignore_ascii_case("slim") {
            SkinModel::Slim
        } else {
            SkinModel::Classic
        }
    }
}

#[derive(Clone)]
struct SkinEntry {
    name: String,
    file: String,
    model: SkinModel,
}

#[derive(Debug)]
enum SkinError {
    BadPng,
    BadSize,
    BadName,
    NameTaken,
    Io(String),
}

/// One shared skin collection under `<data>/skins`. The JSON keeps the
/// active file and the metadata; the PNGs live next to it, so reinstalling the
/// launcher does not copy them into each instance.
#[derive(Clone)]
struct SkinStore {
    dir: PathBuf,
    active: Option<String>,
    skins: Vec<SkinEntry>,
}

impl Default for SkinStore {
    fn default() -> Self {
        Self {
            dir: PathBuf::new(),
            active: None,
            skins: Vec::new(),
        }
    }
}

impl SkinStore {
    fn load() -> Self {
        let Some(dir) = data_dir().map(|d| d.join("skins")) else {
            return Self::default();
        };
        Self::load_from(dir)
    }

    fn load_from(dir: PathBuf) -> Self {
        let mut out = SkinStore {
            dir: dir.clone(),
            active: None,
            skins: Vec::new(),
        };
        let Ok(text) = std::fs::read_to_string(dir.join("skins.json")) else {
            return out;
        };
        out.active = skin_json_field(&text, "active").filter(|s| !s.is_empty());
        for line in text.lines() {
            if !line.contains("\"file\"") {
                continue;
            }
            let Some(file) = skin_json_field(line, "file") else { continue };
            let Some(name) = skin_json_field(line, "name") else { continue };
            let model = skin_json_field(line, "model").unwrap_or_else(|| "classic".into());
            if !dir.join(&file).is_file() {
                continue;
            }
            out.skins.push(SkinEntry {
                name,
                file,
                model: SkinModel::parse(&model),
            });
        }
        if out
            .active
            .as_ref()
            .map_or(true, |a| !out.skins.iter().any(|s| &s.file == a))
        {
            out.active = out.skins.first().map(|s| s.file.clone());
        }
        out
    }

    fn save(&self) -> Result<(), SkinError> {
        if self.dir.as_os_str().is_empty() {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| SkinError::Io(e.to_string()))?;
        let active = match &self.active {
            Some(a) => json_string(a),
            None => "null".to_string(),
        };
        let mut text = format!("{{\n  \"active\": {active},\n  \"skins\": [\n");
        for (i, s) in self.skins.iter().enumerate() {
            if i > 0 {
                text.push_str(",\n");
            }
            text.push_str(&format!(
                "    {{\"name\": {}, \"file\": {}, \"model\": {}}}",
                json_string(&s.name),
                json_string(&s.file),
                json_string(s.model.key())
            ));
        }
        text.push_str("\n  ]\n}\n");
        std::fs::write(self.dir.join("skins.json"), text)
            .map_err(|e| SkinError::Io(e.to_string()))
    }

    fn add_from_file(
        &mut self,
        src: &Path,
        model: SkinModel,
    ) -> Result<String, SkinError> {
        let meta = std::fs::metadata(src).map_err(|e| SkinError::Io(e.to_string()))?;
        if meta.len() > 1024 * 1024 {
            return Err(SkinError::BadPng);
        }
        let bytes = std::fs::read(src).map_err(|e| SkinError::Io(e.to_string()))?;
        let img = decode_skin_png(&bytes).ok_or(SkinError::BadPng)?;
        let [w, h] = img.size;
        if !(w == 64 && (h == 32 || h == 64)) || img.pixels.len() != w * h {
            return Err(SkinError::BadSize);
        }
        let base = src
            .file_stem()
            .and_then(|s| s.to_str())
            .map(clean_skin_name)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "skin".to_string());
        let name = self.unique_name(&base);
        let file = self.unique_file(&base);
        std::fs::create_dir_all(&self.dir).map_err(|e| SkinError::Io(e.to_string()))?;
        std::fs::write(self.dir.join(&file), bytes)
            .map_err(|e| SkinError::Io(e.to_string()))?;
        self.skins.push(SkinEntry {
            name: name.clone(),
            file: file.clone(),
            model,
        });
        if self.active.is_none() {
            self.active = Some(file);
        }
        self.save()?;
        Ok(name)
    }

    fn set_active(&mut self, file: &str) -> Result<(), SkinError> {
        if !self.skins.iter().any(|s| s.file == file) {
            return Err(SkinError::BadName);
        }
        self.active = Some(file.to_string());
        self.save()
    }

    fn delete(&mut self, file: &str) -> Result<(), SkinError> {
        if !self.skins.iter().any(|s| s.file == file) {
            return Err(SkinError::BadName);
        }
        self.skins.retain(|s| s.file != file);
        let _ = std::fs::remove_file(self.dir.join(file));
        if self.active.as_deref() == Some(file) {
            self.active = self.skins.first().map(|s| s.file.clone());
        }
        self.save()
    }

    fn rename(&mut self, file: &str, name: &str) -> Result<(), SkinError> {
        let name = clean_skin_name(name);
        if name.is_empty() {
            return Err(SkinError::BadName);
        }
        if self
            .skins
            .iter()
            .any(|s| s.file != file && s.name.eq_ignore_ascii_case(&name))
        {
            return Err(SkinError::NameTaken);
        }
        let Some(skin) = self.skins.iter_mut().find(|s| s.file == file) else {
            return Err(SkinError::BadName);
        };
        skin.name = name;
        self.save()
    }

    fn active_path(&self) -> Option<PathBuf> {
        let active = self.active.as_ref()?;
        let entry = self.skins.iter().find(|s| &s.file == active)?;
        let path = self.dir.join(&entry.file);
        path.is_file().then_some(path)
    }

    fn active_model(&self) -> Option<SkinModel> {
        let active = self.active.as_ref()?;
        self.skins
            .iter()
            .find(|s| &s.file == active)
            .map(|s| s.model)
    }

    fn active_name(&self) -> Option<&str> {
        let active = self.active.as_ref()?;
        self.skins
            .iter()
            .find(|s| &s.file == active)
            .map(|s| s.name.as_str())
    }

    fn unique_name(&self, base: &str) -> String {
        if !self.skins.iter().any(|s| s.name.eq_ignore_ascii_case(base)) {
            return base.to_string();
        }
        for n in 2.. {
            let name = format!("{base} {n}");
            if !self.skins.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
                return name;
            }
        }
        base.to_string()
    }

    fn unique_file(&self, base: &str) -> String {
        let slug = skin_slug(base);
        let first = format!("{slug}.png");
        if !self.skins.iter().any(|s| s.file == first) && !self.dir.join(&first).exists() {
            return first;
        }
        for n in 2.. {
            let file = format!("{slug}-{n}.png");
            if !self.skins.iter().any(|s| s.file == file) && !self.dir.join(&file).exists() {
                return file;
            }
        }
        first
    }
}

#[derive(Clone)]
struct SkinAddDraft {
    path: PathBuf,
    name: String,
    model: SkinModel,
}

fn clean_skin_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if !c.is_control() {
            out.push(c);
        }
        if out.chars().count() >= 40 {
            break;
        }
    }
    out.trim().to_string()
}

fn decode_skin_png(bytes: &[u8]) -> Option<eframe::egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()]
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        _ => return None,
    };
    Some(eframe::egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

fn skin_slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() { "skin".to_string() } else { out }
}

fn json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn skin_json_field(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let i = text.find(&pat)?;
    let rest = &text[i + pat.len()..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start();
    if rest.starts_with("null") {
        return None;
    }
    let rest = &rest[rest.find('"')? + 1..];
    let mut out = String::new();
    let mut esc = false;
    for c in rest.chars() {
        if esc {
            out.push(match c {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                c => c,
            });
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

#[derive(Clone)]
struct Options {
    dir_minecraft: PathBuf,
    /// Texture path chosen by hand (a .jar with terrain.png inside, or a .png).
    atlas: Option<PathBuf>,
    lang: Lang,
    /// Which pre-classic build the Play button starts.
    game: GameVersion,
    status: bool,
    help: bool,
    version: bool,
    console: bool,
    /// Red y nombre del jugador, guardados en config.txt o puestos en la UI.
    red_modo: String,
    red_ip: String,
    red_puerto: String,
    nombre: String,
    /// Archivo .rustium abierto al iniciar (si lo hay), ya aplicado a la red.
    rustium_archivo: Option<ArchivoRustium>,
}

impl RedOpts {
    fn from_opts(opts: &Options) -> Self {
        let modo = red_modo_valido(&opts.red_modo);
        let ip = limpiar_valor_config(&opts.red_ip);
        let puerto = limpiar_valor_config(&opts.red_puerto);
        // Al unirse, IP y puerto viajan juntos como `host:puerto`.
        let ip = if modo == "join" && !ip.is_empty() {
            match parse_destino(&ip, &puerto) {
                Ok(d) => d.direccion(),
                Err(_) => ip,
            }
        } else {
            ip
        };
        RedOpts {
            modo,
            ip,
            nombre: limpiar_valor_config(&opts.nombre),
        }
    }
}

// ------------------------------------------------------------------ languages

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    En,
    Es,
    Pt,
    Fr,
    De,
}

impl Lang {
    const ALL: [Lang; 5] = [Lang::En, Lang::Es, Lang::Pt, Lang::Fr, Lang::De];

    fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
            Lang::Pt => "pt",
            Lang::Fr => "fr",
            Lang::De => "de",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::Pt => "Português",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
        }
    }

    fn from_code(s: &str) -> Option<Lang> {
        let s = s.trim().to_lowercase();
        let head = s.split(['-', '_']).next().unwrap_or("");
        Lang::ALL.into_iter().find(|l| l.code() == head)
    }
}

/// Every string the launcher shows. `{path}`, `{version}` and `{url}` are filled
/// in with `fill()`.
#[derive(Clone, Copy)]
struct Texts {
    tagline: &'static str,
    found_title: &'static str,
    found_src: &'static str,
    manual_src: &'static str,
    missing_title: &'static str,
    missing_src: &'static str,
    path_label: &'static str,
    use_path: &'static str,
    play: &'static str,
    refresh: &'static str,
    how: &'static str,
    launching: &'static str,
    done: &'static str,
    route_ok: &'static str,
    route_bad: &'static str,
    legal_title: &'static str,
    legal_footer: &'static str,
    how_text: &'static str,
    legal: &'static str,
    detected: &'static str,
    manual: &'static str,
    tex_found: &'static str,
    tex_none: &'static str,
    tex_replacement: &'static str,
    starting: &'static str,
    game_exited: &'static str,
    no_game: &'static str,
    close: &'static str,
    help: &'static str,
}

fn fill(template: &str, key: &str, value: &str) -> String {
    template.replace(key, value)
}

fn texts(l: Lang) -> Texts {
    match l {
        Lang::En => Texts {
            close: "Close",
            tagline: "pre-classic Minecraft in Rust",
            found_title: "ORIGINAL TEXTURES",
            found_src: "found on this computer",
            manual_src: "loaded from the path you chose",
            missing_title: "REPLACEMENT TEXTURE",
            missing_src: "no rd-132211 copy on this computer",
            path_label: "ASSET PATH  (.jar with terrain.png inside, or .png)",
            use_path: "Use this path",
            play: "Play",
            refresh: "Refresh",
            how: "How to install",
            launching: "Starting the game...",
            done: "Done. You can play again.",
            route_ok: "Path accepted: {path}",
            route_bad: "That path is not usable (not a jar with terrain.png, not a png): {path}",
            legal_title: "Legal notice",
            legal_footer: "Not affiliated with Microsoft or Mojang · does not include or download Minecraft content",
            how_text: "To get the original textures:\n\n\
                       1. Open the official Minecraft launcher (or MultiMC / Prism / ATLauncher) and \
                       install rd-132211 (enable old versions to see it: pre-classic).\n\
                       2. Come back here and press Refresh.\n\n\
                       If it lives somewhere else, paste the full path to rd-132211.jar (or to a \
                       terrain.png) above and press Use this path.",
            legal: "Rustium is not affiliated with, endorsed by or authorised by Microsoft or Mojang. \
                    \"Minecraft\" is a trademark of Mojang AB.\n\n\
                    This program does not include or download Minecraft content. It opens the copy you \
                    already have on this computer only to read its textures, and if it cannot find one \
                    it draws its own replacement texture.\n\n\
                    Your Minecraft licence applies to your own copy; this launcher does not modify or \
                    redistribute it. It makes two network requests: an optional version check against the \
                    project's release list, and an anonymous ping for the player counter. The ping sends \
                    only a random id created on this computer and the time; no account, name, worlds or IP \
                    are stored, and that id is forgotten after 30 days.\n\n\
                    Rustium is Copyright (c) 2026 DandiMC and is distributed under the Apache License \
                    2.0; the LICENSE and NOTICE files that come with the program must travel with any \
                    copy of it.",
            detected: "detected",
            manual: "chosen by hand",
            tex_found: "  Textures: {path} ({source})",
            tex_none: "  No Minecraft {version} installation found on this computer.",
            tex_replacement: "  Using the replacement texture that ships with the game.",
            starting: "  Starting {path}",
            game_exited: "  The game exited ({status})",
            no_game: "cannot find {name}. Build it with:\n  cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu",
            help: "{name} {version} - launcher for RubyDung RS\n\n\
                   Rustium does not download or redistribute Minecraft. It reads the textures of the\n\
                   copy you already have installed; if it cannot find one it starts the game with its\n\
                   own replacement texture.\n\n\
                   Usage: {name} [options]\n\n\
                   Options:\n  \
                   --status          print which textures will be used and exit\n  \
                   --atlas <path>    use that .jar (with terrain.png inside) or .png\n  \
                   --dir <folder>    look in another .minecraft folder\n  \
                   --lang <code>     en, es, pt, fr, de\n  \
                   --console         no window, everything in the terminal\n  \
                   --help            this help\n  \
                   --version         print the version and exit",
        },
        Lang::Es => Texts {
            close: "Cerrar",
            tagline: "Minecraft preclásico en Rust",
            found_title: "TEXTURAS ORIGINALES",
            found_src: "encontrada en tu equipo",
            manual_src: "cargada desde la ruta que indicaste",
            missing_title: "TEXTURA DE REEMPLAZO",
            missing_src: "no hay copia de rd-132211 en este equipo",
            path_label: "RUTA DEL ASSET  (.jar con terrain.png dentro, o .png)",
            use_path: "Usar esta ruta",
            play: "Jugar",
            refresh: "Revisar",
            how: "Cómo instalarlo",
            launching: "Arrancando el juego...",
            done: "Listo. Puedes volver a jugar.",
            route_ok: "Ruta aceptada: {path}",
            route_bad: "Esa ruta no sirve (no es un jar con terrain.png ni un png): {path}",
            legal_title: "Aviso legal",
            legal_footer: "No afiliado a Microsoft ni a Mojang · no incluye ni descarga contenido de Minecraft",
            how_text: "Para tener las texturas originales:\n\n\
                       1. Abre el launcher oficial de Minecraft (o MultiMC / Prism / ATLauncher) e \
                       instala la versión rd-132211 (aparece al activar las versiones antiguas: pre-classic).\n\
                       2. Vuelve aquí y pulsa Revisar.\n\n\
                       Si la tienes en otra carpeta, pega arriba la ruta completa del rd-132211.jar (o de \
                       un terrain.png) y pulsa Usar esta ruta.",
            legal: "Rustium no está afiliado, asociado, autorizado ni respaldado por Microsoft ni por Mojang. \
                    \"Minecraft\" es una marca de Mojang AB.\n\n\
                    Este programa no incluye ni descarga contenido de Minecraft. Abre la copia que ya tienes \
                    en este equipo solo para leer sus texturas y, si no encuentra ninguna, dibuja su propia \
                    textura de reemplazo.\n\n\
                    La licencia de Minecraft se aplica a tu copia; este launcher no la modifica ni la \
                    redistribuye. Hace dos peticiones de red: una comprobación opcional de versión contra la \
                    lista de versiones del proyecto y un aviso anónimo para el contador de jugadores. Ese \
                    aviso envía solo un identificador aleatorio creado en este equipo y la hora; no se \
                    guarda ninguna cuenta, nombre, mundo ni IP, y ese identificador se borra a los 30 días.\n\n\
                    Rustium es Copyright (c) 2026 DandiMC y se distribuye bajo la licencia Apache 2.0; \
                    los archivos LICENSE y NOTICE que acompañan al programa deben conservarse en \
                    cualquier copia.",
            detected: "detectada",
            manual: "ruta elegida a mano",
            tex_found: "  Texturas: {path} ({source})",
            tex_none: "  No encuentro Minecraft {version} instalado en este equipo.",
            tex_replacement: "  Se usará la textura de reemplazo que trae el juego.",
            starting: "  Arrancando {path}",
            game_exited: "  El juego terminó ({status})",
            no_game: "no encuentro {name}. Compílalo con:\n  cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu",
            help: "{name} {version} - launcher de RubyDung RS\n\n\
                   Rustium no descarga ni redistribuye Minecraft. Lee las texturas de la copia que ya\n\
                   tengas instalada; si no encuentra ninguna, arranca el juego con su propia textura de\n\
                   reemplazo.\n\n\
                   Uso: {name} [opciones]\n\n\
                   Opciones:\n  \
                   --status          dice qué texturas se van a usar y sale\n  \
                   --atlas <ruta>    usa ese .jar (con terrain.png dentro) o .png\n  \
                   --dir <carpeta>   mira en otra carpeta .minecraft\n  \
                   --lang <code>     en, es, pt, fr, de\n  \
                   --console         sin ventana, todo en la terminal\n  \
                   --help            esta ayuda\n  \
                   --version         muestra la versión y sale",
        },
        Lang::Pt => Texts {
            close: "Fechar",
            tagline: "Minecraft pré-clássico em Rust",
            found_title: "TEXTURAS ORIGINAIS",
            found_src: "encontradas neste computador",
            manual_src: "carregadas do caminho que indicaste",
            missing_title: "TEXTURA SUBSTITUTA",
            missing_src: "não há cópia de rd-132211 neste computador",
            path_label: "CAMINHO DO ASSET  (.jar com terrain.png dentro, ou .png)",
            use_path: "Usar este caminho",
            play: "Jogar",
            refresh: "Procurar",
            how: "Como instalar",
            launching: "A iniciar o jogo...",
            done: "Pronto. Podes voltar a jogar.",
            route_ok: "Caminho aceite: {path}",
            route_bad: "Esse caminho não serve (não é um jar com terrain.png nem um png): {path}",
            legal_title: "Aviso legal",
            legal_footer: "Sem vínculo com a Microsoft ou a Mojang · não inclui nem descarrega conteúdo do Minecraft",
            how_text: "Para teres as texturas originais:\n\n\
                       1. Abre o launcher oficial do Minecraft (ou MultiMC / Prism / ATLauncher) e \
                       instala a versão rd-132211 (aparece ao ativar as versões antigas: pre-classic).\n\
                       2. Volta aqui e carrega em Procurar.\n\n\
                       Se estiver noutra pasta, cola acima o caminho completo do rd-132211.jar (ou de um \
                       terrain.png) e carrega em Usar este caminho.",
            legal: "O Rustium não está afiliado, associado, autorizado nem apoiado pela Microsoft nem pela \
                    Mojang. \"Minecraft\" é uma marca da Mojang AB.\n\n\
                    Este programa não inclui nem descarrega conteúdo do Minecraft. Abre a cópia que já tens \
                    neste computador apenas para ler as suas texturas e, se não encontrar nenhuma, desenha a \
                    sua própria textura substituta.\n\n\
                    A licença do Minecraft aplica-se à tua cópia; este launcher não a modifica nem a \
                    redistribui. Faz dois pedidos de rede: uma verificação opcional de versão contra a lista \
                    de versões do projeto e um aviso anónimo para o contador de jogadores. Esse aviso envia \
                    apenas um identificador aleatório criado neste computador e a hora; não é guardada \
                    nenhuma conta, nome, mundo nem IP, e esse identificador é apagado aos 30 dias.\n\n\
                    O Rustium é Copyright (c) 2026 DandiMC e é distribuído ao abrigo da licença \
                    Apache 2.0; os ficheiros LICENSE e NOTICE que acompanham o programa devem ser \
                    mantidos em qualquer cópia.",
            detected: "detetada",
            manual: "caminho escolhido à mão",
            tex_found: "  Texturas: {path} ({source})",
            tex_none: "  Não encontro o Minecraft {version} instalado neste computador.",
            tex_replacement: "  Vai ser usada a textura substituta que vem com o jogo.",
            starting: "  A arrancar {path}",
            game_exited: "  O jogo terminou ({status})",
            no_game: "não encontro {name}. Compila-o com:\n  cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu",
            help: "{name} {version} - launcher do RubyDung RS\n\n\
                   O Rustium não descarrega nem redistribui o Minecraft. Lê as texturas da cópia que já\n\
                   tens instalada; se não encontrar nenhuma, arranca o jogo com a sua própria textura\n\
                   substituta.\n\n\
                   Uso: {name} [opções]\n\n\
                   Opções:\n  \
                   --status          diz que texturas vão ser usadas e sai\n  \
                   --atlas <caminho> usa esse .jar (com terrain.png dentro) ou .png\n  \
                   --dir <pasta>     procura noutra pasta .minecraft\n  \
                   --lang <code>     en, es, pt, fr, de\n  \
                   --console         sem janela, tudo no terminal\n  \
                   --help            esta ajuda\n  \
                   --version         mostra a versão e sai",
        },
        Lang::Fr => Texts {
            close: "Fermer",
            tagline: "Minecraft pré-classique en Rust",
            found_title: "TEXTURES D'ORIGINE",
            found_src: "trouvées sur cet ordinateur",
            manual_src: "chargées depuis le chemin indiqué",
            missing_title: "TEXTURE DE REMPLACEMENT",
            missing_src: "aucune copie de rd-132211 sur cet ordinateur",
            path_label: "CHEMIN DE L'ASSET  (.jar contenant terrain.png, ou .png)",
            use_path: "Utiliser ce chemin",
            play: "Jouer",
            refresh: "Actualiser",
            how: "Comment l'installer",
            launching: "Démarrage du jeu...",
            done: "Terminé. Vous pouvez rejouer.",
            route_ok: "Chemin accepté : {path}",
            route_bad: "Ce chemin ne convient pas (ni jar avec terrain.png, ni png) : {path}",
            legal_title: "Mentions légales",
            legal_footer: "Sans lien avec Microsoft ou Mojang · n'inclut pas et ne télécharge pas de contenu Minecraft",
            how_text: "Pour avoir les textures d'origine :\n\n\
                       1. Ouvrez le launcher officiel de Minecraft (ou MultiMC / Prism / ATLauncher) et \
                       installez la version rd-132211 (activez les anciennes versions : pre-classic).\n\
                       2. Revenez ici et cliquez sur Actualiser.\n\n\
                       Si elle se trouve ailleurs, collez ci-dessus le chemin complet du rd-132211.jar (ou \
                       d'un terrain.png) et cliquez sur Utiliser ce chemin.",
            legal: "Rustium n'est ni affilié à, ni approuvé par, ni autorisé par Microsoft ou Mojang. \
                    « Minecraft » est une marque de Mojang AB.\n\n\
                    Ce programme n'inclut ni ne télécharge de contenu Minecraft. Il ouvre la copie que vous \
                    avez déjà sur cet ordinateur uniquement pour lire ses textures et, s'il n'en trouve \
                    aucune, dessine sa propre texture de remplacement.\n\n\
                    Votre licence Minecraft s'applique à votre propre copie ; ce launcher ne la modifie pas \
                    et ne la redistribue pas. Il fait deux requêtes réseau : une vérification facultative de \
                    version auprès de la liste des versions du projet, et un signal anonyme pour le compteur \
                    de joueurs. Ce signal n'envoie qu'un identifiant aléatoire créé sur cet ordinateur et \
                    l'heure ; aucun compte, nom, monde ni IP n'est conservé, et cet identifiant est effacé au \
                    bout de 30 jours.\n\n\
                    Rustium est Copyright (c) 2026 DandiMC et est distribué sous la licence Apache \
                    2.0 ; les fichiers LICENSE et NOTICE fournis avec le programme doivent être \
                    conservés avec toute copie.",
            detected: "détectée",
            manual: "chemin choisi à la main",
            tex_found: "  Textures : {path} ({source})",
            tex_none: "  Aucune installation de Minecraft {version} trouvée sur cet ordinateur.",
            tex_replacement: "  Utilisation de la texture de remplacement fournie avec le jeu.",
            starting: "  Démarrage de {path}",
            game_exited: "  Le jeu s'est fermé ({status})",
            no_game: "impossible de trouver {name}. Compilez-le avec :\n  cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu",
            help: "{name} {version} - launcher pour RubyDung RS\n\n\
                   Rustium ne télécharge ni ne redistribue Minecraft. Il lit les textures de la copie que\n\
                   vous avez déjà installée ; s'il n'en trouve aucune, il lance le jeu avec sa propre\n\
                   texture de remplacement.\n\n\
                   Utilisation : {name} [options]\n\n\
                   Options :\n  \
                   --status          affiche les textures utilisées et quitte\n  \
                   --atlas <chemin>  utilise ce .jar (avec terrain.png) ou .png\n  \
                   --dir <dossier>   cherche dans un autre dossier .minecraft\n  \
                   --lang <code>     en, es, pt, fr, de\n  \
                   --console         sans fenêtre, tout dans le terminal\n  \
                   --help            cette aide\n  \
                   --version         affiche la version et quitte",
        },
        Lang::De => Texts {
            close: "Schließen",
            tagline: "pre-classic Minecraft in Rust",
            found_title: "ORIGINALTEXTUREN",
            found_src: "auf diesem Computer gefunden",
            manual_src: "aus dem angegebenen Pfad geladen",
            missing_title: "ERSATZTEXTUR",
            missing_src: "keine rd-132211-Kopie auf diesem Computer",
            path_label: "PFAD ZUM ASSET  (.jar mit terrain.png darin, oder .png)",
            use_path: "Diesen Pfad verwenden",
            play: "Spielen",
            refresh: "Suchen",
            how: "Installation",
            launching: "Spiel wird gestartet...",
            done: "Fertig. Du kannst wieder spielen.",
            route_ok: "Pfad übernommen: {path}",
            route_bad: "Dieser Pfad taugt nicht (kein jar mit terrain.png, kein png): {path}",
            legal_title: "Rechtlicher Hinweis",
            legal_footer: "Nicht mit Microsoft oder Mojang verbunden · enthält und lädt keine Minecraft-Inhalte",
            how_text: "So bekommst du die Originaltexturen:\n\n\
                       1. Öffne den offiziellen Minecraft-Launcher (oder MultiMC / Prism / ATLauncher) und \
                       installiere rd-132211 (alte Versionen aktivieren: pre-classic).\n\
                       2. Komm hierher zurück und klicke auf Suchen.\n\n\
                       Liegt sie woanders, füge oben den kompletten Pfad zur rd-132211.jar (oder zu einer \
                       terrain.png) ein und klicke auf Diesen Pfad verwenden.",
            legal: "Rustium ist weder mit Microsoft noch mit Mojang verbunden, von ihnen autorisiert oder \
                    unterstützt. „Minecraft“ ist eine Marke von Mojang AB.\n\n\
                    Dieses Programm enthält keine Minecraft-Inhalte und lädt keine herunter. Es öffnet die \
                    Kopie, die du bereits auf diesem Computer hast, nur um deren Texturen zu lesen; findet es \
                    keine, zeichnet es eine eigene Ersatztextur.\n\n\
                    Deine Minecraft-Lizenz gilt für deine eigene Kopie; dieser Launcher verändert sie nicht \
                    und gibt sie nicht weiter. Er stellt zwei Netzwerkanfragen: eine optionale \
                    Versionsprüfung gegen die Versionsliste des Projekts und ein anonymes Signal für den \
                    Spielerzähler. Dieses Signal sendet nur eine auf diesem Computer erzeugte \
                    Zufallskennung und die Uhrzeit; weder Konto, Name, Welt noch IP werden gespeichert, und \
                    die Kennung wird nach 30 Tagen gelöscht.\n\n\
                    Rustium ist Copyright (c) 2026 DandiMC und wird unter der Apache-Lizenz 2.0 \
                    verbreitet; die Dateien LICENSE und NOTICE neben dem Programm müssen bei jeder \
                    Kopie erhalten bleiben.",
            detected: "gefunden",
            manual: "Pfad von Hand gewählt",
            tex_found: "  Texturen: {path} ({source})",
            tex_none: "  Keine Minecraft-{version}-Installation auf diesem Computer gefunden.",
            tex_replacement: "  Es wird die mitgelieferte Ersatztextur verwendet.",
            starting: "  Starte {path}",
            game_exited: "  Das Spiel wurde beendet ({status})",
            no_game: "{name} nicht gefunden. Baue es mit:\n  cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu",
            help: "{name} {version} - Launcher für RubyDung RS\n\n\
                   Rustium lädt Minecraft weder herunter noch gibt es Minecraft weiter. Es liest die\n\
                   Texturen der bereits installierten Kopie; findet es keine, startet es das Spiel mit\n\
                   seiner eigenen Ersatztextur.\n\n\
                   Aufruf: {name} [Optionen]\n\n\
                   Optionen:\n  \
                   --status          zeigt die verwendeten Texturen und beendet\n  \
                   --atlas <pfad>    nutzt diese .jar (mit terrain.png) oder .png\n  \
                   --dir <ordner>    sucht in einem anderen .minecraft-Ordner\n  \
                   --lang <code>     en, es, pt, fr, de\n  \
                   --console         kein Fenster, alles im Terminal\n  \
                   --help            diese Hilfe\n  \
                   --version         zeigt die Version und beendet",
        },
    }
}

/// Strings for the launcher shell (rail, tabs, news, update banner). Kept apart
/// from `Texts` so the launcher layout can change without touching the console
/// messages.
#[derive(Clone, Copy)]
struct UiTexts {
    sidebar_instances: &'static str,
    /// Titulo de la categoria de instalacion de la pagina de Play.
    play_setup: &'static str,
    instance_ready: &'static str,
    instance_replacement: &'static str,
    instance_new: &'static str,
    instance_new_title: &'static str,
    instance_version: &'static str,
    instance_game_dir: &'static str,
    instance_resolution: &'static str,
    instance_dir_hint: &'static str,
    instance_resolution_hint: &'static str,
    browse: &'static str,
    instance_extras: &'static str,
    instance_create: &'static str,
    instance_copy_suffix: &'static str,
    instance_options: &'static str,
    instance_name: &'static str,
    extra_coords: &'static str,
    extra_shots: &'static str,
    extra_fullscreen: &'static str,
    extra_grepeat: &'static str,
    extra_alt_mobs: &'static str,
    instance_duplicate: &'static str,
    instance_delete: &'static str,
    instance_delete_hint: &'static str,
    close: &'static str,
    // Worlds and installs tab.
    tab_worlds: &'static str,
    // Screenshots tab.
    tab_shots: &'static str,
    tab_logs: &'static str,
    tab_settings: &'static str,
    shortcuts: &'static str,
    shots_title: &'static str,
    shots_intro: &'static str,
    shots_none: &'static str,
    shots_open: &'static str,
    // Players online chip; `{n}` is filled in with `fill()`.
    online_players_one: &'static str,
    online_players_many: &'static str,
    // Shown under the version picker in the instance options.
    instance_version_hint: &'static str,
    worlds_title: &'static str,
    worlds_intro: &'static str,
    world_none: &'static str,
    world_word: &'static str,
    worlds_solo: &'static str,
    worlds_multi: &'static str,
    worlds_empty: &'static str,
    instances_title: &'static str,
    instances_intro: &'static str,
    instance_missing: &'static str,
    delete: &'static str,
    delete_sure: &'static str,
    cancel: &'static str,
    deleted: &'static str,
    version_label: &'static str,
    language_label: &'static str,
    folder: &'static str,
    tab_news: &'static str,
    n1_title: &'static str,
    n1_date: &'static str,
    n1_short: &'static str,
    n1_body: &'static str,
    n2_short: &'static str,
    n2_title: &'static str,
    n2_date: &'static str,
    n2_body: &'static str,
    update_available: &'static str,
    update_now: &'static str,
    update_downloading: &'static str,
    update_ready: &'static str,
    update_page: &'static str,
    // Why an update stopped before running anything. `{path}`, `{err}`, `{size}`,
    // `{limit}`, `{expected}` and `{got}` are filled in with `fill()`.
    upd_no_installer: &'static str,
    upd_no_folder: &'static str,
    upd_cannot_create: &'static str,
    upd_https_only: &'static str,
    upd_no_digest: &'static str,
    upd_too_big: &'static str,
    upd_download_failed: &'static str,
    upd_cannot_write: &'static str,
    upd_interrupted: &'static str,
    upd_over_cap: &'static str,
    upd_sha_mismatch: &'static str,
    see_more: &'static str,
    see_less: &'static str,
    measure_fps: &'static str,
    bench_running: &'static str,
    bench_java_wait: &'static str,
    bench_missing: &'static str,
    bench_locked: &'static str,
}

/// The profile dialog and the skin picker. Kept apart from `UiTexts` because
/// these strings only make sense together and the struct stays small.
struct ProfileTexts {
    title: &'static str,
    intro: &'static str,
    label: &'static str,
    rules: &'static str,
    changes: &'static str,
    noname: &'static str,
    no_name: &'static str,
    save: &'static str,
    cancel: &'static str,
    disclaimer: &'static str,
    skin_label: &'static str,
    skin_none: &'static str,
    skin_choose: &'static str,
    skin_clear: &'static str,
    skin_hint: &'static str,
    skin_bad: &'static str,
    foto_label: &'static str,
    foto_choose: &'static str,
    foto_clear: &'static str,
    foto_hint: &'static str,
    foto_bad: &'static str,
}

/// Strings for the shared skin library. Kept apart from the instance dialog so
/// the panel can grow without touching every language of the shell.
struct SkinTexts {
    title: &'static str,
    intro: &'static str,
    add: &'static str,
    empty: &'static str,
    active: &'static str,
    use_skin: &'static str,
    rename: &'static str,
    delete: &'static str,
    name_label: &'static str,
    model_label: &'static str,
    classic: &'static str,
    slim: &'static str,
    save: &'static str,
    cancel: &'static str,
    bad_png: &'static str,
    bad_size: &'static str,
    bad_name: &'static str,
    name_taken: &'static str,
    io_error: &'static str,
    added: &'static str,
    deleted: &'static str,
    active_now: &'static str,
    unsupported: &'static str,
}

/// Server settings tab (single player / host / join). Kept apart like the
/// skin texts so the shell languages stay readable.
struct ServerTexts {
    title: &'static str,
    intro: &'static str,
    solo: &'static str,
    solo_hint: &'static str,
    host: &'static str,
    host_hint: &'static str,
    join: &'static str,
    join_hint: &'static str,
    ip_label: &'static str,
    ip_hint: &'static str,
    port_label: &'static str,
    port_hint: &'static str,
    host_ip: &'static str,
    host_note: &'static str,
    save: &'static str,
    saved_title: &'static str,
    saved_empty: &'static str,
    use_server: &'static str,
    delete: &'static str,
    saved_ok: &'static str,
    bad_host: &'static str,
    bad_port: &'static str,
    note: &'static str,
}

fn server_texts(l: Lang) -> ServerTexts {
    match l {
        Lang::En => ServerTexts {
            title: "Server",
            intro: "Pick how to play. The choice is saved and applied when you press Play.",
            solo: "Single player",
            solo_hint: "Play alone, no connection.",
            host: "Create server",
            host_hint: "Open this world so others on your network or by IP can join.",
            join: "Join server",
            join_hint: "Enter another player's world on your network or type their IP.",
            ip_label: "SERVER IP OR HOST",
            ip_hint: "192.168.1.10 or my-server.net (empty = search local network)",
            port_label: "PORT",
            port_hint: "45731",
            host_ip: "YOUR LOCAL IP",
            host_note: "Others join with this address: {addr}",
            save: "Save server",
            saved_title: "SAVED SERVERS",
            saved_empty: "No saved servers yet. Type an address and press Save server.",
            use_server: "Use",
            delete: "Delete",
            saved_ok: "Server saved.",
            bad_host: "Type an IP or a host name (no spaces).",
            bad_port: "The port must be between 1 and 65535.",
            note: "Default port TCP/UDP 45731. In game, press T to open chat.",
        },
        Lang::Es => ServerTexts {
            title: "Servidor",
            intro: "Elige como jugar. La opcion se guarda y se aplica al pulsar Play.",
            solo: "Un jugador",
            solo_hint: "Juega solo, sin conexion.",
            host: "Crear servidor",
            host_hint: "Abre este mundo para que entren otros de tu red o por IP.",
            join: "Unirse a servidor",
            join_hint: "Entra al mundo de otro jugador de tu red o escribe su IP.",
            ip_label: "IP O HOST DEL SERVIDOR",
            ip_hint: "192.168.1.10 o mi-servidor.net (vacio = buscar en la red local)",
            port_label: "PUERTO",
            port_hint: "45731",
            host_ip: "TU IP LOCAL",
            host_note: "Los demas entran con esta direccion: {addr}",
            save: "Guardar servidor",
            saved_title: "SERVIDORES GUARDADOS",
            saved_empty: "Aun no hay servidores guardados. Escribe una direccion y pulsa Guardar servidor.",
            use_server: "Usar",
            delete: "Borrar",
            saved_ok: "Servidor guardado.",
            bad_host: "Escribe una IP o un nombre de host (sin espacios).",
            bad_port: "El puerto debe estar entre 1 y 65535.",
            note: "Puerto por defecto TCP/UDP 45731. Dentro de la partida, pulsa T para abrir el chat.",
        },
        Lang::Pt => ServerTexts {
            title: "Servidor",
            intro: "Escolhe como jogar. A opcao fica guardada e aplica-se ao carregar em Jogar.",
            solo: "Um jogador",
            solo_hint: "Joga sozinho, sem ligacao.",
            host: "Criar servidor",
            host_hint: "Abre este mundo para outros da tua rede ou por IP entrar.",
            join: "Entrar no servidor",
            join_hint: "Entra no mundo de outro jogador da tua rede ou escreve o IP.",
            ip_label: "IP OU HOST DO SERVIDOR",
            ip_hint: "192.168.1.10 ou o-meu-servidor.net (vazio = procurar na rede local)",
            port_label: "PORTA",
            port_hint: "45731",
            host_ip: "O TEU IP LOCAL",
            host_note: "Os outros entram com este endereco: {addr}",
            save: "Guardar servidor",
            saved_title: "SERVIDORES GUARDADOS",
            saved_empty: "Ainda nao ha servidores guardados. Escreve um endereco e carrega em Guardar servidor.",
            use_server: "Usar",
            delete: "Apagar",
            saved_ok: "Servidor guardado.",
            bad_host: "Escreve um IP ou um nome de host (sem espacos).",
            bad_port: "A porta deve estar entre 1 e 65535.",
            note: "Porta por omissao TCP/UDP 45731. No jogo, carrega em T para abrir o chat.",
        },
        Lang::Fr => ServerTexts {
            title: "Serveur",
            intro: "Choisis comment jouer. Le choix est enregistre et applique au clic sur Jouer.",
            solo: "Solo",
            solo_hint: "Jouer seul, sans connexion.",
            host: "Creer un serveur",
            host_hint: "Ouvre ce monde aux autres joueurs de ton reseau ou par IP.",
            join: "Rejoindre un serveur",
            join_hint: "Entre dans le monde d'un autre joueur de ton reseau ou tape son IP.",
            ip_label: "IP OU HOTE DU SERVEUR",
            ip_hint: "192.168.1.10 ou mon-serveur.net (vide = chercher sur le reseau local)",
            port_label: "PORT",
            port_hint: "45731",
            host_ip: "TON IP LOCALE",
            host_note: "Les autres rejoignent avec cette adresse : {addr}",
            save: "Enregistrer le serveur",
            saved_title: "SERVEURS ENREGISTRES",
            saved_empty: "Aucun serveur enregistre. Tape une adresse et clique sur Enregistrer le serveur.",
            use_server: "Utiliser",
            delete: "Supprimer",
            saved_ok: "Serveur enregistre.",
            bad_host: "Tape une IP ou un nom d'hote (sans espaces).",
            bad_port: "Le port doit etre entre 1 et 65535.",
            note: "Port par defaut TCP/UDP 45731. En jeu, appuie sur T pour ouvrir le chat.",
        },
        Lang::De => ServerTexts {
            title: "Server",
            intro: "Wahle, wie du spielen willst. Die Wahl wird gespeichert und bei Play angewendet.",
            solo: "Einzelspieler",
            solo_hint: "Allein spielen, ohne Verbindung.",
            host: "Server erstellen",
            host_hint: "Offnet diese Welt fur andere in deinem Netzwerk oder per IP.",
            join: "Server beitreten",
            join_hint: "Betritt die Welt eines anderen Spielers im Netzwerk oder gib seine IP ein.",
            ip_label: "SERVER-IP ODER HOST",
            ip_hint: "192.168.1.10 oder mein-server.net (leer = im lokalen Netzwerk suchen)",
            port_label: "PORT",
            port_hint: "45731",
            host_ip: "DEINE LOKALE IP",
            host_note: "Andere treten mit dieser Adresse bei: {addr}",
            save: "Server speichern",
            saved_title: "GESPEICHERTE SERVER",
            saved_empty: "Noch keine Server gespeichert. Gib eine Adresse ein und drucke Server speichern.",
            use_server: "Benutzen",
            delete: "Loschen",
            saved_ok: "Server gespeichert.",
            bad_host: "Gib eine IP oder einen Hostnamen ein (ohne Leerzeichen).",
            bad_port: "Der Port muss zwischen 1 und 65535 liegen.",
            note: "Standardport TCP/UDP 45731. Im Spiel offnet T den Chat.",
        },
    }
}

fn skin_texts(l: Lang) -> SkinTexts {
    match l {
        Lang::En => SkinTexts {
            title: "Skins",
            intro: "Upload one skin and use it in every instance that supports skins.",
            add: "Add skin",
            empty: "No skins yet. Add a 64×64 or 64×32 PNG.",
            active: "ACTIVE",
            use_skin: "Use",
            rename: "Rename",
            delete: "Delete",
            name_label: "NAME",
            model_label: "MODEL",
            classic: "Classic (4-pixel arms)",
            slim: "Slim (3-pixel arms)",
            save: "Save",
            cancel: "Cancel",
            bad_png: "That file is not a valid PNG.",
            bad_size: "The PNG must be 64×64 or 64×32 pixels.",
            bad_name: "Enter a name for the skin.",
            name_taken: "A skin with that name already exists.",
            io_error: "The skin could not be saved.",
            added: "Skin added: {name}",
            deleted: "Skin deleted.",
            active_now: "Active skin: {name}",
            unsupported: "Skins reach 0.24–0.27 and 0.30-s; other builds keep their own character.",
        },
        Lang::Es => SkinTexts {
            title: "Skins",
            intro: "Sube una skin una vez y úsala en todas las instancias que admiten skins.",
            add: "Añadir skin",
            empty: "Todavía no hay skins. Añade un PNG de 64×64 o 64×32.",
            active: "ACTIVA",
            use_skin: "Usar",
            rename: "Renombrar",
            delete: "Borrar",
            name_label: "NOMBRE",
            model_label: "MODELO",
            classic: "Clásico (brazos de 4)",
            slim: "Fino (brazos de 3)",
            save: "Guardar",
            cancel: "Cancelar",
            bad_png: "Ese archivo no es un PNG válido.",
            bad_size: "El PNG debe medir 64×64 o 64×32 píxeles.",
            bad_name: "Escribe un nombre para la skin.",
            name_taken: "Ya existe una skin con ese nombre.",
            io_error: "No se pudo guardar la skin.",
            added: "Skin añadida: {name}",
            deleted: "Skin borrada.",
            active_now: "Skin activa: {name}",
            unsupported: "Las skins llegan a 0.24–0.27 y 0.30-s; las demás builds usan su personaje propio.",
        },
        Lang::Pt => SkinTexts {
            title: "Skins",
            intro: "Envie uma skin uma vez e use-a em todas as instâncias que aceitam skins.",
            add: "Adicionar skin",
            empty: "Ainda não há skins. Adicione um PNG de 64×64 ou 64×32.",
            active: "ATIVA",
            use_skin: "Usar",
            rename: "Renomear",
            delete: "Apagar",
            name_label: "NOME",
            model_label: "MODELO",
            classic: "Clássico (braços de 4)",
            slim: "Fino (braços de 3)",
            save: "Guardar",
            cancel: "Cancelar",
            bad_png: "Esse ficheiro não é um PNG válido.",
            bad_size: "O PNG deve ter 64×64 ou 64×32 píxeis.",
            bad_name: "Escreva um nome para a skin.",
            name_taken: "Já existe uma skin com esse nome.",
            io_error: "Não foi possível guardar a skin.",
            added: "Skin adicionada: {name}",
            deleted: "Skin apagada.",
            active_now: "Skin ativa: {name}",
            unsupported: "As skins chegam a 0.24–0.27 e 0.30-s; as outras builds usam o próprio personagem.",
        },
        Lang::Fr => SkinTexts {
            title: "Skins",
            intro: "Importez une skin une fois et utilisez-la dans toutes les instances qui la prennent en charge.",
            add: "Ajouter une skin",
            empty: "Pas encore de skin. Ajoutez un PNG 64×64 ou 64×32.",
            active: "ACTIVE",
            use_skin: "Utiliser",
            rename: "Renommer",
            delete: "Supprimer",
            name_label: "NOM",
            model_label: "MODÈLE",
            classic: "Classique (bras de 4)",
            slim: "Fin (bras de 3)",
            save: "Enregistrer",
            cancel: "Annuler",
            bad_png: "Ce fichier n'est pas un PNG valide.",
            bad_size: "Le PNG doit faire 64×64 ou 64×32 pixels.",
            bad_name: "Entrez un nom pour la skin.",
            name_taken: "Une skin porte déjà ce nom.",
            io_error: "Impossible d'enregistrer la skin.",
            added: "Skin ajoutée : {name}",
            deleted: "Skin supprimée.",
            active_now: "Skin active : {name}",
            unsupported: "Les skins concernent 0.24–0.27 et 0.30-s ; les autres versions gardent leur personnage.",
        },
        Lang::De => SkinTexts {
            title: "Skins",
            intro: "Lade eine Skin einmal hoch und nutze sie in allen Instanzen, die Skins unterstützen.",
            add: "Skin hinzufügen",
            empty: "Noch keine Skins. Füge ein PNG mit 64×64 oder 64×32 hinzu.",
            active: "AKTIV",
            use_skin: "Verwenden",
            rename: "Umbenennen",
            delete: "Löschen",
            name_label: "NAME",
            model_label: "MODELL",
            classic: "Klassisch (4 Pixel Arme)",
            slim: "Schlank (3 Pixel Arme)",
            save: "Speichern",
            cancel: "Abbrechen",
            bad_png: "Die Datei ist kein gültiges PNG.",
            bad_size: "Das PNG muss 64×64 oder 64×32 Pixel groß sein.",
            bad_name: "Gib einen Namen für die Skin ein.",
            name_taken: "Eine Skin mit diesem Namen gibt es schon.",
            io_error: "Die Skin konnte nicht gespeichert werden.",
            added: "Skin hinzugefügt: {name}",
            deleted: "Skin gelöscht.",
            active_now: "Aktive Skin: {name}",
            unsupported: "Skins gelten für 0.24–0.27 und 0.30-s; andere Builds behalten ihre eigene Figur.",
        },
    }
}

fn skin_error_text(e: &SkinError, t: &SkinTexts) -> &'static str {
    match e {
        SkinError::BadPng => t.bad_png,
        SkinError::BadSize => t.bad_size,
        SkinError::BadName => t.bad_name,
        SkinError::NameTaken => t.name_taken,
        SkinError::Io(_) => t.io_error,
    }
}

fn profile_texts(l: Lang) -> ProfileTexts {
    match l {
        Lang::En => ProfileTexts {
            title: "Profile",
            intro: "Choose the name other players see next to your install.",
            label: "Username",
            rules: "3 to 16 characters. Start with a letter; letters, numbers and _ only, no __ and no trailing _.",
            changes: "Changes left today: {n}",
            noname: "No name chosen yet",
            no_name: "No name",
            save: "Save",
            cancel: "Cancel",
            disclaimer: "The name is tied to this installation's anonymous id, not to an account. Whoever copies that id can use the name.",
            skin_label: "Custom skin",
            skin_none: "Using the game's default skin",
            skin_choose: "Choose PNG…",
            skin_clear: "Use default",
            skin_hint: "64×32 or 64×64 PNG (classic model, top half is used).",
            skin_bad: "That file is not a 64×32 or 64×64 PNG under 1 MB.",
            foto_label: "Profile photo",
            foto_choose: "Choose PNG…",
            foto_clear: "Remove photo",
            foto_hint: "Square PNG, up to 4 MB. It is saved in the launcher's data folder.",
            foto_bad: "That file is not a PNG of up to 4 MB.",
        },
        Lang::Es => ProfileTexts {
            title: "Perfil",
            intro: "Elige el nombre que verán los demás jugadores junto a tu instalación.",
            label: "Nombre de usuario",
            rules: "De 3 a 16 caracteres. Empieza por una letra; solo letras, números y _, sin __ ni _ al final.",
            changes: "Cambios que quedan hoy: {n}",
            noname: "Todavía no has elegido nombre",
            no_name: "Sin nombre",
            save: "Guardar",
            cancel: "Cancelar",
            disclaimer: "El nombre va ligado al id anónimo de esta instalación, no a una cuenta. Quien copie ese id puede usar el nombre.",
            skin_label: "Skin propia",
            skin_none: "Usando la skin por defecto del juego",
            skin_choose: "Elegir PNG…",
            skin_clear: "Usar la de por defecto",
            skin_hint: "PNG de 64×32 o 64×64 (modelo clásico, se usa la mitad superior).",
            skin_bad: "Ese archivo no es un PNG de 64×32 o 64×64 de menos de 1 MB.",
            foto_label: "Foto de perfil",
            foto_choose: "Elegir PNG…",
            foto_clear: "Quitar foto",
            foto_hint: "PNG cuadrado, hasta 4 MB. Se guarda en la carpeta de datos del launcher.",
            foto_bad: "Ese archivo no es un PNG de hasta 4 MB.",
        },
        Lang::Pt => ProfileTexts {
            title: "Perfil",
            intro: "Escolhe o nome que os outros jogadores veem junto à tua instalação.",
            label: "Nome de utilizador",
            rules: "De 3 a 16 caracteres. Começa por uma letra; só letras, números e _, sem __ nem _ no fim.",
            changes: "Mudanças que restam hoje: {n}",
            noname: "Ainda não escolheste nome",
            no_name: "Sem nome",
            save: "Guardar",
            cancel: "Cancelar",
            disclaimer: "O nome está ligado ao id anónimo desta instalação, não a uma conta. Quem copiar esse id pode usar o nome.",
            skin_label: "Skin própria",
            skin_none: "A usar a skin predefinida do jogo",
            skin_choose: "Escolher PNG…",
            skin_clear: "Usar a predefinida",
            skin_hint: "PNG de 64×32 ou 64×64 (modelo clássico, usa-se a metade de cima).",
            skin_bad: "Esse ficheiro não é um PNG de 64×32 ou 64×64 com menos de 1 MB.",
            foto_label: "Foto de perfil",
            foto_choose: "Escolher PNG…",
            foto_clear: "Remover foto",
            foto_hint: "PNG quadrado, até 4 MB. Fica na pasta de dados do launcher.",
            foto_bad: "Esse ficheiro não é um PNG de até 4 MB.",
        },
        Lang::Fr => ProfileTexts {
            title: "Profil",
            intro: "Choisis le nom que les autres joueurs voient à côté de ton installation.",
            label: "Nom d'utilisateur",
            rules: "De 3 à 16 caractères. Commence par une lettre ; lettres, chiffres et _ seulement, sans __ ni _ final.",
            changes: "Changements restants aujourd'hui : {n}",
            noname: "Aucun nom choisi pour l'instant",
            no_name: "Sans nom",
            save: "Enregistrer",
            cancel: "Annuler",
            disclaimer: "Le nom est lié à l'identifiant anonyme de cette installation, pas à un compte. Quiconque copie cet identifiant peut utiliser le nom.",
            skin_label: "Skin personnalisée",
            skin_none: "Skin par défaut du jeu",
            skin_choose: "Choisir un PNG…",
            skin_clear: "Utiliser celle par défaut",
            skin_hint: "PNG 64×32 ou 64×64 (modèle classique, la moitié supérieure est utilisée).",
            skin_bad: "Ce fichier n'est pas un PNG 64×32 ou 64×64 de moins de 1 Mo.",
            foto_label: "Photo de profil",
            foto_choose: "Choisir un PNG…",
            foto_clear: "Retirer la photo",
            foto_hint: "PNG carré, jusqu'à 4 Mo. Enregistré dans le dossier de données du launcher.",
            foto_bad: "Ce fichier n'est pas un PNG de 4 Mo maximum.",
        },
        Lang::De => ProfileTexts {
            title: "Profil",
            intro: "Wähle den Namen, den andere Spieler neben deiner Installation sehen.",
            label: "Benutzername",
            rules: "3 bis 16 Zeichen. Beginne mit einem Buchstaben; nur Buchstaben, Ziffern und _, kein __ und kein _ am Ende.",
            changes: "Heute noch möglich: {n} Änderungen",
            noname: "Noch kein Name gewählt",
            no_name: "Kein Name",
            save: "Speichern",
            cancel: "Abbrechen",
            disclaimer: "Der Name hängt an der anonymen ID dieser Installation, nicht an einem Konto. Wer diese ID kopiert, kann den Namen verwenden.",
            skin_label: "Eigener Skin",
            skin_none: "Standard-Skin des Spiels",
            skin_choose: "PNG wählen…",
            skin_clear: "Standard verwenden",
            skin_hint: "PNG mit 64×32 oder 64×64 (klassisches Modell, obere Hälfte wird genutzt).",
            skin_bad: "Diese Datei ist kein PNG mit 64×32 oder 64×64 unter 1 MB.",
            foto_label: "Profilbild",
            foto_choose: "PNG wählen…",
            foto_clear: "Foto entfernen",
            foto_hint: "Quadratisches PNG, bis 4 MB. Wird im Datenordner des Launchers gespeichert.",
            foto_bad: "Diese Datei ist kein PNG bis 4 MB.",
        },
    }
}

/// Friendly name for the instance that ships with the launcher, so the rail can
/// show a name and keep the build id on the line below.
fn default_instance_name(l: Lang) -> &'static str {
    match l {
        Lang::En => "Default Instance",
        Lang::Es => "Instancia predeterminada",
        Lang::Pt => "Instância predefinida",
        Lang::Fr => "Instance par défaut",
        Lang::De => "Standardinstanz",
    }
}

/// Rows that still carry their build id as a name (the default instance and old
/// ones) are shown under the friendly name; a custom name is kept as typed.
fn instance_title(l: Lang, name: &str, game: GameVersion) -> String {
    // El nombre de fabrica se muestra siempre en el idioma actual, aunque se
    // guardara con otro (por ejemplo "New instance" de una version anterior).
    let de_fabrica = name == game.id()
        || Lang::ALL.iter().any(|&o| {
            name == default_instance_name(o) || name == ui_texts(o).instance_new
        });
    if de_fabrica {
        default_instance_name(l).to_string()
    } else {
        name.to_string()
    }
}

/// Label for the creator credit in the launcher footer.
fn creator_label(l: Lang) -> &'static str {
    match l {
        Lang::En => "Created by DandiMC",
        Lang::Es => "Creado por DandiMC",
        Lang::Pt => "Criado por DandiMC",
        Lang::Fr => "Créé par DandiMC",
        Lang::De => "Erstellt von DandiMC",
    }
}

/// Small labels for the stat cards and the news footer. Kept as a tuple so adding
/// a language stays a one-liner.
fn extra_texts(l: Lang) -> (&'static str, &'static str, &'static str, &'static str) {
    // (game version, textures, performance, "more coming")
    match l {
        Lang::En => ("GAME VERSION", "TEXTURES", "PERFORMANCE", "More news coming soon."),
        Lang::Es => ("VERSIÓN DEL JUEGO", "TEXTURAS", "RENDIMIENTO", "Más novedades pronto."),
        Lang::Pt => ("VERSÃO DO JOGO", "TEXTURAS", "DESEMPENHO", "Mais novidades em breve."),
        Lang::Fr => ("VERSION DU JEU", "TEXTURES", "PERFORMANCES", "D'autres nouvelles bientôt."),
        Lang::De => ("SPIELVERSION", "TEXTUREN", "LEISTUNG", "Mehr Neuigkeiten folgen."),
    }
}


/// Sort key for a date written like "24 nov 2026". Unknown formats go after
/// every dated card instead of disappearing from the list.
fn date_key(s: &str) -> u32 {
    let mut day = 0u32;
    let mut month = 0u32;
    let mut year = 0u32;
    for part in s.split(|c: char| !c.is_alphanumeric()) {
        if part.is_empty() {
            continue;
        }
        if part.chars().all(|c| c.is_ascii_digit()) {
            let n: u32 = part.parse().unwrap_or(0);
            if part.len() == 4 && year == 0 {
                year = n;
            } else if day == 0 {
                day = n;
            } else if month == 0 && (1..=12).contains(&n) {
                // Fecha numerica `11/12/2026`: el primer numero es el dia y
                // el segundo el mes.
                month = n;
            }
            continue;
        }
        let p = part.to_lowercase();
        let m = if p.starts_with("jan") || p.starts_with("ene") {
            1
        } else if p.starts_with("feb") || p.starts_with("fév") || p.starts_with("fev") {
            2
        } else if p.starts_with("mar") || p.starts_with("mär") {
            3
        } else if p.starts_with("apr") || p.starts_with("abr") || p.starts_with("avr") {
            4
        } else if p.starts_with("may") || p.starts_with("mai") {
            5
        } else if p.starts_with("jun") || p.starts_with("juin") {
            6
        } else if p.starts_with("jul") || p.starts_with("juil") {
            7
        } else if p.starts_with("aug") || p.starts_with("ago") || p.starts_with("aoû") {
            8
        } else if p.starts_with("sep") || p.starts_with("set") {
            9
        } else if p.starts_with("oct") || p.starts_with("okt") {
            10
        } else if p.starts_with("nov") {
            11
        } else if p.starts_with("dec")
            || p.starts_with("dic")
            || p.starts_with("déc")
            || p.starts_with("dez")
        {
            12
        } else {
            0
        };
        if m > 0 {
            month = m;
        }
    }
    if year > 0 && month > 0 && day > 0 {
        year * 10_000 + month * 100 + day
    } else {
        0
    }
}

/// Novedades de las versiones del launcher (0.1.4 a 0.2.1).
/// (titulo, fecha, resumen, cuerpo)
fn version_news(l: Lang) -> [(&'static str, &'static str, &'static str, &'static str); 15] {
    match l {
        Lang::En => [
            (
                "See how many people are playing",
                "24 Nov 2026",
                "The counter now sits beside the title, with the social links and the Mojang notice at the foot.",
                "The counter is now next to the Rustium title, so you see it as soon as the launcher opens. The social icons at the foot are bigger, YouTube's play is cut out, and the instance options moved to the rail so the Play row fits.",
            ),
            (
                "Your captures now get their moment",
                "24 Nov 2026",
                "Press F2: the shot is saved and a card celebrates it right away.",
                "Every F2 saves a clean PNG in its instance's folder, and then a card slides in with a camera badge, CAPTURA REALIZADA, +1 capture and a bar that fills up, like a reward popup. It lasts two and a half seconds and works in all 15 versions. The shot then waits in the Screenshots tab with its date and size.",
            ),
            (
                "The first five versions, one click away",
                "18 Nov 2026",
                "Pick any version in the rail and press Play.",
                "Pick any of the first five versions in the rail and press Play. Each one opens in its own window, and the launcher remembers the last one you used. rd-131655 is missing because Mojang never published its file.",
            ),
            (
                "The bushes look like 2009 again",
                "20 Nov 2026",
                "They get their leaves, crossed shape and upright growth back in the right versions.",
                "In the 15 May 2009 version the bushes have their leaves and crossed shape back. In rd-20090515 and rd-161348 they now grow upright, from the ground to the top, like the original. Place one with the 6 key.",
            ),
            (
                "The characters move like the original",
                "19 Nov 2026",
                "Zombies and players move their arms, legs and head smoothly.",
                "Zombies and players now move their arms, legs and head like the original. Walking and dancing are smooth again instead of stiff.",
            ),
            (
                "Zombies no longer close the game",
                "21 Nov 2026",
                "All five versions run with a zombie right in front.",
                "In the versions with zombies, the game used to close as soon as one appeared. Now all five versions run with a zombie right in front. Press Play and see for yourself.",
            ),
            (
                "The lost Minecraft of 2009",
                "21 Nov 2026",
                "The first version Notch recorded, never released, is now playable.",
                "Before the name Minecraft existed, Notch recorded a tech test called Cave game. You can walk through that first world of grass, rock and huge caves, with no inventory and R to fall from the sky again. We rebuilt it from the Minecraft Wiki.",
            ),
            (
                "Your worlds, in your hands",
                "22 Nov 2026",
                "Play, open the folder or delete every world from the launcher.",
                "Each build keeps its own world, so saves never mix. The Worlds tab shows its size and last play time, opens its folder and deletes it in one click. Below it you have every install with its folder.",
            ),
            (
                "Selection and block preview, like in 2009",
                "22 Nov 2026",
                "Only the face you look at lights up, and the block you are about to place is drawn whole.",
                "Aiming at a block now lights only the face in front of you, without flicker. And the block you are about to place is drawn whole and with its texture, just like in 2009.",
            ),
            (
                "Rustium 0.2: a new face for the launcher",
                "22 Nov 2026",
                "A cleaner launcher, with the social links and more room for the news.",
                "This update reworks the launcher header and the news cards. The social links are now icons, the cards have more room to breathe, and the whole launcher is version 0.2.",
            ),
            (
                "Walk without stopping",
                "22 Nov 2026",
                "Hold W for as long as you like: the player no longer stops on its own.",
                "Holding a key made Windows repeat it, and those repeats stopped the player after half a second. Now presses and repeats are told apart: hold W and keep walking for as long as you like.",
            ),
            (
                "Classic 0.0.3a, the first Classic that had caves",
                "24 Nov 2026",
                "The build from 16 May 2009 is now in the launcher, before the change to 640×480.",
                "0.0.3a is the one Notch uploaded an hour before 0.0.9a to bring the caves back. We rebuilt it from c0.0.11a's engine with what the Minecraft Wiki documents: 1024×768, no fps counter and no build mode, because both arrived in 0.0.9a; left click places and right click breaks. Versions 0.0.4a to 0.0.8a were never released, if they existed at all.",
            ),
            (
                "The four private alphas, now playable",
                "24 Nov 2026",
                "mc-161607 to mc-161648: the first Minecraft anyone outside Mojang played.",
                "These four builds from 16 May 2009 are “Minecraft alpha”, the private test Notch passed to three players over IRC. There were no version numbers in the game yet, so the wiki names them by their build time. All four are here: Escape releases the mouse, Y inverts the mouse axis from mc-161616, and 161625 and 161648 fix the textures and the mouse. Their jars were never archived, so they are reconstructions.",
            ),
            (
                "The water and lava are here",
                "25 Nov 2026",
                "Classic 0.0.12a adds an ocean, lava lakes and bedrock: you can now swim.",
                "The world now has water and lava. Dive into the ocean, look for lava lakes on land, and swim with Space. Only the original 1/2/3/4/6 keys select blocks; water, lava and bedrock are generated by the world.",
            ),
            (
                "Last call for the unobtainable blocks",
                "26 Nov 2026",
                "Up to 0.3.1 you could place bedrock, water and lava with 7, 8 and 9. From 0.3.2 you cannot.",
                "The original Classic never had keys for these blocks: only 1/2/3/4/6, with water, lava and bedrock generated by the world. Those 7/8/9 keys were our port's own addition, and 0.3.2 removes them to stay faithful. If you want to make the most of them, 0.3.1 is still there: build a bedrock house, fill the world with lava or flood it with water. They are blocks you cannot place in the normal game.",
            ),
        ],
        Lang::Es => [
            (
                "Mira cuánta gente está jugando",
                "24 nov 2026",
                "El contador está ahora junto al título, con las redes y el aviso de Mojang en el pie.",
                "El contador ya está junto al título de Rustium, así se ve nada más abrir. Los iconos de redes del pie son más grandes, el play de YouTube está recortado y Opciones pasó al rail para que la fila de Jugar quepa.",
            ),
            (
                "Tus capturas ahora se celebran",
                "24 nov 2026",
                "Pulsa F2: la captura se guarda y una tarjeta te lo celebra al instante.",
                "Cada F2 guarda un PNG limpio en la carpeta de su instancia y, al terminar, entra una tarjeta con insignia de cámara, «CAPTURA REALIZADA», +1 captura y una barra que se llena, como un aviso de recompensa. Dura dos segundos y medio y funciona en las 15 versiones. Luego la tienes en la pestaña Capturas, con su fecha y su tamaño.",
            ),
            (
                "Las cinco primeras versiones, a un clic",
                "18 nov 2026",
                "Elige la versión que quieras en el rail y pulsa Jugar.",
                "Elige cualquiera de las cinco primeras versiones en el rail y pulsa Jugar. Cada una se abre en su propia ventana y el launcher recuerda la última que usaste. La rd-131655 falta porque Mojang nunca publicó su archivo.",
            ),
            (
                "Los arbustos se ven como en 2009",
                "20 nov 2026",
                "Recuperan sus hojas, su forma cruzada y crecen de pie en las versiones que tocaba.",
                "En la versión del 15 de mayo de 2009 los arbustos recuperan sus hojas y su forma cruzada. En rd-20090515 y rd-161348 ya crecen de pie, de suelo a techo, como en el original. Puedes plantar uno con la tecla 6.",
            ),
            (
                "Los personajes se mueven como en el original",
                "19 nov 2026",
                "Zombis y jugador mueven brazos, piernas y cabeza con suavidad.",
                "Los zombis y el jugador ya mueven brazos, piernas y cabeza como en el original. Caminar y bailar vuelven a verse suaves, sin rigidez.",
            ),
            (
                "Los zombis ya no cierran el juego",
                "21 nov 2026",
                "Puedes jugar las cinco versiones con un zombi delante.",
                "En las versiones con zombis, el juego se cerraba en cuanto aparecía uno. Ahora las cinco versiones funcionan con un zombi delante. Pulsa Jugar y compruébalo.",
            ),
            (
                "El Minecraft perdido de 2009",
                "21 nov 2026",
                "La primera versión que grabó Notch, nunca publicada, ya se puede jugar.",
                "Antes de que existiera el nombre Minecraft, Notch grabó una prueba llamada Cave game. Puedes recorrer ese primer mundo de hierba, roca y cuevas enormes, sin inventario y con R para volver a caer del cielo. Lo reconstruimos desde la Minecraft Wiki.",
            ),
            (
                "Tus mundos, en tus manos",
                "22 nov 2026",
                "Juega, abre la carpeta o borra cada mundo desde el launcher.",
                "Cada versión guarda su propio mundo, así las partidas nunca se mezclan. La pestaña Mundos muestra su tamaño y cuándo jugaste, abre su carpeta y lo borra con un clic. Debajo tienes cada instalación con su carpeta.",
            ),
            (
                "La selección y el bloque a colocar, como en 2009",
                "22 nov 2026",
                "Solo se marca la cara que miras y el bloque que vas a poner se ve entero.",
                "Al mirar un bloque solo se marca la cara que tienes delante, sin parpadeos. Y el bloque que vas a colocar se dibuja entero y con su textura, como en 2009.",
            ),
            (
                "Rustium 0.2: el launcher cambia de cara",
                "22 nov 2026",
                "Un launcher más limpio, con las redes y más sitio para las novedades.",
                "Esta actualización rehace la cabecera del launcher y las tarjetas de novedades. Las redes son ahora iconos, las tarjetas tienen más aire y todo el launcher pasa a la versión 0.2.",
            ),
            (
                "Camina sin que se corte",
                "22 nov 2026",
                "Mantén W todo lo que quieras: el jugador ya no se para solo.",
                "Al mantener una tecla, Windows la repetía muchas veces y esos repetidos paraban al jugador a los medio segundo. Ahora se distinguen las pulsaciones de los repetidos: mantén W y camina todo lo que quieras.",
            ),
            (
                "Classic 0.0.3a, la primera con cuevas",
                "24 nov 2026",
                "La versión del 16 de mayo de 2009 ya está en el launcher, antes del cambio a 640×480.",
                "0.0.3a es la que Notch subió una hora antes de 0.0.9a para devolver las cuevas. La reconstruimos sobre el motor de c0.0.11a con lo que documenta la Minecraft Wiki: a 1024×768, sin contador de fps ni modo de construcción, porque ambos llegaron con 0.0.9a; el izquierdo coloca y el derecho rompe. Las versiones 0.0.4a a 0.0.8a nunca se publicaron, si es que llegaron a existir.",
            ),
            (
                "Las cuatro alpha privadas, ya jugables",
                "24 nov 2026",
                "mc-161607 a mc-161648: las primeras Minecraft que jugó alguien fuera de Mojang.",
                "Estos cuatro builds del 16 de mayo de 2009 son «Minecraft alpha», la prueba privada que Notch pasó por IRC a tres jugadores. Todavía no había número de versión en el juego, así que la wiki las nombra por la hora del build. Están las cuatro: Escape libera el ratón, la Y invierte el eje desde mc-161616, y 161625 y 161648 arreglan las texturas y el ratón. Sus jars nunca se archivaron, así que son reconstrucciones.",
            ),
            (
                "El agua y la lava ya están aquí",
                "25 nov 2026",
                "Classic 0.0.12a añade océano, lagos de lava y bedrock: ya puedes nadar.",
                "El mundo ya tiene agua y lava. Zambúllete en el océano, busca lagos de lava en tierra y nada con Espacio. Solo las teclas originales 1/2/3/4/6 seleccionan bloques; el agua, la lava y el bedrock los genera el mundo.",
            ),
            (
                "Última llamada para los inobtenibles",
                "26 nov 2026",
                "Hasta la 0.3.1 podías poner bedrock, agua y lava con 7, 8 y 9. Desde la 0.3.2 ya no se puede.",
                "El Classic original nunca tuvo teclas para estos bloques: solo 1/2/3/4/6, y el agua, la lava y el bedrock los generaba el mundo. Aquellas 7/8/9 eran cosa de nuestro port, y en la 0.3.2 las hemos quitado para ser fieles. Si quieres aprovecharlas, la 0.3.1 sigue disponible: monta una casa de bedrock, llena el mundo de lava o inúndalo todo de agua. Son bloques que en el juego normal no se pueden colocar.",
            ),
        ],
        Lang::Pt => [
            (
                "Vê quantas pessoas estão a jogar",
                "24 nov 2026",
                "O contador está agora junto ao título, com as redes e o aviso da Mojang no rodapé.",
                "O contador está agora junto ao título do Rustium, por isso vê-se assim que abres. Os ícones das redes no rodapé são maiores, o play do YouTube está recortado e as Opções passaram para o rail para a fila de Jogar caber.",
            ),
            (
                "As tuas capturas agora celebram-se",
                "24 nov 2026",
                "Carrega em F2: a captura guarda-se e um cartão celebra-a logo.",
                "Cada F2 guarda um PNG limpo na pasta da sua instância e, no fim, entra um cartão com insígnia de câmara, «CAPTURA REALIZADA», +1 captura e uma barra que enche, como um aviso de recompensa. Dura dois segundos e meio e funciona nas 15 versões. Depois fica no separador Capturas, com a data e o tamanho.",
            ),
            (
                "As cinco primeiras versões, a um clique",
                "18 nov 2026",
                "Escolhe a versão que quiseres no rail e carrega em Jogar.",
                "Escolhe qualquer uma das cinco primeiras versões no rail e carrega em Jogar. Cada uma abre na sua própria janela e o launcher lembra a última que usaste. A rd-131655 falta porque a Mojang nunca publicou o ficheiro.",
            ),
            (
                "Os arbustos voltam a parecer 2009",
                "20 nov 2026",
                "Recuperam as folhas, a forma cruzada e crescem de pé nas versões certas.",
                "Na versão de 15 de maio de 2009 os arbustos recuperam as folhas e a forma cruzada. Em rd-20090515 e rd-161348 já crescem de pé, do chão ao topo, como no original. Podes plantar um com a tecla 6.",
            ),
            (
                "Os personagens movem-se como no original",
                "19 nov 2026",
                "Zombis e jogador mexem braços, pernas e cabeça com suavidade.",
                "Os zombis e o jogador já mexem braços, pernas e cabeça como no original. Andar e dançar voltam a ver-se suaves, sem rigidez.",
            ),
            (
                "Os zombis já não fecham o jogo",
                "21 nov 2026",
                "Podes jogar as cinco versões com um zombi à frente.",
                "Nas versões com zombis, o jogo fechava assim que um aparecia. Agora as cinco versões funcionam com um zombi à frente. Carrega em Jogar e confirma.",
            ),
            (
                "O Minecraft perdido de 2009",
                "21 nov 2026",
                "A primeira versão que o Notch gravou, nunca publicada, já se pode jogar.",
                "Antes de existir o nome Minecraft, o Notch gravou um teste chamado Cave game. Podes percorrer esse primeiro mundo de erva, rocha e cavernas enormes, sem inventário e com R para voltares a cair do céu. Reconstruímo-lo a partir da Minecraft Wiki.",
            ),
            (
                "Os teus mundos, nas tuas mãos",
                "22 nov 2026",
                "Joga, abre a pasta ou apaga cada mundo a partir do launcher.",
                "Cada versão guarda o seu próprio mundo, por isso as partidas nunca se misturam. O separador Mundos mostra o tamanho e quando jogaste, abre a pasta e apaga-o com um clique. Abaixo tens cada instalação com a sua pasta.",
            ),
            (
                "A seleção e o bloco a colocar, como em 2009",
                "22 nov 2026",
                "Só se marca a face que olhas e o bloco a colocar aparece inteiro.",
                "Ao olhar para um bloco só se marca a face que tens à frente, sem cintilação. E o bloco que vais colocar aparece inteiro e com a textura, como em 2009.",
            ),
            (
                "Rustium 0.2: o launcher muda de cara",
                "22 nov 2026",
                "Um launcher mais limpo, com as redes e mais espaço para as novidades.",
                "Esta atualização refaz o cabeçalho do launcher e as cartas de novidades. As redes são agora ícones, as cartas têm mais espaço e todo o launcher passa à versão 0.2.",
            ),
            (
                "Anda sem parar",
                "22 nov 2026",
                "Mantém W o tempo que quiseres: o jogador já não para sozinho.",
                "Ao manter uma tecla, o Windows repetia-a muitas vezes e esses repetidos paravam o jogador ao meio segundo. Agora distinguem-se as pressões dos repetidos: mantém W e anda o tempo que quiseres.",
            ),
            (
                "Classic 0.0.3a, a primeira com cavernas",
                "24 nov 2026",
                "A versão de 16 de maio de 2009 já está no launcher, antes da mudança para 640×480.",
                "A 0.0.3a é a que o Notch carregou uma hora antes da 0.0.9a para devolver as cavernas. Reconstruímo-la sobre o motor da c0.0.11a com o que documenta a Minecraft Wiki: a 1024×768, sem contador de fps nem modo de construção, porque ambos chegaram com a 0.0.9a; o esquerdo coloca e o direito rompe. As versões 0.0.4a a 0.0.8a nunca foram publicadas, se é que existiram.",
            ),
            (
                "As quatro alphas privadas, já jogáveis",
                "24 nov 2026",
                "mc-161607 a mc-161648: as primeiras Minecraft que alguém fora da Mojang jogou.",
                "Estes quatro builds de 16 de maio de 2009 são a «Minecraft alpha», o teste privado que o Notch passou por IRC a três jogadores. Ainda não havia número de versão no jogo, por isso a wiki nomeia-as pela hora do build. Estão as quatro: Escape liberta o rato, o Y inverte o eixo desde a mc-161616, e a 161625 e a 161648 corrigem as texturas e o rato. Os jars nunca foram arquivados, por isso são reconstruções.",
            ),
            (
                "A água e a lava já estão aqui",
                "25 nov 2026",
                "Classic 0.0.12a acrescenta oceano, lagos de lava e bedrock: já podes nadar.",
                "O mundo já tem água e lava. Mergulha no oceano, procura lagos de lava em terra e nada com Espaço. Só as teclas originais 1/2/3/4/6 selecionam blocos; a água, a lava e o bedrock são gerados pelo mundo.",
            ),
            (
                "Última chamada para os inobteníveis",
                "26 nov 2026",
                "Até à 0.3.1 podias colocar bedrock, água e lava com 7, 8 e 9. Desde a 0.3.2 já não podes.",
                "O Classic original nunca teve teclas para estes blocos: só 1/2/3/4/6, e a água, a lava e o bedrock eram gerados pelo mundo. Aquelas 7/8/9 eram invenção do nosso port, e na 0.3.2 removemo-las para sermos fiéis. Se quiseres aproveitá-las, a 0.3.1 continua disponível: constrói uma casa de bedrock, enche o mundo de lava ou inunda-o todo de água. São blocos que no jogo normal não se podem colocar.",
            ),
        ],
        Lang::Fr => [
            (
                "Vois combien de personnes jouent",
                "24 nov. 2026",
                "Le compteur est à côté du titre, avec les réseaux et l'avis Mojang en bas.",
                "Le compteur est maintenant à côté du titre de Rustium : tu le vois dès l'ouverture. Les icônes des réseaux en bas sont plus grandes, le play de YouTube est découpé et les Options ont déménagé dans le rail pour que la ligne Jouer tienne.",
            ),
            (
                "Tes captures ont leur moment",
                "24 nov. 2026",
                "Appuie sur F2 : la capture est enregistrée et une carte la célèbre aussitôt.",
                "Chaque F2 enregistre un PNG propre dans le dossier de son instance, puis une carte glisse avec un badge appareil photo, « CAPTURA REALIZADA », +1 capture et une barre qui se remplit, comme un avis de récompense. Elle dure deux secondes et demie et marche dans les 15 versions. La capture t'attend ensuite dans l'onglet Captures.",
            ),
            (
                "Les cinq premières versions, à un clic",
                "18 nov. 2026",
                "Choisis la version que tu veux dans le rail et appuie sur Jouer.",
                "Choisis l'une des cinq premières versions dans le rail et appuie sur Jouer. Chacune s'ouvre dans sa propre fenêtre et le launcher retient la dernière utilisée. rd-131655 manque car Mojang n'a jamais publié son fichier.",
            ),
            (
                "Les buissons comme en 2009",
                "20 nov. 2026",
                "Ils retrouvent leurs feuilles, leur forme croisée et poussent debout dans les bonnes versions.",
                "Dans la version du 15 mai 2009, les buissons retrouvent leurs feuilles et leur forme croisée. Dans rd-20090515 et rd-161348, ils poussent debout, du sol au sommet, comme à l'origine. Tu peux en poser un avec la touche 6.",
            ),
            (
                "Les personnages bougent comme à l'origine",
                "19 nov. 2026",
                "Zombis et joueur bougent les bras, les jambes et la tête en douceur.",
                "Les zombis et le joueur bougent maintenant les bras, les jambes et la tête comme à l'origine. Marcher et danser redeviennent fluides, sans rigidité.",
            ),
            (
                "Les zombis ne ferment plus le jeu",
                "21 nov. 2026",
                "Les cinq versions tournent avec un zombi juste devant.",
                "Dans les versions avec des zombis, le jeu se fermait dès qu'un apparaissait. Maintenant les cinq versions tournent avec un zombi juste devant. Appuie sur Jouer pour vérifier.",
            ),
            (
                "Le Minecraft perdu de 2009",
                "21 nov. 2026",
                "La première version enregistrée par Notch, jamais publiée, se joue maintenant.",
                "Avant que le nom Minecraft existe, Notch a enregistré un test appelé Cave game. Tu peux parcourir ce premier monde d'herbe, de roche et d'immenses grottes, sans inventaire et avec R pour retomber du ciel. Nous l'avons reconstruit depuis le wiki de Minecraft.",
            ),
            (
                "Tes mondes, entre tes mains",
                "22 nov. 2026",
                "Joue, ouvre le dossier ou supprime chaque monde depuis le launcher.",
                "Chaque version garde son propre monde, donc les parties ne se mélangent jamais. L'onglet Mondes montre sa taille et ta dernière partie, ouvre son dossier et le supprime en un clic. En dessous, chaque installation avec son dossier.",
            ),
            (
                "Sélection et bloc à poser, comme en 2009",
                "22 nov. 2026",
                "Seule la face regardée s'illumine et le bloc à poser s'affiche entier.",
                "En visant un bloc, seule la face devant toi s'illumine, sans scintillement. Et le bloc que tu vas poser s'affiche entier et avec sa texture, comme en 2009.",
            ),
            (
                "Rustium 0.2 : un nouveau visage pour le launcher",
                "22 nov. 2026",
                "Un launcher plus propre, avec les réseaux et plus de place pour les nouveautés.",
                "Cette mise à jour refait l'en-tête du launcher et les cartes des nouveautés. Les réseaux sont maintenant des icônes, les cartes respirent mieux et tout le launcher passe en version 0.2.",
            ),
            (
                "Marche sans t'arrêter",
                "22 nov. 2026",
                "Maintiens W aussi longtemps que tu veux : le joueur ne s'arrête plus tout seul.",
                "En gardant une touche enfoncée, Windows la répétait et ces répétitions arrêtaient le joueur au bout d'une demi-seconde. Maintenant les appuis et les répétitions sont distingués : maintiens W et marche aussi longtemps que tu veux.",
            ),
            (
                "Classic 0.0.3a, la première avec des grottes",
                "24 nov. 2026",
                "La version du 16 mai 2009 est maintenant dans le launcher, avant le passage en 640×480.",
                "0.0.3a est celle que Notch a mise en ligne une heure avant 0.0.9a pour ramener les grottes. Nous l'avons reconstruite sur le moteur de c0.0.11a avec ce que documente le wiki de Minecraft : en 1024×768, sans compteur de fps ni mode construction, car les deux sont arrivés avec 0.0.9a ; le clic gauche pose et le droit casse. Les versions 0.0.4a à 0.0.8a n'ont jamais été publiées, si tant est qu'elles aient existé.",
            ),
            (
                "Les quatre alphas privées, enfin jouables",
                "24 nov. 2026",
                "mc-161607 à mc-161648 : les premières Minecraft jouées par quelqu'un hors de Mojang.",
                "Ces quatre builds du 16 mai 2009 sont « Minecraft alpha », le test privé que Notch a passé par IRC à trois joueurs. Il n'y avait pas encore de numéro de version dans le jeu, donc le wiki les nomme par l'heure du build. Les quatre sont là : Échap libère la souris, Y inverse l'axe depuis mc-161616, et 161625 et 161648 corrigent les textures et la souris. Leurs jars n'ont jamais été archivés, ce sont donc des reconstructions.",
            ),
            (
                "L'eau et la lave sont là",
                "25 nov. 2026",
                "Classic 0.0.12a ajoute un océan, des lacs de lave et du bedrock : tu peux nager.",
                "Le monde a maintenant de l'eau et de la lave. Plonge dans l'océan, cherche les lacs de lave sur terre et nage avec Espace. Seules les touches d'origine 1/2/3/4/6 sélectionnent des blocs ; l'eau, la lave et le bedrock sont générés par le monde.",
            ),
            (
                "Dernier appel pour les blocs inobtenables",
                "26 nov. 2026",
                "Jusqu'à la 0.3.1, tu pouvais poser du bedrock, de l'eau et de la lave avec 7, 8 et 9. Depuis la 0.3.2, ce n'est plus possible.",
                "Le Classic d'origine n'a jamais eu de touches pour ces blocs : seulement 1/2/3/4/6, et l'eau, la lave et le bedrock étaient générés par le monde. Ces touches 7/8/9 étaient un ajout de notre port, et la 0.3.2 les retire pour rester fidèle. Si tu veux en profiter, la 0.3.1 reste disponible : construis une maison en bedrock, remplis le monde de lave ou inonde-le d'eau. Ce sont des blocs qu'on ne peut pas poser dans le jeu normal.",
            ),
        ],
        Lang::De => [
            (
                "Sieh, wie viele gerade spielen",
                "24. Nov. 2026",
                "Der Zähler steht neben dem Titel, mit den Netzwerken und dem Mojang-Hinweis unten.",
                "Der Zähler steht jetzt neben dem Rustium-Titel und ist beim Öffnen sofort zu sehen. Die Social-Icons unten sind größer, das YouTube-Play ist ausgespart, und die Optionen sind in die Leiste gewandert, damit die Spielen-Zeile passt.",
            ),
            (
                "Deine Aufnahmen werden gefeiert",
                "24. Nov. 2026",
                "Drücke F2: Die Aufnahme wird gespeichert und eine Karte feiert sie sofort.",
                "Jedes F2 speichert ein sauberes PNG im Ordner seiner Instanz, danach gleitet eine Karte herein: Kamera-Abzeichen, „CAPTURA REALIZADA“, +1 Aufnahme und ein Balken, der sich füllt, wie eine Belohnungsmeldung. Sie dauert zweieinhalb Sekunden und läuft in allen 15 Versionen. Danach liegt die Aufnahme im Screenshots-Tab.",
            ),
            (
                "Die ersten fünf Versionen, ein Klick entfernt",
                "18. Nov. 2026",
                "Wähle die Version in der Leiste und drücke auf Spielen.",
                "Wähle eine der ersten fünf Versionen in der Leiste und drücke auf Spielen. Jede öffnet sich in ihrem eigenen Fenster, und der Launcher merkt sich die letzte. rd-131655 fehlt, weil Mojang die Datei nie veröffentlicht hat.",
            ),
            (
                "Die Büsche sehen wieder aus wie 2009",
                "20. Nov. 2026",
                "Sie bekommen Blätter, Kreuzform und aufrechten Wuchs in den richtigen Versionen zurück.",
                "In der Version vom 15. Mai 2009 haben die Büsche wieder ihre Blätter und ihre Kreuzform. In rd-20090515 und rd-161348 wachsen sie jetzt aufrecht, vom Boden bis zur Blockoberseite, wie im Original. Mit der Taste 6 kannst du einen setzen.",
            ),
            (
                "Die Figuren bewegen sich wie im Original",
                "19. Nov. 2026",
                "Zombies und Spieler bewegen Arme, Beine und Kopf flüssig.",
                "Zombies und Spieler bewegen jetzt Arme, Beine und Kopf wie im Original. Gehen und Tanzen wirken wieder flüssig statt steif.",
            ),
            (
                "Zombies schließen das Spiel nicht mehr",
                "21. Nov. 2026",
                "Alle fünf Versionen laufen mit einem Zombie direkt davor.",
                "In den Versionen mit Zombies schloss sich das Spiel, sobald einer auftauchte. Jetzt laufen alle fünf Versionen mit einem Zombie direkt davor. Drücke auf Spielen und probier es aus.",
            ),
            (
                "Das verlorene Minecraft von 2009",
                "21. Nov. 2026",
                "Die erste von Notch aufgenommene, nie veröffentlichte Version ist jetzt spielbar.",
                "Bevor der Name Minecraft existierte, nahm Notch einen Test namens Cave game auf. Du kannst diese erste Welt aus Gras, Stein und riesigen Höhlen durchlaufen, ohne Inventar und mit R, um wieder vom Himmel zu fallen. Wir haben sie aus dem Minecraft-Wiki nachgebaut.",
            ),
            (
                "Deine Welten in deinen Händen",
                "22. Nov. 2026",
                "Spiele, öffne den Ordner oder lösche jede Welt aus dem Launcher.",
                "Jede Version behält ihre eigene Welt, so vermischen sich Spielstände nie. Der Welten-Tab zeigt Größe und letzte Spielzeit, öffnet den Ordner und löscht die Welt mit einem Klick. Darunter steht jede Installation mit ihrem Ordner.",
            ),
            (
                "Auswahl und Blockvorschau wie 2009",
                "22. Nov. 2026",
                "Nur die angesehene Seite leuchtet, und der Block zum Setzen erscheint vollständig.",
                "Beim Anvisieren eines Blocks leuchtet nur die Seite vor dir, ohne Flackern. Und der Block, den du setzen willst, erscheint vollständig und mit seiner Textur, wie 2009.",
            ),
            (
                "Rustium 0.2: ein neues Gesicht für den Launcher",
                "22. Nov. 2026",
                "Ein aufgeräumterer Launcher mit den Netzwerken und mehr Platz für die Neuigkeiten.",
                "Dieses Update überarbeitet den Launcher-Kopf und die News-Karten. Die Netzwerke sind jetzt Icons, die Karten haben mehr Luft, und der ganze Launcher ist Version 0.2.",
            ),
            (
                "Laufe, ohne anzuhalten",
                "22. Nov. 2026",
                "Halte W so lange du willst: Die Spielfigur bleibt nicht mehr von selbst stehen.",
                "Beim Halten einer Taste wiederholte Windows sie viele Male, und diese Wiederholungen stoppten die Spielfigur nach einer halben Sekunde. Jetzt werden Druck und Wiederholung unterschieden: Halte W und laufe, so lange du willst.",
            ),
            (
                "Classic 0.0.3a, die erste mit Höhlen",
                "24. Nov. 2026",
                "Die Version vom 16. Mai 2009 ist jetzt im Launcher, vor dem Wechsel auf 640×480.",
                "0.0.3a ist die Version, die Notch eine Stunde vor 0.0.9a hochlud, um die Höhlen zurückzubringen. Wir haben sie auf der Engine von c0.0.11a mit dem nachgebaut, was das Minecraft-Wiki dokumentiert: in 1024×768, ohne fps-Zähler und ohne Baumodus, denn beides kam mit 0.0.9a; links setzt, rechts bricht. Die Versionen 0.0.4a bis 0.0.8a wurden nie veröffentlicht, falls es sie überhaupt gab.",
            ),
            (
                "Die vier privaten Alphas, jetzt spielbar",
                "24. Nov. 2026",
                "mc-161607 bis mc-161648: die ersten Minecraft-Versionen, die jemand außerhalb von Mojang spielte.",
                "Diese vier Builds vom 16. Mai 2009 sind „Minecraft alpha“, der private Test, den Notch über IRC an drei Spieler gab. Eine Versionsnummer gab es im Spiel noch nicht, deshalb nennt das Wiki sie nach ihrer Build-Zeit. Alle vier sind da: Escape gibt die Maus frei, Y dreht ab mc-161616 die Mausachse um, und 161625 sowie 161648 beheben Textur- und Mausfehler. Ihre Jars wurden nie archiviert, es sind also Rekonstruktionen.",
            ),
            (
                "Wasser und Lava sind da",
                "25. Nov. 2026",
                "Classic 0.0.12a bringt einen Ozean, Lavaseen und Bedrock: Du kannst jetzt schwimmen.",
                "Die Welt hat jetzt Wasser und Lava. Tauche in den Ozean, suche Lavaseen an Land und schwimme mit der Leertaste. Nur die ursprünglichen Tasten 1/2/3/4/6 wählen Blöcke aus; Wasser, Lava und Bedrock erzeugt die Welt.",
            ),
            (
                "Letzte Chance für die unerreichbaren Blöcke",
                "26. Nov. 2026",
                "Bis 0.3.1 konntest du Bedrock, Wasser und Lava mit 7, 8 und 9 setzen. Ab 0.3.2 geht das nicht mehr.",
                "Das originale Classic hatte nie Tasten für diese Blöcke: nur 1/2/3/4/6, und Wasser, Lava und Bedrock erzeugte die Welt. Die Tasten 7/8/9 waren eine Eigenheit unseres Ports, und 0.3.2 entfernt sie, um originalgetreu zu bleiben. Wenn du sie noch nutzen willst, gibt es die 0.3.1 weiterhin: Baue ein Haus aus Bedrock, fülle die Welt mit Lava oder flute sie mit Wasser. Diese Blöcke lassen sich im normalen Spiel nicht setzen.",
            ),
        ],
    }
}

/// Novedades de las ultimas tandas del launcher. Van aparte de `version_news`
/// para no romper los indices de tipos, etiquetas e ilustraciones de las
/// tarjetas antiguas. Todas dicen BETA: son aproximaciones, no el original.
fn recent_version_news(l: Lang) -> [(&'static str, &'static str, &'static str, &'static str); 13] {
    match l {
        Lang::En => [
            (
                "The new mobs, in the open",
                "29 Nov 2026",
                "Zombie, skeleton, creeper and pig in 0.25, under the jar's HUD: hearts, olive hotbar, arrows and Score.",
                "A real capture of the port: all four use the jar's skins (zombie, skeleton, creeper, pig), the d/d, d/c and d/k models, the arm and leg swing and the body turn with delay. Below them sit ten 9×9 hearts and the 182×22 hotbar taken from gui/gui.png and icons.png. The capture harness arranges the scene; Survival is still a beta reconstruction, not the 2009 jar.",
            ),
            (
                "0.24 gets the same mobs",
                "29 Nov 2026",
                "The same scene in 0.24_SURVIVAL_TEST_03: zombie, skeleton, creeper and pig with the jar's title and hearts.",
                "0.24 shares the HUD and the models; only the jar's title changes, and it draws no arrow counter. Both pictures come from the binary, with the harness camera and a world generated by the port.",
            ),
            (
                "Sorry: 0.3.14 is here",
                "28 Nov 2026",
                "A fidelity pass, an apology and instance deletion. The 0.24/0.25 hand, commands, fog and original 0.0.15a–0.0.18a textures.",
                "I should have checked the code and the jars before sending you to reinstall versions. 0.3.14 fixes the held block in 0.24/0.25, gates /help to 0.0.18a, removes /clear, extends the indigo underwater fog to 0.0.21a–0.0.23a, and lets you delete instances, including the last one; its world folder stays. If you have the 0.0.15a–0.0.18a jars, their terrain.png and char.png are used again. Classic and Survival are still beta reconstructions, not the original jars.",
            ),
            (
                "Every Classic title, without the c",
                "28 Nov 2026",
                "0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04 and the rest now show the jar's text.",
                "The HUD was printing the c0.0 prefix from the port's folder names. Now every Classic shows the title from its jar, with the right suffix: 0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04, 0.0.20a_01, 0.0.21a_01, 0.0.22a_05 and 0.0.23a_01. The prefix is gone from 0.0.3a, 0.0.9a, 0.0.10a, 0.0.12a, 0.0.13a, 0.0.14a and 0.0.15a too.",
            ),
            (
                "The Survival HUD is back",
                "28 Nov 2026",
                "Ten hearts, the olive hotbar, arrows and score, placed where the original jar puts them.",
                "In 0.24 and 0.25 the health bar is ten 9×9 hearts again, aligned with a 182×22 hotbar and its olive gui.png panel. The 0.25 score sits at the top right and the arrow count starts right of the centre. The fps/chunk counter and the port's debug lines no longer leak into either Survival Test.",
            ),
            (
                "Flowers now grow in patches",
                "28 Nov 2026",
                "Like the 0.24 generator: w×h/3000 centres, ten branches and five steps per branch.",
                "Instead of single flowers scattered everywhere, each patch picks one type and spreads it over ten branches of five steps, using the original random order. 0.24 and 0.25 also use the jar's own tiles now: rose 12, dandelion 13, red mushroom 28 and brown mushroom 29. Earlier Classic builds keep their pixel art.",
            ),
            (
                "The 2009 titles are back",
                "28 Nov 2026",
                "0.0.20a_01, 0.0.21a_01, 0.0.23a_01, 0.24_SURVIVAL_TEST_03 and 0.25_05   SURVIVAL TEST.",
                "The HUD used the internal folder id instead of the text printed by the jar. It now shows the exact title of each build, including the _01/_03 suffixes and the three spaces in 0.25. 0.23a and both Survival Tests also lose the fps/chunk counter and the extra debug lines they never had.",
            ),
            (
                "0.24 and 0.25: Survival Test, in beta",
                "27 Nov 2026",
                "Health, arrows, creepers, pigs, skeletons and a score. A port approximation, not the original.",
                "The two Survival Test builds are in the launcher, marked BETA. Models, drops, AI, damage and scoring are the port's own, and several textures and behaviours are simplified. This is the least faithful family; do not use it as a reference.",
            ),
            (
                "Classic 0.0.21a to 0.0.23a",
                "27 Nov 2026",
                "Gray inventory, synthesized sound and an options menu.",
                "Three reconstructed builds close the creative Classic phase. The inventory, sounds and menu are rebuilt by the port; they do not reproduce the original UI or assets exactly.",
            ),
            (
                "Classic 0.0.19a to 0.0.20a",
                "27 Nov 2026",
                "Glass, sponge, gold, a hotbar, an inventory and sixteen wools.",
                "Four reconstructed builds add the late Classic blocks. The new tiles are drawn by the port and the inventory is an approximation, so colours and layouts can differ from 2009.",
            ),
            (
                "Classic 0.0.16a to 0.0.18a",
                "27 Nov 2026",
                "Chat, /broadcast, /setspawn, /spawn and /teleport.",
                "The server commands were adapted to a single player. There is no multiplayer, no other players and no real server, so this family is a limited reconstruction of the originals.",
            ),
            (
                "The 0.0.15a family",
                "27 Nov 2026",
                "0.0.14a_08, 0.0.15a and its two reuploads.",
                "Cross canopy, white fog, gravel underwater and slower lava. The 0.0.15a textures were never archived, so the port falls back to the 0.0.14a atlas; those colours are not the original ones.",
            ),
            (
                "Classic 0.0.14a",
                "27 Nov 2026",
                "Sand, gravel, ores, trees and falling blocks.",
                "Reconstructed from 0.0.11a and the wiki; the new tiles come from the archived 0.0.14a_08 jar. The terrain generator and the trees are approximations, not a recovered build.",
            ),
        ],
        Lang::Es => [
            (
                "Los mobs nuevos, a la vista",
                "29 nov 2026",
                "Zombi, esqueleto, creeper y cerdo en 0.25, bajo el HUD del jar: corazones, barra oliva, flechas y Score.",
                "Captura real del port: los cuatro usan las pieles del jar (zombie, skeleton, creeper y pig), los modelos d/d, d/c y d/k, el vaivén de brazos y piernas y el giro del cuerpo con retardo. Debajo van los diez corazones de 9×9 y la barra de 182×22 sacados de gui/gui.png e icons.png. La escena la monta el arnés de capturas; Survival sigue siendo una reconstrucción beta, no el jar de 2009.",
            ),
            (
                "0.24 estrena los mismos mobs",
                "29 nov 2026",
                "La misma escena en 0.24_SURVIVAL_TEST_03: zombi, esqueleto, creeper y cerdo con el título y los corazones del jar.",
                "La 0.24 comparte el HUD y los modelos; solo cambia el título del jar, y no dibuja contador de flechas. Las dos imágenes salen del binario, con la cámara del arnés y un mundo generado por el port.",
            ),
            (
                "Perdón: llega la 0.3.14",
                "28 nov 2026",
                "Una pasada de fidelidad, una disculpa y borrado de instancias. El bloque en la mano de 0.24/0.25, los comandos, la niebla y las texturas originales de 0.0.15a–0.0.18a.",
                "Debí comprobar el código y los jars antes de hacerte reinstalar versiones. La 0.3.14 corrige el bloque en la mano de 0.24/0.25, limita /help a 0.0.18a, quita /clear, extiende la niebla índigo bajo el agua a 0.0.21a–0.0.23a y permite borrar instancias, también la última; su carpeta de mundo se conserva. Si tienes los jars de 0.0.15a–0.0.18a, vuelven a usarse sus terrain.png y char.png. Classic y Survival siguen siendo reconstrucciones beta, no los jars originales.",
            ),
            (
                "Todos los títulos Classic, sin la c",
                "28 nov 2026",
                "0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04 y las demás ya muestran el texto del jar.",
                "El HUD arrastraba el prefijo c0.0 con el que el port nombra sus carpetas. Ahora cada Classic muestra el título de su jar, con el sufijo que toca: 0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04, 0.0.20a_01, 0.0.21a_01, 0.0.22a_05 y 0.0.23a_01. El prefijo también desaparece de 0.0.3a, 0.0.9a, 0.0.10a, 0.0.12a, 0.0.13a, 0.0.14a y 0.0.15a.",
            ),
            (
                "La Survival Test ya enseña su HUD",
                "28 nov 2026",
                "Corazones, barra rápida, flechas y puntuación, colocados como en el jar original.",
                "En 0.24 y 0.25 los corazones vuelven a ser diez, de 9×9, alineados con una barra rápida de 182×22 y con el fondo oliva de gui.png. La puntuación queda arriba a la derecha en 0.25 y las flechas a la derecha del centro. Ya no se cuelan el contador de fps, los chunks ni las líneas de texto del port.",
            ),
            (
                "Las flores crecen en manchas",
                "28 nov 2026",
                "Como el generador de 0.24: centros de w×h/3000, diez ramas y cinco pasos por rama.",
                "Antes salían flores sueltas por todo el mapa. Ahora el mundo elige un tipo por mancha y la extiende en diez ramas de cinco pasos, con el mismo random que el original. En 0.24 y 0.25 también se usan por fin los tiles del jar: rosa 12, diente de león 13, seta roja 28 y seta marrón 29. Las Classic anteriores conservan su pixel art.",
            ),
            (
                "Los títulos vuelven a ser los de 2009",
                "28 nov 2026",
                "0.0.20a_01, 0.0.21a_01, 0.0.23a_01, 0.24_SURVIVAL_TEST_03 y 0.25_05   SURVIVAL TEST.",
                "El port enseñaba el id interno de la carpeta, no el texto del jar. Ahora el HUD escribe el título exacto de cada build, con los sufijos _01/_03 y los tres espacios de 0.25. En 0.23a y en las dos Survival también desaparecen el contador de fps/chunks y las líneas de depuración que no estaban en el original.",
            ),
            (
                "0.24 y 0.25: Survival Test, en beta",
                "27 nov 2026",
                "Salud, flechas, creepers, cerdos, esqueletos y puntuación. Aproximación del port, no el original.",
                "Las dos Survival Test ya están en el launcher, marcadas BETA. Los modelos, drops, IA, daño y puntuación son propios del port, y varias texturas y comportamientos están simplificados. Es la familia menos fiel: no la tomes como referencia.",
            ),
            (
                "Classic 0.0.21a a 0.0.23a",
                "27 nov 2026",
                "Inventario gris, sonido sintetizado y menú de opciones.",
                "Tres builds reconstruidas cierran la fase creativa de Classic. El inventario, los sonidos y el menú los rehace el port; no reproducen la interfaz ni los assets originales al detalle.",
            ),
            (
                "Classic 0.0.19a a 0.0.20a",
                "27 nov 2026",
                "Cristal, esponja, oro, barra rápida, inventario y dieciséis telas.",
                "Cuatro builds reconstruidas añaden los bloques del final de Classic. Los tiles nuevos los dibuja el port y el inventario es una aproximación, así que los colores y la disposición pueden no coincidir con 2009.",
            ),
            (
                "Classic 0.0.16a a 0.0.18a",
                "27 nov 2026",
                "Chat, /broadcast, /setspawn, /spawn y /teleport.",
                "Los comandos de servidor se adaptaron a un solo jugador. No hay multijugador, ni otros jugadores, ni un servidor real: esta familia es una reconstrucción limitada de las originales.",
            ),
            (
                "La familia 0.0.15a",
                "27 nov 2026",
                "0.0.14a_08, 0.0.15a y sus dos reuploads.",
                "Copa en cruz, niebla blanca, grava bajo el agua y lava más lenta. Las texturas de 0.0.15a no se conservan, así que el port usa el atlas de 0.0.14a como respaldo; esos colores no son los originales.",
            ),
            (
                "Classic 0.0.14a",
                "27 nov 2026",
                "Arena, grava, menas, árboles y bloques que caen.",
                "Reconstruida desde 0.0.11a y la wiki; los tiles nuevos salen del jar archivado de 0.0.14a_08. El generador del mundo y los árboles son aproximaciones, no una build recuperada.",
            ),
        ],
        Lang::Pt => [
            (
                "Os mobs novos, à vista",
                "29 nov 2026",
                "Zumbi, esqueleto, creeper e porco na 0.25, sob o HUD do jar: corações, barra oliva, flechas e Score.",
                "Captura real do port: os quatro usam as peles do jar (zombie, skeleton, creeper e pig), os modelos d/d, d/c e d/k, o balanço de braços e pernas e o giro do corpo com atraso. Embaixo ficam os dez corações de 9×9 e a barra de 182×22 tirados de gui/gui.png e icons.png. A cena é montada pelo arnês de capturas; o Survival continua a ser uma reconstrução beta, não o jar de 2009.",
            ),
            (
                "A 0.24 estreia os mesmos mobs",
                "29 nov 2026",
                "A mesma cena na 0.24_SURVIVAL_TEST_03: zumbi, esqueleto, creeper e porco com o título e os corações do jar.",
                "A 0.24 partilha o HUD e os modelos; só muda o título do jar, e não desenha contador de flechas. As duas imagens saem do binário, com a câmara do arnês e um mundo gerado pelo port.",
            ),
            (
                "Desculpa: chegou a 0.3.14",
                "28 nov 2026",
                "Uma passagem de fidelidade, um pedido de desculpa e o apagamento de instâncias. O bloco na mão de 0.24/0.25, os comandos, a névoa e as texturas originais de 0.0.15a–0.0.18a.",
                "Devia ter verificado o código e os jars antes de te mandar reinstalar versões. A 0.3.14 corrige o bloco na mão de 0.24/0.25, limita o /help a 0.0.18a, remove o /clear, estende a névoa índigo debaixo de água a 0.0.21a–0.0.23a e permite apagar instâncias, incluindo a última; a pasta do mundo fica no disco. Se tiveres os jars de 0.0.15a–0.0.18a, voltam a ser usados os seus terrain.png e char.png. Classic e Survival continuam a ser reconstruções beta, não os jars originais.",
            ),
            (
                "Todos os títulos Classic, sem o c",
                "28 nov 2026",
                "0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04 e as restantes já mostram o texto do jar.",
                "O HUD arrastava o prefixo c0.0 com que o port nomeia as pastas. Agora cada Classic mostra o título do seu jar, com o sufixo certo: 0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04, 0.0.20a_01, 0.0.21a_01, 0.0.22a_05 e 0.0.23a_01. O prefixo também desaparece de 0.0.3a, 0.0.9a, 0.0.10a, 0.0.12a, 0.0.13a, 0.0.14a e 0.0.15a.",
            ),
            (
                "O HUD da Survival está de volta",
                "28 nov 2026",
                "Dez corações, a barra oliva, flechas e pontuação, nos sítios do jar original.",
                "Em 0.24 e 0.25 a barra de vida volta a ter dez corações de 9×9, alinhados com uma barra rápida de 182×22 e o painel oliva do gui.png. A pontuação de 0.25 fica no canto superior direito e as flechas começam à direita do centro. O contador de fps/chunks e as linhas de debug do port já não aparecem nestas duas Survival.",
            ),
            (
                "As flores crescem em manchas",
                "28 nov 2026",
                "Como o gerador de 0.24: centros de w×h/3000, dez ramos e cinco passos por ramo.",
                "Em vez de flores soltas pelo mapa, cada mancha escolhe um tipo e espalha-o em dez ramos de cinco passos, com a ordem do random original. 0.24 e 0.25 também usam finalmente os tiles do jar: rosa 12, dente-de-leão 13, cogumelo vermelho 28 e castanho 29. As Classic anteriores mantêm o pixel art.",
            ),
            (
                "Os títulos de 2009 estão de volta",
                "28 nov 2026",
                "0.0.20a_01, 0.0.21a_01, 0.0.23a_01, 0.24_SURVIVAL_TEST_03 e 0.25_05   SURVIVAL TEST.",
                "O HUD usava o id interno da pasta em vez do texto do jar. Agora mostra o título exato de cada build, com os sufixos _01/_03 e os três espaços de 0.25. 0.23a e as duas Survival também perdem o contador de fps/chunks e as linhas de debug que nunca tiveram.",
            ),
            (
                "0.24 e 0.25: Survival Test, em beta",
                "27 nov 2026",
                "Saúde, flechas, creepers, porcos, esqueletos e pontuação. Aproximação do port, não o original.",
                "As duas Survival Test estão no launcher, marcadas BETA. Modelos, drops, IA, dano e pontuação são do port, e várias texturas e comportamentos estão simplificados. É a família menos fiel; não a uses como referência.",
            ),
            (
                "Classic 0.0.21a a 0.0.23a",
                "27 nov 2026",
                "Inventário cinzento, som sintetizado e menu de opções.",
                "Três builds reconstruídas fecham a fase criativa de Classic. O inventário, os sons e o menu são refeitos pelo port; não reproduzem a interface nem os assets originais ao detalhe.",
            ),
            (
                "Classic 0.0.19a a 0.0.20a",
                "27 nov 2026",
                "Vidro, esponja, ouro, barra rápida, inventário e dezasseis lãs.",
                "Quatro builds reconstruídas acrescentam os blocos do fim de Classic. Os tiles novos são desenhados pelo port e o inventário é uma aproximação, por isso as cores e a disposição podem não coincidir com 2009.",
            ),
            (
                "Classic 0.0.16a a 0.0.18a",
                "27 nov 2026",
                "Chat, /broadcast, /setspawn, /spawn e /teleport.",
                "Os comandos de servidor foram adaptados a um só jogador. Não há multijogador, nem outros jogadores, nem servidor real: esta família é uma reconstrução limitada das originais.",
            ),
            (
                "A família 0.0.15a",
                "27 nov 2026",
                "0.0.14a_08, 0.0.15a e os seus dois reuploads.",
                "Copa em cruz, névoa branca, cascalho debaixo de água e lava mais lenta. As texturas de 0.0.15a não se conservam, por isso o port usa o atlas de 0.0.14a como recurso; essas cores não são as originais.",
            ),
            (
                "Classic 0.0.14a",
                "27 nov 2026",
                "Areia, cascalho, minérios, árvores e blocos que caem.",
                "Reconstruída a partir de 0.0.11a e da wiki; os tiles novos vêm do jar arquivado de 0.0.14a_08. O gerador do mundo e as árvores são aproximações, não uma build recuperada.",
            ),
        ],
        Lang::Fr => [
            (
                "Les nouveaux mobs, en vue",
                "29 nov. 2026",
                "Zombie, squelette, creeper et cochon en 0.25, sous le HUD du jar : cœurs, barre olive, flèches et Score.",
                "Capture réelle du port : les quatre utilisent les peaux du jar (zombie, skeleton, creeper et pig), les modèles d/d, d/c et d/k, le balancement des bras et des jambes et la rotation du corps avec retard. En dessous, dix cœurs de 9×9 et la barre de 182×22 tirés de gui/gui.png et icons.png. La scène est montée par le harnais de captures ; Survival reste une reconstruction bêta, pas le jar de 2009.",
            ),
            (
                "La 0.24 inaugure les mêmes mobs",
                "29 nov. 2026",
                "La même scène en 0.24_SURVIVAL_TEST_03 : zombie, squelette, creeper et cochon avec le titre et les cœurs du jar.",
                "La 0.24 partage le HUD et les modèles ; seul le titre du jar change, et elle n'affiche pas de compteur de flèches. Les deux images viennent du binaire, avec la caméra du harnais et un monde généré par le port.",
            ),
            (
                "Pardon : la 0.3.14 arrive",
                "28 nov. 2026",
                "Une passe de fidélité, des excuses et la suppression des instances. Le bloc en main de 0.24/0.25, les commandes, le brouillard et les textures originales de 0.0.15a–0.0.18a.",
                "J'aurais dû vérifier le code et les jars avant de te faire réinstaller des versions. La 0.3.14 corrige le bloc en main de 0.24/0.25, réserve /help à 0.0.18a, retire /clear, étend le brouillard indigo sous l'eau à 0.0.21a–0.0.23a et permet de supprimer des instances, y compris la dernière ; son dossier de monde reste sur le disque. Si tu as les jars de 0.0.15a–0.0.18a, leurs terrain.png et char.png sont de nouveau utilisés. Classic et Survival restent des reconstructions bêta, pas les jars originaux.",
            ),
            (
                "Tous les titres Classic, sans le c",
                "28 nov. 2026",
                "0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04 et les autres affichent enfin le texte du jar.",
                "Le HUD traînait le préfixe c0.0 des dossiers du port. Chaque Classic affiche maintenant le titre de son jar, avec le bon suffixe : 0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04, 0.0.20a_01, 0.0.21a_01, 0.0.22a_05 et 0.0.23a_01. Le préfixe disparaît aussi de 0.0.3a, 0.0.9a, 0.0.10a, 0.0.12a, 0.0.13a, 0.0.14a et 0.0.15a.",
            ),
            (
                "Le HUD de Survival est de retour",
                "28 nov. 2026",
                "Dix cœurs, la barre olive, les flèches et le score, aux places du jar original.",
                "En 0.24 et 0.25, la vie affiche de nouveau dix cœurs de 9×9, alignés sur une barre rapide de 182×22 et son panneau olive de gui.png. Le score de 0.25 est en haut à droite et les flèches commencent à droite du centre. Le compteur fps/chunks et les lignes de debug du port ne débordent plus dans ces deux Survival.",
            ),
            (
                "Les fleurs poussent par taches",
                "28 nov. 2026",
                "Comme le générateur de 0.24 : centres w×h/3000, dix branches et cinq pas par branche.",
                "Au lieu de fleurs isolées partout, chaque tache choisit un type et l'étale sur dix branches de cinq pas, avec l'ordre du random original. 0.24 et 0.25 utilisent enfin les tiles du jar : rose 12, pissenlit 13, champignon rouge 28 et marron 29. Les Classic précédentes gardent leur pixel art.",
            ),
            (
                "Les titres de 2009 sont de retour",
                "28 nov. 2026",
                "0.0.20a_01, 0.0.21a_01, 0.0.23a_01, 0.24_SURVIVAL_TEST_03 et 0.25_05   SURVIVAL TEST.",
                "Le HUD utilisait l'id interne du dossier au lieu du texte du jar. Il affiche maintenant le titre exact de chaque build, avec les suffixes _01/_03 et les trois espaces de 0.25. 0.23a et les deux Survival perdent aussi le compteur fps/chunks et les lignes de debug qu'elles n'ont jamais eues.",
            ),
            (
                "0.24 et 0.25 : Survival Test, en bêta",
                "27 nov. 2026",
                "Santé, flèches, creepers, cochons, squelettes et score. Une approximation du port, pas l'original.",
                "Les deux Survival Test sont dans le launcher, marquées BETA. Modèles, drops, IA, dégâts et score sont ceux du port, et plusieurs textures et comportements sont simplifiés. C'est la famille la moins fidèle ; ne la prends pas comme référence.",
            ),
            (
                "Classic 0.0.21a à 0.0.23a",
                "27 nov. 2026",
                "Inventaire gris, son synthétisé et menu d'options.",
                "Trois versions reconstruites ferment la phase créative de Classic. L'inventaire, les sons et le menu sont refaits par le port ; ils ne reproduisent pas l'interface ni les assets d'origine au détail.",
            ),
            (
                "Classic 0.0.19a à 0.0.20a",
                "27 nov. 2026",
                "Verre, éponge, or, barre rapide, inventaire et seize laines.",
                "Quatre versions reconstruites ajoutent les blocs de la fin de Classic. Les nouveaux tiles sont dessinés par le port et l'inventaire est une approximation : les couleurs et la disposition peuvent différer de 2009.",
            ),
            (
                "Classic 0.0.16a à 0.0.18a",
                "27 nov. 2026",
                "Chat, /broadcast, /setspawn, /spawn et /teleport.",
                "Les commandes serveur ont été adaptées à un seul joueur. Pas de multijoueur, pas d'autres joueurs, pas de vrai serveur : cette famille est une reconstruction limitée des originales.",
            ),
            (
                "La famille 0.0.15a",
                "27 nov. 2026",
                "0.0.14a_08, 0.0.15a et ses deux reuploads.",
                "Cime en croix, brouillard blanc, gravier sous l'eau et lave plus lente. Les textures de 0.0.15a n'ont jamais été archivées : le port utilise l'atlas de 0.0.14a, donc ces couleurs ne sont pas les originales.",
            ),
            (
                "Classic 0.0.14a",
                "27 nov. 2026",
                "Sable, gravier, minerais, arbres et blocs qui tombent.",
                "Reconstruite depuis 0.0.11a et le wiki ; les nouveaux tiles viennent du jar archivé de 0.0.14a_08. Le générateur de monde et les arbres sont des approximations, pas une version récupérée.",
            ),
        ],
        Lang::De => [
            (
                "Die neuen Mobs im Bild",
                "29. Nov 2026",
                "Zombie, Skelett, Creeper und Schwein in 0.25, unter dem HUD des Jars: Herzen, olivfarbene Leiste, Pfeile und Score.",
                "Eine echte Aufnahme des Ports: alle vier nutzen die Skins des Jars (zombie, skeleton, creeper, pig), die Modelle d/d, d/c und d/k, das Schwingen von Armen und Beinen und die verzögerte Körperdrehung. Darunter zehn 9×9-Herzen und die 182×22-Leiste aus gui/gui.png und icons.png. Die Szene stellt das Aufnahme-Harnisch; Survival bleibt eine Beta-Rekonstruktion, nicht das Jar von 2009.",
            ),
            (
                "0.24 bekommt dieselben Mobs",
                "29. Nov 2026",
                "Dieselbe Szene in 0.24_SURVIVAL_TEST_03: Zombie, Skelett, Creeper und Schwein mit Titel und Herzen des Jars.",
                "0.24 teilt HUD und Modelle; nur der Titel des Jars ändert sich, und sie zeichnet keinen Pfeilzähler. Beide Bilder stammen aus dem Binary, mit der Harnisch-Kamera und einer vom Port erzeugten Welt.",
            ),
            (
                "Entschuldigung: 0.3.14 ist da",
                "28. Nov. 2026",
                "Ein Fidelity-Durchgang, eine Entschuldigung und das Löschen von Instanzen. Der Block in der Hand von 0.24/0.25, die Befehle, der Nebel und die Originaltexturen von 0.0.15a–0.0.18a.",
                "Ich hätte den Code und die Jars prüfen sollen, bevor ich dich Versionen neu installieren ließ. 0.3.14 korrigiert den gehaltenen Block in 0.24/0.25, beschränkt /help auf 0.0.18a, entfernt /clear, erweitert den indigo Unterwassernebel auf 0.0.21a–0.0.23a und erlaubt das Löschen von Instanzen, auch der letzten; ihr Weltordner bleibt erhalten. Wenn du die Jars von 0.0.15a–0.0.18a hast, werden ihre terrain.png und char.png wieder verwendet. Classic und Survival bleiben Beta-Rekonstruktionen, nicht die Original-Jars.",
            ),
            (
                "Alle Classic-Titel, ohne das c",
                "28. Nov. 2026",
                "0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04 und die übrigen zeigen jetzt den Text aus dem Jar.",
                "Das HUD schleppte das c0.0-Präfix der Port-Ordner mit. Jetzt zeigt jede Classic den Titel ihres Jars mit dem richtigen Suffix: 0.0.11a, 0.0.16a_02, 0.0.17a, 0.0.18a_02, 0.0.19a_04, 0.0.20a_01, 0.0.21a_01, 0.0.22a_05 und 0.0.23a_01. Das Präfix verschwindet auch aus 0.0.3a, 0.0.9a, 0.0.10a, 0.0.12a, 0.0.13a, 0.0.14a und 0.0.15a.",
            ),
            (
                "Das Survival-HUD ist zurück",
                "28. Nov. 2026",
                "Zehn Herzen, olivfarbene Schnellleiste, Pfeile und Punkte, an den Stellen des Original-Jars.",
                "In 0.24 und 0.25 zeigt die Gesundheit wieder zehn 9×9-Herzen, ausgerichtet an einer 182×22-Schnellleiste mit ihrem olivfarbenen gui.png-Panel. Der Punktestand von 0.25 steht oben rechts, die Pfeile beginnen rechts der Mitte. FPS/Chunk-Zähler und die Debug-Zeilen des Ports tauchen dort nicht mehr auf.",
            ),
            (
                "Blumen wachsen jetzt in Flecken",
                "28. Nov. 2026",
                "Wie der Generator von 0.24: Zentren w×h/3000, zehn Zweige und fünf Schritte pro Zweig.",
                "Statt einzelner Blumen überall wählt jeder Fleck eine Sorte und verteilt sie über zehn Zweige mit je fünf Schritten, in der Reihenfolge des Original-Randoms. 0.24 und 0.25 nutzen endlich die Tiles aus dem Jar: Rose 12, Löwenzahn 13, roter Pilz 28 und brauner Pilz 29. Frühere Classic-Builds behalten ihr Pixel-Art.",
            ),
            (
                "Die Titel von 2009 sind zurück",
                "28. Nov. 2026",
                "0.0.20a_01, 0.0.21a_01, 0.0.23a_01, 0.24_SURVIVAL_TEST_03 und 0.25_05   SURVIVAL TEST.",
                "Das HUD zeigte die interne Ordner-ID statt des Texts aus dem Jar. Jetzt steht dort der exakte Titel jeder Build, mit den Suffixen _01/_03 und den drei Leerzeichen in 0.25. 0.23a und beide Survival Tests verlieren außerdem den FPS/Chunk-Zähler und die Debug-Zeilen, die sie nie hatten.",
            ),
            (
                "0.24 und 0.25: Survival Test, als Beta",
                "27. Nov. 2026",
                "Gesundheit, Pfeile, Creeper, Schweine, Skelette und Punkte. Eine Port-Näherung, nicht das Original.",
                "Die beiden Survival-Test-Builds sind im Launcher und als BETA markiert. Modelle, Drops, KI, Schaden und Punkte stammen vom Port, mehrere Texturen und Verhaltensweisen sind vereinfacht. Diese Familie ist am wenigsten originalgetreu; nutze sie nicht als Referenz.",
            ),
            (
                "Classic 0.0.21a bis 0.0.23a",
                "27. Nov. 2026",
                "Graues Inventar, synthetischer Sound und Optionsmenü.",
                "Drei rekonstruierte Builds schließen die kreative Classic-Phase. Inventar, Sounds und Menü wurden vom Port neu gebaut; sie bilden UI und Original-Assets nicht exakt nach.",
            ),
            (
                "Classic 0.0.19a bis 0.0.20a",
                "27. Nov. 2026",
                "Glas, Schwamm, Gold, Schnellleiste, Inventar und sechzehn Wolle.",
                "Vier rekonstruierte Builds bringen die späten Classic-Blöcke. Die neuen Tiles zeichnet der Port, das Inventar ist eine Näherung; Farben und Anordnung können von 2009 abweichen.",
            ),
            (
                "Classic 0.0.16a bis 0.0.18a",
                "27. Nov. 2026",
                "Chat, /broadcast, /setspawn, /spawn und /teleport.",
                "Die Serverbefehle wurden auf einen Spieler angepasst. Es gibt keinen Mehrspieler, keine anderen Spieler und keinen echten Server; diese Familie ist nur eine begrenzte Rekonstruktion.",
            ),
            (
                "Die 0.0.15a-Familie",
                "27. Nov. 2026",
                "0.0.14a_08, 0.0.15a und die beiden Reuploads.",
                "Kreuzkrone, weißer Nebel, Kies unter Wasser und langsamere Lava. Die 0.0.15a-Texturen sind nicht archiviert, daher nutzt der Port den 0.0.14a-Atlas; diese Farben sind nicht die Originale.",
            ),
            (
                "Classic 0.0.14a",
                "27. Nov. 2026",
                "Sand, Kies, Erze, Bäume und fallende Blöcke.",
                "Rekonstruiert aus 0.0.11a und dem Wiki; die neuen Tiles kommen aus dem archivierten 0.0.14a_08-Jar. Weltgenerator und Bäume sind Näherungen, kein wiederhergestellter Build.",
            ),
        ],
    }
}

/// Extra cards from `news.txt` next to the launcher (or in `%APPDATA%\Rustium`).
/// The developer launcher writes that file, so news can be added without a
/// rebuild. Each block is a short key=value list, blocks separated by `---`:
///
/// ```text
/// lang=es
/// title=El arbusto ya se ve de pie
/// date=20 nov 2026
/// summary=...
/// body=...
/// art=1
/// ```
///
/// `version` is optional (e.g. `rd-20090515`) and `art`: 0 world, 1 bush,
/// 2 zombies, 3 upright bushes, 4 first version, 5 block selection, 6 block
/// preview, 7 walking. A malformed block is skipped, never fatal.
fn load_local_news() -> Vec<(String, String, String, String, String, String, usize)> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("news.txt"));
        }
    }
    if let Some(dir) = data_dir() {
        paths.push(dir.join("news.txt"));
    }
    let Some(txt) = paths.iter().find_map(|p| std::fs::read_to_string(p).ok()) else {
        return Vec::new();
    };
    let txt = txt.trim_start_matches('\u{feff}');
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut cur = Vec::new();
    for line in txt.lines() {
        if line.trim() == "---" {
            blocks.push(std::mem::take(&mut cur));
        } else {
            cur.push(line);
        }
    }
    blocks.push(cur);

    let mut out = Vec::new();
    for block in blocks {
        let (mut lang, mut title, mut date, mut summary, mut body) =
            ("", String::new(), String::new(), String::new(), String::new());
        let mut version = String::new();
        let mut art = 0usize;
        for line in block {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "lang" => lang = v.trim(),
                "title" => title = v.trim().to_string(),
                "date" => date = v.trim().to_string(),
                "summary" => summary = v.trim().to_string(),
                "body" => body = v.trim().to_string(),
                "version" => version = v.trim().to_string(),
                "art" => art = v.trim().parse().unwrap_or(0).min(7),
                _ => {}
            }
        }
        if !lang.is_empty() && !title.is_empty() {
            if body.is_empty() {
                body = summary.clone();
            }
            out.push((lang.to_string(), title, date, summary, body, version, art));
            if out.len() >= 12 {
                break;
            }
        }
    }
    out
}

fn ui_texts(l: Lang) -> UiTexts {
    match l {
        Lang::En => UiTexts {
            sidebar_instances: "Instances",
            play_setup: "INSTALLATION",
            instance_ready: "Ready",
            instance_replacement: "Replacement texture",
            instance_new: "New instance",
            instance_new_title: "Create new installation",
            instance_version: "VERSION",
            instance_game_dir: "GAME DIRECTORY",
            instance_resolution: "RESOLUTION",
            instance_dir_hint: "Empty = {path}",
            instance_resolution_hint: "auto = original window size",
            browse: "Browse...",
            instance_extras: "MORE OPTIONS",
            instance_create: "Create instance",
            instance_copy_suffix: "copy",
            instance_options: "Instance options",
            instance_name: "NAME",
            extra_coords: "F3 coordinates",
            extra_shots: "F2 screenshots",
            extra_fullscreen: "F11 fullscreen",
            extra_grepeat: "G auto-repeat",
            extra_alt_mobs: "Mobs with another skin",
            instance_duplicate: "Duplicate",
            instance_delete: "Delete instance",
            instance_delete_hint: "The world folder is kept on disk.",
            close: "Close",
            tab_worlds: "Worlds",
            tab_shots: "Screenshots",
tab_logs: "Log",
tab_settings: "Settings",
shortcuts: "SHORTCUTS",
            shots_title: "Your screenshots",
            shots_intro: "Every capture you take with F2 in Rustium shows up here, from any instance.",
            shots_none: "No screenshots yet. Press F2 while playing.",
            shots_open: "Open",
            online_players_one: "{n} is playing Rustium right now",
            online_players_many: "{n} are playing Rustium right now",
            instance_version_hint: "Changing the version keeps this instance's world.",
            worlds_title: "Your worlds",
            worlds_intro: "Worlds are grouped by instance, with its Minecraft version. Play, open the folder or delete each world from its card.",
            world_none: "No world saved yet",
            world_word: "World",
            worlds_solo: "Single player",
            worlds_multi: "Multiplayer",
            worlds_empty: "There are no saved worlds yet. Play an instance and its world will appear here.",
            instances_title: "INSTALLS",
            instances_intro: "The executable behind each instance, with the folder it lives in.",
            instance_missing: "Not installed",
            delete: "Delete",
            delete_sure: "Sure?",
            cancel: "Cancel",
            deleted: "World deleted.",
            version_label: "Launcher version",
            language_label: "LANGUAGE",
            folder: "Open folder",
            tab_news: "News",
            n1_title: "Rustium is now available",
            n1_short: "The launcher and the first Minecraft version are ready, with no account and nothing downloaded from Mojang.",
            n1_date: "16 Nov 2026",
            n1_body: "Rustium is here. Open the launcher, pick a language and play the first Minecraft version without creating an account. It uses the graphics from your own copy of the game and, if it finds none, draws its own.",
            n2_title: "The first Minecraft version is now in Rustium!",
            n2_short: "The first Minecraft version is now playable in Rustium, with the same feel as the original and a much higher frame rate.",
            n2_date: "16 Nov 2026",
            n2_body: "The first Minecraft version is now in Rustium. It plays like the original: press R to return to the start, build walls and corridors, fall into the void and press F3 to see your frame rate.",
            update_available: "Version {version} is available",
            update_now: "Update to {version}",
            update_downloading: "Downloading... {pct}%",
            update_ready: "Ready. Opening the installer...",
            update_page: "Release page",
            upd_no_installer: "The release has no installer attached.",
            upd_no_folder: "Cannot find a folder to store the update.",
            upd_cannot_create: "Cannot create {path}: {err}",
            upd_https_only: "The installer is not served over https.",
            upd_no_digest: "The release does not publish the installer's SHA-256.",
            upd_too_big: "The installer declares {size}, over the {limit} limit.",
            upd_download_failed: "Download failed: {err}",
            upd_cannot_write: "Cannot write {path}: {err}",
            upd_interrupted: "Download interrupted: {err}",
            upd_over_cap: "The installer is bigger than the {size} it declares.",
            upd_sha_mismatch: "The installer does not match the published SHA-256 (expected {expected}, got {got}).",
            see_more: "See more",
            see_less: "See less",
            measure_fps: "Measure FPS",
            bench_running: "Measuring... {step}/{total}",
            bench_java_wait: "Measuring Java...",
            bench_missing: "Cannot find the {version} executable ({name}). Install that build or pick another one in the selector.",
            bench_locked: "This build has no FPS counter to measure. Pick another one; rd-132211 does work.",
        },
        Lang::Es => UiTexts {
            sidebar_instances: "Instancias",
            play_setup: "INSTALACIÓN",
            instance_ready: "Listo",
            instance_replacement: "Textura de reemplazo",
            instance_new: "Nueva instancia",
            instance_new_title: "Crear nueva instalación",
            instance_version: "VERSIÓN",
            instance_game_dir: "CARPETA DEL JUEGO",
            instance_resolution: "RESOLUCIÓN",
            instance_dir_hint: "Vacío = {path}",
            instance_resolution_hint: "auto = tamaño original de la versión",
            browse: "Examinar...",
            instance_extras: "MÁS OPCIONES",
            instance_create: "Crear instancia",
            instance_copy_suffix: "copia",
            instance_options: "Opciones de la instancia",
            instance_name: "NOMBRE",
            extra_coords: "Coordenadas con F3",
            extra_shots: "Capturas con F2",
            extra_fullscreen: "Pantalla completa con F11",
            extra_grepeat: "Autorepetición de G",
            extra_alt_mobs: "Mobs con otra piel",
            instance_duplicate: "Duplicar",
            instance_delete: "Borrar instancia",
            instance_delete_hint: "La carpeta del mundo se conserva en el disco.",
            close: "Cerrar",
            tab_worlds: "Mundos",
            tab_shots: "Capturas",
tab_logs: "Registro",
tab_settings: "Ajustes",
shortcuts: "ACCESOS",
            shots_title: "Tus capturas",
            shots_intro: "Aquí aparecen todas las capturas que hagas con F2 en Rustium, de cualquier instancia.",
            shots_none: "Todavía no hay capturas. Pulsa F2 mientras juegas.",
            shots_open: "Abrir",
            online_players_one: "{n} está jugando Rustium ahora mismo",
            online_players_many: "{n} están jugando Rustium ahora mismo",
            instance_version_hint: "Al cambiar la versión se conserva el mundo de la instancia.",
            worlds_title: "Tus mundos",
            worlds_intro: "Los mundos se agrupan por instancia, con su versión de Minecraft. Juega, abre la carpeta o borra cada mundo desde su tarjeta.",
            world_none: "Todavía no hay mundo guardado",
            world_word: "Mundo",
            worlds_solo: "Solo jugador",
            worlds_multi: "Multijugador",
            worlds_empty: "Todavía no hay mundos guardados. Juega una instancia y su mundo aparecerá aquí.",
            instances_title: "INSTALACIONES",
            instances_intro: "El ejecutable de cada instancia, con la carpeta en la que está.",
            instance_missing: "No instalada",
            delete: "Borrar",
            delete_sure: "¿Seguro?",
            cancel: "Cancelar",
            deleted: "Mundo borrado.",
            version_label: "Versión de Launcher",
            language_label: "IDIOMA",
            folder: "Abrir carpeta",
            tab_news: "Novedades",
            n1_title: "¡Rustium ya está disponible!",
            n1_short: "El launcher y la primera versión de Minecraft ya funcionan, sin cuenta y sin descargar nada de Mojang.",
            n1_date: "16 nov 2026",
            n1_body: "Rustium ya está aquí. Abre el launcher, elige idioma y juega a la primera versión de Minecraft sin crear ninguna cuenta. Usa los gráficos de tu propia copia del juego y, si no encuentra ninguna, dibuja los suyos.",
            n2_title: "¡La primera versión de Minecraft ya está en Rustium!",
            n2_short: "La primera versión de Minecraft ya se puede jugar en Rustium, con la misma sensación que el original y muchos más fotogramas por segundo.",
            n2_date: "16 nov 2026",
            n2_body: "La primera versión de Minecraft ya está en Rustium. Se juega igual que el original: puedes volver al inicio con R, construir muros y pasillos, caer al vacío y ver los fotogramas por segundo con F3.",
            update_available: "Hay una versión nueva: {version}",
            update_now: "Actualizar a {version}",
            update_downloading: "Descargando... {pct}%",
            update_ready: "Listo. Abriendo el instalador...",
            update_page: "Página del release",
            upd_no_installer: "El release no trae instalador adjunto.",
            upd_no_folder: "No encuentro una carpeta para guardar la actualización.",
            upd_cannot_create: "No se pudo crear {path}: {err}",
            upd_https_only: "El instalador no se sirve por https.",
            upd_no_digest: "El release no publica el SHA-256 del instalador.",
            upd_too_big: "El instalador declara {size}, por encima del límite de {limit}.",
            upd_download_failed: "La descarga falló: {err}",
            upd_cannot_write: "No se pudo escribir {path}: {err}",
            upd_interrupted: "La descarga se interrumpió: {err}",
            upd_over_cap: "El instalador ocupa más que los {size} que declara.",
            upd_sha_mismatch: "El instalador no coincide con el SHA-256 publicado (esperado {expected}, obtenido {got}).",
            see_more: "Ver más",
            see_less: "Ver menos",
            measure_fps: "Medir FPS",
            bench_running: "Midiendo... {step}/{total}",
            bench_java_wait: "Midiendo Java...",
            bench_missing: "No encuentro el ejecutable de {version} ({name}). Instala esa build o elige otra en el selector.",
            bench_locked: "Esta build no tiene contador de FPS que medir. Elige otra; la rd-132211 sí funciona.",
        },
        Lang::Pt => UiTexts {
            sidebar_instances: "Instâncias",
            play_setup: "INSTALAÇÃO",
            instance_ready: "Pronto",
            instance_replacement: "Textura substituta",
            instance_new: "Nova instância",
            instance_new_title: "Criar nova instalação",
            instance_version: "VERSÃO",
            instance_game_dir: "PASTA DO JOGO",
            instance_resolution: "RESOLUÇÃO",
            instance_dir_hint: "Vazio = {path}",
            instance_resolution_hint: "auto = tamanho original da versão",
            browse: "Procurar...",
            instance_extras: "MAIS OPÇÕES",
            instance_create: "Criar instância",
            instance_copy_suffix: "cópia",
            instance_options: "Opções da instância",
            instance_name: "NOME",
            extra_coords: "Coordenadas com F3",
            extra_shots: "Capturas com F2",
            extra_fullscreen: "Ecrã inteiro com F11",
            extra_grepeat: "Repetição automática de G",
            extra_alt_mobs: "Mobs com outra pele",
            instance_duplicate: "Duplicar",
            instance_delete: "Apagar instância",
            instance_delete_hint: "A pasta do mundo fica no disco.",
            close: "Fechar",
            tab_worlds: "Mundos",
            tab_shots: "Capturas",
tab_logs: "Registo",
tab_settings: "Definições",
shortcuts: "ATALHOS",
            shots_title: "As tuas capturas",
            shots_intro: "Aqui aparecem todas as capturas que fizeres com F2 no Rustium, de qualquer instância.",
            shots_none: "Ainda não há capturas. Carrega em F2 enquanto jogas.",
            shots_open: "Abrir",
            online_players_one: "{n} está a jogar Rustium agora mesmo",
            online_players_many: "{n} estão a jogar Rustium agora mesmo",
            instance_version_hint: "Ao mudar a versão, o mundo da instância mantém-se.",
            worlds_title: "Os teus mundos",
            worlds_intro: "Os mundos agrupam-se por instância, com a sua versão de Minecraft. Joga, abre a pasta ou apaga cada mundo a partir do seu cartão.",
            world_none: "Ainda não há mundo guardado",
            world_word: "Mundo",
            worlds_solo: "Só jogador",
            worlds_multi: "Multijogador",
            worlds_empty: "Ainda não há mundos guardados. Joga uma instância e o seu mundo aparecerá aqui.",
            instances_title: "INSTALAÇÕES",
            instances_intro: "O executável de cada instância, com a pasta onde está.",
            instance_missing: "Não instalada",
            delete: "Apagar",
            delete_sure: "De certeza?",
            cancel: "Cancelar",
            deleted: "Mundo apagado.",
            version_label: "Versão do Launcher",
            language_label: "IDIOMA",
            folder: "Abrir pasta",
            tab_news: "Novidades",
            n1_title: "O Rustium já está disponível!",
            n1_short: "O launcher e a primeira versão de Minecraft já funcionam, sem conta e sem descarregar nada da Mojang.",
            n1_date: "16 nov 2026",
            n1_body: "O Rustium já chegou. Abre o launcher, escolhe o idioma e joga a primeira versão de Minecraft sem criar conta. Usa os gráficos da tua própria cópia do jogo e, se não encontrar nenhum, desenha os seus.",
            n2_title: "A primeira versão do Minecraft já está no Rustium!",
            n2_short: "A primeira versão de Minecraft já se pode jogar no Rustium, com a mesma sensação do original e muitos mais fotogramas por segundo.",
            n2_date: "16 nov 2026",
            n2_body: "A primeira versão de Minecraft já está no Rustium. Joga-se como o original: podes voltar ao início com R, construir muros e corredores, cair no vazio e ver os fotogramas por segundo com F3.",
            update_available: "Há uma versão nova: {version}",
            update_now: "Atualizar para {version}",
            update_downloading: "A transferir... {pct}%",
            update_ready: "Pronto. A abrir o instalador...",
            update_page: "Página do release",
            upd_no_installer: "O lançamento não traz instalador.",
            upd_no_folder: "Não encontro uma pasta para guardar a atualização.",
            upd_cannot_create: "Não foi possível criar {path}: {err}",
            upd_https_only: "O instalador não é servido por https.",
            upd_no_digest: "O lançamento não publica o SHA-256 do instalador.",
            upd_too_big: "O instalador declara {size}, acima do limite de {limit}.",
            upd_download_failed: "A transferência falhou: {err}",
            upd_cannot_write: "Não foi possível escrever {path}: {err}",
            upd_interrupted: "A transferência foi interrompida: {err}",
            upd_over_cap: "O instalador é maior do que os {size} que declara.",
            upd_sha_mismatch: "O instalador não corresponde ao SHA-256 publicado (esperado {expected}, obtido {got}).",
            see_more: "Ver mais",
            see_less: "Ver menos",
            measure_fps: "Medir FPS",
            bench_running: "A medir... {step}/{total}",
            bench_java_wait: "A medir Java...",
            bench_missing: "Não encontro o executável de {version} ({name}). Instala essa build ou escolhe outra no seletor.",
            bench_locked: "Esta build não tem contador de FPS para medir. Escolhe outra; a rd-132211 funciona.",
        },
        Lang::Fr => UiTexts {
            sidebar_instances: "Instances",
            play_setup: "INSTALLATION",
            instance_ready: "Prêt",
            instance_replacement: "Texture de remplacement",
            instance_new: "Nouvelle instance",
            instance_new_title: "Créer une nouvelle installation",
            instance_version: "VERSION",
            instance_game_dir: "DOSSIER DU JEU",
            instance_resolution: "RÉSOLUTION",
            instance_dir_hint: "Vide = {path}",
            instance_resolution_hint: "auto = taille d'origine de la version",
            browse: "Parcourir...",
            instance_extras: "PLUS D'OPTIONS",
            instance_create: "Créer l'instance",
            instance_copy_suffix: "copie",
            instance_options: "Options de l'instance",
            instance_name: "NOM",
            extra_coords: "Coordonnées avec F3",
            extra_shots: "Captures avec F2",
            extra_fullscreen: "Plein écran avec F11",
            extra_grepeat: "Répétition de G",
            extra_alt_mobs: "Mobs avec une autre peau",
            instance_duplicate: "Dupliquer",
            instance_delete: "Supprimer l'instance",
            instance_delete_hint: "Le dossier du monde reste sur le disque.",
            close: "Fermer",
            tab_worlds: "Mondes",
            tab_shots: "Captures",
tab_logs: "Journal",
tab_settings: "Paramètres",
shortcuts: "RACCOURCIS",
            shots_title: "Tes captures",
            shots_intro: "Toutes les captures prises avec F2 dans Rustium apparaissent ici, quelle que soit l'instance.",
            shots_none: "Pas encore de capture. Appuie sur F2 en jouant.",
            shots_open: "Ouvrir",
            online_players_one: "{n} joue à Rustium en ce moment",
            online_players_many: "{n} jouent à Rustium en ce moment",
            instance_version_hint: "Changer de version garde le monde de cette instance.",
            worlds_title: "Vos mondes",
            worlds_intro: "Les mondes sont groupés par instance, avec sa version de Minecraft. Joue, ouvre le dossier ou supprime chaque monde depuis sa carte.",
            world_none: "Pas encore de monde enregistré",
            world_word: "Monde",
            worlds_solo: "Solo",
            worlds_multi: "Multijoueur",
            worlds_empty: "Pas encore de monde enregistré. Joue une instance et son monde apparaîtra ici.",
            instances_title: "INSTALLATIONS",
            instances_intro: "L'exécutable de chaque instance, avec le dossier où il se trouve.",
            instance_missing: "Non installée",
            delete: "Supprimer",
            delete_sure: "Sûr ?",
            cancel: "Annuler",
            deleted: "Monde supprimé.",
            version_label: "Version du launcher",
            language_label: "LANGUE",
            folder: "Ouvrir le dossier",
            tab_news: "Nouveautés",
            n1_title: "Rustium est maintenant disponible !",
            n1_short: "Le launcher et la première version de Minecraft fonctionnent, sans compte et sans rien télécharger de Mojang.",
            n1_date: "16 nov. 2026",
            n1_body: "Rustium est là. Ouvre le launcher, choisis une langue et joue à la première version de Minecraft sans créer de compte. Il utilise les graphismes de ta propre copie du jeu et, s'il n'en trouve aucun, dessine les siens.",
            n2_title: "La première version de Minecraft est dans Rustium !",
            n2_short: "La première version de Minecraft est maintenant jouable dans Rustium, avec les mêmes sensations que l'original et beaucoup plus d'images par seconde.",
            n2_date: "16 nov. 2026",
            n2_body: "La première version de Minecraft est maintenant dans Rustium. Elle se joue comme l'original : appuie sur R pour revenir au départ, construis des murs et des couloirs, tombe dans le vide et appuie sur F3 pour voir les images par seconde.",
            update_available: "Une nouvelle version est disponible : {version}",
            update_now: "Mettre à jour vers {version}",
            update_downloading: "Téléchargement... {pct}%",
            update_ready: "Prêt. Ouverture de l'installateur...",
            update_page: "Page de la version",
            upd_no_installer: "La version ne fournit pas d'installateur.",
            upd_no_folder: "Impossible de trouver un dossier pour l'actualisation.",
            upd_cannot_create: "Impossible de créer {path} : {err}",
            upd_https_only: "L'installateur n'est pas servi en https.",
            upd_no_digest: "La version ne publie pas le SHA-256 de l'installateur.",
            upd_too_big: "L'installateur annonce {size}, au-delà de la limite de {limit}.",
            upd_download_failed: "Le téléchargement a échoué : {err}",
            upd_cannot_write: "Impossible d'écrire {path} : {err}",
            upd_interrupted: "Téléchargement interrompu : {err}",
            upd_over_cap: "L'installateur est plus gros que les {size} annoncés.",
            upd_sha_mismatch: "L'installateur ne correspond pas au SHA-256 publié (attendu {expected}, obtenu {got}).",
            see_more: "Voir plus",
            see_less: "Voir moins",
            measure_fps: "Mesurer les FPS",
            bench_running: "Mesure... {step}/{total}",
            bench_java_wait: "Mesure de Java...",
            bench_missing: "Impossible de trouver l'exécutable de {version} ({name}). Installe cette build ou choisis-en une autre dans le sélecteur.",
            bench_locked: "Cette build n'a pas de compteur FPS à mesurer. Choisis-en une autre ; rd-132211 fonctionne.",
        },
        Lang::De => UiTexts {
            sidebar_instances: "Instanzen",
            play_setup: "INSTALLATION",
            instance_ready: "Bereit",
            instance_replacement: "Ersatztextur",
            instance_new: "Neue Instanz",
            instance_new_title: "Neue Installation erstellen",
            instance_version: "VERSION",
            instance_game_dir: "SPIELVERZEICHNIS",
            instance_resolution: "AUFLÖSUNG",
            instance_dir_hint: "Leer = {path}",
            instance_resolution_hint: "auto = ursprüngliche Fenstergröße",
            browse: "Durchsuchen...",
            instance_extras: "WEITERE OPTIONEN",
            instance_create: "Instanz erstellen",
            instance_copy_suffix: "Kopie",
            instance_options: "Instanzoptionen",
            instance_name: "NAME",
            extra_coords: "Koordinaten mit F3",
            extra_shots: "Screenshots mit F2",
            extra_fullscreen: "Vollbild mit F11",
            extra_grepeat: "G-Wiederholung",
            extra_alt_mobs: "Mobs mit anderer Haut",
            instance_duplicate: "Duplizieren",
            instance_delete: "Instanz löschen",
            instance_delete_hint: "Der Weltordner bleibt auf der Festplatte.",
            close: "Schließen",
            tab_worlds: "Welten",
            tab_shots: "Screenshots",
tab_logs: "Protokoll",
tab_settings: "Einstellungen",
shortcuts: "VERKNÜPFUNGEN",
            shots_title: "Deine Screenshots",
            shots_intro: "Hier erscheinen alle Aufnahmen, die du in Rustium mit F2 machst, aus jeder Instanz.",
            shots_none: "Noch keine Aufnahmen. Drücke beim Spielen F2.",
            shots_open: "Öffnen",
            online_players_one: "{n} spielt gerade Rustium",
            online_players_many: "{n} spielen gerade Rustium",
            instance_version_hint: "Beim Versionswechsel bleibt die Welt der Instanz erhalten.",
            worlds_title: "Deine Welten",
            worlds_intro: "Die Welten sind nach Instanz gruppiert, mit ihrer Minecraft-Version. Spiele, öffne den Ordner oder lösche jede Welt direkt auf ihrer Karte.",
            world_none: "Noch keine Welt gespeichert",
            world_word: "Welt",
            worlds_solo: "Einzelspieler",
            worlds_multi: "Mehrspieler",
            worlds_empty: "Noch keine Welten gespeichert. Spiele eine Instanz und ihre Welt erscheint hier.",
            instances_title: "INSTALLATIONEN",
            instances_intro: "Die ausführbare Datei jeder Instanz und der Ordner, in dem sie liegt.",
            instance_missing: "Nicht installiert",
            delete: "Löschen",
            delete_sure: "Sicher?",
            cancel: "Abbrechen",
            deleted: "Welt gelöscht.",
            version_label: "Launcher-Version",
            language_label: "SPRACHE",
            folder: "Ordner öffnen",
            tab_news: "Neuigkeiten",
            n1_title: "Rustium ist jetzt verfügbar!",
            n1_short: "Der Launcher und die erste Minecraft-Version funktionieren, ohne Konto und ohne Download von Mojang.",
            n1_date: "16. Nov. 2026",
            n1_body: "Rustium ist da. Öffne den Launcher, wähle eine Sprache und spiele die erste Minecraft-Version, ohne ein Konto zu erstellen. Er nutzt die Grafik deiner eigenen Spielkopie und zeichnet eigene, wenn er keine findet.",
            n2_title: "Die erste Minecraft-Version ist jetzt in Rustium!",
            n2_short: "Die erste Minecraft-Version ist jetzt in Rustium spielbar, mit demselben Gefühl wie das Original und viel mehr Bildern pro Sekunde.",
            n2_date: "16. Nov. 2026",
            n2_body: "Die erste Minecraft-Version ist jetzt in Rustium. Sie spielt sich wie das Original: Mit R kehrst du zum Start zurück, du baust Wände und Gänge, fällst ins Leere und siehst mit F3 die Bilder pro Sekunde.",
            update_available: "Version {version} ist verfügbar",
            update_now: "Auf {version} aktualisieren",
            update_downloading: "Wird geladen... {pct}%",
            update_ready: "Bereit. Installer wird geöffnet...",
            update_page: "Release-Seite",
            upd_no_installer: "Die Version enthält keinen Installer.",
            upd_no_folder: "Kein Ordner für die Aktualisierung gefunden.",
            upd_cannot_create: "Konnte {path} nicht anlegen: {err}",
            upd_https_only: "Der Installer wird nicht über https ausgeliefert.",
            upd_no_digest: "Die Version veröffentlicht keinen SHA-256 für den Installer.",
            upd_too_big: "Der Installer nennt {size}, über der Grenze von {limit}.",
            upd_download_failed: "Der Download ist fehlgeschlagen: {err}",
            upd_cannot_write: "Konnte {path} nicht schreiben: {err}",
            upd_interrupted: "Der Download wurde unterbrochen: {err}",
            upd_over_cap: "Der Installer ist größer als die {size}, die er nennt.",
            upd_sha_mismatch: "Der Installer passt nicht zum veröffentlichten SHA-256 (erwartet {expected}, erhalten {got}).",
            see_more: "Mehr anzeigen",
            see_less: "Weniger anzeigen",
            measure_fps: "FPS messen",
            bench_running: "Messung... {step}/{total}",
            bench_java_wait: "Java wird gemessen...",
            bench_missing: "Die ausführbare Datei von {version} ({name}) fehlt. Installiere diesen Build oder wähle einen anderen im Selektor.",
            bench_locked: "Dieser Build hat keinen FPS-Zähler zum Messen. Wähle einen anderen; rd-132211 funktioniert.",
        },
    }
}

// --------------------------------------------------------------------- log

/// Carpeta del registro: `datos/logs`. Ahi va un unico archivo que rota a 1 MB.
fn log_dir() -> Option<PathBuf> {
    Some(data_dir()?.join("logs"))
}

fn log_path() -> Option<PathBuf> {
    Some(log_dir()?.join("rustium.log"))
}

/// Fecha y hora local en formato `AAAA-MM-DD HH:MM:SS`.
fn hora_log() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let dias = secs.div_euclid(86400);
    let resto = secs.rem_euclid(86400);
    let (h, m, s) = (resto / 3600, (resto % 3600) / 60, resto % 60);
    let z = dias + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y0 = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mes <= 2 { y0 + 1 } else { y0 };
    format!("{y:04}-{mes:02}-{d:02} {h:02}:{m:02}:{s:02}")
}

/// Escribe una linea en `logs/rustium.log`. Si pasa de 1 MB se guarda como
/// `rustium.log.1` y se empieza otro. Nunca corta la accion que lo llama.
fn log_escribir(nivel: &str, origen: &str, msg: &str) {
    let Some(p) = log_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(m) = std::fs::metadata(&p) {
        if m.len() > 1024 * 1024 {
            let viejo = p.with_extension("log.1");
            let _ = std::fs::remove_file(&viejo);
            let _ = std::fs::rename(&p, &viejo);
        }
    }
    let linea = format!("{} {} [{}] {}\n", hora_log(), nivel, origen, msg.trim_end());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        use std::io::Write;
        let _ = f.write_all(linea.as_bytes());
    }
}

fn log_info(origen: &str, msg: &str) {
    log_escribir("INFO", origen, msg);
}

fn log_aviso(origen: &str, msg: &str) {
    log_escribir("AVISO", origen, msg);
}

fn log_error(origen: &str, msg: &str) {
    log_escribir("ERROR", origen, msg);
}

// ------------------------------------------------------------------- settings

/// La carpeta de datos del launcher. En Windows es `%APPDATA%\Rustium`, donde
/// siempre ha estado (mundos, `instances.txt`, `config.txt`); en Linux
/// `$XDG_DATA_HOME/Rustium` o `~/.local/share/Rustium`; en macOS
/// `~/Library/Application Support/Rustium`. Una sola funcion para que las
/// carpetas se muevan juntas. `RUSTIUM_DATA` la cambia (pruebas y portables).
fn data_dir() -> Option<PathBuf> {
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

fn config_path() -> Option<PathBuf> {
    Some(data_dir()?.join("config.txt"))
}

/// Lee una clave `clave=valor` de config.txt.
fn config_valor(clave: &str) -> Option<String> {
    let txt = std::fs::read_to_string(config_path()?).ok()?;
    let pref = format!("{clave}=");
    txt.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix(&pref).map(|v| v.trim().to_string()))
}

/// Guarda una clave en config.txt sin tocar las demas.
fn guardar_clave_config(clave: &str, valor: &str) {
    let Some(p) = config_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let previo = std::fs::read_to_string(&p).unwrap_or_default();
    let mut lineas: Vec<String> = previo.lines().map(str::to_string).collect();
    lineas.retain(|l| l.trim_start().split('=').next().unwrap_or("") != clave);
    lineas.push(format!("{clave}={valor}"));
    escribir_atomico(&p, &(lineas.join("\n") + "\n"));
}

/// Cinco clics en el logo abren el panel, pero solo a un ritmo de uno por
/// segundo. Los clics demasiado rápidos no cuentan; una pausa de más de 1,5 s
/// reinicia la cuenta.
fn acceso_logo_clic(
    clics: u8,
    previo: Option<std::time::Instant>,
    ahora: std::time::Instant,
) -> (u8, Option<std::time::Instant>) {
    const MIN: std::time::Duration = std::time::Duration::from_secs(1);
    const MAX: std::time::Duration = std::time::Duration::from_millis(1500);
    match previo {
        None => (1, Some(ahora)),
        Some(t) => {
            let pausa = ahora.saturating_duration_since(t);
            if pausa < MIN {
                (clics, previo)
            } else if pausa <= MAX {
                (clics.saturating_add(1), Some(ahora))
            } else {
                (1, Some(ahora))
            }
        }
    }
}

fn saved_lang() -> Option<Lang> {
    let txt = std::fs::read_to_string(config_path()?).ok()?;
    for line in txt.lines() {
        let line = line.trim();
        if let Some(v) = line.strip_prefix("lang=") {
            return Lang::from_code(v);
        }
    }
    None
}

/// The build chosen last time, so the picker survives a restart.
fn saved_game() -> Option<GameVersion> {
    let txt = std::fs::read_to_string(config_path()?).ok()?;
    txt.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("game="))
        .and_then(GameVersion::from_id)
}

/// The instance chosen last time.
fn saved_instance() -> Option<String> {
    let txt = std::fs::read_to_string(config_path()?).ok()?;
    txt.lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("inst="))
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Normaliza el modo de red guardado en config.txt: vacio = un jugador,
/// `host` = crear servidor, `join` = unirse.
fn red_modo_valido(v: &str) -> String {
    match v.trim().to_ascii_lowercase().as_str() {
        "host" | "anfitrion" => "host".to_string(),
        "join" | "cliente" => "join".to_string(),
        _ => String::new(),
    }
}

fn limpiar_valor_config(v: &str) -> String {
    v.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Puerto TCP/UDP por defecto del multijugador (el mismo que `red.rs`).
const PUERTO_RED: u16 = 45731;

/// Destino de red escrito en la pestana Servidor: host o IP y puerto.
#[derive(Clone, Debug, PartialEq)]
struct DestinoRed {
    host: String,
    puerto: u16,
}

impl DestinoRed {
    fn direccion(&self) -> String {
        format!("{}:{}", self.host, self.puerto)
    }
}

/// Lee la IP/host y el puerto de la pestana Servidor. Admite `host:puerto`
/// en el campo de la IP si el puerto va vacio. Sin puerto se usa el del juego
/// (45731). Devuelve `Err("host")` o `Err("puerto")` si el valor no vale.
fn parse_destino(host: &str, puerto: &str) -> Result<DestinoRed, &'static str> {
    let mut host = limpiar_valor_config(host);
    let mut puerto = limpiar_valor_config(puerto);
    if puerto.is_empty() {
        let partir = host.rsplit_once(':').and_then(|(h, p)| {
            if !h.is_empty() && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) {
                Some((h.trim().to_string(), p.to_string()))
            } else {
                None
            }
        });
        if let Some((h, p)) = partir {
            host = h;
            puerto = p;
        }
    }
    if host.is_empty()
        || host.len() > 253
        || host.starts_with('.')
        || host.starts_with('-')
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("host");
    }
    let puerto = if puerto.is_empty() {
        PUERTO_RED
    } else {
        puerto
            .parse::<u16>()
            .ok()
            .filter(|p| *p >= 1)
            .ok_or("puerto")?
    };
    Ok(DestinoRed { host, puerto })
}

/// Lee `red=`, `red_ip=`, `red_puerto=` y `red_nombre=` de config.txt.
fn parse_red(txt: &str) -> (String, String, String, String) {
    let mut modo = String::new();
    let mut ip = String::new();
    let mut puerto = String::new();
    let mut nombre = String::new();
    for linea in txt.lines() {
        let linea = linea.trim();
        if let Some(v) = linea.strip_prefix("red=") {
            modo = red_modo_valido(v);
        } else if let Some(v) = linea.strip_prefix("red_ip=") {
            ip = limpiar_valor_config(v);
        } else if let Some(v) = linea.strip_prefix("red_puerto=") {
            puerto = limpiar_valor_config(v);
        } else if let Some(v) = linea.strip_prefix("red_nombre=") {
            nombre = limpiar_valor_config(v);
        }
    }
    // Config vieja con `red_ip=host:puerto`: se separa el puerto.
    if puerto.is_empty() && ip.contains(':') {
        let partir = ip.rsplit_once(':').and_then(|(h, p)| {
            if !h.is_empty() && p.parse::<u16>().ok().is_some_and(|p| p >= 1) {
                Some((h.trim().to_string(), p.to_string()))
            } else {
                None
            }
        });
        if let Some((h, p)) = partir {
            ip = h;
            puerto = p;
        }
    }
    (modo, ip, puerto, nombre)
}

fn saved_red() -> (String, String, String, String) {
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_red(&t))
        .unwrap_or_default()
}

/// Nuevo contenido de config.txt con la configuracion de red, conservando
/// todas las demas claves. Si IP y puerto forman un destino valido se guardan
/// normalizados (`host` y `puerto` por separado).
fn red_a_texto(previo: &str, modo: &str, ip: &str, puerto: &str, nombre: &str) -> String {
    let mut lineas: Vec<String> = previo.lines().map(str::to_string).collect();
    lineas.retain(|linea| {
        let clave = linea.trim_start().split('=').next().unwrap_or("");
        clave != "red" && clave != "red_ip" && clave != "red_puerto" && clave != "red_nombre"
    });
    let modo = red_modo_valido(modo);
    let (ip, puerto) = match parse_destino(ip, puerto) {
        Ok(d) => (d.host, d.puerto.to_string()),
        Err(_) => (limpiar_valor_config(ip), limpiar_valor_config(puerto)),
    };
    let nombre = limpiar_valor_config(nombre);
    lineas.push(format!("red={modo}"));
    lineas.push(format!("red_ip={ip}"));
    lineas.push(format!("red_puerto={puerto}"));
    lineas.push(format!("red_nombre={nombre}"));
    lineas.join("\n") + "\n"
}

fn guardar_red(modo: &str, ip: &str, puerto: &str, nombre: &str) {
    let Some(p) = config_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let previo = std::fs::read_to_string(&p).unwrap_or_default();
    let texto = red_a_texto(&previo, modo, ip, puerto, nombre);
    if texto != previo {
        escribir_atomico(&p, &texto);
    }
}

/// Un servidor guardado en `servers.txt`.
#[derive(Clone, Debug, PartialEq)]
struct ServidorGuardado {
    nombre: String,
    host: String,
    puerto: u16,
}

fn servers_path() -> Option<PathBuf> {
    Some(data_dir()?.join("servers.txt"))
}

/// Lee `servers.txt`: una linea `nombre|host|puerto` por servidor. Las lineas
/// rotas se saltan y los destinos repetidos se quedan una sola vez.
fn parse_servers(txt: &str) -> Vec<ServidorGuardado> {
    let mut out: Vec<ServidorGuardado> = Vec::new();
    for linea in txt.lines() {
        let mut it = linea.splitn(3, '|');
        let (Some(nombre), Some(host), Some(puerto)) = (it.next(), it.next(), it.next()) else {
            continue;
        };
        let Ok(d) = parse_destino(host, puerto) else {
            continue;
        };
        if out
            .iter()
            .any(|s| s.host.eq_ignore_ascii_case(&d.host) && s.puerto == d.puerto)
        {
            continue;
        }
        let nombre = limpiar_valor_config(nombre);
        let nombre = if nombre.is_empty() {
            d.direccion()
        } else {
            nombre
        };
        out.push(ServidorGuardado {
            nombre,
            host: d.host,
            puerto: d.puerto,
        });
    }
    out
}

fn servers_a_texto(srvs: &[ServidorGuardado]) -> String {
    let mut out = String::new();
    for s in srvs {
        let nombre: String = s
            .nombre
            .chars()
            .map(|c| {
                if c == '|' || c == '\n' || c == '\r' {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        out.push_str(format!("{}|{}|{}\n", nombre.trim(), s.host, s.puerto).as_str());
    }
    out
}

fn cargar_servers() -> Vec<ServidorGuardado> {
    servers_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_servers(&t))
        .unwrap_or_default()
}

fn guardar_servers(srvs: &[ServidorGuardado]) {
    let Some(p) = servers_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let texto = servers_a_texto(srvs);
    let previo = std::fs::read_to_string(&p).unwrap_or_default();
    if texto != previo {
        escribir_atomico(&p, &texto);
    }
}

// ------------------------------------------------------ archivos .rustium

/// Identificador unico del archivo del evento. Solo el .rustium que lo lleva
/// activa la version especial; cualquier otro .rustium es un archivo normal.
const EVENTO_RUSTIUM_ID: &str = "rustium-evento-030s-classic-7f3a9c";
const EVENTO_NOMBRE: &str = "Evento 0.30s Classic";
const EVENTO_ETIQUETA: &str = "Versión Exclusiva";
const EVENTO_DURACION: std::time::Duration = std::time::Duration::from_secs(90 * 60);
/// Segundos que dura la intro del evento.
const INTRO_EVENTO: f32 = 3.1;
const EXE_EVENTO: &str = "rustium_evento.exe";
/// Id fijo de la instancia que deja el .rustium del evento en la lista.
const EVENTO_INSTANCIA_ID: &str = "evento-0.30s-classic";

/// Modo evento activo en este momento (tema dorado y version exclusiva).
static MODO_EVENTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn modo_evento() -> bool {
    MODO_EVENTO.load(std::sync::atomic::Ordering::Relaxed)
}

fn poner_modo_evento(v: bool) {
    MODO_EVENTO.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// El evento exclusivo trae dentro su propio ejecutable de Windows
/// (`rustium_evento.exe`). Fuera de Windows no se activa, no se instala y no
/// se muestra su instancia.
fn evento_disponible() -> bool {
    cfg!(windows)
}

/// Limites de un `.rustium` autocontenido (ZIP): archivo, manifiesto y exe.
const MAX_RUSTIUM_BYTES: u64 = 96 * 1024 * 1024;
const MAX_RUSTIUM_MANIFIESTO: u64 = 64 * 1024;
const MAX_EXE_EVENTO: u64 = 64 * 1024 * 1024;

/// Contenido de un archivo .rustium: modo de servidor, IP/host y puerto.
/// El nombre y la skin no viajan aqui: los pone el jugador en el launcher.
/// En un ZIP autocontenido el manifiesto puede declarar `game`, `exe` y traer
/// los bytes del ejecutable exclusivo del evento.
#[derive(Clone, Default, PartialEq)]
struct ArchivoRustium {
    modo: String,
    ip: String,
    puerto: String,
    evento: String,
    game: String,
    exe: String,
    exe_bytes: Option<Vec<u8>>,
}

impl std::fmt::Debug for ArchivoRustium {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchivoRustium")
            .field("modo", &self.modo)
            .field("ip", &self.ip)
            .field("puerto", &self.puerto)
            .field("evento", &self.evento)
            .field("game", &self.game)
            .field("exe", &self.exe)
            .field("exe_bytes", &self.exe_bytes.as_ref().map(|b| b.len()))
            .finish()
    }
}

impl ArchivoRustium {
    fn es_evento(&self) -> bool {
        self.evento == EVENTO_RUSTIUM_ID
    }
}

fn modo_rustium(v: &str) -> String {
    match v.trim().to_ascii_lowercase().as_str() {
        "host" | "anfitrion" | "anfitrión" | "crear" | "servidor" => "host".to_string(),
        "join" | "unirse" | "cliente" | "conectar" | "entrar" => "join".to_string(),
        _ => String::new(),
    }
}

fn limpiar_rustium(v: &str) -> String {
    let v = v.trim().trim_end_matches(',').trim();
    v.trim_matches('"').trim_matches('\'').trim().to_string()
}

fn par_rustium(r: &mut ArchivoRustium, clave: &str, valor: &str) {
    let clave = limpiar_rustium(clave).to_ascii_lowercase();
    let valor = limpiar_rustium(valor);
    match clave.as_str() {
        "modo" | "mode" | "red" => r.modo = modo_rustium(&valor),
        "ip" | "host" | "servidor" | "direccion" | "dirección" | "address" => r.ip = valor,
        "puerto" | "port" => r.puerto = valor,
        "evento" | "event" | "evento_id" | "event_id" | "id" => r.evento = valor,
        "game" | "juego" | "version" | "versión" | "build" => r.game = valor,
        "exe" | "ejecutable" => r.exe = valor,
        _ => {}
    }
}

/// Lee un .rustium. Admite lineas `clave=valor` o JSON plano (`"clave": "valor"`),
/// con `#` o `//` para comentarios. Si hay IP y no hay modo, se entiende `join`.
fn parse_rustium(txt: &str) -> ArchivoRustium {
    let mut r = ArchivoRustium::default();
    for linea in txt.lines() {
        let mut l = linea.trim().trim_start_matches('\u{feff}');
        if l.is_empty() || l.starts_with('#') || l.starts_with("//") {
            continue;
        }
        l = l.trim_end_matches(',').trim();
        // Objeto JSON en una sola linea: `{"modo": "join", "ip": "..."}`.
        if l.starts_with('{') && l.ends_with('}') {
            let dentro = &l[1..l.len() - 1];
            for par in dentro.split(',') {
                if let Some((k, v)) = par.split_once(':') {
                    par_rustium(&mut r, k, v);
                }
            }
            continue;
        }
        l = l.trim_start_matches('{').trim();
        l = l.trim_end_matches('}').trim();
        let par = l.split_once('=').or_else(|| l.split_once(':'));
        if let Some((k, v)) = par {
            par_rustium(&mut r, k, v);
        }
    }
    if r.modo.is_empty() && !r.ip.is_empty() {
        r.modo = "join".to_string();
    }
    // `host:puerto` en el campo de la IP se separa si no hay puerto aparte.
    if r.puerto.is_empty() && r.ip.contains(':') {
        if let Ok(d) = parse_destino(&r.ip, "") {
            r.ip = d.host;
            r.puerto = d.puerto.to_string();
        }
    }
    r
}

/// Lee una entrada ZIP con tope real de bytes, sin fiarse del tamano declarado.
fn leer_entrada_zip(
    archivo: &mut zip::ZipArchive<Cursor<Vec<u8>>>,
    nombre: &str,
    max: u64,
) -> Option<Vec<u8>> {
    let entrada = archivo.by_name(nombre).ok()?;
    if entrada.size() > max {
        return None;
    }
    let mut out = Vec::new();
    let mut toma = entrada.take(max + 1);
    toma.read_to_end(&mut out).ok()?;
    if out.len() as u64 > max {
        return None;
    }
    Some(out)
}

/// Cabecera PE minima: firma MZ y tabla PE en el desplazamiento de `e_lfanew`.
fn es_pe_valido(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 || !bytes.starts_with(b"MZ") {
        return false;
    }
    let off = u32::from_le_bytes([bytes[0x3C], bytes[0x3D], bytes[0x3E], bytes[0x3F]]) as usize;
    let Some(fin) = off.checked_add(4) else {
        return false;
    };
    fin <= bytes.len() && &bytes[off..fin] == b"PE\0\0"
}

/// Nombre seguro para el ejecutable embebido: solo el fijo, sin rutas.
fn exe_evento_seguro(nombre: &str) -> bool {
    !nombre.is_empty()
        && !nombre.contains('/')
        && !nombre.contains('\\')
        && !nombre.contains("..")
        && !nombre.contains(':')
        && !nombre.chars().any(|c| c.is_control())
        && nombre.eq_ignore_ascii_case(EXE_EVENTO)
}

/// Lee un `.rustium` del disco. Si es un ZIP autocontenido lee su manifiesto
/// `rustium.txt` y valida el ejecutable embebido; si es texto plano, lo
/// interpreta como siempre. Cualquier otra extension se ignora.
fn leer_rustium(path: &Path) -> Option<ArchivoRustium> {
    let es = path
        .extension()
        .map_or(false, |e| e.eq_ignore_ascii_case("rustium"));
    if !es {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_RUSTIUM_BYTES {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    if data.len() as u64 > MAX_RUSTIUM_BYTES {
        return None;
    }
    if !data.starts_with(b"PK") {
        let txt = String::from_utf8(data).ok()?;
        let a = parse_rustium(&txt);
        // Un texto sin ningun campo conocido tampoco es un .rustium valido.
        if a.modo.is_empty() && a.ip.is_empty() && a.evento.is_empty() && a.game.is_empty() {
            return None;
        }
        return Some(a);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    let manifiesto = leer_entrada_zip(&mut zip, "rustium.txt", MAX_RUSTIUM_MANIFIESTO)?;
    let texto = String::from_utf8(manifiesto).ok()?;
    let mut a = parse_rustium(&texto);
    // Un manifiesto vacio o sin ningun campo conocido no es un .rustium valido.
    if a.modo.is_empty() && a.ip.is_empty() && a.evento.is_empty() && a.game.is_empty() {
        return None;
    }
    if !a.exe.is_empty() {
        if !exe_evento_seguro(&a.exe) {
            return None;
        }
        let bytes = leer_entrada_zip(&mut zip, EXE_EVENTO, MAX_EXE_EVENTO)?;
        if !es_pe_valido(&bytes) {
            return None;
        }
        a.exe = EXE_EVENTO.to_string();
        a.exe_bytes = Some(bytes);
    }
    Some(a)
}

/// Etiqueta visible de una instancia: la del evento lleva su marca dorada en
/// vez del id normal de la build.
fn version_instancia_de(game: GameVersion, evento: bool) -> String {
    if evento && game == GameVersion::C0030S {
        format!("{} · {}", game.id(), EVENTO_ETIQUETA)
    } else {
        version_display(game)
    }
}

fn version_instancia(inst: &Instance) -> String {
    version_instancia_de(inst.game, inst.evento)
}

fn instancia_evento_nueva(id: String) -> Instance {
    Instance {
        id,
        name: EVENTO_NOMBRE.to_string(),
        game: GameVersion::C0030S,
        coords: true,
        shots: true,
        fullscreen: true,
        g_repeat: false,
        alt_mobs: false,
        dir: None,
        width: 0,
        height: 0,
        skin: None,
        evento: true,
    }
}

/// Crea, o reutiliza si ya existe, la instancia fija del evento y devuelve su
/// indice. Asi abrir el .rustium varias veces no llena la lista de copias.
fn asegurar_instancia_evento(instances: &mut Vec<Instance>) -> usize {
    if let Some(i) = instances.iter().position(|x| x.evento) {
        instances[i].game = GameVersion::C0030S;
        return i;
    }
    let mut id = EVENTO_INSTANCIA_ID.to_string();
    let mut n = 2;
    while instances.iter().any(|x| x.id == id) {
        id = format!("{EVENTO_INSTANCIA_ID}-{n}");
        n += 1;
    }
    instances.push(instancia_evento_nueva(id));
    instances.len() - 1
}

/// Sitios donde puede estar `rustium_evento.exe`: ya instalado en la carpeta
/// de datos, junto al launcher, o en el repo cuando se ejecuta en desarrollo.
fn candidatos_exe_evento() -> Vec<PathBuf> {
    let mut ev = Vec::new();
    if let Some(d) = data_dir() {
        ev.push(d.join(EXE_EVENTO));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            ev.push(d.join(EXE_EVENTO));
            if let Some(root) = d.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                ev.push(
                    root.join("target")
                        .join("x86_64-pc-windows-gnu")
                        .join("pequeno")
                        .join(EXE_EVENTO),
                );
                ev.push(
                    root.join("target")
                        .join("x86_64-pc-windows-gnu")
                        .join("release")
                        .join(EXE_EVENTO),
                );
                ev.push(root.join("target").join("release").join(EXE_EVENTO));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        ev.push(cwd.join(EXE_EVENTO));
        ev.push(cwd.join("target").join("release").join(EXE_EVENTO));
        ev.push(
            cwd.join("target")
                .join("x86_64-pc-windows-gnu")
                .join("pequeno")
                .join(EXE_EVENTO),
        );
        ev.push(
            cwd.join("target")
                .join("x86_64-pc-windows-gnu")
                .join("release")
                .join(EXE_EVENTO),
        );
        ev.push(cwd.join("dist").join(EXE_EVENTO));
    }
    if let Some(p) = std::env::var_os("RUSTIUM_EVENTO_EXE") {
        if !p.is_empty() {
            ev.push(PathBuf::from(p));
        }
    }
    ev
}

/// Ejecutable de la version exclusiva del evento, si esta al alcance.
fn exe_evento() -> Option<PathBuf> {
    candidatos_exe_evento().into_iter().find(|p| p.is_file())
}

fn exe_mas_nuevo(destino: &Path, fuente: &Path) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::metadata(destino), std::fs::metadata(fuente)) else {
        return false;
    };
    if a.len() != b.len() {
        return false;
    }
    match (a.modified().ok(), b.modified().ok()) {
        (Some(ma), Some(mb)) => ma >= mb,
        _ => true,
    }
}

/// Escribe `bytes` en `destino` salvo que ya tenga exactamente ese contenido.
/// Devuelve si hubo escritura. Usa `.tmp` y rename para no dejar el
/// ejecutable a medias si se corta la copia.
fn escribir_exe_evento(destino: &Path, bytes: &[u8]) -> R<bool> {
    if std::fs::read(destino).ok().as_deref() == Some(bytes) {
        return Ok(false);
    }
    if let Some(dir) = destino.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    }
    let tmp = destino.with_extension("tmp");
    std::fs::write(&tmp, bytes)
        .map_err(|e| format!("no se pudo escribir {EXE_EVENTO}: {e}"))?;
    if std::fs::rename(&tmp, destino).is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(destino, bytes)
            .map_err(|e| format!("no se pudo instalar {EXE_EVENTO}: {e}"))?;
    }
    Ok(true)
}

/// Instala la version especial en la carpeta de datos del launcher. Si el
/// `.rustium` trae un `rustium_evento.exe` valido incrustado, usa esos bytes;
/// si no, copia el ejecutable que este al alcance. Devuelve la ruta final; si
/// ya estaba identico no lo reescribe.
fn instalar_version_evento(archivo: Option<&ArchivoRustium>) -> R<PathBuf> {
    let destino = data_dir()
        .map(|d| d.join(EXE_EVENTO))
        .or_else(|| {
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|d| d.join(EXE_EVENTO))
        })
        .ok_or_else(|| format!("no hay carpeta para instalar {EXE_EVENTO}"))?;
    if let Some(dir) = destino.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("no se pudo crear {}: {e}", dir.display()))?;
    }
    if let Some(bytes) = archivo
        .and_then(|a| a.exe_bytes.as_deref())
        .filter(|b| es_pe_valido(b))
    {
        escribir_exe_evento(&destino, bytes)?;
        return Ok(destino);
    }
    let fuente = candidatos_exe_evento()
        .into_iter()
        .find(|p| p != &destino && p.is_file());
    let Some(fuente) = fuente else {
        if destino.is_file() {
            return Ok(destino);
        }
        return Err(format!("no se encontro {EXE_EVENTO} para instalar"));
    };
    if destino.is_file() && exe_mas_nuevo(&destino, &fuente) {
        return Ok(destino);
    }
    let tmp = destino.with_extension("tmp");
    std::fs::copy(&fuente, &tmp)
        .map_err(|e| format!("no se pudo copiar {EXE_EVENTO}: {e}"))?;
    if std::fs::rename(&tmp, &destino).is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::copy(&fuente, &destino)
            .map_err(|e| format!("no se pudo instalar {EXE_EVENTO}: {e}"))?;
    }
    Ok(destino)
}

fn instancia_ready(inst: &Instance, version_ready: &[bool]) -> bool {
    if inst.evento && inst.game == GameVersion::C0030S {
        return evento_disponible() && exe_evento().is_some();
    }
    let slot = GameVersion::ALL
        .iter()
        .position(|v| *v == inst.game)
        .unwrap_or(0);
    version_ready.get(slot).copied().unwrap_or(false)
}

/// IP local de este PC para que otros entren como anfitrion. La conexion UDP
/// no manda paquetes: solo pregunta al sistema que interfaz usaria.
fn ip_local() -> String {
    let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") else {
        return "127.0.0.1".to_string();
    };
    for destino in ["8.8.8.8:80", "192.168.1.1:80", "10.0.0.1:80"] {
        if sock.connect(destino).is_ok() {
            if let Ok(a) = sock.local_addr() {
                if !a.ip().is_loopback() && !a.ip().is_unspecified() {
                    return a.ip().to_string();
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

/// Language, the chosen build and the chosen instance share one tiny file, so
/// writing any of them keeps the rest.
fn save_config(l: Lang, game: GameVersion, instance: &str) {
    let Some(p) = config_path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let previo = std::fs::read_to_string(&p).unwrap_or_default();
    escribir_atomico(&p, &config_texto(&previo, l, game, instance));
}

/// Nuevo contenido de config.txt: cambia `lang`, `game` e `inst` y conserva el
/// resto de lineas (`nombre=`, `sens=`, lo que escriba otra version). Antes se
/// reescribia solo este trio y se perdia lo demas.
fn config_texto(previo: &str, l: Lang, game: GameVersion, instance: &str) -> String {
    let mut lineas: Vec<String> = previo.lines().map(str::to_string).collect();
    lineas.retain(|linea| {
        let clave = linea.trim_start().split('=').next().unwrap_or("");
        clave != "lang" && clave != "game" && clave != "inst"
    });
    lineas.push(format!("lang={}", l.code()));
    lineas.push(format!("game={}", game.id()));
    lineas.push(format!("inst={}", instance.replace(['\n', '\r'], "")));
    lineas.join("\n") + "\n"
}

/// Escribe un archivo de configuracion sin dejar media escritura si el proceso
/// se corta: primero el temporal y luego el renombrado. Si el renombrado falla
/// (otro programa con el archivo abierto), cae a la escritura directa.
fn escribir_atomico(path: &Path, texto: &str) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, texto).is_ok() && std::fs::rename(&tmp, path).is_ok() {
        return;
    }
    let _ = std::fs::remove_file(&tmp);
    let _ = std::fs::write(path, texto);
}

// ------------------------------------------------------------ la ventana

/// Pasadas del ajuste de ventana antes de darlo por hecho.
const PASADAS_VENTANA: u8 = 4;

/// Area util de un monitor (sin barra de tareas), en pixeles fisicos.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

/// Tamano interior y posicion exterior de la ventana, en pixeles fisicos.
/// `tam` en (0, 0) quiere decir que no hay tamano guardado.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometria {
    tam: (u32, u32),
    pos: Option<(i32, i32)>,
}

/// Area util del monitor mas cercano a `punto`, en pixeles fisicos de pantalla.
/// En otros sistemas no hay area util: se deja la ventana como la ponga el
/// sistema.
#[cfg(windows)]
fn area_util(punto: (i32, i32)) -> Option<Area> {
    #[repr(C)]
    struct Punto {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Rect {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }
    #[repr(C)]
    struct Info {
        cb: u32,
        monitor: Rect,
        trabajo: Rect,
        flags: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromPoint(punto: Punto, flags: u32) -> *mut std::ffi::c_void;
        fn GetMonitorInfoW(monitor: *mut std::ffi::c_void, info: *mut Info) -> i32;
    }
    let mut info = Info {
        cb: std::mem::size_of::<Info>() as u32,
        monitor: Rect {
            l: 0,
            t: 0,
            r: 0,
            b: 0,
        },
        trabajo: Rect {
            l: 0,
            t: 0,
            r: 0,
            b: 0,
        },
        flags: 0,
    };
    unsafe {
        // 2 = MONITOR_DEFAULTTONEAREST
        let monitor = MonitorFromPoint(Punto { x: punto.0, y: punto.1 }, 2);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
    }
    Some(Area {
        x: info.trabajo.l,
        y: info.trabajo.t,
        w: (info.trabajo.r - info.trabajo.l).max(1) as u32,
        h: (info.trabajo.b - info.trabajo.t).max(1) as u32,
    })
}

#[cfg(not(windows))]
fn area_util(_punto: (i32, i32)) -> Option<Area> {
    None
}

/// Mete la ventana en `area`: el tamano no pasa del area (quitando lo que ocupa
/// el marco, `marco`) y la posicion se queda dentro. Sin posicion guardada, se
/// centra. Devuelve tamano, posicion y si hubo que cambiar algo.
fn ajusta_ventana(
    tam: (u32, u32),
    pos: Option<(i32, i32)>,
    area: Area,
    marco: (u32, u32),
    minimo: (u32, u32),
) -> ((u32, u32), (i32, i32), bool) {
    // Lo que cabe de ventana dentro del area util.
    let sitio_w = area.w.saturating_sub(marco.0).max(1);
    let sitio_h = area.h.saturating_sub(marco.1).max(1);
    let w = tam.0.clamp(minimo.0.min(sitio_w), sitio_w);
    let h = tam.1.clamp(minimo.1.min(sitio_h), sitio_h);
    let max_x = area.x + (sitio_w - w) as i32;
    let max_y = area.y + (sitio_h - h) as i32;
    let (x, y) = match pos {
        None => (
            area.x + (sitio_w - w) as i32 / 2,
            area.y + (sitio_h - h) as i32 / 2,
        ),
        Some((x, y)) => (x.clamp(area.x, max_x), y.clamp(area.y, max_y)),
    };
    let cambio = (w, h) != tam || Some((x, y)) != pos;
    ((w, h), (x, y), cambio)
}

/// Rectangulo de Win32, en pixeles fisicos.
#[cfg(windows)]
#[repr(C)]
struct RectWin {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

/// Ventana propia: handle, tamano interior, posicion exterior y marco, en
/// pixeles fisicos, leidos del sistema (asi el escalado de Windows ya va dentro).
#[cfg(windows)]
fn ventana_fisica() -> Option<(isize, (u32, u32), (i32, i32), (u32, u32))> {
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            cb: extern "system" fn(*mut std::ffi::c_void, isize) -> i32,
            p: isize,
        ) -> i32;
        fn GetWindowThreadProcessId(w: *mut std::ffi::c_void, pid: *mut u32) -> u32;
        fn GetWindowRect(w: *mut std::ffi::c_void, r: *mut RectWin) -> i32;
        fn GetClientRect(w: *mut std::ffi::c_void, r: *mut RectWin) -> i32;
    }
    extern "system" fn busca(w: *mut std::ffi::c_void, p: isize) -> i32 {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(w, &mut pid);
            if pid != std::process::id() {
                return 1;
            }
            let mut fuera = RectWin { l: 0, t: 0, r: 0, b: 0 };
            let mut dentro = RectWin { l: 0, t: 0, r: 0, b: 0 };
            if GetWindowRect(w, &mut fuera) == 0 || GetClientRect(w, &mut dentro) == 0 {
                return 1;
            }
            let (w0, h0) = (dentro.r - dentro.l, dentro.b - dentro.t);
            let (ow, oh) = (fuera.r - fuera.l, fuera.b - fuera.t);
            // Solo la ventana del launcher: cliente util y marco de ventana.
            if w0 < 100 || h0 < 100 || ow <= w0 || oh <= h0 {
                return 1;
            }
            let salida = &mut *(p as *mut Option<(isize, (u32, u32), (i32, i32), (u32, u32))>);
            *salida = Some((
                w as isize,
                (w0 as u32, h0 as u32),
                (fuera.l, fuera.t),
                ((ow - w0) as u32, (oh - h0) as u32),
            ));
            0
        }
    }
    let mut salida: Option<(isize, (u32, u32), (i32, i32), (u32, u32))> = None;
    unsafe {
        EnumWindows(busca, &mut salida as *mut _ as isize);
    }
    salida
}

/// Pone el marco de la ventana propia en `pos`, con el cliente de `tam`. Todo
/// en pixeles fisicos; Windows se encarga del escalado.
#[cfg(windows)]
fn coloca_ventana(tam: (u32, u32), pos: (i32, i32)) {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            w: *mut std::ffi::c_void,
            after: *mut std::ffi::c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }
    let Some((hwnd, _, _, marco)) = ventana_fisica() else { return };
    unsafe {
        // 0x0004 = SWP_NOZORDER, 0x0010 = SWP_NOACTIVATE
        SetWindowPos(
            hwnd as *mut std::ffi::c_void,
            std::ptr::null_mut(),
            pos.0,
            pos.1,
            (tam.0 + marco.0) as i32,
            (tam.1 + marco.1) as i32,
            0x0004 | 0x0010,
        );
    }
}

/// Lee `win=WxH` y `winpos=X,Y` de config.txt. Las dos lineas son opcionales,
/// asi que un archivo con solo una sigue valiendo.
fn parse_geometria(txt: &str) -> Geometria {
    let mut tam = (0, 0);
    let mut pos = None;
    for linea in txt.lines() {
        let linea = linea.trim();
        if let Some(v) = linea.strip_prefix("win=") {
            if let Some((w, h)) = v.split_once('x') {
                if let (Ok(w), Ok(h)) = (w.trim().parse::<u32>(), h.trim().parse::<u32>()) {
                    if w > 0 && h > 0 {
                        tam = (w, h);
                    }
                }
            }
        } else if let Some(v) = linea.strip_prefix("winpos=") {
            if let Some((x, y)) = v.split_once(',') {
                if let (Ok(x), Ok(y)) = (x.trim().parse::<i32>(), y.trim().parse::<i32>()) {
                    pos = Some((x, y));
                }
            }
        }
    }
    Geometria { tam, pos }
}

fn geometria_guardada() -> Geometria {
    let nada = Geometria {
        tam: (0, 0),
        pos: None,
    };
    config_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| parse_geometria(&t))
        .unwrap_or(nada)
}

/// Nuevo texto de config.txt con la ventana; el resto de claves se queda.
fn geometria_a_texto(previo: &str, tam: (u32, u32), pos: (i32, i32)) -> String {
    let mut lineas: Vec<String> = previo.lines().map(str::to_string).collect();
    lineas.retain(|linea| {
        let clave = linea.trim_start().split('=').next().unwrap_or("");
        clave != "win" && clave != "winpos"
    });
    lineas.push(format!("win={}x{}", tam.0, tam.1));
    lineas.push(format!("winpos={},{}", pos.0, pos.1));
    lineas.join("\n") + "\n"
}

/// Deja el tamano y la posicion corregidos, sin tocar lo que haya escrito el
/// juego u otra version. Escribe solo si cambia algo.
fn guarda_geometria(tam: (u32, u32), pos: (i32, i32)) {
    let Some(p) = config_path() else { return };
    let previo = std::fs::read_to_string(&p).unwrap_or_default();
    let texto = geometria_a_texto(&previo, tam, pos);
    if texto != previo {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        escribir_atomico(&p, &texto);
    }
}

fn instances_path() -> Option<PathBuf> {
    Some(config_path()?.parent()?.join("instances.txt"))
}

/// The instances file, one instance per line:
/// id|name|version|coords|shots|fullscreen|grepeat|dir|width|height|skin|altmobs|evento.
/// Plain text keeps the launcher dependency-free and easy to repair by hand.
/// One instance out of the box, on the first version the launcher ships
/// (rd-132211): the other builds are one click away in its options, and its
/// world moves with it when the version changes.
fn default_instance() -> Instance {
    Instance::fresh(GameVersion::Rd132211)
}

fn load_instances() -> Vec<Instance> {
    let list = instances_path()
        .and_then(|p| load_instances_from(&p))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![default_instance()]);
    collapse_untouched_defaults(list)
}

/// Older launchers created one untouched instance per build. Those rows are not
/// a choice the player made, so they fold into the single default instance;
/// anything renamed, moved or tuned is kept exactly as it is. Nothing is deleted
/// from disk: the worlds of the folded rows stay in their folders.
fn collapse_untouched_defaults(list: Vec<Instance>) -> Vec<Instance> {
    let untouched = |i: &Instance| {
        i.name == i.game.id()
            && i.dir.is_none()
            && i.width == 0
            && i.height == 0
            && i.skin.is_none()
            && i.coords
            && i.shots
            && i.fullscreen
            && !i.evento
            && (!i.g_repeat || !i.game.supports_g_repeat())
    };
    if list.iter().filter(|i| untouched(i)).count() < 2 {
        return list;
    }
    let mut out = Vec::new();
    let mut kept = false;
    for i in list {
        if untouched(&i) {
            if !kept {
                out.push(default_instance());
                kept = true;
            }
        } else {
            out.push(i);
        }
    }
    out
}

/// Reads one instances file. `None` means it could not be read at all; an empty
/// list means it was readable but had no usable line.
fn load_instances_from(path: &Path) -> Option<Vec<Instance>> {
    let txt = std::fs::read_to_string(path).ok()?;
    let mut out: Vec<Instance> = Vec::new();
    for line in txt.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut f = line.split('|');
        let (Some(id), Some(name), Some(version)) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let Some(game) = GameVersion::from_id(version) else {
            continue;
        };
        let id = clean_token(id);
        if id.is_empty() || out.iter().any(|i: &Instance| i.id == id) {
            continue;
        }
        let flag = |v: Option<&str>| v.map(|s| s.trim() != "0").unwrap_or(true);
        let name = clean_name(name);
        out.push(Instance {
            id,
            name: if name.is_empty() { game.id().to_string() } else { name },
            game,
            // Cada extra se descarta si la build no lo tiene: un archivo viejo
            // pudo guardar "si" en una opcion que esa version no usa.
            coords: flag(f.next()) && game.supports_coords(),
            shots: flag(f.next()) && game.supports_shots(),
            fullscreen: flag(f.next()) && game.supports_fullscreen(),
            g_repeat: f.next().map(|s| s.trim() == "1").unwrap_or(false)
                && game.supports_g_repeat(),
            dir: f
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            width: f.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0),
            height: f.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0),
            skin: f
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            // El ultimo campo llego despues: un archivo viejo lo deja en false.
            alt_mobs: f.next().map(|s| s.trim() == "1").unwrap_or(false)
                && game.supports_alt_mobs(),
            evento: f.next().map(|s| s.trim() == "1").unwrap_or(false)
                && game == GameVersion::C0030S,
        });
    }
    Some(out)
}

fn save_instances(instances: &[Instance]) {
    if let Some(p) = instances_path() {
        save_instances_to(&p, instances);
    }
}

fn save_instances_to(path: &Path, instances: &[Instance]) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut out = String::from(
        "# id|name|version|coords|shots|fullscreen|grepeat|dir|width|height|skin|altmobs|evento\n",
    );
    for i in instances {
        let dir = i
            .dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_default()
            .replace('|', "-")
            .replace(['\n', '\r'], " ");
        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            i.id,
            i.name.replace('|', "-").replace(['\n', '\r'], " "),
            i.game.id(),
            i.coords as u8,
            i.shots as u8,
            i.fullscreen as u8,
            i.g_repeat as u8,
            dir,
            i.width,
            i.height,
            i.skin
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
                .replace('|', "-")
                .replace(['\n', '\r'], " "),
            i.alt_mobs as u8,
            i.evento as u8
        ));
    }
    escribir_atomico(path, &out);
}

fn clean_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.')
        .collect::<String>()
        .trim_matches('.')
        .to_string()
}

fn clean_name(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && *c != '|')
        .collect::<String>()
        .trim()
        .chars()
        .take(40)
        .collect()
}

/// Reglas del nombre de una instancia: 3-20 caracteres, letras (con acentos),
/// numeros, espacio, guion y guion bajo. Se aplican al crear y al guardar.
const NOMBRE_MIN: usize = 3;
const NOMBRE_MAX: usize = 20;

/// Deja solo lo permitido y recorta los espacios de los extremos. Se usa
/// mientras se escribe, para que el campo no acepte simbolos raros.
fn nombre_limpio(s: &str) -> String {
    let mut out = String::new();
    let mut espacio = false;
    for c in s.chars() {
        let permitido = c.is_alphanumeric() || c == ' ' || c == '-' || c == '_';
        if !permitido {
            continue;
        }
        if c == ' ' {
            if espacio || out.is_empty() {
                continue;
            }
            espacio = true;
        } else {
            espacio = false;
        }
        out.push(c);
    }
    out.trim().chars().take(NOMBRE_MAX).collect()
}

/// Motivo por el que un nombre no vale, o None si vale. El texto ya esta
/// traducido al idioma del launcher.
fn nombre_problema(s: &str, l: Lang) -> Option<String> {
    let t = s.trim();
    let n = t.chars().count();
    let msg = |es: &str, en: &str| Some(if l == Lang::Es { es.to_string() } else { en.to_string() });
    if n == 0 {
        return msg("El nombre es obligatorio.", "The name is required.");
    }
    if n < NOMBRE_MIN {
        return msg(
            "El nombre es demasiado corto (minimo 3 letras).",
            "The name is too short (3 characters minimum).",
        );
    }
    if n > NOMBRE_MAX {
        return msg(
            "El nombre es demasiado largo (maximo 20 letras).",
            "The name is too long (20 characters maximum).",
        );
    }
    if !t
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
    {
        return msg(
            "Solo letras, numeros, espacio, guion y guion bajo.",
            "Only letters, numbers, space, hyphen and underscore.",
        );
    }
    if tiene_palabrota(t) {
        return msg(
            "Ese nombre no esta permitido.",
            "That name is not allowed.",
        );
    }
    None
}

/// Nombres malos, sucios u ofensivos. Se comparan palabra por palabra y sin
/// acentos ni mayusculas, para no rechazar palabras normales que los contienen
/// ("circulo" no es "culo").
fn tiene_palabrota(s: &str) -> bool {
    let plano: String = s
        .chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            _ => c,
        })
        .collect();
    const MALAS: [&str; 26] = [
        "puta", "puto", "putas", "putos", "mierda", "cabron", "cabrona", "gilipollas",
        "pendejo", "pendeja", "maricon", "zorra", "perra", "perro", "joder", "follar",
        "polla", "verga", "idiota", "imbecil", "estupido", "nazi", "hitler", "nigger",
        "fuck", "shit",
    ];
    plano
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|w| MALAS.contains(&w))
}

/// Empty text means the build's original window size. Each side can be auto
/// independently; an invalid or out-of-range side falls back to auto.
fn parse_resolution(width: &str, height: &str) -> (u32, u32) {
    let side = |s: &str| {
        s.trim()
            .parse::<u32>()
            .ok()
            .filter(|v| (320..=7680).contains(v))
    };
    (side(width).unwrap_or(0), side(height).unwrap_or(0))
}

fn parse_custom_dir(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let path = PathBuf::from(text);
    // A relative path typed by hand would otherwise depend on the folder the
    // launcher happened to be started from. Store it resolved once.
    if path.is_absolute() {
        Some(path)
    } else {
        Some(std::path::absolute(&path).unwrap_or(path))
    }
}

#[cfg(windows)]
fn system_language() -> Option<Lang> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let id = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    match id {
        0x09 => Some(Lang::En),
        0x0a => Some(Lang::Es),
        0x16 => Some(Lang::Pt),
        0x0c => Some(Lang::Fr),
        0x07 => Some(Lang::De),
        _ => None,
    }
}

#[cfg(not(windows))]
fn system_language() -> Option<Lang> {
    None
}

/// Saved choice, then RUSTIUM_LANG / LANG / LC_ALL, then the operating system, then
/// English.
fn detect_lang() -> Lang {
    if let Ok(v) = std::env::var("RUSTIUM_LANG") {
        if let Some(l) = Lang::from_code(&v) {
            return l;
        }
    }
    if let Some(l) = saved_lang() {
        return l;
    }
    for var in ["LANG", "LC_ALL"] {
        if let Ok(v) = std::env::var(var) {
            if let Some(l) = Lang::from_code(&v) {
                return l;
            }
        }
    }
    system_language().unwrap_or(Lang::En)
}

// ------------------------------------------------------------------- updates

/// Biggest installer the launcher will download. The 0.3.2 launcher had a hard
/// 64 MB cap, which blocked the 123 MB survival installer. New builds are much
/// smaller (separate `pequeno` profile), but the cap is raised so a future
/// release can never break automatic updates just by growing.
const MAX_SETUP_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone)]
struct Update {
    version: String,
    url: String,
    setup_url: Option<String>,
    setup_size: u64,
    /// SHA-256 the release publishes for the installer ("digest": "sha256:…").
    setup_sha256: Option<String>,
}

fn version_parts(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(&['v', 'V'][..])
        .split(&['.', '-', '+'][..])
        .map(|p| p.parse::<u32>().unwrap_or(0))
        .collect()
}

fn is_newer(remote: &str, local: &str) -> bool {
    let (a, b) = (version_parts(remote), version_parts(local));
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

/// Pulls a `"key": "value"` string out of a tiny JSON document without pulling in
/// a JSON library.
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
            // Los saltos de linea llegan escapados (`\n`, `\r`) y hay que
            // devolverlos como saltos: el texto de las releases se lee por
            // lineas y el separador de idioma es una linea entera.
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('b') => out.push('\u{8}'),
                Some('f') => out.push('\u{c}'),
                Some('u') => {
                    let mut code = 0u32;
                    for _ in 0..4 {
                        code = code * 16
                            + chars.next().and_then(|h| h.to_digit(16)).unwrap_or(0);
                    }
                    // Par suplente: dos escapes `\uXXXX` forman un caracter.
                    if (0xD800..=0xDBFF).contains(&code) {
                        let mut peek = chars.clone();
                        if peek.next() == Some('\\') && peek.next() == Some('u') {
                            let mut bajo = 0u32;
                            for _ in 0..4 {
                                bajo = bajo * 16
                                    + peek.next().and_then(|h| h.to_digit(16)).unwrap_or(0);
                            }
                            if (0xDC00..=0xDFFF).contains(&bajo) {
                                chars = peek;
                                code = 0x10000 + ((code - 0xD800) << 10) + (bajo - 0xDC00);
                            }
                        }
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                }
                Some(n) => out.push(n),
                None => {}
            },
            _ => out.push(c),
        }
    }
    None
}

/// Only https, plus http when the host is this machine, so the update path can be
/// exercised against a local server without weakening what a real release may use.
fn https_ok(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.len() > 2048 || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if let Some(rest) = u.strip_prefix("https://") {
        return !rest.is_empty();
    }
    match u.strip_prefix("http://") {
        Some(rest) => is_loopback(rest),
        None => false,
    }
}

/// True when the authority after the scheme points at this machine. The host has
/// to be exactly a loopback name: `localhost.example.com` is somebody else's
/// server, and `127.0.0.1.example` is not an address at all.
fn is_loopback(rest: &str) -> bool {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Drop any `user:pass@` in front of the host.
    let authority = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((h, tail)) if tail.is_empty() => (h, ""),
            Some((h, tail)) => match tail.strip_prefix(':') {
                Some(p) => (h, p),
                None => return false,
            },
            None => return false,
        },
        None => match authority.rsplit_once(':') {
            Some((h, p)) => (h, p),
            None => (authority, ""),
        },
    };
    if !port.is_empty() && port.parse::<u16>().is_err() {
        return false;
    }
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

/// Reads a bare number (`"size": 1037`) from the same tiny JSON: `json_field` only
/// understands quoted strings.
fn json_number(body: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The SHA-256 GitHub attaches to a release asset, as 64 hex digits.
fn digest_of(body: &str) -> Option<String> {
    let mut from = 0;
    while let Some(at) = body[from..].find("\"digest\"") {
        let mut rest = &body[from + at + 8..];
        from += at + 8;
        let Some(colon) = rest.find(':') else { continue };
        rest = rest[colon + 1..].trim_start();
        let Some(rest) = rest.strip_prefix('"') else { continue };
        let value: String = rest.chars().take_while(|c| *c != '"').collect();
        let hex = value.trim().trim_start_matches("sha256:").to_ascii_lowercase();
        if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hex);
        }
    }
    None
}

/// Every object inside the release's `"assets": [ … ]` array, cut out by counting
/// braces and skipping what is inside strings. Each asset is handed over whole, so
/// its `size` and its `digest` are read from the same object no matter where GitHub
/// prints them: `digest` comes before `browser_download_url`, and looking forward
/// from the url alone never saw it.
fn asset_objects(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let Some(at) = body.find("\"assets\"") else {
        return out;
    };
    let Some(open) = body[at..].find('[') else {
        return out;
    };
    let base = at + open;
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut in_str = false;
    let mut escape = false;
    for (i, &c) in body[base..].as_bytes().iter().enumerate() {
        if in_str {
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        out.push(&body[base + start..base + i + 1]);
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    out
}

/// The asset that describes the installer. The `.exe` wins, so a notes file or a
/// zip published next to it never gets taken for the installer, and only https is
/// accepted.
fn installer_asset(body: &str) -> Option<(&str, String)> {
    let mut fallback: Option<(&str, String)> = None;
    for asset in asset_objects(body) {
        let Some(url) = json_field(asset, "browser_download_url").filter(|u| https_ok(u)) else {
            continue;
        };
        if url.to_ascii_lowercase().ends_with(".exe") {
            return Some((asset, url));
        }
        if fallback.is_none() {
            fallback = Some((asset, url));
        }
    }
    fallback
}

/// Reads the release JSON: version, installer (only over https), its size and the
/// digest it publishes. Everything the updater needs to decide, without running
/// anything.
fn parse_release(body: &str) -> Option<Update> {
    let version = json_field(body, "tag_name")?;
    let url = json_field(body, "html_url")
        .filter(|u| https_ok(u))
        .unwrap_or_else(|| UPDATE_URL.to_string());
    let (asset, setup_url) = match installer_asset(body) {
        Some((a, u)) => (a, Some(u)),
        None => ("", None),
    };
    Some(Update {
        version,
        url,
        setup_url,
        setup_size: json_number(asset, "size").unwrap_or(0),
        setup_sha256: digest_of(asset),
    })
}

/// The random id this installation is counted under, made once and kept next to
/// the config. It is not derived from the hardware, so it says nothing about the
/// computer; deleting the file just starts a new one.
fn install_id() -> Option<String> {
    let p = config_path()?.parent()?.join("install_id.txt");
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
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    escribir_atomico(&p, &id);
    Some(id)
}

/// Tells the project this launcher is open, so the counter means something. Only
/// the random install id and the time leave this computer: no account, no name,
/// no world. The server keeps when it last saw that id and forgets it after 30 days.
fn send_ping() {
    if std::env::var("RUSTIUM_ONLINE_URL").is_ok() {
        return; // a static file cannot count, so there is nothing to ping
    }
    let Some(id) = install_id() else { return };
    let body = format!("{{\"p_id\":\"{id}\"}}");
    let _ = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/ping"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(6))
        .send_string(&body);
}

/// Players in Rustium right now. Rows older than three minutes do not count, so a
/// launcher that was closed stops showing up on its own.
fn check_online() -> Option<u64> {
    if let Ok(url) = std::env::var("RUSTIUM_ONLINE_URL") {
        if !https_ok(&url) {
            return None;
        }
        let body = ureq::get(&url)
            .timeout(std::time::Duration::from_secs(6))
            .call()
            .ok()?
            .into_string()
            .ok()?;
        return json_number(&body, "online").or_else(|| json_number(&body, "players"));
    }
    let body = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/players_online"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(6))
        .send_string("{}")
        .ok()?
        .into_string()
        .ok()?;
    body.trim().parse().ok()
}

/// The public profile of this installation: a chosen name next to the random
/// install id. It is not an account and it is not authentication: whoever has
/// the id file can use the name, as the dialog says.
#[derive(Clone, Default)]
struct Profile {
    name: Option<String>,
    changes_left: u64,
}

enum ProfileMsg {
    Loaded(Result<Profile, String>),
    Saved(Result<Profile, String>, String),
}

/// One RPC answer. `ok:false` becomes the server's error code, with the wait
/// appended for `rate_limited` so the dialog can say how long it lasts.
fn profile_call(rpc: &str, body: &str) -> Result<Profile, String> {
    let result = ureq::post(&format!("{SUPABASE_URL}/rest/v1/rpc/{rpc}"))
        .set("apikey", SUPABASE_KEY)
        .set("Authorization", &format!("Bearer {SUPABASE_KEY}"))
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(8))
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
    Ok(Profile {
        name: json_field(&text, "username"),
        changes_left: json_number(&text, "changes_left").unwrap_or(0),
    })
}

fn get_profile(id: &str) -> Result<Profile, String> {
    profile_call("get_profile", &format!("{{\"p_id\":\"{id}\"}}"))
}

fn set_profile(id: &str, name: &str) -> Result<Profile, String> {
    profile_call(
        "set_profile",
        &format!("{{\"p_id\":\"{id}\",\"p_name\":\"{name}\"}}"),
    )
}

/// Username rules shared with the server: 3..16 characters, starts with a
/// letter, letters/numbers/underscore, no double or trailing underscore. The
/// server also rejects reserved words and names already taken.
fn profile_name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (3..=16).contains(&b.len())
        && b[0].is_ascii_alphabetic()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
        && !name.contains("__")
        && !name.ends_with('_')
}

fn profile_error(l: Lang, err: &str) -> String {
    let (code, secs) = err
        .split_once(':')
        .map(|(c, s)| (c, s.parse::<u64>().ok()))
        .unwrap_or((err, None));
    match (l, code) {
        (Lang::En, "bad_id") => "This installation has no valid id. Restart Rustium.".to_string(),
        (Lang::Es, "bad_id") => "Esta instalación no tiene un id válido. Reinicia Rustium.".to_string(),
        (Lang::Pt, "bad_id") => "Esta instalação não tem um id válido. Reinicia o Rustium.".to_string(),
        (Lang::Fr, "bad_id") => "Cette installation n'a pas d'identifiant valide. Redémarre Rustium.".to_string(),
        (Lang::De, "bad_id") => "Diese Installation hat keine gültige ID. Starte Rustium neu.".to_string(),
        (Lang::En, "invalid_name") => "Use 3 to 16 letters, numbers or _, starting with a letter, without __ or a trailing _.".to_string(),
        (Lang::Es, "invalid_name") => "Usa de 3 a 16 letras, números o _, empezando por una letra, sin __ ni _ al final.".to_string(),
        (Lang::Pt, "invalid_name") => "Usa 3 a 16 letras, números ou _, começando por uma letra, sem __ nem _ no fim.".to_string(),
        (Lang::Fr, "invalid_name") => "Utilise 3 à 16 lettres, chiffres ou _, en commençant par une lettre, sans __ ni _ final.".to_string(),
        (Lang::De, "invalid_name") => "Nutze 3 bis 16 Buchstaben, Ziffern oder _, beginnend mit einem Buchstaben, ohne __ oder _ am Ende.".to_string(),
        (Lang::En, "reserved_name") => "That name is reserved. Pick another one.".to_string(),
        (Lang::Es, "reserved_name") => "Ese nombre está reservado. Elige otro.".to_string(),
        (Lang::Pt, "reserved_name") => "Esse nome está reservado. Escolhe outro.".to_string(),
        (Lang::Fr, "reserved_name") => "Ce nom est réservé. Choisis-en un autre.".to_string(),
        (Lang::De, "reserved_name") => "Dieser Name ist reserviert. Wähle einen anderen.".to_string(),
        (Lang::En, "name_taken") => "Someone already uses that name. Try another one.".to_string(),
        (Lang::Es, "name_taken") => "Ese nombre ya lo usa otra persona. Prueba otro.".to_string(),
        (Lang::Pt, "name_taken") => "Esse nome já está a ser usado. Tenta outro.".to_string(),
        (Lang::Fr, "name_taken") => "Ce nom est déjà utilisé. Essaie-en un autre.".to_string(),
        (Lang::De, "name_taken") => "Dieser Name ist schon vergeben. Versuche einen anderen.".to_string(),
        (Lang::En, "rate_limited") => match secs {
            Some(s) => format!("Too many changes. Wait {} minutes.", (s / 60).max(1)),
            None => "Too many changes today. Try again later.".to_string(),
        },
        (Lang::Es, "rate_limited") => match secs {
            Some(s) => format!("Demasiados cambios. Espera {} minutos.", (s / 60).max(1)),
            None => "Demasiados cambios hoy. Prueba más tarde.".to_string(),
        },
        (Lang::Pt, "rate_limited") => match secs {
            Some(s) => format!("Demasiadas mudanças. Espera {} minutos.", (s / 60).max(1)),
            None => "Demasiadas mudanças hoje. Tenta mais tarde.".to_string(),
        },
        (Lang::Fr, "rate_limited") => match secs {
            Some(s) => format!("Trop de changements. Attends {} minutes.", (s / 60).max(1)),
            None => "Trop de changements aujourd'hui. Réessaie plus tard.".to_string(),
        },
        (Lang::De, "rate_limited") => match secs {
            Some(s) => format!("Zu viele Änderungen. Warte {} Minuten.", (s / 60).max(1)),
            None => "Heute zu viele Änderungen. Versuche es später.".to_string(),
        },
        (Lang::En, _) => "The profile server did not answer. Check your connection and try again.".to_string(),
        (Lang::Es, _) => "El servidor de perfiles no respondió. Comprueba tu conexión e inténtalo de nuevo.".to_string(),
        (Lang::Pt, _) => "O servidor de perfis não respondeu. Verifica a ligação e tenta de novo.".to_string(),
        (Lang::Fr, _) => "Le serveur des profils n'a pas répondu. Vérifie ta connexion et réessaie.".to_string(),
        (Lang::De, _) => "Der Profilserver hat nicht geantwortet. Prüfe die Verbindung und versuche es erneut.".to_string(),
    }
}

/// Asks the project's release list whether there is something newer. Returns None
/// on any failure: no network, no releases yet, or a malformed answer. The UI never
/// shows an error for this.
fn check_update() -> Option<Update> {
    // Las releases solo publican un instalador de Windows (Inno Setup). En
    // Linux o macOS no hay nada que descargar, asi que no se ofrece la
    // actualizacion en vez de bajar un setup que no se puede ejecutar.
    if !cfg!(windows) {
        return None;
    }
    let url = std::env::var("RUSTIUM_UPDATE_URL").unwrap_or_else(|_| UPDATE_URL.to_string());
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(4))
        .build();
    let body = agent
        .get(&url)
        .set("User-Agent", &format!("{NAME}/{VERSION}"))
        .call()
        .ok()?
        .into_string()
        .ok()?;
    let found = parse_release(&body)?;
    if !is_newer(&found.version, VERSION) {
        return None;
    }
    Some(found)
}

/// Opens a link with the system handler. On Windows this goes through
/// ShellExecuteW instead of cmd.exe: a URL is data, and cmd would read a `&` or a
/// `|` inside it as just another command.
fn open_in_browser(url: &str) {
    if !https_ok(url) {
        return;
    }
    #[cfg(windows)]
    {
        fn wide(s: &str) -> Vec<u16> {
            s.encode_utf16().chain(std::iter::once(0)).collect()
        }
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: *mut std::ffi::c_void,
                op: *const u16,
                file: *const u16,
                params: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        let op = wide("open");
        let link = wide(url.trim());
        // 1 = SW_SHOWNORMAL
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                link.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            );
        }
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

// --------------------------------------------------------------------- sha256
/// SHA-256 of the downloaded installer, so nothing is executed before the bytes
/// match the digest the release publishes. Written out here instead of pulling in
/// a crypto crate: the launcher only needs this one hash.
mod sha256 {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    const H0: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    pub struct Sha256 {
        h: [u32; 8],
        buf: [u8; 64],
        used: usize,
        len: u64,
    }

    impl Sha256 {
        pub fn new() -> Self {
            Sha256 { h: H0, buf: [0; 64], used: 0, len: 0 }
        }

        pub fn update(&mut self, data: &[u8]) {
            self.len = self.len.wrapping_add(data.len() as u64);
            self.feed(data);
        }

        fn feed(&mut self, mut data: &[u8]) {
            if self.used > 0 {
                let take = (64 - self.used).min(data.len());
                self.buf[self.used..self.used + take].copy_from_slice(&data[..take]);
                self.used += take;
                data = &data[take..];
                if self.used == 64 {
                    let block = self.buf;
                    self.compress(&block);
                    self.used = 0;
                }
            }
            while data.len() >= 64 {
                let mut block = [0u8; 64];
                block.copy_from_slice(&data[..64]);
                self.compress(&block);
                data = &data[64..];
            }
            if !data.is_empty() {
                self.buf[..data.len()].copy_from_slice(data);
                self.used = data.len();
            }
        }

        /// Padding, then the digest as 64 lowercase hex digits.
        pub fn hex(mut self) -> String {
            let bits = self.len.wrapping_mul(8).to_be_bytes();
            let zeros = if self.used < 56 { 56 - self.used } else { 120 - self.used };
            let mut tail = vec![0u8; zeros + 8];
            tail[0] = 0x80;
            tail[zeros..].copy_from_slice(&bits);
            self.feed(&tail);
            let mut out = String::with_capacity(64);
            for word in self.h {
                out.push_str(&format!("{word:08x}"));
            }
            out
        }

        fn compress(&mut self, block: &[u8; 64]) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    block[i * 4],
                    block[i * 4 + 1],
                    block[i * 4 + 2],
                    block[i * 4 + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let mut a = self.h[0];
            let mut b = self.h[1];
            let mut c = self.h[2];
            let mut d = self.h[3];
            let mut e = self.h[4];
            let mut f = self.h[5];
            let mut g = self.h[6];
            let mut h = self.h[7];
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = h
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                h = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (slot, value) in self.h.iter_mut().zip([a, b, c, d, e, f, g, h]) {
                *slot = slot.wrapping_add(value);
            }
        }
    }
}

// ----------------------------------------------------------------------- main

/// Reloj del proceso: el arnes mide desde aqui hasta el primer cuadro.
static T_INICIO: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() {
    crash::install();
    let _ = T_INICIO.set(std::time::Instant::now());
    let opts = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{NAME}: {e}");
            if !std::env::args().any(|a| a == "--console") {
                avisar_error(&e);
            }
            std::process::exit(2);
        }
    };
    let t = texts(opts.lang);
    if opts.help {
        help(&t);
        return;
    }
    if opts.version {
        say!("{NAME} {VERSION} - RubyDung RS");
        return;
    }
    // --status only prints and exits: it must not wait for the launcher window.
    if !opts.console && !opts.status {
        match ui::gui(opts.clone()) {
            Ok(()) => return,
            Err(e) => {
                eprintln!("{NAME}: {e}");
                eprintln!("  falling back to console mode");
            }
        }
    }
    banner(&t);
    if let Err(e) = run(&opts) {
        eprintln!();
        eprintln!("  ERROR: {e}");
        std::process::exit(1);
    }
}

/// Shows a native error box when the launcher is opened from the desktop with a
/// bad argument: as a window app it has no console to read the error from.
fn avisar_error(mensaje: &str) {
    #[cfg(all(windows, feature = "launcher"))]
    {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(NAME)
            .set_description(mensaje)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
    #[cfg(not(all(windows, feature = "launcher")))]
    let _ = mensaje;
}

fn run(opts: &Options) -> R<()> {
    run_with(opts, None)
}

fn run_with(opts: &Options, inst: Option<&Instance>) -> R<()> {
    let t = texts(opts.lang);
    let det = detect_atlas(opts);
    match &det.path {
        Some(p) => say!(
            "{}",
            fill(
                &fill(&t.tex_found, "{path}", &p.display().to_string()),
                "{source}",
                det.source(&t)
            )
        ),
        None => {
            say!(
                "{}",
                fill(&t.tex_none, "{version}", GAME_VERSION)
            );
            say!("{}", t.tex_replacement);
            if !det.origin.is_empty() {
                say!("  ({})", det.origin);
            }
        }
    }
    if opts.status {
        return Ok(());
    }
    match inst {
        Some(i) => launch_instance(det.path.as_deref(), &t, i, opts),
        None => launch_game(det.path.as_deref(), &t, opts),
    }
}

// ---------------------------------------------------------------- arguments

fn options() -> R<Options> {
    let (red_modo, red_ip, red_puerto, nombre) = saved_red();
    let mut opts = Options {
        dir_minecraft: minecraft_dir()?,
        atlas: None,
        lang: Lang::En,
        game: GameVersion::Rd132211,
        status: false,
        help: false,
        version: false,
        console: false,
        red_modo,
        red_ip,
        red_puerto,
        nombre,
        rustium_archivo: None,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut rustium_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--status" | "--estado" => opts.status = true,
            "--game" | "--juego" => {
                i += 1;
                let id = args.get(i).ok_or("--game needs a build (rd-131655, rd-132211, rd-132328, rd-20090515, rd-160052, rd-161348)")?;
                opts.game = GameVersion::from_id(id)
                    .ok_or_else(|| format!("unknown build: {id}"))?;
            }
            "--console" => opts.console = true,
            "--atlas" => {
                i += 1;
                let r = args.get(i).ok_or("--atlas needs a path (.jar or .png)")?;
                opts.atlas = Some(PathBuf::from(r));
            }
            "--dir" => {
                i += 1;
                let d = args.get(i).ok_or("--dir needs a folder")?;
                opts.dir_minecraft = PathBuf::from(d);
            }
            "--lang" => {
                i += 1;
                let code = args.get(i).ok_or("--lang needs a code (en, es, pt, fr, de)")?;
                opts.lang = Lang::from_code(code)
                    .ok_or_else(|| format!("unknown language: {code}"))?;
            }
            "--help" | "-h" | "--ayuda" => opts.help = true,
            "--version" | "-V" => opts.version = true,
            "--rustium" => {
                i += 1;
                let r = args.get(i).ok_or("--rustium needs a .rustium file")?;
                rustium_path = Some(PathBuf::from(r));
            }
            other if other.to_ascii_lowercase().ends_with(".rustium") => {
                rustium_path = Some(PathBuf::from(other));
            }
            other => return Err(format!("unknown option: {other} (try --help)")),
        }
        i += 1;
    }
    opts.lang = if args.iter().any(|a| a == "--lang") {
        opts.lang
    } else {
        detect_lang()
    };
    if !args.iter().any(|a| a == "--game" || a == "--juego") {
        if let Some(g) = saved_game() {
            opts.game = g;
        }
    }
    // Un .rustium aplica modo de servidor/IP/puerto; el nombre y la skin no se
    // tocan (los pone el jugador). Solo el archivo con nuestro id es el evento.
    if let Some(p) = rustium_path {
        if !p.is_file() {
            return Err(format!("file not found: {}", p.display()));
        }
        let Some(a) = leer_rustium(&p) else {
            return Err(format!("not a valid .rustium file: {}", p.display()));
        };
        if !a.modo.is_empty() {
            opts.red_modo = a.modo.clone();
            if !a.ip.is_empty() {
                opts.red_ip = a.ip.clone();
            }
            if !a.puerto.is_empty() {
                opts.red_puerto = a.puerto.clone();
            }
            guardar_red(&opts.red_modo, &opts.red_ip, &opts.red_puerto, &opts.nombre);
        }
        if evento_disponible() && a.es_evento() {
            opts.game = GameVersion::C0030S;
        } else if !a.game.is_empty()
            && !args.iter().any(|w| w == "--game" || w == "--juego")
        {
            if let Some(g) = GameVersion::from_id(&a.game) {
                opts.game = g;
            }
        }
        opts.rustium_archivo = Some(a);
    }
    Ok(opts)
}

fn help(t: &Texts) {
    say!(
        "{}",
        fill(&fill(t.help, "{name}", NAME), "{version}", VERSION)
    );
}

fn banner(t: &Texts) {
    say!("==============================================");
    say!("  {NAME} {VERSION} - RubyDung RS");
    say!("  {}", t.tagline);
    say!("==============================================");
    say!();
}

// -------------------------------------------------------------------- paths

fn minecraft_dir() -> R<PathBuf> {
    if let Ok(a) = std::env::var("RUSTIUM_MC") {
        return Ok(PathBuf::from(a));
    }
    if let Ok(a) = std::env::var("APPDATA") {
        return Ok(Path::new(&a).join(".minecraft"));
    }
    // macOS no usa `~/.minecraft`: la instalacion oficial vive en Application
    // Support. Sin esta rama el launcher no encontraba ni el jar ni las texturas.
    #[cfg(target_os = "macos")]
    if let Ok(h) = std::env::var("HOME") {
        return Ok(Path::new(&h)
            .join("Library")
            .join("Application Support")
            .join("minecraft"));
    }
    if let Ok(h) = std::env::var("HOME") {
        return Ok(Path::new(&h).join(".minecraft"));
    }
    Err("cannot find the .minecraft folder (set RUSTIUM_MC)".into())
}

// ------------------------------------------------------------------ textures
// Everything about textures is local: the only network call lives in check_update.

#[derive(Clone)]
struct Detection {
    path: Option<PathBuf>,
    /// `detected`, `manual`, or a description of what is wrong with a given path.
    origin: String,
}

impl Detection {
    fn source(&self, t: &Texts) -> &'static str {
        if self.origin == "manual" {
            t.manual
        } else {
            t.detected
        }
    }

    fn summary(&self, t: &Texts) -> String {
        match &self.path {
            Some(p) => format!("{} ({})", p.display(), self.source(t)),
            None => fill(&t.tex_none, "{version}", GAME_VERSION),
        }
    }
}

/// True for a .jar that carries `terrain.png`, or for a .png (the game checks the
/// size when it loads it).
fn atlas_ok(path: &Path) -> bool {
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(_) => return false,
    };
    if data.starts_with(b"PK") {
        match zip::ZipArchive::new(Cursor::new(data)) {
            Ok(mut a) => a.by_name("terrain.png").map(|e| e.size() > 0).unwrap_or(false),
            Err(_) => false,
        }
    } else {
        data.starts_with(b"\x89PNG")
    }
}

fn push_copy(out: &mut Vec<PathBuf>, p: PathBuf) {
    if atlas_ok(&p) && !out.contains(&p) {
        out.push(p);
    }
}

/// Valid copies of one build in the normal installation and in the instances of
/// the most used launchers (each instance has its own .minecraft).
fn installed_copies(base: &Path, id: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let jar = format!("{id}.jar");
    push_copy(&mut out, base.join("versions").join(id).join(&jar));
    let mut roots: Vec<PathBuf> = vec![base.join("instances")];
    if let Some(roaming) = base.parent() {
        for name in ["PrismLauncher", "MultiMC", "ATLauncher", "PolyMC"] {
            roots.push(roaming.join(name).join("instances"));
        }
    }
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else { continue };
        for e in entries.flatten() {
            let dir = e.path();
            push_copy(&mut out, dir.join("minecraft").join("versions").join(id).join(&jar));
            push_copy(&mut out, dir.join(".minecraft").join("versions").join(id).join(&jar));
        }
    }
    out
}

fn detect_atlas(opts: &Options) -> Detection {
    if let Some(r) = &opts.atlas {
        return if atlas_ok(r) {
            Detection { path: Some(r.clone()), origin: "manual".to_string() }
        } else {
            Detection {
                path: None,
                origin: format!("the given path has no terrain.png: {}", r.display()),
            }
        };
    }
    let mut copies = installed_copies(&opts.dir_minecraft, GAME_VERSION);
    if !copies.is_empty() {
        return Detection { path: Some(copies.remove(0)), origin: "detected".to_string() };
    }
    let loose = opts.dir_minecraft.join("versions").join(GAME_VERSION).join("terrain.png");
    if atlas_ok(&loose) {
        return Detection { path: Some(loose), origin: "detected".to_string() };
    }
    Detection { path: None, origin: String::new() }
}

/// Ids con los que Mojang publico las dos Survival Test. La UI usa el nombre
/// canonico del port, pero los jars originales viven en estas carpetas.
fn version_file_ids(game: GameVersion) -> Vec<&'static str> {
    let mut ids = vec![game.id()];
    match game {
        GameVersion::C0024 => ids.push("c0.24_st_03"),
        GameVersion::C0025 => ids.push("c0.25_05_st"),
        // 0.27 SURVIVAL TEST se publico como c0.27_st.
        GameVersion::C0027 => ids.push("c0.27_st"),
        // Late Classic: la carpeta del launcher de Mojang lleva la c delante.
        GameVersion::C0028 => ids.push("c0.28_01"),
        GameVersion::C0029 => ids.push("c0.29"),
        GameVersion::C0029_01 => ids.push("c0.29_01"),
        GameVersion::C0029_02 => ids.push("c0.29_02"),
        GameVersion::C0030C => ids.push("c0.30-c-1900"),
        GameVersion::C0030S => ids.push("c0.30-s-1858"),
        GameVersion::C0030_01C => ids.push("c0.30_01c"),
        // Reuploads instalados por el launcher de Mojang. El juego ya usaba
        // estos jars, pero el punto de "textura original" solo miraba el id
        // canonico y decia "reemplazo" aunque el PNG fuese el de 2009.
        GameVersion::C0015a | GameVersion::C0015a01 | GameVersion::C0015a02 => {
            ids.push("c0.0.15a-05311904")
        }
        GameVersion::C0016a | GameVersion::C0016a02 => ids.push("c0.0.16a_02-081047"),
        GameVersion::C0017a => ids.push("c0.0.17a-2014"),
        GameVersion::C0018a | GameVersion::C0018a02 => ids.push("c0.0.18a_02"),
        GameVersion::C0019a => ids.push("c0.0.19a_04"),
        GameVersion::C0019a06 => ids.push("c0.0.19a_06-0137"),
        GameVersion::C0020a => ids.push("c0.0.20a_01"),
        GameVersion::C0021a => ids.push("c0.0.21a_01"),
        GameVersion::C0022a => ids.push("c0.0.22a_05"),
        GameVersion::C0023a => ids.push("c0.0.23a_01"),
        _ => {}
    }
    ids
}

/// True when this computer has the textures of that build (its own jar, or a
/// loose terrain.png). The rail uses it for the ready/replacement dot without
/// decoding the jar every frame; `Window::new` fills the cache once.
fn version_textures(base: &Path, game: GameVersion) -> bool {
    // Un jar importado y activo ya da las texturas originales de esta build.
    if importar::disponible(game.id()) {
        return true;
    }
    // rd-131655 no tuvo jar: sus texturas son las mismas de RubyDung que
    // trae rd-132211, asi que hereda su deteccion. 0.0.9a y 0.0.10a no se
    // conservan: sus texturas son las de c0.0.11a.
    // 0.0.14a esta perdida; sus texturas son las de la ultima build de
    // desarrollo, 0.0.14a_08, que es la que queda archivada.
    if game == GameVersion::C0014a {
        return !installed_copies(base, "c0.0.14a_08").is_empty()
            || atlas_ok(&base.join("versions").join("c0.0.14a_08").join("terrain.png"));
    }
    let game = match game {
        GameVersion::Rd131655 => GameVersion::Rd132211,
        // El jar de 0.26 no se conserva: sus texturas se leen del de 0.27.
        GameVersion::C0026 => GameVersion::C0027,
        GameVersion::Mc161607
        | GameVersion::Mc161616
        | GameVersion::Mc161625
        | GameVersion::Mc161648
        | GameVersion::C003a
        | GameVersion::C009a
        | GameVersion::C010a
        | GameVersion::C0012a
        | GameVersion::C0012a01
        | GameVersion::C0012a02
        | GameVersion::C0012a03 => GameVersion::C0011a,
        GameVersion::C0013a => GameVersion::C0013a03,
        g => g,
    };
    version_file_ids(game).into_iter().any(|id| {
        !installed_copies(base, id).is_empty()
            || atlas_ok(&base.join("versions").join(id).join("terrain.png"))
    })
}

// ---------------------------------------------------------------------- worlds
// Each build saves its own level.dat. They used to share the one next to the
// executable, but the two families write different block ids in the same 4 MiB
// array, so a world from one was read by the other as a field of stone.
const WORLD_BYTES: usize = 256 * 256 * 64;

fn worlds_root() -> PathBuf {
    data_dir().unwrap_or_default().join("worlds")
}

fn world_dir(game: GameVersion) -> PathBuf {
    worlds_root().join(game.id())
}

/// The instance's own world folder. Default instances reuse the version id, so
/// worlds saved before instances existed land in the right place.
fn instance_dir(inst: &Instance) -> PathBuf {
    inst.dir
        .clone()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| worlds_root().join(&inst.id))
}

/// Deleting an instance keeps its world folder on disk, so an id is only free
/// when no live instance uses it AND its default folder is not there either. A
/// reused id would make the new instance open the world of the deleted one.
fn instance_id_is_free(instances: &[Instance], root: &Path, id: &str) -> bool {
    !instances.iter().any(|i| i.id == id) && !root.join(id).exists()
}

/// First free id for a new instance of `game`. The ten default instances own
/// their build id while they exist; afterwards new copies get `<id>-2`, `-3`...
fn unique_instance_id_in(instances: &[Instance], game: GameVersion, root: &Path) -> String {
    let base = game.id();
    if instance_id_is_free(instances, root, base) {
        return base.to_string();
    }
    let mut n = 2;
    loop {
        let id = format!("{base}-{n}");
        if instance_id_is_free(instances, root, &id) {
            return id;
        }
        n += 1;
    }
}

fn unique_instance_id(instances: &[Instance], game: GameVersion) -> String {
    unique_instance_id_in(instances, game, &worlds_root())
}

/// The shared world older versions left next to the executables: copy it once to
/// the build that can read it, never to all six.
fn migrate_old_world(game: GameVersion, exe_dir: Option<&Path>, dir: &Path) {
    let dest = dir.join("level.dat");
    if dest.exists() {
        return;
    }
    let Some(parent) = exe_dir else { return };
    let src = parent.join("level.dat");
    if !src.exists() {
        return;
    }
    let marker = parent.join("level.dat.migrated");
    if marker.exists() {
        return;
    }
    let Some(legacy) = world_looks_legacy(&src) else { return };
    let owner = if legacy { GameVersion::Rd20090515 } else { GameVersion::Rd132211 };
    if owner != game {
        return;
    }
    if std::fs::copy(&src, &dest).is_ok() {
        let _ = std::fs::write(marker, b"migrated by Rustium 0.1.15\n");
    }
}

/// The A-family only writes ids 0 and 1; the legacy family adds grass, dirt,
/// brick, wood and bush. Anything above 1 belongs to the legacy format.
fn world_looks_legacy(path: &Path) -> Option<bool> {
    let file = std::fs::File::open(path).ok()?;
    let mut data = Vec::with_capacity(WORLD_BYTES + 1);
    GzDecoder::new(std::io::BufReader::new(file))
        .take((WORLD_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() != WORLD_BYTES {
        return None;
    }
    Some(data.iter().any(|&b| b > 1))
}

// ---------------------------------------------------------------------- game

fn launch_game(atlas: Option<&Path>, t: &Texts, opts: &Options) -> R<()> {
    let evento = evento_disponible()
        && opts
            .rustium_archivo
            .as_ref()
            .map_or(false, |a| a.es_evento());
    let game = if evento { GameVersion::C0030S } else { opts.game };
    if evento {
        instalar_version_evento(opts.rustium_archivo.as_ref())?;
    }
    let exe = find_game(t, game, evento)?;
    let extras = Extras {
        red: RedOpts::from_opts(opts),
        evento,
        ..Default::default()
    };
    start_game(
        &exe,
        t,
        game,
        &world_dir(game),
        true,
        extras,
        atlas,
        opts.lang,
    )
}

fn launch_instance(atlas: Option<&Path>, t: &Texts, inst: &Instance, opts: &Options) -> R<()> {
    let evento = evento_disponible() && inst.evento && inst.game == GameVersion::C0030S;
    let exe = find_game(t, inst.game, evento)?;
    let skins = SkinStore::load();
    let skin_soportada = inst.game.supports_skin();
    start_game(
        &exe,
        t,
        inst.game,
        &instance_dir(inst),
        false,
        Extras {
            coords: inst.coords,
            shots: inst.shots,
            fullscreen: inst.fullscreen,
            g_repeat: inst.g_repeat && inst.game.supports_g_repeat(),
            alt_mobs: inst.alt_mobs && inst.game.supports_alt_mobs(),
            width: inst.width,
            height: inst.height,
            // La skin activa de la pestana Skins es la unica que se aplica.
            skin: skins.active_path().filter(|_| skin_soportada),
            red: RedOpts::from_opts(opts),
            evento,
        },
        atlas,
        opts.lang,
    )
}

fn start_game(
    exe: &Path,
    t: &Texts,
    game: GameVersion,
    game_dir: &Path,
    migrate: bool,
    extras: Extras,
    atlas: Option<&Path>,
    lang: Lang,
) -> R<()> {
    say!();
    say!("{}", fill(&t.starting, "{path}", &exe.display().to_string()));
    let mut cmd = std::process::Command::new(exe);
    // The world lives in its own folder under the launcher's data directory, so
    // the instances and builds cannot read each other's level.dat.
    std::fs::create_dir_all(game_dir)
        .map_err(|e| format!("cannot create the world folder {}: {e}", game_dir.display()))?;
    if migrate {
        migrate_old_world(game, exe.parent(), game_dir);
    }
    cmd.current_dir(game_dir);
    // The game writes the F2 card in the launcher's language and can show the
    // build it is running in Discord without knowing the launcher's types.
    cmd.env("RUSTIUM_LANG", lang.code());
    cmd.env("RUSTIUM_GAME_VERSION", game.id());
    if extras.evento && game == GameVersion::C0030S {
        cmd.env("RD_EVENTO", "1");
    } else {
        cmd.env_remove("RD_EVENTO");
    }
    // Texturas: el interruptor manda. Encendido, el juego lee los jars de
    // Minecraft (importados o de .minecraft); apagado, usa las texturas
    // propias de Rustium y no se le pasa ninguna ruta de atlas.
    let usar_jar = importar::activo();
    cmd.env("RD_IMPORTADOS", if usar_jar { "1" } else { "0" });
    if usar_jar {
        // Each build reads its own terrain.png from its own jar; only the
        // original rd-132211 port takes the atlas the picker detected by hand.
        if let (Some(r), GameVersion::Rd132211) = (atlas, game) {
            cmd.env("RD_ATLAS", r);
        } else {
            cmd.env_remove("RD_ATLAS");
        }
    } else {
        cmd.env_remove("RD_ATLAS");
    }
    if extras.coords && game.supports_coords() {
        cmd.env("RD_F3_COORDS", "1");
    }
    if extras.shots && game.supports_shots() {
        cmd.env("RD_F2_SHOTS", "1");
    }
    if extras.fullscreen && game.supports_fullscreen() {
        cmd.env("RD_F11_FULLSCREEN", "1");
    }
    if extras.g_repeat && game.supports_g_repeat() {
        cmd.env("RD_G_REPEAT", "1");
    }
    if extras.alt_mobs && game.supports_alt_mobs() {
        cmd.env("RD_MOBS_ALT", "1");
    }
    if extras.width > 0 {
        cmd.env("RD_WIDTH", extras.width.to_string());
    }
    if extras.height > 0 {
        cmd.env("RD_HEIGHT", extras.height.to_string());
    }
    if let (Some(skin), true) = (&extras.skin, game.supports_skin()) {
        cmd.env("RD_SKIN", skin);
        if let Some(model) = SkinStore::load().active_model() {
            cmd.env("RD_SKIN_MODEL", model.key());
        }
    }
    // Red y nombre del jugador: el modo manda y limpia cualquier variable
    // heredada para que "Un jugador" no se cuele en una partida en red.
    match extras.red.modo.as_str() {
        "host" => {
            cmd.env("RD_RED", "host");
            cmd.env_remove("RD_RED_IP");
        }
        "join" => {
            cmd.env("RD_RED", "join");
            if extras.red.ip.is_empty() {
                cmd.env_remove("RD_RED_IP");
            } else {
                cmd.env("RD_RED_IP", &extras.red.ip);
            }
        }
        _ => {
            cmd.env_remove("RD_RED");
            cmd.env_remove("RD_RED_IP");
        }
    }
    if extras.red.nombre.is_empty() {
        cmd.env_remove("RD_NOMBRE");
    } else {
        cmd.env("RD_NOMBRE", &extras.red.nombre);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("could not start the game: {e}"))?;
    // The launcher is the foreground window and Windows does not let a new
    // process steal that spot by itself: bring the game's window forward from
    // the process that still owns the foreground, then wait for it to exit.
    #[cfg(windows)]
    {
        let pid = child.id();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while std::time::Instant::now() < until {
            if enfocar_ventana(pid) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("could not start the game: {e}"))?;
    say!("{}", fill(&t.game_exited, "{status}", &status.to_string()));
    Ok(())
}

/// Brings the game window of `pid` to the front. The launcher is allowed to do
/// this because it is still the foreground process; the child is not.
#[cfg(windows)]
fn enfocar_ventana(pid: u32) -> bool {
    use std::ffi::c_void;
    type Hwnd = *mut c_void;

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(Hwnd, isize) -> i32, lparam: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: Hwnd, pid: *mut u32) -> u32;
        fn IsWindowVisible(hwnd: Hwnd) -> i32;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    }

    extern "system" fn buscar(hwnd: Hwnd, lparam: isize) -> i32 {
        let datos = unsafe { &mut *(lparam as *mut (u32, Hwnd)) };
        let mut ventana_pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut ventana_pid) };
        if ventana_pid == datos.0 && unsafe { IsWindowVisible(hwnd) } != 0 {
            datos.1 = hwnd;
            return 0;
        }
        1
    }

    let mut datos: (u32, Hwnd) = (pid, std::ptr::null_mut());
    unsafe {
        EnumWindows(buscar, &mut datos as *mut _ as isize);
        if datos.1.is_null() {
            return false;
        }
        ShowWindow(datos.1, 9); // SW_RESTORE
        SetForegroundWindow(datos.1);
    }
    true
}

// ------------------------------------------------- measuring the Java original

/// The middle value: steadier than an average when one reading catches a hitch.
fn median(v: &mut [u32]) -> u32 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn mc_home() -> PathBuf {
    // Misma deteccion que el resto del launcher: `%APPDATA%\.minecraft` en
    // Windows, `~/.minecraft` en Linux y macOS, o lo que diga `RUSTIUM_MC`.
    minecraft_dir().unwrap_or_default()
}

fn walk_collect(dir: &Path, keep: &dyn Fn(&str) -> bool, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() {
            if let Some(n) = p.file_name().and_then(|f| f.to_str()) {
                if keep(n) {
                    out.push(p);
                }
            }
        } else if p.is_dir() {
            walk_collect(&p, keep, depth - 1, out);
        }
    }
}

/// El nombre del ejecutable de la JVM en este sistema.
fn java_exe() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

/// Any installed JVM, preferring Java 8 because the 2010 game was built for it.
fn find_java() -> Option<PathBuf> {
    if let Ok(j) = std::env::var("RUSTIUM_JAVA") {
        let p = PathBuf::from(j);
        if p.exists() {
            return Some(p);
        }
    }
    // JAVA_HOME vale en cualquier sistema: es lo que el jugador ya tiene puesto
    // para compilar o para otro launcher. No se devuelve tal cual: primero se
    // recogen todas las JVM instaladas, porque la preferencia es el JDK 8 y un
    // JAVA_HOME moderno la tapaba.
    let java_home = std::env::var("JAVA_HOME").ok().and_then(|home| {
        let exe = Path::new(&home).join("bin").join(java_exe());
        exe.exists().then_some(exe)
    });
    let mut found = Vec::new();
    // Delante de las escaneadas: si ninguna es la 8, gana JAVA_HOME, y si alguna
    // lo es, el orden por version la pone primera igualmente.
    found.extend(java_home);
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        let Ok(base) = std::env::var(var) else { continue };
        let base = PathBuf::from(base);
        for vendor in ["Eclipse Adoptium", "Java", "Zulu", "BellSoft", "Microsoft"] {
            let Ok(rd) = std::fs::read_dir(base.join(vendor)) else { continue };
            for e in rd.flatten() {
                let exe = e.path().join("bin").join(java_exe());
                if exe.exists() {
                    found.push(exe);
                }
            }
        }
    }
    // Fuera de Windows no existen ProgramFiles/LOCALAPPDATA y la JVM esta en
    // carpetas fijas: sin esto la mitad Java del bench no encontraba nada.
    #[cfg(target_os = "macos")]
    {
        for base in [
            "/Library/Java/JavaVirtualMachines",
            "/System/Library/Java/JavaVirtualMachines",
        ] {
            if let Ok(rd) = std::fs::read_dir(base) {
                for e in rd.flatten() {
                    let exe = e
                        .path()
                        .join("Contents")
                        .join("Home")
                        .join("bin")
                        .join("java");
                    if exe.exists() {
                        found.push(exe);
                    }
                }
            }
        }
        // El stub de /usr/bin/java resuelve la JVM del sistema.
        let sys = PathBuf::from("/usr/bin/java");
        if sys.exists() {
            found.push(sys);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(rd) = std::fs::read_dir("/usr/lib/jvm") {
            for e in rd.flatten() {
                let exe = e.path().join("bin").join("java");
                if exe.exists() {
                    found.push(exe);
                }
            }
        }
    }
    found.sort_by_key(|p| {
        let s = p.display().to_string().to_lowercase();
        let eight = s.contains("jdk-8") || s.contains("jdk8") || s.contains("1.8") || s.contains("zulu-8");
        if eight { 0 } else { 1 }
    });
    found.into_iter().next()
}

/// The benchmark agent rides inside the launcher and is written out on demand.
fn agent_jar() -> Option<PathBuf> {
    let bytes: &[u8] = include_bytes!("../../assets/rustbench.jar");
    let dir = data_dir()?.join("bench");
    std::fs::create_dir_all(&dir).ok()?;
    let dst = dir.join("rustbench.jar");
    // Always rewritten: this file is loaded as a Java agent, so a copy left on
    // disk by anybody else is never trusted, even at the same size.
    std::fs::write(&dst, bytes).ok()?;
    Some(dst)
}

/// Runs the player's own rd-132211 jar for a few seconds with the agent attached
/// and returns the settled frame rate. Nothing from Mojang is bundled: the jar is
/// read from the copy the player already has.
fn measure_java() -> Option<u32> {
    let mc = mc_home();
    let java = find_java()?;
    // Several hash folders under bin/ carry a lwjgl64.dll; only the complete set
    // links, so take the folder with the most native libraries.
    let mut dlls = Vec::new();
    walk_collect(&mc, &|n| n.eq_ignore_ascii_case("lwjgl64.dll"), 8, &mut dlls);
    let natives = dlls
        .iter()
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .map(|d| {
            let n = std::fs::read_dir(&d)
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| e.path().extension().is_some_and(|x| x == "dll"))
                        .count()
                })
                .unwrap_or(0);
            (n, d)
        })
        .max_by_key(|(n, _)| *n)?
        .1;

    let game = mc
        .join("versions")
        .join(GAME_VERSION)
        .join(format!("{GAME_VERSION}.jar"));
    if !game.exists() {
        return None;
    }
    let agent = agent_jar()?;
    let mut libs = Vec::new();
    walk_collect(
        &mc.join("libraries"),
        &|n| {
            (n.starts_with("lwjgl-2") || n.starts_with("lwjgl_util-2") || n.starts_with("jinput-"))
                && n.ends_with(".jar")
        },
        9,
        &mut libs,
    );
    if libs.is_empty() {
        return None;
    }
    let mut cp = vec![agent.display().to_string(), game.display().to_string()];
    cp.extend(libs.iter().map(|p| p.display().to_string()));
    let cp_debug = cp.join(";");

    // A clean world for the benchmark: the game writes level.dat next to its
    // working folder, so a temp one keeps the player's own world untouched and
    // always starts at the spawn point looking at the horizon.
    let world = data_dir()?.join("bench").join("world");
    let _ = std::fs::remove_dir_all(&world);
    std::fs::create_dir_all(&world).ok()?;
    {
        let data = std::fs::read(&game).ok()?;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).ok()?;
        let mut entry = zip.by_name("terrain.png").ok()?;
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut out).ok()?;
        std::fs::write(world.join("terrain.png"), out).ok()?;
    }

    let mut child = match std::process::Command::new(&java)
        .arg(format!("-javaagent:{}", agent.display()))
        .arg(format!("-Drustium.spawn={BENCH_SPAWN}"))
        .arg(format!("-Djava.library.path={}", natives.display()))
        .arg("-cp")
        .arg(&cp_debug)
        .arg("com.mojang.rubydung.RubyDung")
        .current_dir(&world)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return None,
    };

    let errs = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    if let Some(mut e) = child.stderr.take() {
        let buf = errs.clone();
        std::thread::spawn(move || {
            use std::io::Read;
            let mut s = String::new();
            let _ = e.read_to_string(&mut s);
            if let Ok(mut b) = buf.lock() {
                *b = s;
            }
        });
    }

    let pid = child.id();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(10));
        // El bench mata su Java si se cuelga. `taskkill` es de Windows; en
        // Linux y macOS vale `kill`, que esta en cualquier sistema POSIX.
        #[cfg(windows)]
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/F"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        #[cfg(not(windows))]
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });

    let mut vals: Vec<u32> = Vec::new();
    if let Some(out) = child.stdout.take() {
        use std::io::BufRead;
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(v) = line.strip_prefix("RUSTIUM_FPS=") {
                if let Ok(v) = v.trim().parse::<u32>() {
                    vals.push(v);
                }
            }
            if vals.len() >= 16 {
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    // The throwaway world goes away with everything the game wrote in it.
    let _ = std::fs::remove_dir_all(&world);
    if vals.is_empty() {
        // Leave a short trace of what went wrong, for support and diagnosis.
        let why = errs.lock().map(|s| s.clone()).unwrap_or_default();
        let dir = data_dir().unwrap_or_default().join("bench");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(
            dir.join("last.log"),
            format!(
                "java: {}\nnatives: {}\ngame: {}\ncompil:\n{}\nsalida:\n{}",
                java.display(),
                natives.display(),
                game.display(),
                cp_debug,
                why
            ),
        );
        return None;
    }
    // The last eight readings, with the JIT warm and the window settled.
    let start = (vals.len() - 8).max(vals.len() / 2);
    let mut tail = vals[start..].to_vec();
    Some(median(&mut tail))
}

fn find_game(t: &Texts, game: GameVersion, evento: bool) -> R<PathBuf> {
    // La instancia del evento siempre usa su ejecutable exclusivo, aunque ya
    // hayan pasado los 90 minutos de la ventana del evento.
    if evento && game == GameVersion::C0030S {
        if let Some(p) = exe_evento() {
            return Ok(p);
        }
        return Err(fill(
            &fill(&t.no_game, "{name}", EXE_EVENTO),
            "{version}",
            EVENTO_NOMBRE,
        ));
    }
    let name = game.exe();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            candidates.push(d.join(name));
            // target/x86_64-pc-windows-gnu/release/rustium.exe -> project root
            if let Some(root) = d.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                candidates.push(root.join("target").join("x86_64-pc-windows-gnu").join("release").join(name));
                candidates.push(root.join("target").join("release").join(name));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("target").join("x86_64-pc-windows-gnu").join("release").join(name));
        candidates.push(cwd.join("target").join("release").join(name));
        candidates.push(cwd.join(name));
    }
    candidates
        .into_iter()
        .find(|c| c.exists())
        .ok_or_else(|| fill(&fill(&t.no_game, "{name}", name), "{version}", ""))
}

// ------------------------------------------------------- arranque del launcher
//
// La R del arranque se define una sola vez, como una lista de piezas. La
// ventana las pinta con egui y el modo captura las rasteriza a PNG, asi que el
// fotograma del archivo y el de la pantalla salen de la misma lista. Nada de
// esto necesita una ventana.

/// Una pieza del arranque, en pixeles del lienzo.
#[derive(Clone, Copy)]
enum Pieza {
    Recto { r: [f32; 4], color: [u8; 4] },
    Trazo { a: [f32; 2], b: [f32; 2], grosor: f32, color: [u8; 4], redondo: bool },
    /// Cuadro de pixel art: se pinta sin suavizado, alineado a la rejilla.
    Pixel { x: f32, y: f32, lado: f32, color: [u8; 4] },
    /// Rectangulo con esquinas redondeadas y color plano.
    Redondo { r: [f32; 4], radio: f32, color: [u8; 4] },
}

/// Segundos que dura el arranque entero.
const ARRANQUE_TOTAL: f32 = 2.0;
/// Lo que tarda la letra en asentarse desde su tamano de entrada al final.
const ASIENTO_DURACION: f32 = 0.18;
/// Destello y chispas del golpe de entrada.
const DESTELLO_DURACION: f32 = 0.13;
/// Inicio del glow diagonal y lo que tarda en cruzar la letra.
const BARRIDO_INICIO: f32 = 0.92;
const BARRIDO_DURACION: f32 = 0.60;

pub const R_MAGENTA: [f32; 3] = [1.0, 0.239, 0.573];
pub const R_CLARO: [f32; 3] = [1.0, 0.93, 0.97];
pub const CHISPA: [f32; 3] = [0.66, 0.92, 1.0];

pub fn rgba(c: [f32; 3], a: f32) -> [u8; 4] {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [
        f(c[0]),
        f(c[1]),
        f(c[2]),
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn mezcla(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Glifo R de PressStart2P, la fuente del wordmark "RUSTIUM": 7x7 pixeles,
/// sacado del TTF que carga el launcher. La animacion usa esta misma rejilla,
/// sin trazos redondeados ni suavizado.
const R_GLIFO: [&str; 7] = [
    "######.",
    "##...##",
    "##...##",
    "##..###",
    "#####..",
    "##.###.",
    "##..###",
];

fn r_pixel(x: i32, y: i32) -> bool {
    if !(0..7).contains(&x) || !(0..7).contains(&y) {
        return false;
    }
    R_GLIFO[y as usize].as_bytes()[x as usize] == b'#'
}

/// Tamano de celda del glifo: entero y par. El glifo mide 7 celdas, asi que
/// con celda par el ancho tambien es par y el centro cae en un pixel: los dos
/// margenes laterales miden lo mismo, tambien en el impacto.
fn celda_r(lado: f32) -> f32 {
    let mut cell = (lado / 7.0).round().max(1.0);
    if (cell as i64) % 2 != 0 {
        cell += 1.0;
    }
    cell
}

/// Rejilla de la letra en el lienzo: tamano de celda entero y esquina alineada,
/// para que cada cuadro caiga en pixeles enteros y no se suavice. `x0` se saca
/// del centro del lienzo, no de un borde.
fn rejilla_r(lado: f32, cx: f32, base: f32) -> (f32, f32, f32) {
    let cell = celda_r(lado);
    let lado = cell * 7.0;
    let x0 = (cx - lado * 0.5).round();
    let y0 = (base - lado).round();
    (cell, x0, y0)
}


/// R blanca del icono, en pixeles alineados a la rejilla del glifo.
fn letra_blanca(v: &mut Vec<Pieza>, x0: f32, y0: f32, cell: f32, alfa: f32) {
    for gy in 0..7 {
        for gx in 0..7 {
            if r_pixel(gx, gy) {
                v.push(Pieza::Pixel {
                    x: x0 + gx as f32 * cell,
                    y: y0 + gy as f32 * cell,
                    lado: cell,
                    color: rgba([1.0, 0.985, 0.995], alfa),
                });
            }
        }
    }
}

/// Destello del borde: rayos cortos que salen del contorno de la letra hacia
/// fuera, como el golpe de un rotulo contra la pantalla.
fn destello_borde(v: &mut Vec<Pieza>, centro: [f32; 2], lado: f32, fuerza: f32) {
    if fuerza <= 0.0 {
        return;
    }
    let mut h = 0x9e37_79b9u32;
    let mut azar = move || {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        (h >> 8) as f32 / 16_777_216.0
    };
    let radio = lado * 0.5;
    for i in 0..14 {
        let ang = i as f32 * std::f32::consts::TAU / 14.0 + (azar() - 0.5) * 0.30;
        let a = [centro[0] + ang.cos() * radio, centro[1] + ang.sin() * radio];
        let largo = radio * (0.10 + 0.22 * azar());
        let b = [a[0] + ang.cos() * largo, a[1] + ang.sin() * largo];
        let fino = 1.6 + 1.2 * azar();
        v.push(Pieza::Trazo {
            a,
            b,
            grosor: fino * 3.2,
            color: rgba(mezcla(R_MAGENTA, [1.0, 1.0, 1.0], 0.45), fuerza * 0.15),
            redondo: true,
        });
        v.push(Pieza::Trazo {
            a,
            b,
            grosor: fino,
            color: rgba(R_CLARO, (fuerza * 0.95).min(1.0)),
            redondo: true,
        });
    }
}

/// Shine diagonal recortado al icono. La franja va a 45 grados, es estrecha y
/// deja una cola suave; se recorta con la silueta redondeada de la pastilla
/// para que el brillo no se salga por las esquinas.
fn brillo_tile(v: &mut Vec<Pieza>, tx: f32, ty: f32, tf: f32, radio: f32, avance: f32, alfa: f32) {
    let avance = avance.clamp(0.0, 1.0);
    let n = std::f32::consts::FRAC_1_SQRT_2;
    let p_lo = (tx + ty) * n;
    let diagonal = tf * std::f32::consts::SQRT_2;
    let mitad = tf * 0.19;
    let media_s = mitad / diagonal;
    let s_centro = -media_s + (1.0 + 2.0 * media_s) * avance;
    let color = [1.0, 0.965, 0.995];
    let paso = 2.0f32;
    let mut y = ty;
    while y < ty + tf {
        let yc = y + 0.5;
        let mut izq = tx;
        let mut der = tx + tf;
        if yc < ty + radio {
            let dy = (ty + radio) - yc;
            let inset = radio - (radio * radio - dy * dy).max(0.0).sqrt();
            izq = izq.max(tx + inset);
            der = der.min(tx + tf - inset);
        } else if yc > ty + tf - radio {
            let dy = yc - (ty + tf - radio);
            let inset = radio - (radio * radio - dy * dy).max(0.0).sqrt();
            izq = izq.max(tx + inset);
            der = der.min(tx + tf - inset);
        }
        let x_c = (p_lo + s_centro * diagonal) / n - yc;
        let ancho = mitad / n;
        let xa = (x_c - ancho).max(izq);
        let xb = (x_c + ancho).min(der);
        let mut x = xa;
        while x < xb {
            let trozo = (xb - x).min(paso);
            let px = x + trozo * 0.5;
            let s = ((px + yc) * n - p_lo) / diagonal;
            let d = s - s_centro;
            let banda = if d.abs() < media_s {
                (1.0 - (d / media_s).powi(2)).powf(1.6)
            } else {
                0.0
            };
            let cola = if s < s_centro {
                0.12 * ((s - (s_centro - 0.45)) / 0.45).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let a = ((banda * 0.85 + cola) * alfa).min(alfa);
            if a > 0.004 {
                v.push(Pieza::Recto {
                    r: [x, y, trozo, 1.0],
                    color: rgba(color, a),
                });
            }
            x += paso;
        }
        y += 1.0;
    }
}

/// La escena del arranque en el instante `t`, con la opacidad general `out`.
/// El logo es el icono original: pastilla rosa redondeada con la R blanca en
/// pixeles. Conserva la entrada con golpe, el destello, los rayos y el brillo
/// diagonal, pero sin el halo oscuro que engordaba la letra.
pub fn escena_arranque(t: f32, out: f32, w: f32, h: f32) -> Vec<Pieza> {
    let out = out.clamp(0.0, 1.0);
    let mut v = Vec::new();
    v.push(Pieza::Recto {
        r: [0.0, 0.0, w, h],
        color: rgba([0.0, 0.0, 0.0], out),
    });
    if out <= 0.0 {
        return v;
    }
    // Entrada: el icono aparece ya en el centro de la pantalla, un 30 % mas
    // grande, y en 0,18 s se asienta en su tamano final.
    let lado_final = (w.min(h) * 0.20).max(64.0);
    let asentar = (t / ASIENTO_DURACION).clamp(0.0, 1.0);
    let escala = 1.0 + 0.30 * (1.0 - asentar).powi(3);
    let lado = lado_final * escala;
    let cell = celda_r(lado);
    // Centro exacto de la ventana: la rejilla se alinea por el centro.
    let cx = w * 0.5;
    // Temblor corto del golpe: 2-3 px, solo en vertical, y se apaga en 0,3 s.
    let temblor = if t < 0.30 {
        (2.5 * (t * 58.0).sin() * (-t * 20.0).exp()).round()
    } else {
        0.0
    };
    // La R (7x7 celdas) queda centrada en los dos ejes.
    let base = (h * 0.5 + cell * 3.5 + temblor).round();
    let (_, x0, y0) = rejilla_r(cell * 7.0, cx, base);
    // Pastilla: 14 celdas de lado (la R ocupa la mitad, como en el icono).
    let tf = cell * 14.0;
    let radio = tf * 0.17;
    let tx = (cx - tf * 0.5).round();
    let ty = ((base - cell * 3.5) - tf * 0.5).round();

    // Destello del golpe: la pastilla se enciende casi blanca un instante y el
    // borde suelta rayos cortos hacia fuera. Se apaga en 0,13 s.
    let destello = if t < DESTELLO_DURACION {
        let k = 1.0 - (t / DESTELLO_DURACION).clamp(0.0, 1.0);
        Some(k)
    } else {
        None
    };

    v.push(Pieza::Redondo {
        r: [tx, ty, tf, tf],
        radio,
        color: rgba(R_MAGENTA, out),
    });
    if let Some(k) = destello {
        v.push(Pieza::Redondo {
            r: [tx, ty, tf, tf],
            radio,
            color: rgba([1.0, 0.96, 0.99], out * 0.48 * k * k),
        });
    }
    letra_blanca(&mut v, x0, y0, cell, out);
    if let Some(k) = destello {
        destello_borde(&mut v, [cx, base - cell * 3.5], tf * 1.08, out * k);
    }

    // Glow diagonal: cruza la pastilla de una esquina a la contraria y deja el
    // neon encendido por detras hasta que la cortina se desvanece.
    if t > BARRIDO_INICIO {
        let avance = ((t - BARRIDO_INICIO) / BARRIDO_DURACION).clamp(0.0, 1.0);
        brillo_tile(&mut v, tx, ty, tf, radio, avance, out);
    }
    v
}

// ------------------------------------------------- arranque: modo captura PNG

/// Rasteriza las piezas a RGBA con supermuestreo, para que los bordes no
/// queden escalonados.
pub fn rasteriza(piezas: &[Pieza], w: u32, h: u32) -> Vec<u8> {
    let ss = 2usize;
    let (aw, ah) = (w as usize * ss, h as usize * ss);
    let mut px = vec![[0.0f32; 4]; aw * ah];
    let mut pinta = |x: usize, y: usize, c: [f32; 4], cov: f32| {
        if x >= aw || y >= ah || cov <= 0.0 {
            return;
        }
        let d = &mut px[y * aw + x];
        let a = c[3] * cov;
        d[0] = c[0] * a + d[0] * (1.0 - a);
        d[1] = c[1] * a + d[1] * (1.0 - a);
        d[2] = c[2] * a + d[2] * (1.0 - a);
        d[3] = a + d[3] * (1.0 - a);
    };
    for p in piezas {
        match *p {
            Pieza::Recto { r, color } => {
                let c = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ];
                let x0 = (r[0] * ss as f32).floor().max(0.0) as usize;
                let y0 = (r[1] * ss as f32).floor().max(0.0) as usize;
                let x1 = ((r[0] + r[2]) * ss as f32).ceil().max(0.0) as usize;
                let y1 = ((r[1] + r[3]) * ss as f32).ceil().max(0.0) as usize;
                for y in y0..y1.min(ah) {
                    for x in x0..x1.min(aw) {
                        // Cobertura analitica del rectangulo en este pixel.
                        let cx = (x as f32 + 0.5) / ss as f32;
                        let cy = (y as f32 + 0.5) / ss as f32;
                        // Cobertura real: solape del subpixel con el rectangulo.
                        let hw = 0.5 / ss as f32;
                        let ox = ((r[0] + r[2]).min(cx + hw) - r[0].max(cx - hw)).max(0.0);
                        let oy = ((r[1] + r[3]).min(cy + hw) - r[1].max(cy - hw)).max(0.0);
                        let cov = (ox * ss as f32).min(1.0) * (oy * ss as f32).min(1.0);
                        pinta(x, y, c, cov);
                    }
                }
            }
            Pieza::Pixel { x, y, lado, color } => {
                let col = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ];
                // Sin cobertura fraccionaria: el cuadro entero o nada.
                let x0 = (x.round().max(0.0) as usize) * ss;
                let y0 = (y.round().max(0.0) as usize) * ss;
                let x1 = ((x + lado).round().max(0.0) as usize) * ss;
                let y1 = ((y + lado).round().max(0.0) as usize) * ss;
                for yy in y0..y1.min(ah) {
                    for xx in x0..x1.min(aw) {
                        pinta(xx, yy, col, 1.0);
                    }
                }
            }
            Pieza::Redondo { r, radio, color } => {
                let col = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ];
                let x0 = (r[0] * ss as f32).floor().max(0.0) as usize;
                let y0 = (r[1] * ss as f32).floor().max(0.0) as usize;
                let x1 = (((r[0] + r[2]) * ss as f32).ceil().max(0.0) as usize).min(aw);
                let y1 = (((r[1] + r[3]) * ss as f32).ceil().max(0.0) as usize).min(ah);
                let radio = radio.min(r[2] * 0.5).min(r[3] * 0.5).max(0.0);
                let (cx, cy) = (r[0] + r[2] * 0.5, r[1] + r[3] * 0.5);
                let (hx, hy) = ((r[2] * 0.5 - radio).max(0.0), (r[3] * 0.5 - radio).max(0.0));
                for y in y0..y1 {
                    for x in x0..x1 {
                        let qx = (x as f32 + 0.5) / ss as f32;
                        let qy = (y as f32 + 0.5) / ss as f32;
                        let dx = (qx - cx).abs() - hx;
                        let dy = (qy - cy).abs() - hy;
                        let sd = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt()
                            + dx.max(dy).min(0.0)
                            - radio;
                        let cov = (0.5 - sd * ss as f32).clamp(0.0, 1.0);
                        if cov > 0.0 {
                            pinta(x, y, col, cov);
                        }
                    }
                }
            }
            Pieza::Trazo { a, b, grosor, color, redondo } => {
                let col = [
                    color[0] as f32 / 255.0,
                    color[1] as f32 / 255.0,
                    color[2] as f32 / 255.0,
                    color[3] as f32 / 255.0,
                ];
                let r = grosor * 0.5;
                let x0 = ((a[0].min(b[0]) - r - 1.0) * ss as f32).floor().max(0.0) as usize;
                let y0 = ((a[1].min(b[1]) - r - 1.0) * ss as f32).floor().max(0.0) as usize;
                let x1 = ((a[0].max(b[0]) + r + 1.0) * ss as f32).ceil().max(0.0) as usize;
                let y1 = ((a[1].max(b[1]) + r + 1.0) * ss as f32).ceil().max(0.0) as usize;
                let (vx, vy) = (b[0] - a[0], b[1] - a[1]);
                let l2 = (vx * vx + vy * vy).max(0.0001);
                for y in y0..y1.min(ah) {
                    for x in x0..x1.min(aw) {
                        let qx = (x as f32 + 0.5) / ss as f32;
                        let qy = (y as f32 + 0.5) / ss as f32;
                        let t = ((qx - a[0]) * vx + (qy - a[1]) * vy) / l2;
                        let px_ = a[0] + vx * t.clamp(0.0, 1.0);
                        let py_ = a[1] + vy * t.clamp(0.0, 1.0);
                        let d = ((qx - px_).powi(2) + (qy - py_).powi(2)).sqrt();
                        let cov = if redondo || (t > 0.0 && t < 1.0) {
                            (r - d + 0.5).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        pinta(x, y, col, cov);
                    }
                }
            }
        }
    }
    // Baja de 2x a 1x promediando, y pasa a bytes.
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let mut acc = [0.0f32; 4];
            for dy in 0..ss {
                for dx in 0..ss {
                    let p = px[(y * ss + dy) * aw + x * ss + dx];
                    for i in 0..4 {
                        acc[i] += p[i];
                    }
                }
            }
            let n = (ss * ss) as f32;
            let o = (y * w as usize + x) * 4;
            // El fondo es negro solido: el PNG va opaco.
            for i in 0..3 {
                let v = (acc[i] / n).clamp(0.0, 1.0);
                out[o + i] = (v * 255.0).round() as u8;
            }
            out[o + 3] = 255;
        }
    }
    out
}

fn guardar_png(ruta: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(dir) = ruta.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let f = std::fs::File::create(ruta).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())?;
    Ok(())
}

/// Modo captura: escribe el arranque a PNG, sin abrir ventana.
///   RUSTIUM_ARRANQUE_PNG=<carpeta>   [RUSTIUM_ARRANQUE_T=0.3,0.46,...]
pub fn arranque_a_png(dir: &str, w: u32, h: u32) -> Result<(), String> {
    let tiempos: Vec<f32> = std::env::var("RUSTIUM_ARRANQUE_T")
        .map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect())
        .unwrap_or_else(|_| vec![0.30, 0.46, 0.62, 1.12, 1.62, 1.98]);
    for (i, t) in tiempos.iter().enumerate() {
        let out = if *t >= ARRANQUE_TOTAL - 0.22 {
            ((ARRANQUE_TOTAL - *t) / 0.22).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let piezas = escena_arranque(*t, out, w as f32, h as f32);
        let px = rasteriza(&piezas, w, h);
        let ruta = std::path::Path::new(dir).join(format!("arranque_{}_t{:04.2}.png", i + 1, t));
        guardar_png(&ruta, w, h, &px)?;
        println!("ARRANQUE {} -> {}", t, ruta.display());
    }
    Ok(())
}

// ------------------------------------------------------------------------- UI

mod ui {
    use super::*;
    use eframe::egui;
    use egui::{Color32, RichText};
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Arc;

    // Palette: deep background, a slightly lighter rail, rounded cards on top.
    const BG_TOP: Color32 = Color32::from_rgb(34, 16, 33);
    const BG_BOTTOM: Color32 = Color32::from_rgb(9, 6, 12);
    const RAIL: Color32 = Color32::from_rgb(21, 11, 22);
    // Frosted panels: enough white to read as a surface over the gradient. The
    // first pass used 10 %, and the cards dissolved into the glow; figure and
    // ground now separate without turning the window grey.
    const GLASS: Color32 = Color32::from_rgba_premultiplied(42, 42, 42, 42);
    const GLASS_HI: Color32 = Color32::from_rgba_premultiplied(58, 58, 58, 58);
    const EDGE: Color32 = Color32::from_rgba_premultiplied(66, 66, 66, 66);
    const SOFT: Color32 = Color32::from_rgb(200, 188, 202);
    const MUTED: Color32 = Color32::from_rgb(158, 144, 162);
    const MAGENTA: Color32 = Color32::from_rgb(255, 61, 146);
    /// Dorado del tema exclusivo del evento.
    const ORO: Color32 = Color32::from_rgb(255, 198, 72);
    fn acento() -> Color32 {
        if modo_evento() {
            ORO
        } else {
            MAGENTA
        }
    }
    fn acento_a(a: u8) -> Color32 {
        let c = acento();
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }
    fn seleccionado() -> Color32 {
        if modo_evento() {
            Color32::from_rgb(64, 47, 19)
        } else {
            SELECTED
        }
    }
    fn acento_hover() -> Color32 {
        if modo_evento() {
            Color32::from_rgb(255, 224, 138)
        } else {
            Color32::from_rgb(255, 96, 176)
        }
    }
    fn acento_press() -> Color32 {
        if modo_evento() {
            Color32::from_rgb(206, 140, 30)
        } else {
            Color32::from_rgb(206, 34, 116)
        }
    }
    fn acento_borde() -> Color32 {
        if modo_evento() {
            Color32::from_rgb(255, 232, 176)
        } else {
            Color32::from_rgb(255, 130, 190)
        }
    }
    /// Alto de la cabecera: la cuenta arriba a la izquierda y los idiomas a la
    /// derecha, como el launcher oficial.
    const TOP_H: f32 = 56.0;
    /// Ancho del rail lateral: el icono de cada pagina y su nombre debajo.
    const RAIL_W: f32 = 94.0;
    /// Alto de la barra inferior: perfil y version a la izquierda y el Play
    /// grande a la derecha, la disposicion del launcher original.
    const ACTION_H: f32 = 100.0;
    const GREEN: Color32 = Color32::from_rgb(120, 220, 160);
    const AMBER: Color32 = Color32::from_rgb(240, 192, 102);
    const BLUE: Color32 = Color32::from_rgb(186, 168, 255);
    const TEXT: Color32 = Color32::from_rgb(245, 238, 244);

    // Ritmo del launcher (Gestalt: proximidad y continuidad). Ninguna vista
    // inventa saltos: todo sale de esta escala.
    const GAP_XS: f32 = 4.0;
    const GAP_S: f32 = 8.0;
    const GAP_M: f32 = 14.0;
    const GAP_L: f32 = 22.0;
    /// Radio unico de las cajas grandes: tarjetas, paneles y avisos. Que todas
    /// compartan esquina y borde las hace leerse como el mismo tipo de objeto.
    const RADIUS: u8 = 16;
    const SELECTED: Color32 = Color32::from_rgb(66, 27, 52);

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Home,
        News,
        Worlds,
        Shots,
        Skins,
        Server,
        Logs,
        Settings,
    }

    /// Pagina flotante que se abre desde el pie o desde la lista de versiones.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Panel {
        Legal,
        How,
    }

    /// Las tres pantallas de instancia se pintan en el mismo sitio: lista,
    /// alta y opciones. Solo puede estar abierta una; antes una transicion
    /// dejaba dos banderas a la vez y salian dos ventanas.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum PantallaInstancia {
        Lista,
        Alta,
        Opciones,
    }

    /// One PNG saved by F2 in the game, with the instance that took it.
    struct ShotRow {
        path: PathBuf,
        label: String,
        when: Option<std::time::SystemTime>,
        size: u64,
    }

    /// Every screenshot under every instance's world folder, newest first.
    fn collect_all_shots(instances: &[Instance]) -> Vec<ShotRow> {
        let mut out = Vec::new();
        for inst in instances {
            let dir = instance_dir(inst).join("screenshots");
            let label = if inst.name == inst.game.id() {
                inst.game.id().to_string()
            } else {
                format!("{} · {}", inst.name, inst.game.id())
            };
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let path = e.path();
                let is_png = path
                    .extension()
                    .map_or(false, |x| x.eq_ignore_ascii_case("png"));
                if !is_png {
                    continue;
                }
                let Ok(meta) = e.metadata() else { continue };
                if !meta.is_file() {
                    continue;
                }
                out.push(ShotRow {
                    path,
                    label: label.clone(),
                    when: meta.modified().ok(),
                    size: meta.len(),
                });
            }
        }
        out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.path.cmp(&a.path)));
        out
    }

    /// One saved world (or the place where it would be saved) and the build that
    /// writes it.
    #[derive(Clone)]
    struct WorldRow {
        id: String,
        /// Índice de la instancia dueña, para agrupar y jugar desde su card.
        inst: usize,
        inst_name: String,
        /// Nombre visible del mundo ("Mundo 1" o el de su carpeta).
        name: String,
        game: GameVersion,
        evento: bool,
        dir: PathBuf,
        size: Option<u64>,
        modified: Option<std::time::SystemTime>,
        exe: Option<PathBuf>,
    }

    /// Mundos guardados de cada instancia: el de su carpeta (`level.dat` en la
    /// raíz) y los de subcarpetas con su propio `level.dat`. Solo se listan los
    /// que existen: una instancia sin mundos no aparece en Mundos.
    fn recoger_mundos(instances: &[Instance], t: &Texts, world_word: &str) -> Vec<WorldRow> {
        let mut out = Vec::new();
        for (idx, inst) in instances.iter().enumerate() {
            let base = instance_dir(inst);
            let exe = find_game(t, inst.game, inst.evento).ok();
            let mut push = |folder: &str, dir: PathBuf, name: String| {
                let meta = std::fs::metadata(dir.join("level.dat")).ok();
                out.push(WorldRow {
                    id: format!("{}|{}", inst.id, folder),
                    inst: idx,
                    inst_name: inst.name.clone(),
                    name,
                    game: inst.game,
                    evento: inst.evento,
                    dir,
                    size: meta.as_ref().map(|m| m.len()),
                    modified: meta.and_then(|m| m.modified().ok()),
                    exe: exe.clone(),
                });
            };
            if base.join("level.dat").exists() {
                push("", base.clone(), format!("{world_word} 1"));
            }
            let mut extras: Vec<(String, PathBuf)> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    let p = e.path();
                    if !p.is_dir() {
                        continue;
                    }
                    let Some(nombre) = p.file_name().and_then(|n| n.to_str()).map(|s| s.to_string()) else {
                        continue;
                    };
                    if nombre.starts_with('.') || nombre.eq_ignore_ascii_case("screenshots") {
                        continue;
                    }
                    if p.join("level.dat").exists() {
                        extras.push((nombre, p));
                    }
                }
            }
            extras.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
            for (nombre, p) in extras {
                push(&nombre, p, nombre.clone());
            }
        }
        out
    }

    enum ShotAction {
        Open(usize),
        Folder(usize),
    }

    /// Borra el guardado de un mundo sin tocar la instancia ni su carpeta:
    /// quitando tambien las copias .bak/.tmp/.migrated y la captura, para que
    /// el mundo no vuelva al reabrirlo.
    pub(crate) fn borrar_mundo_dir(dir: &Path) -> std::result::Result<(), String> {
        let mut fallo = None;
        for f in [
            "level.dat",
            "level.dat.bak",
            "level.dat.tmp",
            "level.dat.migrated",
            "jugador.dat",
            "screenshot.png",
        ] {
            let p = dir.join(f);
            if !p.exists() {
                continue;
            }
            if let Err(e) = std::fs::remove_file(&p) {
                fallo = Some(format!("{f}: {e}"));
            }
        }
        match fallo {
            None => Ok(()),
            Some(e) => Err(e),
        }
    }

    enum WorldAction {
        Play(usize),
        OpenDir(usize),
        Ask(usize),
        Cancel,
        Delete(usize),
    }

    enum Msg {
        Line(String),
        Done(Result<(), String>),
    }

    enum UpMsg {
        Ready(PathBuf),
        Failed(String),
    }

    enum JarMsg {
        Hecho(usize, Result<importar::Informe, String>),
    }

    #[derive(Clone, Copy)]
    enum JarAccion {
        Descargar,
        Abrir,
        Quitar,
    }

    #[derive(Clone, Copy)]
    struct ImportarTexts {
        title: &'static str,
        intro: &'static str,
        usar: &'static str,
        on: &'static str,
        off: &'static str,
        descargar: &'static str,
        abrir: &'static str,
        abrir_titulo: &'static str,
        quitar: &'static str,
        instalado: &'static str,
        no_instalado: &'static str,
        descargando: &'static str,
        eula_title: &'static str,
        eula_body: &'static str,
        continuar: &'static str,
        no_mostrar: &'static str,
        cancelar: &'static str,
        usando: &'static str,
        incluye: &'static str,
        era_pre: &'static str,
        era_classic: &'static str,
        era_indev: &'static str,
        eula_guardado: &'static str,
    }

    fn importar_texts(l: Lang) -> ImportarTexts {
        if matches!(l, Lang::Es) {
            ImportarTexts {
                title: "Importar JAR",
                intro: "Descarga el jar original de una versión o abre uno que ya tengas. Las versiones con las mismas texturas comparten un solo jar.",
                usar: "Usar texturas de Minecraft (jar)",
                on: "Encendido: el juego usa las texturas y sonidos del jar de Minecraft.",
                off: "Apagado: el juego usa las texturas y sonidos propios de Rustium.",
                descargar: "Descargar",
                abrir: "Abrir fichero JAR",
                abrir_titulo: "Elige el jar original",
                quitar: "Quitar",
                instalado: "Instalado",
                no_instalado: "No importado",
                descargando: "Descargando…",
                eula_title: "Aviso del EULA",
                eula_body: "Los jars originales son contenido de Mojang y Microsoft. Al descargar uno desde el archivo público de Omniarchive aceptas la licencia de Minecraft y confirmas que tienes derecho a usarlo en tu equipo. Rustium no incluye ni redistribuye esos archivos: solo los guarda en tu carpeta de datos para leer sus texturas y sonidos.",
                continuar: "Continuar",
                no_mostrar: "No mostrar más",
                cancelar: "Cancelar",
                usando: "Jar importado:",
                incluye: "Incluye:",
                era_pre: "Preclásicas",
                era_classic: "Classic (Survival Test)",
                era_indev: "Indev (0.31+)",
                eula_guardado: "Aviso del EULA desactivado.",
            }
        } else {
            ImportarTexts {
                title: "Import JAR",
                intro: "Download the original jar of a version or open one you already have. Versions with the same textures share one jar.",
                usar: "Use Minecraft textures (jar)",
                on: "On: the game uses the textures and sounds from the Minecraft jar.",
                off: "Off: the game uses Rustium's own textures and sounds.",
                descargar: "Download",
                abrir: "Open JAR file",
                abrir_titulo: "Choose the original jar",
                quitar: "Remove",
                instalado: "Installed",
                no_instalado: "Not imported",
                descargando: "Downloading…",
                eula_title: "EULA notice",
                eula_body: "Original jars are Mojang and Microsoft content. By downloading one from the public Omniarchive archive you accept the Minecraft licence and confirm you may use it on your computer. Rustium does not include or redistribute those files: it only stores them in your data folder to read their textures and sounds.",
                continuar: "Continue",
                no_mostrar: "Do not show again",
                cancelar: "Cancel",
                usando: "Imported jar:",
                incluye: "Includes:",
                era_pre: "Pre-classic",
                era_classic: "Classic (Survival Test)",
                era_indev: "Indev (0.31+)",
                eula_guardado: "EULA notice turned off.",
            }
        }
    }

    /// Interruptor dibujado a mano, con el mismo vidrio y magenta del launcher.
    fn jar_switch(ui: &mut egui::Ui, on: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(48.0, 26.0), egui::Sense::click());
        let t = ui.ctx().animate_bool_with_time(resp.id.with("sw"), on, 0.13);
        let p = ui.painter();
        let track_off = Color32::from_rgb(52, 44, 58);
        let track_on = acento();
        let track = mix(track_off, track_on, t);
        p.rect_filled(rect, 13.0, track);
        p.rect(
            rect,
            13.0,
            Color32::TRANSPARENT,
            egui::Stroke::new(1.0_f32, EDGE),
            egui::StrokeKind::Inside,
        );
        let cx = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
        let knob = if on { Color32::WHITE } else { Color32::from_rgb(200, 188, 202) };
        p.circle_filled(egui::pos2(cx, rect.center().y), 9.0, knob);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// A benchmark run of the port: the game walks through four camera angles
    /// and prints one `BENCH step=… fps=…` line per angle.
    struct BenchRun {
        rx: Receiver<String>,
        fps: Vec<u32>,
        rust_done: bool,
    }

    impl BenchRun {
        /// Median of the readings so far, once there is at least one.
        fn settled(&self) -> Option<u32> {
            let mut v = self.fps.clone();
            if v.is_empty() {
                None
            } else {
                Some(median(&mut v))
            }
        }
    }

    const BENCH_STEPS: usize = 5;

    /// The build the performance button measures: the one the picker shows.
    pub(crate) fn bench_game(
        instances: &[Instance],
        sel: usize,
        fallback: GameVersion,
    ) -> GameVersion {
        instances
            .get(sel)
            .map(|inst| inst.game)
            .unwrap_or(fallback)
    }

    /// The benchmark reads `BENCH step=...` lines from rd-132211 or the legacy
    /// engine's `FPS n` log. The first tech test and rd-132328 have no counter
    /// to read, so the button says so instead of waiting for data forever.
    pub(crate) fn bench_measurable(game: GameVersion) -> bool {
        !matches!(game, GameVersion::Rd131655 | GameVersion::Rd132328)
    }

    /// "Size in the launcher's own words": MB from one up, kB below that, so a small
    /// test installer never reads "0 MB".
    fn size_text(bytes: u64) -> String {
        if bytes >= 1024 * 1024 {
            format!("{} MB", bytes / (1024 * 1024))
        } else {
            format!("{} kB", (bytes + 1023) / 1024)
        }
    }

    /// A message about a file, with `{path}` and `{err}` filled in.
    fn path_fail(template: &str, path: &Path, e: &std::io::Error) -> String {
        fill(
            &fill(template, "{path}", &path.display().to_string()),
            "{err}",
            &e.to_string(),
        )
    }

    /// Downloads the installer and reports progress through the atomic counter.
    /// Nothing it returns is run: the caller only spawns a file that got here with
    /// https, inside the size limit and matching the digest the release published.
    fn download_setup(u: &Update, progress: &Arc<AtomicU64>, lang: Lang) -> Result<PathBuf, String> {
        let t = ui_texts(lang);
        let url = u
            .setup_url
            .clone()
            .ok_or_else(|| t.upd_no_installer.to_string())?;
        let dir = update_dir().ok_or_else(|| t.upd_no_folder.to_string())?;
        std::fs::create_dir_all(&dir).map_err(|e| path_fail(t.upd_cannot_create, &dir, &e))?;
        // A release has to say what the file is before it is run: https, a size we
        // can cap and a SHA-256 to check the bytes against.
        if !https_ok(&url) {
            return Err(t.upd_https_only.to_string());
        }
        let expected = u
            .setup_sha256
            .clone()
            .ok_or_else(|| t.upd_no_digest.to_string())?;
        if u.setup_size > MAX_SETUP_BYTES {
            return Err(fill(
                &fill(t.upd_too_big, "{size}", &size_text(u.setup_size)),
                "{limit}",
                &size_text(MAX_SETUP_BYTES),
            ));
        }
        // Trust the declared size as the ceiling: a stream that keeps going past it
        // is not the file we published.
        let cap = if u.setup_size > 0 { u.setup_size } else { MAX_SETUP_BYTES };
        let dst = dir.join("Rustium-setup.exe");
        let resp = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .get(&url)
            .set("User-Agent", &format!("{NAME}/{VERSION}"))
            .call()
            .map_err(|e| fill(t.upd_download_failed, "{err}", &e.to_string()))?;
        let mut reader = resp.into_reader();
        let mut file = std::fs::File::create(&dst).map_err(|e| path_fail(t.upd_cannot_write, &dst, &e))?;
        let mut hasher = sha256::Sha256::new();
        let mut buf = [0u8; 32 * 1024];
        let mut total: u64 = 0;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| fill(t.upd_interrupted, "{err}", &e.to_string()))?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > cap {
                drop(file);
                let _ = std::fs::remove_file(&dst);
                return Err(fill(t.upd_over_cap, "{size}", &size_text(cap)));
            }
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n])
                .map_err(|e| path_fail(t.upd_cannot_write, &dst, &e))?;
            progress.fetch_add(n as u64, Ordering::Relaxed);
        }
        drop(file);
        let got = hasher.hex();
        if got != expected {
            let _ = std::fs::remove_file(&dst);
            return Err(fill(
                &fill(t.upd_sha_mismatch, "{expected}", &expected),
                "{got}",
                &got,
            ));
        }
        Ok(dst)
    }

    fn update_dir() -> Option<PathBuf> {
        Some(data_dir()?.join("update"))
    }

    /// A soft chime when a measurement finishes. The WAV goes in the binary and
    /// plays straight from memory, so there is no audio dependency and no temp
    /// file on disk.
    #[cfg(windows)]
    fn beep() {
        #[link(name = "winmm")]
        extern "system" {
            fn PlaySound(data: *const u8, module: usize, flags: u32) -> i32;
        }
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_MEMORY: u32 = 0x0004;
        let wav: &[u8] = include_bytes!("../../assets/chime.wav");
        unsafe {
            PlaySound(wav.as_ptr(), 0, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }

    #[cfg(not(windows))]
    fn beep() {}

    fn reveal_dir(dir: &Path) {
        // macOS abre con `open`; `xdg-open` solo existe en Linux y BSD.
        #[cfg(windows)]
        let opener = "explorer";
        #[cfg(target_os = "macos")]
        let opener = "open";
        #[cfg(not(any(windows, target_os = "macos")))]
        let opener = "xdg-open";
        let _ = std::process::Command::new(opener).arg(dir).spawn();
    }

    /// Opens a file with whatever program owns it (the photo viewer, usually).
    /// Windows gets ShellExecuteW so a path with spaces or `&` is one argument.
    fn open_with_system(path: &Path) {
        // Solo la rama de Windows necesita el texto: en Linux y macOS el
        // programa recibe la ruta tal cual, como un argumento.
        #[cfg(windows)]
        let target = path.display().to_string();
        #[cfg(windows)]
        {
            fn wide(s: &str) -> Vec<u16> {
                s.encode_utf16().chain(std::iter::once(0)).collect()
            }
            #[link(name = "shell32")]
            extern "system" {
                fn ShellExecuteW(
                    hwnd: *mut std::ffi::c_void,
                    op: *const u16,
                    file: *const u16,
                    params: *const u16,
                    dir: *const u16,
                    show: i32,
                ) -> isize;
            }
            let op = wide("open");
            let file = wide(&target);
            unsafe {
                ShellExecuteW(
                    std::ptr::null_mut(),
                    op.as_ptr(),
                    file.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    1,
                );
            }
        }
        #[cfg(target_os = "macos")]
        let _ = std::process::Command::new("open").arg(path).spawn();
        #[cfg(all(unix, not(target_os = "macos")))]
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }

    /// Native folder picker. It starts at the current custom folder when there
    /// is one, otherwise at the default world folder.
    fn elegir_carpeta(actual: &str, defecto: &Path) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new();
        let mut start = if actual.trim().is_empty() {
            defecto.to_path_buf()
        } else {
            PathBuf::from(actual.trim())
        };
        // The default instance folder usually does not exist yet (creating it
        // here would write to disk before the player presses Create). Walk up
        // to the nearest folder that exists so the picker opens nearby.
        while !start.is_dir() {
            match start.parent() {
                Some(parent) => start = parent.to_path_buf(),
                None => break,
            }
        }
        if start.is_dir() {
            dialog = dialog.set_directory(&start);
        }
        dialog.pick_folder()
    }

    /// `perfil.png` dentro de la carpeta de datos del launcher.
    fn foto_perfil_path() -> Option<PathBuf> {
        data_dir().map(|d| d.join("perfil.png"))
    }

    /// PNG a ColorImage para el avatar: recorta al cuadrado central (la foto
    /// no se deforma aunque sea rectangular), encoge a 256 px y hornea las
    /// esquinas redondeadas en el alfa. El avatar se dibuja igual en la
    /// cabecera, en el selector y en el dialogo, con el mismo radio que la
    /// inicial.
    fn leer_foto(bytes: &[u8]) -> Option<egui::ColorImage> {
        let img = png_color_image(bytes)?;
        let [w, h] = img.size;
        if w == 0 || h == 0 {
            return None;
        }
        let lado = w.min(h);
        let (x0, y0) = ((w - lado) / 2, (h - lado) / 2);
        let mut recorte = egui::ColorImage::new(
            [lado, lado],
            vec![Color32::TRANSPARENT; lado * lado],
        );
        for y in 0..lado {
            for x in 0..lado {
                recorte.pixels[y * lado + x] = img.pixels[(y + y0) * w + (x + x0)];
            }
        }
        let mut small = if lado > 256 {
            shrink_image(&recorte, 256, 256)
        } else {
            recorte
        };
        // Radio de esquina = 22 % del lado, igual que `paint_avatar`. El borde
        // se suaviza con la distancia al rectangulo redondeado.
        let [sw, sh] = small.size;
        let (wf, hf) = (sw as f32, sh as f32);
        let radio = wf.min(hf) * 0.22;
        for y in 0..sh {
            for x in 0..sw {
                let dx = (x as f32 + 0.5 - wf * 0.5).abs() - (wf * 0.5 - radio);
                let dy = (y as f32 + 0.5 - hf * 0.5).abs() - (hf * 0.5 - radio);
                let sd = if dx > 0.0 && dy > 0.0 {
                    (dx * dx + dy * dy).sqrt()
                } else {
                    dx.max(dy)
                } - radio;
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                if cov < 1.0 {
                    let p = small.pixels[y * sw + x];
                    let f = |c: u8| (c as f32 * cov).round() as u8;
                    small.pixels[y * sw + x] = Color32::from_rgba_premultiplied(
                        f(p.r()),
                        f(p.g()),
                        f(p.b()),
                        f(p.a()),
                    );
                }
            }
        }
        Some(small)
    }

    fn cargar_foto_perfil(ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let p = foto_perfil_path()?;
        let bytes = std::fs::read(p).ok()?;
        if bytes.len() > 4 * 1024 * 1024 {
            return None;
        }
        let img = leer_foto(&bytes)?;
        Some(ctx.load_texture("perfil-foto", img, egui::TextureOptions::LINEAR))
    }

    /// Selector nativo de la foto de perfil (PNG).
    fn elegir_skinn() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .pick_file()
    }

    /// Native PNG picker for a custom skin. The file is only read to check its
    /// size, so a wrong image is rejected in the dialog and never reaches the
    /// instance.
    fn elegir_skin() -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .pick_file()
    }

    fn skin_png_ok(path: &Path) -> bool {
        match std::fs::metadata(path) {
            Ok(m) if m.len() <= 1024 * 1024 => {}
            _ => return false,
        }
        let Ok(bytes) = std::fs::read(path) else { return false };
        match png_color_image(&bytes) {
            Some(img) => {
                let [w, h] = img.size;
                (w == 64 && (h == 32 || h == 64)) && img.pixels.len() == w * h
            }
            None => false,
        }
    }

    /// "Open folder" on a build that has never saved anything: Explorer would
    /// answer with its own error box, so the empty world folder is made first.
    /// That keeps the launcher silent and gives the player somewhere to look.
    fn reveal_world_dir(dir: &Path) {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
        reveal_dir(dir);
    }

    /// Pixel face for the wordmark and the big title (Press Start 2P, OFL).
    ///
    /// The glyphs are drawn on an 8 px grid, so the requested size is turned into
    /// whole multiples of 8 *device* pixels; otherwise the strokes land between
    /// pixels and the letters look chewed at any DPI.
    fn pixel(ctx: &egui::Context, device_px: f32) -> egui::FontId {
        let ppp = ctx.pixels_per_point().max(0.5);
        let quantised = (device_px / 8.0).round().max(1.0) * 8.0;
        egui::FontId::new(quantised / ppp, egui::FontFamily::Name("pixel".into()))
    }

    /// PNG empaquetado de cada build (256 px) para el icono de ventana y barra
    /// de tareas. Las 48 builds van dentro del launcher; si faltara alguna,
    /// cae al logo de siempre.
    fn icono_png_build(game: GameVersion) -> &'static [u8] {
        let id = game.id();
        if id.starts_with("rd-") || id.starts_with("mc-") {
            include_bytes!("../../assets/iconos_version/preclassic.png")
        } else {
            include_bytes!("../../assets/iconos_version/classic.png")
        }
    }

    /// Window and taskbar icon of the launcher: always its own logo, never
    /// the icon of the selected build. The build icon belongs to the game
    /// window (`render::icono_version`).
    fn app_icon() -> egui::IconData {
        let bytes: &[u8] = include_bytes!("../../assets/logo_256.png");
        if let Some(img) = png_color_image(bytes) {
            let mut rgba = Vec::with_capacity(img.pixels.len() * 4);
            for p in &img.pixels {
                rgba.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]);
            }
            return egui::IconData {
                rgba,
                width: img.size[0] as u32,
                height: img.size[1] as u32,
            };
        }
        egui::IconData { rgba: vec![255, 255, 255, 255], width: 1, height: 1 }
    }

    fn load_fonts(ctx: &egui::Context) {
        let mut fonts = egui::FontDefinitions::default();
        let pixel: &[u8] = include_bytes!("../../assets/fonts/PressStart2P-Regular.ttf");
        let display: &[u8] = include_bytes!("../../assets/fonts/LilitaOne-Regular.ttf");
        let body: &[u8] = include_bytes!("../../assets/fonts/VarelaRound-Regular.ttf");
        fonts
            .font_data
            .insert("pixel".to_owned(), egui::FontData::from_static(pixel).into());
        fonts
            .font_data
            .insert("display".to_owned(), egui::FontData::from_static(display).into());
        fonts
            .font_data
            .insert("body".to_owned(), egui::FontData::from_static(body).into());
        fonts
            .families
            .entry(egui::FontFamily::Name("pixel".into()))
            .or_default()
            .insert(0, "pixel".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Name("display".into()))
            .or_default()
            .insert(0, "display".to_owned());
        // The rounded face carries the normal text; the built-ins stay as fallback.
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "body".to_owned());
        ctx.set_fonts(fonts);
    }

    /// Chunky display face for titles, tabs and buttons (Lilita One, OFL).
    fn display(size: f32) -> egui::FontId {
        egui::FontId::new(size, egui::FontFamily::Name("display".into()))
    }

    fn disp(text: impl Into<String>, size: f32) -> egui::RichText {
        egui::RichText::new(text).font(display(size))
    }

    /// Symmetric ease, used when something shrinks: it starts and ends smooth.
    fn smooth_step(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Slight overshoot at the end, so expansions feel springy.
    fn ease_out_back(t: f32) -> f32 {
        let c1 = 1.70158_f32;
        let c3 = c1 + 1.0;
        let u = t.clamp(0.0, 1.0) - 1.0;
        1.0 + c3 * u * u * u + c1 * u * u
    }

    /// Height of a damped bounce after the logo touches the centre. The first
    /// rebound is the visible one; the rest die away quickly.
    fn logo_bounce(t: f32) -> f32 {
        if t <= 0.0 {
            0.0
        } else {
            (t * std::f32::consts::PI / 0.27).sin().abs() * 46.0 * (-3.1 * t).exp()
        }
    }

    fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
        let t = t.clamp(0.0, 1.0);
        let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
        Color32::from_rgba_unmultiplied(
            f(a.r(), b.r()),
            f(a.g(), b.g()),
            f(a.b(), b.b()),
            f(a.a(), b.a()),
        )
    }

    /// Paints pixel-face text without letting a label clip it (the glyphs are
    /// taller than a normal line box).
    fn pixel_text(ui: &mut egui::Ui, text: &str, device_px: f32, color: Color32) -> egui::Rect {
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_string(), pixel(ui.ctx(), device_px), color);
        let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
        ui.painter().galley(rect.min, galley, color);
        rect
    }

    fn glow(ui: &egui::Ui, center: egui::Pos2, radius: f32, tint: Color32) {
        // Layered translucent circles read as a soft blur.
        for (i, alpha) in [7u8, 6, 5, 4, 3].iter().enumerate() {
            let f = 1.0 - i as f32 * 0.16;
            ui.painter().circle_filled(
                center,
                radius * f,
                Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), *alpha),
            );
        }
    }

    fn backdrop(ui: &egui::Ui) {
        let mut r = ui.max_rect();
        // El rail vive a la izquierda del panel central: el degradado se estira
        // hasta su borde para que no asome ninguna franja, pero sin pintar
        // encima de los iconos del rail.
        r.min.x = r.min.x.min(ui.ctx().screen_rect().min.x + RAIL_W);
        let mut m = egui::Mesh::default();
        m.colored_vertex(r.left_top(), BG_TOP);
        m.colored_vertex(r.right_top(), Color32::from_rgb(28, 14, 30));
        m.colored_vertex(r.left_bottom(), BG_BOTTOM);
        m.colored_vertex(r.right_bottom(), BG_BOTTOM);
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 3, 2);
        // The panel painter is clipped at its own left edge, a few points right
        // of the rail; widening the clip is what lets the gradient reach it.
        let mut painter = ui.painter().clone();
        painter.set_clip_rect(ui.ctx().screen_rect());
        painter.add(egui::Shape::Mesh(m.into()));
        // Two glows so the background is not a flat gradient.
        glow(
            ui,
            r.left_top() + egui::vec2(r.width() * 0.02, r.height() * 0.55),
            620.0,
            acento(),
        );
        glow(
            ui,
            r.right_top() + egui::vec2(r.width() * 0.05, r.height() * 0.02),
            520.0,
            Color32::from_rgb(150, 90, 255),
        );
        // A grid of one-pixel dots: at this alpha it reads as texture on the
        // gradient instead of a pattern, and it stops the wide empty areas
        // from looking like flat paint.
        let dot = Color32::from_rgba_unmultiplied(255, 255, 255, 7);
        let mut y = r.top() + 14.0;
        while y < r.bottom() {
            let mut x = r.left() + 14.0;
            while x < r.right() {
                ui.painter().circle_filled(egui::pos2(x, y), 1.0, dot);
                x += 28.0;
            }
            y += 28.0;
        }
        // A last, very quiet wash of magenta along the bottom edge ties the
        // footer to the page without drawing a shape the eye can catch.
        let mut foot = egui::Mesh::default();
        foot.colored_vertex(
            egui::pos2(r.left(), r.bottom() - 120.0),
            Color32::TRANSPARENT,
        );
        foot.colored_vertex(
            egui::pos2(r.right(), r.bottom() - 120.0),
            Color32::TRANSPARENT,
        );
        foot.colored_vertex(
            egui::pos2(r.left(), r.bottom()),
            acento_a(8),
        );
        foot.colored_vertex(
            egui::pos2(r.right(), r.bottom()),
            acento_a(8),
        );
        foot.add_triangle(0, 1, 2);
        foot.add_triangle(1, 3, 2);
        ui.painter().add(egui::Shape::Mesh(foot.into()));
    }

    /// A glass card whose outer width is exactly `width`. The background is
    /// back-filled into the painter once the body has run, so the rounded edge
    /// lands on `left + width` no matter how the content measures: a column of
    /// these ends on one x instead of each card shaving its own margins.
    fn settings_section(ui: &mut egui::Ui, title: &str) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(10.0).color(MUTED).strong());
        ui.add_space(2.0);
    }

    fn settings_sep(ui: &mut egui::Ui) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(egui::vec2(w, 9.0), egui::Sense::hover());
        ui.painter().line_segment(
            [
                egui::pos2(r.left() + 1.0, r.center().y),
                egui::pos2(r.right() - 1.0, r.center().y),
            ],
            egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
        );
    }

    /// Fila de Ajustes: etiqueta y texto corto a la izquierda, control a la derecha.
    fn settings_row(
        ui: &mut egui::Ui,
        label: &str,
        desc: &str,
        control: impl FnOnce(&mut egui::Ui),
    ) {
        let w = ui.available_width();
        ui.horizontal(|ui| {
            let left_w = (w - 190.0).max(180.0);
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.add(
                    egui::Label::new(RichText::new(label).size(13.0).color(TEXT)).truncate(),
                )
                .on_hover_text(label);
                if !desc.is_empty() {
                    ui.add_space(1.0);
                    ui.add(
                        egui::Label::new(RichText::new(desc).size(11.0).color(SOFT)).truncate(),
                    )
                    .on_hover_text(desc);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                control(ui);
            });
        });
    }

    fn panel(ui: &mut egui::Ui, width: f32, pad: egui::Vec2, body: impl FnOnce(&mut egui::Ui)) {
        panel_cfg(ui, width, pad, false, body);
    }

    /// Panel con fondo solido: no deja ver lo que haya debajo (por ejemplo el
    /// hero de Jugar).
    fn panel_solid(ui: &mut egui::Ui, width: f32, pad: egui::Vec2, body: impl FnOnce(&mut egui::Ui)) {
        panel_cfg(ui, width, pad, true, body);
    }

    fn panel_cfg(
        ui: &mut egui::Ui,
        width: f32,
        pad: egui::Vec2,
        solid: bool,
        body: impl FnOnce(&mut egui::Ui),
    ) {
        let left = ui.cursor().left();
        let top = ui.cursor().top();
        let fill_slot = ui.painter().add(egui::Shape::Noop);
        let stroke_slot = ui.painter().add(egui::Shape::Noop);
        let inner_w = (width - pad.x * 2.0).max(40.0);
        let content_at = egui::Rect::from_min_size(
            egui::pos2(left + pad.x, top + pad.y),
            egui::vec2(inner_w, ui.available_height().max(600.0)),
        );
        // Top-down whatever the parent does: inside a `ui.horizontal` row the
        // inherited left-to-right layout would stretch the body to the row's
        // whole height and then report that as the card's height.
        let body_rect = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(content_at)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(inner_w);
                    body(ui);
                },
            )
            .response
            .rect;
        let outer = egui::Rect::from_min_size(
            egui::pos2(left, top),
            egui::vec2(width, body_rect.height() + pad.y * 2.0),
        );
        if solid {
            ui.painter().set(
                fill_slot,
                egui::Shape::rect_filled(outer, RADIUS, Color32::from_rgb(24, 20, 28)),
            );
            ui.painter().set(
                stroke_slot,
                egui::Shape::rect_stroke(
                    outer,
                    RADIUS,
                    egui::Stroke::new(1.0_f32, EDGE),
                    egui::StrokeKind::Inside,
                ),
            );
            ui.advance_cursor_after_rect(outer);
            return;
        }
        // Glass with a little depth: a touch more light at the top edge than
        // at the bottom, plus a one-pixel highlight along the top border.
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(
            outer.left_top(),
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        );
        mesh.colored_vertex(
            outer.right_top(),
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        );
        mesh.colored_vertex(
            outer.left_bottom(),
            Color32::from_rgba_unmultiplied(255, 255, 255, 7),
        );
        mesh.colored_vertex(
            outer.right_bottom(),
            Color32::from_rgba_unmultiplied(255, 255, 255, 7),
        );
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        ui.painter().set(fill_slot, egui::Shape::Mesh(mesh.into()));
        let shine = egui::Rect::from_min_size(
            outer.left_top() + egui::vec2(RADIUS as f32 * 0.7, 1.0),
            egui::vec2((outer.width() - RADIUS as f32 * 1.4).max(0.0), 1.0),
        );
        ui.painter().rect_filled(
            shine,
            egui::CornerRadius::same(1),
            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
        );
        ui.painter().set(
            stroke_slot,
            egui::Shape::rect_stroke(
                outer,
                RADIUS,
                egui::Stroke::new(1.0_f32, EDGE),
                egui::StrokeKind::Inside,
            ),
        );
        ui.advance_cursor_after_rect(outer);
    }

    fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
        let w = ui.available_width();
        card_w(ui, w, body);
    }

    /// The same card with an explicit outer width. `width` counts the 18+18
    /// side margins, so a column of cards all ends on the same pixel instead
    /// of each one shaving the width it happened to see.
    fn card_w(ui: &mut egui::Ui, width: f32, body: impl FnOnce(&mut egui::Ui)) {
        egui::Frame::NONE
            .fill(GLASS)
            .stroke(egui::Stroke::new(1.0_f32, EDGE))
            .corner_radius(RADIUS)
            .inner_margin(egui::Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_width((width - 36.0).max(120.0));
                body(ui);
            });
    }

    /// Colores de los controles nativos de egui (desplegable, casillas) para
    /// que sigan el mismo vidrio oscuro y el mismo magenta que los botones
    /// dibujados a mano. Sin esto el panel de opciones salia gris.
    fn launcher_controls(ui: &mut egui::Ui) {
        let visuals = &mut ui.style_mut().visuals;
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 24, 28);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, Color32::from_rgb(76, 66, 82));
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(34, 30, 38);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, acento());
        visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
        visuals.widgets.active.bg_fill = Color32::from_rgb(40, 34, 44);
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, acento());
        visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, SOFT);
        visuals.selection.bg_fill = Color32::from_rgb(196, 40, 116);
        visuals.extreme_bg_color = Color32::from_rgb(14, 13, 16);
        visuals.window_fill = Color32::from_rgb(18, 17, 20);
    }

    /// Boton suave en acento (fondo magenta translucido y borde que se
    /// enciende): para la accion principal de una seccion sin competir con el
    /// guardado.
    fn soft_button(ui: &mut egui::Ui, text: &str, width: f32, height: f32) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        let h = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
        let down = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("down"), resp.is_pointer_button_down_on(), 0.06);
        let p = ui.painter();
        p.rect(
            rect,
            10.0,
            mix(
                mix(acento_a(26), acento_a(44), h),
                acento_a(70),
                down,
            ),
            egui::Stroke::new(1.0_f32, mix(acento_a(110), acento(), h)),
            egui::StrokeKind::Inside,
        );
        let color = mix(TEXT, Color32::WHITE, h);
        let galley = p.layout_no_wrap(text.to_owned(), display(14.0), color);
        p.galley(rect.center() - galley.size() * 0.5, galley, color);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn plain_button(ui: &mut egui::Ui, text: &str, width: f32, enabled: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 44.0), egui::Sense::click());
        let hovered = enabled && resp.hovered();
        let ctx = ui.ctx().clone();
        let t = ctx.animate_bool_with_time(resp.id.with("hover"), hovered, 0.13);
        let down = ctx.animate_bool_with_time(
            resp.id.with("down"),
            enabled && resp.is_pointer_button_down_on(),
            0.06,
        );
        let base = if enabled {
            Color32::from_rgba_unmultiplied(255, 255, 255, 30)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 10)
        };
        let hover = Color32::from_rgba_unmultiplied(255, 96, 176, 62);
        let press = acento_a(86);
        let fill = mix(base, mix(hover, press, down), t);
        let stroke = mix(
            mix(
                if enabled {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 120)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 30)
                },
                acento_a(150),
                down * 0.5,
            ),
            acento_a(210),
            t,
        );
        let text_color = if enabled { mix(TEXT, Color32::WHITE, t) } else { MUTED };
        let p = ui.painter();
        p.rect(
            rect,
            12.0,
            fill,
            egui::Stroke::new(1.0_f32, stroke),
            egui::StrokeKind::Inside,
        );
        // A long translation shrinks a little instead of running past the pill:
        // the German and French labels are the ones that used to touch the edge.
        let inner_w = (rect.width() - 22.0).max(24.0);
        let mut size = 17.0_f32;
        let galley = loop {
            let g = p.layout_no_wrap(text.to_owned(), display(size), text_color);
            if g.size().x <= inner_w || size <= 11.0 {
                break g;
            }
            size = (size - 0.5).max(11.0);
        };
        p.galley(rect.center() - galley.size() * 0.5, galley, text_color);
        if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }

    /// Square account tile, the spot where the official launcher shows the
    /// player's head. Our identities have no skin, so it carries the initial of
    /// the chosen name, which updates as the field is typed.
    fn paint_avatar(
        p: &egui::Painter,
        rect: egui::Rect,
        name: Option<&str>,
        foto: Option<&egui::TextureHandle>,
    ) {
        let radio = (rect.width() * 0.22).round();
        if let Some(t) = foto {
            // La foto cubre el marco cuadrado; el borde magenta la separa del
            // fondo igual que el aro del avatar con la inicial.
            let lado = rect.width().min(rect.height());
            let dst = egui::Rect::from_center_size(rect.center(), egui::vec2(lado, lado));
            p.image(
                t.id(),
                dst,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            p.rect(
                rect,
                radio,
                Color32::TRANSPARENT,
                egui::Stroke::new(1.5_f32, acento()),
                egui::StrokeKind::Inside,
            );
            return;
        }
        let stroke = if name.is_some() {
            acento_a(130)
        } else {
            EDGE
        };
        p.rect(
            rect,
            (rect.width() * 0.22).round(),
            GLASS_HI,
            egui::Stroke::new(1.0_f32, stroke),
            egui::StrokeKind::Inside,
        );
        let letter = name
            .and_then(|n| n.chars().next())
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "?".to_string());
        let color = if name.is_some() { TEXT } else { MUTED };
        let galley = p.layout_no_wrap(letter, display(rect.width() * 0.44), color);
        let at = rect.center() - galley.size() * 0.5;
        p.galley(at, galley, color);
    }

    fn profile_avatar(
        ui: &mut egui::Ui,
        name: Option<&str>,
        foto: Option<&egui::TextureHandle>,
        size: f32,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
        let h = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
        // Un halo magenta detras del avatar; la seccion del perfil gana cuerpo
        // sin cambiar el resto de la ventana. Al pasar el raton se enciende,
        // porque el avatar tambien abre el selector de foto.
        let halo = rect.expand(6.0);
        ui.painter().rect(
            halo,
            (halo.width() * 0.26).round(),
            mix(acento_a(24), acento_a(44), h),
            egui::Stroke::new(1.0_f32, mix(acento_a(70), acento_a(170), h)),
            egui::StrokeKind::Inside,
        );
        paint_avatar(ui.painter(), rect, name, foto);
        // Chapa de camara en la esquina: deja claro que la foto se cambia
        // desde ahi.
        let r = (size * 0.16).clamp(11.0, 16.0);
        let c = egui::pos2(rect.right() - r * 0.45, rect.bottom() - r * 0.45);
        let p = ui.painter();
        p.circle_filled(c, r + 1.5, Color32::from_rgb(18, 17, 20));
        p.circle_filled(c, r, mix(acento(), acento_hover(), h));
        let ink = Color32::from_rgb(24, 10, 18);
        let s = r * 0.42;
        let g = egui::Stroke::new((r * 0.17).max(1.4), ink);
        p.line_segment([c + egui::vec2(-s, 0.0), c + egui::vec2(s, 0.0)], g);
        p.line_segment([c + egui::vec2(0.0, -s), c + egui::vec2(0.0, s)], g);
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// El glyph de una pestana del rail. Se dibuja con trazo, sin fuente de
    /// iconos, para que herede el color y el grosor del resto del chrome.
    #[derive(Clone, Copy)]
    enum NavIcon {
        Play,
        News,
        Worlds,
        Shots,
        Skins,
        Instances,
        Server,
        Logs,
        Settings,
    }

    /// Redondea las esquinas de un poligono: recorta cada vertice y une los dos
    /// puntos con una curva cuadratica muestreada. A 16 px los picos duros del
    /// trazo se notan, asi que los glyphs se dibujan ya suavizados.
    fn round_corners(pts: &[egui::Pos2], r: f32) -> Vec<egui::Pos2> {
        let n = pts.len();
        let mut out = Vec::with_capacity(n * 5);
        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let cur = pts[i];
            let next = pts[(i + 1) % n];
            let back = cur - prev;
            let fwd = next - cur;
            let a = cur - back.normalized() * r.min(back.length() * 0.45);
            let b = cur + fwd.normalized() * r.min(fwd.length() * 0.45);
            out.push(a);
            for k in 1..4 {
                let t = k as f32 / 4.0;
                let u = 1.0 - t;
                out.push(egui::pos2(
                    u * u * a.x + 2.0 * u * t * cur.x + t * t * b.x,
                    u * u * a.y + 2.0 * u * t * cur.y + t * t * b.y,
                ));
            }
            out.push(b);
        }
        out
    }

    /// Cada pestana del rail tiene un glyph reconocible a primera vista: el
    /// triangulo de jugar, un periodico, un bloque (los mundos son bloques) y
    /// una foto para la galeria de capturas. Todos en 16x16 y con el mismo
    /// trazo, para que el rail se lea como un conjunto y no como cuatro
    /// dibujos sueltos.
    #[derive(Clone, Copy)]
    struct LogTexts {
        title: &'static str,
        intro: &'static str,
        empty: &'static str,
        search: &'static str,
        all: &'static str,
        info: &'static str,
        warn: &'static str,
        error: &'static str,
        copy: &'static str,
        export: &'static str,
        open_dir: &'static str,
        refresh: &'static str,
        copied: &'static str,
        exported: &'static str,
        export_err: &'static str,
        export_name: &'static str,
    }

    fn log_texts(l: Lang) -> LogTexts {
        match l {
            Lang::En => LogTexts {
                title: "Log",
                intro: "What Rustium and each game session did, saved in the data folder.",
                empty: "No log entries yet.",
                search: "Search...",
                all: "All",
                info: "Info",
                warn: "Warning",
                error: "Error",
                copy: "Copy all",
                export: "Export...",
                open_dir: "Open folder",
                refresh: "Reload",
                copied: "Log copied to the clipboard.",
                exported: "Log exported.",
                export_err: "Could not save the file",
                export_name: "rustium-log.txt",
            },
            Lang::Es => LogTexts {
                title: "Registro",
                intro: "Lo que hicieron Rustium y cada partida, guardado en la carpeta de datos.",
                empty: "Todavía no hay entradas en el registro.",
                search: "Buscar...",
                all: "Todo",
                info: "Info",
                warn: "Aviso",
                error: "Error",
                copy: "Copiar todo",
                export: "Exportar...",
                open_dir: "Abrir carpeta",
                refresh: "Recargar",
                copied: "Registro copiado al portapapeles.",
                exported: "Registro exportado.",
                export_err: "No se pudo guardar el archivo",
                export_name: "rustium-registro.txt",
            },
            Lang::Pt => LogTexts {
                title: "Registo",
                intro: "O que o Rustium e cada partida fizeram, guardado na pasta de dados.",
                empty: "Ainda não há entradas no registo.",
                search: "Procurar...",
                all: "Tudo",
                info: "Info",
                warn: "Aviso",
                error: "Erro",
                copy: "Copiar tudo",
                export: "Exportar...",
                open_dir: "Abrir pasta",
                refresh: "Recarregar",
                copied: "Registo copiado para a área de transferência.",
                exported: "Registo exportado.",
                export_err: "Não foi possível guardar o ficheiro",
                export_name: "rustium-registo.txt",
            },
            Lang::Fr => LogTexts {
                title: "Journal",
                intro: "Ce que Rustium et chaque partie ont fait, enregistré dans le dossier de données.",
                empty: "Aucune entrée pour l'instant.",
                search: "Rechercher...",
                all: "Tout",
                info: "Info",
                warn: "Avertissement",
                error: "Erreur",
                copy: "Tout copier",
                export: "Exporter...",
                open_dir: "Ouvrir le dossier",
                refresh: "Actualiser",
                copied: "Journal copié dans le presse-papiers.",
                exported: "Journal exporté.",
                export_err: "Impossible d'enregistrer le fichier",
                export_name: "rustium-journal.txt",
            },
            Lang::De => LogTexts {
                title: "Protokoll",
                intro: "Was Rustium und jede Partie getan haben, im Datenordner gespeichert.",
                empty: "Noch keine Einträge.",
                search: "Suchen...",
                all: "Alles",
                info: "Info",
                warn: "Warnung",
                error: "Fehler",
                copy: "Alles kopieren",
                export: "Exportieren...",
                open_dir: "Ordner öffnen",
                refresh: "Neu laden",
                copied: "Protokoll in die Zwischenablage kopiert.",
                exported: "Protokoll exportiert.",
                export_err: "Die Datei konnte nicht gespeichert werden",
                export_name: "rustium-protokoll.txt",
            },
        }
    }

    #[derive(Clone, Copy)]
    struct SettingsTexts {
        title: &'static str,
        intro: &'static str,
        language: &'static str,
        data_dir: &'static str,
        open_dir: &'static str,
        logs: &'static str,
        logs_intro: &'static str,
        open_logs: &'static str,
        textures: &'static str,
        textures_intro: &'static str,
        tex_own_title: &'static str,
        tex_own_sub: &'static str,
        perf: &'static str,
        network: &'static str,
        network_intro: &'static str,
        open_server: &'static str,
        window: &'static str,
        window_intro: &'static str,
        window_reset: &'static str,
        window_reset_done: &'static str,
        profile_name: &'static str,
    }

    fn settings_texts(l: Lang) -> SettingsTexts {
        match l {
            Lang::En => SettingsTexts {
                title: "Settings",
                intro: "Folders, textures, performance and window.",
                language: "LANGUAGE",
                data_dir: "DATA FOLDER",
                open_dir: "Open folder",
                logs: "LOG",
                logs_intro: "See what happened in the launcher and in each game session.",
                open_logs: "Open log",
                textures: "TEXTURES AND JARS",
                textures_intro: "Pick the texture file by hand, check versions and import original JARs.",
                tex_own_title: "RUSTIUM TEXTURES",
                tex_own_sub: "The game uses Rustium's own textures and sounds.",
                perf: "PERFORMANCE",
                network: "NETWORK AND PLAYER",
                network_intro: "Player name, mode and servers live in the Server tab.",
                open_server: "Open Server",
                window: "WINDOW",
                window_intro: "Saved size and position. Reset goes back to the default window.",
                window_reset: "Reset window",
                window_reset_done: "Window reset. It applies the next time you open Rustium.",
                profile_name: "Player: {name}",
            },
            Lang::Es => SettingsTexts {
                title: "Ajustes",
                intro: "Carpetas, texturas, rendimiento y ventana.",
                language: "IDIOMA",
                data_dir: "CARPETA DE DATOS",
                open_dir: "Abrir carpeta",
                logs: "REGISTRO",
                logs_intro: "Mira qué pasó en el launcher y en cada partida.",
                open_logs: "Abrir registro",
                textures: "TEXTURAS Y JARS",
                textures_intro: "Elige a mano el archivo de textura, revisa versiones e importa JAR originales.",
                tex_own_title: "TEXTURAS PROPIAS DE RUSTIUM",
                tex_own_sub: "El juego usa las texturas y sonidos propios de Rustium.",
                perf: "RENDIMIENTO",
                network: "RED Y JUGADOR",
                network_intro: "El nombre, el modo y los servidores están en la pestaña Servidor.",
                open_server: "Abrir Servidor",
                window: "VENTANA",
                window_intro: "Tamaño y posición guardados. Restablecer vuelve a la ventana por defecto.",
                window_reset: "Restablecer ventana",
                window_reset_done: "Ventana restablecida. Se aplica al volver a abrir Rustium.",
                profile_name: "Jugador: {name}",
            },
            Lang::Pt => SettingsTexts {
                title: "Definições",
                intro: "Pastas, texturas, desempenho e janela.",
                language: "IDIOMA",
                data_dir: "PASTA DE DADOS",
                open_dir: "Abrir pasta",
                logs: "REGISTO",
                logs_intro: "Vê o que aconteceu no launcher e em cada partida.",
                open_logs: "Abrir registo",
                textures: "TEXTURAS E JARS",
                textures_intro: "Escolhe à mão o ficheiro de textura, revê versões e importa JAR originais.",
                tex_own_title: "TEXTURAS PRÓPRIAS DO RUSTIUM",
                tex_own_sub: "O jogo usa as texturas e sons próprios do Rustium.",
                perf: "DESEMPENHO",
                network: "REDE E JOGADOR",
                network_intro: "O nome, o modo e os servidores estão no separador Servidor.",
                open_server: "Abrir Servidor",
                window: "JANELA",
                window_intro: "Tamanho e posição guardados. Reiniciar volta à janela por defeito.",
                window_reset: "Reiniciar janela",
                window_reset_done: "Janela reiniciada. Aplica-se ao reabrir o Rustium.",
                profile_name: "Jogador: {name}",
            },
            Lang::Fr => SettingsTexts {
                title: "Paramètres",
                intro: "Dossiers, textures, performances et fenêtre.",
                language: "LANGUE",
                data_dir: "DOSSIER DE DONNÉES",
                open_dir: "Ouvrir le dossier",
                logs: "JOURNAL",
                logs_intro: "Vois ce qui s'est passé dans le launcher et dans chaque partie.",
                open_logs: "Ouvrir le journal",
                textures: "TEXTURES ET JAR",
                textures_intro: "Choisis le fichier de texture à la main, vérifie les versions et importe des JAR originaux.",
                tex_own_title: "TEXTURES DE RUSTIUM",
                tex_own_sub: "Le jeu utilise les textures et sons propres à Rustium.",
                perf: "PERFORMANCES",
                network: "RÉSEAU ET JOUEUR",
                network_intro: "Le nom, le mode et les serveurs sont dans l'onglet Serveur.",
                open_server: "Ouvrir Serveur",
                window: "FENÊTRE",
                window_intro: "Taille et position enregistrées. Réinitialiser revient à la fenêtre par défaut.",
                window_reset: "Réinitialiser",
                window_reset_done: "Fenêtre réinitialisée. S'applique à la prochaine ouverture de Rustium.",
                profile_name: "Joueur : {name}",
            },
            Lang::De => SettingsTexts {
                title: "Einstellungen",
                intro: "Ordner, Texturen, Leistung und Fenster.",
                language: "SPRACHE",
                data_dir: "DATENORDNER",
                open_dir: "Ordner öffnen",
                logs: "PROTOKOLL",
                logs_intro: "Sieh, was im Launcher und in jeder Partie passiert ist.",
                open_logs: "Protokoll öffnen",
                textures: "TEXTUREN UND JARS",
                textures_intro: "Wähle die Texturdatei von Hand, prüfe Versionen und importiere originale JARs.",
                tex_own_title: "RUSTIUM-TEXTUREN",
                tex_own_sub: "Das Spiel nutzt die eigenen Texturen und Klänge von Rustium.",
                perf: "LEISTUNG",
                network: "NETZWERK UND SPIELER",
                network_intro: "Name, Modus und Server stehen im Tab Server.",
                open_server: "Server öffnen",
                window: "FENSTER",
                window_intro: "Gespeicherte Größe und Position. Zurücksetzen stellt das Standardfenster wieder her.",
                window_reset: "Fenster zurücksetzen",
                window_reset_done: "Fenster zurückgesetzt. Gilt beim nächsten Öffnen von Rustium.",
                profile_name: "Spieler: {name}",
            },
        }
    }

    fn nav_icon(p: &egui::Painter, c: egui::Pos2, icon: NavIcon, color: Color32) {
        let ink = egui::Stroke::new(1.6_f32, color);
        let thin = egui::Stroke::new(1.35_f32, color);
        match icon {
            NavIcon::Play => {
                let pts = [
                    c + egui::vec2(-4.4, -7.4),
                    c + egui::vec2(7.8, 0.0),
                    c + egui::vec2(-4.4, 7.4),
                ];
                p.add(egui::Shape::convex_polygon(
                    round_corners(&pts, 2.2),
                    color,
                    egui::Stroke::NONE,
                ));
            }
            NavIcon::News => {
                let body = egui::Rect::from_center_size(c, egui::vec2(15.5, 12.5));
                p.rect_stroke(body, 2.6, ink, egui::StrokeKind::Inside);
                // Titular y foto pequena: sin ellos solo eran tres rayas y se
                // confundia con un boton de menu.
                let hl = body.top() + 3.7;
                p.line_segment(
                    [
                        egui::pos2(body.left() + 3.0, hl),
                        egui::pos2(body.right() - 3.0, hl),
                    ],
                    egui::Stroke::new(1.6_f32, color),
                );
                let photo = egui::Rect::from_min_size(
                    egui::pos2(body.left() + 3.0, hl + 2.3),
                    egui::vec2(4.6, 3.6),
                );
                p.rect_stroke(photo, 0.8, thin, egui::StrokeKind::Inside);
                for i in 0..2 {
                    let y = hl + 3.0 + i as f32 * 2.5;
                    p.line_segment(
                        [
                            egui::pos2(photo.right() + 1.8, y),
                            egui::pos2(body.right() - 3.0, y),
                        ],
                        thin,
                    );
                }
            }
            NavIcon::Worlds => {
                // Un bloque isometrico: antes era un circulo con una cruz y
                // parecia una diana de mira.
                let a = c + egui::vec2(0.0, -8.4);
                let b = c + egui::vec2(7.2, -4.2);
                let d = c + egui::vec2(7.2, 4.2);
                let e = c + egui::vec2(0.0, 8.4);
                let f = c + egui::vec2(-7.2, 4.2);
                let g = c + egui::vec2(-7.2, -4.2);
                p.add(egui::Shape::convex_polygon(
                    round_corners(&[a, b, d, e, f, g], 1.3),
                    Color32::TRANSPARENT,
                    ink,
                ));
                for to in [b, g, e] {
                    p.line_segment(
                        [
                            c,
                            egui::pos2(to.x + (c.x - to.x) * 0.14, to.y + (c.y - to.y) * 0.14),
                        ],
                        thin,
                    );
                }
            }
            NavIcon::Shots => {
                let body = egui::Rect::from_center_size(c, egui::vec2(15.5, 12.5));
                p.rect_stroke(body, 2.6, ink, egui::StrokeKind::Inside);
                // Sol y dos montanas: la foto se reconoce como galeria de
                // capturas y no como una camara cualquiera.
                p.circle_filled(
                    egui::pos2(body.left() + 4.6, body.top() + 3.9),
                    1.4,
                    color,
                );
                p.add(egui::Shape::line(
                    vec![
                        egui::pos2(body.left() + 2.5, body.bottom() - 2.6),
                        egui::pos2(body.left() + 6.7, body.bottom() - 6.8),
                        egui::pos2(body.left() + 9.6, body.bottom() - 3.5),
                    ],
                    thin,
                ));
                p.add(egui::Shape::line(
                    vec![
                        egui::pos2(body.left() + 7.6, body.bottom() - 2.6),
                        egui::pos2(body.right() - 4.7, body.bottom() - 6.5),
                        egui::pos2(body.right() - 2.5, body.bottom() - 3.4),
                    ],
                    thin,
                ));
            }
            NavIcon::Skins => {
                // Busto de jugador: cabeza con cara y hombros. La camiseta de
                // alambre anterior se leia como una bolsa y era el icono mas
                // flojo del rail.
                let head = egui::Rect::from_center_size(
                    c + egui::vec2(0.0, -3.4),
                    egui::vec2(9.4, 9.4),
                );
                p.rect(
                    head,
                    2.2,
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 42),
                    ink,
                    egui::StrokeKind::Inside,
                );
                p.circle_filled(
                    egui::pos2(head.left() + 3.0, head.top() + 3.6),
                    1.05,
                    color,
                );
                p.circle_filled(
                    egui::pos2(head.right() - 3.0, head.top() + 3.6),
                    1.05,
                    color,
                );
                p.line_segment(
                    [
                        egui::pos2(head.left() + 3.4, head.bottom() - 2.6),
                        egui::pos2(head.right() - 3.4, head.bottom() - 2.6),
                    ],
                    thin,
                );
                p.add(egui::Shape::line(
                    vec![
                        egui::pos2(c.x - 7.8, c.y + 7.8),
                        egui::pos2(c.x - 4.4, c.y + 4.4),
                        egui::pos2(c.x + 4.4, c.y + 4.4),
                        egui::pos2(c.x + 7.8, c.y + 7.8),
                    ],
                    ink,
                ));
            }
            NavIcon::Instances => {
                // Tres fichas apiladas: la lista de instalaciones.
                for i in 0..3 {
                    let y = c.y - 6.6 + i as f32 * 5.4;
                    let r = egui::Rect::from_min_size(
                        egui::pos2(c.x - 7.0, y),
                        egui::vec2(14.0, 4.4),
                    );
                    p.rect(
                        r,
                        1.4,
                        if i == 0 { color } else { Color32::TRANSPARENT },
                        egui::Stroke::new(1.2_f32, color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            NavIcon::Server => {
                // Dos bandejas de servidor con su luz: red local / anfitrion.
                for i in 0..2 {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(c.x - 7.4, c.y - 7.2 + i as f32 * 8.0),
                        egui::vec2(14.8, 6.0),
                    );
                    p.rect(
                        r,
                        1.6,
                        Color32::TRANSPARENT,
                        egui::Stroke::new(1.4_f32, color),
                        egui::StrokeKind::Inside,
                    );
                    p.circle_filled(
                        egui::pos2(r.left() + 3.2, r.center().y),
                        1.1,
                        color,
                    );
                    p.line_segment(
                        [
                            egui::pos2(r.left() + 6.0, r.center().y),
                            egui::pos2(r.right() - 2.4, r.center().y),
                        ],
                        thin,
                    );
                }
            }
            NavIcon::Logs => {
                // Hoja de registro: tres lineas de texto.
                let body = egui::Rect::from_center_size(c, egui::vec2(12.5, 15.5));
                p.rect_stroke(body, 2.2, ink, egui::StrokeKind::Inside);
                for i in 0..3 {
                    let y = body.top() + 4.2 + i as f32 * 3.4;
                    p.line_segment(
                        [
                            egui::pos2(body.left() + 3.0, y),
                            egui::pos2(body.right() - 3.0 - if i == 2 { 3.5 } else { 0.0 }, y),
                        ],
                        thin,
                    );
                }
            }
            NavIcon::Settings => {
                // Dos deslizadores: el ajuste clasico.
                for i in 0..2 {
                    let y = c.y - 4.0 + i as f32 * 8.0;
                    p.line_segment(
                        [egui::pos2(c.x - 7.5, y), egui::pos2(c.x + 7.5, y)],
                        thin,
                    );
                    let kx = if i == 0 { c.x - 2.4 } else { c.x + 2.8 };
                    p.circle_filled(egui::pos2(kx, y), 2.7, color);
                }
            }
        }
    }

    /// Una pestana del rail: el icono y, debajo, su nombre, para que cada
    /// pagina se entienda sin pasar el raton por encima. La activa lleva el
    /// mismo relleno magenta que el resto de selecciones.
    fn rail_icon(ui: &mut egui::Ui, icon: NavIcon, label: &str, active: bool) -> egui::Response {
        let w = ui.available_width().max(44.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), egui::Sense::click());
        let ctx = ui.ctx().clone();
        let h = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
        let p = ui.painter();
        if active {
            p.rect_filled(rect, 12, seleccionado());
            p.rect_stroke(
                rect,
                12,
                egui::Stroke::new(
                    1.0_f32,
                    acento_a(90),
                ),
                egui::StrokeKind::Inside,
            );
        } else if h > 0.01 {
            p.rect_filled(
                rect,
                12,
                Color32::from_rgba_unmultiplied(255, 255, 255, (14.0 * h) as u8),
            );
        }
        let ink = if active {
            if modo_evento() {
                ORO
            } else {
                Color32::from_rgb(255, 150, 196)
            }
        } else {
            mix(SOFT, Color32::WHITE, h * 0.5)
        };
        nav_icon(p, egui::pos2(rect.center().x, rect.top() + 16.0), icon, ink);
        // El nombre entra entero en los cinco idiomas; si alguno se pasara, se
        // encoge medio punto antes que recortarlo.
        // En la pestana activa el nombre va casi blanco: el rosa del icono se
        // pierde sobre el relleno magenta.
        let name_color = if active {
            if modo_evento() {
                Color32::from_rgb(255, 244, 220)
            } else {
                Color32::from_rgb(255, 231, 241)
            }
        } else {
            mix(MUTED, TEXT, h)
        };
        let inner_w = (rect.width() - 6.0).max(24.0);
        let mut size = 9.5_f32;
        let galley = loop {
            let g = p.layout_no_wrap(
                label.to_owned(),
                egui::FontId::new(size, egui::FontFamily::Proportional),
                name_color,
            );
            if g.size().x <= inner_w || size <= 8.0 {
                break g;
            }
            size -= 0.5;
        };
        p.galley(
            egui::pos2(
                rect.center().x - galley.size().x * 0.5,
                rect.bottom() - 9.0,
            ),
            galley,
            name_color,
        );
        resp.on_hover_text(label)
            .on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// La esquina del jugador: avatar y nombre; el clic abre el perfil.
    fn top_account(
        ui: &mut egui::Ui,
        name: Option<&str>,
        foto: Option<&egui::TextureHandle>,
        unnamed: &str,
    ) -> egui::Response {
        let shown = name.unwrap_or(unnamed).to_string();
        let font = egui::FontId::new(13.0, egui::FontFamily::Proportional);
        let galley = ui.painter().layout_no_wrap(shown.clone(), font.clone(), TEXT);
        let tw = galley.size().x.min(150.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(57.0 + tw, 40.0), egui::Sense::click());
        let h = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
        let p = ui.painter();
        // Pastilla oscura con borde que se enciende en magenta al pasar por
        // encima; el mismo lenguaje que las tarjetas del resto del launcher.
        p.rect(
            rect,
            12,
            mix(GLASS, GLASS_HI, h),
            egui::Stroke::new(1.0_f32, mix(EDGE, acento_a(150), h)),
            egui::StrokeKind::Inside,
        );
        if h > 0.0 {
            p.rect(
                egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height() - 16.0)).translate(egui::vec2(0.0, 8.0)),
                1.5,
                acento_a((200.0 * h) as u8),
                egui::Stroke::NONE,
                egui::StrokeKind::Inside,
            );
        }
        let av = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 8.0, rect.center().y - 14.0),
            egui::vec2(28.0, 28.0),
        );
        paint_avatar(p, av, name, foto);
        let mut label = shown;
        if galley.size().x > tw {
            label = label.chars().take(16).collect::<String>() + "…";
        }
        p.text(
            egui::pos2(av.right() + 9.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &label,
            font,
            if name.is_some() { TEXT } else { SOFT },
        );
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// El selector de perfil de la barra inferior: nombre de la instancia,
    /// version debajo y la flecha que despliega la lista hacia arriba.
    /// Corta un texto con "…" hasta que quepa en `room` px. Se mide letra a
    /// letra, asi un nombre largo nunca se mete debajo de la flecha.
    fn recorta(p: &egui::Painter, s: &str, font: &egui::FontId, room: f32) -> String {
        if p.layout_no_wrap(s.to_string(), font.clone(), TEXT)
            .size()
            .x
            <= room
        {
            return s.to_string();
        }
        let mut cut = String::new();
        for c in s.chars() {
            let mut probe = cut.clone();
            probe.push(c);
            probe.push('…');
            if p.layout_no_wrap(probe, font.clone(), TEXT).size().x > room {
                break;
            }
            cut.push(c);
        }
        cut.trim_end().to_string() + "…"
    }

    /// Etiqueta dorada de la version exclusiva del evento.
    fn etiqueta_exclusiva(ui: &mut egui::Ui) {
        egui::Frame::NONE
            .fill(Color32::from_rgb(56, 42, 16))
            .stroke(egui::Stroke::new(1.0_f32, ORO))
            .corner_radius(7)
            .inner_margin(egui::Margin::symmetric(9, 3))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(EVENTO_ETIQUETA)
                        .size(9.5)
                        .strong()
                        .color(ORO),
                );
            });
    }

    fn profile_selector(
        ui: &mut egui::Ui,
        name: &str,
        version: &str,
        open: bool,
        es_evento: bool,
        game: GameVersion,
    ) -> egui::Response {
        const W: f32 = 320.0;
        const H: f32 = 52.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(W, H), egui::Sense::click());
        let h = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered() || open, 0.12);
        let p = ui.painter();
        p.rect(
            rect,
            13,
            mix(GLASS, GLASS_HI, h),
            egui::Stroke::new(
                1.0_f32,
                if open {
                    acento()
                } else {
                    mix(EDGE, acento_a(130), h)
                },
            ),
            egui::StrokeKind::Inside,
        );
        // Filo magenta a la izquierda cuando la lista esta abierta: marca el
        // selector activo sin recargar la caja.
        if open || h > 0.0 {
            let a = if open { 255.0 } else { 190.0 * h };
            p.rect(
                egui::Rect::from_min_size(
                    rect.min + egui::vec2(0.0, 10.0),
                    egui::vec2(3.0, rect.height() - 20.0),
                ),
                1.5,
                acento_a(a as u8),
                egui::Stroke::NONE,
                egui::StrokeKind::Inside,
            );
        }
        // El avatar es de la instancia, no del usuario: el icono por defecto de
        // su version. La foto de perfil vive en la cabecera y en su dialogo.
        let av = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 12.0, rect.center().y - 17.0),
            egui::vec2(34.0, 34.0),
        );
        let ppp = ui.ctx().pixels_per_point().max(0.5);
        let av_px = (av.width() * ppp).round().max(8.0) as usize;
        if let Some(tex) = version_icon_tex(ui.ctx(), game, av_px) {
            let side = av_px as f32 / ppp;
            let dst = egui::Rect::from_min_size(
                egui::pos2(
                    ((av.center().x - side * 0.5) * ppp).round() / ppp,
                    ((av.center().y - side * 0.5) * ppp).round() / ppp,
                ),
                egui::vec2(side, side),
            );
            ui.painter().image(
                tex.id(),
                dst,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        let name_font = egui::FontId::new(13.5, egui::FontFamily::Proportional);
        // La flecha vive en los ultimos 36 px: el nombre se corta antes de
        // llegar a ella, para que nunca se solapen.
        let room = W - 12.0 - 34.0 - 10.0 - 40.0;
        let x_txt = av.right() + 10.0;
        let shown = recorta(p, name, &name_font, room);
        p.text(
            egui::pos2(x_txt, rect.center().y - 7.5),
            egui::Align2::LEFT_CENTER,
            &shown,
            name_font,
            TEXT,
        );
        let ver_font = egui::FontId::new(10.5, egui::FontFamily::Proportional);
        p.text(
            egui::pos2(x_txt, rect.center().y + 9.5),
            egui::Align2::LEFT_CENTER,
            recorta(p, version, &ver_font, room),
            ver_font,
            if modo_evento() || es_evento { ORO } else { SOFT },
        );
        let c = egui::pos2(rect.right() - 20.0, rect.center().y);
        p.circle_filled(c, 12.0, mix(GLASS_HI, acento_a(64), h));
        let ink = egui::Stroke::new(1.8_f32, if open { acento() } else { mix(MUTED, acento(), h) });
        p.line_segment(
            [egui::pos2(c.x - 5.0, c.y - 2.5), egui::pos2(c.x, c.y + 2.0)],
            ink,
        );
        p.line_segment(
            [egui::pos2(c.x, c.y + 2.0), egui::pos2(c.x + 5.0, c.y - 2.5)],
            ink,
        );
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn field_label(ui: &mut egui::Ui, text: &str) {
        ui.label(RichText::new(text).size(10.5).color(MUTED).strong());
        ui.add_space(4.0);
    }

    fn framed_input(ui: &mut egui::Ui, value: &mut String) {
        let w = ui.available_width();
        framed_input_hint(ui, value, "", w, 40, 22.0);
    }

    /// Same dark field as `framed_input`, with a placeholder and an explicit
    /// width. Used by the game folder and resolution inputs.
    fn framed_input_hint(
        ui: &mut egui::Ui,
        value: &mut String,
        hint: &str,
        total_width: f32,
        char_limit: usize,
        text_height: f32,
    ) {
        let inner = (total_width - 20.0).max(80.0);
        egui::Frame::NONE
            .fill(Color32::from_rgb(26, 24, 28))
            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(76, 66, 82)))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(inner);
                ui.add_sized(
                    [inner, text_height],
                    egui::TextEdit::singleline(value)
                        .frame(false)
                        .hint_text(hint)
                        .background_color(Color32::TRANSPARENT)
                        .text_color(TEXT)
                        .char_limit(char_limit),
                );
            });
    }

    /// Small isometric grass block for the create-installation page, where the
    /// official launcher shows the installation icon.
    fn block_icon(ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(58.0, 58.0), egui::Sense::hover());
        let c = rect.center();
        let p = ui.painter();
        let stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(38, 30, 26));
        let top = vec![
            c + egui::vec2(0.0, -22.0),
            c + egui::vec2(23.0, -8.0),
            c + egui::vec2(0.0, 7.0),
            c + egui::vec2(-23.0, -8.0),
        ];
        let left = vec![
            c + egui::vec2(-23.0, -8.0),
            c + egui::vec2(0.0, 7.0),
            c + egui::vec2(0.0, 31.0),
            c + egui::vec2(-23.0, 16.0),
        ];
        let right = vec![
            c + egui::vec2(23.0, -8.0),
            c + egui::vec2(0.0, 7.0),
            c + egui::vec2(0.0, 31.0),
            c + egui::vec2(23.0, 16.0),
        ];
        p.add(egui::Shape::convex_polygon(
            top,
            Color32::from_rgb(100, 162, 65),
            stroke,
        ));
        p.add(egui::Shape::convex_polygon(
            left,
            Color32::from_rgb(122, 81, 54),
            stroke,
        ));
        p.add(egui::Shape::convex_polygon(
            right,
            Color32::from_rgb(91, 59, 40),
            stroke,
        ));
    }

    /// The big magenta action button, with a hover that eases instead of snapping.
    fn hero_button(
        ui: &mut egui::Ui,
        text: &str,
        width: f32,
        height: f32,
        enabled: bool,
    ) -> egui::Response {
        let (rect, resp) = ui
            .allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
        let ctx = ui.ctx().clone();
        let h = ctx.animate_bool_with_time(
            resp.id.with("hover"),
            enabled && resp.hovered(),
            0.15,
        );
        let d = ctx.animate_bool_with_time(
            resp.id.with("down"),
            enabled && resp.is_pointer_button_down_on(),
            0.06,
        );
        let idle = if enabled { acento() } else { Color32::from_rgb(96, 58, 82) };
        let fill = mix(mix(idle, acento_hover(), h), acento_press(), d);
        let p = ui.painter();
        if h > 0.01 {
            // Soft halo that fades in under the pointer.
            p.rect(
                rect.expand(3.0 * h),
                17.0,
                acento_a((26.0 * h) as u8),
                egui::Stroke::NONE,
                egui::StrokeKind::Outside,
            );
        }
        p.rect(
            rect,
            14.0,
            fill,
            egui::Stroke::new(
                1.0_f32,
                mix(acento_borde(), Color32::WHITE, h * 0.7),
            ),
            egui::StrokeKind::Inside,
        );
        let inner_w = (rect.width() - 36.0).max(40.0);
        let mut size = 24.0_f32;
        let galley = loop {
            let g = p.layout_no_wrap(
                text.to_owned(),
                display(size),
                Color32::from_rgb(255, 250, 252),
            );
            if g.size().x <= inner_w || size <= 14.0 {
                break g;
            }
            size = (size - 0.5).max(14.0);
        };
        p.galley(rect.center() - galley.size() * 0.5, galley, Color32::WHITE);
        if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }

    /// One language shortcut in the rail. The active one is filled magenta so
    /// the current language is obvious without opening a dropdown.
    fn lang_pill(ui: &mut egui::Ui, code: &str, active: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 27.0), egui::Sense::click());
        let ctx = ui.ctx().clone();
        let h = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered(), 0.12);
        let idle = mix(
            Color32::from_rgba_unmultiplied(255, 255, 255, 12),
            Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            h,
        );
        let fill = if active { acento() } else { idle };
        ui.painter().rect(
            rect,
            8.0,
            fill,
            egui::Stroke::new(
                1.0_f32,
                if active {
                    acento()
                } else {
                    mix(EDGE, acento_a(130), h)
                },
            ),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            code,
            display(12.5),
            if active { Color32::from_rgb(24, 10, 20) } else { SOFT },
        );
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// A rounded bar in the launcher palette. `frac` is 0..1.
    fn accent_bar(ui: &mut egui::Ui, width: f32, height: f32, frac: f32, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(
            rect,
            height * 0.5,
            Color32::from_rgba_unmultiplied(255, 255, 255, 10),
        );
        let frac = frac.clamp(0.0, 1.0);
        if frac > 0.0 {
            let fill = egui::Rect::from_min_size(
                rect.min,
                egui::vec2((rect.width() * frac).max(height), height),
            );
            p.rect_filled(
                fill,
                height * 0.5,
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 225),
            );
        }
    }

    /// One side of the performance card: label, number and a small bar.
    /// `scale` is the shared ceiling for both bars, so their lengths keep the
    /// real ratio instead of flattening against a fixed 120 fps.
    fn fps_meter(
        ui: &mut egui::Ui,
        label: &str,
        value: Option<u32>,
        color: Color32,
        width: f32,
        scale: u32,
    ) {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(disp(label, 12.0).color(MUTED));
                ui.add_space(8.0);
                match value {
                    Some(v) => ui.label(disp(format!("{v} fps"), 24.0).color(color)),
                    None => ui.label(disp("—", 24.0).color(MUTED)),
                };
            });
            ui.add_space(5.0);
            let frac = match value {
                Some(v) if scale > 0 => (v as f32 / scale as f32).clamp(0.0, 1.0),
                _ => 0.0,
            };
            accent_bar(ui, width, 8.0, frac, color);
        });
    }

    /// Five segments, one per captured reading.
    fn bench_progress(ui: &mut egui::Ui, width: f32, frac: f32, color: Color32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), egui::Sense::hover());
        let gap = 5.0;
        let seg = ((rect.width() - gap * (BENCH_STEPS as f32 - 1.0)) / BENCH_STEPS as f32).max(1.0);
        for i in 0..BENCH_STEPS {
            let r = egui::Rect::from_min_size(
                egui::pos2(rect.left() + i as f32 * (seg + gap), rect.top()),
                egui::vec2(seg, rect.height()),
            );
            let done = i as f32 + 1.0 <= frac * BENCH_STEPS as f32 + 0.001;
            ui.painter().rect_filled(
                r,
                3.0,
                if done {
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 225)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 12)
                },
            );
        }
    }

    pub fn gui(opts: Options) -> R<()> {
        // Modo captura del arranque: escribe los PNG y sale sin abrir ventana.
        if let Ok(dir) = std::env::var("RUSTIUM_ARRANQUE_PNG") {
            return arranque_a_png(&dir, 1120, 680);
        }
        // Arnes: tamano interior y posicion en puntos, para probar recortes de
        // layout sin depender del monitor. `RUSTIUM_OCULTA=1` deja la ventana
        // oculta: las capturas del arnes siguen saliendo del framebuffer.
        let tam = std::env::var("RUSTIUM_TAM").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some([w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?])
        });
        let pos = std::env::var("RUSTIUM_POS").ok().and_then(|v| {
            let (x, y) = v.split_once(',')?;
            Some([x.trim().parse::<f32>().ok()?, y.trim().parse::<f32>().ok()?])
        });
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(NAME)
            .with_inner_size(tam.unwrap_or([1120.0, 680.0]))
            .with_min_inner_size([1000.0, 600.0])
            .with_icon(app_icon())
            // Shown once the first frame is drawn, so the light background
            // Windows paints on a fresh window never flashes at the user.
            .with_visible(false);
        if let Some(p) = pos {
            viewport = viewport.with_position(p);
        }
        let options = eframe::NativeOptions {
            viewport,
            ..Default::default()
        };
        eframe::run_native(
            NAME,
            options,
            Box::new(move |cc| {
                load_fonts(&cc.egui_ctx);
                Ok(Box::new(Window::new(opts)))
            }),
        )
        .map_err(|e| format!("could not open the window: {e}"))
    }

    /// Trocea un array JSON de objetos en sus objetos, sin dependencias. Sirve
    /// para la lista de releases de GitHub.
    fn json_objects(body: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let Some(open) = body.find('[') else {
            return out;
        };
        let base = open;
        let mut depth = 0usize;
        let mut start = 0usize;
        let mut in_str = false;
        let mut escape = false;
        for (i, &c) in body[base..].as_bytes().iter().enumerate() {
            if in_str {
                if escape {
                    escape = false;
                } else if c == b'\\' {
                    escape = true;
                } else if c == b'"' {
                    in_str = false;
                }
                continue;
            }
            match c {
                b'"' => in_str = true,
                b'{' => {
                    if depth == 0 {
                        start = i;
                    }
                    depth += 1;
                }
                b'}' => {
                    if depth > 0 {
                        depth -= 1;
                        if depth == 0 {
                            out.push(&body[base + start..base + i + 1]);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// "2026-12-10T11:12:50Z" -> "10/12/2026".
    fn fecha_release(s: &str) -> String {
        let d = s.get(0..10).unwrap_or("");
        let mut it = d.split('-');
        match (it.next(), it.next(), it.next()) {
            (Some(y), Some(m), Some(d)) if y.len() == 4 => format!("{d}/{m}/{y}"),
            _ => d.to_string(),
        }
    }

    /// Quita el markdown de una linea: negritas, cursivas, codigo, enlaces y
    /// marcas de titulo. Lo que queda es texto plano, tal como se lee.
    fn sin_markdown(linea: &str) -> String {
        let mut s = linea.to_string();
        // ![texto](url) y [texto](url) -> texto. Cada vuelta quita uno, asi que
        // el bucle acaba.
        loop {
            let Some(a) = s.find('[') else { break };
            let Some(cierre) = s[a..].find("](").map(|d| a + d) else { break };
            let Some(close_rel) = s[cierre + 2..].find(')') else { break };
            let texto = s[a + 1..cierre].to_string();
            let ini = if a > 0 && s.as_bytes()[a - 1] == b'!' { a - 1 } else { a };
            let fin = cierre + 2 + close_rel + 1;
            s = format!("{}{}{}", &s[..ini], texto, &s[fin..]);
        }
        for c in ["**", "__", "~~", "`"] {
            s = s.replace(c, "");
        }
        let s = s.replace('*', " ");
        // Tablas Markdown: los separadores y las barras no son texto.
        let s = s.replace('|', " ");
        // Etiquetas HTML sueltas (<br>, <img ...>, <details>): se quitan.
        let mut sin_html = String::with_capacity(s.len());
        let mut dentro = false;
        for c in s.chars() {
            if c == '<' {
                dentro = true;
            } else if c == '>' && dentro {
                dentro = false;
                sin_html.push(' ');
            } else if !dentro {
                sin_html.push(c);
            }
        }
        let s = sin_html;
        // Las barras invertidas solo escapan signos en markdown: se quitan.
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(&n) = chars.peek() {
                    if n.is_ascii_punctuation() {
                        out.push(n);
                        chars.next();
                        continue;
                    }
                }
            }
            out.push(c);
        }
        out.trim().trim_start_matches(['#', '>']).trim().to_string()
    }

    /// Texto que va despues de una marca de lista (`- `, `* `, `+ ` o `1. `).
    fn texto_de_lista(l: &str) -> Option<&str> {
        if let Some(rest) = l.strip_prefix("- ") {
            return Some(rest);
        }
        if let Some(rest) = l.strip_prefix("* ") {
            return Some(rest);
        }
        if let Some(rest) = l.strip_prefix("+ ") {
            return Some(rest);
        }
        let digitos = l.chars().take_while(|c| c.is_ascii_digit()).count();
        if digitos > 0 {
            let resto = &l[digitos..];
            if let Some(rest) = resto.strip_prefix(". ") {
                return Some(rest);
            }
            if let Some(rest) = resto.strip_prefix(") ") {
                return Some(rest);
            }
        }
        None
    }

    /// Parte en espanol de una nota de release: todo lo que va antes de la
    /// linea `---` que separa la version inglesa. Cada punto y cada parrafo
    /// quedan en una linea propia, ya sin markdown.
    fn nota_espanola(body: &str) -> Vec<String> {
        let mut lineas = Vec::new();
        let mut actual = String::new();
        let cerrar = |actual: &mut String, lineas: &mut Vec<String>| {
            let t = actual.trim();
            if !t.is_empty() {
                lineas.push(t.to_string());
            }
            actual.clear();
        };
        for line in body.lines() {
            let l = line.trim();
            if l == "---" || l == "***" || l == "___" {
                break;
            }
            if l.is_empty() {
                cerrar(&mut actual, &mut lineas);
                continue;
            }
            let minuscula = l.to_lowercase();
            if l.starts_with('#') && minuscula.contains("english") {
                // Sin separador `---`: la version inglesa empieza aqui.
                break;
            }
            if l.starts_with("```") {
                continue;
            }
            // Los titulos no van al cuerpo: la tarjeta ya ensena el titulo de
            // la release.
            if l.starts_with('#') {
                cerrar(&mut actual, &mut lineas);
                continue;
            }
            // Separadores de tablas Markdown: solo guiones, dos puntos y barras.
            if l.chars().all(|c| matches!(c, '-' | ':' | '|' | ' ')) && l.contains('-') {
                continue;
            }
            if let Some(resto) = texto_de_lista(l) {
                cerrar(&mut actual, &mut lineas);
                let resto = resto
                    .trim_start_matches("[ ] ")
                    .trim_start_matches("[x] ")
                    .trim_start_matches("[X] ");
                let limpio = sin_markdown(resto);
                if !limpio.is_empty() {
                    actual.push_str(&limpio);
                }
                continue;
            }
            let limpio = sin_markdown(l);
            if limpio.is_empty() {
                continue;
            }
            // Una linea partida por el ancho del release sigue en el mismo
            // punto o parrafo.
            if !actual.is_empty() {
                actual.push(' ');
            }
            actual.push_str(&limpio);
        }
        cerrar(&mut actual, &mut lineas);
        lineas
    }

    /// Texto de la tarjeta cerrada: el primer parrafo, cortado por palabra.
    pub(crate) fn resumen_release(body: &str) -> String {
        let parrafos = nota_espanola(body);
        let primero = parrafos.first().cloned().unwrap_or_default();
        cortar_palabra(&primero, 180)
    }

    /// Texto de la tarjeta abierta: la nota entera en espanol, una linea por
    /// punto y sin parrafos largos.
    pub(crate) fn nota_release(body: &str) -> String {
        let lineas = nota_espanola(body);
        let todo = lineas.join("\n");
        cortar_palabra(&todo, 1400)
    }

    /// Corta en el ultimo espacio antes del limite, para no partir palabras.
    fn cortar_palabra(texto: &str, limite: usize) -> String {
        if texto.chars().count() <= limite {
            return texto.to_string();
        }
        let mut out: String = texto.chars().take(limite).collect();
        if let Some(corte) = out.rfind(' ') {
            out.truncate(corte);
        }
        out.push('…');
        out
    }

    /// Nota en espanol para una release que en GitHub solo tiene ingles.
    fn nota_especial(tag: &str) -> Option<&'static str> {
        match tag {
            "v0.1.0" => Some(
                "Launcher y port en Rust de la primera versión de Minecraft (rd-132211).\n\n\
                 - Instalador para Windows x64, se instala por usuario en `%LOCALAPPDATA%\\Rustium`, sin pedir permisos de administrador.\n\
                 - Ejecuta el port de rd-132211 con las texturas de la copia que ya tengas en el PC, o con las suyas si no hay ninguna.\n\
                 - Cinco idiomas: inglés, español, portugués, francés y alemán.\n\
                 - Sin cuenta de Microsoft y sin descargar nada de Mojang.\n\n\
                 El actualizador de la 0.1.0 lee el instalador de esta release junto con su `size` y su SHA-256 publicado, así que no se descarga ni se ejecuta nada si ambos no coinciden.",
            ),
            _ => None,
        }
    }

    /// Novedades del proyecto: las releases publicadas en GitHub. Sin red
    /// devuelve una lista vacia y la pestana usa el historial local.
    fn fetch_releases() -> Vec<ReleaseCard> {
        // Arnes: `RUSTIUM_SIN_RED=1` prueba el respaldo sin salir a la red.
        if std::env::var_os("RUSTIUM_SIN_RED").is_some() {
            return Vec::new();
        }
        // Todas las releases publicadas, desde la primera (v0.1.0): asi las
        // Novedades empiezan en el punto 0 y no en la dozaba mas reciente.
        let url = "https://api.github.com/repos/DandiMC/Rustium/releases?per_page=100";
        let body = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(6))
            .build()
            .get(url)
            .set("User-Agent", &format!("{NAME}/{VERSION}"))
            .set("Accept", "application/vnd.github+json")
            .call()
            .ok()
            .and_then(|r| r.into_string().ok())
            .unwrap_or_default();
        let mut out = Vec::new();
        for obj in json_objects(&body) {
            let tag = json_field(obj, "tag_name").unwrap_or_default();
            if tag.trim().is_empty() {
                continue;
            }
            let title = json_field(obj, "name")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| tag.clone());
            let date = fecha_release(&json_field(obj, "published_at").unwrap_or_default());
            let crudo = json_field(obj, "body").unwrap_or_default();
            // Releases antiguas sin parte en espanol (v0.1.0 solo trae ingles):
            // se usa su nota traducida para la tarjeta.
            let crudo = match nota_especial(&tag) {
                Some(es) => es.to_string(),
                None => crudo,
            };
            // La primera linea suele repetir el titulo de la release; la
            // tarjeta ya lo ensena, asi que no se repite en el cuerpo.
            let mut lineas = nota_espanola(&crudo);
            if lineas
                .first()
                .map(|l| l.eq_ignore_ascii_case(title.trim()) || l.eq_ignore_ascii_case(tag.trim()))
                .unwrap_or(false)
            {
                lineas.remove(0);
            }
            let short = cortar_palabra(lineas.first().map(String::as_str).unwrap_or(""), 300);
            let body = cortar_palabra(&lineas.join("\n"), 1400);
            out.push(ReleaseCard { title, date, short, body, tag });
        }
        out
    }

    /// Borrador del dialogo de opciones de la instancia. Vive en la ventana y
    /// no se recrea cada frame: si se recreara, el desplegable de version y el
    /// nombre volverian al valor guardado antes de pulsar Guardar (y la version
    /// elegida nunca llegaba al juego).
    struct InstanceDraft {
        id: String,
        inst: Instance,
        name: String,
        dir: String,
        width: String,
        height: String,
    }

    /// Una release de GitHub, tal como la pinta la pestana de noticias.
    #[derive(Clone)]
    struct ReleaseCard {
        title: String,
        date: String,
        /// Primer parrafo limpio (tarjeta cerrada).
        short: String,
        /// Nota completa en espanol, sin markdown (tarjeta abierta).
        body: String,
        tag: String,
    }

    struct Window {
        opts: Options,
        lang: Lang,
        log: Vec<String>,
        busy: bool,
        status: String,
        rx: Option<Receiver<Msg>>,
        det: Detection,
        path: String,
        tab: Tab,
        show: Option<Panel>,
        upd: Option<Update>,
        upd_rx: Option<Receiver<Option<Update>>>,
        dl_rx: Option<Receiver<UpMsg>>,
        progress: Arc<AtomicU64>,
        total: u64,
        dl_done: Option<PathBuf>,
        dl_err: Option<String>,
        starting_setup: bool,
        news_open: Vec<bool>,
        /// (lang, title, date, summary, body, version, art code)
        local_news: Vec<(String, String, String, String, String, String, usize)>,
        bench: Option<BenchRun>,
        bench_fps: Option<u32>,
        bench_java: Option<u32>,
        /// Why the last measurement could not start, shown under the button.
        bench_err: Option<String>,
        /// One flag per `GameVersion::ALL`, filled once so the rail can draw its
        /// ready/replacement dots without decoding five jars every frame.
        version_ready: Vec<bool>,
        /// One entry per rail row, in the order they are drawn.
        instances: Vec<Instance>,
        sel: usize,
        show_instance: bool,
        /// Pagina con todas las instancias, abierta desde el rail.
        show_instances: bool,
        inst_draft: Option<InstanceDraft>,
        /// Error del dialogo de opciones (nombre invalido).
        inst_err: Option<String>,
        /// Error de la pagina de instancia nueva (nombre invalido).
        new_err: Option<String>,
        /// Releases de GitHub para la pestana de noticias.
        releases: Vec<ReleaseCard>,
        rel_rx: Option<Receiver<Vec<ReleaseCard>>>,
        /// Si el desplegable de perfil de la barra inferior esta abierto.
        profile_menu: bool,
        /// Panel oculto de multijugador: cinco clics en el logo lo abren.
        show_multi: bool,
        /// Configuracion visible de servidor (pestana Servidor).
        red_modo: String,
        red_ip: String,
        red_puerto: String,
        red_nombre: String,
        /// Servidores guardados (servers.txt), borrador y aviso del ultimo guardado.
        servidores: Vec<ServidorGuardado>,
        srv_nombre: String,
        srv_msg: Option<(String, bool)>,
        /// IP local del PC para enseñarla al crear servidor.
        ip_local: String,
        /// Clics seguidos en el logo, para la ruta secreta.
        logo_clics: u8,
        /// Momento del último clic que contó para abrir el panel.
        logo_ultimo: Option<std::time::Instant>,
        show_new: bool,
        skins: SkinStore,
        skin_add: Option<SkinAddDraft>,
        skin_rename: Option<(String, String)>,
        skin_err: Option<String>,
        skin_notice: Option<String>,
        new_inst: NewInstance,
        /// The first frame brings the saved instance into view; after that the
        /// list stays where the player left it.
        worlds: Vec<WorldRow>,
        /// Categoría de Mundos: 0 = Solo jugador, 1 = Multijugador.
        mundos_cat: u8,
        /// Carpeta del mundo elegido en una card de Mundos; manda al jugar.
        mundo_juego: Option<PathBuf>,
        /// Two-step delete: the button turns into "Sure?" until it is confirmed.
        confirm_delete: Option<String>,
        /// Where the selected build and its level.dat live; "Open folder" shows
        /// this instead of the .minecraft textures folder.
        game_dir: PathBuf,
        /// 0..1, restarted whenever the tab changes so the view eases in.
        fade: f32,
        /// The panel of the selected instance fades in when it changes, so
        /// picking one in the rail feels like a change of scene.
        hero_fade: f32,
        hero_key: String,
        shown_tab: Tab,
        shots: Vec<ShotRow>,
        /// Players online, as counted by the project's own endpoint.
        online: Option<u64>,
        online_rx: Option<Receiver<Option<u64>>>,
        online_t: std::time::Instant,
        /// The name chosen for this installation, once the server answers.
        profile: Option<Profile>,
        profile_rx: Option<Receiver<ProfileMsg>>,
        show_profile: bool,
        profile_text: String,
        profile_err: Option<String>,
        profile_saving: bool,
        /// Foto de perfil elegida a mano (`perfil.png` en la carpeta de datos).
        foto_perfil: Option<egui::TextureHandle>,
        foto_intentada: bool,
        foto_err: Option<String>,
        /// When the window opened, for the intro animation.
        t0: std::time::Instant,
        /// Cuando el jugador salta el arranque con un clic o una tecla.
        saltado: Option<std::time::Instant>,
        /// Arnes de ventana: carpeta, tiempos y capturas pedidas.
        cap_dir: Option<std::path::PathBuf>,
        cap_t: Vec<f32>,
        cap_i: usize,
        cap_espera: Vec<String>,
        /// Salto automatico del arnes: (es_tecla, segundo).
        salto_auto: Option<(bool, f32)>,
        salto_auto_hecho: bool,
        /// Abre el perfil solo, para la captura.
        abre_perfil: bool,
        /// Medidor de fluidez del arranque.
        dt_min: f32,
        dt_max: f32,
        dt_suma: f32,
        dt_n: u32,
        arranque_fin: Option<f32>,
        /// Set on the first drawn frame, when the window is allowed to show.
        revealed: bool,
        /// Pasadas del ajuste de ventana: 0 sin empezar, `PASADAS` ya esta.
        geo: u8,
        /// Lo pedido al sistema, para saber si ya lo ha aplicado.
        geo_obj: Option<((u32, u32), (i32, i32))>,
        /// La geometria ya se guardo al cerrar.
        geo_guardada: bool,
        /// Arranque medido: instancias y construccion de la ventana, en ms.
        ms_arranque: (f64, f64),
        /// El tamano de la ventana se imprime una vez, no en cada cuadro.
        cap_anunciado: bool,
        /// Arnes: clics automaticos, (segundo, punto en la ventana).
        clics: Vec<(f32, egui::Pos2)>,
        clic_i: usize,
        clic_paso: u8,
        /// Arnes: rueda del raton `t:x,y,dy` para probar el scroll.
        rueda: Vec<(f32, egui::Pos2, f32)>,
        rueda_i: usize,
        rueda_paso: u8,
        /// Fin del modo evento (.rustium exclusivo): tema dorado y version especial.
        evento_hasta: Option<std::time::Instant>,
        /// Inicio de la intro del evento; None cuando ya termino o se salto.
        evento_inicio: Option<std::time::Instant>,
        /// Si ya se hizo el salto automatico a la pestana de servidores.
        evento_salto_hecho: bool,
        /// Momento de volver a Inicio despues de ensenar la pestana de servidores.
        evento_vuelta: Option<std::time::Instant>,
        /// Pagina de importar jars originales (texturas y sonidos).
        show_importar: bool,
        /// Interruptor general de lo importado.
        jar_activo: bool,
        /// El aviso del EULA ya no se muestra.
        jar_eula: bool,
        /// Descarga en curso y grupo al que pertenece.
        jar_dl: Option<Receiver<JarMsg>>,
        jar_dl_grupo: Option<usize>,
        /// Ultimo resultado de importar o quitar, y si es un error.
        jar_msg: Option<(String, bool)>,
        /// Grupo cuya descarga espera a que el jugador acepte el aviso.
        jar_eula_pendiente: Option<usize>,
        /// Visor de registros: lineas leidas del archivo, filtro y aviso.
        logs_lines: Vec<String>,
        logs_filtro: String,
        logs_nivel: u8,
        logs_msg: Option<(String, bool)>,
        /// Un aviso de Ajustes (ventana restablecida, etc.).
        aj_msg: Option<(String, bool)>,
        /// El inicio de sesion se anota una sola vez en el registro.
        started_log: bool,
        /// Las lineas del archivo ya se leyeron para el visor.
        logs_cargado: bool,
    }

    impl Window {
        fn new(mut opts: Options) -> Self {
            let lang = opts.lang;
            let t = texts(lang);
            let det = detect_atlas(&opts);
            let status = det.summary(&t);
            let path = det.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
            let which = std::env::var("RUSTIUM_PANEL").unwrap_or_default();
            let red_modo_inicial = red_modo_valido(&opts.red_modo);
            let red_ip_inicial = limpiar_valor_config(&opts.red_ip);
            let red_puerto_inicial = limpiar_valor_config(&opts.red_puerto);
            let red_nombre_inicial = limpiar_valor_config(&opts.nombre);
            let show = match which.as_str() {
                "how" | "instalar" => Some(Panel::How),
                "legal" => Some(Panel::Legal),
                _ => None,
            };
            let tab = match which.as_str() {
                "news" | "novedades" => Tab::News,
                "worlds" | "mundos" => Tab::Worlds,
                "shots" | "capturas" => Tab::Shots,
                "skins" => Tab::Skins,
                "server" | "servidor" | "multiplayer" | "multijugador" => Tab::Server,
                "logs" | "registro" => Tab::Logs,
                "settings" | "ajustes" => Tab::Settings,
                _ => Tab::Home,
            };
            let evento_on = evento_disponible()
                && opts
                    .rustium_archivo
                    .as_ref()
                    .map_or(false, |a| a.es_evento());
            // El evento abre directo en la pestana de servidores (debajo de la intro).
            let tab = if evento_on { Tab::Server } else { tab };
            // Arnes: importar skins compartidas sin abrir el selector nativo.
            // Formato: ruta[|nombre[|classic|slim]]; varias con ';'.
            let mut skins = SkinStore::load();
            let mut skin_err_inicial: Option<String> = None;
            if let Ok(list) = std::env::var("RUSTIUM_SKIN_ADD") {
                let modelo = std::env::var("RUSTIUM_SKIN_MODEL")
                    .ok()
                    .map(|m| SkinModel::parse(&m))
                    .unwrap_or(SkinModel::Classic);
                for spec in list.split(';').filter(|s| !s.trim().is_empty()) {
                    let parts: Vec<&str> = spec.split('|').collect();
                    let path = PathBuf::from(parts[0].trim());
                    let name = parts.get(1).map(|s| s.trim()).filter(|s| !s.is_empty());
                    let model = parts
                        .get(2)
                        .map(|s| SkinModel::parse(s.trim()))
                        .unwrap_or(modelo);
                    let result = skins.add_from_file(&path, model);
                    match result {
                        Ok(added) => {
                            if let Some(want) = name {
                                if let Some(file) = skins
                                    .skins
                                    .iter()
                                    .find(|s| s.name == added)
                                    .map(|s| s.file.clone())
                                {
                                    let _ = skins.rename(&file, want);
                                }
                            }
                            println!("SKIN anadida {}", path.display());
                        }
                        Err(e) => {
                            println!("SKIN error {:?} {}", e, path.display());
                            skin_err_inicial =
                                Some(skin_error_text(&e, &skin_texts(lang)).to_string());
                        }
                    }
                }
            }
            if let Ok(active) = std::env::var("RUSTIUM_SKIN_ACTIVE") {
                let file = skins
                    .skins
                    .iter()
                    .find(|s| s.name == active || s.file == active)
                    .map(|s| s.file.clone());
                if let Some(file) = file {
                    let _ = skins.set_active(&file);
                }
            }
            let (utx, urx) = channel();
            std::thread::spawn(move || {
                let _ = utx.send(check_update());
            });
            let (otx, orx) = channel();
            std::thread::spawn(move || {
                send_ping();
                let _ = otx.send(check_online());
            });
            let (ptx, prx) = channel();
            std::thread::spawn(move || {
                let answer = install_id()
                    .ok_or_else(|| "bad_id".to_string())
                    .and_then(|id| get_profile(&id));
                let _ = ptx.send(ProfileMsg::Loaded(answer));
            });
            // Las novedades salen de las releases de GitHub. Si no hay red, la
            // pestana conserva el historial que ya trae el launcher.
            let (rtx, rrx) = channel();
            std::thread::spawn(move || {
                let _ = rtx.send(fetch_releases());
            });

            // Arnes: importar un jar sin abrir el selector nativo.
            // Formato: RUSTIUM_IMPORTAR_GRUPO=<id> y RUSTIUM_IMPORTAR_JAR=<ruta>.
            let mut jar_arnes_err: Option<String> = None;
            if let (Ok(g), Ok(r)) = (
                std::env::var("RUSTIUM_IMPORTAR_GRUPO"),
                std::env::var("RUSTIUM_IMPORTAR_JAR"),
            ) {
                match importar::importar_archivo(g.trim(), Path::new(r.trim())) {
                    Ok(info) => println!(
                        "JAR importado grupo={} imagenes={} sonidos={}",
                        g.trim(),
                        info.imagenes,
                        info.sonidos
                    ),
                    Err(e) => {
                        println!("JAR error grupo={} {e}", g.trim());
                        jar_arnes_err = Some(e);
                    }
                }
            }
            let version_ready = GameVersion::ALL
                .iter()
                .map(|v| version_textures(&opts.dir_minecraft, *v))
                .collect();
            let t_inst = std::time::Instant::now();
            let mut instances = load_instances();
            // El evento exclusivo es solo de Windows: en Linux no se muestra
            // aunque instances.txt traiga una fila suya de otra instalacion.
            instances.retain(|i| evento_disponible() || !i.evento);
            let mut log_inicial: Vec<String> = Vec::new();
            if let Some(e) = jar_arnes_err {
                log_inicial.push(format!("JAR: {e}"));
            }
            let evento_sel = if evento_on {
                // El .rustium del evento instala la version exclusiva y deja su
                // instancia fija en la lista, seleccionada desde el primer cuadro.
                if let Err(e) = instalar_version_evento(opts.rustium_archivo.as_ref()) {
                    log_inicial.push(format!("Evento: {e}"));
                }
                let idx = asegurar_instancia_evento(&mut instances);
                save_instances(&instances);
                Some(idx)
            } else {
                None
            };
            let ms_inst = t_inst.elapsed().as_secs_f64() * 1000.0;
            if instances_path().map_or(false, |p| !p.exists()) {
                save_instances(&instances);
            }
            // The saved instance wins; older configs only had a version, whose
            // default instance has the same id.
            let saved = saved_instance().or_else(|| saved_game().map(|g| g.id().to_string()));
            let sel = evento_sel
                .or_else(|| saved.and_then(|id| instances.iter().position(|i| i.id == id)))
                .unwrap_or(0);
            opts.game = instances[sel].game;
            if evento_on {
                save_config(lang, opts.game, &instances[sel].id);
            }
            let game_dir = instance_dir(&instances[sel]);
            let worlds = recoger_mundos(&instances, &t, ui_texts(lang).world_word);

            let new_inst = NewInstance::fresh(
                instances[sel].game,
                ui_texts(lang).instance_new.to_string(),
            );
            Window {
                opts,
                lang,
                log: log_inicial,
                logs_lines: Vec::new(),
                logs_filtro: String::new(),
                logs_nivel: 0,
                logs_msg: None,
                aj_msg: None,
                started_log: false,
                logs_cargado: false,
                busy: false,
                status,
                rx: None,
                det,
                path,
                tab,
                show,
                upd: None,
                upd_rx: Some(urx),
                dl_rx: None,
                progress: Arc::new(AtomicU64::new(0)),
                total: 0,
                dl_done: None,
                dl_err: None,
                starting_setup: false,
                // Debug hook: RUSTIUM_NEWS_OPEN starts with every card open so a
                // screenshot shows the expanded layout without clicking each one.
                news_open: if std::env::var("RUSTIUM_NEWS_OPEN").is_ok() {
                    vec![true; 16]
                } else {
                    Vec::new()
                },
                local_news: load_local_news(),
                shots: collect_all_shots(&instances),
                online: None,
                online_rx: Some(orx),
                online_t: std::time::Instant::now(),
                profile: None,
                profile_rx: Some(prx),
                show_profile: false,
                profile_text: String::new(),
                profile_err: None,
                profile_saving: false,
                foto_perfil: None,
                foto_intentada: false,
                foto_err: None,
                bench: None,
                bench_fps: None,
                bench_java: None,
                bench_err: None,
                version_ready,
                instances,
                sel,
                // Arnes: una pantalla de instancia abierta desde el arranque.
                show_instance: matches!(
                    std::env::var("RUSTIUM_PANTALLA").as_deref(),
                    Ok("opciones")
                ),
                show_instances: matches!(
                    std::env::var("RUSTIUM_PANTALLA").as_deref(),
                    Ok("lista")
                ),
                inst_draft: None,
                inst_err: None,
                new_err: None,
                releases: Vec::new(),
                rel_rx: Some(rrx),
                profile_menu: false,
                // `RUSTIUM_PANEL=multi` abre el panel oculto para las capturas
                // del arnes; la ruta normal son cinco clics en el logo.
                show_multi: which == "multi",
                red_modo: red_modo_inicial,
                red_ip: red_ip_inicial,
                red_puerto: red_puerto_inicial,
                red_nombre: red_nombre_inicial,
                servidores: cargar_servers(),
                srv_nombre: String::new(),
                srv_msg: None,
                ip_local: ip_local(),
                logo_clics: 0,
                logo_ultimo: None,
                show_new: matches!(std::env::var("RUSTIUM_PANTALLA").as_deref(), Ok("alta")),
                skins,
                skin_add: None,
                skin_rename: None,
                skin_err: skin_err_inicial,
                skin_notice: None,
                new_inst,
                worlds,
                mundos_cat: 0,
                mundo_juego: None,
                confirm_delete: None,
                game_dir,
                fade: 0.0,
                hero_fade: 0.0,
                hero_key: String::new(),
                shown_tab: Tab::Home,
                t0: std::time::Instant::now(),
                saltado: None,
                cap_dir: std::env::var_os("RUSTIUM_CAPTURA_VENTANA").map(std::path::PathBuf::from),
                cap_t: std::env::var("RUSTIUM_CAPTURA_T")
                    .map(|v| {
                        v.split(',')
                            .filter_map(|x| x.trim().parse::<f32>().ok())
                            .collect()
                    })
                    .unwrap_or_else(|_| vec![0.22, 0.44, 0.60, 0.95, 1.15, 1.66, 2.20]),
                cap_i: 0,
                cap_espera: Vec::new(),
                salto_auto: std::env::var("RUSTIUM_SALTO").ok().and_then(|v| {
                    let v = v.trim().to_string();
                    let (modo, t) = match v.split_once('@') {
                        Some((m, t)) => (m.to_string(), t.trim().parse::<f32>().ok().unwrap_or(0.6)),
                        None => (v, 0.6),
                    };
                    if modo.starts_with("clic") {
                        Some((false, t))
                    } else if modo.starts_with("tecla") {
                        Some((true, t))
                    } else {
                        None
                    }
                }),
                salto_auto_hecho: false,
                abre_perfil: std::env::var_os("RUSTIUM_PERFIL").is_some(),
                dt_min: 0.0,
                dt_max: 0.0,
                dt_suma: 0.0,
                dt_n: 0,
                arranque_fin: None,
                revealed: false,
                geo: 0,
                geo_obj: None,
                geo_guardada: false,
                ms_arranque: (ms_inst, T_INICIO.get().map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0)),
                cap_anunciado: false,
                clics: std::env::var("RUSTIUM_CLIC")
                    .map(|v| {
                        v.split(';')
                            .filter_map(|c| {
                                let (t, p) = c.trim().split_once(':')?;
                                let (x, y) = p.split_once(',')?;
                                Some((t.trim().parse().ok()?, egui::pos2(
                                    x.trim().parse().ok()?,
                                    y.trim().parse().ok()?,
                                )))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                clic_i: 0,
                clic_paso: 0,
                rueda: std::env::var("RUSTIUM_RUEDA")
                    .map(|v| {
                        v.split(';')
                            .filter_map(|c| {
                                let (t, p) = c.trim().split_once(':')?;
                                let mut it = p.split(',');
                                let x: f32 = it.next()?.trim().parse().ok()?;
                                let y: f32 = it.next()?.trim().parse().ok()?;
                                let dy: f32 = it.next()?.trim().parse().ok()?;
                                Some((t.trim().parse().ok()?, egui::pos2(x, y), dy))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                rueda_i: 0,
                rueda_paso: 0,
                evento_hasta: evento_on.then(|| std::time::Instant::now() + EVENTO_DURACION),
                evento_inicio: evento_on.then(std::time::Instant::now),
                evento_salto_hecho: false,
                evento_vuelta: None,
                show_importar: matches!(
                    std::env::var("RUSTIUM_PANTALLA").as_deref(),
                    Ok("importar")
                ),
                jar_activo: importar::activo(),
                jar_eula: config_valor("jar_eula").as_deref() == Some("1"),
                jar_dl: None,
                jar_dl_grupo: None,
                jar_msg: None,
                jar_eula_pendiente: None,
            }
        }

        /// Tamano interior, posicion exterior y marco de la ventana ahora mismo,
        /// en pixeles fisicos, y la escala para mandar ordenes en puntos. En
        /// Windows lo dice el sistema, que ya aplica el escalado.
        #[cfg(windows)]
        fn ventana_px(ctx: &egui::Context) -> Option<((u32, u32), (i32, i32), (u32, u32), f32)> {
            let ppp = ctx.input(|i| {
                i.viewport()
                    .native_pixels_per_point
                    .unwrap_or_else(|| i.pixels_per_point())
            });
            ventana_fisica().map(|(_, tam, pos, marco)| (tam, pos, marco, ppp.max(0.1)))
        }

        #[cfg(not(windows))]
        fn ventana_px(ctx: &egui::Context) -> Option<((u32, u32), (i32, i32), (u32, u32), f32)> {
            let (inner, outer, ppp) = ctx.input(|i| {
                let v = i.viewport();
                (
                    v.inner_rect,
                    v.outer_rect,
                    v.native_pixels_per_point.unwrap_or_else(|| i.pixels_per_point()),
                )
            });
            let (inner, outer) = (inner?, outer?);
            let ppp = if ppp > 0.0 { ppp } else { 1.0 };
            let px = |v: f32| (v * ppp).round();
            let tam = (px(inner.width()) as u32, px(inner.height()) as u32);
            let pos = (px(outer.left()) as i32, px(outer.top()) as i32);
            let marco = (
                px(outer.width() - inner.width()) as u32,
                px(outer.height() - inner.height()) as u32,
            );
            Some((tam, pos, marco, ppp))
        }

        /// Pide al sistema un tamano y una posicion, en pixeles fisicos. Si la
        /// pantalla no da para el minimo de 1000x600, el minimo baja tambien.
        #[cfg(windows)]
        fn pide_ventana(
            ctx: &egui::Context,
            tam: (u32, u32),
            pos: (i32, i32),
            _ppp: f32,
            minimo: (u32, u32),
        ) {
            if tam.0 < minimo.0 || tam.1 < minimo.1 {
                let ppp = ctx.input(|i| {
                    i.viewport()
                        .native_pixels_per_point
                        .unwrap_or_else(|| i.pixels_per_point())
                });
                let ppp = if ppp > 0.0 { ppp } else { 1.0 };
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                    tam.0 as f32 / ppp,
                    tam.1 as f32 / ppp,
                )));
            }
            coloca_ventana(tam, pos);
        }

        #[cfg(not(windows))]
        fn pide_ventana(
            ctx: &egui::Context,
            tam: (u32, u32),
            pos: (i32, i32),
            ppp: f32,
            minimo: (u32, u32),
        ) {
            let punto = |v: u32| v as f32 / ppp;
            if tam.0 < minimo.0 || tam.1 < minimo.1 {
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                    punto(tam.0).max(100.0),
                    punto(tam.1).max(100.0),
                )));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                punto(tam.0),
                punto(tam.1),
            )));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                pos.0 as f32 / ppp,
                pos.1 as f32 / ppp,
            )));
        }

        /// Deja la ventana dentro del area util del monitor antes de mostrarla y
        /// apunta el tamano y la posicion en config.txt. Primero manda lo
        /// guardado (o el centro, si no hay nada) y despues comprueba que el
        /// sistema lo ha puesto asi.
        fn limita_ventana(&mut self, ctx: &egui::Context) {
            if self.geo >= PASADAS_VENTANA {
                return;
            }
            // El arnes fija tamano y posicion: no se tocan.
            if std::env::var_os("RUSTIUM_TAM").is_some()
                || std::env::var_os("RUSTIUM_POS").is_some()
            {
                self.geo = PASADAS_VENTANA;
                return;
            }
            let Some((ahora_tam, ahora_pos, marco, ppp)) = Self::ventana_px(ctx) else {
                self.geo = PASADAS_VENTANA;
                return;
            };
            let minimo = ((1000.0 * ppp) as u32, (600.0 * ppp) as u32);
            let cerca = |a: (u32, u32), b: (u32, u32)| {
                a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 2
            };
            let cerca_pos = |a: (i32, i32), b: (i32, i32)| {
                (a.0 - b.0).abs() <= 2 && (a.1 - b.1).abs() <= 2
            };

            let objetivo = match self.geo_obj {
                Some(o) => o,
                None => {
                    // Primera pasada: lo guardado manda. Sin nada guardado se
                    // centra en el monitor donde ha salido la ventana.
                    let guardada = geometria_guardada();
                    let centro = (
                        ahora_pos.0 + ahora_tam.0 as i32 / 2,
                        ahora_pos.1 + ahora_tam.1 as i32 / 2,
                    );
                    let Some(area) = area_util(guardada.pos.unwrap_or(centro)) else {
                        guarda_geometria(ahora_tam, ahora_pos);
                        self.geo = PASADAS_VENTANA;
                        return;
                    };
                    let base = if guardada.tam.0 > 0 && guardada.tam.1 > 0 {
                        guardada.tam
                    } else {
                        ahora_tam
                    };
                    let (tam, pos, _) = ajusta_ventana(base, guardada.pos, area, marco, minimo);
                    self.geo_obj = Some((tam, pos));
                    (tam, pos)
                }
            };

            if cerca(objetivo.0, ahora_tam) && cerca_pos(objetivo.1, ahora_pos) {
                guarda_geometria(objetivo.0, objetivo.1);
                self.geo = PASADAS_VENTANA;
                return;
            }
            self.geo += 1;
            if self.geo >= PASADAS_VENTANA {
                // El sistema no acepta ese sitio: se guarda lo que hay, que ya
                // esta dentro de la pantalla.
                guarda_geometria(ahora_tam, ahora_pos);
                return;
            }
            Self::pide_ventana(ctx, objetivo.0, objetivo.1, ppp, minimo);
        }

        /// Guarda donde esta la ventana ahora mismo. Se llama al cerrar.
        fn guarda_ventana(&mut self, ctx: &egui::Context) {
            if self.geo_guardada {
                return;
            }
            self.geo_guardada = true;
            if std::env::var_os("RUSTIUM_TAM").is_some()
                || std::env::var_os("RUSTIUM_POS").is_some()
            {
                return;
            }
            if let Some((tam, pos, _, _)) = Self::ventana_px(ctx) {
                guarda_geometria(tam, pos);
            }
        }

        /// Arnes: pulsa un punto de la ventana en el segundo pedido. Las tres
        /// partes del clic van en cuadros seguidos, como un raton de verdad.
        /// Arnes de ventana: pide capturas reales del cuadro ya pintado
        /// (`ViewportCommand::Screenshot`), abre el perfil si toca y cierra al
        /// terminar. Sin `RUSTIUM_CAPTURA_VENTANA` no hace nada.
        fn arnes_ventana(&mut self, ctx: &egui::Context) {
            let Some(dir) = self.cap_dir.clone() else { return };
            if !self.revealed {
                return;
            }
            if !self.cap_anunciado {
                self.cap_anunciado = true;
                if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
                    println!("VENTANA rect={r:?} escala={}", ctx.pixels_per_point());
                }
            }
            if self.abre_perfil && !self.show_profile && self.cap_i >= 1 {
                self.open_profile();
                println!("PERFIL abierto");
            }
            let e = self.t0.elapsed().as_secs_f32();
            while self.cap_i < self.cap_t.len() && e >= self.cap_t[self.cap_i] {
                let t = self.cap_t[self.cap_i];
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(t)));
                self.cap_espera.push(format!("t{t:04.2}"));
                self.cap_i += 1;
            }
            let llegadas: Vec<(f32, egui::ColorImage)> = ctx.input(|i| {
                i.raw
                    .events
                    .iter()
                    .filter_map(|ev| match ev {
                        egui::Event::Screenshot { user_data, image, .. } => {
                            let t = user_data
                                .data
                                .as_ref()
                                .and_then(|d| d.clone().downcast::<f32>().ok())
                                .map(|b| *b)
                                .unwrap_or(-1.0);
                            Some((t, (**image).clone()))
                        }
                        _ => None,
                    })
                    .collect()
            });
            for (t, img) in llegadas {
                let (w, h) = (img.size[0], img.size[1]);
                let mut rgba = Vec::with_capacity(w * h * 4);
                for c in &img.pixels {
                    rgba.extend_from_slice(&c.to_array());
                }
                let ruta = dir.join(format!("ventana_t{t:04.2}.png"));
                match guardar_png(&ruta, w as u32, h as u32, &rgba) {
                    Ok(()) => println!("CAPTURA guardada {} ({w}x{h})", ruta.display()),
                    Err(err) => println!("CAPTURA fallo {err}"),
                }
            }
            let ultimo = self.cap_t.last().copied().unwrap_or(0.0);
            if self.cap_i >= self.cap_t.len() && e >= ultimo + 0.6 && self.cap_dir.is_some() {
                println!("CIERRA");
                self.cap_dir = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }

        /// Arranque: la R aparece en el centro, golpea con un destello y un
        /// temblor corto, y un glow diagonal la cruza. Un clic o una tecla lo
        /// saltan.
        fn splash(&mut self, ctx: &egui::Context) {
            if std::env::var("RUSTIUM_NOSPLASH").is_ok() {
                return;
            }
            let e = self.t0.elapsed().as_secs_f32();
            let dt = ctx.input(|i| i.stable_dt);
            if dt > 0.0 {
                if self.dt_n == 0 || dt < self.dt_min {
                    self.dt_min = dt;
                }
                if dt > self.dt_max {
                    self.dt_max = dt;
                }
                self.dt_suma += dt;
                self.dt_n += 1;
            }
            let medio = if self.dt_n > 0 { self.dt_suma / self.dt_n as f32 } else { 0.0 };
            // Diagnostico de fluidez: solo en las pruebas con arnes.
            if self.cap_dir.is_some() {
                println!("SALTO t={e:.3} saltado={:?} dt={:.1}ms medio={:.1}ms max={:.1}ms", self.saltado.is_some(), dt * 1000.0, medio * 1000.0, self.dt_max * 1000.0);
            }
            // Una tecla cualquiera también lo salta.
            if self.saltado.is_none() && e < ARRANQUE_TOTAL {
                let tecla = ctx.input(|i| {
                    i.events
                        .iter()
                        .any(|ev| matches!(ev, egui::Event::Key { pressed: true, .. }))
                });
                if tecla {
                    self.saltado = Some(std::time::Instant::now());
                }
            }
            // Al saltar, el negro se va en 0,16 s en vez de cortarse en seco.
            let out = if let Some(s) = self.saltado {
                1.0 - (s.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0)
            } else if e < ARRANQUE_TOTAL - 0.20 {
                1.0
            } else {
                ((ARRANQUE_TOTAL - e) / 0.20).clamp(0.0, 1.0)
            };
            if out <= 0.0 {
                return;
            }
            ctx.request_repaint();
            let pantalla = ctx.screen_rect();
            let r = egui::Area::new(egui::Id::new("arranque"))
                .order(egui::Order::Foreground)
                .fixed_pos(pantalla.min)
                .show(ctx, |ui| {
                    let (zona, resp) =
                        ui.allocate_exact_size(pantalla.size(), egui::Sense::click());
                    let p = ui.painter();
                    let col = |c: [u8; 4]| {
                        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
                    };
                    for pieza in escena_arranque(e.min(ARRANQUE_TOTAL), out, zona.width(), zona.height()) {
                        match pieza {
                            Pieza::Recto { r, color } => {
                                // Alineado al pixel fisico: los trozos del shine se
                                // tocan sin dejar rendijas.
                                let ppp = ctx.pixels_per_point();
                                let s = |v: f32| (v * ppp).round() / ppp;
                                p.rect_filled(
                                    egui::Rect::from_min_max(
                                        egui::pos2(
                                            s(zona.left() + r[0]),
                                            s(zona.top() + r[1]),
                                        ),
                                        egui::pos2(
                                            s(zona.left() + r[0] + r[2].max(0.0)),
                                            s(zona.top() + r[1] + r[3].max(0.0)),
                                        ),
                                    ),
                                    0.0,
                                    col(color),
                                );
                            }
                            Pieza::Trazo { a, b, grosor, color, redondo } => {
                                let a = egui::pos2(zona.left() + a[0], zona.top() + a[1]);
                                let b = egui::pos2(zona.left() + b[0], zona.top() + b[1]);
                                p.line_segment([a, b], egui::Stroke::new(grosor, col(color)));
                                if redondo {
                                    // Extremos redondos, como la capsula del modo captura.
                                    p.circle_filled(a, grosor * 0.5, col(color));
                                    p.circle_filled(b, grosor * 0.5, col(color));
                                }
                            }
                            Pieza::Pixel { x, y, lado, color } => {
                                // Alineado al pixel fisico: ni un borde suave.
                                let ppp = ctx.pixels_per_point();
                                let s = |v: f32| (v * ppp).round() / ppp;
                                p.rect_filled(
                                    egui::Rect::from_min_max(
                                        egui::pos2(
                                            s(zona.left() + x),
                                            s(zona.top() + y),
                                        ),
                                        egui::pos2(
                                            s(zona.left() + x + lado),
                                            s(zona.top() + y + lado),
                                        ),
                                    ),
                                    0.0,
                                    col(color),
                                );
                            }
                            Pieza::Redondo { r, radio, color } => {
                                p.rect_filled(
                                    egui::Rect::from_min_size(
                                        egui::pos2(zona.left() + r[0], zona.top() + r[1]),
                                        egui::vec2(r[2].max(0.0), r[3].max(0.0)),
                                    ),
                                    radio,
                                    col(color),
                                );
                            }
                        }
                    }
                    resp.clicked()
                });
            // Clic en cualquier sitio del arranque, aunque caiga fuera del
            // rectangulo que responde.
            let clic = ctx.input(|i| i.pointer.any_pressed());
            if (r.inner || clic) && self.saltado.is_none() {
                self.saltado = Some(std::time::Instant::now());
            }
        }

        fn refresh(&mut self) {
            let t = texts(self.lang);
            self.det = detect_atlas(&self.opts);
            self.status = self.det.summary(&t);
            if let Some(p) = &self.det.path {
                self.path = p.display().to_string();
            }
            // A visible trace, so pressing Revisar always answers with something.
            let line = format!("⟳ {}", self.status);
            log_info("texturas", &self.status);
            self.log.push(line);
        }

        fn use_path(&mut self) {
            let t = texts(self.lang);
            let typed = self.path.trim().to_string();
            if typed.is_empty() {
                self.opts.atlas = None;
                self.refresh();
                return;
            }
            let path = PathBuf::from(&typed);
            if atlas_ok(&path) {
                log_info("texturas", &format!("Ruta aceptada: {typed}"));
                self.log.push(fill(&t.route_ok, "{path}", &typed));
                self.opts.atlas = Some(path);
            } else {
                log_aviso("texturas", &format!("Ruta rechazada: {typed}"));
                self.log.push(fill(&t.route_bad, "{path}", &typed));
                self.opts.atlas = None;
            }
            self.refresh();
        }

        fn select_instance(&mut self, i: usize) {
            let Some(inst) = self.instances.get(i) else { return };
            self.sel = i;
            self.bench_err = None;
            self.opts.game = inst.game;
            self.game_dir = instance_dir(inst);
            save_config(self.lang, inst.game, &inst.id);
        }

        /// Abre una pantalla de instancia y cierra las otras dos.
        fn abre_pantalla_instancia(&mut self, p: PantallaInstancia) {
            self.show_instances = p == PantallaInstancia::Lista;
            self.show_new = p == PantallaInstancia::Alta;
            self.show_instance = p == PantallaInstancia::Opciones;
            self.profile_menu = false;
        }

        fn open_new_instance(&mut self) {
            let game = self
                .instances
                .get(self.sel)
                .map(|i| i.game)
                .unwrap_or(GameVersion::C0011a);
            let u = ui_texts(self.lang);
            let mut name = u.instance_new.to_string();
            if self.instances.iter().any(|i| i.name == name) {
                let base = name.clone();
                let mut n = 2;
                loop {
                    name = format!("{base} {n}");
                    if !self.instances.iter().any(|i| i.name == name) {
                        break;
                    }
                    n += 1;
                }
            }
            self.new_inst = NewInstance::fresh(game, name);
            self.new_err = None;
            self.abre_pantalla_instancia(PantallaInstancia::Alta);
        }

        fn create_instance(&mut self) {
            let mut d = self.new_inst.clone();
            d.name = clean_name(&d.name);
            // El nombre es obligatorio y tiene reglas: sin uno valido no se crea.
            if let Some(problema) = nombre_problema(&d.name, self.lang) {
                self.new_err = Some(problema);
                return;
            }
            self.new_err = None;
            let id = unique_instance_id(&self.instances, d.game);
            let (width, height) = parse_resolution(&d.width, &d.height);
            self.instances.push(Instance {
                id,
                name: d.name,
                game: d.game,
                coords: d.coords,
                shots: d.shots,
                fullscreen: d.fullscreen,
                g_repeat: d.g_repeat && d.game.supports_g_repeat(),
                alt_mobs: d.alt_mobs && d.game.supports_alt_mobs(),
                dir: parse_custom_dir(&d.dir),
                width,
                height,
                skin: d.skin,
                evento: false,
            });
            self.sel = self.instances.len() - 1;
            save_instances(&self.instances);
            self.select_instance(self.sel);
            self.refresh_worlds();
            // Al crear, la lista vuelve a la vista para que la instancia nueva
            // aparezca ahi, en vez de saltar a Jugar sin mostrarla.
            self.abre_pantalla_instancia(PantallaInstancia::Lista);
        }

        fn duplicate_instance(&mut self) {
            let Some(src) = self.instances.get(self.sel).cloned() else { return };
            let u = ui_texts(self.lang);
            let id = unique_instance_id(&self.instances, src.game);
            let base = instance_title(self.lang, &src.name, src.game);
            let inst = Instance {
                id,
                name: format!("{base} {}", u.instance_copy_suffix),
                // A copy gets its own default folder; sharing the source folder
                // would make both instances save into the same level.dat.
                dir: None,
                ..src
            };
            self.instances.push(inst);
            self.sel = self.instances.len() - 1;
            save_instances(&self.instances);
            self.select_instance(self.sel);
            self.refresh_worlds();
        }

        fn delete_instance(&mut self) {
            if self.sel >= self.instances.len() {
                return;
            }
            self.instances.remove(self.sel);
            save_instances(&self.instances);
            if self.instances.is_empty() {
                // The last instance can be deleted too. Its world folder stays
                // on disk, as the dialog says; the launcher just goes back to
                // the create screen instead of forcing a dummy instance.
                self.sel = 0;
                self.show_instance = false;
                self.open_new_instance();
                self.refresh_worlds();
                return;
            }
            if self.sel >= self.instances.len() {
                self.sel = self.instances.len() - 1;
            }
            self.select_instance(self.sel);
            self.refresh_worlds();
            self.show_instance = false;
        }

        /// La pagina de instalaciones: nombre, build, si su jar esta o hay que
        /// sustituirlo y el boton de alta. Antes solo existia el desplegable del
        /// pie, y desde ahi no se veia la lista ni se llegaba a crear una.
        fn instances_page(&mut self, ui: &mut egui::Ui) {
            let u = ui_texts(self.lang);
            let mut pick: Option<usize> = None;
            let mut options = false;
            let mut nueva = false;
            let mut close = false;
            let full = ui.max_rect();
            ui.painter()
                .rect_filled(full, 0.0, Color32::from_rgb(18, 17, 20));
            let head_h = 54.0;
            let head = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), head_h));
            ui.painter().text(
                head.center(),
                egui::Align2::CENTER_CENTER,
                u.sidebar_instances,
                egui::FontId::proportional(21.0),
                TEXT,
            );
            let xr = egui::Rect::from_center_size(
                egui::pos2(full.right() - 28.0, head.center().y),
                egui::vec2(36.0, 36.0),
            );
            let x = ui.interact(xr, egui::Id::new("instances_close"), egui::Sense::click());
            if x.hovered() {
                ui.painter().circle_filled(
                    xr.center(),
                    15.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                );
            }
            ui.painter().text(
                xr.center(),
                egui::Align2::CENTER_CENTER,
                "X",
                display(18.0),
                if x.hovered() { TEXT } else { SOFT },
            );
            if x.clicked() {
                close = true;
            }
            ui.painter().hline(
                full.x_range(),
                head.bottom(),
                egui::Stroke::new(1.0_f32, EDGE),
            );
            ui.allocate_space(egui::vec2(0.0, head_h + 14.0));

            let col_w = 620.0_f32.min((ui.available_width() - 40.0).max(280.0));
            let pad = ((ui.available_width() - col_w) * 0.5).max(0.0);
            // Los botones van fuera del scroll: en una ventana baja quedaban
            // debajo de la lista, fuera de la vista.
            let botones_h = 62.0;
            let rows_h = (ui.available_height() - botones_h).max(80.0);
            egui::ScrollArea::vertical()
                .id_salt("instances_scroll")
                .max_height(rows_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            for i in 0..self.instances.len() {
                                let inst = &self.instances[i];
                                let ok = instancia_ready(inst, &self.version_ready);
                                let ready = if ok {
                                    u.instance_ready
                                } else {
                                    u.instance_replacement
                                };
                                let name = instance_title(self.lang, &inst.name, inst.game);
                                let sub = format!("{} · {}", version_instancia(inst), ready);
                                if instance_row(
                                    ui,
                                    &inst.id,
                                    &name,
                                    &sub,
                                    if ok { GREEN } else { AMBER },
                                    i == self.sel,
                                )
                                .clicked()
                                {
                                    pick = Some(i);
                                }
                                ui.add_space(6.0);
                            }
                        });
                    });
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                if hero_button(ui, u.instance_new, 250.0, 48.0, true).clicked() {
                    nueva = true;
                }
                ui.add_space(10.0);
                if plain_button(
                    ui,
                    u.instance_options,
                    240.0,
                    !self.instances.is_empty(),
                )
                .clicked()
                {
                    options = true;
                }
            });
            if close {
                self.show_instances = false;
            }
            if let Some(i) = pick {
                self.select_instance(i);
                self.show_instances = false;
            }
            if options {
                self.abre_pantalla_instancia(PantallaInstancia::Opciones);
            }
            if nueva {
                self.open_new_instance();
            }
        }

        fn new_instance_page(&mut self, ui: &mut egui::Ui) {
            let u = ui_texts(self.lang);
            let mut d = self.new_inst.clone();
            let mut close = false;
            let mut create = false;
            let mut skin_err: Option<&'static str> = None;

            let full = ui.max_rect();
            ui.painter()
                .rect_filled(full, 0.0, Color32::from_rgb(18, 17, 20));
            let head_h = 54.0;
            let head = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), head_h));
            ui.painter().text(
                head.center(),
                egui::Align2::CENTER_CENTER,
                u.instance_new_title,
                egui::FontId::proportional(21.0),
                TEXT,
            );
            let xr = egui::Rect::from_center_size(
                egui::pos2(full.right() - 28.0, head.center().y),
                egui::vec2(36.0, 36.0),
            );
            let x = ui.interact(xr, egui::Id::new("new_instance_close"), egui::Sense::click());
            if x.hovered() {
                ui.painter().circle_filled(
                    xr.center(),
                    15.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                );
            }
            ui.painter().text(
                xr.center(),
                egui::Align2::CENTER_CENTER,
                "X",
                display(18.0),
                if x.hovered() { TEXT } else { SOFT },
            );
            if x.clicked() {
                close = true;
            }
            ui.painter().hline(
                full.x_range(),
                head.bottom(),
                egui::Stroke::new(1.0_f32, EDGE),
            );
            ui.allocate_space(egui::vec2(0.0, head_h + 16.0));

            let col_w = 620.0_f32.min((ui.available_width() - 40.0).max(280.0));
            let pad = ((ui.available_width() - col_w) * 0.5).max(0.0);
            // La pagina de alta es mas alta que la ventana de 680 puntos: el
            // formulario hace scroll y los botones se quedan fijos abajo. El
            // icono grande solo cabe con sitio de sobra.
            let alto = ui.available_height();
            let pie_h = 58.0;
            egui::ScrollArea::vertical()
                .id_salt("new_instance_scroll")
                .max_height((alto - pie_h).max(90.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    if alto > 700.0 {
                        ui.vertical_centered(|ui| {
                            block_icon(ui);
                            ui.add_space(10.0);
                        });
                    }

                    field_label(ui, u.instance_name);
                    let antes = d.name.clone();
                    framed_input(ui, &mut d.name);
                    if d.name != antes {
                        // Solo letras, numeros, espacio, guion y guion bajo.
                        d.name = nombre_limpio(&d.name);
                    }
                    if let Some(e) = &self.new_err {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(10.5).color(AMBER));
                    }

                    ui.add_space(14.0);
                    field_label(ui, u.instance_version);
                    ui.scope(|ui| {
                        let visuals = &mut ui.style_mut().visuals;
                        visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 24, 28);
                        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(
                            1.0_f32,
                            Color32::from_rgb(76, 66, 82),
                        );
                        visuals.widgets.hovered.bg_fill = Color32::from_rgb(34, 30, 38);
                        visuals.widgets.hovered.bg_stroke =
                            egui::Stroke::new(1.0_f32, acento());
                        visuals.widgets.active.bg_fill = Color32::from_rgb(40, 34, 44);
                        visuals.selection.bg_fill = Color32::from_rgb(196, 40, 116);
                        egui::ComboBox::from_id_salt("new_instance_version")
                            .width(320.0)
                            .selected_text(
                                RichText::new(version_display(d.game)).size(13.5).color(TEXT),
                            )
                            .show_ui(ui, |ui| {
                                for v in GameVersion::ALL {
                                    let row = ui.selectable_value(
                                        &mut d.game,
                                        v,
                                        version_display(v),
                                    );
                                    if v.reconstructed() {
                                        row.on_hover_text(reconstructed_note(self.lang));
                                    }
                                }
                            });
                    });
                    // Dentro de un `horizontal` las etiquetas no envuelven:
                    // estas dos notas son largas y se salian de la columna.
                    ui.add(
                        egui::Label::new(
                            RichText::new(reconstructed_note(self.lang))
                                .size(10.0)
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(beta_note(self.lang)).size(10.0).color(AMBER),
                        )
                        .wrap(),
                    );

                    ui.add_space(14.0);
                    field_label(ui, u.instance_game_dir);
                    let default_dir = worlds_root().join(unique_instance_id(&self.instances, d.game));
                    ui.horizontal(|ui| {
                        let browse_w = 124.0;
                        framed_input_hint(
                            ui,
                            &mut d.dir,
                            &default_dir.display().to_string(),
                            col_w - browse_w - 8.0,
                            1024,
                            22.0,
                        );
                        if plain_button(ui, u.browse, browse_w, true).clicked() {
                            if let Some(p) = elegir_carpeta(&d.dir, &default_dir) {
                                d.dir = p.display().to_string();
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(fill(
                            u.instance_dir_hint,
                            "{path}",
                            &default_dir.display().to_string(),
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );

                    ui.add_space(14.0);
                    field_label(ui, u.instance_resolution);
                    ui.horizontal(|ui| {
                        framed_input_hint(ui, &mut d.width, "auto", 86.0, 4, 22.0);
                        ui.label(RichText::new("×").size(14.0).color(SOFT).strong());
                        framed_input_hint(ui, &mut d.height, "auto", 86.0, 4, 22.0);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(u.instance_resolution_hint)
                                .size(10.5)
                                .color(MUTED),
                        );
                    });

                    if !d.game.supports_coords() {
                        d.coords = false;
                    }
                    if !d.game.supports_shots() {
                        d.shots = false;
                    }
                    if !d.game.supports_fullscreen() {
                        d.fullscreen = false;
                    }
                    if !d.game.supports_g_repeat() {
                        d.g_repeat = false;
                    }
                    if !d.game.supports_skin() {
                        d.skin = None;
                    }
                    if !d.game.supports_alt_mobs() {
                        d.alt_mobs = false;
                    }
                    ui.add_space(10.0);
                    egui::CollapsingHeader::new(
                        RichText::new(u.instance_extras)
                            .size(11.5)
                            .color(SOFT)
                            .strong(),
                    )
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new("new_instance_extras")
                            .num_columns(2)
                            .spacing([18.0, 4.0])
                            .show(ui, |ui| {
                                // Solo las opciones de esta build, en dos
                                // columnas y sin huecos: la lista cambia con la
                                // version elegida arriba.
                                let mut col = 0;
                                for (on, flag, label) in [
                                    (d.game.supports_coords(), &mut d.coords, u.extra_coords),
                                    (d.game.supports_shots(), &mut d.shots, u.extra_shots),
                                    (d.game.supports_fullscreen(), &mut d.fullscreen, u.extra_fullscreen),
                                    (d.game.supports_g_repeat(), &mut d.g_repeat, u.extra_grepeat),
                                    (d.game.supports_alt_mobs(), &mut d.alt_mobs, u.extra_alt_mobs),
                                ] {
                                    if !on {
                                        *flag = false;
                                        continue;
                                    }
                                    ui.checkbox(flag, label);
                                    col += 1;
                                    if col % 2 == 0 {
                                        ui.end_row();
                                    }
                                }
                                if col % 2 == 1 {
                                    ui.end_row();
                                }
                            });
                    });

                    ui.add_space(12.0);
                });
            });
                });
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if hero_button(ui, u.instance_create, 180.0, 44.0, true).clicked() {
                            create = true;
                        }
                        ui.add_space(8.0);
                        if plain_button(ui, u.cancel, 100.0, true).clicked() {
                            close = true;
                        }
                    });
                });
            });

            self.new_inst = d;
            if close {
                // Cancelar vuelve a la lista de instancias, aunque el alta se
                // haya abierto desde otra pestana (Capturas dejaba la pagina
                // de capturas al cerrar el formulario).
                self.tab = Tab::Home;
                self.abre_pantalla_instancia(PantallaInstancia::Lista);
            }
            if create {
                self.create_instance();
            }
        }

        /// Panel oculto de multijugador. No tiene entrada en el rail: se abre
        /// con cinco clics en el logo, o con `RUSTIUM_PANEL=multi` para las
        /// capturas.
        fn multi_panel(&mut self, ctx: &egui::Context) {
            if !self.show_multi {
                return;
            }
            let mut abierto = true;
            egui::Window::new("Multijugador")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -24.0))
                .open(&mut abierto)
                .show(ctx, |ui| {
                    ui.set_width(360.0);
                    ui.set_min_height(176.0);
                    ui.label(
                        RichText::new("Buscar partidas en tu red")
                            .size(13.0)
                            .color(TEXT),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_enabled(false, egui::Button::new("Buscar"));
                        ui.label(RichText::new("0 partidas").size(11.5).color(MUTED));
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("No hay servidores disponibles en esta versión.")
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            if !abierto {
                self.show_multi = false;
            }
        }

        /// Lee `perfil.png` de la carpeta de datos la primera vez que hay un
        /// contexto de egui, y cuando el usuario elige otra foto.
        fn recargar_foto(&mut self, ctx: &egui::Context) {
            self.foto_intentada = true;
            self.foto_perfil = cargar_foto_perfil(ctx);
        }

        /// Panel flotante del aviso legal y de la guia de instalacion: se pinta
        /// encima de todo, centrado, con scroll y cierre por boton o Escape.
        fn panel_modal(&mut self, ctx: &egui::Context) {
            let Some(kind) = self.show else {
                return;
            };
            let t = texts(self.lang);
            let (titulo, cuerpo) = match kind {
                Panel::Legal => (t.legal_title, t.legal),
                Panel::How => (t.how, t.how_text),
            };
            let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            let screen = ctx.screen_rect();
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("panel-modal-bg"),
            ))
            .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(6, 3, 8, 200));
            let mut cerrar = false;
            let ancho = (screen.width() - 90.0).clamp(300.0, 700.0);
            let alto = (screen.height() * 0.62).max(130.0);
            egui::Window::new("##panel_window")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(18, 17, 20))
                        .stroke(egui::Stroke::new(1.0_f32, acento_a(70)))
                        .corner_radius(16)
                        .inner_margin(egui::Margin::symmetric(26, 22)),
                )
                .show(ctx, |ui| {
                    ui.set_width(ancho);
                    ui.horizontal(|ui| {
                        ui.label(disp(titulo, 24.0).color(TEXT));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if plain_button(ui, t.close, 96.0, true).clicked() {
                                    cerrar = true;
                                }
                            },
                        );
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("panel_scroll")
                        .max_height(alto)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.label(RichText::new(cuerpo).size(13.5).color(TEXT));
                        });
                });
            if cerrar || escape {
                self.show = None;
            }
        }

        fn profile_modal(&mut self, ctx: &egui::Context) {
            if !self.show_profile {
                return;
            }
            let pt = profile_texts(self.lang);
            let mut save = false;
            let mut close = false;
            let mut pick_photo = false;
            let mut clear_photo = false;
            // Misma caja que las opciones de instancia: fondo casi negro,
            // borde que insinua el acento y esquinas de 16.
            egui::Window::new("##profile_window")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(18, 17, 20))
                        .stroke(egui::Stroke::new(1.0_f32, acento_a(70)))
                        .corner_radius(16)
                        .inner_margin(egui::Margin::symmetric(26, 22)),
                )
                .show(ctx, |ui| {
                    ui.set_width(480.0);
                    launcher_controls(ui);
                    // Cabecera propia: titulo a la izquierda y cerrar a la
                    // derecha, sin la barra gris de egui.
                    ui.horizontal(|ui| {
                        ui.label(disp(pt.title, 24.0).color(TEXT));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                // Aspa dibujada a mano: la fuente del launcher
                                // no trae el glifo de cerrar y salia una caja.
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(30.0, 30.0),
                                    egui::Sense::click(),
                                );
                                let h = ui.ctx().animate_bool_with_time(
                                    resp.id.with("hover"),
                                    resp.hovered(),
                                    0.12,
                                );
                                let p = ui.painter();
                                p.rect(
                                    rect,
                                    9,
                                    mix(GLASS, acento_a(40), h),
                                    egui::Stroke::new(1.0_f32, mix(EDGE, acento_a(140), h)),
                                    egui::StrokeKind::Inside,
                                );
                                let c = rect.center();
                                let ink = egui::Stroke::new(1.6_f32, mix(MUTED, TEXT, h));
                                let s = 4.2;
                                p.line_segment(
                                    [c + egui::vec2(-s, -s), c + egui::vec2(s, s)],
                                    ink,
                                );
                                p.line_segment(
                                    [c + egui::vec2(-s, s), c + egui::vec2(s, -s)],
                                    ink,
                                );
                                if resp
                                    .on_hover_text(pt.cancel)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    close = true;
                                }
                            },
                        );
                    });
                    ui.add_space(14.0);
                    // El avatar sigue al texto mientras se escribe, asi ya se
                    // ve el nombre que se va a guardar. Al pulsarlo se abre el
                    // selector de foto.
                    let typed = self.profile_text.trim().to_string();
                    let head = if typed.is_empty() {
                        None
                    } else {
                        Some(typed.as_str())
                    };
                    let left = self
                        .profile
                        .as_ref()
                        .map(|p| p.changes_left)
                        .unwrap_or(3);
                    egui::Frame::NONE
                        .fill(GLASS)
                        .stroke(egui::Stroke::new(1.0_f32, EDGE))
                        .corner_radius(14)
                        .inner_margin(egui::Margin::symmetric(16, 16))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 22.0;
                                if profile_avatar(
                                    ui,
                                    head,
                                    self.foto_perfil.as_ref(),
                                    92.0,
                                )
                                .on_hover_text(pt.foto_choose)
                                .clicked()
                                {
                                    pick_photo = true;
                                }
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    match head {
                                        Some(n) => {
                                            ui.label(disp(n, 30.0).color(TEXT));
                                        }
                                        None => {
                                            ui.label(disp(pt.no_name, 22.0).color(MUTED));
                                        }
                                    }
                                    ui.label(RichText::new(pt.intro).size(12.5).color(SOFT));
                                    ui.add_space(6.0);
                                    egui::Frame::NONE
                                        .fill(acento_a(24))
                                        .stroke(egui::Stroke::new(1.0_f32, acento_a(80)))
                                        .corner_radius(8)
                                        .inner_margin(egui::Margin::symmetric(9, 4))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(
                                                    pt.changes.replace("{n}", &left.to_string()),
                                                )
                                                .size(10.5)
                                                .color(SOFT),
                                            );
                                        });
                                });
                            });
                        });
                    ui.add_space(GAP_M);
                    // Foto de perfil: se elige desde el equipo y se guarda en
                    // la carpeta de datos del launcher.
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(pt.foto_label).size(10.5).color(MUTED).strong());
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if self.foto_perfil.is_some() {
                                    let quitar = egui::Button::new(
                                        RichText::new(pt.foto_clear).size(11.5).color(SOFT),
                                    )
                                    .frame(false);
                                    if ui
                                        .add(quitar)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        clear_photo = true;
                                    }
                                }
                            },
                        );
                    });
                    ui.add_space(7.0);
                    ui.horizontal(|ui| {
                        if soft_button(ui, pt.foto_choose, 150.0, 36.0).clicked() {
                            pick_photo = true;
                        }
                        ui.add_space(8.0);
                        ui.label(RichText::new(pt.foto_hint).size(10.0).color(MUTED));
                    });
                    if let Some(e) = self.foto_err.as_deref() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(10.5).color(AMBER));
                    }
                    ui.add_space(GAP_M);
                    let (rule, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rule, 0.0, EDGE);
                    ui.add_space(GAP_M);
                    ui.label(RichText::new(pt.label).size(10.5).color(MUTED).strong());
                    ui.add_space(6.0);
                    framed_input_hint(
                        ui,
                        &mut self.profile_text,
                        pt.noname,
                        ui.available_width(),
                        16,
                        24.0,
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(pt.rules).size(10.5).color(MUTED));
                    if let Some(e) = self.profile_err.as_deref() {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(11.0).color(AMBER));
                    }
                    ui.add_space(GAP_L);
                    ui.label(RichText::new(pt.disclaimer).size(10.0).color(MUTED));
                    ui.add_space(GAP_M);
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let ready = !self.profile_saving
                                && !self.profile_text.trim().is_empty();
                            let fg = if ready {
                                Color32::from_rgb(24, 10, 18)
                            } else {
                                MUTED
                            };
                            let btn = egui::Button::new(disp(pt.save, 14.0).color(fg))
                                .fill(if ready {
                                    acento()
                                } else {
                                    acento_a(55)
                                })
                                .corner_radius(10)
                                .min_size(egui::vec2(150.0, 44.0));
                            if ui.add_enabled(ready, btn).clicked() {
                                save = true;
                            }
                            ui.add_space(GAP_S);
                            if plain_button(ui, pt.cancel, 120.0, true).clicked() {
                                close = true;
                            }
                        },
                    );
                });
            if pick_photo {
                if let Some(p) = elegir_skinn() {
                    match std::fs::read(&p) {
                        Ok(bytes) if bytes.len() <= 4 * 1024 * 1024 => match leer_foto(&bytes) {
                            Some(_) => match foto_perfil_path() {
                                Some(dst) => {
                                    if let Some(dir) = dst.parent() {
                                        let _ = std::fs::create_dir_all(dir);
                                    }
                                    match std::fs::write(&dst, &bytes) {
                                        Ok(_) => {
                                            self.foto_err = None;
                                            self.recargar_foto(ctx);
                                        }
                                        Err(_) => {
                                            self.foto_err = Some(pt.foto_bad.to_string())
                                        }
                                    }
                                }
                                None => self.foto_err = Some(pt.foto_bad.to_string()),
                            },
                            None => self.foto_err = Some(pt.foto_bad.to_string()),
                        },
                        _ => self.foto_err = Some(pt.foto_bad.to_string()),
                    }
                }
            }
            if clear_photo {
                if let Some(p) = foto_perfil_path() {
                    let _ = std::fs::remove_file(p);
                }
                self.foto_perfil = None;
                self.foto_err = None;
            }
            if save {
                self.save_profile();
            }
            if close {
                self.show_profile = false;
                self.profile_err = None;
            }
        }

        fn instance_options(&mut self, ctx: &egui::Context) {
            if !self.show_instance || self.instances.is_empty() {
                return;
            }
            let u = ui_texts(self.lang);
            let before = self.instances[self.sel].clone();
            let default_dir = worlds_root().join(&before.id);
            // El borrador se crea una vez y se rellena al final de cada frame:
            // asi el desplegable de version y el nombre no vuelven al valor
            // guardado antes de pulsar Guardar.
            if self
                .inst_draft
                .as_ref()
                .map(|d| d.id != before.id)
                .unwrap_or(true)
            {
                self.inst_draft = Some(InstanceDraft {
                    id: before.id.clone(),
                    inst: before.clone(),
                    name: instance_title(self.lang, &before.name, before.game),
                    dir: before
                        .dir
                        .as_ref()
                        .map(|d| d.display().to_string())
                        .unwrap_or_default(),
                    width: if before.width > 0 {
                        before.width.to_string()
                    } else {
                        String::new()
                    },
                    height: if before.height > 0 {
                        before.height.to_string()
                    } else {
                        String::new()
                    },
                });
            }
            let draft = self.inst_draft.as_ref().unwrap();
            let mut inst = draft.inst.clone();
            let mut name_text = draft.name.clone();
            let mut dir_text = draft.dir.clone();
            let mut width_text = draft.width.clone();
            let mut height_text = draft.height.clone();
            let mut close = false;
            let mut duplicate = false;
            let mut delete = false;
            let mut skin_err: Option<&'static str> = None;
            // Misma caja que el resto del launcher: fondo casi negro, borde
            // fino, esquinas de 14 y titulo en la tipografia de display. El
            // marco por defecto de egui era gris y no pegaba con nada.
            // El alto del formulario sale de lo que queda tras el titulo y los
            // botones: con 520 fijos, la ventana se salia por abajo en 680.
            let body_h = (ctx.screen_rect().height() - 300.0).clamp(140.0, 500.0);
            egui::Window::new("##instance_options_window")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(18, 17, 20))
                        .stroke(egui::Stroke::new(1.0_f32, EDGE))
                        .corner_radius(14)
                        .inner_margin(egui::Margin::symmetric(24, 20)),
                )
                .show(ctx, |ui| {
                    ui.set_width(440.0);
                    launcher_controls(ui);
                    ui.label(disp(u.instance_options, 23.0).color(TEXT));
                    ui.add_space(10.0);
                    let (rule, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rule, 0.0, EDGE);
                    ui.add_space(12.0);
                    // La ventana de 680 puntos no da para todo el formulario:
                    // sin scroll, los botones de abajo quedaban fuera.
                    egui::ScrollArea::vertical()
                        .id_salt("instance_options_scroll")
                        .max_height(body_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                    ui.label(
                        RichText::new(u.instance_version)
                            .size(10.5)
                            .color(MUTED)
                            .strong(),
                    );
                    ui.add_space(3.0);
                    egui::ComboBox::from_id_salt("instance_version")
                        .width(200.0)
                        .selected_text(
                            RichText::new(version_instancia(&inst)).size(13.0).color(TEXT),
                        )
                        .show_ui(ui, |ui| {
                            for v in GameVersion::ALL {
                                let row = ui.selectable_value(
                                    &mut inst.game,
                                    v,
                                    version_display(v),
                                );
                                if v.reconstructed() {
                                    row.on_hover_text(reconstructed_note(self.lang));
                                }
                            }
                        });
                    if inst.evento && inst.game != GameVersion::C0030S {
                        inst.evento = false;
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(u.instance_version_hint)
                            .size(10.5)
                            .color(MUTED),
                    );
                    // Dentro de un `horizontal` las etiquetas no envuelven:
                    // estas dos notas son largas y se salian de la columna.
                    ui.add(
                        egui::Label::new(
                            RichText::new(reconstructed_note(self.lang))
                                .size(10.0)
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(beta_note(self.lang)).size(10.0).color(AMBER),
                        )
                        .wrap(),
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new(u.instance_name).size(10.5).color(MUTED).strong());
                    ui.add(
                        egui::TextEdit::singleline(&mut name_text)
                            .char_limit(NOMBRE_MAX)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(e) = &self.inst_err {
                        ui.add_space(4.0);
                        ui.label(RichText::new(e).size(10.5).color(AMBER));
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(u.instance_game_dir)
                            .size(10.5)
                            .color(MUTED)
                            .strong(),
                    );
                    ui.horizontal(|ui| {
                        let browse_w = 124.0;
                        framed_input_hint(
                            ui,
                            &mut dir_text,
                            &default_dir.display().to_string(),
                            (ui.available_width() - browse_w - 8.0).max(160.0),
                            1024,
                            22.0,
                        );
                        if plain_button(ui, u.browse, browse_w, true).clicked() {
                            if let Some(p) = elegir_carpeta(&dir_text, &default_dir) {
                                dir_text = p.display().to_string();
                            }
                        }
                    });
                    ui.label(
                        RichText::new(fill(
                            u.instance_dir_hint,
                            "{path}",
                            &default_dir.display().to_string(),
                        ))
                        .size(10.5)
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(u.instance_resolution)
                            .size(10.5)
                            .color(MUTED)
                            .strong(),
                    );
                    ui.horizontal(|ui| {
                        framed_input_hint(ui, &mut width_text, "auto", 86.0, 4, 22.0);
                        ui.label(RichText::new("×").size(14.0).color(SOFT).strong());
                        framed_input_hint(ui, &mut height_text, "auto", 86.0, 4, 22.0);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(u.instance_resolution_hint)
                                .size(10.5)
                                .color(MUTED),
                        );
                    });
                    ui.add_space(10.0);
                    // Solo las opciones que esa build usa de verdad; las demas
                    // se apagan para que no viajen al juego.
                    if !inst.game.supports_coords() {
                        inst.coords = false;
                    }
                    if !inst.game.supports_shots() {
                        inst.shots = false;
                    }
                    if !inst.game.supports_fullscreen() {
                        inst.fullscreen = false;
                    }
                    if !inst.game.supports_g_repeat() {
                        inst.g_repeat = false;
                    }
                    if !inst.game.supports_skin() {
                        inst.skin = None;
                    }
                    if !inst.game.supports_alt_mobs() {
                        inst.alt_mobs = false;
                    }
                    if inst.game.supports_coords() {
                        ui.checkbox(&mut inst.coords, u.extra_coords);
                    }
                    if inst.game.supports_shots() {
                        ui.checkbox(&mut inst.shots, u.extra_shots);
                    }
                    if inst.game.supports_fullscreen() {
                        ui.checkbox(&mut inst.fullscreen, u.extra_fullscreen);
                    }
                    if inst.game.supports_g_repeat() {
                        ui.checkbox(&mut inst.g_repeat, u.extra_grepeat);
                    }
                    if inst.game.supports_alt_mobs() {
                        ui.checkbox(&mut inst.alt_mobs, u.extra_alt_mobs);
                    }
                    ui.add_space(6.0);
                    ui.label(RichText::new(u.instance_delete_hint).size(10.5).color(MUTED));
                    ui.add_space(10.0);
                        });
                    ui.separator();
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if plain_button(ui, u.instance_duplicate, 120.0, true).clicked() {
                            duplicate = true;
                        }
                        if plain_button(ui, u.instance_delete, 140.0, true).clicked() {
                            delete = true;
                        }
                        if plain_button(ui, u.close, 90.0, true).clicked() {
                            close = true;
                        }
                    });
                });
            if let Some(d) = self.inst_draft.as_mut() {
                d.inst = inst.clone();
                d.name = name_text.clone();
                d.dir = dir_text.clone();
                d.width = width_text.clone();
                d.height = height_text.clone();
            }
            if close {
                self.show_instance = false;
                self.inst_draft = None;
                self.inst_err = None;
            }
            if delete {
                self.inst_draft = None;
                self.delete_instance();
                return;
            }
            if duplicate {
                self.inst_draft = None;
                self.duplicate_instance();
                return;
            }
            // Solo se valida lo que el jugador escribio: un nombre viejo que no
            // cumpla las reglas nuevas se queda como esta hasta que lo cambie.
            if name_text != instance_title(self.lang, &before.name, before.game) {
                if let Some(problema) = nombre_problema(&name_text, self.lang) {
                    self.inst_err = Some(problema);
                    return;
                }
            }
            self.inst_err = None;
            if name_text == instance_title(self.lang, &before.name, before.game)
                && inst.game == before.game
            {
                // Opening and closing the window must not rewrite the file.
                inst.name = before.name.clone();
            } else {
                inst.name = clean_name(&name_text);
                if inst.name.is_empty() {
                    inst.name = default_instance_name(self.lang).to_string();
                }
            }
            inst.dir = parse_custom_dir(&dir_text);
            if !inst.game.supports_g_repeat() {
                inst.g_repeat = false;
            }
            if !inst.game.supports_alt_mobs() {
                inst.alt_mobs = false;
            }
            let (width, height) = parse_resolution(&width_text, &height_text);
            inst.width = width;
            inst.height = height;
            if inst.name != before.name
                || inst.game != before.game
                || inst.evento != before.evento
                || inst.coords != before.coords
                || inst.shots != before.shots
                || inst.fullscreen != before.fullscreen
                || inst.g_repeat != before.g_repeat
                || inst.alt_mobs != before.alt_mobs
                || inst.dir != before.dir
                || inst.width != before.width
                || inst.height != before.height
                || inst.skin != before.skin
            {
                let dir_changed = inst.dir != before.dir;
                let version_changed = inst.game != before.game;
                self.instances[self.sel] = inst;
                save_instances(&self.instances);
                if version_changed {
                    self.bench_err = None;
                    self.opts.game = self.instances[self.sel].game;
                    save_config(
                        self.lang,
                        self.opts.game,
                        &self.instances[self.sel].id,
                    );
                }
                if dir_changed || version_changed {
                    self.game_dir = instance_dir(&self.instances[self.sel]);
                }
                self.refresh_worlds();
            }
        }

        fn evento_activo(&self) -> bool {
            evento_disponible()
                && self
                    .evento_hasta
                    .map_or(false, |h| std::time::Instant::now() < h)
        }

        /// Aplica un .rustium abierto con el launcher ya en marcha (arrastrado a
        /// la ventana). El nombre y la skin no se tocan.
        fn aplicar_rustium(&mut self, a: ArchivoRustium) {
            if !a.modo.is_empty() {
                self.red_modo = a.modo.clone();
                if !a.ip.is_empty() {
                    self.red_ip = a.ip.clone();
                }
                if !a.puerto.is_empty() {
                    self.red_puerto = a.puerto.clone();
                }
                guardar_red(&self.red_modo, &self.red_ip, &self.red_puerto, &self.red_nombre);
            }
            if evento_disponible() && a.es_evento() {
                let _ = instalar_version_evento(Some(&a));
                let idx = asegurar_instancia_evento(&mut self.instances);
                save_instances(&self.instances);
                self.select_instance(idx);
                self.refresh_worlds();
                let ahora = std::time::Instant::now();
                self.evento_hasta = Some(ahora + EVENTO_DURACION);
                self.evento_inicio = Some(ahora);
                self.evento_salto_hecho = false;
                self.evento_vuelta = None;
                self.saltado = None;
                self.t0 = ahora;
                self.go_tab(Tab::Server);
                poner_modo_evento(true);
            }
        }

        /// Gestiona archivos .rustium arrastrados, el final de los 90 minutos,
        /// el salto automatico a servidores y la vuelta a Inicio.
        fn procesar_rustium(&mut self, ctx: &egui::Context) {
            let soltados = ctx.input(|i| i.raw.dropped_files.clone());
            for f in soltados {
                let Some(p) = &f.path else { continue };
                let es_rustium = p
                    .extension()
                    .map_or(false, |e| e.to_string_lossy().eq_ignore_ascii_case("rustium"));
                match leer_rustium(p) {
                    Some(a) => self.aplicar_rustium(a),
                    None if es_rustium => {
                        avisar_error(&format!("not a valid .rustium file: {}", p.display()));
                    }
                    None => {}
                }
            }
            let ahora = std::time::Instant::now();
            if let Some(h) = self.evento_hasta {
                if ahora >= h {
                    self.evento_hasta = None;
                    self.evento_inicio = None;
                    self.evento_vuelta = None;
                    poner_modo_evento(false);
                }
            }
            poner_modo_evento(self.evento_activo());
            if !self.evento_activo() {
                return;
            }
            if !self.revealed && self.evento_inicio.is_some() {
                self.evento_inicio = Some(ahora);
            }
            let intro_lista = self
                .evento_inicio
                .map_or(true, |ini| ini.elapsed().as_secs_f32() >= INTRO_EVENTO);
            if intro_lista && !self.evento_salto_hecho {
                self.evento_inicio = None;
                self.evento_salto_hecho = true;
                self.go_tab(Tab::Server);
                self.evento_vuelta = Some(ahora + std::time::Duration::from_secs(5));
            }
            if let Some(h) = self.evento_hasta {
                let falta = h.saturating_duration_since(ahora);
                ctx.request_repaint_after(falta.min(std::time::Duration::from_secs(1)));
            }
            if let Some(v) = self.evento_vuelta {
                if ahora >= v {
                    self.evento_vuelta = None;
                    self.go_tab(Tab::Home);
                } else {
                    ctx.request_repaint_after(v.saturating_duration_since(ahora));
                }
            }
            if self.evento_inicio.is_some() {
                ctx.request_repaint();
            }
        }

        /// Intro del evento: un punto dorado en el centro que se abre en una
        /// onda dorada, pinta la retícula de puntos y los rayos de luz, y
        /// termina formando la moneda con la R, RUSTIUM, el nombre del evento
        /// y la etiqueta. Se puede saltar con clic o con cualquier tecla.
        fn intro_evento(&mut self, ctx: &egui::Context) {
            let Some(ini) = self.evento_inicio else { return };
            let t = ini.elapsed().as_secs_f32();
            let total = INTRO_EVENTO;
            let out = if t > total - 0.35 {
                ((total - t) / 0.35).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let pantalla = ctx.screen_rect();

            let ease = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            let ease_out = |x: f32| {
                let x = 1.0 - x.clamp(0.0, 1.0);
                1.0 - x * x * x
            };
            let ease_in_out = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                if x < 0.5 {
                    4.0 * x * x * x
                } else {
                    1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
                }
            };
            let ease_back = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                let c1 = 1.70158f32;
                let c3 = c1 + 1.0;
                1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
            };
            // Ruido determinista para la retícula, los rayos y el polvo.
            let azar = |i: u32| -> f32 {
                let mut x = i.wrapping_mul(747796405).wrapping_add(2891336453);
                x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
                (((x >> 22) ^ x) as f32) / (u32::MAX as f32)
            };
            let con_alfa = |c: Color32, a: f32| -> Color32 {
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a.clamp(0.0, 255.0) as u8)
            };

            // Halo radial suave: centro con color y borde transparente.
            fn halo_radial(p: &egui::Painter, centro: egui::Pos2, radio: f32, c: Color32, alfa: f32) {
                if radio <= 0.5 || alfa <= 0.5 {
                    return;
                }
                let a = alfa.clamp(0.0, 255.0) as u8;
                let mut m = egui::Mesh::default();
                m.colored_vertex(
                    centro,
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a),
                );
                let seg = 56usize;
                for i in 0..=seg {
                    let ang = std::f32::consts::TAU * i as f32 / seg as f32;
                    m.colored_vertex(
                        egui::pos2(centro.x + ang.cos() * radio, centro.y + ang.sin() * radio),
                        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 0),
                    );
                }
                for i in 0..seg as u32 {
                    m.add_triangle(0, 1 + i, 2 + i);
                }
                p.add(egui::Shape::Mesh(m.into()));
            }

            // Disco con degradado radial centro -> medio -> borde.
            fn disco_radial(
                p: &egui::Painter,
                centro: egui::Pos2,
                radio: f32,
                c_centro: Color32,
                c_medio: Color32,
                c_borde: Color32,
            ) {
                if radio <= 0.5 {
                    return;
                }
                let seg = 72usize;
                let mut m = egui::Mesh::default();
                m.colored_vertex(centro, c_centro);
                let r_medio = radio * 0.72;
                for i in 0..=seg {
                    let a = std::f32::consts::TAU * i as f32 / seg as f32;
                    m.colored_vertex(
                        egui::pos2(centro.x + a.cos() * r_medio, centro.y + a.sin() * r_medio),
                        c_medio,
                    );
                }
                for i in 0..=seg {
                    let a = std::f32::consts::TAU * i as f32 / seg as f32;
                    m.colored_vertex(
                        egui::pos2(centro.x + a.cos() * radio, centro.y + a.sin() * radio),
                        c_borde,
                    );
                }
                for i in 0..seg as u32 {
                    m.add_triangle(0, 1 + i, 2 + i);
                    let mi0 = 1 + i;
                    let mi1 = 2 + i;
                    let ri0 = seg as u32 + 2 + i;
                    let ri1 = ri0 + 1;
                    m.add_triangle(mi0, ri0, ri1);
                    m.add_triangle(mi0, ri1, mi1);
                }
                p.add(egui::Shape::Mesh(m.into()));
            }

            // Arco poligonal de grosor constante.
            fn arco(
                p: &egui::Painter,
                centro: egui::Pos2,
                radio: f32,
                a0: f32,
                a1: f32,
                color: Color32,
                grosor: f32,
            ) {
                if (a1 - a0).abs() < 0.001 || radio <= 0.5 || color.a() == 0 {
                    return;
                }
                let pasos = (((a1 - a0).abs() * radio / 5.0).ceil() as usize).clamp(6, 180);
                let mut pts = Vec::with_capacity(pasos + 1);
                for i in 0..=pasos {
                    let k = i as f32 / pasos as f32;
                    let ang = a0 + (a1 - a0) * k;
                    pts.push(egui::pos2(
                        centro.x + ang.cos() * radio,
                        centro.y + ang.sin() * radio,
                    ));
                }
                p.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(grosor, color),
                ));
            }

            // Destello triangular desde un centro (para el núcleo y las chispas).
            fn destello(
                p: &egui::Painter,
                centro: egui::Pos2,
                ang: f32,
                largo: f32,
                ancho: f32,
                color: Color32,
            ) {
                if largo <= 0.5 || color.a() == 0 {
                    return;
                }
                let (s, c) = ang.sin_cos();
                let (nx, ny) = (-s, c);
                let mut m = egui::Mesh::default();
                m.colored_vertex(
                    egui::pos2(centro.x + nx * ancho, centro.y + ny * ancho),
                    color,
                );
                m.colored_vertex(
                    egui::pos2(centro.x - nx * ancho, centro.y - ny * ancho),
                    color,
                );
                m.colored_vertex(
                    egui::pos2(centro.x + c * largo, centro.y + s * largo),
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0),
                );
                m.add_triangle(0, 1, 2);
                p.add(egui::Shape::Mesh(m.into()));
            }

            let area = egui::Area::new(egui::Id::new("intro_evento"))
                .order(egui::Order::Foreground)
                .fixed_pos(pantalla.min)
                .show(ctx, |ui| {
                    let (zona, resp) = ui.allocate_exact_size(pantalla.size(), egui::Sense::click());
                    let p = ui.painter();
                    let cx = zona.center().x;
                    let cy = zona.center().y;
                    let u = zona.width().min(zona.height());
                    let radio = (u * 0.094).clamp(42.0, 128.0);
                    let max_r = (zona.width().hypot(zona.height()) * 0.62).max(radio * 4.0);
                    let o = out;
                    let ppp = ctx.pixels_per_point();

                    // Velo oscuro cálido que entra muy rápido.
                    let velo = (ease(t / 0.28) * 250.0 * o) as u8;
                    p.rect_filled(zona, 0.0, Color32::from_rgba_unmultiplied(8, 6, 4, velo));

                    // Resplandor base que ya empuja desde el centro.
                    let base_k = ease(t / 0.45) * o;
                    if base_k > 0.0 {
                        halo_radial(
                            p,
                            egui::pos2(cx, cy),
                            radio * 3.4,
                            Color32::from_rgb(255, 184, 60),
                            30.0 * base_k,
                        );
                    }

                    // Onda dorada: sale del punto central y barre la pantalla.
                    let wave_p = ((t - 0.10) / 1.12).clamp(0.0, 1.0);
                    let wave_r = max_r * ease_out(wave_p);
                    let wave_k = ease(t / 0.12) * o;

                    // Rayos que crecen con la onda.
                    if wave_r > radio * 0.7 && wave_k > 0.0 {
                        let giro_rayos = t * 0.16;
                        let rayos = 22u32;
                        for i in 0..rayos {
                            let h = azar(i + 11);
                            let h2 = azar(i + 31);
                            let h3 = azar(i + 51);
                            let h4 = azar(i + 71);
                            let ang = giro_rayos
                                + (i as f32 / rayos as f32) * std::f32::consts::TAU
                                + (h - 0.5) * 0.24;
                            let ancho = 0.009 + h2 * 0.017;
                            let r_fin = (wave_r * (0.72 + 0.28 * h3)).max(radio * 0.7);
                            let alfa = (22.0 + 30.0 * h4) * wave_k;
                            let c_base = con_alfa(Color32::from_rgb(255, 198, 72), alfa);
                            let c_punta = Color32::from_rgba_unmultiplied(255, 214, 120, 0);
                            let r_ini = radio * 0.62;
                            let (s0, c0) = (ang - ancho).sin_cos();
                            let (s1, c1) = (ang + ancho).sin_cos();
                            let (sm, cm) = ang.sin_cos();
                            let mut m = egui::Mesh::default();
                            m.colored_vertex(egui::pos2(cx + c0 * r_ini, cy + s0 * r_ini), c_base);
                            m.colored_vertex(egui::pos2(cx + c1 * r_ini, cy + s1 * r_ini), c_base);
                            m.colored_vertex(egui::pos2(cx + cm * r_fin, cy + sm * r_fin), c_punta);
                            m.add_triangle(0, 1, 2);
                            p.add(egui::Shape::Mesh(m.into()));
                        }
                    }

                    // Retícula de puntos que se enciende al pasar la onda.
                    let rejilla = (u * 0.052).clamp(30.0, 44.0);
                    let nx = (zona.width() / rejilla).ceil() as i32 + 1;
                    let ny = (zona.height() / rejilla).ceil() as i32 + 1;
                    let ox = cx - nx as f32 * rejilla * 0.5;
                    let oy = cy - ny as f32 * rejilla * 0.5;
                    if wave_r > 4.0 {
                        for iy in 0..=ny {
                            for ix in 0..=nx {
                                let gx = ox + ix as f32 * rejilla;
                                let gy = oy + iy as f32 * rejilla;
                                let d = ((gx - cx).powi(2) + (gy - cy).powi(2)).sqrt();
                                let vis = ((wave_r - d) / 70.0).clamp(0.0, 1.0);
                                if vis <= 0.0 {
                                    continue;
                                }
                                let h = azar(
                                    (ix as u32).wrapping_mul(7919)
                                        .wrapping_add((iy as u32).wrapping_mul(104729)),
                                );
                                let pulso = 0.55 + 0.45 * (t * (1.4 + h * 1.8) + h * 17.0).sin();
                                let alfa = vis
                                    * (16.0 + 22.0 * h)
                                    * pulso
                                    * ease((t - 0.1) / 0.3)
                                    * o;
                                if alfa < 1.5 {
                                    continue;
                                }
                                p.circle_filled(
                                    egui::pos2(gx, gy),
                                    0.9 + h * 0.8,
                                    con_alfa(Color32::from_rgb(255, 210, 110), alfa),
                                );
                            }
                        }
                    }

                    // Frente de onda: aro brillante con estela.
                    let ring_a = (1.0 - ease((wave_p - 0.70) / 0.30)) * wave_k;
                    if wave_r > 1.0 && ring_a > 0.005 {
                        let frente = egui::pos2(cx, cy);
                        p.circle_stroke(
                            frente,
                            wave_r,
                            egui::Stroke::new(
                                14.0_f32,
                                con_alfa(Color32::from_rgb(255, 196, 72), 22.0 * ring_a),
                            ),
                        );
                        p.circle_stroke(
                            frente,
                            wave_r,
                            egui::Stroke::new(
                                7.0_f32,
                                con_alfa(Color32::from_rgb(255, 214, 110), 55.0 * ring_a),
                            ),
                        );
                        p.circle_stroke(
                            frente,
                            wave_r,
                            egui::Stroke::new(
                                2.4_f32,
                                con_alfa(Color32::from_rgb(255, 236, 170), 210.0 * ring_a),
                            ),
                        );
                        if wave_r > radio * 1.2 {
                            p.circle_stroke(
                                frente,
                                wave_r * 0.88,
                                egui::Stroke::new(
                                    1.4_f32,
                                    con_alfa(Color32::from_rgb(255, 198, 72), 60.0 * ring_a),
                                ),
                            );
                        }
                    }

                    // Viñeta en las esquinas, para que el centro siga mandando.
                    let vig = ease((t - 0.25) / 0.95) * o;
                    if vig > 0.01 {
                        let seg = 48usize;
                        let r1 = u * 0.30;
                        let r2 = u * 0.62;
                        let r3 = zona.width().hypot(zona.height());
                        // Malla 1: r1 transparente -> r2 tenue.
                        let mut m1 = egui::Mesh::default();
                        for i in 0..seg {
                            let a = std::f32::consts::TAU * i as f32 / seg as f32;
                            m1.colored_vertex(
                                egui::pos2(cx + a.cos() * r1, cy + a.sin() * r1),
                                Color32::TRANSPARENT,
                            );
                        }
                        for i in 0..seg {
                            let a = std::f32::consts::TAU * i as f32 / seg as f32;
                            m1.colored_vertex(
                                egui::pos2(cx + a.cos() * r2, cy + a.sin() * r2),
                                Color32::from_rgba_unmultiplied(3, 2, 1, (70.0 * vig) as u8),
                            );
                        }
                        for i in 0..seg as u32 {
                            let i1 = (i + 1) % seg as u32;
                            m1.add_triangle(i, seg as u32 + i, seg as u32 + i1);
                            m1.add_triangle(i, seg as u32 + i1, i1);
                        }
                        p.add(egui::Shape::Mesh(m1.into()));
                        // Malla 2: r2 tenue -> borde oscuro.
                        let mut m2 = egui::Mesh::default();
                        for i in 0..seg {
                            let a = std::f32::consts::TAU * i as f32 / seg as f32;
                            m2.colored_vertex(
                                egui::pos2(cx + a.cos() * r2, cy + a.sin() * r2),
                                Color32::from_rgba_unmultiplied(3, 2, 1, (70.0 * vig) as u8),
                            );
                        }
                        for i in 0..seg {
                            let a = std::f32::consts::TAU * i as f32 / seg as f32;
                            m2.colored_vertex(
                                egui::pos2(cx + a.cos() * r3, cy + a.sin() * r3),
                                Color32::from_rgba_unmultiplied(3, 2, 1, (165.0 * vig) as u8),
                            );
                        }
                        for i in 0..seg as u32 {
                            let i1 = (i + 1) % seg as u32;
                            m2.add_triangle(i, seg as u32 + i, seg as u32 + i1);
                            m2.add_triangle(i, seg as u32 + i1, i1);
                        }
                        p.add(egui::Shape::Mesh(m2.into()));
                    }

                    // Marco dorado en las esquinas, se dibuja al llegar la onda.
                    let marco_k = ease((t - 0.72) / 0.55) * o;
                    if marco_k > 0.01 {
                        let margen = (u * 0.045).clamp(18.0, 34.0);
                        let largo = (u * 0.055).clamp(24.0, 48.0) * ease_out((t - 0.72) / 0.55);
                        let st = egui::Stroke::new(
                            1.4_f32,
                            con_alfa(Color32::from_rgb(255, 204, 92), 130.0 * marco_k),
                        );
                        let z = zona.shrink(margen);
                        let esquinas = [
                            (z.left_top(), egui::vec2(1.0, 0.0), egui::vec2(0.0, 1.0)),
                            (z.right_top(), egui::vec2(-1.0, 0.0), egui::vec2(0.0, 1.0)),
                            (z.left_bottom(), egui::vec2(1.0, 0.0), egui::vec2(0.0, -1.0)),
                            (z.right_bottom(), egui::vec2(-1.0, 0.0), egui::vec2(0.0, -1.0)),
                        ];
                        for (esq, dx, dy) in esquinas {
                            p.line_segment([esq, esq + dx * largo], st);
                            p.line_segment([esq, esq + dy * largo], st);
                        }
                    }

                    // Polvo dorado flotando alrededor del emblema.
                    let polvo_k = ease((t - 0.35) / 0.6) * o;
                    if polvo_k > 0.0 {
                        for i in 0..34u32 {
                            let h1 = azar(i * 3 + 101);
                            let h2 = azar(i * 3 + 202);
                            let h3 = azar(i * 3 + 303);
                            let sentido = if i % 2 == 0 { 1.0 } else { -1.0 };
                            let ang = h1 * std::f32::consts::TAU + t * (0.12 + h2 * 0.2) * sentido;
                            let dist = radio * (1.25 + h2 * 1.9) + (t - 0.4) * radio * 0.16 * (0.4 + h3);
                            let bx = cx + ang.cos() * dist;
                            let by = cy + ang.sin() * dist - t * radio * 0.22 * (0.4 + h3);
                            let tw = 0.5 + 0.5 * (t * (1.8 + h1 * 2.2) + h3 * 20.0).sin();
                            let alfa = (1.0 - ease((t - 2.2) / 0.6)) * polvo_k * (25.0 + 85.0 * h3) * tw;
                            if alfa > 1.0 {
                                let rr = 0.7 + h1 * 1.3;
                                if h3 > 0.55 {
                                    halo_radial(
                                        p,
                                        egui::pos2(bx, by),
                                        rr * 5.0,
                                        Color32::from_rgb(255, 206, 100),
                                        alfa * 0.42,
                                    );
                                }
                                p.circle_filled(
                                    egui::pos2(bx, by),
                                    rr,
                                    con_alfa(Color32::from_rgb(255, 228, 160), alfa),
                                );
                            }
                        }
                    }

                    // Cabeza y cola de la formacion del emblema.
                    let prog_arco = ease_in_out((t - 0.16) / 0.78);
                    let relleno = ease_back((t - 0.84) / 0.42);
                    let relleno_a = ease((t - 0.84) / 0.24);
                    let tapa = ease((t - 1.05) / 0.28) * o;
                    let desplaz = ease((t - 1.22) / 0.52) * u * 0.052;
                    let ex = cx;
                    let ey = cy - desplaz;

                    // Núcleo: punto blanco dorado con destello en cruz.
                    if t < 0.95 {
                        let nucleo = ease(t / 0.08) * (1.0 - ease((t - 0.55) / 0.40)) * o;
                        if nucleo > 0.0 {
                            let cn = egui::pos2(cx, cy);
                            halo_radial(
                                p,
                                cn,
                                radio * (0.5 + 1.7 * ease(t / 0.25)),
                                Color32::from_rgb(255, 208, 110),
                                200.0 * nucleo,
                            );
                            halo_radial(
                                p,
                                cn,
                                radio * 0.35,
                                Color32::from_rgb(255, 244, 210),
                                240.0 * nucleo,
                            );
                            let largo = radio * (0.5 + 1.9 * ease(t / 0.32));
                            for ang in [
                                0.0f32,
                                std::f32::consts::FRAC_PI_2,
                                std::f32::consts::FRAC_PI_4,
                                -std::f32::consts::FRAC_PI_4,
                            ] {
                                destello(
                                    p,
                                    cn,
                                    ang,
                                    largo,
                                    radio * 0.045,
                                    con_alfa(Color32::from_rgb(255, 226, 150), 90.0 * nucleo),
                                );
                                destello(
                                    p,
                                    cn,
                                    ang + std::f32::consts::PI,
                                    largo * 0.8,
                                    radio * 0.04,
                                    con_alfa(Color32::from_rgb(255, 226, 150), 70.0 * nucleo),
                                );
                            }
                            p.circle_filled(
                                cn,
                                (2.2 + 2.4 * nucleo).max(2.0),
                                con_alfa(
                                    Color32::from_rgba_unmultiplied(255, 250, 235, 255),
                                    255.0 * nucleo,
                                ),
                            );
                        }
                    }

                    // Aro que se dibuja alrededor del centro antes de llenarse.
                    let cr = egui::pos2(cx, cy);
                    let fondo_a = ease((t - 0.12) / 0.35) * (1.0 - ease((t - 0.86) / 0.20)) * o;
                    if fondo_a > 0.0 {
                        p.circle_stroke(
                            cr,
                            radio,
                            egui::Stroke::new(
                                radio * 0.16,
                                con_alfa(Color32::from_rgb(255, 198, 72), 42.0 * fondo_a),
                            ),
                        );
                        p.circle_stroke(
                            cr,
                            radio,
                            egui::Stroke::new(
                                1.2_f32,
                                con_alfa(Color32::from_rgb(255, 220, 150), 90.0 * fondo_a),
                            ),
                        );
                    }
                    if prog_arco > 0.0 && prog_arco < 1.0 {
                        let ang0 = -std::f32::consts::FRAC_PI_2;
                        let ang1 = ang0 + prog_arco * std::f32::consts::TAU;
                        let grosor = radio * 0.16;
                        let c_oro = |a: f32| con_alfa(Color32::from_rgb(255, 198, 72), a * o);
                        arco(p, cr, radio, ang0, ang1, c_oro(40.0), grosor * 1.6);
                        arco(p, cr, radio, ang0, ang1, c_oro(150.0), grosor * 0.55);
                        arco(
                            p,
                            cr,
                            radio,
                            ang0,
                            ang1,
                            con_alfa(Color32::from_rgb(255, 236, 175), 255.0 * o),
                            2.4,
                        );
                        let cabeza = egui::pos2(
                            cr.x + ang1.cos() * radio,
                            cr.y + ang1.sin() * radio,
                        );
                        halo_radial(
                            p,
                            cabeza,
                            radio * 0.42,
                            Color32::from_rgb(255, 214, 120),
                            200.0 * o,
                        );
                        p.circle_filled(
                            cabeza,
                            radio * 0.055,
                            con_alfa(
                                Color32::from_rgba_unmultiplied(255, 248, 225, 255),
                                255.0 * o,
                            ),
                        );
                    }

                    // Dial de marcas finas alrededor del emblema.
                    let dial_a = ease((t - 0.45) / 0.5) * o;
                    if dial_a > 0.01 {
                        let centro = egui::pos2(ex, ey);
                        let marcas = 60u32;
                        let giro = t * 0.05;
                        for i in 0..marcas {
                            let ang = giro + i as f32 / marcas as f32 * std::f32::consts::TAU;
                            let largo = if i % 5 == 0 { radio * 0.085 } else { radio * 0.045 };
                            let r0 = radio * 1.17;
                            let (s, c) = ang.sin_cos();
                            let alfa = if i % 5 == 0 { 85.0 } else { 45.0 } * dial_a;
                            p.line_segment(
                                [
                                    egui::pos2(centro.x + c * r0, centro.y + s * r0),
                                    egui::pos2(
                                        centro.x + c * (r0 + largo),
                                        centro.y + s * (r0 + largo),
                                    ),
                                ],
                                egui::Stroke::new(
                                    1.1_f32,
                                    con_alfa(Color32::from_rgb(255, 208, 110), alfa),
                                ),
                            );
                        }
                    }

                    // Ondas que suelta la moneda al formarse.
                    for (k, (t0, dur)) in [(0.86f32, 0.95f32), (1.02f32, 1.05f32)].iter().enumerate()
                    {
                        let pr = ((t - *t0) / *dur).clamp(0.0, 1.0);
                        if pr > 0.0 && pr < 1.0 {
                            let rr = radio * (1.02 + ease_out(pr) * (2.15 + k as f32 * 0.5));
                            let aa = (1.0 - pr).powi(2) * 130.0 * o;
                            p.circle_stroke(
                                egui::pos2(ex, ey),
                                rr,
                                egui::Stroke::new(
                                    3.0 * (1.0 - pr) + 0.8,
                                    con_alfa(Color32::from_rgb(255, 208, 110), aa),
                                ),
                            );
                        }
                    }

                    // Órbitas finas cruzadas alrededor de la moneda.
                    let orb_a = ease((t - 0.86) / 0.45) * o;
                    if orb_a > 0.01 {
                        let centro = egui::pos2(ex, ey);
                        let g1 = t * 0.85;
                        arco(
                            p,
                            centro,
                            radio * 1.52,
                            g1,
                            g1 + 1.25,
                            con_alfa(Color32::from_rgb(255, 214, 126), 150.0 * orb_a),
                            1.6,
                        );
                        arco(
                            p,
                            centro,
                            radio * 1.52,
                            g1,
                            g1 + 1.25,
                            con_alfa(Color32::from_rgb(255, 198, 72), 26.0 * orb_a),
                            6.0,
                        );
                        let punta = egui::pos2(
                            centro.x + (g1 + 1.25).cos() * radio * 1.52,
                            centro.y + (g1 + 1.25).sin() * radio * 1.52,
                        );
                        halo_radial(
                            p,
                            punta,
                            radio * 0.28,
                            Color32::from_rgb(255, 224, 140),
                            120.0 * orb_a,
                        );
                        p.circle_filled(
                            punta,
                            2.2,
                            con_alfa(
                                Color32::from_rgba_unmultiplied(255, 245, 215, 255),
                                230.0 * orb_a,
                            ),
                        );
                        let g2 = -t * 0.55 + 2.0;
                        arco(
                            p,
                            centro,
                            radio * 1.72,
                            g2,
                            g2 + 0.9,
                            con_alfa(Color32::from_rgb(255, 232, 170), 95.0 * orb_a),
                            1.2,
                        );
                        let punta2 = egui::pos2(
                            centro.x + g2.cos() * radio * 1.72,
                            centro.y + g2.sin() * radio * 1.72,
                        );
                        p.circle_filled(
                            punta2,
                            1.8,
                            con_alfa(
                                Color32::from_rgba_unmultiplied(255, 240, 200, 255),
                                170.0 * orb_a,
                            ),
                        );
                    }

                    // Moneda dorada con la R.
                    if relleno > 0.0 && relleno_a > 0.0 {
                        let rd = radio * (0.55 + 0.45 * relleno);
                        let centro = egui::pos2(ex, ey);
                        let a_disc = 255.0 * relleno_a * o;
                        halo_radial(
                            p,
                            egui::pos2(ex, ey + rd * 0.10),
                            rd * 1.55,
                            Color32::from_rgb(255, 190, 68),
                            90.0 * relleno_a * o,
                        );
                        disco_radial(
                            p,
                            centro,
                            rd,
                            con_alfa(Color32::from_rgb(255, 242, 190), a_disc),
                            con_alfa(Color32::from_rgb(255, 204, 90), a_disc),
                            con_alfa(Color32::from_rgb(226, 150, 36), a_disc),
                        );
                        halo_radial(
                            p,
                            egui::pos2(ex - rd * 0.28, ey - rd * 0.32),
                            rd * 0.62,
                            Color32::from_rgb(255, 248, 220),
                            64.0 * relleno_a * o,
                        );
                        p.circle_stroke(
                            centro,
                            rd,
                            egui::Stroke::new(
                                2.2_f32,
                                con_alfa(
                                    Color32::from_rgba_unmultiplied(255, 246, 210, 255),
                                    a_disc,
                                ),
                            ),
                        );
                        arco(
                            p,
                            centro,
                            rd - 2.8,
                            -std::f32::consts::PI * 0.92,
                            -std::f32::consts::PI * 0.18,
                            con_alfa(Color32::from_rgb(255, 250, 230), 170.0 * relleno_a * o),
                            rd * 0.055,
                        );
                        arco(
                            p,
                            centro,
                            rd - 2.8,
                            0.15 * std::f32::consts::PI,
                            0.86 * std::f32::consts::PI,
                            con_alfa(Color32::from_rgb(150, 88, 16), 110.0 * relleno_a * o),
                            rd * 0.05,
                        );
                        p.circle_stroke(
                            centro,
                            rd * 0.80,
                            egui::Stroke::new(
                                1.5_f32,
                                con_alfa(Color32::from_rgb(140, 82, 16), 110.0 * relleno_a * o),
                            ),
                        );
                        p.circle_stroke(
                            centro,
                            rd * 0.80 - 1.6,
                            egui::Stroke::new(
                                1.0_f32,
                                con_alfa(Color32::from_rgb(255, 240, 190), 120.0 * relleno_a * o),
                            ),
                        );
                        if tapa > 0.0 {
                            let tam = radio * 0.86 * (0.92 + 0.08 * relleno) * ppp;
                            let pos_r = egui::pos2(ex, ey + radio * 0.02);
                            p.text(
                                pos_r + egui::vec2(1.6, 1.6),
                                egui::Align2::CENTER_CENTER,
                                "R",
                                pixel(ctx, tam),
                                con_alfa(Color32::from_rgb(255, 236, 170), 110.0 * tapa),
                            );
                            p.text(
                                pos_r,
                                egui::Align2::CENTER_CENTER,
                                "R",
                                pixel(ctx, tam),
                                con_alfa(Color32::from_rgb(52, 30, 8), 255.0 * tapa),
                            );
                        }
                    }

                    // RUSTIUM en letras pixel, una por una y con brillo que barre.
                    let wm_pts = (u * 0.060).clamp(16.0, 64.0);
                    let y_wm = ey + radio * 1.86;
                    let fuente_wm = pixel(ctx, wm_pts * ppp);
                    let palabra = "RUSTIUM";
                    let letras: Vec<char> = palabra.chars().collect();
                    let espacio = wm_pts * 0.26;
                    let mut anchos = Vec::with_capacity(letras.len());
                    for ch in &letras {
                        let g = p.layout_no_wrap(
                            ch.to_string(),
                            fuente_wm.clone(),
                            Color32::WHITE,
                        );
                        anchos.push(g.size().x);
                    }
                    let total_w: f32 = anchos.iter().sum::<f32>() + espacio * (letras.len() - 1) as f32;
                    let x_ini = cx - total_w * 0.5;
                    let mut x_acum = x_ini;
                    let mut centros: Vec<(f32, f32)> = Vec::with_capacity(letras.len());
                    for (i, ch) in letras.iter().enumerate() {
                        let k = ease((t - 1.18 - i as f32 * 0.045) / 0.38);
                        let xc = x_acum + anchos[i] * 0.5;
                        centros.push((xc, k));
                        if k > 0.0 {
                            let color = con_alfa(
                                Color32::from_rgb(252, 240, 214),
                                255.0 * k * o,
                            );
                            p.text(
                                egui::pos2(xc, y_wm + (1.0 - k) * 18.0),
                                egui::Align2::CENTER_CENTER,
                                ch.to_string(),
                                fuente_wm.clone(),
                                color,
                            );
                        }
                        x_acum += anchos[i] + espacio;
                    }
                    let sh_p = ((t - 1.55) / 0.55).clamp(0.0, 1.0);
                    if sh_p > 0.0 && sh_p < 1.0 {
                        let banda_x = x_ini - 24.0 + (total_w + 48.0) * ease(sh_p);
                        let media = wm_pts * 0.55;
                        let clip = zona.intersect(egui::Rect::from_min_max(
                            egui::pos2(banda_x - media, y_wm - wm_pts * 1.2),
                            egui::pos2(banda_x + media, y_wm + wm_pts * 1.2),
                        ));
                        let ps = p.with_clip_rect(clip);
                        for (i, ch) in letras.iter().enumerate() {
                            let (xc, k) = centros[i];
                            if k > 0.0 {
                                ps.text(
                                    egui::pos2(xc, y_wm + (1.0 - k) * 18.0),
                                    egui::Align2::CENTER_CENTER,
                                    ch.to_string(),
                                    fuente_wm.clone(),
                                    con_alfa(
                                        Color32::from_rgb(255, 246, 214),
                                        235.0 * k * o,
                                    ),
                                );
                            }
                        }
                    }

                    // Nombre del evento y lineas divisorias que crecen.
                    let sub_pts = (u * 0.031).clamp(13.0, 28.0);
                    let y_sub = ey + radio * 2.42;
                    let sub_k = ease((t - 1.48) / 0.42);
                    if sub_k > 0.0 {
                        let f_sub = egui::FontId::proportional(sub_pts);
                        let color_sub =
                            con_alfa(Color32::from_rgb(255, 214, 130), 255.0 * sub_k * o);
                        let gal = p.layout_no_wrap(
                            EVENTO_NOMBRE.to_string(),
                            f_sub.clone(),
                            color_sub,
                        );
                        p.galley(
                            egui::pos2(
                                cx - gal.size().x * 0.5,
                                y_sub - gal.size().y * 0.5 + (1.0 - sub_k) * 10.0,
                            ),
                            gal.clone(),
                            color_sub,
                        );
                        let media_txt = gal.size().x * 0.5;
                        let sep = media_txt + 22.0;
                        let resto = (zona.width() * 0.5 - sep - 34.0).max(0.0);
                        let lin = ease((t - 1.58) / 0.55) * resto.min(u * 0.14);
                        if lin > 0.5 {
                            let yl = y_sub;
                            let st = egui::Stroke::new(
                                1.2_f32,
                                con_alfa(Color32::from_rgb(255, 198, 72), 150.0 * sub_k * o),
                            );
                            p.line_segment(
                                [
                                    egui::pos2(cx - sep - lin, yl),
                                    egui::pos2(cx - sep, yl),
                                ],
                                st,
                            );
                            p.line_segment(
                                [
                                    egui::pos2(cx + sep, yl),
                                    egui::pos2(cx + sep + lin, yl),
                                ],
                                st,
                            );
                            let r = 3.2;
                            let c_dia =
                                con_alfa(Color32::from_rgb(255, 214, 126), 210.0 * sub_k * o);
                            for xr in [cx - sep - lin - 6.0, cx + sep + lin + 6.0] {
                                p.add(egui::Shape::convex_polygon(
                                    vec![
                                        egui::pos2(xr, yl - r),
                                        egui::pos2(xr + r, yl),
                                        egui::pos2(xr, yl + r),
                                        egui::pos2(xr - r, yl),
                                    ],
                                    c_dia,
                                    egui::Stroke::NONE,
                                ));
                            }
                        }
                    }

                    // Chip sobrio con la etiqueta del evento.
                    let pill_k = ease((t - 1.72) / 0.34);
                    if pill_k > 0.0 {
                        let y_pill = ey + radio * 3.00;
                        let pop = 0.92 + 0.08 * ease_back((t - 1.72) / 0.42);
                        let etiqueta = EVENTO_ETIQUETA.to_uppercase();
                        let f_pill = egui::FontId::new(
                            (sub_pts * 0.56).clamp(9.0, 12.5),
                            egui::FontFamily::Proportional,
                        );
                        let pa = pill_k * o;
                        let txt_a = con_alfa(Color32::from_rgb(255, 226, 160), 230.0 * pa);
                        let gal = p.layout_no_wrap(etiqueta.clone(), f_pill.clone(), txt_a);
                        let tw = gal.size().x;
                        let ancho_p = (tw + 34.0).max(132.0) * pop;
                        let alto_p = (sub_pts * 1.78).max(22.0) * pop;
                        let centro_p = egui::pos2(cx, y_pill);
                        let rect_p = egui::Rect::from_center_size(
                            centro_p,
                            egui::vec2(ancho_p, alto_p),
                        );
                        p.rect(
                            rect_p,
                            egui::CornerRadius::same((alto_p * 0.5).clamp(0.0, 255.0) as u8),
                            con_alfa(Color32::from_rgba_unmultiplied(30, 24, 14, 190), 255.0 * pa),
                            egui::Stroke::new(
                                1.0_f32,
                                con_alfa(Color32::from_rgb(255, 204, 110), 170.0 * pa),
                            ),
                            egui::StrokeKind::Inside,
                        );
                        p.galley(
                            centro_p - egui::vec2(tw, gal.size().y) * 0.5,
                            gal,
                            txt_a,
                        );
                    }

                    // Pista discreta para saltar la intro.
                    let hint_k = ease((t - 1.55) / 0.45) * o;
                    if hint_k > 0.01 {
                        p.text(
                            egui::pos2(cx, zona.bottom() - 26.0),
                            egui::Align2::CENTER_CENTER,
                            "Clic o pulsa una tecla para continuar",
                            egui::FontId::proportional(11.5),
                            Color32::from_rgba_unmultiplied(
                                232,
                                216,
                                184,
                                (120.0 * hint_k) as u8,
                            ),
                        );
                    }

                    resp
                });
            let saltar = area.inner.clicked()
                || ctx.input(|i| {
                    i.events
                        .iter()
                        .any(|ev| matches!(ev, egui::Event::Key { pressed: true, .. }))
                });
            if saltar || out <= 0.0 || t >= total || area.inner.clicked() {
                self.evento_inicio = None;
            }
        }


        fn play(&mut self) {
            if self.busy {
                return;
            }
            let mundo_juego = self.mundo_juego.take();
            if self.instances.is_empty() {
                self.open_new_instance();
                return;
            }
            // Sin nombre no se entra: se abre el dialogo para ponerlo.
            if self
                .instances
                .get(self.sel)
                .map(|i| i.name.trim().is_empty())
                .unwrap_or(true)
            {
                self.show_instance = true;
                return;
            }
            let t = texts(self.lang);
            let (tx, rx) = channel();
            self.rx = Some(rx);
            self.busy = true;
            self.status = t.launching.to_string();
            let mut opts = self.opts.clone();
            opts.lang = self.lang;
            if opts.atlas.is_none() {
                opts.atlas = self.det.path.clone();
            }
            // Red y nombre que se ven en la pestana Servidor mandan sobre lo
            // guardado al arrancar (que ya coincide, salvo el perfil cargado).
            opts.red_modo = red_modo_valido(&self.red_modo);
            opts.red_ip = limpiar_valor_config(&self.red_ip);
            opts.red_puerto = limpiar_valor_config(&self.red_puerto);
            // El nombre de jugador sale siempre de la cuenta de perfil; no hay
            // campo de nombre en la pestana Servidor.
            let nombre = self
                .profile
                .as_ref()
                .and_then(|p| p.name.clone())
                .map(|n| limpiar_valor_config(&n))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| limpiar_valor_config(&self.red_nombre));
            opts.nombre = nombre;
            // La instancia elegida manda: la del evento lanza su build exclusiva
            // aunque los 90 minutos de la ventana ya hayan terminado.
            let mut inst = self.instances.get(self.sel).cloned();
            // Un mundo jugado desde su card en Mundos abre su propia carpeta,
            // aunque la instancia tenga otras.
            if let (Some(i), Some(mundo)) = (inst.as_mut(), mundo_juego) {
                if instance_dir(i) != mundo {
                    i.dir = Some(mundo);
                }
            }
            if let Some(i) = &inst {
                opts.game = i.game;
            }
            log_info(
                "juego",
                &format!(
                    "Lanzando {} ({})",
                    inst.as_ref().map(|i| i.name.as_str()).unwrap_or("-"),
                    opts.game.id()
                ),
            );
            std::thread::spawn(move || {
                let line = tx.clone();
                set_report(Box::new(move |s: &str| {
                    let _ = line.send(Msg::Line(s.to_string()));
                }));
                let result = run_with(&opts, inst.as_ref());
                clear_report();
                let _ = tx.send(Msg::Done(result));
            });
        }

        fn open_profile(&mut self) {
            self.show_profile = true;
            self.profile_err = None;
            self.profile_text = self
                .profile
                .as_ref()
                .and_then(|p| p.name.clone())
                .unwrap_or_default();
        }

        fn save_profile(&mut self) {
            if self.profile_saving {
                return;
            }
            let name = self.profile_text.trim().to_string();
            if name.is_empty() {
                self.profile_err = None;
                return;
            }
            if !profile_name_ok(&name) {
                self.profile_err = Some(profile_error(self.lang, "invalid_name"));
                return;
            }
            let Some(id) = install_id() else {
                self.profile_err = Some(profile_error(self.lang, "bad_id"));
                return;
            };
            let (tx, rx) = channel();
            self.profile_rx = Some(rx);
            self.profile_saving = true;
            self.profile_err = None;
            let saved = name.clone();
            std::thread::spawn(move || {
                let _ = tx.send(ProfileMsg::Saved(set_profile(&id, &name), saved));
            });
        }

        fn start_update(&mut self) {
            let Some(u) = self.upd.clone() else { return };
            let (tx, rx) = channel();
            self.dl_rx = Some(rx);
            self.dl_done = None;
            self.dl_err = None;
            self.total = u.setup_size;
            self.progress.store(0, Ordering::Relaxed);
            let prog = self.progress.clone();
            let lang = self.lang;
            std::thread::spawn(move || match download_setup(&u, &prog, lang) {
                Ok(p) => {
                    let _ = tx.send(UpMsg::Ready(p));
                }
                Err(e) => {
                    let _ = tx.send(UpMsg::Failed(e));
                }
            });
        }

        fn pump(&mut self) {
            if let Some(rx) = self.jar_dl.take() {
                match rx.try_recv() {
                    Ok(JarMsg::Hecho(idx, res)) => {
                        self.jar_dl_grupo = None;
                        let nombre = importar::GRUPOS
                            .get(idx)
                            .map(|g| g.nombre)
                            .unwrap_or("");
                        match res {
                            Ok(info) => {
                                log_info(
                                    "jars",
                                    &format!("Jar importado: {nombre} · {}", info.resumen()),
                                );
                                self.jar_msg =
                                    Some((format!("{nombre} · {}", info.resumen()), false));
                            }
                            Err(e) => {
                                log_error("jars", &format!("Fallo al importar {nombre}: {e}"));
                                self.jar_msg = Some((e, true));
                            }
                        }
                        self.refrescar_texturas();
                        self.jar_activo = importar::activo();
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.jar_dl = Some(rx),
                    Err(_) => self.jar_dl_grupo = None,
                }
            }
            if let Some(rx) = self.online_rx.take() {
                match rx.try_recv() {
                    Ok(n) => self.online = n,
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.online_rx = Some(rx),
                    Err(_) => self.online = None,
                }
            }
            // Kept fresh without a timer per frame: one slow poll a minute is
            // enough for a count nobody watches change by the second.
            if self.online_rx.is_none() && self.online_t.elapsed().as_secs() >= 60 {
                self.online_t = std::time::Instant::now();
                let (tx, rx) = channel();
                self.online_rx = Some(rx);
                std::thread::spawn(move || {
                    send_ping();
                    let _ = tx.send(check_online());
                });
            }
            if let Some(rx) = self.profile_rx.take() {
                match rx.try_recv() {
                    Ok(ProfileMsg::Loaded(Ok(p))) => {
                        // Si no hay nombre de red guardado, se usa el del perfil.
                        if self.red_nombre.trim().is_empty() {
                            if let Some(n) = p.name.as_deref() {
                                self.red_nombre = n.to_string();
                            }
                        }
                        self.profile = Some(p);
                    }
                    Ok(ProfileMsg::Loaded(Err(_))) => {}
                    Ok(ProfileMsg::Saved(Ok(p), name)) => {
                        self.profile = Some(p);
                        self.profile_saving = false;
                        self.show_profile = false;
                        self.profile_text = name;
                    }
                    Ok(ProfileMsg::Saved(Err(e), _)) => {
                        self.profile_saving = false;
                        self.profile_err = Some(profile_error(self.lang, &e));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.profile_rx = Some(rx),
                    Err(_) => {}
                }
            }
            if let Some(rx) = self.upd_rx.take() {
                match rx.try_recv() {
                    Ok(found) => self.upd = found,
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.upd_rx = Some(rx),
                    Err(_) => {}
                }
            }
            if let Some(rx) = self.rel_rx.take() {
                match rx.try_recv() {
                    Ok(list) => self.releases = list,
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.rel_rx = Some(rx),
                    Err(_) => {}
                }
            }
            if let Some(rx) = self.dl_rx.take() {
                match rx.try_recv() {
                    Ok(UpMsg::Ready(p)) => {
                        self.dl_done = Some(p);
                    }
                    Ok(UpMsg::Failed(e)) => self.dl_err = Some(e),
                    Err(std::sync::mpsc::TryRecvError::Empty) => self.dl_rx = Some(rx),
                    Err(_) => {}
                }
            }
            if let Some(mut run) = self.bench.take() {
                let mut done = false;
                while let Ok(line) = run.rx.try_recv() {
                    if let Some(v) = line.strip_prefix("JAVA ") {
                        if let Ok(v) = v.trim().parse::<u32>() {
                            self.bench_java = Some(v);
                        }
                    }
                    if let Some(v) = line.split("fps=").nth(1) {
                        if let Ok(v) = v.trim().parse::<u32>() {
                            run.fps.push(v);
                        }
                    }
                    if line == "RUST DONE" {
                        run.rust_done = true;
                        self.bench_fps = run.settled();
                    }
                    // Only the thread's own END closes the run: the game also
                    // prints BENCH DONE when it stops, and Java still follows.
                    if line == "END" {
                        done = true;
                    }
                }
                if done {
                    self.bench_fps = run.settled();
                    beep();
                } else {
                    self.bench = Some(run);
                }
            }
            let mut finished = false;
            if let Some(rx) = self.rx.take() {
                loop {
                    match rx.try_recv() {
                        Ok(Msg::Line(l)) => {
                            if !l.trim().is_empty() {
                                log_info("juego", &l);
                                self.log.push(l);
                            }
                        }
                        Ok(Msg::Done(r)) => {
                            let t = texts(self.lang);
                            self.busy = false;
                            finished = true;
                            match &r {
                                Ok(()) => log_info("juego", "El juego termino"),
                                Err(e) => log_error("juego", &format!("El juego fallo: {e}")),
                            }
                            self.status = match &r {
                                Ok(()) => t.done.to_string(),
                                Err(e) => format!("Error: {e}"),
                            };
                            // The game just saved its level.dat: show it now.
                            self.refresh_worlds();
                        }
                        Err(_) => break,
                    }
                }
                if !finished {
                    self.rx = Some(rx);
                }
            }
        }

        /// Runs the selected build at four angles and keeps the average frame rate.
        fn start_bench(&mut self) {
            let t = texts(self.lang);
            // The measurement follows the picker: it runs the build of the
            // selected instance, not a fixed one.
            let game = bench_game(&self.instances, self.sel, self.opts.game);
            if !bench_measurable(game) {
                self.bench = None;
                self.bench_err = Some(fill(
                    &ui_texts(self.lang).bench_locked,
                    "{version}",
                    game.id(),
                ));
                return;
            }
            let exe = match find_game(&t, game, false) {
                Ok(exe) => exe,
                Err(_) => {
                    // A missing build is said out loud; the button must never
                    // do nothing without an answer.
                    self.bench = None;
                    self.bench_err = Some(fill(
                        &fill(
                            &ui_texts(self.lang).bench_missing,
                            "{version}",
                            game.id(),
                        ),
                        "{name}",
                        game.exe(),
                    ));
                    return;
                }
            };
            self.bench_err = None;
            let (tx, rx) = channel();
            self.bench = Some(BenchRun { rx, fps: Vec::new(), rust_done: false });
            self.bench_fps = None;
            self.bench_java = None;
            std::thread::spawn(move || {
                use std::io::BufRead;
                // A fresh folder per run: the benchmark must not read or write
                // the player's world, and both engines start from the same spot.
                let bench_dir = data_dir().map(|d| {
                    d.join("bench").join(format!("rust-{}", game.id()))
                });
                if let Some(dir) = &bench_dir {
                    let _ = std::fs::remove_dir_all(dir);
                    let _ = std::fs::create_dir_all(dir);
                }
                // The port goes first so the progress bar starts moving right
                // away; the Java original follows and both keep the same spot.
                let mut cmd = std::process::Command::new(&exe);
                cmd.env("RD_BENCH", "1")
                    // rd-132211 prints the five BENCH lines by itself. The
                    // legacy engine prints `FPS n` every half second, and the
                    // thread turns five of those into the same progress lines.
                    .env("RD_LOG_FPS", "1")
                    // Same fraction the agent hands the original, so both spawn on
                    // the same block looking the same way.
                    .env("RD_SPAWN", BENCH_SPAWN.to_string())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null());
                if let Some(dir) = &bench_dir {
                    cmd.current_dir(dir);
                }
                let Ok(mut child) = cmd.spawn() else {
                    let _ = tx.send("RUST DONE".to_string());
                    let _ = tx.send("END".to_string());
                    return;
                };
                // The game window must be in front: behind the launcher it
                // receives no redraws and the measurement reads near zero.
                #[cfg(windows)]
                {
                    let pid = child.id();
                    let until = std::time::Instant::now()
                        + std::time::Duration::from_secs(8);
                    while std::time::Instant::now() < until {
                        if enfocar_ventana(pid) {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
                let mut medidas = 0u32;
                if let Some(out) = child.stdout.take() {
                    let lines = std::io::BufReader::new(out).lines().map_while(Result::ok);
                    for line in lines {
                        let mut fps = None;
                        if line.starts_with("BENCH step=") {
                            fps = line
                                .split("fps=")
                                .nth(1)
                                .and_then(|v| v.trim().parse::<u32>().ok());
                            let _ = tx.send(line);
                        } else if let Some(rest) = line.strip_prefix("FPS ") {
                            fps = rest
                                .split_whitespace()
                                .next()
                                .and_then(|v| v.parse::<u32>().ok());
                            if let Some(v) = fps {
                                let _ = tx.send(format!("BENCH step={medidas} fps={v}"));
                            }
                        }
                        if fps.is_some() {
                            medidas += 1;
                            if medidas >= BENCH_STEPS as u32 {
                                // The legacy engine does not stop by itself.
                                let _ = child.kill();
                                break;
                            }
                        }
                    }
                }
                let _ = child.wait();
                if let Some(dir) = &bench_dir {
                    let _ = std::fs::remove_dir_all(dir);
                }
                let _ = tx.send("RUST DONE".to_string());
                // The Java original of the benchmark is rd-132211. Only compare
                // against it when that is the build being measured: another
                // build would make the two numbers incomparable.
                if game == GameVersion::Rd132211 {
                    if let Some(fps) = measure_java() {
                        let _ = tx.send(format!("JAVA {fps}"));
                    }
                }
                let _ = tx.send("END".to_string());
            });
        }

        /// La cabecera del launcher oficial: la cuenta arriba a la izquierda,
        /// la marca al lado y los idiomas a la derecha. La navegacion vive en
        /// el rail, no aqui.
        fn top_bar(&mut self, ui: &mut egui::Ui) {
            let u = ui_texts(self.lang);
            let pt = profile_texts(self.lang);
            ui.horizontal_centered(|ui| {
                let name = self.profile.as_ref().and_then(|p| p.name.clone());
                if top_account(ui, name.as_deref(), self.foto_perfil.as_ref(), pt.no_name).clicked() {
                    self.open_profile();
                }
                ui.add_space(18.0);
                brand_mark(ui, 26.0);
                ui.add_space(10.0);
                // Ruta secreta del panel oculto: cinco clics en el wordmark.
                // Es un `Label` con sentido de clic para que egui lo trate
                // como un widget mas y no se pierda ningun clic. La fuente
                // pixel se pide en 24 px de dispositivo (multiplo de 8): los
                // trazos caen en pixeles enteros y se leen nitidos.
                let logo = ui.add(
                    egui::Label::new(
                        egui::RichText::new("RUSTIUM")
                            .font(pixel(ui.ctx(), 24.0))
                            .color(Color32::from_rgb(250, 244, 250)),
                    )
                    .selectable(false)
                    .sense(egui::Sense::click()),
                );
                if logo.clicked() {
                    let ahora = std::time::Instant::now();
                    let (clics, ultimo) =
                        acceso_logo_clic(self.logo_clics, self.logo_ultimo, ahora);
                    self.logo_clics = clics;
                    self.logo_ultimo = ultimo;
                    if self.logo_clics >= 5 {
                        self.logo_clics = 0;
                        self.logo_ultimo = None;
                        self.show_multi = true;
                    }
                }
                ui.add_space(9.0);
                ui.label(
                    egui::RichText::new(format!("v{VERSION}"))
                        .size(10.0)
                        .color(MUTED),
                );
                if self.evento_activo()
                    || self
                        .instances
                        .get(self.sel)
                        .map_or(false, |i| i.evento && i.game == GameVersion::C0030S)
                {
                    ui.add_space(6.0);
                    etiqueta_exclusiva(ui);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut elegido = self.lang;
                    for l in Lang::ALL.iter().rev() {
                        if lang_pill(ui, &l.code().to_uppercase(), *l == self.lang)
                            .on_hover_text(l.name())
                            .clicked()
                        {
                            elegido = *l;
                        }
                        ui.add_space(3.0);
                    }
                    ui.add_space(2.0);
                    ui.label(RichText::new(u.language_label).size(9.5).color(MUTED));
                    ui.add_space(4.0);
                    if elegido != self.lang {
                        self.apply_lang(elegido);
                    }
                });
            });
        }

        /// El rail de la izquierda: una pestana por pagina, con el icono y su
        /// nombre debajo, para que se entienda de un vistazo que hay en cada una.
        fn rail(&mut self, ui: &mut egui::Ui) {
            let t = texts(self.lang);
            let u = ui_texts(self.lang);
            let mut go: Option<Tab> = None;
            // Solo se resalta la seccion activa: si la pagina de instancias
            // tapa la pestana, ninguna pestana del rail queda encendida.
            let en_instancias = self.show_instances && !self.show_new && !self.show_instance;
            let pestana_visible =
                !self.show_instances && !self.show_new && !self.show_instance && !self.show_importar;
            let alto = ui.available_height().max(80.0);
            // Ajustes queda fijo abajo, separado del resto; los demas se
            // desplazan cuando la ventana no da para todos, para que nunca se
            // corte ninguno.
            let pie = 58.0;
            egui::ScrollArea::vertical()
                .id_salt("rail_scroll")
                .max_height((alto - pie).max(60.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Aire arriba para que al desplazar no se corte el primer icono.
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    if rail_icon(ui, NavIcon::Play, t.play, pestana_visible && self.tab == Tab::Home)
                        .clicked()
                    {
                        go = Some(Tab::Home);
                    }
                    // Las instancias tienen su propia pagina: sin ella solo se veian
                    // en el desplegable del pie, y desde ahi no habia forma clara de
                    // crear una nueva.
                    if rail_icon(
                        ui,
                        NavIcon::Instances,
                        u.sidebar_instances,
                        en_instancias,
                    )
                    .clicked()
                    {
                        self.show_instances = !self.show_instances;
                        self.show_new = false;
                        self.show_instance = false;
                        self.show_importar = false;
                        self.profile_menu = false;
                    }
                    for (dest, icon, label) in [
                        (Tab::Worlds, NavIcon::Worlds, u.tab_worlds),
                        (Tab::Shots, NavIcon::Shots, u.tab_shots),
                        (Tab::Logs, NavIcon::Logs, log_texts(self.lang).title),
                        (Tab::Skins, NavIcon::Skins, skin_texts(self.lang).title),
                    ] {
                        if rail_icon(ui, icon, label, pestana_visible && self.tab == dest).clicked()
                        {
                            go = Some(dest);
                        }
                    }
                });
            // Separador y Ajustes al fondo del rail.
            ui.add_space(2.0);
            let (rule, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().rect_filled(rule, 0.0, EDGE);
            ui.add_space(4.0);
            if rail_icon(
                ui,
                NavIcon::Settings,
                settings_texts(self.lang).title,
                pestana_visible && self.tab == Tab::Settings,
            )
            .clicked()
            {
                go = Some(Tab::Settings);
            }
            if let Some(dest) = go {
                self.go_tab(dest);
            }
        }

        /// La franja del pie: quien juega (la instancia) y en que build a la
        /// izquierda, el unico Play grande a la derecha. Es la disposicion del
        /// launcher de Minecraft, con el selector en el mismo sitio.
        fn action_bar(&mut self, ui: &mut egui::Ui) {
            let t = texts(self.lang);
            let u = ui_texts(self.lang);
            let pt = profile_texts(self.lang);
            let evento = self.evento_activo();
            let es_evento_inst = self
                .instances
                .get(self.sel)
                .map_or(false, |i| i.evento && i.game == GameVersion::C0030S);
            let (title, version) = self
                .instances
                .get(self.sel)
                .map(|i| {
                    (
                        instance_title(self.lang, &i.name, i.game),
                        version_instancia(i),
                    )
                })
                .unwrap_or_else(|| (u.instance_new.to_string(), String::new()));
            let mut toggle = false;
            let mut launch = false;
            let mut options = false;
            let mut selector = egui::Rect::NOTHING;
            ui.horizontal_centered(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(pt.title).size(9.5).color(MUTED).strong());
                    ui.add_space(3.0);
                    let game_inst = self
                        .instances
                        .get(self.sel)
                        .map(|i| i.game)
                        .unwrap_or(self.opts.game);
                    let resp = profile_selector(
                        ui,
                        &title,
                        &version,
                        self.profile_menu,
                        es_evento_inst,
                        game_inst,
                    );
                    selector = resp.rect;
                    if resp.clicked() {
                        toggle = true;
                    }
                });
                if evento || es_evento_inst {
                    ui.add_space(12.0);
                    etiqueta_exclusiva(ui);
                }
                ui.add_space(26.0);
                if ui
                    .add(
                        egui::Button::new(disp(u.instance_options, 12.5).color(MUTED))
                            .frame(false),
                    )
                    .clicked()
                {
                    options = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if hero_button(ui, t.play, 220.0, 54.0, !self.busy).clicked() {
                        launch = true;
                    }
                });
            });
            if options {
                self.abre_pantalla_instancia(PantallaInstancia::Opciones);
            }
            if launch {
                self.profile_menu = false;
                self.play();
            }
            if toggle {
                self.profile_menu = !self.profile_menu;
            }
            if !self.profile_menu {
                return;
            }
            let ctx = ui.ctx().clone();
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.profile_menu = false;
                return;
            }
            // La lista se abre hacia arriba, como el desplegable de perfiles.
            let n = self.instances.len();
            // Cada fila mide 66 puntos con su separacion: la lista se corta en
            // un borde de fila, nunca a media tarjeta.
            let rows_h = (n as f32 * 66.0).min(330.0);
            let h = 56.0 + rows_h;
            // Los rotulos (Profile, Version) viven encima del selector: la lista
            // se abre por encima de ellos.
            let pos = egui::pos2(selector.left(), (selector.top() - h - 30.0).max(8.0));
            let mut pick: Option<usize> = None;
            let mut nuevo = false;
            let area = egui::Area::new(egui::Id::new("profile_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(&ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(24, 13, 25))
                        .stroke(egui::Stroke::new(1.0_f32, EDGE))
                        .corner_radius(14)
                        .inner_margin(egui::Margin::symmetric(12, 12))
                        .show(ui, |ui| {
                            ui.set_width(selector.width().max(300.0));
                            // El alta vive en la cabecera: asi el corte de la
                            // lista nunca parece un segundo boton.
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(u.sidebar_instances)
                                        .size(10.0)
                                        .color(MUTED)
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let plus = egui::Button::new(
                                            RichText::new("+").size(15.0).color(TEXT),
                                        )
                                        .fill(GLASS_HI)
                                        .corner_radius(7)
                                        .min_size(egui::vec2(24.0, 20.0));
                                        if ui
                                            .add(plus)
                                            .on_hover_text(u.instance_new)
                                            .clicked()
                                        {
                                            nuevo = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .id_salt("profile_menu_scroll")
                                .max_height(rows_h)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 5.0;
                                    for (i, inst) in self.instances.iter().enumerate() {
                                        let ok = instancia_ready(inst, &self.version_ready);
                                        let dot = if ok { GREEN } else { AMBER };
                                        let ready = if ok {
                                            u.instance_ready
                                        } else {
                                            u.instance_replacement
                                        };
                                        let name =
                                            instance_title(self.lang, &inst.name, inst.game);
                                        let sub =
                                            format!("{} · {}", version_instancia(inst), ready);
                                        if instance_row(
                                            ui,
                                            &inst.id,
                                            &name,
                                            &sub,
                                            dot,
                                            i == self.sel,
                                        )
                                        .clicked()
                                        {
                                            pick = Some(i);
                                        }
                                    }
                                });
                        });
                });
            if let Some(i) = pick {
                self.profile_menu = false;
                self.select_instance(i);
            }
            if nuevo {
                self.profile_menu = false;
                self.open_new_instance();
            }
            // Un clic en cualquier otro sitio cierra la lista, como un menu.
            let click = ctx.input(|i| {
                if i.pointer.any_click() {
                    i.pointer.interact_pos()
                } else {
                    None
                }
            });
            if let Some(p) = click {
                if !area.response.rect.contains(p) && !selector.contains(p) {
                    self.profile_menu = false;
                }
            }
        }

        fn go_tab(&mut self, dest: Tab) {
            self.tab = dest;
            self.profile_menu = false;
            self.show_new = false;
            self.show_instances = false;
            self.show_importar = false;
            self.show = None;
            if dest == Tab::Worlds {
                self.confirm_delete = None;
                self.refresh_worlds();
            }
            if dest == Tab::Shots {
                self.refresh_shots();
            }
            if dest == Tab::Logs {
                self.cargar_log();
            }
        }

        /// Cambia el idioma, lo guarda y reescribe lo que ya estaba en pantalla,
        /// como hacia el rail.
        fn apply_lang(&mut self, l: Lang) {
            if l == self.lang {
                return;
            }
            let t2 = texts(l);
            self.lang = l;
            log_info("launcher", &format!("Idioma cambiado a {}", l.code()));
            if let Some(inst) = self.instances.get(self.sel) {
                save_config(l, self.opts.game, &inst.id);
            } else {
                save_config(l, self.opts.game, "");
            }
            self.log.clear();
            self.status = self.det.summary(&t2);
            if let Some(p) = &self.det.path {
                self.path = p.display().to_string();
            }
        }

        fn refresh_shots(&mut self) {
            self.shots = collect_all_shots(&self.instances);
        }

        /// Recalcula las texturas listas (el rail y la tarjeta de la Home)
        /// despues de importar, quitar o cambiar el interruptor.
        fn refrescar_texturas(&mut self) {
            let t = texts(self.lang);
            self.det = detect_atlas(&self.opts);
            self.status = self.det.summary(&t);
            self.version_ready = GameVersion::ALL
                .iter()
                .map(|v| version_textures(&self.opts.dir_minecraft, *v))
                .collect();
        }

        /// Descarga el jar del grupo y lo importa, en un hilo aparte.
        fn descargar_jar(&mut self, idx: usize) {
            let Some(g) = importar::GRUPOS.get(idx).copied() else {
                return;
            };
            let (tx, rx) = channel();
            self.jar_dl = Some(rx);
            self.jar_dl_grupo = Some(idx);
            self.jar_msg = None;
            let url = g.url();
            let id = g.id.to_string();
            let archivo = g.jar.to_string();
            std::thread::spawn(move || {
                let res = (|| -> Result<importar::Informe, String> {
                    let resp = ureq::AgentBuilder::new()
                        .timeout(std::time::Duration::from_secs(30))
                        .build()
                        .get(&url)
                        .set("User-Agent", &format!("{NAME}/{VERSION}"))
                        .call()
                        .map_err(|e| format!("No se pudo descargar: {e}"))?;
                    let mut bytes = Vec::new();
                    resp.into_reader()
                        .take((64 * 1024 * 1024 + 1) as u64)
                        .read_to_end(&mut bytes)
                        .map_err(|e| format!("Descarga interrumpida: {e}"))?;
                    if bytes.len() > 64 * 1024 * 1024 {
                        return Err("El archivo descargado es demasiado grande".into());
                    }
                    importar::importar_bytes(&id, &bytes, &archivo)
                })();
                let _ = tx.send(JarMsg::Hecho(idx, res));
            });
        }

        /// Abre un jar que el jugador ya tiene en el disco y lo importa.
        fn abrir_jar(&mut self, idx: usize) {
            let Some(g) = importar::GRUPOS.get(idx) else {
                return;
            };
            let it = importar_texts(self.lang);
            let Some(ruta) = rfd::FileDialog::new()
                .add_filter("JAR", &["jar"])
                .set_title(it.abrir_titulo)
                .pick_file()
            else {
                return;
            };
            match importar::importar_archivo(g.id, &ruta) {
                Ok(info) => {
                    self.jar_msg = Some((format!("{} · {}", g.nombre, info.resumen()), false))
                }
                Err(e) => self.jar_msg = Some((e, true)),
            }
            self.refrescar_texturas();
        }

        /// Pagina nueva: importar jars originales por grupos de versiones.
        fn importar_page(&mut self, ui: &mut egui::Ui) {
            let it = importar_texts(self.lang);
            let full = ui.max_rect();
            ui.painter().rect_filled(full, 0.0, Color32::from_rgb(18, 17, 20));
            let head_h = 54.0;
            let head = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), head_h));
            ui.painter().text(
                head.center(),
                egui::Align2::CENTER_CENTER,
                it.title,
                egui::FontId::proportional(21.0),
                TEXT,
            );
            let xr = egui::Rect::from_center_size(
                egui::pos2(full.right() - 28.0, head.center().y),
                egui::vec2(36.0, 36.0),
            );
            let x = ui.interact(xr, egui::Id::new("importar_close"), egui::Sense::click());
            if x.hovered() {
                ui.painter().circle_filled(
                    xr.center(),
                    15.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                );
            }
            ui.painter().text(
                xr.center(),
                egui::Align2::CENTER_CENTER,
                "X",
                display(18.0),
                if x.hovered() { TEXT } else { SOFT },
            );
            let mut cerrar = x.clicked();
            ui.painter().hline(
                full.x_range(),
                head.bottom(),
                egui::Stroke::new(1.0_f32, EDGE),
            );
            ui.allocate_space(egui::vec2(0.0, head_h + 12.0));

            let col_w = 780.0_f32.min((ui.available_width() - 40.0).max(320.0));
            let mut toggle: Option<bool> = None;
            let mut accion: Option<(usize, JarAccion)> = None;
            let mut eula_pendiente = self.jar_eula_pendiente;
            let scroll_h = (ui.available_height() - 10.0).max(160.0);
            egui::ScrollArea::vertical()
                .id_salt("importar_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let side = ((ui.available_width() - col_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        if side > 0.0 {
                            ui.add_space(side);
                        }
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.label(RichText::new(it.intro).size(12.5).color(SOFT));
                            ui.add_space(12.0);

                            // Interruptor general: volver a las texturas de Rustium.
                            panel(ui, col_w, egui::vec2(18.0, 12.0), |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width((ui.available_width() - 70.0).max(120.0));
                                        ui.label(
                                            RichText::new(it.usar)
                                                .size(14.5)
                                                .strong()
                                                .color(TEXT),
                                        );
                                        ui.add_space(3.0);
                                        ui.label(
                                            RichText::new(if self.jar_activo { it.on } else { it.off })
                                                .size(11.5)
                                                .color(if self.jar_activo { GREEN } else { MUTED }),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if jar_switch(ui, self.jar_activo).clicked() {
                                                toggle = Some(!self.jar_activo);
                                            }
                                        },
                                    );
                                });
                            });
                            ui.add_space(10.0);
                            if let Some((txt, err)) = &self.jar_msg {
                                let color = if *err { AMBER } else { GREEN };
                                egui::Frame::NONE
                                    .fill(Color32::from_rgba_unmultiplied(
                                        color.r(), color.g(), color.b(), 18,
                                    ))
                                    .stroke(egui::Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(
                                            color.r(), color.g(), color.b(), 90,
                                        ),
                                    ))
                                    .corner_radius(10)
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(RichText::new(txt).size(11.5).color(color));
                                    });
                                ui.add_space(10.0);
                            }

                            for (era, titulo) in [
                                ("preclassic", it.era_pre),
                                ("classic", it.era_classic),
                                ("indev", it.era_indev),
                            ] {
                                if !importar::GRUPOS.iter().any(|g| g.era == era) {
                                    continue;
                                }
                                ui.label(disp(titulo, 12.5).color(MUTED));
                                ui.add_space(6.0);
                                for (i, g) in importar::GRUPOS.iter().enumerate() {
                                    if g.era != era {
                                        continue;
                                    }
                                    let listo = importar::instalado(g.id);
                                    let bajando =
                                        self.jar_dl_grupo == Some(i) && self.jar_dl.is_some();
                                    panel(ui, col_w, egui::vec2(16.0, 10.0), |ui| {
                                        ui.horizontal(|ui| {
                                            let btn_w = 110.0
                                                + 148.0
                                                + if listo { 86.0 } else { 0.0 }
                                                + 16.0;
                                            let text_w =
                                                (ui.available_width() - btn_w).max(120.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(text_w, 48.0),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    ui.set_width(text_w);
                                                    ui.horizontal(|ui| {
                                                        let (dot, _) = ui.allocate_exact_size(
                                                            egui::vec2(9.0, 9.0),
                                                            egui::Sense::hover(),
                                                        );
                                                        ui.painter().circle_filled(
                                                            dot.center(),
                                                            4.0,
                                                            if listo { GREEN } else { MUTED },
                                                        );
                                                        ui.label(
                                                            RichText::new(g.nombre)
                                                                .size(14.0)
                                                                .strong()
                                                                .color(TEXT),
                                                        );
                                                        ui.label(
                                                            RichText::new(if listo {
                                                                it.instalado
                                                            } else {
                                                                it.no_instalado
                                                            })
                                                            .size(10.5)
                                                            .color(if listo { GREEN } else { MUTED }),
                                                        );
                                                    });
                                                    ui.add_space(1.0);
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} {}",
                                                            it.incluye,
                                                            g.builds.join(", ")
                                                        ))
                                                        .size(10.5)
                                                        .color(MUTED),
                                                    );
                                                    if let Some(m) = importar::manifiesto(g.id) {
                                                        ui.label(
                                                            RichText::new(m)
                                                                .size(10.0)
                                                                .color(SOFT),
                                                        );
                                                    }
                                                },
                                            );
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(btn_w, 48.0),
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    if bajando {
                                                        ui.label(
                                                            RichText::new(it.descargando)
                                                                .size(11.5)
                                                                .color(AMBER),
                                                        );
                                                    } else if plain_button(
                                                        ui,
                                                        it.descargar,
                                                        110.0,
                                                        self.jar_dl.is_none(),
                                                    )
                                                    .clicked()
                                                    {
                                                        accion =
                                                            Some((i, JarAccion::Descargar));
                                                    }
                                                    if plain_button(ui, it.abrir, 148.0, true)
                                                        .clicked()
                                                    {
                                                        accion = Some((i, JarAccion::Abrir));
                                                    }
                                                    if listo
                                                        && plain_button(ui, it.quitar, 86.0, true)
                                                            .clicked()
                                                    {
                                                        accion = Some((i, JarAccion::Quitar));
                                                    }
                                                },
                                            );
                                        });
                                    });
                                    ui.add_space(7.0);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                });

            if let Some(v) = toggle {
                self.jar_activo = v;
                importar::set_activo(v);
                self.refrescar_texturas();
            }
            match accion {
                Some((i, JarAccion::Descargar)) => {
                    if self.jar_eula {
                        self.descargar_jar(i);
                    } else {
                        eula_pendiente = Some(i);
                    }
                }
                Some((i, JarAccion::Abrir)) => self.abrir_jar(i),
                Some((i, JarAccion::Quitar)) => {
                    if let Some(g) = importar::GRUPOS.get(i) {
                        match importar::quitar(g.id) {
                            Ok(()) => self.jar_msg = Some((format!("{} · {}", g.nombre, it.quitar), false)),
                            Err(e) => self.jar_msg = Some((e, true)),
                        }
                    }
                    self.refrescar_texturas();
                }
                None => {}
            }
            self.jar_eula_pendiente = eula_pendiente;

            // Popup del EULA antes de descargar (si no se desactivo antes).
            if let Some(idx) = self.jar_eula_pendiente {
                let mut continuar = false;
                let mut no_mostrar = false;
                let mut cancelar = false;
                egui::Window::new(it.eula_title)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .collapsible(false)
                    .resizable(false)
                    .order(egui::Order::Foreground)
                    .show(ui.ctx(), |ui| {
                        ui.set_max_width(480.0);
                        ui.add_space(4.0);
                        ui.label(RichText::new(it.eula_body).size(12.5).color(SOFT));
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if plain_button(ui, it.cancelar, 110.0, true).clicked() {
                                cancelar = true;
                            }
                            if plain_button(ui, it.no_mostrar, 160.0, true).clicked() {
                                no_mostrar = true;
                            }
                            if plain_button(ui, it.continuar, 120.0, true).clicked() {
                                continuar = true;
                            }
                        });
                    });
                if cancelar {
                    self.jar_eula_pendiente = None;
                } else if no_mostrar || continuar {
                    if no_mostrar {
                        self.jar_eula = true;
                        guardar_clave_config("jar_eula", "1");
                        self.jar_msg = Some((it.eula_guardado.to_string(), false));
                    }
                    self.jar_eula_pendiente = None;
                    self.descargar_jar(idx);
                }
            }
            if cerrar {
                self.show_importar = false;
            }
        }

        /// Lee el registro del disco para el visor (ultimas 4000 lineas).
        fn cargar_log(&mut self) {
            let lineas: Vec<String> = log_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|txt| txt.lines().map(str::to_string).collect())
                .unwrap_or_default();
            let n = lineas.len();
            self.logs_lines = lineas.into_iter().skip(n.saturating_sub(4000)).collect();
            self.logs_cargado = true;
        }

        /// Lineas del registro que pasan el filtro de nivel y la busqueda.
        fn log_filtrado(&self) -> Vec<String> {
            let f = self.logs_filtro.trim().to_lowercase();
            self.logs_lines
                .iter()
                .filter(|l| {
                    let nivel_ok = match self.logs_nivel {
                        1 => l.contains(" INFO "),
                        2 => l.contains(" AVISO "),
                        3 => l.contains(" ERROR "),
                        _ => true,
                    };
                    nivel_ok && (f.is_empty() || l.to_lowercase().contains(&f))
                })
                .cloned()
                .collect()
        }

        /// Pestana Registro: visor moderno del archivo de log, con filtro,
        /// copiar todo y exportar un .txt para compartirlo.
        fn logs_tab(&mut self, ui: &mut egui::Ui) {
            if !self.logs_cargado {
                self.cargar_log();
            }
            let lt = log_texts(self.lang);
            ui.label(RichText::new(lt.intro).size(12.5).color(SOFT));
            ui.add_space(10.0);
            let mut copiar = false;
            let mut exportar = false;
            let mut abrir = false;
            let mut refrescar = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if plain_button(ui, lt.refresh, 110.0, true).clicked() {
                    refrescar = true;
                }
                if plain_button(ui, lt.copy, 150.0, true).clicked() {
                    copiar = true;
                }
                if plain_button(ui, lt.export, 130.0, true).clicked() {
                    exportar = true;
                }
                if plain_button(ui, lt.open_dir, 150.0, true).clicked() {
                    abrir = true;
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                for (nivel, label) in [
                    (0u8, lt.all),
                    (1, lt.info),
                    (2, lt.warn),
                    (3, lt.error),
                ] {
                    let on = self.logs_nivel == nivel;
                    let color = match nivel {
                        2 => Color32::from_rgb(240, 200, 120),
                        3 => AMBER,
                        _ => if on { TEXT } else { MUTED },
                    };
                    if ui
                        .selectable_label(
                            on,
                            RichText::new(label).size(12.0).color(if on { color } else { MUTED }),
                        )
                        .clicked()
                    {
                        self.logs_nivel = nivel;
                    }
                }
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(Color32::from_rgba_premultiplied(14, 14, 14, 22))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.add_sized(
                            [260.0, 18.0],
                            egui::TextEdit::singleline(&mut self.logs_filtro)
                                .frame(false)
                                .background_color(Color32::TRANSPARENT)
                                .text_color(SOFT)
                                .hint_text(lt.search),
                        );
                    });
            });
            if let Some((m, err)) = &self.logs_msg {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(m)
                        .size(11.5)
                        .color(if *err { AMBER } else { GREEN }),
                );
            }
            ui.add_space(8.0);
            let lineas = self.log_filtrado();
            let h = (ui.available_height() - 10.0).max(180.0);
            egui::Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(10, 8, 12, 130))
                .stroke(egui::Stroke::new(1.0_f32, EDGE))
                .corner_radius(12)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("logs_scroll")
                        .max_height(h)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            if lineas.is_empty() {
                                ui.label(RichText::new(lt.empty).size(12.0).color(MUTED));
                            }
                            for l in &lineas {
                                let color = if l.contains(" ERROR ") {
                                    AMBER
                                } else if l.contains(" AVISO ") {
                                    Color32::from_rgb(240, 200, 120)
                                } else {
                                    SOFT
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(l).size(11.0).monospace().color(color),
                                    )
                                    .selectable(true),
                                );
                            }
                        });
                });
            if refrescar {
                self.cargar_log();
            }
            if copiar {
                let texto = lineas.join("\n");
                ui.ctx().copy_text(texto);
                self.logs_msg = Some((lt.copied.to_string(), false));
            }
            if exportar {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name(lt.export_name)
                    .add_filter("log", &["txt", "log"])
                    .save_file()
                {
                    match std::fs::write(&p, lineas.join("\n") + "\n") {
                        Ok(()) => {
                            log_info("launcher", &format!("Registro exportado a {}", p.display()));
                            self.logs_msg = Some((lt.exported.to_string(), false));
                        }
                        Err(e) => {
                            self.logs_msg = Some((format!("{}: {e}", lt.export_err), true));
                        }
                    }
                }
            }
            if abrir {
                if let Some(d) = log_dir() {
                    let _ = std::fs::create_dir_all(&d);
                    reveal_dir(&d);
                }
            }
        }

        /// Pestana Ajustes: idioma, carpetas, diagnostico de texturas, benchmark,
        /// red y ventana. Se guarda con las claves de siempre de config.txt.
        fn settings_tab(&mut self, ui: &mut egui::Ui) {
            let st = settings_texts(self.lang);
            let t = texts(self.lang);
            let u = ui_texts(self.lang);
            let slot = GameVersion::ALL
                .iter()
                .position(|v| *v == self.opts.game)
                .unwrap_or(0);
            let have = if self.opts.game == GameVersion::Rd132211 {
                self.det.path.is_some()
            } else {
                self.version_ready.get(slot).copied().unwrap_or(false)
            };
            let detected = self.det.origin == "detected";
            let mut abrir_datos = false;
            let mut abrir_logs = false;
            let mut revisar = false;
            let mut usar_ruta = false;
            let mut importar_jar = false;
            let mut como_instalar = false;
            let mut toggle_jar: Option<bool> = None;
            let mut medir = false;
            let mut reset_ventana = false;
            let h = (ui.available_height() - 8.0).max(120.0);
            egui::ScrollArea::vertical()
                .id_salt("settings_scroll")
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // El subtitulo se desplaza con la pagina, no queda fijo.
                    ui.label(RichText::new(st.intro).size(12.5).color(SOFT));
                    ui.add_space(4.0);
                    let aw = ui.available_width();
                    // Carpeta de datos.
                    let dir = data_dir()
                        .map(|d| d.display().to_string())
                        .unwrap_or_default();
                    settings_section(ui, st.data_dir);
                    settings_row(ui, &dir, "", |ui| {
                        if plain_button(ui, st.open_dir, 150.0, true).clicked() {
                            abrir_datos = true;
                        }
                    });
                    settings_sep(ui);

                    // Registro.
                    settings_section(ui, st.logs);
                    settings_row(ui, st.logs_intro, "", |ui| {
                        if plain_button(ui, st.open_logs, 170.0, true).clicked() {
                            abrir_logs = true;
                        }
                    });
                    settings_sep(ui);

                    // Texturas y jars.
                    settings_section(ui, st.textures);
                    let it_tex = importar_texts(self.lang);
                    let jar_on = self.jar_activo;
                    settings_row(
                        ui,
                        it_tex.usar,
                        if jar_on { it_tex.on } else { it_tex.off },
                        |ui| {
                            if jar_switch(ui, jar_on).clicked() {
                                toggle_jar = Some(!jar_on);
                            }
                        },
                    );
                    ui.add_space(8.0);
                    let manual = self.opts.game == GameVersion::Rd132211 && !detected;
                    let (title, color, sub) = if !jar_on {
                        (st.tex_own_title, GREEN, st.tex_own_sub.to_string())
                    } else if have {
                        (
                            t.found_title,
                            GREEN,
                            if manual { t.manual_src } else { t.found_src }.to_string(),
                        )
                    } else {
                        let sub = if self.opts.game == GameVersion::Rd132211 {
                            t.missing_src.to_string()
                        } else {
                            fill(&t.tex_none, "{version}", self.opts.game.id())
                                .trim()
                                .to_string()
                        };
                        (t.missing_title, AMBER, sub)
                    };
                    ui.horizontal(|ui| {
                        let left_w = (aw - 190.0).max(180.0);
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            ui.label(RichText::new(title).size(13.0).strong().color(color));
                            ui.add_space(1.0);
                            ui.add(
                                egui::Label::new(RichText::new(&sub).size(11.0).color(SOFT))
                                    .truncate(),
                            )
                            .on_hover_text(&sub);
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if plain_button(ui, t.refresh, 110.0, true).clicked() {
                                revisar = true;
                            }
                        });
                    });
                    if self.opts.game == GameVersion::Rd132211 {
                        ui.add_space(6.0);
                        ui.label(RichText::new(t.path_label).size(10.0).color(MUTED).strong());
                        ui.add_space(3.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_premultiplied(14, 14, 14, 22))
                            .corner_radius(10)
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.add_sized(
                                    [ui.available_width(), 18.0],
                                    egui::TextEdit::singleline(&mut self.path)
                                        .frame(false)
                                        .background_color(Color32::TRANSPARENT)
                                        .text_color(SOFT)
                                        .hint_text(r"C:\...\rd-132211.jar"),
                                );
                            });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if plain_button(ui, t.use_path, 140.0, true).clicked() {
                                usar_ruta = true;
                            }
                            if plain_button(
                                ui,
                                importar_texts(self.lang).title,
                                150.0,
                                true,
                            )
                            .clicked()
                            {
                                importar_jar = true;
                            }
                            if ui
                                .add(
                                    egui::Button::new(disp(t.how, 13.0).color(acento()))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                como_instalar = true;
                            }
                        });
                    } else {
                        ui.add_space(4.0);
                        if plain_button(ui, importar_texts(self.lang).title, 150.0, true).clicked()
                        {
                            importar_jar = true;
                        }
                    }
                    settings_sep(ui);

                    // Rendimiento.
                    let game = self
                        .instances
                        .get(self.sel)
                        .map(|i| i.game)
                        .unwrap_or(self.opts.game);
                    settings_section(ui, st.perf);
                    let running = self.bench.is_some();
                    let label = match &self.bench {
                        Some(run) if run.rust_done && self.bench_java.is_none() => {
                            u.bench_java_wait.to_string()
                        }
                        Some(run) => fill(
                            &fill(
                                &u.bench_running,
                                "{step}",
                                &run.fps.len().to_string(),
                            ),
                            "{total}",
                            &BENCH_STEPS.to_string(),
                        ),
                        None => u.measure_fps.to_string(),
                    };
                    let mut medir_click = false;
                    ui.horizontal(|ui| {
                        let left_w = (aw - 190.0).max(180.0);
                        ui.vertical(|ui| {
                            ui.set_width(left_w);
                            ui.label(
                                RichText::new(if running { &label } else { u.measure_fps })
                                    .size(13.0)
                                    .color(TEXT),
                            );
                            if let Some(err) = &self.bench_err {
                                ui.add_space(1.0);
                                ui.label(RichText::new(err).size(11.0).color(AMBER));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(disp(&label, 12.0).color(MUTED))
                                        .frame(false),
                                )
                                .clicked()
                                && !running
                            {
                                medir_click = true;
                            }
                        });
                    });
                    if medir_click {
                        medir = true;
                    }
                    if running || self.bench_fps.is_some() || self.bench_java.is_some() {
                        ui.add_space(6.0);
                        let compare_java = game == GameVersion::Rd132211;
                        let meter_w = if compare_java {
                            ((aw - 18.0) * 0.5).max(90.0)
                        } else {
                            aw
                        };
                        let java_fps = if compare_java {
                            self.bench_java
                        } else {
                            None
                        };
                        let scale = java_fps
                            .max(self.bench_fps)
                            .unwrap_or(0)
                            .div_ceil(50)
                            * 50;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 18.0;
                            if compare_java {
                                fps_meter(ui, "Java", java_fps, BLUE, meter_w, scale);
                            }
                            fps_meter(ui, "Rust", self.bench_fps, GREEN, meter_w, scale);
                        });
                        if let Some(run) = &self.bench {
                            ui.add_space(6.0);
                            let frac = if run.rust_done && self.bench_java.is_none() {
                                1.0
                            } else {
                                run.fps.len() as f32 / BENCH_STEPS as f32
                            };
                            bench_progress(ui, aw, frac, acento());
                        }
                    }
                    settings_sep(ui);

                    // Ventana.
                    settings_section(ui, st.window);
                    let win_desc = match &self.aj_msg {
                        Some((m, _)) => format!("{} · {}", st.window_intro, m),
                        None => st.window_intro.to_string(),
                    };
                    settings_row(ui, st.window, &win_desc, |ui| {
                        if plain_button(ui, st.window_reset, 180.0, true).clicked() {
                            reset_ventana = true;
                        }
                    });
                    ui.add_space(10.0);
                });
            if abrir_datos {
                if let Some(d) = data_dir() {
                    let _ = std::fs::create_dir_all(&d);
                    reveal_dir(&d);
                }
            }
            if abrir_logs {
                self.go_tab(Tab::Logs);
            }
            if revisar {
                self.refresh();
            }
            if let Some(v) = toggle_jar {
                importar::set_activo(v);
                self.jar_activo = v;
                self.refrescar_texturas();
            }
            if usar_ruta {
                self.use_path();
            }
            if importar_jar {
                self.go_tab(Tab::Home);
                self.show_importar = true;
            }
            if como_instalar {
                self.show = Some(Panel::How);
            }
            if medir {
                self.start_bench();
            }
            if reset_ventana {
                guardar_clave_config("win", "");
                guardar_clave_config("winpos", "");
                log_info("launcher", "Ventana restablecida");
                self.aj_msg = Some((st.window_reset_done.to_string(), false));
            }
        }

        fn refresh_worlds(&mut self) {
            let t = texts(self.lang);
            self.worlds = recoger_mundos(&self.instances, &t, ui_texts(self.lang).world_word);
        }

        /// Mundos en dos categorias (Solo jugador y Multijugador). En Solo
        /// jugador los mundos se agrupan por instancia ("Instancia - version")
        /// y cada mundo es una card para jugarlo, abrir su carpeta o borrarlo.
        /// Una instancia sin mundos no aparece. Multijugador lleva los modos de
        /// servidor (Un jugador, Crear servidor, Unirse a servidor).
        fn worlds_tab(&mut self, ui: &mut egui::Ui) {
            let u = ui_texts(self.lang);
            let t = texts(self.lang);
            ui.label(RichText::new(u.worlds_intro).size(12.5).color(SOFT));
            ui.add_space(12.0);

            // Dos categorias: Solo jugador / Multijugador.
            let mut nueva_cat: Option<u8> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (id, label) in [(0u8, u.worlds_solo), (1u8, u.worlds_multi)] {
                    let sel = self.mundos_cat == id;
                    let resp = egui::Frame::NONE
                        .fill(if sel { seleccionado() } else { GLASS })
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            if sel { acento_a(150) } else { EDGE },
                        ))
                        .corner_radius(RADIUS)
                        .inner_margin(egui::Margin::symmetric(20, 11))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(label)
                                    .size(13.5)
                                    .strong()
                                    .color(if sel { TEXT } else { SOFT }),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() && !sel {
                        nueva_cat = Some(id);
                    }
                }
            });
            if let Some(c) = nueva_cat {
                self.mundos_cat = c;
                self.confirm_delete = None;
            }
            ui.add_space(14.0);

            let mut action: Option<WorldAction> = None;
            let h = (ui.available_height() - 40.0).max(180.0);
            egui::ScrollArea::vertical()
                .id_salt("worlds_scroll")
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.mundos_cat == 1 {
                        self.server_section(ui);
                        return;
                    }
                    if self.worlds.is_empty() {
                        egui::Frame::NONE
                            .fill(GLASS)
                            .stroke(egui::Stroke::new(1.0_f32, EDGE))
                            .corner_radius(16)
                            .inner_margin(egui::Margin::symmetric(18, 20))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(u.worlds_empty).size(12.5).color(SOFT),
                                );
                            });
                        return;
                    }
                    let aw = ui.available_width();
                    let cols = if aw >= 860.0 {
                        3
                    } else if aw >= 580.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 12.0;
                    let card_w = ((aw - gap * (cols - 1) as f32) / cols as f32).max(240.0);
                    let n = self.worlds.len();
                    let mut g = 0;
                    while g < n {
                        // Cabecera del grupo: "Instancia - version de Minecraft".
                        let inst_idx = self.worlds[g].inst;
                        let mut fin = g + 1;
                        while fin < n && self.worlds[fin].inst == inst_idx {
                            fin += 1;
                        }
                        let first = &self.worlds[g];
                        let titulo = format!(
                            "{} - {}",
                            instance_title(self.lang, &first.inst_name, first.game),
                            version_instancia_de(first.game, first.evento)
                        );
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(
                                egui::vec2(4.0, 18.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(r, 2.0, acento());
                            ui.add_space(3.0);
                            ui.label(disp(&titulo, 17.0).color(TEXT));
                        });
                        ui.add_space(8.0);
                        let mut idx = g;
                        while idx < fin {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for col in 0..cols {
                                    let i = idx + col;
                                    if i >= fin {
                                        break;
                                    }
                                    let row = &self.worlds[i];
                                    let confirm =
                                        self.confirm_delete.as_deref() == Some(row.id.as_str());
                                    let meta = match (row.size, row.modified) {
                                        (Some(n), Some(m)) => {
                                            format!("{} · {}", bytes_txt(n), fecha_txt(m))
                                        }
                                        (Some(n), None) => bytes_txt(n),
                                        _ => u.world_none.to_string(),
                                    };
                                    let shown = row.name.clone();
                                    let dir = row.dir.display().to_string();
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(card_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(card_w);
                                            egui::Frame::NONE
                                                .fill(GLASS)
                                                .stroke(egui::Stroke::new(1.0_f32, EDGE))
                                                .corner_radius(16)
                                                .inner_margin(egui::Margin::symmetric(12, 12))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    let iw = ui.available_width();
                                                    let ih = (iw * 0.52)
                                                        .round()
                                                        .clamp(96.0, 150.0);
                                                    world_thumb(ui, row, iw, ih);
                                                    ui.add_space(9.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            disp(&shown, 15.5).color(TEXT),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&shown);
                                                    ui.add_space(3.0);
                                                    ui.label(
                                                        RichText::new(&meta).size(10.5).color(
                                                            if row.size.is_some() {
                                                                SOFT
                                                            } else {
                                                                MUTED
                                                            },
                                                        ),
                                                    );
                                                    ui.add_space(2.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&dir)
                                                                .size(9.5)
                                                                .color(MUTED),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&dir);
                                                    ui.add_space(10.0);
                                                    let bw = ui.available_width();
                                                    if plain_button(ui, t.play, bw, true).clicked() {
                                                        action = Some(WorldAction::Play(i));
                                                    }
                                                    ui.add_space(6.0);
                                                    let half = ((bw - 6.0) / 2.0).max(60.0);
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 6.0;
                                                        if confirm {
                                                            if plain_button(
                                                                ui,
                                                                u.delete_sure,
                                                                half,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                action =
                                                                    Some(WorldAction::Delete(i));
                                                            }
                                                            if plain_button(
                                                                ui,
                                                                u.cancel,
                                                                half,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                action =
                                                                    Some(WorldAction::Cancel);
                                                            }
                                                        } else {
                                                            if plain_button(ui, u.folder, half, true)
                                                                .clicked()
                                                            {
                                                                action =
                                                                    Some(WorldAction::OpenDir(i));
                                                            }
                                                            if plain_button(ui, u.delete, half, true)
                                                                .clicked()
                                                            {
                                                                action =
                                                                    Some(WorldAction::Ask(i));
                                                            }
                                                        }
                                                    });
                                                });
                                        },
                                    );
                                }
                            });
                            idx += cols;
                            if idx < fin {
                                ui.add_space(gap);
                            }
                        }
                        g = fin;
                        if g < n {
                            ui.add_space(18.0);
                        }
                    }
                });

            match action {
                Some(WorldAction::Play(i)) => {
                    if let Some(row) = self.worlds.get(i).cloned() {
                        self.select_instance(row.inst);
                        self.game_dir = row.dir.clone();
                        self.mundo_juego = Some(row.dir);
                        self.play();
                    }
                }
                Some(WorldAction::OpenDir(i)) => {
                    if let Some(row) = self.worlds.get(i) {
                        reveal_world_dir(&row.dir);
                    }
                }
                Some(WorldAction::Ask(i)) => {
                    self.confirm_delete = self.worlds.get(i).map(|r| r.id.clone());
                }
                Some(WorldAction::Cancel) => self.confirm_delete = None,
                Some(WorldAction::Delete(i)) => {
                    if let Some(row) = self.worlds.get(i) {
                        // Borra el guardado entero: si queda la copia .bak o .tmp
                        // el mundo vuelve a un punto anterior al reabrirlo.
                        match borrar_mundo_dir(&row.dir) {
                            Ok(()) => {
                                log_info("mundo", &format!("Mundo borrado: {}", row.name));
                                self.log.push(u.deleted.to_string());
                            }
                            Err(e) => {
                                log_error("mundo", &format!("No se pudo borrar {}: {e}", row.name));
                                self.log.push(e);
                            }
                        }
                        self.confirm_delete = None;
                    }
                    self.refresh_worlds();
                }
                None => {}
            }
        }

        /// Every capture taken with F2, from every instance, on one wall.
        fn skins_tab(&mut self, ui: &mut egui::Ui) {
            let t = skin_texts(self.lang);
            ui.label(RichText::new(t.intro).size(12.5).color(SOFT));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if plain_button(ui, t.add, 150.0, true).clicked() {
                    if let Some(p) = elegir_skin() {
                        let name = p
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .map(clean_skin_name)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "skin".to_string());
                        self.skin_add = Some(SkinAddDraft {
                            path: p,
                            name,
                            model: SkinModel::Classic,
                        });
                        self.skin_err = None;
                    }
                }
                ui.label(RichText::new(t.unsupported).size(10.5).color(MUTED));
            });
            if let Some(e) = self.skin_err.clone() {
                ui.label(RichText::new(e).size(11.0).color(AMBER));
            }
            if let Some(n) = self.skin_notice.clone() {
                ui.label(RichText::new(n).size(11.0).color(GREEN));
            }
            ui.add_space(10.0);

            if self.skins.skins.is_empty() {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t.empty).size(12.5).color(MUTED));
                });
            } else {
                let skins = self.skins.skins.clone();
                let active = self.skins.active.clone();
                let dir = self.skins.dir.clone();
                let mut use_file: Option<String> = None;
                let mut delete_file: Option<String> = None;
                let mut rename_file: Option<(String, String)> = None;
                let h = (ui.available_height() - 10.0).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("skins_scroll")
                    .max_height(h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Tarjetas como el launcher oficial: vista previa 3D
                        // del personaje (se gira arrastrando), nombre, modelo y
                        // acciones.
                        let aw = ui.available_width();
                        let cols = if aw >= 900.0 {
                            4
                        } else if aw >= 680.0 {
                            3
                        } else if aw >= 450.0 {
                            2
                        } else {
                            1
                        };
                        let gap = 12.0;
                        let card_w =
                            ((aw - gap * (cols - 1) as f32) / cols as f32).max(180.0);
                        let mut idx = 0;
                        while idx < skins.len() {
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for col in 0..cols {
                                    let j = idx + col;
                                    if j >= skins.len() {
                                        break;
                                    }
                                    let skin = &skins[j];
                                    let is_active = active.as_deref() == Some(skin.file.as_str());
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(card_w, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_width(card_w);
                                            egui::Frame::NONE
                                                .fill(GLASS)
                                                .stroke(egui::Stroke::new(
                                                    if is_active { 1.5_f32 } else { 1.0_f32 },
                                                    if is_active {
                                                        acento_a(170)
                                                    } else {
                                                        EDGE
                                                    },
                                                ))
                                                .corner_radius(16)
                                                .inner_margin(egui::Margin::symmetric(12, 12))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    let iw = ui.available_width();
                                                    // La vista previa se encoge en ventanas
                                                    // bajas para que los botones de la
                                                    // tarjeta no queden fuera de la pantalla.
                                                    let ph = ((h - 206.0).clamp(88.0, 178.0))
                                                        .min((iw * 0.82).round());
                                                    skin_preview(
                                                        ui,
                                                        &dir,
                                                        &skin.file,
                                                        skin.model,
                                                        iw,
                                                        ph,
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            disp(&skin.name, 14.5)
                                                                .color(TEXT),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&skin.name);
                                                    ui.add_space(3.0);
                                                    ui.horizontal(|ui| {
                                                        let model = match skin.model {
                                                            SkinModel::Classic => t.classic,
                                                            SkinModel::Slim => t.slim,
                                                        };
                                                        ui.label(
                                                            RichText::new(model)
                                                                .size(10.5)
                                                                .color(MUTED),
                                                        );
                                                        if is_active {
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    egui::Frame::NONE
                                                                        .fill(Color32::from_rgba_unmultiplied(
                                                                            120, 220, 160, 26,
                                                                        ))
                                                                        .stroke(egui::Stroke::new(
                                                                            1.0_f32,
                                                                            Color32::from_rgba_unmultiplied(
                                                                                120, 220, 160, 120,
                                                                            ),
                                                                        ))
                                                                        .corner_radius(9)
                                                                        .inner_margin(egui::Margin::symmetric(7, 2))
                                                                        .show(ui, |ui| {
                                                                            ui.label(
                                                                                RichText::new(
                                                                                    t.active,
                                                                                )
                                                                                .size(9.5)
                                                                                .strong()
                                                                                .color(GREEN),
                                                                            );
                                                                        });
                                                                },
                                                            );
                                                        }
                                                    });
                                                    ui.add_space(8.0);
                                                    let bw = ui.available_width();
                                                    let half =
                                                        ((bw - 6.0) / 2.0).max(60.0);
                                                    if is_active {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            if plain_button(
                                                                ui,
                                                                t.rename,
                                                                half,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                rename_file = Some((
                                                                    skin.file.clone(),
                                                                    skin.name.clone(),
                                                                ));
                                                            }
                                                            if plain_button(
                                                                ui,
                                                                t.delete,
                                                                half,
                                                                false,
                                                            )
                                                            .clicked()
                                                            {
                                                                delete_file =
                                                                    Some(skin.file.clone());
                                                            }
                                                        });
                                                    } else {
                                                        if plain_button(
                                                            ui,
                                                            t.use_skin,
                                                            bw,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            use_file =
                                                                Some(skin.file.clone());
                                                        }
                                                        ui.add_space(6.0);
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 6.0;
                                                            if plain_button(
                                                                ui,
                                                                t.rename,
                                                                half,
                                                                true,
                                                            )
                                                            .clicked()
                                                            {
                                                                rename_file = Some((
                                                                    skin.file.clone(),
                                                                    skin.name.clone(),
                                                                ));
                                                            }
                                                            if plain_button(
                                                                ui,
                                                                t.delete,
                                                                half,
                                                                false,
                                                            )
                                                            .clicked()
                                                            {
                                                                delete_file =
                                                                    Some(skin.file.clone());
                                                            }
                                                        });
                                                    }
                                                });
                                        },
                                    );
                                }
                            });
                            idx += cols;
                            if idx < skins.len() {
                                ui.add_space(gap);
                            }
                        }
                    });

                if let Some(file) = use_file {
                    match self.skins.set_active(&file) {
                        Ok(()) => {
                            let name = self.skins.active_name().unwrap_or_default().to_string();
                            self.skin_notice = Some(fill(t.active_now, "{name}", &name));
                            self.skin_err = None;
                        }
                        Err(e) => self.skin_err = Some(skin_error_text(&e, &t).to_string()),
                    }
                }
                if let Some(file) = delete_file {
                    match self.skins.delete(&file) {
                        Ok(()) => {
                            self.skin_notice = Some(t.deleted.to_string());
                            self.skin_err = None;
                        }
                        Err(e) => self.skin_err = Some(skin_error_text(&e, &t).to_string()),
                    }
                }
                if let Some((file, name)) = rename_file {
                    self.skin_rename = Some((file, name));
                }
            }
            self.skin_add_modal(ui.ctx());
            self.skin_rename_modal(ui.ctx());
        }

        /// Pestana Servidor: modo de juego (un jugador / crear / unirse),
        /// nombre, IP o host y puerto. Se guarda en config.txt, los servidores
        /// en servers.txt, y al pulsar Play el juego lo recibe sin que el
        /// jugador tenga que tocar variables de entorno.
        fn server_tab(&mut self, ui: &mut egui::Ui) {
            let t = server_texts(self.lang);
            ui.label(RichText::new(t.intro).size(12.5).color(SOFT));
            ui.add_space(10.0);
            self.server_section(ui);
        }

        /// Bloque de servidores (modo, IP, puerto y guardados): lo usan la
        /// pestana del evento y la seccion de la pagina Mundos.
        fn server_section(&mut self, ui: &mut egui::Ui) {
            let t = server_texts(self.lang);
            let mut cambio = false;
            let modes = [
                ("", t.solo, t.solo_hint),
                ("host", t.host, t.host_hint),
                ("join", t.join, t.join_hint),
            ];
            for (modo, label, hint) in modes {
                let selected = self.red_modo == modo;
                let w = ui.available_width();
                let resp = egui::Frame::NONE
                    .fill(if selected { seleccionado() } else { GLASS })
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if selected { acento_a(150) } else { EDGE },
                    ))
                    .corner_radius(RADIUS)
                    .inner_margin(egui::Margin::symmetric(18, 14))
                    .show(ui, |ui| {
                        ui.set_width((w - 36.0).max(120.0));
                        ui.horizontal(|ui| {
                            let r = ui.radio_value(&mut self.red_modo, modo.to_string(), "");
                            if r.changed() {
                                cambio = true;
                            }
                            ui.vertical(|ui| {
                                // Mismo contraste que las filas de Mundos:
                                // titulo claro y detalle legible también sin elegir.
                                ui.label(RichText::new(label).size(13.5).strong().color(TEXT));
                                ui.label(RichText::new(hint).size(10.5).color(SOFT));
                            });
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                // Toda la tarjeta es clicable, no solo el circulo.
                if resp.clicked() && self.red_modo != modo {
                    self.red_modo = modo.to_string();
                    cambio = true;
                }
                ui.add_space(8.0);
            }

            if self.red_modo == "host" {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(t.host_ip).size(10.0).color(MUTED).strong());
                    ui.add_space(4.0);
                    let addr = format!("{}:{}", self.ip_local, PUERTO_RED);
                    ui.label(RichText::new(&addr).size(15.0).strong().color(TEXT));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(t.host_note.replace("{addr}", &addr))
                            .size(10.5)
                            .color(MUTED),
                    );
                });
                ui.add_space(8.0);
            }

            if self.red_modo == "join" {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(t.ip_label).size(10.0).color(MUTED).strong());
                            ui.add_space(4.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.red_ip)
                                    .char_limit(64)
                                    .hint_text(t.ip_hint)
                                    .desired_width(300.0),
                            );
                            if resp.changed() {
                                cambio = true;
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(t.port_label).size(10.0).color(MUTED).strong());
                            ui.add_space(4.0);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.red_puerto)
                                    .char_limit(5)
                                    .hint_text(t.port_hint)
                                    .desired_width(70.0),
                            );
                            if resp.changed() {
                                cambio = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if plain_button(ui, t.save, 200.0, true).clicked() {
                            match parse_destino(&self.red_ip, &self.red_puerto) {
                                Ok(d) => {
                                    let nombre = d.direccion();
                                    self.servidores.retain(|s| {
                                        !(s.host.eq_ignore_ascii_case(&d.host)
                                            && s.puerto == d.puerto)
                                    });
                                    self.servidores.insert(
                                        0,
                                        ServidorGuardado {
                                            nombre,
                                            host: d.host.clone(),
                                            puerto: d.puerto,
                                        },
                                    );
                                    self.servidores.truncate(40);
                                    guardar_servers(&self.servidores);
                                    self.red_ip = d.host;
                                    self.red_puerto = d.puerto.to_string();
                                    self.srv_nombre.clear();
                                    self.srv_msg = Some((t.saved_ok.to_string(), false));
                                    cambio = true;
                                }
                                Err(e) => {
                                    let texto = if e == "puerto" {
                                        t.bad_port
                                    } else {
                                        t.bad_host
                                    };
                                    self.srv_msg = Some((texto.to_string(), true));
                                }
                            }
                        }
                    });
                    if let Some((msg, mal)) = &self.srv_msg {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(msg)
                                .size(10.5)
                                .color(if *mal { AMBER } else { MUTED }),
                        );
                    }
                });
                ui.add_space(10.0);

                ui.label(RichText::new(t.saved_title).size(10.0).color(MUTED).strong());
                ui.add_space(4.0);
                if self.servidores.is_empty() {
                    ui.label(RichText::new(t.saved_empty).size(11.0).color(MUTED));
                } else {
                    let mut usar: Option<usize> = None;
                    let mut borrar: Option<usize> = None;
                    for (i, srv) in self.servidores.iter().enumerate() {
                        card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&srv.nombre).size(12.5).strong().color(TEXT),
                                    );
                                    let addr = format!("{}:{}", srv.host, srv.puerto);
                                    ui.label(RichText::new(addr).size(10.5).color(MUTED));
                                });
                                if plain_button(ui, t.use_server, 90.0, true).clicked() {
                                    usar = Some(i);
                                }
                                if plain_button(ui, t.delete, 100.0, false).clicked() {
                                    borrar = Some(i);
                                }
                            });
                        });
                        ui.add_space(6.0);
                    }
                    if let Some(i) = usar {
                        if let Some(srv) = self.servidores.get(i) {
                            self.red_modo = "join".to_string();
                            self.red_ip = srv.host.clone();
                            self.red_puerto = srv.puerto.to_string();
                            self.srv_msg = None;
                            guardar_red(
                                &self.red_modo,
                                &self.red_ip,
                                &self.red_puerto,
                                &self.red_nombre,
                            );
                        }
                    }
                    if let Some(i) = borrar {
                        if i < self.servidores.len() {
                            self.servidores.remove(i);
                            guardar_servers(&self.servidores);
                        }
                    }
                }
                ui.add_space(8.0);
            }

            ui.label(RichText::new(t.note).size(10.5).color(MUTED));

            if cambio {
                guardar_red(&self.red_modo, &self.red_ip, &self.red_puerto, &self.red_nombre);
            }
        }

        fn skin_add_modal(&mut self, ctx: &egui::Context) {
            let Some(mut draft) = self.skin_add.clone() else { return };
            let t = skin_texts(self.lang);
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            let mut err: Option<String> = None;
            egui::Window::new(t.add)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.label(RichText::new(&draft.path.display().to_string()).size(10.5).color(MUTED));
                    ui.add_space(8.0);
                    ui.label(RichText::new(t.name_label).size(10.0).color(MUTED).strong());
                    ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(400.0));
                    ui.add_space(8.0);
                    ui.label(RichText::new(t.model_label).size(10.0).color(MUTED).strong());
                    ui.radio_value(&mut draft.model, SkinModel::Classic, t.classic);
                    ui.radio_value(&mut draft.model, SkinModel::Slim, t.slim);
                    if let Some(e) = &err {
                        ui.add_space(6.0);
                        ui.label(RichText::new(e).size(11.0).color(AMBER));
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if plain_button(ui, t.save, 110.0, true).clicked() {
                            save = true;
                        }
                        if plain_button(ui, t.cancel, 100.0, false).clicked() {
                            cancel = true;
                        }
                    });
                });
            if save {
                draft.name = clean_skin_name(&draft.name);
                if draft.name.is_empty() {
                    err = Some(t.bad_name.to_string());
                } else if self
                    .skins
                    .skins
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(&draft.name))
                {
                    err = Some(t.name_taken.to_string());
                } else {
                    match self.skins.add_from_file(&draft.path, draft.model) {
                        Ok(name) => {
                            let file = self
                                .skins
                                .skins
                                .iter()
                                .find(|s| s.name == name)
                                .map(|s| s.file.clone());
                            let shown = draft.name.clone();
                            if let Some(file) = file {
                                let _ = self.skins.rename(&file, &shown);
                            }
                            self.skin_notice = Some(fill(t.added, "{name}", &shown));
                            self.skin_err = None;
                            cancel = true;
                        }
                        Err(e) => err = Some(skin_error_text(&e, &t).to_string()),
                    }
                }
            }
            if cancel || !open {
                self.skin_add = None;
            } else {
                self.skin_add = Some(draft);
            }
            if let Some(e) = err {
                self.skin_err = Some(e);
            }
        }

        fn skin_rename_modal(&mut self, ctx: &egui::Context) {
            let Some((file, mut name)) = self.skin_rename.clone() else { return };
            let t = skin_texts(self.lang);
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            let mut err: Option<String> = None;
            egui::Window::new(t.rename)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.set_width(430.0);
                    ui.add(egui::TextEdit::singleline(&mut name).desired_width(400.0));
                    if let Some(e) = &err {
                        ui.add_space(6.0);
                        ui.label(RichText::new(e).size(11.0).color(AMBER));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if plain_button(ui, t.save, 110.0, true).clicked() {
                            save = true;
                        }
                        if plain_button(ui, t.cancel, 100.0, false).clicked() {
                            cancel = true;
                        }
                    });
                });
            if save {
                match self.skins.rename(&file, &name) {
                    Ok(()) => {
                        self.skin_notice = Some(format!("{}: {}", t.rename, name));
                        self.skin_err = None;
                        cancel = true;
                    }
                    Err(e) => err = Some(skin_error_text(&e, &t).to_string()),
                }
            }
            if cancel || !open {
                self.skin_rename = None;
            } else {
                self.skin_rename = Some((file, name));
            }
            if let Some(e) = err {
                self.skin_err = Some(e);
            }
        }

        fn shots_tab(&mut self, ui: &mut egui::Ui) {
            let u = ui_texts(self.lang);
            ui.label(RichText::new(u.shots_intro).size(12.5).color(SOFT));
            ui.add_space(12.0);
            if self.shots.is_empty() {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(u.shots_none).size(12.5).color(MUTED));
                });
                return;
            }
            let mut action: Option<ShotAction> = None;
            let tile = 238.0;
            let h = (ui.available_height() - 30.0).max(180.0);
            egui::ScrollArea::vertical()
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                        for (i, row) in self.shots.iter().enumerate() {
                            egui::Frame::NONE
                                .fill(GLASS)
                                .stroke(egui::Stroke::new(1.0_f32, EDGE))
                                .corner_radius(RADIUS)
                                .inner_margin(egui::Margin::symmetric(10, 10))
                                .show(ui, |ui| {
                                    // The wall lays its children out in a row;
                                    // each card stacks its own content.
                                    ui.vertical(|ui| {
                                        ui.set_width(tile);
                                        ui.set_max_width(tile);
                                        shot_thumb(ui, row, tile, tile * 0.5625);
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(&row.label)
                                                .size(12.0)
                                                .strong()
                                                .color(TEXT),
                                        );
                                        let when = row.when.map(fecha_txt).unwrap_or_default();
                                        ui.label(
                                            RichText::new(format!(
                                                "{} · {}",
                                                when,
                                                bytes_txt(row.size)
                                            ))
                                            .size(10.5)
                                            .color(MUTED),
                                        );
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            if plain_button(ui, u.shots_open, 96.0, true)
                                                .clicked()
                                            {
                                                action = Some(ShotAction::Open(i));
                                            }
                                            if plain_button(ui, u.folder, 116.0, true).clicked()
                                            {
                                                action = Some(ShotAction::Folder(i));
                                            }
                                        });
                                    });
                                });
                        }
                    });
                });
            match action {
                Some(ShotAction::Open(i)) => {
                    if let Some(row) = self.shots.get(i) {
                        open_with_system(&row.path);
                    }
                }
                Some(ShotAction::Folder(i)) => {
                    if let Some(row) = self.shots.get(i) {
                        let dir = row.path.parent().map(Path::to_path_buf);
                        if let Some(dir) = dir {
                            reveal_dir(&dir);
                        }
                    }
                }
                None => {}
            }
        }

        fn update_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
            let u = ui_texts(self.lang);
            let Some(upd) = self.upd.clone() else { return };
            egui::Frame::NONE
                .fill(acento_a(26))
                .stroke(egui::Stroke::new(1.0_f32, acento_a(90)))
                .corner_radius(16)
                .inner_margin(egui::Margin::symmetric(18, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(err) = &self.dl_err {
                        ui.label(RichText::new(err).size(12.5).color(AMBER));
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(fill(&u.update_available, "{version}", &upd.version))
                                .size(14.0)
                                .strong()
                                .color(BLUE),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.dl_done.is_some() {
                                ui.label(RichText::new(u.update_ready).size(12.0).color(GREEN));
                            } else if self.dl_rx.is_some() {
                                let done = self.progress.load(Ordering::Relaxed);
                                let total = if self.total > 0 { self.total } else { 1 };
                                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                                let pct = (frac * 100.0).round() as u32;
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .desired_width(240.0)
                                        .text(
                                            RichText::new(
                                                fill(&u.update_downloading, "{pct}", &pct.to_string()),
                                            )
                                            .size(11.5),
                                        ),
                                );
                            } else {
                                let go = egui::Button::new(
                                    RichText::new(fill(&u.update_now, "{version}", &upd.version))
                                        .size(13.0)
                                        .color(Color32::from_rgb(10, 18, 28)),
                                )
                                .fill(BLUE)
                                .corner_radius(8);
                                if ui.add(go).clicked() {
                                    self.start_update();
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(u.update_page).size(11.5).color(SOFT),
                                        )
                                        .fill(Color32::TRANSPARENT),
                                    )
                                    .clicked()
                                {
                                    open_in_browser(&upd.url);
                                }
                            }
                        });
                    });
                });

            // Once the installer is on disk, launch it and step aside so it can
            // replace the executables.
            if self.dl_done.is_some() && !self.starting_setup {
                self.starting_setup = true;
                if let Some(p) = self.dl_done.clone() {
                    self.guarda_ventana(ctx);
                    let _ = std::process::Command::new(p).spawn();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    impl eframe::App for Window {
        /// The window is black from its very first frame, so not a pixel of the
        /// launcher can flash before the opening curtain is painted.
        fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
            [0.0, 0.0, 0.0, 1.0]
        }

        /// Arnes: pulsa un punto en el segundo pedido. Las tres partes del
        /// clic van en cuadros seguidos, como un raton de verdad. Se inyectan
        /// antes del cuadro porque egui calcula el puntero al empezarlo.
        fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
            if !self.revealed {
                return;
            }
            let e = self.t0.elapsed().as_secs_f32();
            let mut algo = false;
            if let Some((t, p)) = self.clics.get(self.clic_i).copied() {
                if e >= t {
                    match self.clic_paso {
                        0 => {
                            raw.events.push(egui::Event::PointerMoved(p));
                            self.clic_paso = 1;
                        }
                        1 => {
                            raw.events.push(egui::Event::PointerButton {
                                pos: p,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            });
                            self.clic_paso = 2;
                        }
                        _ => {
                            raw.events.push(egui::Event::PointerButton {
                                pos: p,
                                button: egui::PointerButton::Primary,
                                pressed: false,
                                modifiers: egui::Modifiers::NONE,
                            });
                            self.clic_paso = 0;
                            self.clic_i += 1;
                            println!("CLIC {t:.2} en {p:?}");
                        }
                    }
                    algo = true;
                }
            }
            if let Some((t, p, dy)) = self.rueda.get(self.rueda_i).copied() {
                if e >= t {
                    if self.rueda_paso == 0 {
                        raw.events.push(egui::Event::PointerMoved(p));
                        self.rueda_paso = 1;
                    } else {
                        raw.events.push(egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, dy),
                            modifiers: egui::Modifiers::NONE,
                        });
                        self.rueda_paso = 0;
                        self.rueda_i += 1;
                        println!("RUEDA {t:.2} en {p:?} dy={dy}");
                    }
                    algo = true;
                }
            }
            if algo {
                ctx.request_repaint();
            }
        }

        fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
            ctx.set_visuals(egui::Visuals::dark());
            if !self.started_log {
                self.started_log = true;
                log_info(
                    "launcher",
                    &format!("Rustium {VERSION} iniciado · idioma {}", self.lang.code()),
                );
            }
            // Hidden until the size and the position are inside the monitor.
            self.limita_ventana(ctx);
            if ctx.input(|i| i.viewport().close_requested()) {
                self.guarda_ventana(ctx);
            }
            // The window is created hidden while fonts and the GPU wake up. The
            // intro clock starts with the first paint, not with construction, so
            // the fall is never half over before the window is on screen.
            if !self.revealed {
                self.t0 = std::time::Instant::now();
            }
            // Debug hook: start the measurement as soon as the window opens.
            if std::env::var("RUSTIUM_BENCH").is_ok()
                && self.bench.is_none()
                && self.bench_fps.is_none()
            {
                self.start_bench();
            }
            self.pump();
            self.procesar_rustium(ctx);
            // Ease the view in after a tab change instead of snapping.
            let dt = ctx.input(|i| i.stable_dt).min(0.1);
            if self.shown_tab != self.tab {
                self.shown_tab = self.tab;
                self.fade = 0.0;
            }
            if self.fade < 1.0 {
                self.fade = (self.fade + dt / 0.20).min(1.0);
                ctx.request_repaint();
            }
            let sel_id = self
                .instances
                .get(self.sel)
                .map(|i| i.id.clone())
                .unwrap_or_default();
            if self.hero_key != sel_id {
                self.hero_key = sel_id;
                self.hero_fade = 0.0;
            }
            if self.hero_fade < 1.0 {
                self.hero_fade = (self.hero_fade + dt / 0.24).min(1.0);
                ctx.request_repaint();
            }
            if self.busy
                || self.profile_rx.is_some()
                || self.upd_rx.is_some()
                || self.dl_rx.is_some()
                || self.jar_dl.is_some()
                || self.online_rx.is_some()
                || self.bench.is_some()
            {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
            // The count refreshes every minute: wake the window when the next
            // poll is due, or an idle launcher would wait for the next click.
            let due = 60u64.saturating_sub(self.online_t.elapsed().as_secs());
            ctx.request_repaint_after(std::time::Duration::from_secs(due.max(1)));
            let t = texts(self.lang);
            let u = ui_texts(self.lang);
            let (_, _, l_perf, more_news) = extra_texts(self.lang);
            // The texture status follows the build picked in the rail. Only
            // rd-132211 takes a hand-picked atlas; the legacy builds read their
            // own terrain.png from their jar.
            let slot = GameVersion::ALL
                .iter()
                .position(|v| *v == self.opts.game)
                .unwrap_or(0);
            let have = if self.opts.game == GameVersion::Rd132211 {
                self.det.path.is_some()
            } else {
                self.version_ready.get(slot).copied().unwrap_or(false)
            };
            let detected = self.det.origin == "detected";
            let tab = self.tab;

            // Credit, networks and the Mojang notice live at the foot of the
            // window, out of the way of the title and the play button.
            egui::TopBottomPanel::bottom("footer")
                .exact_height(84.0)
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(RAIL)
                        .inner_margin(egui::Margin { left: 30, right: 30, top: 8, bottom: 8 }),
                )
                .show(ctx, |ui| {
                    // Centred vertically against the icon row instead of hanging
                    // from its top edge.
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 40.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = GAP_S;
                            if social_icon(ui, Social::YouTube).clicked() {
                                open_in_browser("https://www.youtube.com/@eldandimc");
                            }
                            if social_icon(ui, Social::Discord).clicked() {
                                open_in_browser("https://discord.gg/HP2GPrcEXD");
                            }
                            if social_icon(ui, Social::Patreon).clicked() {
                                open_in_browser("https://www.patreon.com/c/dandimc");
                            }
                            ui.add_space(GAP_M);
                            ui.label(
                                RichText::new(creator_label(self.lang))
                                    .size(12.5)
                                    .color(SOFT),
                            );
                            // El aviso legal y la version cierran la fila por
                            // la derecha, donde el launcher deja la firma.
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                disp(t.legal_title, 12.0).color(MUTED),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.show = if self.show == Some(Panel::Legal) {
                                            None
                                        } else {
                                            Some(Panel::Legal)
                                        };
                                    }
                                },
                            );
                        },
                    );
                    ui.add_space(GAP_XS);
                    ui.add(
                        egui::Label::new(
                            RichText::new(t.legal_footer).size(10.0).color(MUTED),
                        )
                        .wrap(),
                    );
                });

            // La barra de accion va encima del pie legal: selectores a la
            // izquierda y el Play grande a la derecha.
            egui::TopBottomPanel::bottom("actions")
                .exact_height(ACTION_H)
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(RAIL)
                        .inner_margin(egui::Margin { left: 30, right: 30, top: 10, bottom: 10 }),
                )
                .show(ctx, |ui| {
                    let top = ui.max_rect();
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            top.min,
                            egui::vec2(top.width(), 1.0),
                        ),
                        0.0,
                        EDGE,
                    );
                    self.action_bar(ui);
                });

            egui::TopBottomPanel::top("topbar")
                .exact_height(TOP_H)
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(RAIL)
                        .inner_margin(egui::Margin { left: 30, right: 30, top: 8, bottom: 8 }),
                )
                .show(ctx, |ui| self.top_bar(ui));

            // El rail estrecho de la izquierda, debajo de la cabecera.
            egui::SidePanel::left("rail")
                .exact_width(RAIL_W)
                .resizable(false)
                .frame(
                    egui::Frame::NONE
                        .fill(RAIL)
                        .inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 12 }),
                )
                .show(ctx, |ui| self.rail(ui));

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    backdrop(ui);
                    ui.multiply_opacity(0.12 + 0.88 * self.fade);
                    if self.show_importar {
                        self.importar_page(ui);
                        return;
                    }
                    if self.show_instances {
                        self.instances_page(ui);
                        return;
                    }
                    if self.show_new {
                        self.new_instance_page(ui);
                        return;
                    }
                    egui::Frame::NONE
                        .inner_margin(egui::Margin { left: 30, right: 30, top: 22, bottom: 16 })
                        .show(ui, |ui| {
                            ui.add_space((1.0 - smooth_step(self.fade)) * 9.0);
                            // The page heading, as the launcher draws it: the
                            // section in the display face, with the players
                            // online on the right. Navigation lives in the top
                            // bar, so the page only carries its content.
                            let heading = match tab {
                                Tab::Home => t.play.to_string(),
                                Tab::News => u.tab_news.to_string(),
                                Tab::Worlds => u.worlds_title.to_string(),
                                Tab::Shots => u.shots_title.to_string(),
                                Tab::Skins => skin_texts(self.lang).title.to_string(),
                                Tab::Server => server_texts(self.lang).title.to_string(),
                                Tab::Logs => log_texts(self.lang).title.to_string(),
                                Tab::Settings => settings_texts(self.lang).title.to_string(),
                            };
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        disp(heading.clone(), 34.0)
                                            .color(Color32::from_rgb(250, 244, 250)),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&heading);
                                if let Some(n) = self.online.filter(|n| *n > 0) {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let t = ui.input(|i| i.time) as f32;
                                            let pulso = ((t * 2.4).sin() * 0.5 + 0.5) as f32;
                                            let verde = Color32::from_rgb(88, 230, 152);
                                            egui::Frame::NONE
                                                .fill(Color32::from_rgba_unmultiplied(88, 230, 152, 22))
                                                .stroke(egui::Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgba_unmultiplied(88, 230, 152, 110),
                                                ))
                                                .corner_radius(18)
                                                .inner_margin(egui::Margin::symmetric(12, 6))
                                                .show(ui, |ui| {
                                                    ui.spacing_mut().item_spacing.x = 7.0;
                                                    // La pildora se dibuja de derecha a
                                                    // izquierda: texto, numero y punto.
                                                    let full = fill(
                                                        if n == 1 {
                                                            u.online_players_one
                                                        } else {
                                                            u.online_players_many
                                                        },
                                                        "{n}",
                                                        &n.to_string(),
                                                    );
                                                    let texto = full
                                                        .replacen(&n.to_string(), "", 1)
                                                        .trim()
                                                        .to_string();
                                                    ui.label(
                                                        RichText::new(texto)
                                                            .size(12.5)
                                                            .strong()
                                                            .color(Color32::from_rgb(
                                                                232, 248, 238,
                                                            )),
                                                    );
                                                    ui.label(
                                                        RichText::new(n.to_string())
                                                            .size(15.0)
                                                            .strong()
                                                            .color(verde),
                                                    );
                                                    let (rect, _) = ui.allocate_exact_size(
                                                        egui::vec2(14.0, 14.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    let c = rect.center();
                                                    ui.painter().circle_filled(
                                                        c,
                                                        4.0 + 3.0 * pulso,
                                                        Color32::from_rgba_unmultiplied(
                                                            88,
                                                            230,
                                                            152,
                                                            (90.0 * (1.0 - pulso)) as u8,
                                                        ),
                                                    );
                                                    ui.painter().circle_filled(c, 3.8, verde);
                                                });
                                            ui.ctx().request_repaint_after(
                                                std::time::Duration::from_millis(40),
                                            );
                                        },
                                    );
                                }
                            });
                            ui.add_space(GAP_M);
                            ui.add_space(10.0);

                            self.update_banner(ui, ctx);

                            if tab == Tab::Home {
                                let home_h = (ui.available_height() - 4.0).max(160.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("home_scroll")
                                    .max_height(home_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let content_w = ui.available_width();
                                        let (h_name, h_game) = self
                                            .instances
                                            .get(self.sel)
                                            .map(|i| {
                                                (
                                                    instance_title(
                                                        self.lang,
                                                        &i.name,
                                                        i.game,
                                                    ),
                                                    i.game,
                                                )
                                            })
                                            .unwrap_or_else(|| {
                                                ("Rustium".to_string(), self.opts.game)
                                            });
                                        let world_p = self.game_dir.join("level.dat");
                                        let has_world = world_p.is_file();
                                        let world_txt = match std::fs::metadata(&world_p) {
                                            Ok(m) => match m.modified().ok() {
                                                Some(d) => format!(
                                                    "{} · {}",
                                                    bytes_txt(m.len()),
                                                    fecha_txt(d)
                                                ),
                                                None => bytes_txt(m.len()),
                                            },
                                            Err(_) => u.world_none.to_string(),
                                        };

                                        // Hero ancho, estilo Minecraft Launcher: una
                                        // sola imagen de la ultima version de Rustium
                                        // (no una portada por build), con la ficha,
                                        // el Play y Novedades encima.
                                        // Hueco reservado para la fila de
                                        // tarjetas: el hero se encoge para que
                                        // las tres se vean enteras sin rodar.
                                        let hero_h = (home_h - 190.0).clamp(190.0, 440.0);
                                        // Hero a sangre, estilo Minecraft Launcher:
                                        // una captura real de la era Classic (0.0.17a,
                                        // arboles, hierba y agua) llena todo el rect y el
                                        // texto va encima, sobre un degradado a la izquierda.
                                        let hero_art = art_bytes(Art::News017a);
                                        // El hero y la fila de tarjetas miden
                                        // exactamente lo mismo.
                                        let card_w = ((content_w - 2.0 * GAP_M) / 3.0)
                                            .floor()
                                            .max(210.0);
                                        let hero_w = card_w * 3.0 + 2.0 * GAP_M;
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(hero_w, hero_h),
                                            egui::Sense::hover(),
                                        );
                                        {
                                            let p = ui.painter().with_clip_rect(rect);
                                            p.rect_filled(
                                                rect,
                                                16.0,
                                                Color32::from_rgb(26, 15, 30),
                                            );
                                            if let Some((hn, hb)) = hero_art {
                                                let tex = news_shot(ui.ctx(), hn, hb);
                                                let s = tex.size_vec2();
                                                if s.x > 0.0 && s.y > 0.0 {
                                                    let e = (rect.width() / s.x)
                                                        .max(rect.height() / s.y);
                                                    let sw = s.x * e;
                                                    let sh = s.y * e;
                                                    let uv = egui::Rect::from_center_size(
                                                        egui::pos2(0.5, 0.5),
                                                        egui::vec2(
                                                            (rect.width() / sw).min(1.0),
                                                            (rect.height() / sh).min(1.0),
                                                        ),
                                                    );
                                                    p.image(
                                                        tex.id(),
                                                        rect,
                                                        uv,
                                                        Color32::WHITE,
                                                    );
                                                }
                                            }
                                            // Degradado oscuro a la izquierda para
                                            // leer el texto sin tapar la imagen.
                                            let tint = |a: f32| {
                                                Color32::from_rgba_premultiplied(
                                                    (10.0 * a) as u8,
                                                    (6.0 * a) as u8,
                                                    (14.0 * a) as u8,
                                                    (a * 255.0) as u8,
                                                )
                                            };
                                            let stops = [
                                                (0.0_f32, 0.95_f32),
                                                (0.42, 0.84),
                                                (0.74, 0.0),
                                            ];
                                            let mut mesh = egui::Mesh::default();
                                            for (t, a) in stops {
                                                let x = rect.left()
                                                    + rect.width() * t;
                                                mesh.colored_vertex(
                                                    egui::pos2(x, rect.top()),
                                                    tint(a),
                                                );
                                                mesh.colored_vertex(
                                                    egui::pos2(x, rect.bottom()),
                                                    tint(a),
                                                );
                                            }
                                            for i in 0..(stops.len() - 1) {
                                                let b = (i * 2) as u32;
                                                mesh.add_triangle(b, b + 2, b + 1);
                                                mesh.add_triangle(
                                                    b + 1,
                                                    b + 2,
                                                    b + 3,
                                                );
                                            }
                                            p.add(egui::Shape::mesh(mesh));
                                            p.rect_stroke(
                                                rect,
                                                16.0,
                                                egui::Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgba_unmultiplied(
                                                        255, 255, 255, 34,
                                                    ),
                                                ),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let mut jugar = false;
                                        let mut ir_novedades = false;
                                        let mut ir_ajustes = false;
                                        let mut ir_how = false;
                                        let txt_w = (content_w * 0.56)
                                            .clamp(260.0, (content_w - 56.0).max(220.0));
                                        let txt_rect = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rect.left() + 28.0,
                                                rect.top() + 20.0,
                                            ),
                                            egui::vec2(txt_w, hero_h - 34.0),
                                        );
                                        ui.scope_builder(
                                            egui::UiBuilder::new()
                                                .max_rect(txt_rect)
                                                .layout(egui::Layout::top_down(
                                                    egui::Align::Min,
                                                )),
                                            |ui| {
                                                ui.set_width(txt_w);
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Rustium v{VERSION}"
                                                    ))
                                                    .size(11.0)
                                                    .strong()
                                                    .color(acento()),
                                                );
                                                ui.add_space(6.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        disp(&h_name, 32.0)
                                                            .color(TEXT),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&h_name);
                                                ui.add_space(4.0);
                                                let estado = if has_world {
                                                    world_txt.clone()
                                                } else {
                                                    u.world_none.to_string()
                                                };
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{} · {}",
                                                        h_game.id(),
                                                        estado
                                                    ))
                                                    .size(12.0)
                                                    .color(SOFT),
                                                );
                                                ui.add_space(16.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut()
                                                        .item_spacing
                                                        .x = 12.0;
                                                    if hero_button(
                                                        ui,
                                                        t.play,
                                                        190.0,
                                                        46.0,
                                                        !self.busy,
                                                    )
                                                    .clicked()
                                                    {
                                                        jugar = true;
                                                    }
                                                    if plain_button(
                                                        ui,
                                                        u.tab_news,
                                                        120.0,
                                                        true,
                                                    )
                                                    .clicked()
                                                    {
                                                        ir_novedades = true;
                                                    }
                                                });
                                                ui.add_space(10.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut()
                                                        .item_spacing
                                                        .x = 16.0;
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                disp(t.how, 13.0)
                                                                    .color(acento()),
                                                            )
                                                            .frame(false),
                                                        )
                                                        .clicked()
                                                    {
                                                        ir_how = true;
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                disp(
                                                                    u.tab_settings,
                                                                    13.0,
                                                                )
                                                                .color(MUTED),
                                                            )
                                                            .frame(false),
                                                        )
                                                        .clicked()
                                                    {
                                                        ir_ajustes = true;
                                                    }
                                                });
                                            },
                                        );
                                        // `scope_builder` deja el cursor al
                                        // final del texto (arriba del todo): lo
                                        // devolvemos al borde de abajo del hero
                                        // para que las tarjetas no lo pisen.
                                        let _ = ui.allocate_rect(rect, egui::Sense::hover());
                                        if jugar {
                                            self.play();
                                        }
                                        if ir_novedades {
                                            self.go_tab(Tab::News);
                                        }
                                        if ir_ajustes {
                                            self.go_tab(Tab::Settings);
                                        }
                                        if ir_how {
                                            self.show = Some(Panel::How);
                                        }

                                        ui.add_space(10.0);
                                        // Tres tarjetas que llenan el ancho: mundo
                                        // actual, ultima novedad y accesos.
                                        let rel = self.releases.first().cloned();
                                        let local_head = self.local_news.first().cloned();
                                        let mut abrir_carpeta = false;
                                        let mut ir_logs = false;
                                        let mut ir_importar = false;
                                        let mut ir_settings2 = false;
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = GAP_M;
                                            panel_solid(
                                                ui,
                                                card_w,
                                                egui::vec2(18.0, 14.0),
                                                |ui| {
                                                    ui.set_min_height(96.0);
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            disp(
                                                                u.tab_worlds
                                                                    .to_uppercase(),
                                                                10.5,
                                                            )
                                                            .color(MUTED),
                                                        );
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                if ui
                                                                    .add(
                                                                        egui::Button::new(
                                                                            disp(
                                                                                u.folder,
                                                                                12.0,
                                                                            )
                                                                            .color(MUTED),
                                                                        )
                                                                        .frame(false),
                                                                    )
                                                                    .clicked()
                                                                {
                                                                    abrir_carpeta =
                                                                        true;
                                                                }
                                                            },
                                                        );
                                                    });
                                                    ui.add_space(8.0);
                                                    ui.label(
                                                        RichText::new(&world_txt)
                                                            .size(13.0)
                                                            .color(if has_world {
                                                                TEXT
                                                            } else {
                                                                MUTED
                                                            }),
                                                    );
                                                    ui.add_space(4.0);
                                                    let dir = self
                                                        .game_dir
                                                        .display()
                                                        .to_string();
                                                    ui.add(
                                                        egui::Label::new(
                                                            disp(&dir, 9.5)
                                                                .color(MUTED),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(&dir);
                                                },
                                            );
                                            panel_solid(
                                                ui,
                                                card_w,
                                                egui::vec2(18.0, 14.0),
                                                |ui| {
                                                    ui.set_min_height(96.0);
                                                    ui.label(
                                                        disp(
                                                            u.tab_news
                                                                .to_uppercase(),
                                                            10.5,
                                                        )
                                                        .color(MUTED),
                                                    );
                                                    ui.add_space(8.0);
                                                    if let Some(r) = &rel {
                                                        ui.label(
                                                            RichText::new(&r.title)
                                                                .size(14.0)
                                                                .strong()
                                                                .color(TEXT),
                                                        );
                                                        ui.add_space(3.0);
                                                        ui.label(
                                                            RichText::new(
                                                                cortar_palabra(
                                                                    &r.short,
                                                                    300,
                                                                ),
                                                            )
                                                            .size(11.5)
                                                            .color(SOFT),
                                                        );
                                                    } else if let Some(l) =
                                                        &local_head
                                                    {
                                                        ui.label(
                                                            RichText::new(&l.1)
                                                                .size(14.0)
                                                                .strong()
                                                                .color(TEXT),
                                                        );
                                                        ui.add_space(3.0);
                                                        ui.label(
                                                            RichText::new(
                                                                cortar_palabra(
                                                                    &l.3, 300,
                                                                ),
                                                            )
                                                            .size(11.5)
                                                            .color(SOFT),
                                                        );
                                                    } else {
                                                        ui.label(
                                                            RichText::new(
                                                                t.tagline,
                                                            )
                                                            .size(12.0)
                                                            .color(SOFT),
                                                        );
                                                    }
                                                },
                                            );
                                            panel_solid(
                                                ui,
                                                card_w,
                                                egui::vec2(18.0, 14.0),
                                                |ui| {
                                                    ui.set_min_height(96.0);
                                                    ui.label(
                                                        disp(
                                                            u.shortcuts,
                                                            10.5,
                                                        )
                                                        .color(MUTED),
                                                    );
                                                    ui.add_space(8.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut()
                                                            .item_spacing
                                                            .x = 6.0;
                                                        ui.spacing_mut()
                                                            .item_spacing
                                                            .y = 6.0;
                                                        if plain_button(
                                                            ui,
                                                            u.tab_settings,
                                                            74.0,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            ir_settings2 =
                                                                true;
                                                        }
                                                        if plain_button(
                                                            ui,
                                                            u.tab_logs,
                                                            74.0,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            ir_logs = true;
                                                        }
                                                        if plain_button(
                                                            ui,
                                                            importar_texts(
                                                                self.lang,
                                                            )
                                                            .title,
                                                            110.0,
                                                            true,
                                                        )
                                                        .clicked()
                                                        {
                                                            ir_importar = true;
                                                        }
                                                    });
                                                },
                                            );
                                        });
                                        if abrir_carpeta {
                                            reveal_world_dir(&self.game_dir);
                                        }
                                        if ir_logs {
                                            self.go_tab(Tab::Logs);
                                        }
                                        if ir_settings2 {
                                            self.go_tab(Tab::Settings);
                                        }
                                        if ir_importar {
                                            self.show_instances = false;
                                            self.show_new = false;
                                            self.show_instance = false;
                                            self.profile_menu = false;
                                            self.show_importar = true;
                                        }
                                    });
                            } else if tab == Tab::News {
                                // The cards grow when opened, so the list scrolls
                                // instead of pushing the footer off the window.
                                // La lista llega hasta la barra de Perfil: sin hueco
                                // muerto debajo, para que la primera fila se vea
                                // entera cuando cabe.
                                let h = (ui.available_height() - 2.0).max(140.0);
                                let mut go_tab = None;
                                // Arnes: `RUSTIUM_NEWS_SCROLL=<px>` abre la lista ya
                                // desplazada para las capturas de las ultimas tarjetas.
                                let mut news_scroll = egui::ScrollArea::vertical();
                                if let Some(y) = std::env::var("RUSTIUM_NEWS_SCROLL")
                                    .ok()
                                    .and_then(|v| v.parse::<f32>().ok())
                                {
                                    news_scroll = news_scroll.vertical_scroll_offset(y);
                                }
                                news_scroll
                                    .max_height(h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.add_space(2.0);
                                        // La pagina sale de las releases de
                                        // GitHub. El historial local es solo
                                        // el respaldo cuando no hay red.
                                        // (sort date, kind, title, date, summary, body, version tag, art)
                                        let mut cards: Vec<(u32, NewsKind, String, String, String, String, String, Option<Tab>, Option<Art>)> =
                                            Vec::new();
                                        if self.releases.is_empty() {
                                            cards = vec![
                                                (
                                                    date_key(u.n2_date),
                                                    NewsKind::Story,
                                                    u.n2_title.to_string(),
                                                    u.n2_date.to_string(),
                                                    u.n2_short.to_string(),
                                                    u.n2_body.to_string(),
                                                    "rd-132211".to_string(),
                                                    None,
                                                    Some(Art::First),
                                                ),
                                                (
                                                    date_key(u.n1_date),
                                                    NewsKind::Story,
                                                    u.n1_title.to_string(),
                                                    u.n1_date.to_string(),
                                                    u.n1_short.to_string(),
                                                    u.n1_body.to_string(),
                                                    "v0.1.0".to_string(),
                                                    None,
                                                    Some(Art::Launcher),
                                                ),
                                            ];
                                        }
                                        for (lang, title, date, short, body, version, art) in &self.local_news {
                                            if !self.releases.is_empty() || lang != self.lang.code() {
                                                continue;
                                            }
                                            cards.push((
                                                date_key(date),
                                                NewsKind::Story,
                                                title.clone(),
                                                date.clone(),
                                                short.clone(),
                                                body.clone(),
                                                version.clone(),
                                                None,
                                                Some(match *art {
                                                    1 => Art::Bush,
                                                    2 => Art::Zombies,
                                                    3 => Art::Upright,
                                                    4 => Art::First,
                                                    5 => Art::ClassicHit,
                                                    6 => Art::ClassicBuild,
                                                    7 => Art::Walk,
                                                    _ => Art::World,
                                                }),
                                            ));
                                        }
                                        // The build and type each version card talks about.
                                        let tags = [
                                            "Rustium 0.2.1",
                                            "Rustium 0.2.2",
                                            "rd-132211 … rd-161348",
                                            "rd-20090515 · rd-161348",
                                            "rd-132328",
                                            "rd-132328 · rd-20090515 · rd-160052 · rd-161348",
                                            "rd-131655 · Cave game tech test",
                                            "Rustium 0.1.15",
                                            "Rustium 0.1.16",
                                            "Rustium 0.2",
                                            "Rustium 0.2",
                                            "c0.0.3a",
                                            "mc-161607 … mc-161648",
                                            "c0.0.12a",
                                            "Rustium 0.3.2",
                                        ];
                                        let kinds = [
                                            NewsKind::Launcher,
                                            NewsKind::Play,
                                            NewsKind::Play,
                                            NewsKind::Fix,
                                            NewsKind::Fix,
                                            NewsKind::Fix,
                                            NewsKind::Story,
                                            NewsKind::Play,
                                            NewsKind::Fix,
                                            NewsKind::Launcher,
                                            NewsKind::Fix,
                                            NewsKind::Play,
                                            NewsKind::Play,
                                            NewsKind::Play,
                                            NewsKind::Play,
                                        ];
                                        let actions = [
                                            None,
                                            Some(Tab::Shots),
                                            Some(Tab::Home),
                                            None,
                                            None,
                                            None,
                                            Some(Tab::Home),
                                            Some(Tab::Worlds),
                                            None,
                                            None,
                                            None,
                                            Some(Tab::Home),
                                            Some(Tab::Home),
                                            Some(Tab::Home),
                                            Some(Tab::Home),
                                        ];
                                        // Novedades reales: las releases de GitHub, cada
                                        // una con su propia captura para no repetir imagen.
                                        for (idx, r) in self.releases.iter().enumerate() {
                                            cards.push((
                                                date_key(&r.date),
                                                NewsKind::Launcher,
                                                r.title.clone(),
                                                r.date.clone(),
                                                r.short.clone(),
                                                r.body.clone(),
                                                r.tag.clone(),
                                                None,
                                                if portadas_noticias::portada(&r.tag).is_some() {
                                                    None
                                                } else {
                                                    Some(art_release(idx))
                                                },
                                            ));
                                        }
                                        for (i, item) in version_news(self.lang).iter().enumerate() {
                                            if !self.releases.is_empty() {
                                                continue;
                                            }
                                            cards.push((
                                                date_key(item.1),
                                                kinds.get(i).copied().unwrap_or(NewsKind::Play),
                                                item.0.to_string(),
                                                item.1.to_string(),
                                                item.2.to_string(),
                                                item.3.to_string(),
                                                tags.get(i).copied().unwrap_or("").to_string(),
                                                actions.get(i).copied().flatten(),
                                                match i {
                                                    0 => Some(Art::Counter),
                                                    1 => Some(Art::Toast),
                                                    2 => Some(Art::First),
                                                    3 => Some(Art::Bush),
                                                    4 => Some(Art::Zombies),
                                                    5 => Some(Art::Zombies),
                                                    6 => Some(Art::Cave),
                                                    7 => Some(Art::Worlds),
                                                    8 => Some(Art::ClassicBuild),
                                                    9 => Some(Art::LauncherShot),
                                                    10 => Some(Art::Walk),
                                                    11 => Some(Art::Classic003a),
                                                    12 => Some(Art::Alpha),
                                                    13 => Some(Art::World),
                                                    _ => Some(Art::Inobtenibles),
                                                },
                                            ));
                                        }
                                        // Las tandas 0.3.3-0.3.8 no estaban en el
                                        // historial del launcher. Se añaden aparte
                                        // para no tocar los índices de las 15
                                        // tarjetas anteriores.
                                        let recent_tags = [
                                            "Rustium 0.3.15 · MOBS",
                                            "Rustium 0.3.15 · 0.24",
                                            "Rustium 0.3.14 · FIDELIDAD",
                                            "Rustium 0.3.13 · HUD",
                                            "Rustium 0.3.12 · SURVIVAL",
                                            "Rustium 0.3.12 · SURVIVAL",
                                            "Rustium 0.3.12 · HUD",
                                            "Rustium 0.3.8 · BETA",
                                            "Rustium 0.3.7 · BETA",
                                            "Rustium 0.3.6 · BETA",
                                            "Rustium 0.3.5 · BETA",
                                            "Rustium 0.3.4 · BETA",
                                            "Rustium 0.3.3 · BETA",
                                        ];
                                        for (i, item) in recent_version_news(self.lang).iter().enumerate() {
                                            if !self.releases.is_empty() {
                                                continue;
                                            }
                                            cards.push((
                                                date_key(item.1),
                                                NewsKind::Play,
                                                item.0.to_string(),
                                                item.1.to_string(),
                                                item.2.to_string(),
                                                item.3.to_string(),
                                                recent_tags.get(i).copied().unwrap_or("").to_string(),
                                                Some(Tab::Home),
                                                Some(match i {
                                                    0 => Art::NewsMobs025,
                                                    1 => Art::NewsMobs024,
                                                    2 => Art::LauncherShot,
                                                    3 => Art::NewsClassicTitles,
                                                    4 => Art::News025Hud,
                                                    5 => Art::NewsFlowers,
                                                    6 => Art::NewsTitles,
                                                    7 => Art::News025,
                                                    8 => Art::News023a,
                                                    9 => Art::News020a,
                                                    10 => Art::News017a,
                                                    11 => Art::News015a,
                                                    _ => Art::News014a,
                                                }),
                                            ));
                                        }
                                        // Newest first, whatever order they were added in.
                                        cards.sort_by(|a, b| b.0.cmp(&a.0));
                                        // Ninguna tarjeta repite la imagen de otra: si
                                        // el respaldo local trae un arte repetido, se
                                        // cambia por una captura que aun no salga.
                                        let mut usados: Vec<Art> = Vec::new();
                                        for c in cards.iter_mut() {
                                            if let Some(art) = c.8 {
                                                if usados.contains(&art) {
                                                    if let Some(libre) = ART_UNICAS
                                                        .iter()
                                                        .copied()
                                                        .find(|a| !usados.contains(a))
                                                    {
                                                        c.8 = Some(libre);
                                                    }
                                                }
                                                if let Some(art) = c.8 {
                                                    usados.push(art);
                                                }
                                            }
                                        }
                                        if self.news_open.len() != cards.len() {
                                            self.news_open.resize(cards.len(), false);
                                        }
                                        let mut open_flags = std::mem::take(&mut self.news_open);
                                        // Tarjetas verticales tipo tienda: 4 columnas en
                                        // escritorio y menos segun se estrecha la ventana.
                                        let aw = ui.available_width();
                                        // Menos columnas: cartas mas anchas que altas.
                                        let cols = if aw >= 900.0 {
                                            3
                                        } else if aw >= 560.0 {
                                            2
                                        } else {
                                            1
                                        };
                                        let gap = 12.0;
                                        let card_w = ((aw - gap * (cols - 1) as f32) / cols as f32).max(230.0);
                                        let mut idx = 0;
                                        while idx < cards.len() {
                                            ui.horizontal_top(|ui| {
                                                ui.spacing_mut().item_spacing.x = gap;
                                                for col in 0..cols {
                                                    let j = idx + col;
                                                    if j >= cards.len() {
                                                        break;
                                                    }
                                                    let (_when, kind, title, date, short, body, version, action, art) = &cards[j];
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(card_w, 0.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(card_w);
                                                            news_card(
                                                                ui,
                                                                j,
                                                                title,
                                                                date,
                                                                short,
                                                                body,
                                                                version,
                                                                action.map(|t| (t, news_action_label(self.lang, t))),
                                                                &mut go_tab,
                                                                "",
                                                                news_kind_color(*kind),
                                                                &mut open_flags[j],
                                                                u.see_more,
                                                                u.see_less,
                                                                *art,
                                                            );
                                                        },
                                                    );
                                                }
                                            });
                                            idx += cols;
                                            if idx < cards.len() {
                                                ui.add_space(gap);
                                            }
                                        }
                                        self.news_open = open_flags;
                                        ui.add_space(12.0);
                                        ui.label(RichText::new(more_news).size(12.0).color(MUTED));
                                    });
                                if let Some(target) = go_tab {
                                    self.tab = target;
                                }
                            } else if tab == Tab::Shots {
                                self.shots_tab(ui);
                            } else if tab == Tab::Skins {
                                self.skins_tab(ui);
                            } else if tab == Tab::Server {
                                self.server_tab(ui);
                            } else if tab == Tab::Logs {
                                self.logs_tab(ui);
                            } else if tab == Tab::Settings {
                                self.settings_tab(ui);
                            } else {
                                self.worlds_tab(ui);
                            }

                        });
                });
            if !self.foto_intentada {
                self.recargar_foto(ctx);
            }
            self.instance_options(ctx);
            self.profile_modal(ctx);
            self.multi_panel(ctx);
            self.arnes_ventana(ctx);
            self.panel_modal(ctx);
            if self.evento_activo() {
                if self.evento_inicio.is_some() {
                    self.intro_evento(ctx);
                }
            } else {
                self.splash(ctx);
            }
            // The window was created hidden; show it now that this frame (black
            // curtain and all) is on its way to the screen, and without the
            // window hanging off the monitor.
            if !self.revealed && self.geo >= PASADAS_VENTANA {
                self.revealed = true;
                if std::env::var_os("RUSTIUM_OCULTA").is_none() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                }
                if std::env::var_os("RUSTIUM_TIEMPO").is_some() {
                    let total = T_INICIO
                        .get()
                        .map_or(0.0, |t| t.elapsed().as_secs_f64() * 1000.0);
                    println!(
                        "TIEMPO primer_cuadro={total:.0}ms ventana={:.0}ms instancias={:.0}ms",
                        self.ms_arranque.1, self.ms_arranque.0
                    );
                }
                ctx.request_repaint();
            }
        }
    }

/// Human size for a level.dat (a fresh world is about 1 MB).
    fn bytes_txt(n: u64) -> String {
        if n >= 1024 * 1024 {
            format!("{:.1} MB", n as f64 / 1048576.0)
        } else {
            format!("{:.0} KB", n as f64 / 1024.0)
        }
    }

    /// Local date and time from the file's mtime, without pulling in a calendar
    /// crate. Only used as a label in the worlds list.
    #[cfg(windows)]
    fn local_parts(secs: i64) -> Option<(i32, u32, u32, u32, u32)> {
        #[repr(C)]
        struct FileTime {
            low: u32,
            high: u32,
        }
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn FileTimeToLocalFileTime(ft: *const FileTime, out: *mut FileTime) -> i32;
            fn FileTimeToSystemTime(ft: *const FileTime, out: *mut SystemTime) -> i32;
        }
        // 100 ns ticks between 1601-01-01 and 1970-01-01, plus the seconds.
        let ticks = secs * 10_000_000 + 116_444_736_000_000_000;
        let ft = FileTime {
            low: ticks as u32,
            high: (ticks >> 32) as u32,
        };
        unsafe {
            let mut local = FileTime { low: 0, high: 0 };
            if FileTimeToLocalFileTime(&ft, &mut local) == 0 {
                return None;
            }
            let mut st = SystemTime {
                year: 0, month: 0, dow: 0, day: 0,
                hour: 0, minute: 0, second: 0, ms: 0,
            };
            if FileTimeToSystemTime(&local, &mut st) == 0 {
                return None;
            }
            Some((
                st.year as i32,
                st.month as u32,
                st.day as u32,
                st.hour as u32,
                st.minute as u32,
            ))
        }
    }

    fn fecha_txt(t: std::time::SystemTime) -> String {
        let secs = t
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0) as i64;
        #[cfg(windows)]
        if let Some((y, m, d, h, min)) = local_parts(secs) {
            return format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}");
        }
        let days = secs.div_euclid(86400);
        let rem = secs.rem_euclid(86400);
        // civil_from_days (Howard Hinnant's algorithm).
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, (rem % 3600) / 60)
    }

    /// `width` is the whole chip, its 16+16 side margins included, so a row of
    /// chips can be sized straight from the column width.
    /// The picture used by the news card    /// The picture used by the news card: the Rustium icon for launcher news
    /// and real captures from the port for the version news. Stored as raw RGB
    /// (or painted) so the launcher needs no decoder.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Art {
        Launcher,
        World,
        Bush,
        Zombies,
        /// The upright bushes of rd-20090515 / rd-161348.
        Upright,
        /// The flat world of the very first version, rd-132211.
        First,
        /// The terraced caves of rd-131655, the Cave game tech test.
        Cave,
        /// The new Worlds tab.
        Worlds,
        /// The single white face that lights up under the crosshair in Classic.
        ClassicHit,
        /// The complete block preview drawn while building in Classic.
        ClassicBuild,
        /// Holding W across a pre-classic world.
        Walk,
        /// The 0.2 launcher itself, captured from the running window.
        LauncherShot,
        /// The launcher header, cropped so the live counter reads.
        Counter,
        /// The new F2 capture celebration.
        Toast,
        /// The private alpha build, captured from mc-161648.
        Alpha,
        /// c0.0.3a itself, captured in game.
        Classic003a,
        /// Bedrock, lava and water placed by hand in the 0.3.1 port.
        Inobtenibles,
        /// Real in-game captures of the six 0.3.3-0.3.8 Classic builds.
        News014a,
        News015a,
        News017a,
        News020a,
        News023a,
        News025,
        /// The corrected 0.25 HUD: hearts, olive hotbar and arrows.
        News025Hud,
        /// The four 0.25 mobs under the jar HUD.
        NewsMobs025,
        /// The same four mobs in 0.24.
        NewsMobs024,
        /// Flowers growing in patches in 0.25.
        NewsFlowers,
        /// The exact 0.0.23a_01 title, captured in game.
        NewsTitles,
        /// The exact 0.0.17a title, without the port's c prefix.
        NewsClassicTitles,
        /// La pestaña de capturas del launcher.
        Shots,
    }

    /// Doce capturas distintas para las tarjetas de las releases de GitHub:
    /// cada novedad lleva la suya y ninguna repite la imagen de otra.
    const ART_RELEASES: [Art; 12] = [
        Art::NewsMobs025,
        Art::News025Hud,
        Art::NewsClassicTitles,
        Art::NewsMobs024,
        Art::NewsFlowers,
        Art::NewsTitles,
        Art::News025,
        Art::News023a,
        Art::News020a,
        Art::News017a,
        Art::News015a,
        Art::News014a,
    ];

    fn art_release(idx: usize) -> Art {
        ART_RELEASES[idx % ART_RELEASES.len()]
    }

    /// Todas las imagenes de novedades, para que el respaldo local tampoco
    /// repita ninguna.
    const ART_UNICAS: [Art; 30] = [
        Art::Launcher,
        Art::World,
        Art::Bush,
        Art::Zombies,
        Art::Upright,
        Art::First,
        Art::Cave,
        Art::Worlds,
        Art::ClassicHit,
        Art::ClassicBuild,
        Art::Walk,
        Art::LauncherShot,
        Art::Counter,
        Art::Toast,
        Art::Alpha,
        Art::Classic003a,
        Art::Inobtenibles,
        Art::News014a,
        Art::News015a,
        Art::News017a,
        Art::News020a,
        Art::News023a,
        Art::News025,
        Art::News025Hud,
        Art::NewsFlowers,
        Art::NewsTitles,
        Art::NewsClassicTitles,
        Art::NewsMobs025,
        Art::NewsMobs024,
        Art::Shots,
    ];

    /// Redes del pie del launcher. Se dibujan como iconos para que la linea de
    /// credito no sea una fila de enlaces de texto.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Social {
        YouTube,
        Discord,
        Patreon,
    }

    /// The real logo of each network, shipped as a PNG with its own
    /// transparency and drawn as a white silhouette on a glass button, so the
    /// row belongs to the launcher's palette instead of three brand colours.
    fn social_icon(ui: &mut egui::Ui, social: Social) -> egui::Response {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::click());
        let hover = resp.hovered();
        let (brand, name, file, bytes): (Color32, &str, &str, &'static [u8]) = match social {
            Social::YouTube => (
                Color32::from_rgb(255, 70, 70),
                "YouTube",
                "social-youtube",
                include_bytes!("../../assets/social_youtube.png"),
            ),
            Social::Discord => (
                Color32::from_rgb(114, 137, 218),
                "Discord",
                "social-discord",
                include_bytes!("../../assets/social_discord.png"),
            ),
            Social::Patreon => (
                Color32::from_rgb(255, 92, 96),
                "Patreon",
                "social-patreon",
                include_bytes!("../../assets/social_patreon.png"),
            ),
        };
        let p = ui.painter();
        p.rect(
            rect,
            10.0,
            if hover {
                Color32::from_rgba_unmultiplied(brand.r(), brand.g(), brand.b(), 46)
            } else {
                GLASS_HI
            },
            egui::Stroke::new(1.0_f32, if hover { brand } else { EDGE }),
            egui::StrokeKind::Inside,
        );
        if let Some(tex) = png_texture(ui.ctx(), file, bytes) {
            // Keep the brand's own proportions: Patreon is not square.
            let natural = tex.size_vec2();
            let scale = 30.0 / natural.x.max(natural.y).max(1.0);
            let logo = egui::Rect::from_center_size(rect.center(), natural * scale);
            p.image(
                tex.id(),
                logo,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(name)
    }

    /// Decodes a PNG into RGBA for egui. The launcher already carries the `png`
    /// crate for the game, so the real icons and the screenshots need no extra
    /// dependency and no baked raw copy.
    fn png_color_image(bytes: &[u8]) -> Option<egui::ColorImage> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width as usize, info.height as usize);
        if w == 0 || h == 0 {
            return None;
        }
        let px = &buf[..info.buffer_size()];
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => px.to_vec(),
            png::ColorType::Rgb => px
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => {
                px.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
            }
            png::ColorType::Grayscale => {
                px.iter().flat_map(|g| [*g, *g, *g, 255]).collect()
            }
            png::ColorType::Indexed => return None,
        };
        if rgba.len() < w * h * 4 {
            return None;
        }
        Some(eframe::egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
    }

    /// A PNG uploaded once with its own colours, kept in egui's temp store. The
    /// social icons go through the silhouette path; the app mark keeps its
    /// magenta tile, which is what makes it recognisable at 34 px.
    fn png_texture_colored(
        ctx: &egui::Context,
        name: &str,
        bytes: &'static [u8],
    ) -> Option<egui::TextureHandle> {
        let id = egui::Id::new(("png-color", name));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let img = png_color_image(bytes)?;
        let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    /// Textura del icono reducida por areas desde el PNG de 512 px a la medida
    /// exacta en pixeles fisicos. Escalar 512 -> 28 px con filtro lineal deja
    /// el borde y la R temblorosos; con la copia a tamano real y dibujada en
    /// pixeles enteros el icono queda nitido a cualquier DPI. Se guarda por
    /// tamano para no repetir la reduccion.
    fn brand_mark_tex(ctx: &egui::Context, px: usize) -> Option<egui::TextureHandle> {
        let px = px.max(8);
        let id = egui::Id::new(("rustium-mark-px", px));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let bytes: &'static [u8] = include_bytes!("../../assets/logo.png");
        let img = png_color_image(bytes)?;
        let small = shrink_image(&img, px, px);
        let tex = ctx.load_texture(
            format!("rustium-mark-{px}"),
            small,
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    /// Textura del icono por defecto de una version, reducida por areas a la
    /// medida exacta en pixeles fisicos y guardada por build y tamano. Se usa
    /// en el selector del pie, donde el avatar es de la instancia.
    fn version_icon_tex(
        ctx: &egui::Context,
        game: GameVersion,
        px: usize,
    ) -> Option<egui::TextureHandle> {
        let px = px.max(8);
        let id = egui::Id::new(("version-icon-px", game.id(), px));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let img = png_color_image(icono_png_build(game))?;
        let small = shrink_image(&img, px, px);
        let tex = ctx.load_texture(
            format!("version-icon-{}-{px}", game.id()),
            small,
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    /// The launcher's mark: the same tile the taskbar shows, at any size.
    fn brand_mark(ui: &mut egui::Ui, size: f32) -> egui::Response {
        let ppp = ui.ctx().pixels_per_point().max(0.5);
        let px = (size * ppp).round().max(1.0);
        let side = px / ppp;
        let (alloc, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        // Centro en pixel fisico: los cuatro bordes caen en la rejilla y la
        // textura se pinta texel a pixel, sin interpolacion.
        let rect = egui::Rect::from_min_size(
            egui::pos2(
                ((alloc.center().x - side * 0.5) * ppp).round() / ppp,
                ((alloc.center().y - side * 0.5) * ppp).round() / ppp,
            ),
            egui::vec2(side, side),
        );
        if let Some(tex) = brand_mark_tex(ui.ctx(), px as usize) {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        resp
    }

    /// A PNG logo uploaded once, as a white silhouette, and kept in egui's temp
    /// store.
    fn png_texture(
        ctx: &egui::Context,
        name: &str,
        bytes: &'static [u8],
    ) -> Option<egui::TextureHandle> {
        let id = egui::Id::new(("png-icon", name));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let mut img = png_color_image(bytes)?;
        // The logos arrive in their brand colours; painting them near-white keeps
        // the shape and the transparency and matches the rest of the launcher.
        for px in &mut img.pixels {
            *px = egui::Color32::from_rgba_unmultiplied(246, 241, 248, px.a());
        }
        let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    /// Box-sampled shrink, so a 1024x768 capture becomes a sharp little tile
    /// instead of a texture the GPU has to keep at full size.
    fn shrink_image(img: &egui::ColorImage, max_w: usize, max_h: usize) -> egui::ColorImage {
        let (w, h) = (img.size[0], img.size[1]);
        let scale = ((max_w as f32 / w as f32).min(max_h as f32 / h as f32)).min(1.0);
        let nw = ((w as f32 * scale).round() as usize).max(1);
        let nh = ((h as f32 * scale).round() as usize).max(1);
        if nw == w && nh == h {
            return img.clone();
        }
        let mut out = Vec::with_capacity(nw * nh);
        for y in 0..nh {
            let y0 = y * h / nh;
            let y1 = (((y + 1) * h).div_ceil(nh)).min(h).max(y0 + 1);
            for x in 0..nw {
                let x0 = x * w / nw;
                let x1 = (((x + 1) * w).div_ceil(nw)).min(w).max(x0 + 1);
                let mut sum = [0u32; 4];
                let mut n = 0u32;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let p = img.pixels[yy * w + xx];
                        sum[0] += p.r() as u32;
                        sum[1] += p.g() as u32;
                        sum[2] += p.b() as u32;
                        sum[3] += p.a() as u32;
                        n += 1;
                    }
                }
                let n = n.max(1);
                out.push(egui::Color32::from_rgba_unmultiplied(
                    (sum[0] / n) as u8,
                    (sum[1] / n) as u8,
                    (sum[2] / n) as u8,
                    (sum[3] / n) as u8,
                ));
            }
        }
        egui::ColorImage {
            size: [nw, nh],
            pixels: out,
            ..Default::default()
        }
    }

    /// A screenshot tile: decoded once, shrunk to twice its display size and
    /// cached until the file changes.
    fn shot_thumb(ui: &mut egui::Ui, row: &ShotRow, w: f32, h: f32) {
        let stamp = row
            .when
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let key = format!("{}|{stamp}", row.path.display());
        let id = egui::Id::new(("shot-thumb", key.clone()));
        let mut tex = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(id.clone()));
        if tex.is_none() {
            if let Ok(bytes) = std::fs::read(&row.path) {
                if let Some(img) = png_color_image(&bytes) {
                    let small = shrink_image(&img, (w * 2.0) as usize, (h * 2.0) as usize);
                    let t = ui
                        .ctx()
                        .load_texture(key, small, egui::TextureOptions::LINEAR);
                    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
                    tex = Some(t);
                }
            }
        }
        // One tile size for the whole wall, with the picture inside it kept at
        // its own proportions instead of being stretched to fill the frame.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 10.0, Color32::from_rgb(24, 18, 25));
        if let Some(t) = tex {
            let s = t.size_vec2();
            if s.x > 0.0 && s.y > 0.0 {
                let scale = (w / s.x).min(h / s.y);
                let dst = egui::Rect::from_center_size(rect.center(), s * scale);
                p.image(
                    t.id(),
                    dst,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
    }

    fn news_shot(
        ctx: &egui::Context,
        name: &str,
        bytes: &'static [u8],
    ) -> egui::TextureHandle {
        let id = egui::Id::new(("news-shot", name));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return t;
        }
        let w = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        let h = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
        let img = egui::ColorImage::from_rgb([w, h], &bytes[8..8 + w * h * 3]);
        let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        tex
    }

    /// Where each picture lives: raw RGB written by the game, already shipped
    /// for the news cards. One table so the cover and the cards never disagree.
    /// Textura PNG cacheada para la portada del hero de Jugar.
    fn news_png_tex(
        ctx: &egui::Context,
        name: &str,
        bytes: &'static [u8],
    ) -> egui::TextureHandle {
        let id = egui::Id::new(("news-png", name));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return t;
        }
        let img = png_color_image(bytes)
            .unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![Color32::BLACK]));
        let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        tex
    }

    fn art_bytes(art: Art) -> Option<(&'static str, &'static [u8])> {
        Some(match art {
            Art::World => ("news-world", include_bytes!("../../assets/news_game.rgb")),
            Art::Bush => ("news-bush", include_bytes!("../../assets/news_bush.rgb")),
            Art::Zombies => ("news-zombies", include_bytes!("../../assets/news_zombies.rgb")),
            Art::Upright => ("news-upright", include_bytes!("../../assets/news_upright.rgb")),
            Art::First => ("news-first", include_bytes!("../../assets/news_first.rgb")),
            Art::Cave => ("news-cave", include_bytes!("../../assets/news_cave.rgb")),
            Art::Worlds => ("news-worlds", include_bytes!("../../assets/news_worlds.rgb")),
            Art::ClassicHit => (
                "news-classic-hit",
                include_bytes!("../../assets/news_classic_hit.rgb"),
            ),
            Art::ClassicBuild => (
                "news-classic-build",
                include_bytes!("../../assets/news_classic_build.rgb"),
            ),
            Art::Walk => ("news-walk", include_bytes!("../../assets/news_walk.rgb")),
            Art::LauncherShot => ("news-020", include_bytes!("../../assets/news_020.rgb")),
            Art::Counter => ("news-counter", include_bytes!("../../assets/news_counter.rgb")),
            Art::Toast => ("news-toast", include_bytes!("../../assets/news_toast.rgb")),
            Art::Alpha => ("news-alpha", include_bytes!("../../assets/news_alpha.rgb")),
            Art::Classic003a => (
                "news-classic003a",
                include_bytes!("../../assets/news_classic003a.rgb"),
            ),
            Art::Inobtenibles => (
                "news-inobtenibles",
                include_bytes!("../../assets/news_inobtenibles.rgb"),
            ),
            Art::News014a => ("news-033", include_bytes!("../../assets/news_033.rgb")),
            Art::News015a => ("news-034", include_bytes!("../../assets/news_034.rgb")),
            Art::News017a => ("news-035", include_bytes!("../../assets/news_035.rgb")),
            Art::News020a => ("news-036", include_bytes!("../../assets/news_036.rgb")),
            Art::News023a => ("news-037", include_bytes!("../../assets/news_037.rgb")),
            Art::News025 => ("news-038", include_bytes!("../../assets/news_038.rgb")),
            Art::News025Hud => ("news-039", include_bytes!("../../assets/news_039.rgb")),
            Art::NewsFlowers => ("news-040", include_bytes!("../../assets/news_040.rgb")),
            Art::NewsTitles => ("news-041", include_bytes!("../../assets/news_041.rgb")),
            Art::NewsClassicTitles => ("news-042", include_bytes!("../../assets/news_042.rgb")),
            Art::NewsMobs025 => ("news-043", include_bytes!("../../assets/news_043.rgb")),
            Art::NewsMobs024 => ("news-044", include_bytes!("../../assets/news_044.rgb")),
            Art::Shots => ("news-shots", include_bytes!("../../assets/news_shots.rgb")),
            Art::Launcher => return None,
        })
    }

    /// La portada de una build: una captura real de esa misma version, ya
    /// recortada a 16:9 y guardada como PNG (48 mapas de bits crudos no caben).
    fn cover_bytes(game: GameVersion) -> (&'static str, &'static [u8]) {
        match game.exe() {
            "classic003a.exe" => ("cover-classic003a", include_bytes!("../../assets/covers/classic003a.png")),
            "classic009a.exe" => ("cover-classic009a", include_bytes!("../../assets/covers/classic009a.png")),
            "classic010a.exe" => ("cover-classic010a", include_bytes!("../../assets/covers/classic010a.png")),
            "classic011a.exe" => ("cover-classic011a", include_bytes!("../../assets/covers/classic011a.png")),
            "classic012a.exe" => ("cover-classic012a", include_bytes!("../../assets/covers/classic012a.png")),
            "classic012a01.exe" => ("cover-classic012a01", include_bytes!("../../assets/covers/classic012a01.png")),
            "classic012a02.exe" => ("cover-classic012a02", include_bytes!("../../assets/covers/classic012a02.png")),
            "classic012a03.exe" => ("cover-classic012a03", include_bytes!("../../assets/covers/classic012a03.png")),
            "classic013a.exe" => ("cover-classic013a", include_bytes!("../../assets/covers/classic013a.png")),
            "classic013a03.exe" => ("cover-classic013a03", include_bytes!("../../assets/covers/classic013a03.png")),
            "classic014a.exe" => ("cover-classic014a", include_bytes!("../../assets/covers/classic014a.png")),
            "classic014a08.exe" => ("cover-classic014a08", include_bytes!("../../assets/covers/classic014a08.png")),
            "classic015a.exe" => ("cover-classic015a", include_bytes!("../../assets/covers/classic015a.png")),
            "classic015a01.exe" => ("cover-classic015a01", include_bytes!("../../assets/covers/classic015a01.png")),
            "classic015a02.exe" => ("cover-classic015a02", include_bytes!("../../assets/covers/classic015a02.png")),
            "classic016a.exe" => ("cover-classic016a", include_bytes!("../../assets/covers/classic016a.png")),
            "classic016a02.exe" => ("cover-classic016a02", include_bytes!("../../assets/covers/classic016a02.png")),
            "classic017a.exe" => ("cover-classic017a", include_bytes!("../../assets/covers/classic017a.png")),
            "classic018a.exe" => ("cover-classic018a", include_bytes!("../../assets/covers/classic018a.png")),
            "classic018a02.exe" => ("cover-classic018a02", include_bytes!("../../assets/covers/classic018a02.png")),
            "classic019a.exe" => ("cover-classic019a", include_bytes!("../../assets/covers/classic019a.png")),
            "classic019a06.exe" => ("cover-classic019a06", include_bytes!("../../assets/covers/classic019a06.png")),
            "classic020a.exe" => ("cover-classic020a", include_bytes!("../../assets/covers/classic020a.png")),
            "classic020a02.exe" => ("cover-classic020a02", include_bytes!("../../assets/covers/classic020a02.png")),
            "classic021a.exe" => ("cover-classic021a", include_bytes!("../../assets/covers/classic021a.png")),
            "classic022a.exe" => ("cover-classic022a", include_bytes!("../../assets/covers/classic022a.png")),
            "classic023a.exe" => ("cover-classic023a", include_bytes!("../../assets/covers/classic023a.png")),
            "classic024.exe" => ("cover-classic024", include_bytes!("../../assets/covers/classic024.png")),
            "classic025.exe" => ("cover-classic025", include_bytes!("../../assets/covers/classic025.png")),
            "classic026.exe" => ("cover-classic026", include_bytes!("../../assets/covers/classic026.png")),
            "classic027.exe" => ("cover-classic027", include_bytes!("../../assets/covers/classic027.png")),
            "classic028.exe" => ("cover-classic028", include_bytes!("../../assets/covers/classic028.png")),
            "classic029.exe" => ("cover-classic029", include_bytes!("../../assets/covers/classic029.png")),
            "classic02901.exe" => ("cover-classic02901", include_bytes!("../../assets/covers/classic02901.png")),
            "classic02902.exe" => ("cover-classic02902", include_bytes!("../../assets/covers/classic02902.png")),
            "classic03001c.exe" => ("cover-classic03001c", include_bytes!("../../assets/covers/classic03001c.png")),
            "classic030c.exe" => ("cover-classic030c", include_bytes!("../../assets/covers/classic030c.png")),
            "classic030s.exe" => ("cover-classic030s", include_bytes!("../../assets/covers/classic030s.png")),
            "mc161607.exe" => ("cover-mc161607", include_bytes!("../../assets/covers/mc161607.png")),
            "mc161616.exe" => ("cover-mc161616", include_bytes!("../../assets/covers/mc161616.png")),
            "mc161625.exe" => ("cover-mc161625", include_bytes!("../../assets/covers/mc161625.png")),
            "mc161648.exe" => ("cover-mc161648", include_bytes!("../../assets/covers/mc161648.png")),
            "rd131655.exe" => ("cover-rd131655", include_bytes!("../../assets/covers/rd131655.png")),
            "rd132328.exe" => ("cover-rd132328", include_bytes!("../../assets/covers/rd132328.png")),
            "rd160052.exe" => ("cover-rd160052", include_bytes!("../../assets/covers/rd160052.png")),
            "rd161348.exe" => ("cover-rd161348", include_bytes!("../../assets/covers/rd161348.png")),
            "rd20090515.exe" => ("cover-rd20090515", include_bytes!("../../assets/covers/rd20090515.png")),
            "rubydung-rs.exe" => ("cover-rubydung-rs", include_bytes!("../../assets/covers/rubydung-rs.png")),
            _ => (
                "cover-classic011a",
                include_bytes!("../../assets/covers/classic011a.png"),
            ),
        }
    }

    /// Color de acento por epoca del juego, para el fondo de la miniatura de
    /// un mundo cuando no hay captura.
    fn era_color(game: GameVersion) -> (u8, u8, u8) {
        let id = game.id();
        if id.starts_with("0.28") || id.starts_with("0.29") || id.starts_with("0.30") {
            (176, 38, 124)
        } else if id.starts_with("0.24")
            || id.starts_with("0.25")
            || id.starts_with("0.26")
            || id.starts_with("0.27")
        {
            (196, 46, 96)
        } else if let Some(rest) = id.strip_prefix("c0.0.") {
            let n = rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>();
            if n.parse::<u32>().ok().is_some_and(|n| n >= 11) {
                (178, 82, 34)
            } else {
                (92, 52, 168)
            }
        } else if id.starts_with("mc-") {
            (92, 52, 168)
        } else {
            (26, 122, 116)
        }
    }

    /// Textura desde un PNG del disco (capturas de mundo, skins), guardada en
    /// egui y rehecha si el archivo cambia.
    /// Textura del muñeco de Skins: pixel art nitido. Se sube el PNG tal cual
    /// con filtro NEAREST para que cada pixel de la skin se vea limpio, sin
    /// interpolar ni emborronar. El juego y el resto del launcher no cambian.
    fn skin_tex(ctx: &egui::Context, path: &Path) -> Option<egui::TextureHandle> {
        let meta = std::fs::metadata(path).ok()?;
        let stamp = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let key = format!("{}|{}", path.to_string_lossy(), stamp);
        let id = egui::Id::new(("skin-tex", key.clone()));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let bytes = std::fs::read(path).ok()?;
        let img = png_color_image(&bytes)?;
        if img.size[0] == 0 || img.size[1] == 0 {
            return None;
        }
        let opts = egui::TextureOptions {
            magnification: egui::TextureFilter::Nearest,
            minification: egui::TextureFilter::Nearest,
            wrap_mode: egui::TextureWrapMode::ClampToEdge,
            mipmap_mode: None,
        };
        let tex = ctx.load_texture(key, img, opts);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    fn disk_tex(
        ctx: &egui::Context,
        path: &Path,
        nearest: bool,
    ) -> Option<egui::TextureHandle> {
        let meta = std::fs::metadata(path).ok()?;
        let stamp = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let key = format!("{}|{}", path.to_string_lossy(), stamp);
        let id = egui::Id::new(("disk-tex", key.clone()));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t);
        }
        let bytes = std::fs::read(path).ok()?;
        let img = png_color_image(&bytes)?;
        let opts = if nearest {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };
        let tex = ctx.load_texture(key, img, opts);
        ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
        Some(tex)
    }

    /// Miniatura de la tarjeta de un mundo: su captura (screenshot.png, que el
    /// juego guarda al entrar por primera vez) o, si no la hay, el icono de su
    /// build sobre el fondo de su epoca.
    fn world_thumb(ui: &mut egui::Ui, row: &WorldRow, w: f32, h: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let p = ui.painter().with_clip_rect(rect);
        let (er, eg, eb) = era_color(row.game);
        p.rect_filled(
            rect,
            12.0,
            Color32::from_rgb(er / 5 + 16, eg / 5 + 13, eb / 5 + 18),
        );
        p.circle_filled(
            rect.right_top() + egui::vec2(-w * 0.14, h * 0.22),
            w * 0.34,
            Color32::from_rgba_unmultiplied(er, eg, eb, 46),
        );
        p.circle_filled(
            rect.right_top() + egui::vec2(-w * 0.10, h * 0.18),
            w * 0.22,
            Color32::from_rgba_unmultiplied(er, eg, eb, 54),
        );
        let mut pintada = false;
        for nombre in ["screenshot.png", "captura.png", "thumb.png"] {
            let ruta = row.dir.join(nombre);
            if ruta.is_file() {
                if let Some(tex) = disk_tex(ui.ctx(), &ruta, false) {
                    let s = tex.size_vec2();
                    if s.x > 0.0 && s.y > 0.0 {
                        let e = (w / s.x).max(h / s.y);
                        let sw = s.x * e;
                        let sh = s.y * e;
                        let uv = egui::Rect::from_center_size(
                            egui::pos2(0.5, 0.5),
                            egui::vec2((w / sw).min(1.0), (h / sh).min(1.0)),
                        );
                        p.image(tex.id(), rect, uv, Color32::WHITE);
                    }
                    pintada = true;
                }
                break;
            }
        }
        if !pintada {
            let ppp = ui.ctx().pixels_per_point().max(0.5);
            let px = ((h * 0.66 * ppp).round() as usize).max(16);
            if let Some(tex) = version_icon_tex(ui.ctx(), row.game, px) {
                let side = px as f32 / ppp;
                let dst = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
                p.image(
                    tex.id(),
                    dst,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        p.rect_stroke(
            rect,
            12.0,
            egui::Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, 34),
            ),
            egui::StrokeKind::Inside,
        );
    }

    /// Vista previa 3D de una skin, como el Minecraft Launcher: un muneco de
    /// cubos (cabeza, torso, brazos y piernas) texturados con el PNG, con
    /// sombreado, animacion de reposo y giro arrastrando con el raton. El
    /// modelo slim usa brazos de 3 px de ancho; las pieles antiguas de 64x32
    /// espejan el brazo y la pierna izquierdos.
    fn skin_preview(
        ui: &mut egui::Ui,
        dir: &Path,
        file: &str,
        model: SkinModel,
        w: f32,
        h: f32,
    ) {
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        // Giro (yaw, pitch) guardado por skin. Arrastrar con el raton lo mueve.
        let key = egui::Id::new(("skin-view", file));
        // RUSTIUM_SKIN_YAW / RUSTIUM_SKIN_PITCH solo fijan el angulo inicial
        // para las capturas del arnes; el jugador gira arrastrando.
        let inicial = || {
            let num = |k: &str, d: f32| {
                std::env::var(k)
                    .ok()
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .unwrap_or(d)
            };
            (
                num("RUSTIUM_SKIN_YAW", 0.55f32),
                num("RUSTIUM_SKIN_PITCH", 0.0f32),
            )
        };
        let mut ang = ctx
            .data(|d| d.get_temp::<(f32, f32)>(key))
            .unwrap_or_else(inicial);
        if resp.dragged() {
            let d = resp.drag_delta();
            // Horizontal: el personaje gira en el mismo sentido que el arrastre.
            ang.0 += d.x * 0.011;
            ang.1 = (ang.1 + d.y * 0.008).clamp(-0.5, 0.75);
            ctx.data_mut(|d| d.insert_temp(key, ang));
        }
        if resp.hovered() {
            ctx.set_cursor_icon(if resp.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        // La animacion de reposo corre mientras la tarjeta esta visible.
        ctx.request_repaint();
        let p = ui.painter().with_clip_rect(rect);
        // Fondo a juego con el launcher: panel oscuro, resplandor magenta
        // detras del muneco y una luz suave de suelo.
        p.rect_filled(rect, 10.0, Color32::from_rgb(24, 17, 30));
        let c = rect.center();
        p.circle_filled(
            c + egui::vec2(0.0, -h * 0.06),
            w * 0.44,
            Color32::from_rgba_unmultiplied(172, 40, 128, 18),
        );
        p.circle_filled(
            c + egui::vec2(0.0, -h * 0.06),
            w * 0.30,
            Color32::from_rgba_unmultiplied(255, 61, 146, 16),
        );
        p.circle_filled(
            c + egui::vec2(0.0, h * 0.36),
            w * 0.24,
            Color32::from_rgba_unmultiplied(8, 5, 12, 46),
        );
        p.circle_filled(
            c + egui::vec2(0.0, h * 0.36),
            w * 0.15,
            Color32::from_rgba_unmultiplied(8, 5, 12, 52),
        );

        let ruta = dir.join(file);
        let tex = skin_tex(&ctx, &ruta);
        if let Some(tex) = tex {
            let size = tex.size_vec2();
            let legacy = size.y <= 32.5;
            let aw = if matches!(model, SkinModel::Slim) { 3.0 } else { 4.0 };
            let t = ui.input(|i| i.time) as f32;
            // Angulos: el giro del jugador mas un vaiven de reposo.
            let yaw = ang.0 + (t * 0.55).sin() * 0.075;
            let pitch = ang.1 + 0.05 + (t * 0.40).sin() * 0.012;
            // Animacion de reposo: respiracion, brazos y cabeza.
            let resp_y = (t * 1.5).sin() * 0.11;
            let cabeza_yaw = (t * 0.52).sin() * 0.11;
            let cabeza_pitch = (t * 0.74).sin() * 0.035;
            let brazo = (t * 1.30).sin() * 0.055;
            let escala = ((h * 0.82) / 32.0).min((w * 0.60) / 18.0);

            let (sy, cy) = yaw.sin_cos();
            let (sp, cp) = pitch.sin_cos();
            let girar = |q: [f32; 3]| -> [f32; 3] {
                let (x, y, z) = (q[0], q[1] - 16.0, q[2]);
                let x1 = x * cy + z * sy;
                let z1 = -x * sy + z * cy;
                let y2 = y * cp - z1 * sp;
                let z2 = y * sp + z1 * cp;
                [x1, y2, z2]
            };
            let girar_normal = |n: [f32; 3]| -> [f32; 3] {
                let x1 = n[0] * cy + n[2] * sy;
                let z1 = -n[0] * sy + n[2] * cy;
                let y2 = n[1] * cp - z1 * sp;
                let z2 = n[1] * sp + z1 * cp;
                [x1, y2, z2]
            };
            let cam_d = 56.0f32;
            let proyectar = |q: [f32; 3]| -> egui::Pos2 {
                let f = cam_d / (cam_d - q[2]);
                egui::pos2(
                    rect.center().x + q[0] * f * escala,
                    rect.center().y - q[1] * f * escala,
                )
            };
            // Pivotes: la cabeza en el cuello y los brazos en el hombro.
            let ch = cabeza_yaw.sin_cos();
            let cpitch = cabeza_pitch.sin_cos();
            let mut mover = |pt: [f32; 3], part: u8| -> [f32; 3] {
                let (mut x, mut y, mut z) = (pt[0], pt[1], pt[2]);
                match part {
                    1 => {
                        let xr = x * ch.1 + z * ch.0;
                        let zr = -x * ch.0 + z * ch.1;
                        let yy = y - 24.0;
                        let y2 = yy * cpitch.1 - zr * cpitch.0;
                        let z2 = yy * cpitch.0 + zr * cpitch.1;
                        x = xr;
                        y = 24.0 + y2 + resp_y;
                        z = z2;
                    }
                    2 | 3 => {
                        let a = if part == 2 { -brazo } else { brazo };
                        let (s, c) = a.sin_cos();
                        let yy = y - 23.5;
                        let y2 = yy * c - z * s;
                        let z2 = yy * s + z * c;
                        y = 23.5 + y2 + resp_y;
                        z = z2;
                    }
                    0 => {
                        y += resp_y;
                    }
                    _ => {}
                }
                [x, y, z]
            };

            // Cajas: (u, v, ancho, alto, fondo, x0, x1, y0, y1, z0, z1,
            //          holgura, espejo, parte).
            let mut cajas: Vec<(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, f32, bool, u8)> =
                Vec::with_capacity(12);
            // Base.
            cajas.push((0.0, 0.0, 8.0, 8.0, 8.0, -4.0, 4.0, 24.0, 32.0, -4.0, 4.0, 0.0, false, 1));
            cajas.push((16.0, 16.0, 8.0, 12.0, 4.0, -4.0, 4.0, 12.0, 24.0, -2.0, 2.0, 0.0, false, 0));
            cajas.push((40.0, 16.0, aw, 12.0, 4.0, -4.0 - aw, -4.0, 12.0, 24.0, -2.0, 2.0, 0.0, false, 2));
            if legacy {
                cajas.push((40.0, 16.0, aw, 12.0, 4.0, 4.0, 4.0 + aw, 12.0, 24.0, -2.0, 2.0, 0.0, true, 3));
                cajas.push((0.0, 16.0, 4.0, 12.0, 4.0, -4.0, 0.0, 0.0, 12.0, -2.0, 2.0, 0.0, false, 4));
                cajas.push((0.0, 16.0, 4.0, 12.0, 4.0, 0.0, 4.0, 0.0, 12.0, -2.0, 2.0, 0.0, true, 5));
            } else {
                cajas.push((32.0, 48.0, aw, 12.0, 4.0, 4.0, 4.0 + aw, 12.0, 24.0, -2.0, 2.0, 0.0, false, 3));
                cajas.push((0.0, 16.0, 4.0, 12.0, 4.0, -4.0, 0.0, 0.0, 12.0, -2.0, 2.0, 0.0, false, 4));
                cajas.push((16.0, 48.0, 4.0, 12.0, 4.0, 0.0, 4.0, 0.0, 12.0, -2.0, 2.0, 0.0, false, 5));
                // Segunda capa (sombrero, chaqueta, mangas y pantalon).
                cajas.push((32.0, 0.0, 8.0, 8.0, 8.0, -4.0, 4.0, 24.0, 32.0, -4.0, 4.0, 0.5, false, 1));
                cajas.push((16.0, 32.0, 8.0, 12.0, 4.0, -4.0, 4.0, 12.0, 24.0, -2.0, 2.0, 0.25, false, 0));
                cajas.push((40.0, 32.0, aw, 12.0, 4.0, -4.0 - aw, -4.0, 12.0, 24.0, -2.0, 2.0, 0.25, false, 2));
                cajas.push((48.0, 48.0, aw, 12.0, 4.0, 4.0, 4.0 + aw, 12.0, 24.0, -2.0, 2.0, 0.25, false, 3));
                cajas.push((0.0, 32.0, 4.0, 12.0, 4.0, -4.0, 0.0, 0.0, 12.0, -2.0, 2.0, 0.25, false, 4));
                cajas.push((0.0, 48.0, 4.0, 12.0, 4.0, 0.0, 4.0, 0.0, 12.0, -2.0, 2.0, 0.25, false, 5));
            }

            // Luz desde arriba, delante y a la izquierda, atada a la camara.
            let luz = {
                let l = [-0.35f32, 0.65, 0.68];
                let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
                [l[0] / n, l[1] / n, l[2] / n]
            };
            struct Carta {
                prof: f32,
                pts: [egui::Pos2; 4],
                uvs: [[f32; 2]; 4],
                color: Color32,
            }
            let mut caras: Vec<Carta> = Vec::with_capacity(72);
            for &(u0, v0, bw, bh, bd, x0, x1, y0, y1, z0, z1, holgura, espejo, part) in &cajas {
                let (x0, x1, y0, y1, z0, z1) = (
                    x0 - holgura,
                    x1 + holgura,
                    y0 - holgura,
                    y1 + holgura,
                    z0 - holgura,
                    z1 + holgura,
                );
                // (rectangulo UV en pixeles de la textura, 4 esquinas, normal)
                let rects: [((f32, f32, f32, f32), [[f32; 3]; 4], [f32; 3]); 6] = [
                    // Frente (+z)
                    (
                        (u0 + bd, v0 + bd, bw, bh),
                        [
                            [x0, y1, z1],
                            [x1, y1, z1],
                            [x1, y0, z1],
                            [x0, y0, z1],
                        ],
                        [0.0, 0.0, 1.0],
                    ),
                    // Espalda (-z)
                    (
                        (u0 + bd + bw + bd, v0 + bd, bw, bh),
                        [
                            [x1, y1, z0],
                            [x0, y1, z0],
                            [x0, y0, z0],
                            [x1, y0, z0],
                        ],
                        [0.0, 0.0, -1.0],
                    ),
                    // Arriba (+y)
                    (
                        (u0 + bd, v0, bw, bd),
                        [
                            [x0, y1, z0],
                            [x1, y1, z0],
                            [x1, y1, z1],
                            [x0, y1, z1],
                        ],
                        [0.0, 1.0, 0.0],
                    ),
                    // Abajo (-y)
                    (
                        (u0 + bd + bw, v0, bw, bd),
                        [
                            [x0, y0, z1],
                            [x1, y0, z1],
                            [x1, y0, z0],
                            [x0, y0, z0],
                        ],
                        [0.0, -1.0, 0.0],
                    ),
                    // Lado derecho del muneco (-x)
                    (
                        (u0, v0 + bd, bd, bh),
                        [
                            [x0, y1, z0],
                            [x0, y1, z1],
                            [x0, y0, z1],
                            [x0, y0, z0],
                        ],
                        [-1.0, 0.0, 0.0],
                    ),
                    // Lado izquierdo del muneco (+x)
                    (
                        (u0 + bd + bw, v0 + bd, bd, bh),
                        [
                            [x1, y1, z1],
                            [x1, y1, z0],
                            [x1, y0, z0],
                            [x1, y0, z1],
                        ],
                        [1.0, 0.0, 0.0],
                    ),
                ];
                for (rect_uv, corners, normal) in rects {
                    let (ru, rv, rw, rh) = rect_uv;
                    if ru + rw > size.x + 0.5 || rv + rh > size.y + 0.5 {
                        continue;
                    }
                    let (ua, ub) = if espejo { (ru + rw, ru) } else { (ru, ru + rw) };
                    let esquinas_uv = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                    let mut pts = [egui::Pos2::ZERO; 4];
                    let mut uvs = [[0.0f32; 2]; 4];
                    let mut prof = 0.0f32;
                    for i in 0..4 {
                        let m = mover(corners[i], part);
                        let g = girar(m);
                        prof += g[2];
                        pts[i] = proyectar(g);
                        let (cu, cv) = esquinas_uv[i];
                        let u = ua + (ub - ua) * cu;
                        let v = rv + rh * cv;
                        uvs[i] = [u / size.x, v / size.y];
                    }
                    let n = girar_normal(normal);
                    let lambert = (n[0] * luz[0] + n[1] * luz[1] + n[2] * luz[2]).max(0.0);
                    let brillo = (0.58 + 0.42 * lambert).clamp(0.45, 1.0);
                    let s = (255.0 * brillo).round() as u8;
                    caras.push(Carta {
                        prof: prof * 0.25,
                        pts,
                        uvs,
                        color: Color32::from_rgba_unmultiplied(s, s, s, 255),
                    });
                }
            }
            // Pintor del lejano al cercano.
            caras.sort_by(|a, b| a.prof.partial_cmp(&b.prof).unwrap_or(std::cmp::Ordering::Equal));
            let mut mesh = egui::Mesh::with_texture(tex.id());
            for cara in &caras {
                let base = mesh.vertices.len() as u32;
                for i in 0..4 {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: cara.pts[i],
                        uv: egui::pos2(cara.uvs[i][0], cara.uvs[i][1]),
                        color: cara.color,
                    });
                }
                mesh.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            p.add(egui::Shape::mesh(mesh));
        }
        p.rect_stroke(
            rect,
            10.0,
            egui::Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(255, 255, 255, 28),
            ),
            egui::StrokeKind::Inside,
        );
    }

    fn cover_image(ui: &mut egui::Ui, name: &'static str, bytes: &'static [u8], w: f32, h: f32) {
        let id = egui::Id::new(("cover", name));
        let tex = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(id))
            .unwrap_or_else(|| {
                let img = png_color_image(bytes)
                    .unwrap_or_else(|| egui::ColorImage::new([1, 1], vec![Color32::BLACK]));
                let t = ui.ctx().load_texture(
                    format!("cover-{name}"),
                    img,
                    egui::TextureOptions::LINEAR,
                );
                ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
                t
            });
        let resp = ui.add(
            egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), egui::vec2(w, h)))
                .fit_to_exact_size(egui::vec2(w, h))
                .corner_radius(egui::CornerRadius::same(12)),
        );
        ui.painter().rect_stroke(
            resp.rect,
            egui::CornerRadius::same(12),
            egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
            egui::StrokeKind::Inside,
        );
    }

    fn art_thumb(ui: &mut egui::Ui, art: Art, w: f32, h: f32) {
        if let Some((name, bytes)) = art_bytes(art) {
            let shot = news_shot(ui.ctx(), name, bytes);
            ui.add(
                egui::Image::from_texture(egui::load::SizedTexture::new(
                    shot.id(),
                    egui::vec2(w, h),
                ))
                .fit_to_exact_size(egui::vec2(w, h))
                .corner_radius(egui::CornerRadius::same(12)),
            );
            return;
        }
        // La tarjeta de Rustium vuelve a llevar su icono (la ventana con la R),
        // como antes: las capturas del juego son solo para las novedades de
        // versiones.
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 12.0, Color32::from_rgb(58, 16, 44));
        for (i, a) in [12u8, 9, 6].iter().enumerate() {
            p.circle_filled(
                rect.left_top() + egui::vec2(w * 0.26, h * 0.22),
                w * (0.36 - i as f32 * 0.09),
                Color32::from_rgba_unmultiplied(acento().r(), acento().g(), acento().b(), *a),
            );
        }
        let win = egui::Rect::from_center_size(
            rect.center() + egui::vec2(0.0, 6.0),
            egui::vec2(w * 0.60, h * 0.58),
        );
        p.rect_filled(win, 8.0, Color32::from_rgb(26, 14, 28));
        for (i, c) in [acento(), AMBER, GREEN].iter().enumerate() {
            p.circle_filled(win.left_top() + egui::vec2(11.0 + i as f32 * 9.5, 9.0), 2.6, *c);
        }
        let c = win.center() + egui::vec2(0.0, 8.0);
        let g = p.layout_no_wrap("R".to_owned(), pixel(ui.ctx(), h * 0.28), acento());
        p.galley(c - g.size() * 0.5, g, acento());
    }

    #[derive(Clone, Copy)]
    enum NewsKind {
        Play,
        Fix,
        Launcher,
        Story,
    }

    fn news_kind_label(l: Lang, k: NewsKind) -> &'static str {
        match (l, k) {
            (Lang::En, NewsKind::Play) => "Play",
            (Lang::En, NewsKind::Fix) => "Fix",
            (Lang::En, NewsKind::Launcher) => "Launcher",
            (Lang::En, NewsKind::Story) => "Story",
            (Lang::Es, NewsKind::Play) => "Jugar",
            (Lang::Es, NewsKind::Fix) => "Arreglo",
            (Lang::Es, NewsKind::Launcher) => "Launcher",
            (Lang::Es, NewsKind::Story) => "Historia",
            (Lang::Pt, NewsKind::Play) => "Jogar",
            (Lang::Pt, NewsKind::Fix) => "Correção",
            (Lang::Pt, NewsKind::Launcher) => "Launcher",
            (Lang::Pt, NewsKind::Story) => "História",
            (Lang::Fr, NewsKind::Play) => "Jouer",
            (Lang::Fr, NewsKind::Fix) => "Correctif",
            (Lang::Fr, NewsKind::Launcher) => "Launcher",
            (Lang::Fr, NewsKind::Story) => "Histoire",
            (Lang::De, NewsKind::Play) => "Spielen",
            (Lang::De, NewsKind::Fix) => "Korrektur",
            (Lang::De, NewsKind::Launcher) => "Launcher",
            (Lang::De, NewsKind::Story) => "Geschichte",
        }
    }

    fn news_action_label(l: Lang, t: Tab) -> &'static str {
        match (l, t) {
            (Lang::En, Tab::Home) => "Go to play",
            (Lang::En, Tab::Shots) => "View screenshots",
            (Lang::En, Tab::Worlds) => "View worlds",
            (Lang::Es, Tab::Home) => "Ir a jugar",
            (Lang::Es, Tab::Shots) => "Ver capturas",
            (Lang::Es, Tab::Worlds) => "Ver mundos",
            (Lang::Pt, Tab::Home) => "Ir jogar",
            (Lang::Pt, Tab::Shots) => "Ver capturas",
            (Lang::Pt, Tab::Worlds) => "Ver mundos",
            (Lang::Fr, Tab::Home) => "Aller jouer",
            (Lang::Fr, Tab::Shots) => "Voir les captures",
            (Lang::Fr, Tab::Worlds) => "Voir les mondes",
            (Lang::De, Tab::Home) => "Zum Spielen",
            (Lang::De, Tab::Shots) => "Screenshots ansehen",
            (Lang::De, Tab::Worlds) => "Welten ansehen",
            _ => "Skins",
            (_, Tab::News) => "",
        }
    }

    fn news_kind_color(k: NewsKind) -> Color32 {
        match k {
            NewsKind::Play => GREEN,
            NewsKind::Fix => AMBER,
            NewsKind::Launcher => BLUE,
            NewsKind::Story => MAGENTA,
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Tarjeta de novedad: imagen arriba (una sola vez, a 16:9), titulo,
    /// fecha, etiquetas, texto limpio y los botones. El texto se abre con la
    /// misma animacion de antes.
    #[allow(clippy::too_many_arguments)]
    fn news_card(
        ui: &mut egui::Ui,
        card: usize,
        title: &str,
        date: &str,
        short: &str,
        full: &str,
        version: &str,
        action: Option<(Tab, &str)>,
        go: &mut Option<Tab>,
        kind: &str,
        kind_color: Color32,
        open: &mut bool,
        more: &str,
        less: &str,
        art: Option<Art>,
    ) {
        egui::Frame::NONE
            .fill(GLASS)
            .stroke(egui::Stroke::new(1.0_f32, EDGE))
            .corner_radius(16)
            .inner_margin(egui::Margin::symmetric(14, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();
                // Cada release lleva su portada vertical. Se recorta la franja
                // superior (logo y palabra Rustium) y el pie vacio, y la imagen
                // queda mas baja que antes. El respaldo local sin red sigue con
                // su captura de ancho.
                let _ = (kind, kind_color);
                if let Some((name, bytes)) = portadas_noticias::portada(version) {
                    // Solo el recuadro de la imagen: sin franja de logo, sin
                    // insignia cuadrada y sin marca de agua. Recorte ancho
                    // (2:1) para que la carta quede mas ancha que alta.
                    let ph = (w * 0.5).round();
                    let tex = news_png_tex(ui.ctx(), name, bytes);
                    let resp = ui.add(
                        egui::Image::from_texture(egui::load::SizedTexture::new(
                            tex.id(),
                            egui::vec2(w, ph),
                        ))
                        .uv(egui::Rect::from_min_max(
                            egui::pos2(0.0, 0.13),
                            egui::pos2(1.0, 0.505),
                        ))
                        .fit_to_exact_size(egui::vec2(w, ph))
                        .corner_radius(egui::CornerRadius::same(12)),
                    );
                    ui.painter().rect_stroke(
                        resp.rect,
                        egui::CornerRadius::same(12),
                        egui::Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
                        egui::StrokeKind::Inside,
                    );
                    ui.add_space(10.0);
                } else if let Some(art) = art {
                    let h = (w * 9.0 / 16.0).clamp(112.0, 230.0);
                    art_thumb(ui, art, w, h);
                    ui.add_space(10.0);
                }
                let titulo_tam = if w < 340.0 { 16.0 } else { 18.0 };
                // Solo version y fecha: sin logo ni la palabra Rustium.
                let shown_title = title.strip_prefix("Rustium ").unwrap_or(title);
                ui.label(disp(shown_title, titulo_tam).color(TEXT));
                ui.add_space(3.0);
                ui.label(RichText::new(date).size(11.5).color(MUTED));
                ui.add_space(6.0);
                let t = ui.ctx().animate_bool_with_time(
                    egui::Id::new(("news-open", card)),
                    *open,
                    0.30,
                );
                if (*open && t < 0.999) || (!*open && t > 0.001) {
                    ui.ctx().request_repaint();
                }
                let e = if *open { ease_out_back(t) } else { smooth_step(t) };
                let fade = smooth_step(t);
                // Carta cerrada: solo imagen, version, fecha y "Ver mas". El
                // resumen no se pinta hasta abrir la carta.
                let _ = short;
                let body = egui::FontId::proportional(13.0);
                let gs = ui.painter().layout(String::new(), body.clone(), SOFT, w);
                let gf = ui.painter().layout(full.to_owned(), body, SOFT, w);
                let h = egui::lerp(gs.size().y..=gf.size().y, e)
                    .clamp(0.0, gf.size().y * 1.12);
                let (body_rect, _) =
                    ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                let shown = if *open { gf } else { gs };
                let a = if *open { fade } else { 1.0 };
                if a > 0.01 {
                    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                    ui.painter()
                        .with_clip_rect(body_rect)
                        .galley(
                            body_rect.left_top(),
                            shown,
                            Color32::from_rgba_unmultiplied(
                                SOFT.r(),
                                SOFT.g(),
                                SOFT.b(),
                                alpha,
                            ),
                        );
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let label = if *open { less } else { more };
                    if ui
                        .add(
                            egui::Button::new(disp(label, 14.0).color(MAGENTA))
                                .frame(false),
                        )
                        .clicked()
                    {
                        *open = !*open;
                    }
                    if let Some((target, action_label)) = action {
                        ui.add_space(GAP_L);
                        if ui
                            .add(
                                egui::Button::new(
                                    disp(action_label, 12.0)
                                        .color(Color32::from_rgb(24, 10, 18)),
                                )
                                .fill(MAGENTA)
                                .corner_radius(6)
                                .min_size(egui::vec2(0.0, 24.0)),
                            )
                            .clicked()
                        {
                            *go = Some(target);
                        }
                    }
                });
            });
    }

    /// One install of the rail. Flat and full bleed with square corners and a
    /// magenta edge marker when selected, the way the launcher lists its games.
    fn instance_row(
        ui: &mut egui::Ui,
        key: &str,
        name: &str,
        sub: &str,
        dot: Color32,
        selected: bool,
    ) -> egui::Response {
        // Una tarjeta por instancia, con aire entre ellas. La banda a todo lo
        // ancho con la seleccion en magenta macizo cargaba el raIl y no se
        // parecia al launcher.
        const ROW_PAD: i8 = 14;
        let outer_w = ui.available_width();
        let inner = egui::Frame::NONE
            .fill(if selected { seleccionado() } else { GLASS })
            .stroke(egui::Stroke::new(
                1.0_f32,
                if selected {
                    acento_a(150)
                } else {
                    EDGE
                },
            ))
            .corner_radius(RADIUS)
            .inner_margin(egui::Margin::symmetric(ROW_PAD, 7))
            .show(ui, |ui| {
                ui.set_width((outer_w - 2.0 * ROW_PAD as f32).max(60.0));
                // Un nombre largo no debe envolver la fila: se recorta y el
                // completo sale al pasar el raton.
                ui.add(
                    egui::Label::new(RichText::new(name).size(12.5).strong().color(TEXT))
                        .truncate(),
                )
                .on_hover_text(name);
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(9.0, 9.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.5, dot);
                    ui.add(
                        egui::Label::new(RichText::new(sub).size(10.5).color(SOFT))
                            .truncate(),
                    )
                    .on_hover_text(sub);
                });
            });
        if selected {
            let r = inner.response.rect;
            let accent = egui::Rect::from_min_size(
                egui::pos2(r.left() + 1.0, r.top() + 13.0),
                egui::vec2(3.0, (r.height() - 26.0).max(4.0)),
            );
            ui.painter().rect_filled(accent, 2.0, acento());
        }
        let resp = ui.interact(
            inner.response.rect,
            ui.id().with(("instance", key)),
            egui::Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_skin(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            let mut data = vec![32u8; (w * h * 4) as usize];
            for p in data.chunks_mut(4) {
                p[3] = 255;
            }
            writer.write_image_data(&data).unwrap();
        }
        out
    }

    #[test]
    fn skins_shared_store_keeps_active_and_falls_back_on_delete() {
        let dir = std::env::temp_dir().join(format!("rustium_skin_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("skin.png");
        std::fs::write(&src, png_skin(64, 64)).unwrap();
        let store_dir = dir.join("skins");
        let mut store = SkinStore::load_from(store_dir.clone());
        let name = store.add_from_file(&src, SkinModel::Classic).unwrap();
        assert_eq!(name, "skin");
        assert!(store.active_path().unwrap().is_file());
        let file = store.skins[0].file.clone();
        store.rename(&file, "Otra").unwrap();
        assert_eq!(store.skins[0].name, "Otra");
        let again = SkinStore::load_from(store_dir.clone());
        assert_eq!(again.skins[0].name, "Otra");
        assert_eq!(again.active.as_deref(), Some(file.as_str()));
        store.delete(&file).unwrap();
        assert!(store.skins.is_empty());
        assert!(store.active.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn skins_reject_bad_png_and_bad_size() {
        let dir = std::env::temp_dir().join(format!("rustium_skin_bad_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.png");
        std::fs::write(&bad, b"not a png").unwrap();
        let small = dir.join("small.png");
        std::fs::write(&small, png_skin(32, 32)).unwrap();
        let mut store = SkinStore::load_from(dir.join("skins"));
        assert!(matches!(
            store.add_from_file(&bad, SkinModel::Classic),
            Err(SkinError::BadPng)
        ));
        assert!(matches!(
            store.add_from_file(&small, SkinModel::Classic),
            Err(SkinError::BadSize)
        ));
        assert!(store.skins.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Cada extra del panel solo se ofrece donde la build lo usa de verdad.
    /// La tabla sale del bytecode de los jars y de las rutas del motor: ver
    /// `docs/VERIFICACION.md`, apartado "Opciones por build".
    #[test]
    fn las_opciones_extra_siguen_a_la_build() {
        // Pre-clasicas: RubyDung tiene F2/F3/F11, pero ni G ni brazo.
        for v in [GameVersion::Rd132211, GameVersion::Rd132328] {
            assert!(v.supports_coords());
            assert!(v.supports_shots());
            assert!(v.supports_fullscreen());
            assert!(!v.supports_g_repeat());
            assert!(!v.supports_skin());
        }
        // El tech test no tiene F3, F2 ni F11.
        assert!(!GameVersion::Rd131655.supports_coords());
        assert!(!GameVersion::Rd131655.supports_shots());
        assert!(!GameVersion::Rd131655.supports_fullscreen());
        // G suelta un zombi desde rd-20090515.
        assert!(GameVersion::Rd20090515.supports_g_repeat());
        assert!(GameVersion::Rd160052.supports_g_repeat());
        // mc- y c0.0.3a no pintan numero de version: F3 no tendria linea.
        for v in [
            GameVersion::Mc161607,
            GameVersion::Mc161648,
            GameVersion::C003a,
        ] {
            assert!(!v.supports_coords(), "{v:?}");
        }
        // Classic con jar: G si, piel no (no se dibuja el brazo).
        assert!(GameVersion::C0014a.supports_coords());
        assert!(GameVersion::C0014a.supports_g_repeat());
        assert!(!GameVersion::C0014a.supports_skin());
        assert!(!GameVersion::C0023a.supports_skin());
        // Mobs con otra piel: solo donde hay zombi/esqueleto/creeper.
        assert!(GameVersion::C0024.supports_alt_mobs());
        assert!(GameVersion::C0030S.supports_alt_mobs());
        assert!(!GameVersion::C0028.supports_alt_mobs());
        assert!(!GameVersion::C0014a.supports_alt_mobs());
        assert!(!GameVersion::Rd132328.supports_alt_mobs());
        // Survival: sin G en el jar; brazo (y piel) en 0.24-0.27 y 0.30-s.
        for v in [
            GameVersion::C0024,
            GameVersion::C0025,
            GameVersion::C0026,
            GameVersion::C0027,
            GameVersion::C0030S,
        ] {
            assert!(!v.supports_g_repeat(), "{v:?}");
            assert!(v.supports_skin(), "{v:?}");
        }
        // 0.28-0.30-c: creativo sin brazo dibujado.
        for v in [
            GameVersion::C0028,
            GameVersion::C0029,
            GameVersion::C0030C,
            GameVersion::C0030_01C,
        ] {
            assert!(!v.supports_skin(), "{v:?}");
            assert!(!v.supports_g_repeat(), "{v:?}");
        }
    }

    #[test]
    fn las_survival_test_reconocen_su_id_de_mojang() {
        let ids = version_file_ids(GameVersion::C0024);
        assert!(ids.contains(&"0.24_SURVIVAL_TEST"));
        assert!(ids.contains(&"c0.24_st_03"));
        let ids = version_file_ids(GameVersion::C0025);
        assert!(ids.contains(&"0.25_SURVIVAL_TEST"));
        assert!(ids.contains(&"c0.25_05_st"));
        // 0.27 solo se publico como c0.27_st.
        let ids = version_file_ids(GameVersion::C0027);
        assert!(ids.contains(&"0.27_SURVIVAL_TEST"));
        assert!(ids.contains(&"c0.27_st"));
    }

    #[test]
    fn version_textures_acepta_el_terrain_de_c025_05_st() {
        let base = std::env::temp_dir().join(format!("rustium-alias-{}", std::process::id()));
        let dir = base.join("versions").join("c0.25_05_st");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("terrain.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(version_textures(&base, GameVersion::C0025));
        std::fs::remove_dir_all(&base).ok();
    }

    fn hash(data: &[u8]) -> String {
        let mut h = sha256::Sha256::new();
        h.update(data);
        h.hex()
    }

    #[test]
    fn sha256_matches_the_published_vectors() {
        assert_eq!(
            hash(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let two_blocks = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            hash(two_blocks),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Coming in pieces has to give the same digest as in one go.
        let mut piece = sha256::Sha256::new();
        for chunk in two_blocks.chunks(7) {
            piece.update(chunk);
        }
        assert_eq!(
            piece.hex(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn a_family_world_migrates_to_rd132211_only() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("rustium-migracion-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let exe_dir = base.join("juego");
        std::fs::create_dir_all(&exe_dir).unwrap();

        // A Family-A world: only ids 0 (air) and 1 (block), nothing above.
        let mut blocks = vec![0u8; WORLD_BYTES];
        for i in blocks.iter_mut().step_by(97) {
            *i = 1;
        }
        let src = exe_dir.join("level.dat");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&blocks).unwrap();
        std::fs::write(&src, gz.finish().unwrap()).unwrap();

        let legacy_dir = base.join("mundo-legacy");
        let a_dir = base.join("mundo-a");
        std::fs::create_dir_all(&legacy_dir).unwrap();
        std::fs::create_dir_all(&a_dir).unwrap();

        // The legacy build does not own this world, so it takes nothing.
        migrate_old_world(GameVersion::Rd20090515, Some(&exe_dir), &legacy_dir);
        assert!(!legacy_dir.join("level.dat").exists());

        migrate_old_world(GameVersion::Rd132211, Some(&exe_dir), &a_dir);
        let dest = a_dir.join("level.dat");
        assert_eq!(std::fs::read(&dest).unwrap(), std::fs::read(&src).unwrap());
        assert_eq!(world_looks_legacy(&dest), Some(false));
        assert!(exe_dir.join("level.dat.migrated").exists());

        // Once only: the marker stops a second copy after this one is deleted.
        std::fs::remove_file(&dest).unwrap();
        migrate_old_world(GameVersion::Rd132211, Some(&exe_dir), &a_dir);
        assert!(!dest.exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn reconstructed_badge_is_only_a_label() {
        // The marker must never leak into ids or world folders.
        assert_eq!(GameVersion::C0013a.id(), "c0.0.13a");
        assert!(GameVersion::C0013a.reconstructed());
        assert_eq!(version_display(GameVersion::C0013a), "c0.0.13a  ·  REC  ·  BETA");
        assert!(!GameVersion::C0013a03.reconstructed());
        assert_eq!(version_display(GameVersion::C0013a03), "c0.0.13a_03  ·  BETA");
        assert!(!GameVersion::C0012a03.reconstructed());
        assert!(GameVersion::C0012a01.reconstructed());
        assert!(GameVersion::C0012a02.reconstructed());
        assert_eq!(GameVersion::C0012a01.id(), "c0.0.12a_01");
    }

    #[test]
    fn preclassics_survival_and_027_have_no_beta_badge() {
        for v in GameVersion::ALL {
            let label = version_display(v);
            // `beta()` es la unica fuente de la insignia; el test no la repite.
            if !v.beta() {
                assert!(!label.contains("BETA"), "{} is still BETA", v.id());
            } else {
                assert!(label.ends_with("BETA"), "{} is missing BETA", v.id());
            }
            if v.preclassic() {
                assert!(!label.contains("REC"));
            }
        }
        // 0.25 is beta again; 0.24 keeps its REC marker and stays out of beta.
        assert_eq!(
            version_display(GameVersion::C0024),
            format!("{}  ·  REC", GameVersion::C0024.id())
        );
        assert_eq!(
            version_display(GameVersion::C0025),
            format!("{}  ·  BETA", GameVersion::C0025.id())
        );
        assert_eq!(version_display(GameVersion::C0027), GameVersion::C0027.id());
        assert_eq!(version_display(GameVersion::Rd132211), "rd-132211");
        assert_eq!(version_display(GameVersion::Rd20090515), "rd-20090515");
        for l in [Lang::En, Lang::Es, Lang::Pt, Lang::Fr, Lang::De] {
            let news = recent_version_news(l);
            assert_eq!(news.len(), 13);
            assert!(news.iter().all(|n| !n.0.is_empty() && !n.3.is_empty()));
            assert!(!beta_note(l).is_empty());
        }
    }

    #[test]
    fn config_keeps_the_keys_of_other_versions() {
        let texto = config_texto(
            "lang=en\nnombre=Ana\ngame=c0.0.11a\nsens=0.70\n",
            Lang::Es,
            GameVersion::C0011a,
            "mi-mundo",
        );
        assert!(texto.contains("lang=es\n"));
        assert!(texto.contains("game=c0.0.11a\n"));
        assert!(texto.contains("inst=mi-mundo\n"));
        // Lo que escribio el juego o una version vieja sigue ahi.
        assert!(texto.contains("nombre=Ana\n"));
        assert!(texto.contains("sens=0.70\n"));
        assert!(!texto.contains("lang=en"));
        assert_eq!(texto.matches("game=").count(), 1);
    }

    #[test]
    fn la_ventana_cabe_siempre_en_la_pantalla() {
        let area = Area {
            x: 0,
            y: 0,
            w: 1536,
            h: 816,
        };
        let marco = (16, 38);
        let minimo = (1000, 600);

        // Cae por debajo del area util (barra de tareas): sube hasta el fondo.
        let (tam, pos, cambio) =
            ajusta_ventana((1120, 680), Some((128, 500)), area, marco, minimo);
        assert_eq!(tam, (1120, 680));
        assert_eq!(pos, (128, 98));
        assert!(cambio);

        // Mas grande que la pantalla y con la esquina fuera: se recorta y se
        // pega a la esquina del area util.
        let (tam, pos, cambio) =
            ajusta_ventana((2000, 1400), Some((-50, 0)), area, marco, minimo);
        assert_eq!(tam, (1520, 778));
        assert_eq!(pos, (0, 0));
        assert!(cambio);

        // Un caso que ya cabe no se toca.
        let (tam, pos, cambio) =
            ajusta_ventana((1120, 680), Some((50, 40)), area, marco, minimo);
        assert_eq!(tam, (1120, 680));
        assert_eq!(pos, (50, 40));
        assert!(!cambio);

        // Sin posicion guardada se centra.
        let (tam, pos, cambio) = ajusta_ventana((1120, 680), None, area, marco, minimo);
        assert_eq!(tam, (1120, 680));
        assert_eq!(pos, (200, 49));
        assert!(cambio);
    }

    #[test]
    fn la_ventana_se_guarda_por_su_clave_en_config() {
        let previo = "lang=es\ngame=0.30-s\nwin=800x600\nwinpos=10,20\n";
        let texto = geometria_a_texto(&previo, (1120, 680), (5, 6));
        // El resto de claves se queda y `win=` sale una sola vez.
        assert!(texto.contains("game=0.30-s\n"));
        assert!(texto.contains("lang=es\n"));
        assert_eq!(texto.matches("win=").count(), 1);
        assert_eq!(texto.matches("winpos=").count(), 1);
        let leida = parse_geometria(&texto);
        assert_eq!(leida.tam, (1120, 680));
        assert_eq!(leida.pos, Some((5, 6)));
        // Un config sin geometria da cero y sin posicion.
        let vacia = parse_geometria("lang=en\n");
        assert_eq!(vacia.tam, (0, 0));
        assert_eq!(vacia.pos, None);
    }

    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temp() {
        let base = std::env::temp_dir().join(format!("rustium-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let file = base.join("config.txt");
        std::fs::write(&file, "viejo").unwrap();
        escribir_atomico(&file, "nuevo\n");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "nuevo\n");
        assert!(!file.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolution_and_folder_are_stored_per_instance() {
        assert_eq!(parse_resolution("", ""), (0, 0));
        assert_eq!(parse_resolution("1280", "720"), (1280, 720));
        // A half-typed or out-of-range size falls back to the build's own size.
        assert_eq!(parse_resolution("1280", ""), (1280, 0));
        assert_eq!(parse_resolution("100", "720"), (0, 720));
        assert_eq!(parse_custom_dir("   "), None);

        let mut inst = Instance::fresh(GameVersion::C0011a);
        assert_eq!(instance_dir(&inst), worlds_root().join(&inst.id));
        inst.dir = Some(std::env::temp_dir().join("rustium-instance-world"));
        assert_eq!(instance_dir(&inst), inst.dir.clone().unwrap());
    }

    #[test]
    fn el_test_de_rendimiento_usa_la_version_elegida() {
        let lista = vec![
            Instance::fresh(GameVersion::Rd132211),
            Instance::fresh(GameVersion::C0011a),
        ];
        // The first instance picks rd-132211 and the second c0.0.11a: the
        // benchmark must follow the row, not a fixed build.
        assert_eq!(
            ui::bench_game(&lista, 0, GameVersion::C0025),
            GameVersion::Rd132211
        );
        assert_eq!(
            ui::bench_game(&lista, 1, GameVersion::C0025),
            GameVersion::C0011a
        );
        // No instance: the saved build is the fallback, never a hardcoded one.
        assert_eq!(ui::bench_game(&[], 0, GameVersion::C0025), GameVersion::C0025);
        assert!(ui::bench_measurable(GameVersion::Rd132211));
        assert!(ui::bench_measurable(GameVersion::C0011a));
        assert!(!ui::bench_measurable(GameVersion::Rd131655));
    }

    #[test]
    fn el_acceso_al_panel_pide_un_clic_por_segundo() {
        let t0 = std::time::Instant::now();
        let (c, p) = acceso_logo_clic(0, None, t0);
        assert_eq!(c, 1);
        // Un clic demasiado rápido no cuenta ni mueve el reloj.
        let (c2, p2) =
            acceso_logo_clic(c, p, t0 + std::time::Duration::from_millis(400));
        assert_eq!((c2, p2), (1, p));
        // Tras un segundo, el clic cuenta.
        let (c3, p3) =
            acceso_logo_clic(c2, p2, t0 + std::time::Duration::from_millis(1000));
        assert_eq!(c3, 2);
        // Una pausa larga vuelve a empezar.
        let (c4, _) = acceso_logo_clic(c3, p3, t0 + std::time::Duration::from_secs(4));
        assert_eq!(c4, 1);
    }

    #[test]
    fn untouched_default_instances_fold_into_one() {
        let all: Vec<Instance> = GameVersion::ALL
            .iter()
            .copied()
            .map(Instance::fresh)
            .collect();
        let folded = collapse_untouched_defaults(all);
        assert_eq!(folded.len(), 1);
        assert_eq!(folded[0].game, GameVersion::Rd132211);
        assert_eq!(folded[0].name, GameVersion::Rd132211.id());

        // A renamed row is a choice the player made: it survives the fold, next
        // to the one default instance.
        let mut renamed: Vec<Instance> = GameVersion::ALL
            .iter()
            .copied()
            .map(Instance::fresh)
            .collect();
        renamed[3].name = "Mi mundo".to_string();
        let kept = collapse_untouched_defaults(renamed);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].game, GameVersion::Rd132211);
        assert_eq!(kept[1].name, "Mi mundo");
    }

    #[test]
    fn instances_save_and_load_with_folder_and_resolution() {
        let base = std::env::temp_dir().join(format!("rustium-instances-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let file = base.join("instances.txt");
        let carpeta = base.join("mi mundo con espacios");

        let mut con_carpeta = Instance::fresh(GameVersion::Rd132211);
        con_carpeta.name = "Cueva de prueba".to_string();
        con_carpeta.dir = Some(carpeta.clone());
        con_carpeta.width = 1280;
        con_carpeta.height = 720;
        con_carpeta.shots = false;

        let mut automatica = Instance::fresh(GameVersion::C0011a);
        automatica.width = 1024;
        automatica.height = 0;

        save_instances_to(&file, &[con_carpeta.clone(), automatica.clone()]);

        let cargadas = load_instances_from(&file).expect("la lista guardada se tiene que leer");
        assert_eq!(cargadas.len(), 2);
        let a = &cargadas[0];
        assert_eq!(a.id, con_carpeta.id);
        assert_eq!(a.name, "Cueva de prueba");
        assert_eq!(a.game, GameVersion::Rd132211);
        assert_eq!(a.dir.as_deref(), Some(carpeta.as_path()));
        assert_eq!((a.width, a.height), (1280, 720));
        assert!(!a.shots && a.coords);
        // El juego abre la carpeta cargada, no la que saldria del id.
        assert_eq!(instance_dir(a), carpeta);

        let b = &cargadas[1];
        assert_eq!(b.dir, None);
        assert_eq!(instance_dir(b), worlds_root().join(&b.id));
        assert_eq!((b.width, b.height), (1024, 0));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn instances_save_and_load_preserves_the_event_instance() {
        let base = std::env::temp_dir().join(format!("rustium-event-inst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let file = base.join("instances.txt");

        let ev = instancia_evento_nueva(EVENTO_INSTANCIA_ID.to_string());
        let mut normal = Instance::fresh(GameVersion::C0030S);
        normal.name = "Normal".to_string();
        save_instances_to(&file, &[ev.clone(), normal.clone()]);

        let cargadas = load_instances_from(&file).unwrap();
        assert_eq!(cargadas.len(), 2);
        let a = &cargadas[0];
        assert_eq!(a.id, EVENTO_INSTANCIA_ID);
        assert_eq!(a.name, EVENTO_NOMBRE);
        assert_eq!(a.game, GameVersion::C0030S);
        assert!(a.evento);
        assert!(!cargadas[1].evento);

        // Un archivo anterior (sin la ultima columna) sigue leyendo las filas normales.
        let viejo = base.join("viejo.txt");
        std::fs::write(
            &viejo,
            "rd-132211|Viejo|rd-132211|1|1|1|0||0|0||0\n",
        )
        .unwrap();
        let leido = load_instances_from(&viejo).unwrap();
        assert_eq!(leido.len(), 1);
        assert!(!leido[0].evento);
        assert_eq!(leido[0].name, "Viejo");

        // Marcar evento en otra build no vale: solo 0.30-s es la exclusiva.
        let raro = base.join("raro.txt");
        std::fs::write(
            &raro,
            "raro|Raro|c0.0.11a|1|1|1|0||0|0||0|1\n",
        )
        .unwrap();
        let leido = load_instances_from(&raro).unwrap();
        assert_eq!(leido.len(), 1);
        assert!(!leido[0].evento);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn el_evento_crea_una_instancia_fija_y_la_reutiliza() {
        let mut lista = vec![Instance::fresh(GameVersion::Rd132211)];
        let i = asegurar_instancia_evento(&mut lista);
        assert_eq!(lista.len(), 2);
        let ev = lista[i].clone();
        assert_eq!(ev.id, EVENTO_INSTANCIA_ID);
        assert_eq!(ev.name, EVENTO_NOMBRE);
        assert_eq!(ev.game, GameVersion::C0030S);
        assert!(ev.evento);

        // Abrir el .rustium otra vez reutiliza la misma fila.
        let j = asegurar_instancia_evento(&mut lista);
        assert_eq!(i, j);
        assert_eq!(lista.len(), 2);

        assert_eq!(
            version_instancia(&ev),
            format!("0.30-s · {EVENTO_ETIQUETA}")
        );
        let normal = Instance::fresh(GameVersion::C0030S);
        assert_eq!(
            version_instancia(&normal),
            version_display(GameVersion::C0030S)
        );

        // Si otra instancia ya tiene el id fijo, la del evento usa otro id.
        let mut ocupada = vec![Instance::fresh(GameVersion::Rd132211)];
        ocupada[0].id = EVENTO_INSTANCIA_ID.to_string();
        let k = asegurar_instancia_evento(&mut ocupada);
        assert_eq!(ocupada.len(), 2);
        assert_eq!(ocupada[k].id, format!("{EVENTO_INSTANCIA_ID}-2"));
        assert!(!ocupada[0].evento);
    }

    #[test]
    fn a_new_instance_never_takes_the_folder_of_a_deleted_one() {
        let root = std::env::temp_dir().join(format!("rustium-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The deleted instance kept its world folder, as the launcher promises.
        std::fs::create_dir_all(root.join("c0.0.11a-2")).unwrap();
        let vivas = vec![Instance::fresh(GameVersion::C0011a)];

        assert_eq!(
            unique_instance_id_in(&vivas, GameVersion::C0011a, &root),
            "c0.0.11a-3"
        );

        // If that folder is gone too, the id can be used again safely.
        std::fs::remove_dir_all(root.join("c0.0.11a-2")).unwrap();
        assert_eq!(
            unique_instance_id_in(&vivas, GameVersion::C0011a, &root),
            "c0.0.11a-2"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn installers_must_come_over_https() {
        assert!(https_ok("https://github.com/x/y/releases/download/v1/setup.exe"));
        assert!(https_ok("http://127.0.0.1:8000/setup.exe"));
        assert!(https_ok("http://localhost:8099/setup.exe"));
        assert!(https_ok("http://[::1]:8099/setup.exe"));
        assert!(!https_ok("http://example.com/setup.exe"));
        assert!(!https_ok("javascript:alert(1)"));
        assert!(!https_ok("https://example.com/a b.exe"));
        assert!(!https_ok(""));
    }

    #[test]
    fn a_name_that_only_starts_like_loopback_is_not_this_machine() {
        assert!(!is_loopback("localhost.example.com/setup.exe"));
        assert!(!is_loopback("127.0.0.1.example.com/setup.exe"));
        assert!(!is_loopback("[::1]example.com/setup.exe"));
        assert!(!is_loopback("127.0.0.1:99999/setup.exe"));
        assert!(!is_loopback("localhost.attacker:8099/x.exe"));
        assert!(is_loopback("127.0.0.1"));
        assert!(is_loopback("LOCALHOST:8000/x"));
        assert!(is_loopback("user:pw@[::1]:8099/x"));
    }

    #[test]
    fn la_nota_de_release_solo_toma_el_espanol_y_sin_markdown() {
        // Forma real de las releases 0.4.x: titulo `##`, parrafo, lista con
        // negritas y `---` antes de la version inglesa.
        let body = "## Rustium 0.4.12 — el launcher y la barra rápida\n\n\
Esta versión lleva el launcher a la página de instancias.\n\n\
### Escritorio\n\n\
- **Página de instancias**, con su lista.\n\
- **Teclas 1-9** en `0.28`-`0.30c`: cambian de casilla.\n\n\
---\n\n## Rustium 0.4.12 — the launcher\n\nThis version brings...";
        let nota = ui::nota_release(body);
        assert!(!nota.contains("**"), "quedan negritas: {nota}");
        assert!(!nota.contains('#'), "quedan titulos: {nota}");
        assert!(!nota.contains("This version"), "se colo el ingles: {nota}");
        assert!(nota.starts_with("Esta versión lleva el launcher"), "{nota}");
        assert!(nota.contains("Página de instancias"), "{nota}");
        assert!(nota.contains("Teclas 1-9"), "{nota}");
        // La tarjeta cerrada se queda en el primer parrafo.
        let corto = ui::resumen_release(body);
        assert_eq!(corto, "Esta versión lleva el launcher a la página de instancias.");
    }

    #[test]
    fn la_nota_limpia_tablas_html_y_casillas() {
        let body = "Rustium 0.5.3

| Cambio | Detalle |
|---|---|
| Sonido | Mejor |

<br>

- [x] **Hecho**
- [ ] Pendiente
";
        let nota = ui::nota_release(body);
        assert!(!nota.contains('|'), "quedan barras: {nota}");
        assert!(!nota.contains("---"), "quedan separadores: {nota}");
        assert!(!nota.contains('<'), "queda html: {nota}");
        assert!(!nota.contains("[x]") && !nota.contains("[ ]"), "quedan casillas: {nota}");
        assert!(nota.contains("Hecho"), "{nota}");
        assert!(nota.contains("Pendiente"), "{nota}");
    }

    #[test]
    fn las_releases_reales_dejan_su_primer_parrafo_limpio() {
        // Copiado de la API de GitHub (0.4.12, 0.4.11 y 0.4.10): cada nota
        // empieza con el titulo, un parrafo corto y luego la lista.
        let casos = [
            (
                "## Rustium 0.4.12 — el launcher y la barra rápida\n\nEsta versión lleva el launcher a la página de instancias y cierra el careo de la barra rápida contra los jars.\n\n### Escritorio\n\n- **Página de instancias**\n\n---\n\n## Rustium 0.4.12 — the launcher",
                "Esta versión lleva el launcher a la página de instancias y cierra el careo de la barra rápida contra los jars.",
            ),
            (
                "## Rustium 0.4.11 — teclas que faltaban o sobraban\n\nEsta versión ajusta tres teclas de las Classic para que hagan lo mismo que su jar.\n\n### Escritorio\n\n- **R solo donde el jar la tiene.**\n",
                "Esta versión ajusta tres teclas de las Classic para que hagan lo mismo que su jar.",
            ),
            (
                "## Rustium 0.4.10 — las teclas de las Classic salen del jar\n\nEsta versión sigue el careo de las Classic contra los jars instalados.\n\n### Escritorio\n",
                "Esta versión sigue el careo de las Classic contra los jars instalados.",
            ),
        ];
        for (cuerpo, esperado) in casos {
            assert_eq!(ui::resumen_release(cuerpo), esperado);
            assert!(!ui::nota_release(cuerpo).contains('#'));
        }
    }

    #[test]
    fn el_cuerpo_json_de_una_release_llega_con_sus_saltos() {
        // La API de GitHub manda el cuerpo con `\n` escapado. Si se queda asi,
        // el separador de idioma no es una linea y el markdown no se limpia.
        let raw = r#"{"tag_name":"v0.4.13","name":"Rustium 0.4.13","body":"Rustium 0.4.13\n\n- Punto uno.\n- Punto dos.\n\n---\n\nRustium 0.4.13\n\n- English point."}"#;
        let body = json_field(raw, "body").expect("body");
        assert!(body.contains("\n- Punto uno."), "{body:?}");
        assert!(!body.contains("\\n"));
        let nota = ui::nota_release(&body);
        assert!(nota.contains("Punto uno."), "{nota}");
        assert!(nota.contains("Punto dos."), "{nota}");
        assert!(!nota.to_lowercase().contains("english"), "{nota}");
        assert!(!nota.contains('-'), "quedan guiones de lista: {nota}");
    }

    #[test]
    fn el_json_unicode_de_una_release_se_lee_bien() {
        let raw = r#"{"body":"a\u00f1o, versi\u00f3n"}"#;
        assert_eq!(json_field(raw, "body").as_deref(), Some("año, versión"));
    }

    #[test]
    fn las_fechas_numericas_ordenan_de_mas_nueva_a_mas_vieja() {
        assert_eq!(date_key("11/12/2026"), 20261211);
        assert_eq!(date_key("10/12/2026"), 20261210);
        assert!(date_key("11/12/2026") > date_key("10/12/2026"));
        // El formato con mes en letras sigue funcionando.
        assert_eq!(date_key("24 nov 2026"), 20261124);
    }

    #[test]
    fn la_nota_larga_corta_por_palabra() {
        let body = format!("{}\n", "palabra ".repeat(300));
        let nota = ui::nota_release(&body);
        assert!(nota.ends_with('…'), "{nota}");
        assert!(!nota.contains("palabr…"), "corta a mitad de palabra: {nota}");
    }

    #[test]
    fn release_keeps_the_digest_and_drops_plain_http() {
        let body = r#"{"tag_name":"v0.2.0","html_url":"https://github.com/DandiMC/Rustium/releases/tag/v0.2.0",
        "assets":[{"browser_download_url":"https://github.com/DandiMC/Rustium/releases/download/v0.2.0/setup.exe",
        "size":1037,"digest":"sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"}]}"#;
        let u = parse_release(body).expect("release");
        assert_eq!(u.version, "v0.2.0");
        assert_eq!(u.setup_size, 1037);
        assert_eq!(
            u.setup_sha256.as_deref(),
            Some("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08")
        );
        let plain = body.replace("https://github.com/DandiMC", "http://github.com/DandiMC");
        assert!(parse_release(&plain).expect("release").setup_url.is_none());
    }

    #[test]
    fn the_installer_comes_from_its_own_asset() {
        // The notes file is published first and wrongly lists a digest before its
        // url: the installer has to be read from its own object, `.exe` first.
        let body = r#"{"tag_name":"v0.3.0","assets":[
            {"digest":"sha256:1111111111111111111111111111111111111111111111111111111111111111",
             "name":"notes.txt","browser_download_url":"https://x/notes.txt","size":10},
            {"name":"Rustium-0.3.0-setup.exe","size":4242,"digest":"sha256:2222222222222222222222222222222222222222222222222222222222222222",
             "browser_download_url":"https://x/Rustium-0.3.0-setup.exe"}]}"#;
        let u = parse_release(body).expect("release");
        assert_eq!(u.setup_url.as_deref(), Some("https://x/Rustium-0.3.0-setup.exe"));
        assert_eq!(u.setup_size, 4242);
        assert_eq!(
            u.setup_sha256.as_deref(),
            Some("2222222222222222222222222222222222222222222222222222222222222222")
        );
        // The notes file alone is still a candidate, so the banner can say why it
        // will not run it.
        let notes_only = r#"{"tag_name":"v0.3.0","assets":[
            {"name":"notes.txt","browser_download_url":"https://x/notes.txt","size":10}]}"#;
        let u = parse_release(notes_only).expect("release");
        assert_eq!(u.setup_url.as_deref(), Some("https://x/notes.txt"));
        assert!(u.setup_sha256.is_none());
    }

    #[test]
    fn github_prints_the_digest_before_the_url() {
        // Field order copied from a live release: `size` and `digest` come before
        // `browser_download_url`, so reading forward from the url finds neither.
        let body = r#"{"tag_name":"v0.1.2","html_url":"https://github.com/DandiMC/Rustium/releases/tag/v0.1.2",
        "assets":[{"url":"https://api.github.com/repos/DandiMC/Rustium/releases/assets/1",
        "name":"Rustium-0.1.2-setup.exe","content_type":"application/octet-stream",
        "state":"uploaded","size":10416774,
        "digest":"sha256:e4b6dfc935c6911a32c6379790a78240b5ff18b6067ee6f39363ffc8c5947726",
        "download_count":0,"created_at":"2026-11-18T16:12:27Z",
        "browser_download_url":"https://github.com/DandiMC/Rustium/releases/download/v0.1.2/Rustium-0.1.2-setup.exe"}],
        "tarball_url":"https://api.github.com/repos/DandiMC/Rustium/tarball/v0.1.2",
        "body":"{\"note\":\"a brace } and a quote \\\" inside\"}"}"#;
        let u = parse_release(body).expect("release");
        assert_eq!(
            u.setup_url.as_deref(),
            Some("https://github.com/DandiMC/Rustium/releases/download/v0.1.2/Rustium-0.1.2-setup.exe")
        );
        assert_eq!(u.setup_size, 10416774);
        assert_eq!(
            u.setup_sha256.as_deref(),
            Some("e4b6dfc935c6911a32c6379790a78240b5ff18b6067ee6f39363ffc8c5947726")
        );
        assert!(is_newer(&u.version, "0.1.0"));
    }

    #[test]
    fn la_config_de_red_se_lee_normaliza_y_conserva_el_resto() {
        let previo = "lang=es\ngame=0.30-s\nred=ANFITRION\nred_ip=  192.168.1.20  \nred_puerto=45731\nred_nombre=Dani\nwin=800x600\n";
        let (modo, ip, puerto, nombre) = parse_red(previo);
        assert_eq!(modo, "host");
        assert_eq!(ip, "192.168.1.20");
        assert_eq!(puerto, "45731");
        assert_eq!(nombre, "Dani");

        // Una config vieja con `red_ip=host:puerto` separa el puerto.
        let (modo, ip, puerto, _) = parse_red("red=join\nred_ip=10.0.0.5:46000\n");
        assert_eq!((modo.as_str(), ip.as_str(), puerto.as_str()), ("join", "10.0.0.5", "46000"));

        // Valores raros se normalizan a un jugador; el resto de claves intacto.
        let nuevo = red_a_texto(previo, "cliente", "10.0.0.5\r\n", "5000", "  Ana\t");
        assert!(nuevo.contains("lang=es\n"));
        assert!(nuevo.contains("game=0.30-s\n"));
        assert!(nuevo.contains("win=800x600\n"));
        assert_eq!(nuevo.matches("red=").count(), 1);
        assert!(nuevo.contains("red=join\n"));
        assert!(nuevo.contains("red_ip=10.0.0.5\n"));
        assert!(nuevo.contains("red_puerto=5000\n"));
        assert!(nuevo.contains("red_nombre=Ana\n"));
        let (modo, ip, puerto, nombre) = parse_red(&nuevo);
        assert_eq!(
            (modo.as_str(), ip.as_str(), puerto.as_str(), nombre.as_str()),
            ("join", "10.0.0.5", "5000", "Ana")
        );

        // Sin puerto escrito se guarda el del juego.
        let juego = red_a_texto("", "join", "mi-servidor.net", "", "");
        assert!(juego.contains("red_ip=mi-servidor.net\n"));
        assert!(juego.contains("red_puerto=45731\n"));

        // Un modo desconocido y campos vacios quedan limpios.
        let solo = red_a_texto(&nuevo, "otro", "  ", "", "");
        assert!(solo.contains("red=\n"));
        assert!(solo.contains("red_ip=\n"));
        assert!(solo.contains("red_puerto=\n"));
        assert!(solo.contains("red_nombre=\n"));
        let (modo, ip, puerto, nombre) = parse_red(&solo);
        assert!(modo.is_empty() && ip.is_empty() && puerto.is_empty() && nombre.is_empty());
    }

    #[test]
    fn el_destino_admite_host_puerto_y_puerto_suelto() {
        let d = parse_destino("192.168.1.20", "5000").unwrap();
        assert_eq!((d.host.as_str(), d.puerto), ("192.168.1.20", 5000));
        assert_eq!(d.direccion(), "192.168.1.20:5000");
        // Puerto vacio: se usa el del juego.
        let d = parse_destino("mi-servidor.net", "").unwrap();
        assert_eq!((d.host.as_str(), d.puerto), ("mi-servidor.net", PUERTO_RED));
        // `host:puerto` escrito en el campo de la IP.
        let d = parse_destino("10.0.0.7:46000", "  ").unwrap();
        assert_eq!((d.host.as_str(), d.puerto), ("10.0.0.7", 46000));
        assert_eq!(parse_destino("", "45731"), Err("host"));
        assert_eq!(parse_destino("mal host", "45731"), Err("host"));
        assert_eq!(parse_destino("10.0.0.7", "0"), Err("puerto"));
        assert_eq!(parse_destino("10.0.0.7", "70000"), Err("puerto"));
        assert_eq!(parse_destino("10.0.0.7", "abc"), Err("puerto"));
    }

    #[test]
    fn los_servidores_guardados_se_escriben_y_se_leen() {
        let lista = vec![
            ServidorGuardado {
                nombre: "Casa de Dani".to_string(),
                host: "192.168.1.20".to_string(),
                puerto: 45731,
            },
            ServidorGuardado {
                nombre: "Online|mal".to_string(),
                host: "mi-servidor.net".to_string(),
                puerto: 46000,
            },
        ];
        let texto = servers_a_texto(&lista);
        assert_eq!(
            texto,
            "Casa de Dani|192.168.1.20|45731\nOnline mal|mi-servidor.net|46000\n"
        );
        let leidos = parse_servers(&texto);
        assert_eq!(leidos.len(), 2);
        assert_eq!(leidos[0], lista[0]);
        assert_eq!(leidos[1].nombre, "Online mal");
        assert_eq!((leidos[1].host.as_str(), leidos[1].puerto), ("mi-servidor.net", 46000));

        // Lineas rotas se saltan; repetidos se quedan una vez; sin nombre usa la direccion.
        let raro = "rota\n|192.168.1.9|45731\n\n|mal host|45731\nRepetido|192.168.1.20|45731\nOtra|192.168.1.20|45731\n";
        let leidos = parse_servers(raro);
        assert_eq!(leidos.len(), 2);
        assert_eq!(leidos[0].nombre, "192.168.1.9:45731");
        assert_eq!(leidos[1].nombre, "Repetido");
        assert!(parse_servers("").is_empty());
    }

    #[test]
    fn un_rustium_normal_aplica_servidor_sin_activar_el_evento() {
        let a = parse_rustium(
            "# Rustium\nmodo=unirse\nip=192.168.1.20\npuerto=45731\n",
        );
        assert_eq!(a.modo, "join");
        assert_eq!(a.ip, "192.168.1.20");
        assert_eq!(a.puerto, "45731");
        assert!(!a.es_evento());

        // Sin modo pero con IP: se entiende que es para unirse.
        let a = parse_rustium("host=mi-servidor.net\n");
        assert_eq!((a.modo.as_str(), a.ip.as_str(), a.puerto.as_str()), ("join", "mi-servidor.net", ""));
        assert!(!a.es_evento());

        // `host:puerto` en la IP se separa; JSON plano tambien vale.
        let a = parse_rustium("{\"modo\": \"host\", \"ip\": \"10.0.0.7:46000\"}");
        assert_eq!((a.modo.as_str(), a.ip.as_str(), a.puerto.as_str()), ("host", "10.0.0.7", "46000"));
        assert!(!a.es_evento());

        // Cualquier otro id o tipo no dispara el evento.
        let a = parse_rustium("modo=join\nip=10.0.0.7\nevento=otro-evento\n");
        assert!(!a.es_evento());
        let a = parse_rustium("modo=join\ntipo=evento-030s\n");
        assert!(!a.es_evento());
        // Vacio: nada de red ni evento.
        let a = parse_rustium("");
        assert_eq!(a, ArchivoRustium::default());
        assert!(!a.es_evento());
    }

    #[test]
    fn solo_el_rustium_del_evento_activa_la_version_exclusiva() {
        let evento = format!(
            "# Evento\nmodo=join\nip=192.168.1.50\npuerto=45731\nevento={}\n",
            EVENTO_RUSTIUM_ID
        );
        let a = parse_rustium(&evento);
        assert!(a.es_evento());
        assert_eq!(a.modo, "join");
        assert_eq!(a.ip, "192.168.1.50");
        // El identificador del evento no es una palabra generica.
        assert!(EVENTO_RUSTIUM_ID.len() >= 16);
        // Nombre de version y etiqueta que pide el evento.
        assert_eq!(EVENTO_NOMBRE, "Evento 0.30s Classic");
        assert_eq!(EVENTO_ETIQUETA, "Versión Exclusiva");
        // El archivo del evento de prueba que se reparte lleva el id.
        let muestra = format!(
            "# Rustium - archivo del evento 0.30s Classic\nmodo=join\nip=192.168.1.50\npuerto=45731\nevento={}\n",
            EVENTO_RUSTIUM_ID
        );
        let m = parse_rustium(&muestra);
        assert!(m.es_evento());
        assert_eq!(m.modo, "join");
        assert!(!m.ip.is_empty());
    }

    #[test]
    fn el_archivo_rustium_del_evento_no_toca_nombre_ni_skin() {
        let txt = "modo=host\nservidor=10.0.0.7\npuerto=5000\nnombre=Ajeno\nskin=otra.png\n";
        let a = parse_rustium(txt);
        assert_eq!(a.modo, "host");
        assert_eq!(a.ip, "10.0.0.7");
        assert_eq!(a.puerto, "5000");
        // Claves desconocidas (nombre/skin) se ignoran: las pone el jugador.
        assert!(a.evento.is_empty());
        assert!(!a.es_evento());
    }

    fn archivo_pe_minimo() -> Vec<u8> {
        let mut b = vec![0u8; 0x80];
        b[0] = b'M';
        b[1] = b'Z';
        b[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b
    }

    fn zip_rustium(manifiesto: &str, entradas: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut escritor = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        escritor.start_file("rustium.txt", opt).unwrap();
        escritor.write_all(manifiesto.as_bytes()).unwrap();
        for (nombre, bytes) in entradas {
            escritor.start_file(*nombre, opt).unwrap();
            escritor.write_all(bytes).unwrap();
        }
        escritor.finish().unwrap().into_inner()
    }

    fn carpeta_temporal(etiqueta: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("rustium-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn un_rustium_zip_lee_manifiesto_y_exe_embebido() {
        let base = carpeta_temporal("rustium-zip-ok");
        let path = base.join("Evento.rustium");
        let pe = archivo_pe_minimo();
        let manifiesto = format!(
            "modo=join\nip=192.168.1.50\npuerto=45730\nevento={EVENTO_RUSTIUM_ID}\ngame=0.30-s\nexe=RUSTIUM_EVENTO.EXE\n"
        );
        std::fs::write(&path, zip_rustium(&manifiesto, &[(EXE_EVENTO, pe.as_slice())])).unwrap();

        let a = leer_rustium(&path).expect("el zip autocontenido se tiene que leer");
        assert_eq!(a.modo, "join");
        assert_eq!(a.ip, "192.168.1.50");
        assert_eq!(a.puerto, "45730");
        assert!(a.es_evento());
        assert_eq!(a.game, "0.30-s");
        // El nombre declarado se normaliza al fijo y los bytes quedan listos.
        assert_eq!(a.exe, EXE_EVENTO);
        assert_eq!(a.exe_bytes.as_deref(), Some(pe.as_slice()));
        assert_eq!(GameVersion::from_id(&a.game), Some(GameVersion::C0030S));

        // Un manifiesto con `exe=` vacio se acepta sin bytes para que el
        // lanzador use el ejecutable que ya este al alcance.
        let sin_exe = base.join("sin-exe.rustium");
        std::fs::write(
            &sin_exe,
            zip_rustium("modo=join\nip=192.168.1.50\npuerto=45730\nexe=\n", &[]),
        )
        .unwrap();
        let a = leer_rustium(&sin_exe).unwrap();
        assert_eq!(a.modo, "join");
        assert!(a.exe.is_empty());
        assert_eq!(a.exe_bytes, None);
        assert!(!a.es_evento());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn un_rustium_zip_rechaza_exe_invalido_o_nombre_inseguro() {
        let base = carpeta_temporal("rustium-zip-bad");
        let pe = archivo_pe_minimo();

        // Nombres que no son exactamente el ejecutable fijo se rechazan.
        for (i, nombre) in [
            "../rustium_evento.exe",
            "sub/rustium_evento.exe",
            "sub\\rustium_evento.exe",
            "otro.exe",
            "C:rustium_evento.exe",
            "rustium_evento.exe\0",
        ]
        .iter()
        .enumerate()
        {
            let path = base.join(format!("nombre-{i}.rustium"));
            let manifiesto = format!("modo=join\nip=10.0.0.7\nexe={nombre}\n");
            std::fs::write(
                &path,
                zip_rustium(&manifiesto, &[(EXE_EVENTO, pe.as_slice())]),
            )
            .unwrap();
            assert!(leer_rustium(&path).is_none(), "nombre aceptado: {nombre:?}");
        }

        // PE invalido: basura, o MZ con e_lfanew fuera de rango.
        for (i, bytes) in [
            b"no es un ejecutable".as_slice(),
            &{
                let mut malo = archivo_pe_minimo();
                malo[0x3C..0x40].copy_from_slice(&0x1000u32.to_le_bytes());
                malo
            }[..],
        ]
        .iter()
        .enumerate()
        {
            let path = base.join(format!("pe-{i}.rustium"));
            std::fs::write(
                &path,
                zip_rustium("modo=join\nip=10.0.0.7\nexe=rustium_evento.exe\n", &[(EXE_EVENTO, bytes)]),
            )
            .unwrap();
            assert!(leer_rustium(&path).is_none());
        }

        // Manifiesto que declara el exe pero el ZIP no lo trae.
        let sin_entrada = base.join("sin-entrada.rustium");
        std::fs::write(
            &sin_entrada,
            zip_rustium("modo=join\nip=10.0.0.7\nexe=rustium_evento.exe\n", &[]),
        )
        .unwrap();
        assert!(leer_rustium(&sin_entrada).is_none());

        // ZIP roto, sin manifiesto, manifiesto vacio o sin campos conocidos.
        let casos: Vec<(&str, Vec<u8>)> = vec![
            ("roto.rustium", b"PK\x03\x04roto".to_vec()),
            ("sin-manifiesto.rustium", zip_rustium("", &[("otro.txt", b"x")])),
            ("vacio.rustium", zip_rustium("", &[])),
            ("ajeno.rustium", zip_rustium("nombre=x\nskin=y.png\n", &[])),
        ];
        for (nombre, data) in casos {
            let path = base.join(nombre);
            std::fs::write(&path, data).unwrap();
            assert!(leer_rustium(&path).is_none(), "aceptado: {nombre}");
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn leer_rustium_conserva_el_texto_plano() {
        let base = carpeta_temporal("rustium-texto");
        let path = base.join("normal.rustium");
        std::fs::write(
            &path,
            "# Rustium\nmodo=unirse\nip=192.168.1.20\npuerto=45731\n",
        )
        .unwrap();
        let a = leer_rustium(&path).unwrap();
        assert_eq!(
            (a.modo.as_str(), a.ip.as_str(), a.puerto.as_str()),
            ("join", "192.168.1.20", "45731")
        );
        assert_eq!(a.exe_bytes, None);
        assert!(!a.es_evento());
        assert!(leer_rustium(&base.join("normal.txt")).is_none());
        let zip = base.join("zip.txt");
        std::fs::write(&zip, zip_rustium("modo=join\nip=10.0.0.7\n", &[])).unwrap();
        assert!(leer_rustium(&zip).is_none());
        let roto = base.join("roto.rustium");
        std::fs::write(&roto, [0xff, 0xfe, 0xfd]).unwrap();
        assert!(leer_rustium(&roto).is_none());
        // Texto sin ningun campo conocido tampoco vale.
        for (nombre, txt) in [
            ("vacio.rustium", ""),
            ("ajeno.rustium", "hola\nnombre=x\n"),
            ("comentario.rustium", "# solo un comentario\n"),
        ] {
            let p = base.join(nombre);
            std::fs::write(&p, txt).unwrap();
            assert!(leer_rustium(&p).is_none(), "aceptado: {nombre}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn instalar_el_exe_del_evento_no_reescribe_si_es_identico() {
        let base = carpeta_temporal("rustium-instalar");
        let destino = base.join(EXE_EVENTO);
        let pe = archivo_pe_minimo();

        assert!(escribir_exe_evento(&destino, &pe).unwrap());
        assert_eq!(std::fs::read(&destino).unwrap(), pe);
        assert!(!destino.with_extension("tmp").exists());

        // Mismo contenido: no se toca el archivo.
        assert!(!escribir_exe_evento(&destino, &pe).unwrap());
        assert_eq!(std::fs::read(&destino).unwrap(), pe);

        // Contenido distinto: se reemplaza via .tmp sin dejar temporales.
        let mut otro = pe.clone();
        otro.push(0xAA);
        assert!(escribir_exe_evento(&destino, &otro).unwrap());
        assert_eq!(std::fs::read(&destino).unwrap(), otro);
        assert!(!destino.with_extension("tmp").exists());

        let _ = std::fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod tests_borrado_mundo {
    use crate::ui::borrar_mundo_dir;

    #[test]
    fn borrar_mundo_quita_el_guardado_y_sus_copias_y_conserva_la_carpeta() {
        let dir = std::env::temp_dir().join(format!("rustium_borrar_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let copias = [
            "level.dat",
            "level.dat.bak",
            "level.dat.tmp",
            "level.dat.migrated",
            "screenshot.png",
        ];
        for f in copias.iter().chain(["otra.txt"].iter()) {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert_eq!(borrar_mundo_dir(&dir), Ok(()));
        assert!(dir.exists());
        for f in copias {
            assert!(!dir.join(f).exists(), "{f} sigue ahi");
        }
        assert!(dir.join("otra.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
