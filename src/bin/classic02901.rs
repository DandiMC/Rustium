// 0.29_01: reupload de 0.29 con los arreglos de multijugador (nombres,
// construccion a traves de jugadores y lluvia en creativo). En solitario el
// mundo y el modo son los de 0.29.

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
    legacy::juego::correr_clasico_tardio("0.29_01");
}
