// 0.30 survival: el unico jar de la familia con GameMode de supervivencia.
// Spawner de seis tipos (con ovejas) y TNT x10 en la ultima casilla.

#[path = "../importar.rs"]
#[allow(dead_code)]
mod importar;

#[path = "../render.rs"]
mod render;
#[path = "../world.rs"]
mod world;
#[path = "../entity.rs"]
mod entity;
#[path = "../legacy/mod.rs"]
mod legacy;

#[path = "../crash.rs"]
mod crash;

fn main() {
    crash::install();
    legacy::juego::correr_clasico_030_s();
}
