// 0.27_SURVIVAL_TEST: losas de media altura, TNT con mecha y explosion en
// cadena, hierro, ladrillos, libreria y adoquin con musgo. Primera build de la
// tanda con bloques nuevos.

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
    legacy::juego::correr_clasico_014_familia("0.27_SURVIVAL_TEST");
}
