// rd-20090515 (y rd-161348, el MISMO jar): primera version publica.
// Todo el motor vive en src/legacy/juego.rs, compartido con rd-160052.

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
    legacy::juego::correr("rd-20090515");
}
