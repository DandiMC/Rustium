//! RubyDung RS como biblioteca.
//!
//! El juego de escritorio (`src/main.rs`) y el port de Android
//! (`mobile/`) comparten este codigo: el bucle de winit vive en `app`, y
//! `render`, `world`, `player` y `crash` son los mismos para los dos.

pub mod app;
pub mod crash;
pub mod player;
// El motor de 2009 y su lista de builds tambien viven aqui: el menu de arranque
// del telefono elige una y la arranca en el mismo bucle de winit.
#[allow(dead_code)]
pub mod entity;
#[allow(dead_code)]
pub mod legacy;
#[cfg(feature = "movil")]
pub mod portadas;
#[cfg(feature = "movil")]
pub mod launcher;
// Contador de jugadores: el mismo Supabase que el launcher del PC.
#[cfg(any(feature = "launcher", feature = "movil"))]
pub mod online;
pub mod versiones;
// Jars originales importados por el jugador (texturas y sonidos).
pub mod importar;
// Estas tres las usan tambien los 39 ejecutables de cada version con `#[path]`,
// asi que desde la biblioteca sobran funciones que si se usan alli.
#[allow(dead_code)]
pub mod render;
#[allow(dead_code)]
pub mod world;
