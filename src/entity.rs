// Entidades de rd-132328: Entity, Player y Zombie, mas el sistema de modelos
// (Vec3/Vertex/Polygon/Cube) que el original descompilado usa para dibujar al
// zombi con la piel char.png.
//
// Ejes como el resto del port: x e y horizontales, z arriba, angulos en grados.
// En el Java original el eje vertical es "y" y la profundidad "z"; aqui se han
// intercambiado (vertical -> z, profundidad -> y) igual que en el resto del motor.

use crate::world::{BlockBox, Mundo};
use std::sync::atomic::{AtomicU32, Ordering};

/// Ancho en texels de la textura de pieles que tienen cargada los modelos.
/// Por defecto una sola piel de 64x32; quien empaquete varias (el legacy junta
/// char.png con mob/*.png) lo declara aqui para que las UV de los modelos se
/// escalen a la tira completa.
static ANCHO_PIEL: AtomicU32 = AtomicU32::new(64);

pub fn fijar_ancho_piel(ancho: u32) {
    ANCHO_PIEL.store(ancho, Ordering::Relaxed);
}

/// Ancho de la tira de pieles; lo usan las UV de los modelos (y el brazo de la
/// mano de 0.24/0.25).
pub fn ancho_piel() -> u32 {
    ANCHO_PIEL.load(Ordering::Relaxed)
}

/// Desplazamiento en texels de `armor/plate.png` dentro de la tira de pieles.
/// Va al final de la tira y solo existe en las build de supervivencia; con 0
/// los modelos de armadura sin textura propia caen sobre la piel de Steve.
static PIEL_ARMADURA: AtomicU32 = AtomicU32::new(0);

pub fn fijar_piel_armadura(offset: u32) {
    PIEL_ARMADURA.store(offset, Ordering::Relaxed);
}

fn piel_armadura() -> f32 {
    PIEL_ARMADURA.load(Ordering::Relaxed) as f32
}

// ---------------------------------------------------------------- modelos

#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Vec3 { x, y, z }
    }
}

#[derive(Clone, Copy)]
pub struct Vertex {
    pub pos: Vec3,
    pub u: f32,
    pub v: f32,
}

impl Vertex {
    fn new(x: f32, y: f32, z: f32, u: f32, v: f32) -> Self {
        Vertex { pos: Vec3::new(x, y, z), u, v }
    }

    fn remap(&self, u: f32, v: f32) -> Self {
        Vertex { pos: self.pos, u, v }
    }
}

// Polygon con las esquinas ya remapeadas a la piel (64x32 pixeles).
#[derive(Clone, Copy)]
pub struct Polygon {
    pub vertices: [Vertex; 4],
}

impl Polygon {
    fn new(vertices: [Vertex; 4], u0: f32, v0: f32, u1: f32, v1: f32) -> Self {
        // El original asigna: [0]=(u1,v0) [1]=(u0,v0) [2]=(u0,v1) [3]=(u1,v1)
        Polygon {
            vertices: [
                vertices[0].remap(u1, v0),
                vertices[1].remap(u0, v0),
                vertices[2].remap(u0, v1),
                vertices[3].remap(u1, v1),
            ],
        }
    }
}

// Caja del modelo: 6 caras con su trozo de piel, y su transformacion.
pub struct Cube {
    pub polygons: [Polygon; 6],
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub z_rot: f32,
    pub visible: bool,
}

impl Cube {
    pub fn new(_x_tex: f32, _y_tex: f32) -> Self {
        // add_box se llama despues; aqui solo hace falta el sitio.
        let v = Vertex::new(0.0, 0.0, 0.0, 0.0, 0.0);
        let p = Polygon::new([v; 4], 0.0, 0.0, 0.0, 0.0);
        Cube {
            polygons: [p; 6],
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            visible: true,
        }
    }

    // Cube.addBox del original. Coordenadas de modelo: x derecha, y arriba, z
    // hacia atras; luego se rotan y se escala todo junto.
    pub fn add_box(&mut self, x0: f32, y0: f32, z0: f32, w: i32, h: i32, d: i32, x_tex: f32, y_tex: f32) {
        self.add_box_ext(x0, y0, z0, w as f32, h as f32, d as f32, 0.0, x_tex, y_tex, false);
    }

    /// addBox con `mirror` de ModelRenderer: intercambia x0/x1 tras aplicar
    /// `grow` y deja las UV iguales, como el jar para brazo y pierna izquierdos.
    pub fn add_box_espejo(&mut self, x0: f32, y0: f32, z0: f32, w: i32, h: i32, d: i32, x_tex: f32, y_tex: f32) {
        self.add_box_ext(x0, y0, z0, w as f32, h as f32, d as f32, 0.0, x_tex, y_tex, true);
    }

    /// ModelPart.addBox con `grow`: la caja crece hacia fuera sin tocar las UV,
    /// que es lo que hace la lana de la oveja (0.6, 1.75 y 0.5).
    pub fn add_box_inflado(
        &mut self,
        x0: f32, y0: f32, z0: f32,
        w: i32, h: i32, d: i32,
        grow: f32, x_tex: f32, y_tex: f32,
    ) {
        self.add_box_ext(x0, y0, z0, w as f32, h as f32, d as f32, grow, x_tex, y_tex, false);
    }

    pub fn add_box_inflado_espejo(
        &mut self,
        x0: f32, y0: f32, z0: f32,
        w: i32, h: i32, d: i32,
        grow: f32, x_tex: f32, y_tex: f32,
    ) {
        self.add_box_ext(x0, y0, z0, w as f32, h as f32, d as f32, grow, x_tex, y_tex, true);
    }

    fn add_box_ext(
        &mut self,
        x0: f32, y0: f32, z0: f32,
        wf: f32, hf: f32, df: f32,
        grow: f32, x_tex: f32, y_tex: f32,
        espejo: bool,
    ) {
        let (mut x0, y0, z0) = (x0 - grow, y0 - grow, z0 - grow);
        let (mut x1, y1, z1) = (x0 + wf + grow * 2.0, y0 + hf + grow * 2.0, z0 + df + grow * 2.0);
        if espejo {
            std::mem::swap(&mut x0, &mut x1);
        }
        let u0 = Vertex::new(x0, y0, z0, 0.0, 0.0);
        let u1 = Vertex::new(x1, y0, z0, 0.0, 8.0);
        let u2 = Vertex::new(x1, y1, z0, 8.0, 8.0);
        let u3 = Vertex::new(x0, y1, z0, 8.0, 0.0);
        let l0 = Vertex::new(x0, y0, z1, 0.0, 0.0);
        let l1 = Vertex::new(x1, y0, z1, 0.0, 8.0);
        let l2 = Vertex::new(x1, y1, z1, 8.0, 8.0);
        let l3 = Vertex::new(x0, y1, z1, 8.0, 0.0);
        self.polygons[0] = Polygon::new([l1, u1, u2, l2], x_tex + df + wf, y_tex + df, x_tex + df + wf + df, y_tex + df + hf);
        self.polygons[1] = Polygon::new([u0, l0, l3, u3], x_tex, y_tex + df, x_tex + df, y_tex + df + hf);
        self.polygons[2] = Polygon::new([l1, l0, u0, u1], x_tex + df, y_tex, x_tex + df + wf, y_tex + df);
        self.polygons[3] = Polygon::new([u2, u3, l3, l2], x_tex + df + wf, y_tex, x_tex + df + wf + wf, y_tex + df);
        self.polygons[4] = Polygon::new([u1, u0, u3, u2], x_tex + df, y_tex + df, x_tex + df + wf, y_tex + df + hf);
        self.polygons[5] = Polygon::new([l0, l1, l2, l3], x_tex + df + wf + df, y_tex + df, x_tex + df + wf + df + wf, y_tex + df + hf);
    }

    pub fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
    }
}

// ---------------------------------------------------------------- entidades

pub struct Entity {
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub xd: f32,
    pub yd: f32,
    pub zd: f32,
    pub y_rot: f32,
    pub x_rot: f32,
    pub bb: BlockBox,
    pub on_ground: bool,
    pub height_offset: f32,
    /// setSize del jar: ancho y alto de la caja. Los mobs humanos miden
    /// 0.6x1.8; el cerdo 1.0x1.2 y la arana 1.4x0.9.
    pub ancho: f32,
    pub alto: f32,
    /// Entity.footSize: 0.5 en Mob de 0.27+ (sube losas de medio bloque al
    /// chocar de lado); 0 en 0.24/0.25 y en el jugador de RubyDung.
    pub foot_size: f32,
    /// Entity.ySlideOffset tal como lo deja Entity.move (se multiplica por
    /// 0.4 al final de cada tick). La condicion de footSize exige < 0.05.
    pub y_slide: f32,
    /// ySlideOffset usado para colocar la entidad en este tick (antes del
    /// 0.4) y en el anterior: el render del jar interpola la altura con ellos.
    pub y_slide_pinta: f32,
    pub y_slide_pinta_o: f32,
}

impl Entity {
    pub fn new(level: &dyn Mundo) -> Self {
        let mut e = Entity {
            xo: 0.0, yo: 0.0, zo: 0.0,
            x: 0.0, y: 0.0, z: 0.0,
            xd: 0.0, yd: 0.0, zd: 0.0,
            y_rot: 0.0, x_rot: 0.0,
            bb: BlockBox { x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0, z0: 0.0, z1: 0.0 },
            on_ground: false,
            height_offset: 0.0,
            ancho: 0.6,
            alto: 1.8,
            foot_size: 0.0,
            y_slide: 0.0,
            y_slide_pinta: 0.0,
            y_slide_pinta_o: 0.0,
        };
        e.reset_pos(level);
        e
    }

    // resetPos del original: x aleatoria en todo el ancho, y (vertical) a
    // depth + 10, z aleatoria en todo el fondo. Antes la profundidad se sorteaba
    // solo hasta 64 en vez de 256, asi que jugador y zombis aparecian siempre en
    // una franja estrecha del mapa.
    pub fn reset_pos(&mut self, level: &dyn Mundo) {
        let (ancho, alto, fondo) = level.dimensiones();
        let x = randf() * ancho as f32;
        let y = randf() * alto as f32;
        self.set_pos(x, y, fondo as f32 + 10.0);
    }

