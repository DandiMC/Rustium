// 0.26_SURVIVAL_TEST: la version perdida. Su jar no se archivo, asi que se
// reconstruye sobre el de 0.27 (REC): estrena los bloques de hierro, ladrillos,
// libreria y adoquin con musgo, las losas, la TNT con mecha, la arana, la lluvia
// y las particulas. Conserva la tabla de puntos anterior a 0.27 (100/100/250) y
// no tiene el cambio de texturas de lava/agua ni el brazo mas lento de 0.27.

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
    legacy::juego::correr_clasico_014_familia("0.26_SURVIVAL_TEST");
}
