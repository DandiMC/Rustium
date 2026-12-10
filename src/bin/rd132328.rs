// rd-132328: primera version con un movil (el zombi). El motor vive en
// `legacy::rubydung` para que el menu del telefono tambien lo arranque; este
// binario solo le da un bucle de winit propio.

fn main() {
    rubydung_rs::crash::install();
    let event_loop = winit::event_loop::EventLoop::new().unwrap();
    let mut app = rubydung_rs::legacy::rubydung::correr();
    event_loop.run_app(&mut app).unwrap();
}
