//! Juego de escritorio: abre la ventana y le pasa el control a [`app::run`].
//!
//! Todo el bucle vive en la biblioteca para que el port de Android arranque el
//! mismo juego desde su `android_main`.

use rubydung_rs::{app, crash};

fn main() {
    crash::install();
    let event_loop = winit::event_loop::EventLoop::builder()
        .build()
        .expect("event loop");
    app::run(event_loop);
}
