//! Entrada de Android de Rustium.
//!
//! Android no ejecuta un `main()`: carga `librustium.so` y llama a
//! `android_main` con el `AndroidApp` de la actividad. Con ese dato se arma el
//! bucle de winit y se le pasa el mismo `app::run` que usa el juego de
//! escritorio, asi que motor, mundo y reglas son identicos.

#[cfg(target_os = "android")]
#[path = "android_main.rs"]
mod android_main;

/// En el PC no hay Android: el crate compila a proposito sin punto de entrada
/// para poder revisarlo con `cargo check` antes de tener el NDK.
#[cfg(not(target_os = "android"))]
pub fn sin_android() {}
