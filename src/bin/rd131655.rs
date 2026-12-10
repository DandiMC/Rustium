// rd-131655 (Cave game tech test): la primera version de Minecraft. El motor
// vive en `legacy::cavegame` para que el menu del telefono tambien lo arranque;
// este binario solo le da un bucle de winit propio.

fn main() {
    rubydung_rs::crash::install();
    // La version no guarda nada; el level.dat de rd-132211 no se toca.
    let event_loop = winit::event_loop::EventLoop::new().unwrap();
    let mut app = rubydung_rs::legacy::cavegame::correr();
    event_loop.run_app(&mut app).unwrap();
}