    // setPos: caja de ancho x alto centrada en (x,y,z). Por defecto la del
    // jugador (0.6 x 1.8), como el original.
    pub fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
        let (w, h) = (self.ancho / 2.0, self.alto / 2.0);
        self.bb = BlockBox {
            x0: x - w, x1: x + w,
            y0: y - w, y1: y + w,
            z0: z - h, z1: z + h,
        };
    }

    /// Entity.setSize del jar: cambia la caja y la vuelve a centrar.
    pub fn set_size(&mut self, ancho: f32, alto: f32) {
        self.ancho = ancho;
        self.alto = alto;
        self.set_pos(self.x, self.y, self.z);
    }

    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.y_rot += dx * 0.15;
        self.x_rot -= dy * 0.15;
        if self.x_rot < -90.0 { self.x_rot = -90.0; }
        if self.x_rot > 90.0 { self.x_rot = 90.0; }
    }

    pub fn tick_prev(&mut self) {
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        self.y_slide_pinta_o = self.y_slide_pinta;
    }

    // Entity.move: vertical -> x -> profundidad, y luego resitua el centro.
    pub fn mover(&mut self, xa: f32, ya: f32, za: f32, level: &dyn Mundo) {
        let (xa0, ya0, za0) = (xa, ya, za);
        let bb_inicial = self.bb;
        let area = self.bb.expanded(xa, ya, za);
        let cubes = level.cajas(&area);
        let mut bb = self.bb;

        let mut dz = za;
        for c in &cubes {
            dz = c.clip_z(&bb, dz);
        }
        bb.move_by(0.0, 0.0, dz);

        let mut dx = xa;
        for c in &cubes {
            dx = c.clip_x(&bb, dx);
        }
        bb.move_by(dx, 0.0, 0.0);

        let mut dy = ya;
        for c in &cubes {
            dy = c.clip_y(&bb, dy);
        }
        bb.move_by(0.0, dy, 0.0);

        // `n3` del jar: pisaba suelo antes de moverse o aterriza en este tick.
        let apoyo = self.on_ground || (za0 != dz && za0 < 0.0);
        if self.foot_size > 0.0
            && apoyo
            && self.y_slide < 0.05
            && (xa0 != dx || ya0 != dy)
        {
            // Entity.move de 0.27+: reintenta el movimiento desde la caja
            // inicial subiendo footSize. Si el segundo intento avanza mas que
            // el primero, se queda arriba y ySlideOffset sube 0.5.
            let mut paso = bb_inicial;
            let mut sx = xa0;
            let mut sy = ya0;
            let mut sz = self.foot_size;
            let cubes = level.cajas(&paso.expanded(sx, sy, sz));
            for c in &cubes {
                sz = c.clip_z(&paso, sz);
            }
            paso.move_by(0.0, 0.0, sz);
            for c in &cubes {
                sx = c.clip_x(&paso, sx);
            }
            paso.move_by(sx, 0.0, 0.0);
            for c in &cubes {
                sy = c.clip_y(&paso, sy);
            }
            paso.move_by(0.0, sy, 0.0);
            // El jar compara el avance horizontal al cuadrado del primer
            // intento (ya recortado) con el del segundo.
            if dx * dx + dy * dy < sx * sx + sy * sy {
                bb = paso;
                dx = sx;
                dy = sy;
                dz = sz;
                self.y_slide += 0.5;
            }
        }

        self.on_ground = za0 != dz && za0 < 0.0;
        if xa0 != dx { self.xd = 0.0; }
        if za0 != dz { self.zd = 0.0; }
        if ya0 != dy { self.yd = 0.0; }

        self.bb = bb;
        self.x = (bb.x0 + bb.x1) / 2.0;
        // El port guarda los pies en `z`; `heightOffset` es la altura de los
        // ojos del jar y por eso no se suma aqui. Antes ovejas y aranas
        // quedaban flotando 1,72/0,72 bloques sobre el suelo.
        self.z = bb.z0;
        self.y = (bb.y0 + bb.y1) / 2.0;
        // Entity.move: la altura visible usa el ySlideOffset de antes de
        // multiplicar por 0.4, para que la subida de 0.5 sea suave.
        self.y_slide_pinta = self.y_slide;
        self.y_slide *= 0.4;
    }

    // moveRelative: igual que en el jugador ya portado (misma convencion de yRot).
    pub fn move_relative(&mut self, xa: f32, za: f32, speed: f32) {
        let dist = (xa * xa + za * za).sqrt();
        if dist < 0.01 {
            return;
        }
        let d = speed / dist;
        let yr = self.y_rot.to_radians();
        self.xd += (xa * yr.sin() + za * yr.cos()) * d;
        self.yd += (-xa * yr.cos() + za * yr.sin()) * d;
    }
}

pub struct PlayerE {
    pub e: Entity,
}

impl PlayerE {
    pub fn new(level: &dyn Mundo) -> Self {
        let mut e = Entity::new(level);
        e.height_offset = 1.62;
        PlayerE { e }
    }

    // Player.tick: input y fisica. f = adelante/atras, s = lateral, jump.
    pub fn tick(&mut self, level: &dyn Mundo, f: f32, s: f32, jump: bool, reset: bool) {
        self.e.tick_prev();
        if reset {
            self.e.reset_pos(level);
        }
        if jump && self.e.on_ground {
            self.e.zd = 0.12;
        }
        let accel = if self.e.on_ground { 0.02 } else { 0.005 };
        self.e.move_relative(f, s, accel);
        self.e.zd -= 0.005;
        let (xd, yd, zd) = (self.e.xd, self.e.yd, self.e.zd);
        self.e.mover(xd, yd, zd, level);
        self.e.xd *= 0.91;
        self.e.zd *= 0.98;
        self.e.yd *= 0.91;
        if self.e.on_ground {
            self.e.xd *= 0.8;
            self.e.yd *= 0.8;
        }
    }
}

// ------------------------------------------------------------------ zombi

// Constantes de Zombie.tick. Cambian entre rd-132328 (Timer a 60 Hz) y los
// builds legacy (Timer a 20 Hz); el resto del modelo es igual.
#[derive(Clone, Copy)]
pub struct Fisica {
    pub salto: f32,
    pub prob_salto: f32,
    pub aceleracion_suelo: f32,
    pub aceleracion_aire: f32,
    pub gravedad: f32,
    pub friccion_suelo: f32,
    pub ruido_giro: f32,
    // rd-132328 recicla al zombi que sube demasiado; la familia legacy lo
    // elimina cuando cae por debajo del mundo (lo hace el bucle del juego).
    pub reciclar_arriba: bool,
}

