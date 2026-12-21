// 0.29_02: ultimo reupload de 0.29; arregla la desconexion del servidor. El
// juego en solitario es identico a 0.29_01.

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
    legacy::juego::correr_clasico_tardio("0.29_02");
}
