// 0.30_01c: reupload creativo de 0.30 (mismo GameMode d/a). El survival de
// esta tanda es 0.30-s.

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
    legacy::juego::correr_clasico_tardio("0.30_01c");
}
