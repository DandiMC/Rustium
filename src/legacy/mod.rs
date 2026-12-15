// Motor de la familia rd-160052 / rd-20090515 / rd-161348 (tiles con id,
// generacion Perlin, luz por columna). Los ficheros son compartidos por los
// binarios de esas versiones mediante #[path].

pub mod cavegame;
pub mod item;
pub mod juego;
pub mod rubydung;
pub mod gen025;
pub mod level;
pub mod noisemap;
pub mod mesh;
pub mod particula;
pub mod pieles;
pub mod sonido;
pub mod perlin;
pub mod red;
pub mod tiles;
pub mod tnt;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

/// Un juego arrancado desde el menu del telefono.
///
/// Las 45 builds de la familia legacy comparten `juego::App`; rd-132211 y
/// rd-132328 usan el motor RubyDung de `rubydung::App`; rd-131655 usa el mundo
/// del tech test de `cavegame::App`. Este enum deja que el launcher hable con
/// los tres igual.
pub enum Juego {
    Clasico(juego::App),
    RubyDung(rubydung::App),
    CaveGame(cavegame::App),
}

impl Juego {
    /// Construye el juego de una build sin abrir ventana.
    pub fn preparar(version: &'static str) -> Self {
        if version == "rd-131655" {
            Juego::CaveGame(cavegame::App::nuevo())
        } else if rubydung::VERSIONES.contains(&version) {
            Juego::RubyDung(rubydung::App::nuevo(version))
        } else {
            Juego::Clasico(juego::preparar(version))
        }
    }

    pub fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        match self {
            Juego::Clasico(app) => app.resumed(event_loop),
            Juego::RubyDung(app) => app.resumed(event_loop),
            Juego::CaveGame(app) => app.resumed(event_loop),
        }
    }

    pub fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        match self {
            Juego::Clasico(app) => app.window_event(event_loop, id, event),
            Juego::RubyDung(app) => app.window_event(event_loop, id, event),
            Juego::CaveGame(app) => app.window_event(event_loop, id, event),
        }
    }

    pub fn device_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        match self {
            Juego::Clasico(app) => app.device_event(event_loop, id, event),
            Juego::RubyDung(app) => app.device_event(event_loop, id, event),
            Juego::CaveGame(app) => app.device_event(event_loop, id, event),
        }
    }

    pub fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        match self {
            Juego::Clasico(app) => app.about_to_wait(event_loop),
            Juego::RubyDung(app) => app.about_to_wait(event_loop),
            Juego::CaveGame(app) => app.about_to_wait(event_loop),
        }
    }
}

