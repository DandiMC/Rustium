//! Punto de entrada que busca la actividad de Android.
//!
//! Vive en su propio archivo para poder comprobarlo con `cargo check` contra el
//! target de Android sin arrastrar el juego entero (que necesita el NDK).

use winit::event_loop::EventLoop;
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::EventLoopBuilderExtAndroid;

#[no_mangle]
fn android_main(app: AndroidApp) {
    // Logger primero: asi los avisos de pantalla completa se ven en logcat.
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Rustium"),
    );

    // El juego escribe level.dat y screenshots/ en el directorio de trabajo (en
    // escritorio el launcher lo pone en la carpeta de la instancia). En Android
    // el cwd es "/", que no se puede escribir: se juega desde la carpeta
    // privada de la app, que se borra al desinstalarla.
    if let Some(dir) = app.internal_data_path() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::env::set_current_dir(&dir);
    }

    rubydung_rs::crash::install();
    let mut builder = EventLoop::builder();
    builder.with_android_app(app);
    let event_loop = builder.build().expect("bucle de eventos de Android");
    rubydung_rs::app::run(event_loop);
}
