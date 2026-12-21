// 0.30 creativo: mismo modo que 0.28/0.29, con el terreno y el atlas de 0.30.
// El jar se publica sin entidades y con growTrees desactivado.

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
    legacy::juego::correr_clasico_tardio("0.30-c");
}