impl Fisica {
    pub const ZOMBI_132328: Fisica = Fisica {
        salto: 0.12,
        prob_salto: 0.01,
        aceleracion_suelo: 0.02,
        aceleracion_aire: 0.005,
        gravedad: 0.005,
        friccion_suelo: 0.8,
        ruido_giro: 0.01,
        reciclar_arriba: true,
    };
    pub const ZOMBI_LEGACY: Fisica = Fisica {
        salto: 0.5,
        prob_salto: 0.08,
        aceleracion_suelo: 0.1,
        aceleracion_aire: 0.02,
        gravedad: 0.08,
        friccion_suelo: 0.7,
        ruido_giro: 0.08,
        reciclar_arriba: false,
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TipoMob {
    Zombi,
    Esqueleto,
    Creeper,
    Cerdo,
    Arana,
    Oveja,
    /// Jugador remoto: mismo esqueleto humanoide que el jugador local, con
    /// los brazos colgando y balanceo al caminar (no la pose de zombi).
    Jugador,
}

pub struct Zombie {
    pub e: Entity,
    pub tipo: TipoMob,
    pub salud: i32,
    /// fallDistance del jar: 0.24/0.25 lo acumulan al bajar en el aire y al
    /// aterrizar quitan ceil(caida - 3) de vida.
    pub caida: f32,
    pub golpe_t: f32,
    pub disparo_t: f32,
    // Piezas extra para los modelos de creeper y cerdo (patas).
    pub extra: Vec<Cube>,
    /// Torax de 6x6x6 de la arana (`d/j` de 0.27, `a/m` de 0.28): va entre
    /// la cabeza y el abdomen y no lleva rotacion propia.
    pub torax: Option<Cube>,
    pub head: Cube,
    pub body: Cube,
    pub arm0: Cube,
    pub arm1: Cube,
    pub leg0: Cube,
    pub leg1: Cube,
    pub rot: f32,
    /// La cabeza del modelo de `character.a` de las Classic va fija: el jar
    /// llama a `a.a(tiempo, 0, 0)` y deja las rotaciones de la cabeza en cero.
    /// RubyDung y 0.24+ tienen su propio camino.
    pub cabeza_fija: bool,
    pub time_offs: f32,
    pub speed: f32,
    pub rot_a: f32,
    // Desplazamiento en texels de la piel de este tipo dentro de la tira de
    // pieles (0 para char.png, 64 para mob/zombie.png, etc.).
    pub piel: f32,
    /// 0.30: la lana va en otra textura y con el modelo inflado.
    pub piel_fur: f32,
    pub has_fur: bool,
    pub grazing: bool,
    pub grazing_time: i32,
    pub graze: f32,
    pub graze_o: f32,
    /// Cajas de la lana: cabeza, cuerpo y las cuatro patas, en ese orden.
    pub fur: Vec<Cube>,
    /// HumanoidMob: `helmet` y `armor` se sortean al nacer (20 % cada uno).
    /// El modelo `humanoid.armor` repite cabeza, cuerpo y brazos inflados en
    /// 1 texel; las piernas nunca se dibujan. Cajas: cabeza, cuerpo, brazo0 y
    /// brazo1, en ese orden.
    pub helmet: bool,
    pub armor: bool,
    pub armadura: Vec<Cube>,
    /// Capas exteriores del jugador 64x64: sombrero, chaqueta, manga
    /// derecha, manga izquierda, pantalon derecho y pantalon izquierdo.
    pub capas: Vec<Cube>,
    // Giro fijo del cuerpo (el del cerdo va tumbado en el original).
    pub cuerpo_xr: f32,
    // --- Mob.tick del jar (0.24/0.25) ---
    pub anim_step: f32,
    pub anim_step_o: f32,
    pub run: f32,
    pub run_o: f32,
    /// yRot del jar en grados. El port guarda la direccion en `rot` (radianes)
    /// con el signo contrario, asi que yaw = -rot en grados.
    pub yaw: f32,
    pub yaw_o: f32,
    /// yBodyRot: el cuerpo gira hacia la direccion de avance con retardo.
    pub yaw_cuerpo: f32,
    pub yaw_cuerpo_o: f32,
    pub x_rot: f32,
    pub x_rot_o: f32,
    pub attack_time: i32,
    pub hurt_time: i32,
    /// Mob.hurtDir: direccion del golpe en grados, relativa al yaw.
    pub hurt_dir: f32,
    pub death_time: i32,
    pub tick_count: i32,
    // --- BasicAI / BasicAttackAI ---
    pub xxa: f32,
    pub yya: f32,
    pub yrot_a: f32,
    pub jumping: bool,
    pub attack_delay: i32,
    pub no_action_time: i32,
    /// attackTarget != null en el jar.
    pub atacando: bool,
    /// Identidad del `attackTarget` cuando es otro mob (None = el jugador).
    pub objetivo: Option<u32>,
    pub run_speed: f32,
    pub damage: i32,
    pub default_look_angle: f32,
    /// awardKillScore ya entregado (Mob.die se llama una sola vez).
    pub premiado: bool,
    /// invulnerableTime del Mob.hurt del jar. 30 ticks en 0.24-0.27 y 20 en
    /// 0.28+ (Mob.invulnerableDuration).
    pub invulnerable: i32,
    /// invulnerableDuration de esta build (30 o 20).
    pub invulnerable_max: i32,
    /// level.creativeMode del jar: Mob.hurt y Player.hurt no hacen nada.
    pub creativo: bool,
    /// lastHealth del jar: salud antes del primer golpe de la racha. Durante
    /// la invulnerabilidad, un golpe mayor sigue quitando vida desde aqui.
    pub last_health: i32,
    /// airSupply del jar: 300 ticks bajo el agua y luego 2 de dano por tick.
    pub air_supply: i32,
    /// walkDist y nextStep de Entity.move: los pasos del mob.
    pub paso_dist: f32,
    pub paso_siguiente: f32,
    /// Paso que toca sonar este tick (muestra, volumen, tono). El juego lo
    /// reproduce con posicion para poder atenuarlo con la distancia.
    pub paso_pendiente: Option<(&'static str, f32, f32)>,
    /// Identidad estable del mob para que las flechas no le den a su dueno.
    pub id: u32,
}

/// Contador de identificadores de mob (el jar compara entidades por identidad).
static SIGUIENTE_MOB: AtomicU32 = AtomicU32::new(1);

fn caja(x: f32, y: f32, z: f32, w: i32, h: i32, d: i32, tx: f32, ty: f32) -> Cube {
    let mut c = Cube::new(tx, ty);
    c.add_box(x, y, z, w, h, d, tx, ty);
    c
}

/// Capas exteriores de ModelBiped 1.8: sombrero (32,0 grow 0.5), chaqueta
/// (16,32), manga derecha (40,32), manga izquierda (48,48 espejo), pantalon
/// derecho (0,32) y pantalon izquierdo (0,48 espejo), estas cuatro con 0.25.
fn capas_jugador() -> Vec<Cube> {
    let mut sombrero = Cube::new(32.0, 0.0);
    sombrero.add_box_inflado(-4.0, -8.0, -4.0, 8, 8, 8, 0.5, 32.0, 0.0);
    let mut chaqueta = Cube::new(16.0, 32.0);
    chaqueta.add_box_inflado(-4.0, 0.0, -2.0, 8, 12, 4, 0.25, 16.0, 32.0);
    let mut manga_der = Cube::new(40.0, 32.0);
    manga_der.add_box_inflado(-3.0, -2.0, -2.0, 4, 12, 4, 0.25, 40.0, 32.0);
    manga_der.set_pos(-5.0, 2.0, 0.0);
    let mut manga_izq = Cube::new(48.0, 48.0);
    manga_izq.add_box_inflado_espejo(-1.0, -2.0, -2.0, 4, 12, 4, 0.25, 48.0, 48.0);
    manga_izq.set_pos(5.0, 2.0, 0.0);
    let mut pant_der = Cube::new(0.0, 32.0);
    pant_der.add_box_inflado(-2.0, 0.0, -2.0, 4, 12, 4, 0.25, 0.0, 32.0);
    pant_der.set_pos(-2.0, 12.0, 0.0);
    let mut pant_izq = Cube::new(0.0, 48.0);
    pant_izq.add_box_inflado_espejo(-2.0, 0.0, -2.0, 4, 12, 4, 0.25, 0.0, 48.0);
    pant_izq.set_pos(2.0, 12.0, 0.0);
    vec![sombrero, chaqueta, manga_der, manga_izq, pant_der, pant_izq]
}

/// Modelo `humanoid.armor` del jar (`a/k` con grow 1.0): cabeza, cuerpo y los
/// dos brazos del humanoide inflados un texel. Las piernas existen en el
/// modelo pero HumanoidMob las deja siempre invisibles. Con `visible` a false
/// la caja no se dibuja, asi que el casco y el peto se sortean por separado.
fn armadura_humanoide(helmet: bool, armor: bool) -> Vec<Cube> {
    let mut cabeza = Cube::new(0.0, 0.0);
    cabeza.add_box_inflado(-4.0, -8.0, -4.0, 8, 8, 8, 1.0, 0.0, 0.0);
    cabeza.visible = helmet;
    let mut cuerpo = Cube::new(16.0, 16.0);
    cuerpo.add_box_inflado(-4.0, 0.0, -2.0, 8, 12, 4, 1.0, 16.0, 16.0);
    cuerpo.visible = armor;
    let mut brazo0 = Cube::new(40.0, 16.0);
    brazo0.add_box_inflado(-3.0, -2.0, -2.0, 4, 12, 4, 1.0, 40.0, 16.0);
    brazo0.set_pos(-5.0, 2.0, 0.0);
    brazo0.visible = armor;
    let mut brazo1 = Cube::new(40.0, 16.0);
    brazo1.add_box_inflado(-1.0, -2.0, -2.0, 4, 12, 4, 1.0, 40.0, 16.0);
    brazo1.set_pos(5.0, 2.0, 0.0);
    brazo1.visible = armor;
    vec![cabeza, cuerpo, brazo0, brazo1]
}

impl Zombie {
    pub fn new(level: &dyn Mundo, x: f32, y: f32, z: f32) -> Self {
        let mut e = Entity::new(level);
        // rd-132328 asigna x/y/z directamente despues de resetPos y deja la caja
        // como estaba; su original hace lo mismo. El legacy, en cambio, llama a
        // setPos (que tambien mueve la caja); su G lo fija en legacy/juego.rs.
        e.x = x;
        e.y = y;
        e.z = z;
        e.height_offset = 0.0;

        let mut head = Cube::new(0.0, 0.0);
        head.add_box(-4.0, -8.0, -4.0, 8, 8, 8, 0.0, 0.0);
        let mut body = Cube::new(16.0, 16.0);
        body.add_box(-4.0, 0.0, -2.0, 8, 12, 4, 16.0, 16.0);
        let mut arm0 = Cube::new(40.0, 16.0);
        arm0.add_box(-3.0, -2.0, -2.0, 4, 12, 4, 40.0, 16.0);
        arm0.set_pos(-5.0, 2.0, 0.0);
        let mut arm1 = Cube::new(40.0, 16.0);
        arm1.add_box(-1.0, -2.0, -2.0, 4, 12, 4, 40.0, 16.0);
        arm1.set_pos(5.0, 2.0, 0.0);
        let mut leg0 = Cube::new(0.0, 16.0);
        leg0.add_box(-2.0, 0.0, -2.0, 4, 12, 4, 0.0, 16.0);
        leg0.set_pos(-2.0, 12.0, 0.0);
        let mut leg1 = Cube::new(0.0, 16.0);
        leg1.add_box(-2.0, 0.0, -2.0, 4, 12, 4, 0.0, 16.0);
        leg1.set_pos(2.0, 12.0, 0.0);

        Zombie {
            e,
            tipo: TipoMob::Zombi,
            salud: 20,
            caida: 0.0,
            golpe_t: 0.0,
            disparo_t: 1.0,
            extra: Vec::new(),
            torax: None,
            head,
            body,
            arm0,
            arm1,
            leg0,
            leg1,
            rot: (randf() * std::f32::consts::PI * 2.0),
            cabeza_fija: false,
            time_offs: randf() * 1239813.0,
            speed: 1.0,
            rot_a: (randf() + 1.0) * 0.01,
            piel: 0.0,
            piel_fur: 0.0,
            has_fur: true,
            grazing: false,
            grazing_time: 0,
            graze: 0.0,
            graze_o: 0.0,
            fur: Vec::new(),
            helmet: false,
            armor: false,
            armadura: Vec::new(),
            capas: Vec::new(),
            cuerpo_xr: 0.0,
            anim_step: 0.0,
            anim_step_o: 0.0,
            run: 0.0,
            run_o: 0.0,
            yaw: 0.0,
            yaw_o: 0.0,
            yaw_cuerpo: 0.0,
            yaw_cuerpo_o: 0.0,
            x_rot: 0.0,
            x_rot_o: 0.0,
            attack_time: 0,
            hurt_time: 0,
            hurt_dir: 0.0,
            death_time: 0,
            tick_count: 0,
            xxa: 0.0,
            yya: 0.0,
            yrot_a: 0.0,
            jumping: false,
            attack_delay: 0,
            no_action_time: 0,
            atacando: false,
            objetivo: None,
            run_speed: 0.7,
            damage: 6,
            default_look_angle: 0.0,
            premiado: false,
            invulnerable: 0,
            invulnerable_max: 30,
            creativo: false,
            last_health: 0,
            air_supply: 300,
            paso_dist: 0.0,
            paso_siguiente: 0.0,
            paso_pendiente: None,
            id: SIGUIENTE_MOB.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn new_tipo(level: &dyn Mundo, x: f32, y: f32, z: f32, tipo: TipoMob) -> Self {
        let mut z = Self::new(level, x, y, z);
        z.tipo = tipo;
        // BasicAI.runSpeed y defaultLookAngle de cada clase del jar.
        z.run_speed = 0.7;
        z.damage = 6;
        z.default_look_angle = 0.0;
        match tipo {
            TipoMob::Zombi => {
                z.run_speed = 1.0;
                z.default_look_angle = 30.0;
            }
            TipoMob::Esqueleto => {
                z.run_speed = 0.3;
                z.damage = 8;
                // AI.defaultLookAngle arranca en 0 y Skeleton$1 no lo cambia.
                z.default_look_angle = 0.0;
            }
            TipoMob::Creeper => z.default_look_angle = 45.0,
            TipoMob::Cerdo => {
                // QuadrupedMob: setSize(1.4, 1.2). Antes el cerdo conservaba la
                // caja humana de 0.6x1.8.
                z.e.set_size(1.4, 1.2);
            }
            TipoMob::Arana => {
                // Spider: QuadrupedMob fija 1.4x1.2 y luego setSize(1.4, 0.9);
                // JumpAttackAI multiplica runSpeed (0.7) por 0.8.
                z.run_speed = 0.56;
                z.damage = 6;
                z.default_look_angle = 0.0;
            }
            TipoMob::Oveja => {
                // Sheep: QuadrupedMob, setSize(1.4, 1.72), heightOffset 1.72 y
                // BasicAI con el runSpeed por defecto (0.7). Es pasiva.
                z.run_speed = 0.7;
                z.damage = 0;
                z.default_look_angle = 0.0;
            }
            TipoMob::Jugador => {
                // Remoto: caja humana 0.6x1.8, sin IA ni dano de mob.
                z.run_speed = 0.0;
                z.damage = 0;
                z.default_look_angle = 0.0;
            }
        }
        // Orden de la tira que empaqueta legacy/juego.rs: char.png, mob/zombie.png,
        // mob/skeleton.png, mob/creeper.png y mob/pig.png.
        z.piel = match tipo {
            TipoMob::Zombi => 64.0,
            TipoMob::Esqueleto => 128.0,
            TipoMob::Creeper => 192.0,
            TipoMob::Cerdo => 256.0,
            TipoMob::Arana => 320.0,
            TipoMob::Oveja => 384.0,
            TipoMob::Jugador => 0.0,
        };
        z.piel_fur = if tipo == TipoMob::Oveja { 448.0 } else { 0.0 };
        z.extra.clear();
        z.torax = None;
        z.armadura.clear();
        z.capas.clear();
        // HumanoidMob: dos tiradas independientes de Math.random() < 0.2, una
        // para el casco y otra para el peto. Zombie y Skeleton heredan de ahi;
        // el creeper, el cerdo y la arana no llevan armadura.
        if matches!(tipo, TipoMob::Zombi | TipoMob::Esqueleto) {
            z.helmet = randf() < 0.2;
            z.armor = randf() < 0.2;
            z.armadura = armadura_humanoide(z.helmet, z.armor);
        }
        match tipo {
            TipoMob::Jugador => {
                // Layout 64x64: brazo y pierna izquierdos usan UVs propias
                // espejadas; el resto de piezas base ya sirve tal cual.
                let mut arm1 = Cube::new(32.0, 48.0);
                arm1.add_box_espejo(-1.0, -2.0, -2.0, 4, 12, 4, 32.0, 48.0);
                arm1.set_pos(5.0, 2.0, 0.0);
                z.arm1 = arm1;
                let mut leg1 = Cube::new(16.0, 48.0);
                leg1.add_box_espejo(-2.0, 0.0, -2.0, 4, 12, 4, 16.0, 48.0);
                leg1.set_pos(2.0, 12.0, 0.0);
                z.leg1 = leg1;
                z.capas = capas_jugador();
            }
            TipoMob::Zombi => {}
            TipoMob::Esqueleto => {
                // Esqueleto: mismo esqueleto humanoide, pero brazos y piernas
                // de 2x2 en vez de 4x4.
                z.head = caja(-4.0, -8.0, -4.0, 8, 8, 8, 0.0, 0.0);
                z.body = caja(-4.0, 0.0, -2.0, 8, 12, 4, 16.0, 16.0);
                z.arm0 = caja(-2.0, -2.0, -1.0, 2, 12, 2, 40.0, 16.0);
                z.arm0.set_pos(-5.0, 2.0, 0.0);
                z.arm1 = caja(-1.0, -2.0, -1.0, 2, 12, 2, 40.0, 16.0);
                z.arm1.set_pos(5.0, 2.0, 0.0);
                z.leg0 = caja(-1.0, 0.0, -1.0, 2, 12, 2, 0.0, 16.0);
                z.leg0.set_pos(-2.0, 12.0, 0.0);
                z.leg1 = caja(-1.0, 0.0, -1.0, 2, 12, 2, 0.0, 16.0);
                z.leg1.set_pos(2.0, 12.0, 0.0);
            }
            TipoMob::Creeper => {
                // d/c del jar: la misma cabeza y el mismo cuerpo que el humanoide
                // y cuatro patas de 4x6x4 en (-2,12,±4).
                z.head = caja(-4.0, -8.0, -4.0, 8, 8, 8, 0.0, 0.0);
                z.body = caja(-4.0, 0.0, -2.0, 8, 12, 4, 16.0, 16.0);
                z.arm0.visible = false;
                z.arm1.visible = false;
                z.leg0.visible = false;
                z.leg1.visible = false;
                for (x, zz) in [(-2.0, 4.0), (2.0, 4.0), (-2.0, -4.0), (2.0, -4.0)] {
                    let mut pata = caja(-2.0, 0.0, -2.0, 4, 6, 4, 0.0, 16.0);
                    pata.set_pos(x, 12.0, zz);
                    z.extra.push(pata);
                }
            }
            TipoMob::Cerdo => {
                // d/k del jar: hocico en (-4,-4,-8) sobre (0,12,-6) y cuerpo de
                // 10x16x8 en (-5,-10,-7) girado 90 grados sobre x, con la piel en
                // (28,8). Las cuatro patas van en (∓3,18,7) y (∓3,18,-5).
                z.head = caja(-4.0, -4.0, -8.0, 8, 8, 8, 0.0, 0.0);
                z.head.set_pos(0.0, 12.0, -6.0);
                z.body = caja(-5.0, -10.0, -7.0, 10, 16, 8, 28.0, 8.0);
                z.body.set_pos(0.0, 11.0, 2.0);
                z.cuerpo_xr = 90.0;
                z.arm0.visible = false;
                z.arm1.visible = false;
                z.leg0.visible = false;
                z.leg1.visible = false;
                for (x, zz) in [(-3.0, 7.0), (3.0, 7.0), (-3.0, -5.0), (3.0, -5.0)] {
                    let mut pata = caja(-2.0, 0.0, -2.0, 4, 6, 4, 0.0, 16.0);
                    pata.set_pos(x, 18.0, zz);
                    z.extra.push(pata);
                }
            }
            TipoMob::Arana => {
                // d/j del jar: cabeza 8x8x8 en (32,4), cuerpo 10x8x12 en (0,0)
                // y ocho patas de 16x2x2 en (18,0). Izquierda -15..1, derecha
                // -1..15; las cuatro parejas van en z 2, 1, 0 y -1.
                z.head = caja(-4.0, -4.0, -8.0, 8, 8, 8, 32.0, 4.0);
                z.head.set_pos(0.0, 0.0, -3.0);
                z.arm0.visible = false;
                z.arm1.visible = false;
                z.leg0.visible = false;
                z.leg1.visible = false;
                // d/j: el torax de 6x6x6 va en el origen y el abdomen de
                // 10x8x12 en (0,0,9), con su UV en (0,12).
                z.torax = Some(caja(-3.0, -3.0, -3.0, 6, 6, 6, 0.0, 0.0));
                z.body = caja(-5.0, -4.0, -6.0, 10, 8, 12, 0.0, 12.0);
                z.body.set_pos(0.0, 0.0, 9.0);
                for (x, zz) in [
                    (-4.0, 2.0),
                    (4.0, 2.0),
                    (-4.0, 1.0),
                    (4.0, 1.0),
                    (-4.0, 0.0),
                    (4.0, 0.0),
                    (-4.0, -1.0),
                    (4.0, -1.0),
                ] {
                    let mut pata = if x < 0.0 {
                        caja(-15.0, -1.0, -1.0, 16, 2, 2, 18.0, 0.0)
                    } else {
                        caja(-1.0, -1.0, -1.0, 16, 2, 2, 18.0, 0.0)
                    };
                    pata.set_pos(x, 0.0, zz);
                    z.extra.push(pata);
                }
                // Spider(): heightOffset 0.72 y setSize(1.4, 0.9).
                z.e.set_size(1.4, 0.9);
                z.e.height_offset = 0.72;
            }
            TipoMob::Oveja => {
                // a/a del jar: cabeza 6x6x8 en (0,6,-8), cuerpo 8x16x6 en
                // (0,5,2) girado 90 grados y patas 4x12x4 en (12,7/-5).
                z.head = caja(-3.0, -4.0, -6.0, 6, 6, 8, 0.0, 0.0);
                z.head.set_pos(0.0, 6.0, -8.0);
                z.body = caja(-4.0, -10.0, -7.0, 8, 16, 6, 28.0, 8.0);
                z.body.set_pos(0.0, 5.0, 2.0);
                z.cuerpo_xr = 90.0;
                z.arm0.visible = false;
                z.arm1.visible = false;
                z.leg0.visible = false;
                z.leg1.visible = false;
                for (x, zz) in [(-3.0, 7.0), (3.0, 7.0), (-3.0, -5.0), (3.0, -5.0)] {
                    let mut pata = caja(-2.0, 0.0, -2.0, 4, 12, 4, 0.0, 16.0);
                    pata.set_pos(x, 12.0, zz);
                    z.extra.push(pata);
                }
                // d del jar: la lana repite las piezas con grow 0.6, 1.75 y 0.5.
                let mut fur_cabeza = Cube::new(0.0, 0.0);
                fur_cabeza.add_box_inflado(-3.0, -4.0, -4.0, 6, 6, 6, 0.6, 0.0, 0.0);
                fur_cabeza.set_pos(0.0, 6.0, -8.0);
                z.fur.push(fur_cabeza);
                let mut fur_cuerpo = Cube::new(28.0, 8.0);
                fur_cuerpo.add_box_inflado(-4.0, -10.0, -7.0, 8, 16, 6, 1.75, 28.0, 8.0);
                fur_cuerpo.set_pos(0.0, 5.0, 2.0);
                z.fur.push(fur_cuerpo);
                for (x, zz) in [(-3.0, 7.0), (3.0, 7.0), (-3.0, -5.0), (3.0, -5.0)] {
                    let mut pata = Cube::new(0.0, 16.0);
                    pata.add_box_inflado(-2.0, 0.0, -2.0, 4, 6, 4, 0.5, 0.0, 16.0);
                    pata.set_pos(x, 12.0, zz);
                    z.fur.push(pata);
                }
                z.e.set_size(1.4, 1.72);
                z.e.height_offset = 1.72;
            }
        }
        z
    }

    pub fn tick(&mut self, level: &dyn Mundo) {
        self.tick_con(level, Fisica::ZOMBI_132328);
    }

    /// Entity.move del jar: walkDist += distancia horizontal * 0.6 y cada vez
    /// que cruza nextStep suena `step.` + el SoundType del bloque bajo los
    /// pies: `(int)x, (int)(y - 0.2 - heightOffset), (int)z`. En el port la
    /// altura de los pies esta en `e.z`, asi que el heightOffset se cancela y
    /// queda `(int)(e.z - 0.2)`.
    fn acumular_paso(&mut self, level: &dyn Mundo, dist: f32) {
        self.paso_dist += dist * 0.6;
        if !self.e.on_ground || self.paso_dist <= self.paso_siguiente {
            return;
        }
        self.paso_siguiente = self.paso_dist + 1.0;
        let bloque = level.tile(
            self.e.x.floor() as i32,
            self.e.y.floor() as i32,
            (self.e.z - 0.2).floor() as i32,
        );
        let (muestra, vol, tono) = crate::legacy::tiles::sonido(bloque);
        if !muestra.is_empty() {
            // Mob.playStepSound: `getVolume()*0.75` y `getPitch()`. El reparto
            // aleatorio de esos dos se aplica al reproducir (juego.rs).
            self.paso_pendiente = Some((muestra, vol, tono));
        }
    }

    pub fn tick_con(&mut self, level: &dyn Mundo, f: Fisica) {
        self.e.tick_prev();
        self.rot += self.rot_a;
        self.rot_a *= 0.99;
        self.rot_a += (randf() - randf()) * randf() * randf() * f.ruido_giro;
        let xa = self.rot.sin();
        let za = self.rot.cos();
        if self.e.on_ground && randf() < f.prob_salto {
            self.e.zd = f.salto;
        }
        let accel = if self.e.on_ground { f.aceleracion_suelo } else { f.aceleracion_aire };
        // moveRelative del original recibe (strafe, avance): el zombi le pasa
        // (sin(rot), cos(rot)). Nuestro move_relative recibe (avance, strafe) y
        // su avance con yaw 0 apunta a -profundidad, asi que hay que invertir el
        // avance. Antes se pasaban (sin, cos) y el zombi caminaba de lado,
        // perpendicular a su cuerpo.
        self.e.move_relative(-za, xa, accel);
        self.e.zd -= f.gravedad;
        let (xd, yd, zd) = (self.e.xd, self.e.yd, self.e.zd);
        self.e.mover(xd, yd, zd, level);
        self.e.xd *= 0.91;
        self.e.zd *= 0.98;
        self.e.yd *= 0.91;
        if f.reciclar_arriba && self.e.z > 100.0 {
            self.e.reset_pos(level);
        }
        if self.e.on_ground {
            self.e.xd *= f.friccion_suelo;
            self.e.yd *= f.friccion_suelo;
        }
        let dx = self.e.x - self.e.xo;
        let dy = self.e.y - self.e.yo;
        self.acumular_paso(level, (dx * dx + dy * dy).sqrt());
    }

    /// Mob.hurt del jar: la primera mitad de la invulnerabilidad descarta los
    /// golpes que no superen al ultimo (`lastHealth - n < health`), y al resto
    /// les deja quitar vida desde lastHealth sin reiniciar el contador.
    /// hurtTime 10 y empuje de 0.4 alejando al mob de quien le pega (el salto
    /// va limitado a 0.4).
    pub fn hurt(&mut self, n: i32, desde: Option<(f32, f32)>) {
        if self.salud <= 0 || self.creativo {
            return;
        }
        if self.invulnerable as f32 > self.invulnerable_max as f32 / 2.0 {
            if self.last_health - n >= self.salud {
                return;
            }
            self.salud = self.last_health - n;
        } else {
            self.last_health = self.salud;
            self.invulnerable = self.invulnerable_max;
            self.salud -= n;
            self.hurt_time = 10;
        }
        // BasicAI.hurt: cualquier golpe reinicia noActionTime.
        self.no_action_time = 0;
        // Mob.hurt: hurtDir sale del atacante relativo al yaw; sin atacante
        // (o con un golpe sin direccion) cae a 0 o 180 al azar.
        self.hurt_dir = match desde {
            Some((dx, dz)) => dz.atan2(dx).to_degrees() - self.yaw,
            None => {
                if randf() < 0.5 {
                    0.0
                } else {
                    180.0
                }
            }
        };
        if let Some((dx, dy)) = desde {
            let l = (dx * dx + dy * dy).sqrt().max(0.001);
            self.e.xd = self.e.xd / 2.0 - dx / l * 0.4;
            self.e.yd = self.e.yd / 2.0 - dy / l * 0.4;
            self.e.zd = (self.e.zd / 2.0 + 0.4).min(0.4);
        }
    }

    /// Altura del jar: `Mob.y` esta 1.62 por encima de los pies (1.72 en el
    /// cerdo). El port guarda los pies en `e.z`, asi que todo lo que en el jar
    /// usa `y` (IA, `isUnderWater`, flechas) suma esta altura.
    pub fn altura_jar(&self) -> f32 {
        match self.tipo {
            TipoMob::Cerdo => 1.72,
            TipoMob::Arana => 0.72,
            TipoMob::Oveja => 1.72,
            _ => 1.62,
        }
    }

    /// Mob.tick + Mob.travel de 0.24/0.25 con la IA ya decidida por el juego
    /// (xxa/yya/jumping son los de BasicAI). `agua`/`lava` son
    /// `isInWater`/`isInLava` (la caja encogida 0.4 por arriba y por abajo
    /// toca liquido) y `bajo_agua` es `isUnderWater` (el bloque a la altura de
    /// la cara, y + 0.12). Deja animStep, run y yBodyRot como el jar.
    pub fn tick_survival(
        &mut self,
        level: &dyn Mundo,
        agua: bool,
        lava: bool,
        bajo_agua: bool,
    ) {
        self.e.tick_prev();
        if self.invulnerable > 0 {
            self.invulnerable -= 1;
        }
        if self.attack_time > 0 {
            self.attack_time -= 1;
        }
        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.salud <= 0 {
            self.death_time += 1;
        }
        // Ahogo y lava de Mob.tick.
        if bajo_agua {
            if self.air_supply > 0 {
                self.air_supply -= 1;
            } else {
                self.hurt(2, None);
            }
        } else {
            self.air_supply = 300;
        }
        if lava {
            self.hurt(10, None);
        }
        self.anim_step_o = self.anim_step;
        // `run` entra en la interpolacion del render: sin esta foto se
        // interpolaba siempre desde 0 y el balanceo del mob colapsaba en cada
        // tick (el temblor que se veia al caminar).
        self.run_o = self.run;
        self.yaw_cuerpo_o = self.yaw_cuerpo;
        self.x_rot_o = self.x_rot;
        self.yaw_o = self.yaw;
        self.tick_count += 1;
        self.yaw = -self.rot.to_degrees();

        // BasicAI.tick: el impulso de salto va antes de travel.
        if self.jumping {
            if agua || lava {
                self.e.zd += 0.04;
            } else if self.e.on_ground {
                if self.tipo == TipoMob::Arana && self.atacando {
                    // JumpAttackAI.jumpFromGround: cero velocidad, avance de
                    // 0.6 hacia el objetivo y salto de 0.5.
                    self.e.xd = 0.0;
                    self.e.yd = 0.0;
                    let (sr, cr) = self.rot.sin_cos();
                    self.e.xd = sr * 0.6;
                    self.e.yd = cr * 0.6;
                    self.e.zd = 0.5;
                } else {
                    self.e.zd = 0.42;
                }
            }
        }
        self.xxa *= 0.98;
        self.yya *= 0.98;
        self.yrot_a *= 0.9;

        // Entity.moveRelative con la direccion de este port: avanzar es
        // (sin rot, cos rot) y el lateral (cos rot, -sin rot). Como en el jar,
        // el vector de entrada solo se normaliza si mide mas de 1: si mide
        // menos, la aceleracion se divide entre 1 y el empuje queda multiplicado
        // por su longitud. Por eso runSpeed si cambia la velocidad (0.3 -> 0.03).
        let (sr, cr) = self.rot.sin_cos();
        let accel = if agua || lava {
            0.02
        } else if self.e.on_ground {
            0.1
        } else {
            0.02
        };
        let mut largo = (self.xxa * self.xxa + self.yya * self.yya).sqrt();
        if largo >= 0.01 {
            if largo < 1.0 {
                largo = 1.0;
            }
            let d = accel / largo;
            self.e.xd += (self.xxa * cr + self.yya * sr) * d;
            self.e.yd += (self.yya * cr - self.xxa * sr) * d;
        }
        let (xd, yd, zd) = (self.e.xd, self.e.yd, self.e.zd);
        let z_antes = self.e.z;
        self.e.mover(xd, yd, zd, level);
        // Entity.move: fallDistance suma el descenso aplicado y al tocar el
        // suelo llama a Mob.causeFallDamage, que usa ceil(caida - 3).
        let bajado = self.e.z - z_antes;
        if self.e.on_ground {
            if self.caida > 3.0 {
                let n = (self.caida - 3.0).ceil() as i32;
                if n > 0 {
                    self.hurt(n, None);
                }
            }
            self.caida = 0.0;
        } else if bajado < 0.0 {
            self.caida += -bajado;
        }
        // Mob.tick: el agua borra fallDistance.
        if agua {
            self.caida = 0.0;
        }
        // horizontalCollision del jar: algun eje horizontal quedo bloqueado.
        let col_h = (xd != 0.0 && self.e.xd == 0.0) || (yd != 0.0 && self.e.yd == 0.0);
        if agua {
            self.e.xd *= 0.8;
            self.e.yd *= 0.8;
            self.e.zd = self.e.zd * 0.8 - 0.02;
            if col_h && self.libre(level, self.e.xd, self.e.yd, self.e.zd + 0.6 + z_antes - self.e.z) {
                self.e.zd = 0.3;
            }
        } else if lava {
            self.e.xd *= 0.5;
            self.e.yd *= 0.5;
            self.e.zd = self.e.zd * 0.5 - 0.02;
            if col_h && self.libre(level, self.e.xd, self.e.yd, self.e.zd + 0.6 + z_antes - self.e.z) {
                self.e.zd = 0.3;
            }
        } else {
            self.e.xd *= 0.91;
            self.e.yd *= 0.91;
            self.e.zd = self.e.zd * 0.98 - 0.08;
            if self.e.on_ground {
                self.e.xd *= 0.6;
                self.e.yd *= 0.6;
            }
        }

        // Cola de Mob.tick: animStep, run y yBodyRot.
        let dx = self.e.x - self.e.xo;
        let dz = self.e.y - self.e.yo;
        let dist = (dx * dx + dz * dz).sqrt();
        self.acumular_paso(level, dist);
        let mut cuerpo = self.yaw_cuerpo;
        let mut paso = 0.0;
        let mut objetivo = 0.0;
        if dist > 0.05 {
            objetivo = 1.0;
            paso = dist * 3.0;
            cuerpo = -(dx.atan2(dz).to_degrees());
        }
        if !self.e.on_ground {
            objetivo = 0.0;
        }
        self.run += (objetivo - self.run) * 0.3;
        let mut d2 = normaliza_angulo(cuerpo - self.yaw_cuerpo);
        self.yaw_cuerpo += d2 * 0.1;
        let mut d3 = normaliza_angulo(self.yaw - self.yaw_cuerpo);
        let girado = d3 < -90.0 || d3 >= 90.0;
        d3 = d3.clamp(-75.0, 75.0);
        self.yaw_cuerpo = self.yaw - d3;
        self.yaw_cuerpo += d3 * 0.1;
        if girado {
            paso = -paso;
        }
        self.anim_step += paso;

        // Sheep.aiStep: la cabeza baja 0.2 por tick mientras pasta y vuelve a
        // subir al terminar. El modelo la desplaza 8 texels y 1 hacia delante.
        if self.tipo == TipoMob::Oveja {
            self.graze_o = self.graze;
            self.graze = (self.graze + if self.grazing { 0.2 } else { -0.2 }).clamp(0.0, 1.0);
            self.head.y = 6.0 + self.graze * 8.0;
            self.head.z = -8.0 - self.graze;
            if let Some(h) = self.fur.first_mut() {
                h.y = 6.0 + self.graze * 8.0;
                h.z = -8.0 - self.graze;
            }
        }
    }

    /// Entity.isFree: la caja movida no toca ningun bloque solido ni liquido.
    fn libre(&self, level: &dyn Mundo, dx: f32, dy: f32, dz: f32) -> bool {
        let b = self.e.bb;
        let caja = BlockBox {
            x0: b.x0 + dx,
            x1: b.x1 + dx,
            y0: b.y0 + dy,
            y1: b.y1 + dy,
            z0: b.z0 + dz,
            z1: b.z1 + dz,
        };
        level.cajas(&caja).is_empty() && !level.liquido(&caja)
    }

    /// Mob.render del jar: escala 0.0625, bob de -|cos(anim*0.6662)|*5*run-23,
    /// giro 180-yBodyRot y cabeza con yRot-yBodyRot.
    ///
    /// La pose se arma en una pila fija (maximo 12 piezas) y se emite en el
    /// acto: antes se reservaba un Vec por mob y por frame y cada pieza hacia
    /// dos recorridos con ptr::eq para saber si era lana o armadura.
    pub fn vertices_survival(&self, a: f32, brillo: f32, out: &mut Vec<[f32; 6]>) {
        const CARAS: [usize; 6] = [0, 1, 2, 0, 2, 3];
        let pi = std::f32::consts::PI;
        let giro = |r: f32| r.to_degrees();
        let size = 0.0625f32;
        let ancho_piel = ANCHO_PIEL.load(Ordering::Relaxed) as f32;
        let inv_ancho = 1.0 / ancho_piel;
        let lerp = |o: f32, n: f32| o + (n - o) * a;
        let yaw = lerp_angulo(self.yaw_o, self.yaw, a);
        let yaw_cuerpo = lerp_angulo(self.yaw_cuerpo_o, self.yaw_cuerpo, a);
        let x_rot = lerp(self.x_rot_o, self.x_rot);
        let run = lerp(self.run_o, self.run);
        let anim = lerp(self.anim_step_o, self.anim_step);
        let tick = self.tick_count as f32 + a;
        let ataque = ((self.attack_time as f32 - (1.0 - a)).max(0.0)) / 5.0;
        let yy = -((anim * 0.6662).cos().abs()) * 5.0 * run - 23.0;
        // Pig.heightOffset es 1.72 (los demas 1.62), asi que el cerdo se dibuja
        // 0.1 bloques mas alto sobre sus pies.
        // Mob.render translate a y - 1.62 y el jar guarda y = pies +
        // heightOffset; el cerdo (1.72) sube 0.1 y la arana (0.72) baja 0.9.
        let subida = match self.tipo {
            TipoMob::Cerdo | TipoMob::Oveja => 0.1,
            TipoMob::Arana => -0.9,
            _ => 0.0,
        };
        let px = self.e.xo + (self.e.x - self.e.xo) * a;
        let py = self.e.yo + (self.e.y - self.e.yo) * a;
        // Entity.move: la y del jar es pies + heightOffset - ySlideOffset y el
        // render interpola entre la de este tick y la del anterior. Restarlo
        // aqui suaviza la subida de 0.5 de footSize como en el original.
        let z_visual = self.e.z - self.e.y_slide_pinta;
        let zo_visual = self.e.zo - self.e.y_slide_pinta_o;
        let pz = zo_visual + (z_visual - zo_visual) * a + subida;
        let rot_y = (180.0 - yaw_cuerpo).to_radians();
        let (sr, cr) = rot_y.sin_cos();
        // Mob.render: inclinacion por daño y caida al morir. `hurtDir` gira el
        // eje del golpe y la caida llega a 90 grados a los ~6,7 ticks (f12^2 *
        // 800 con deathTime/20), como en el jar.
        let mut incl = 0.0f32;
        if self.hurt_time as f32 - a > 0.0 || self.salud <= 0 {
            let mut h = (self.hurt_time as f32 - a).max(0.0) / 10.0;
            if h > 0.0 {
                h = (h * h * h * h * pi).sin() * 14.0;
            }
            if self.salud <= 0 {
                let f = (self.death_time as f32 + a) / 20.0;
                h += f * f * 800.0;
                if h > 90.0 {
                    h = 90.0;
                }
            }
            incl = h;
        }
        let hd = self.hurt_dir;
        // Los senos y cosenos de la inclinacion y del giro del cuerpo no cambian
        // entre vertices: se calculan una vez por mob, no 36 veces por cara.
        let (sh, ch) = hd.to_radians().sin_cos();
        let (si, ci) = incl.to_radians().sin_cos();

        // Pila de piezas: cubo, giros en grados y desplazamiento de piel.
        let vacio: Option<(&Cube, (f32, f32, f32), f32)> = None;
        let mut piezas = [vacio; 12];
        let mut n = 0usize;
        macro_rules! meter {
            ($c:expr, $r:expr, $piel:expr) => {{
                if n < piezas.len() {
                    piezas[n] = Some(($c, $r, $piel));
                    n += 1;
                }
            }};
        }
        let cabeza = (x_rot, yaw - yaw_cuerpo, 0.0f32);
        let piel = self.piel;
        let piel_fur = self.piel_fur;
        let piel_arm = piel_armadura();
        match self.tipo {
            TipoMob::Jugador => {
                // Pose del jugador local: brazos colgando con balanceo
                // contrario a las piernas, sin inclinacion de ataque.
                let fase = (anim * 0.6662).cos() * 1.4 * run;
                let brazo0 = (giro((anim * 0.6662 + pi).cos() * 1.4 * run * 0.5), 0.0, 0.0);
                let brazo1 = (giro((anim * 0.6662).cos() * 1.4 * run * 0.5), 0.0, 0.0);
                meter!(&self.head, cabeza, piel);
                meter!(&self.body, (self.cuerpo_xr, 0.0, 0.0), piel);
                meter!(&self.arm0, brazo0, piel);
                meter!(&self.arm1, brazo1, piel);
                meter!(&self.leg0, (giro(fase), 0.0, 0.0), piel);
                meter!(&self.leg1, (giro((anim * 0.6662 + pi).cos() * 1.4 * run), 0.0, 0.0), piel);
                if self.capas.len() == 6 {
                    meter!(&self.capas[0], cabeza, piel);
                    meter!(&self.capas[1], (self.cuerpo_xr, 0.0, 0.0), piel);
                    meter!(&self.capas[2], brazo0, piel);
                    meter!(&self.capas[3], brazo1, piel);
                    meter!(&self.capas[4], (giro(fase), 0.0, 0.0), piel);
                    meter!(&self.capas[5], (giro((anim * 0.6662 + pi).cos() * 1.4 * run), 0.0, 0.0), piel);
                }
            }
            TipoMob::Zombi | TipoMob::Esqueleto => {
                // d/d: brazos al frente; `a` es attackTime/5.
                let s1 = (ataque * pi).sin();
                let s2 = ((1.0 - (1.0 - ataque) * (1.0 - ataque)) * pi).sin();
                let brazo = -1.5707964 - (s1 * 1.2 - s2 * 0.4);
                let brazo_y = -(0.1 - s1 * 0.6);
                let vaiven = (tick * 0.09).cos() * 0.05 + 0.05;
                let cabeceo = (tick * 0.067).sin() * 0.05;
                let brazo0 = (giro(brazo + cabeceo), giro(brazo_y), giro(vaiven));
                let brazo1 = (giro(brazo - cabeceo), giro(-brazo_y), giro(-vaiven));
                meter!(&self.head, cabeza, piel);
                meter!(&self.body, (self.cuerpo_xr, 0.0, 0.0), piel);
                meter!(&self.arm0, brazo0, piel);
                meter!(&self.arm1, brazo1, piel);
                meter!(&self.leg0, (giro((anim * 0.6662).cos() * 1.4 * run), 0.0, 0.0), piel);
                meter!(&self.leg1, (giro((anim * 0.6662 + pi).cos() * 1.4 * run), 0.0, 0.0), piel);
                // HumanoidMob.renderModel: tras el modelo base se dibuja el
                // `humanoid.armor` copiando los giros de la cabeza y de los
                // brazos. Las piernas quedan invisibles y las cajas ya traen
                // `visible` puesto segun el sorteo del casco y del peto.
                if self.armadura.len() == 4 {
                    meter!(&self.armadura[0], cabeza, piel_arm);
                    meter!(&self.armadura[1], (self.cuerpo_xr, 0.0, 0.0), piel_arm);
                    meter!(&self.armadura[2], brazo0, piel_arm);
                    meter!(&self.armadura[3], brazo1, piel_arm);
                }
            }
            TipoMob::Creeper => {
                meter!(&self.head, cabeza, piel);
                meter!(&self.body, (0.0, 0.0, 0.0), piel);
                for (i, pata) in self.extra.iter().enumerate().take(4) {
                    // d/c: delante-izquierda y atras-derecha en fase; las
                    // otras dos al contrario. Antes las dos delanteras iban
                    // juntas y el creeper parecia saltar.
                    let fase = if i == 0 || i == 3 { 0.0 } else { pi };
                    meter!(pata, (giro((anim * 0.6662 + fase).cos() * 1.4 * run), 0.0, 0.0), piel);
                }
            }
            TipoMob::Cerdo => {
                meter!(&self.head, cabeza, piel);
                meter!(&self.body, (self.cuerpo_xr, 0.0, 0.0), piel);
                for (i, pata) in self.extra.iter().enumerate().take(4) {
                    // d y g con cos(anim), e y f con cos(anim + pi).
                    let fase = if i == 0 || i == 3 { 0.0 } else { pi };
                    meter!(pata, (giro((anim * 0.6662 + fase).cos() * 1.4 * run), 0.0, 0.0), piel);
                }
            }
            TipoMob::Arana => {
                // d/j: la cabeza y el cuerpo giran como en Mob.render y las
                // ocho patas llevan su balanceo propio. El jar usa el doble
                // de frecuencia para el giro horizontal y la frecuencia
                // normal para el vertical.
                meter!(&self.head, cabeza, piel);
                // El abdomen no lleva giro: las cajas del jar ya estan en
                // horizontal (10x8x12 en z+9).
                meter!(&self.body, (0.0, 0.0, 0.0), piel);
                if let Some(t) = &self.torax {
                    meter!(t, (0.0, 0.0, 0.0), piel);
                }
                // d/j: las parejas exteriores abren 45 grados (no 90) y las
                // interiores 22,5; el giro vertical arranca en -+45/-+33,3.
                let base_y = [45.0f32, -45.0, 22.5, -22.5, -22.5, 22.5, -45.0, 45.0];
                let base_z = [-45.0f32, 45.0, -33.3, 33.3, -33.3, 33.3, -45.0, 45.0];
                let aa = anim * 0.6662 * 2.0;
                let bb = anim * 0.6662;
                let gira = |fase: f32| -fase.cos() * 0.4 * run;
                let sube = |fase: f32| fase.sin().abs() * 0.4 * run;
                let dy = [
                    gira(aa),
                    -gira(aa),
                    gira(aa + pi),
                    -gira(aa + pi),
                    gira(aa + pi / 2.0),
                    -gira(aa + pi / 2.0),
                    gira(aa + 3.0 * pi / 2.0),
                    -gira(aa + 3.0 * pi / 2.0),
                ];
                let dz = [
                    sube(bb),
                    -sube(bb),
                    sube(bb + pi),
                    -sube(bb + pi),
                    sube(bb + pi / 2.0),
                    -sube(bb + pi / 2.0),
                    sube(bb + 3.0 * pi / 2.0),
                    -sube(bb + 3.0 * pi / 2.0),
                ];
                for (i, pata) in self.extra.iter().enumerate().take(8) {
                    meter!(pata, (0.0, base_y[i] + dy[i], base_z[i] + dz[i]), piel);
                }
            }
            TipoMob::Oveja => {
                // a/a: cuadrupedo con la cabeza 6x6x8, el cuerpo girado 90
                // grados y las cuatro patas de 12. La lana (d) repite las
                // piezas infladas y se dibuja con su propia textura.
                meter!(&self.head, cabeza, piel);
                meter!(&self.body, (self.cuerpo_xr, 0.0, 0.0), piel);
                for (i, pata) in self.extra.iter().enumerate().take(4) {
                    let fase = if i == 0 || i == 3 { 0.0 } else { pi };
                    meter!(pata, (giro((anim * 0.6662 + fase).cos() * 1.4 * run), 0.0, 0.0), piel);
                }
                if self.has_fur && self.fur.len() >= 6 {
                    meter!(&self.fur[0], cabeza, piel_fur);
                    meter!(&self.fur[1], (self.cuerpo_xr, 0.0, 0.0), piel_fur);
                    for (i, pata) in self.fur[2..6].iter().enumerate() {
                        let fase = if i == 0 || i == 3 { 0.0 } else { pi };
                        meter!(pata, (giro((anim * 0.6662 + fase).cos() * 1.4 * run), 0.0, 0.0), piel_fur);
                    }
                }
            }
        }
        for pieza in piezas[..n].iter() {
            let Some((cube, (xr, yr, zr), piel)) = *pieza else { continue };
            if !cube.visible {
                continue;
            }
            // Igual con los tres giros de la pieza: son los mismos para todos
            // sus vertices.
            let (sxr, cxr) = xr.to_radians().sin_cos();
            let (syr, cyr) = yr.to_radians().sin_cos();
            let (szr, czr) = zr.to_radians().sin_cos();
            for poly in cube.polygons.iter() {
                for idx in CARAS {
                    let v = poly.vertices[idx];
                    // rot_x, rot_y_ y rot_z con sus senos y cosenos ya hechos.
                    let (ax, ay, az) = (
                        v.pos.x,
                        v.pos.y * cxr - v.pos.z * sxr,
                        v.pos.y * sxr + v.pos.z * cxr,
                    );
                    let (bx, by, bz) = (ax * cyr + az * syr, ay, -ax * syr + az * cyr);
                    let (cx, cy, cz) = (bx * czr - by * szr, bx * szr + by * czr, bz);
                    let mx = cx + cube.x;
                    let my = cy + cube.y;
                    let mz = cz + cube.z;
                    let sx = mx * size;
                    let sd = mz * size;
                    let su = -(my + yy) * size;
                    // Inclinacion: Ry(hurtDir) -> Rz(-incl) -> Ry(-hurtDir),
                    // el mismo orden que el jar apila tras el giro del cuerpo.
                    let (xi, zi) = (sx * ch + sd * sh, -sx * sh + sd * ch);
                    let (xi, su) = (xi * ci + su * si, -xi * si + su * ci);
                    let (xi, zi) = (xi * ch - zi * sh, xi * sh + zi * ch);
                    let rx = xi * cr + zi * sr;
                    let rd = -xi * sr + zi * cr;
                    out.push([
                        px + rx,
                        pz + su,
                        py + rd,
                        (v.u + piel) * inv_ancho,
                        v.v / 64.0,
                        brillo,
                    ]);
                }
            }
        }
    }

    // Vertices (pos + uv) del modelo en coordenadas de mundo, con la animacion
    // del original y la interpolacion `a` entre el tick anterior y el actual.
    pub fn vertices(&self, a: f32, out: &mut Vec<[f32; 6]>) {
        let time = (now_nanos() as f64 / 1.0e9) * 10.0 * self.speed as f64 + self.time_offs as f64;
        self.vertices_at(time, a, out);
    }

    /// Igual que `vertices`, pero con el tiempo de animacion fijado. Se usa en
    /// el arnes de careo para comparar la misma pose contra el original.
    pub fn vertices_at(&self, time: f64, a: f32, out: &mut Vec<[f32; 6]>) {
        // rd-132328 escala el modelo por 0.058333334; Mob.render del 0.25 usa
        // 0.0625 fijo para todos los tipos (Mob.java:221).
        let size = 0.058333334f32;
        let ancho_piel = ANCHO_PIEL.load(Ordering::Relaxed) as f32;
        let yy = (-((time * 0.6662).sin().abs()) as f32) * 5.0 - 23.0;
        let px = self.e.xo + (self.e.x - self.e.xo) * a;
        let py = self.e.yo + (self.e.y - self.e.yo) * a;
        let pz = self.e.zo + (self.e.z - self.e.zo) * a;

        // El original guarda estos valores en RADIANES: Cube.render los multiplica
        // por 57.29578 al llamar a glRotatef. Nuestros helpers rot_x/rot_y/rot_z
        // reciben grados, asi que hay que convertirlos; si se pasan tal cual, el
        // zombi mueve los brazos 57 veces menos y se queda tieso.
        let (head_yr, head_xr) = if self.cabeza_fija {
            (0.0, 0.0)
        } else {
            (
                (((time * 0.83).sin()) as f32).to_degrees(),
                (time.sin() as f32 * 0.8).to_degrees(),
            )
        };
        let arm0_xr = ((((time * 0.6662 + std::f64::consts::PI).sin()) as f32) * 2.0).to_degrees();
        let arm0_zr = ((((time * 0.2312).sin()) as f32 + 1.0) * 1.0).to_degrees();
        let arm1_xr = ((((time * 0.6662).sin()) as f32) * 2.0).to_degrees();
        let arm1_zr = ((((time * 0.2812).sin()) as f32 - 1.0) * 1.0).to_degrees();
        let leg0_xr = ((((time * 0.6662).sin()) as f32) * 1.4).to_degrees();
        let leg1_xr = ((((time * 0.6662 + std::f64::consts::PI).sin()) as f32) * 1.4).to_degrees();

        // Transformacion comun: traslacion + escala + giro del zombi.
        // En el original: scale(1,-1,1), scale(size), translate(0,yy,0),
        // rotateY(rot*57.3+180). Nuestro eje vertical es z, asi que el -1 va en z.
        let rot_y = (self.rot.to_degrees() + 180.0).to_radians();
        let (sr, cr) = rot_y.sin_cos();

        let mut piezas: Vec<(&Cube, (f32, f32, f32))> = vec![
            (&self.head, (head_xr, head_yr, 0.0)),
            (&self.body, (self.cuerpo_xr, 0.0, 0.0)),
            (&self.arm0, (arm0_xr, 0.0, arm0_zr)),
            (&self.arm1, (arm1_xr, 0.0, arm1_zr)),
            (&self.leg0, (leg0_xr, 0.0, 0.0)),
            (&self.leg1, (leg1_xr, 0.0, 0.0)),
        ];
        for cubo in &self.extra {
            piezas.push((cubo, (0.0, 0.0, 0.0)));
        }

        for (cube, (xr, yr, zr)) in piezas.iter() {
            if !cube.visible {
                continue;
            }
            for poly in cube.polygons.iter() {
                // Triangulo (0,1,2) y (0,2,3) con los mismos vertices.
                for idx in [0usize, 1, 2, 0, 2, 3] {
                    let v = poly.vertices[idx];
                    // 1) rotacion de la pieza (grados) y traslacion dentro del modelo
                    let (ax, ay, az) = rot_x(v.pos, *xr);
                    let (bx, by, bz) = rot_y_(ax, ay, az, *yr);
                    let (cx, cy, cz) = rot_z(bx, by, bz, *zr);
                    let mx = cx + cube.x;
                    let my = cy + cube.y;
                    let mz = cz + cube.z;
                    // 2) a mundo: escala, el -1 vertical del original metido en
                    //    translate(0, yy, 0), y giro del zombi alrededor del eje
                    //    vertical. Salida en coords de PANTALLA (x, arriba, fondo).
                    let sx = mx * size;
                    let sd = mz * size;
                    let su = -(my + yy) * size;
                    let rx = sx * cr + sd * sr;
                    let rd = -sx * sr + sd * cr;
                    out.push([px + rx, pz + su, py + rd, (v.u + self.piel) / ancho_piel, v.v / 64.0, 1.0]);
                }
            }
        }
    }
}

// Angulos del jar: se llevan al rango (-180, 180] para interpolar por el lado
// corto, como los bucles while de Mob.tick.
fn normaliza_angulo(mut d: f32) -> f32 {
    while d < -180.0 {
        d += 360.0;
    }
    while d >= 180.0 {
        d -= 360.0;
    }
    d
}

fn lerp_angulo(o: f32, n: f32, a: f32) -> f32 {
    o + normaliza_angulo(n - o) * a
}

fn rot_x(p: Vec3, deg: f32) -> (f32, f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

fn rot_y_(x: f32, y: f32, z: f32, deg: f32) -> (f32, f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (x * c + z * s, y, -x * s + z * c)
}

fn rot_z(x: f32, y: f32, z: f32, deg: f32) -> (f32, f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (x * c - y * s, x * s + y * c, z)
}

fn now_nanos() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// Creeper.getBrightness del jar de 0.25: el brillo pulsa con la salud
/// perdida (`Creeper.java:25-29`). A plena salud queda en 0.25; al morir
/// oscila entre 0.5 y 1.0 con el tick. El jar lo multiplica ademas por la luz
/// del bloque, que el port no aplica a ningun mob.
pub fn brillo_creeper(salud: i32, tick: f32) -> f32 {
    let perdida = ((20 - salud) as f32 / 20.0).clamp(0.0, 1.0);
    let pulso = (tick.sin() * 0.5 + 0.5) * perdida * 0.5 + 0.25 + perdida * 0.25;
    pulso.clamp(0.0, 1.0)
}

// Math.random() del original: basta con algo uniforme en [0,1).
pub fn randf() -> f32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEED: AtomicU32 = AtomicU32::new(0x9E3779B9);
    let mut s = SEED.load(Ordering::Relaxed);
    s ^= s << 13;
    s ^= s >> 17;
    s ^= s << 5;
    SEED.store(s, Ordering::Relaxed);
    (s as f32) / (u32::MAX as f32)
}

#[cfg(test)]
mod tests_cabeza_fija {
    use super::*;
    use crate::legacy::level::Nivel;

    // El modelo `character.a` de las Classic renderiza con `a.a(t, 0, 0)`: la
    // cabeza no gira. Los 36 primeros vertices son el cubo de la cabeza.
    #[test]
    fn la_cabeza_fija_no_se_mueve_con_el_tiempo() {
        let nivel = Nivel::new(12345);
        let mut z = Zombie::new(&nivel, 10.0, 10.0, 40.0);
        z.cabeza_fija = true;
        let (mut a, mut b) = (Vec::new(), Vec::new());
        z.vertices_at(0.0, 0.0, &mut a);
        z.vertices_at(1.7, 0.0, &mut b);
        // El salto vertical (translate 0,yy,0) mueve la cabeza en pantalla, pero
        // sin giro su x/z no cambian (la rotacion del mob es la misma).
        assert_eq!((a[0][0], a[0][2]), (b[0][0], b[0][2]));
        z.cabeza_fija = false;
        let (mut c, mut d) = (Vec::new(), Vec::new());
        z.vertices_at(0.0, 0.0, &mut c);
        z.vertices_at(1.7, 0.0, &mut d);
        assert_ne!((c[0][0], c[0][2]), (d[0][0], d[0][2]));
    }
}

#[cfg(test)]
mod tests_velocidad_mobs {
    use super::*;

    /// Suelo infinito en z=0 y aire arriba: mide solo la fisica de Mob.travel.
    struct Piso;

    impl Mundo for Piso {
        fn cajas(&self, bb: &BlockBox) -> Vec<BlockBox> {
            if bb.z0 <= 0.0 {
                vec![BlockBox {
                    x0: -1000.0,
                    x1: 1000.0,
                    y0: -1000.0,
                    y1: 1000.0,
                    z0: -1.0,
                    z1: 0.0,
                }]
            } else {
                Vec::new()
            }
        }

        fn dimensiones(&self) -> (usize, usize, usize) {
            (256, 256, 64)
        }
    }

    // BasicAI.travel en suelo llano: persiguiendo, BasicAI pone yya = runSpeed
    // cada tick; Mob.travel lo multiplica por 0.98 y aplica la aceleracion
    // 0.1 y la friccion 0.91*0.6. La velocidad estable es
    // 0.1 * 0.98 * runSpeed / (1 - 0.91*0.6) bloques/tick. moveRelative NO
    // sube la entrada a 1: por eso runSpeed si cambia la velocidad.
    // A 20 ticks/s, los valores del jar 0.25/0.27/0.30-s son:
    // zombi 4.317 b/s, esqueleto 1.295, creeper 3.022 y arana 2.418.
    #[test]
    fn la_velocidad_en_suelo_sigue_al_jar() {
        for (nombre, tipo, run_speed, b_s) in [
            ("zombi", TipoMob::Zombi, 1.0f32, 4.317f32),
            ("esqueleto", TipoMob::Esqueleto, 0.3, 1.295),
            ("creeper", TipoMob::Creeper, 0.7, 3.022),
            ("arana", TipoMob::Arana, 0.56, 2.418),
        ] {
            let mut z = Zombie::new_tipo(&Piso, 0.5, 0.5, 0.9, tipo);
            // setPos centra la caja: con z=0.9 los pies quedan en z=0.
            z.e.set_pos(0.5, 0.5, 0.9);
            z.rot = 0.0;
            assert_eq!(z.run_speed, run_speed, "{nombre}: runSpeed");
            // Arranque hasta velocidad estable (la friccion tarda ~20 ticks).
            for _ in 0..100 {
                z.yya = z.run_speed;
                z.xxa = 0.0;
                z.tick_survival(&Piso, false, false, false);
            }
            let y0 = z.e.y;
            for _ in 0..100 {
                z.yya = z.run_speed;
                z.xxa = 0.0;
                z.tick_survival(&Piso, false, false, false);
            }
            let b_tick = (z.e.y - y0) / 100.0;
            let medida = b_tick * 20.0;
            assert!(
                (medida - b_s).abs() < 0.02,
                "{nombre}: {medida} bloques/s (el jar da {b_s})"
            );
        }
    }

    // 0.27+ tiene Mob.footSize = 0.5: el mob sube una losa de medio bloque al
    // chocar de lado, sin saltar. 0.24/0.25 no lo tienen y la losa los para.
    #[test]
    fn el_mob_sube_una_losa_de_medio_bloque_como_el_jar() {
        use crate::legacy::level::Nivel;
        use crate::legacy::tiles;
        let mut nivel = Nivel::new(12345);
        for x in 98..104 {
            for y in 98..112 {
                for z in 0..nivel.fondo {
                    let id = if z <= 30 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x, y, z as i32, id);
                }
            }
        }
        nivel.set(100, 101, 31, tiles::LOSA_MITAD);
        let mut z = Zombie::new_tipo(&nivel, 100.5, 100.5, 31.9, TipoMob::Zombi);
        z.e.set_pos(100.5, 100.5, 31.9);
        z.e.foot_size = 0.5;
        z.rot = 0.0; // avanza hacia +y, contra la losa
        let mut subio_en = None;
        for t in 0..25 {
            z.yya = z.run_speed;
            z.xxa = 0.0;
            z.tick_survival(&nivel, false, false, false);
            if subio_en.is_none() && z.e.bb.z0 >= 31.49 {
                subio_en = Some(t);
            }
        }
        assert!(
            subio_en.is_some(),
            "el zombi de 0.27+ no subio la losa: z0={}",
            z.e.bb.z0
        );
        assert!(subio_en.unwrap() < 15, "tardo demasiado: {:?} ticks", subio_en);
        assert!(z.e.bb.y0 > 101.0, "no avanzo sobre la losa: y0={}", z.e.bb.y0);
        // Mismo mob con footSize 0 (0.24/0.25): la losa lo bloquea.
        let mut viejo = Zombie::new_tipo(&nivel, 100.5, 100.5, 31.9, TipoMob::Zombi);
        viejo.e.set_pos(100.5, 100.5, 31.9);
        viejo.rot = 0.0;
        for _ in 0..25 {
            viejo.yya = viejo.run_speed;
            viejo.xxa = 0.0;
            viejo.tick_survival(&nivel, false, false, false);
        }
        assert!(
            viejo.e.bb.z0 < 31.1,
            "0.24 subio una losa que su jar no sube: z0={}",
            viejo.e.bb.z0
        );
        assert!(
            viejo.e.bb.y1 <= 101.001,
            "0.24 atraveso la losa: y1={}",
            viejo.e.bb.y1
        );
    }

    // Mob.footSize = 0.5 solo escala medio bloque (la losa). Un bloque entero
    // no se sube solo: el reintento con footSize no gana avance horizontal.
    #[test]
    fn el_mob_no_sube_un_bloque_entero_con_foot_size() {
        use crate::legacy::level::Nivel;
        use crate::legacy::tiles;
        let mut nivel = Nivel::new(12345);
        for x in 98..104 {
            for y in 98..112 {
                for z in 0..nivel.fondo {
                    let id = if z <= 30 { tiles::PIEDRA } else { tiles::AIRE };
                    nivel.set(x, y, z as i32, id);
                }
            }
        }
        nivel.set(100, 101, 31, tiles::PIEDRA);
        let mut z = Zombie::new_tipo(&nivel, 100.5, 100.5, 31.9, TipoMob::Zombi);
        z.e.set_pos(100.5, 100.5, 31.9);
        z.e.foot_size = 0.5;
        z.rot = 0.0;
        for _ in 0..25 {
            z.yya = z.run_speed;
            z.xxa = 0.0;
            z.tick_survival(&nivel, false, false, false);
        }
        assert!(z.e.bb.z0 < 31.1, "subio un bloque entero: z0={}", z.e.bb.z0);
        assert!(z.e.bb.y1 <= 101.001, "atraveso el bloque: y1={}", z.e.bb.y1);
        assert!(z.e.bb.y0 < 100.9, "avanzo dentro del bloque: y0={}", z.e.bb.y0);
    }
}

#[cfg(test)]
mod tests_brillo_creeper {
    use super::brillo_creeper;

    #[test]
    fn el_brillo_del_creeper_sigue_al_jar() {
        // A plena salud el jar deja el creeper a 0.25, sin pulso.
        assert!((brillo_creeper(20, 0.0) - 0.25).abs() < 1e-6);
        assert!((brillo_creeper(20, 2.4) - 0.25).abs() < 1e-6);
        // Herido, el pulso sube y oscila con el tick.
        let a = brillo_creeper(10, 0.0);
        let b = brillo_creeper(10, 1.6);
        assert!((0.25..=1.0).contains(&a));
        assert!((0.25..=1.0).contains(&b));
        assert!((a - b).abs() > 1e-3);
        // A cero (o menos) de salud, el suelo del pulso es 0.5.
        assert!(brillo_creeper(0, 0.0) >= 0.5);
        assert!(brillo_creeper(-5, 0.0) >= 0.5);
        assert!(brillo_creeper(-5, 0.0) <= 1.0);
    }
}

#[cfg(test)]
mod tests_armadura {
    use super::*;
    use crate::legacy::level::Nivel;

    /// HumanoidMob sortea casco y peto por separado y el modelo
    /// `humanoid.armor` solo enciende las cajas que tocan.
    #[test]
    fn el_casco_y_el_peto_son_tiradas_independientes() {
        let solo_casco = armadura_humanoide(true, false);
        let visibles: Vec<bool> = solo_casco.iter().map(|c| c.visible).collect();
        assert_eq!(visibles, vec![true, false, false, false]);
        let solo_peto = armadura_humanoide(false, true);
        let visibles: Vec<bool> = solo_peto.iter().map(|c| c.visible).collect();
        assert_eq!(visibles, vec![false, true, true, true]);
    }

    #[test]
    fn solo_los_humanoides_llevan_modelo_de_armadura() {
        let nivel = Nivel::new(12345);
        let zombi = Zombie::new_tipo(&nivel, 0.0, 0.0, 40.0, TipoMob::Zombi);
        assert_eq!(zombi.armadura.len(), 4);
        let esqueleto = Zombie::new_tipo(&nivel, 0.0, 0.0, 40.0, TipoMob::Esqueleto);
        assert_eq!(esqueleto.armadura.len(), 4);
        // Creeper extiende Mob en el jar, no HumanoidMob.
        let creeper = Zombie::new_tipo(&nivel, 0.0, 0.0, 40.0, TipoMob::Creeper);
        assert!(creeper.armadura.is_empty());
        let cerdo = Zombie::new_tipo(&nivel, 0.0, 0.0, 40.0, TipoMob::Cerdo);
        assert!(cerdo.armadura.is_empty());
    }

    #[test]
    fn la_armadura_suma_sus_cuatro_cajas_al_modelo() {
        let nivel = Nivel::new(12345);
        let mut z = Zombie::new_tipo(&nivel, 0.0, 0.0, 40.0, TipoMob::Zombi);
        z.armadura = armadura_humanoide(true, true);
        let mut con = Vec::new();
        z.vertices_survival(0.0, 1.0, &mut con);
        z.armadura = armadura_humanoide(false, false);
        let mut sin = Vec::new();
        z.vertices_survival(0.0, 1.0, &mut sin);
        // 6 caras x 6 vertices por caja, cabeza + cuerpo + dos brazos.
        assert_eq!(con.len() - sin.len(), 4 * 36);
    }
}
