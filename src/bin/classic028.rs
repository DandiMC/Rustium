// 0.28_01: primer Late Classic. Creativo con obsidiana (id 49), pantalla de
// seleccion de bloque y clic izquierdo que quita y derecho que pone.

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
    legacy::juego::correr_clasico_tardio("0.28_01");
}
