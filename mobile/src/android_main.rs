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
        // Carpeta privada donde RustiumActivity copia el jar elegido con SAF.
        std::env::set_var("RD_ANDROID_PRIVADO", &dir);
    }
    // La carpeta de jars que ve el menu. En Android nadie puede leer
    // %APPDATA%; el usuario copia `.minecraft/versions` en
    // Android/data/com.dandimc.rustium/files/jars con un gestor de archivos.
    if let Some(dir) = app.external_data_path().or_else(|| app.internal_data_path()) {
        let jars = dir.join("jars");
        let _ = std::fs::create_dir_all(&jars);
        std::env::set_var("RD_ANDROID_FILES", &dir);
        std::env::set_var("RD_MC", &jars);
    }

    rubydung_rs::crash::install();
    let mut builder = EventLoop::builder();
    builder.with_android_app(app);
    let event_loop = builder.build().expect("bucle de eventos de Android");
    rubydung_rs::launcher::run(event_loop);
    // Android deja el proceso vivo cuando el bucle de winit termina. Si se
    // vuelve a abrir la app, el segundo EventLoop muere con RecreationAttempt.
    // Salir del proceso asegura un arranque limpio la proxima vez.
    //
    // `_exit` y no `std::process::exit`: el segundo ejecuta los destructores
    // C++ de las librerias de Android (incluida HWUI) mientras sus hilos
    // `hwuiTask` siguen vivos, y FORTIFY aborta el proceso con SIGABRT al
    // tocar un mutex ya destruido. `_exit` cierra el grupo de hilos de golpe.
    extern "C" {
        fn _exit(code: i32) -> !;
    }
    unsafe { _exit(0) }
}
