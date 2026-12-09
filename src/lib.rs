//! RubyDung RS como biblioteca.
//!
//! El juego de escritorio (`src/main.rs`) y el port de Android
//! (`mobile/`) comparten este codigo: el bucle de winit vive en `app`, y
//! `render`, `world`, `player` y `crash` son los mismos para los dos.

pub mod app;
pub mod crash;
pub mod player;
// Estas tres las usan tambien los 39 ejecutables de cada version con `#[path]`,
// asi que desde la biblioteca sobran funciones que si se usan alli.
#[allow(dead_code)]
pub mod render;
#[allow(dead_code)]
pub mod world;
