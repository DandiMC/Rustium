//! Mira el menu del telefono en el PC, sin copiar la app al movil.
//!
//! `RD_MENU_SIZE=480x900 cargo run --no-default-features --features movil --bin menu_movil`
//! y `RD_MENU_SHOT=menu.png` guarda una captura y cierra.

fn main() {
    let event_loop = winit::event_loop::EventLoop::new().expect("bucle de eventos");
    rubydung_rs::launcher::run(event_loop);
}
