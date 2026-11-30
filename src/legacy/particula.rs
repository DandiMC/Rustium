// Particle / ParticleEngine de la familia B (rd-160052 .. rd-161348).
//
// Al romper un bloque el original suelta 4x4x4 = 64 particulas con la textura
// del tile, con fisica propia (gravedad 0.04, roce 0.98, 0.7 al tocar el suelo),
// y las dibuja como quads siempre de cara a la camara.

use super::level::Nivel;
use crate::render::Vertex;
use crate::world::BlockBox;

pub struct Particula {
    pub xo: f32,
    pub yo: f32,
    pub zo: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    xd: f32,
    yd: f32,
    zd: f32,
    bb: BlockBox,
    on_ground: bool,
    pub tex: u32,
    uo: f32,
    vo: f32,
    age: i32,
    lifetime: i32,
    size: f32,
    pub borrada: bool,
    // 0.24/0.25: flechas como quads de tile completo con dano propio.
    full_tile: bool,
    // Alto del dibujo dentro del tile, en fraccion de tile. La flecha de
    // item/arrows.png solo ocupa 16x5 px de su tile en el atlas.
    sprite_alto: f32,
    // Medio ancho y medio alto del quad, en unidades de bloque y para size 1.
    medio: [f32; 2],
    pub dano: i32,
    pub de_jugador: bool,
    pub es_flecha: bool,
    /// Identidad del mob que la disparo (Arrow.owner); None = el jugador.
    pub dueno: Option<u32>,
    /// Arrow.hasHit: la flecha se quedo clavada y ya no se mueve.
    pub clavada: bool,
    clavada_t: i32,
    gravedad: f32,
}

impl Particula {
    pub fn new(x: f32, y: f32, z: f32, xa: f32, ya: f32, za: f32, tex: u32) -> Self {
        let mut p = Particula {
            xo: 0.0, yo: 0.0, zo: 0.0,
            x: 0.0, y: 0.0, z: 0.0,
            xd: 0.0, yd: 0.0, zd: 0.0,
            bb: BlockBox { x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0, z0: 0.0, z1: 0.0 },
            on_ground: false,
            tex,
            uo: 0.0, vo: 0.0,
            age: 0,
            lifetime: 0,
            size: 1.0,
            borrada: false,
            full_tile: false,
            sprite_alto: 1.0,
            medio: [0.1, 0.1],
            dano: 0,
            de_jugador: false,
            es_flecha: false,
            dueno: None,
            clavada: false,
            clavada_t: 0,
            gravedad: 0.04,
        };
        // setSize(0.2, 0.2) + heightOffset = bbHeight/2 + setPos
        p.set_pos(x, y, z);
        let (r1, r2, r3) = (randf(), randf(), randf());
        p.xd = xa + (r1 * 2.0 - 1.0) * 0.4;
        p.yd = ya + (r2 * 2.0 - 1.0) * 0.4;
        p.zd = za + (r3 * 2.0 - 1.0) * 0.4;
        let speed = (randf() + randf() + 1.0) * 0.15;
        let dd = (p.xd * p.xd + p.yd * p.yd + p.zd * p.zd).sqrt();
        p.xd = p.xd / dd * speed * 0.4;
        p.yd = p.yd / dd * speed * 0.4 + 0.1;
        p.zd = p.zd / dd * speed * 0.4;
        p.uo = randf() * 3.0;
        p.vo = randf() * 3.0;
        p.size = randf() * 0.5 + 0.5;
        p.lifetime = (4.0 / (randf() * 0.9 + 0.1)) as i32;
        p
    }

    /// Tile.a(Level,x,y,z,face,ParticleEngine) de 0.25: el polvo que suelta
    /// cada tick de picado. El jar crea Particle(level,x,y,z,0,0,0,tile) con
    /// setPower(0.2f) y scale(0.6f), o sea velocidad casi nula y quad chico.
    pub fn nueva_grieta(x: f32, y: f32, z: f32, tex: u32) -> Self {
        let mut p = Particula::new(x, y, z, 0.0, 0.0, 0.0, tex);
        // Particle.setPower(0.2): xd*=f, zd*=f y la vertical pasa por el 0.1
        // de empuje del constructor (aqui la vertical es la z).
        p.xd *= 0.2;
        p.yd *= 0.2;
        p.zd = (p.zd - 0.1) * 0.2 + 0.1;
        // Particle.scale(0.6): setSize(0.12, 0.12) y size *= 0.6.
        p.size *= 0.6;
        let w = 0.06f32;
        p.bb = BlockBox {
            x0: p.x - w, x1: p.x + w,
            y0: p.y - w, y1: p.y + w,
            z0: p.z - w, z1: p.z + w,
        };
        p
    }

    /// Flecha de 0.24/0.25: viaja recta, cae poco y hace 3 de dano. El dibujo
    /// sale de `item/arrows.png` del jar (tile 90 el del jugador, 91 el del
    /// esqueleto); en el original la silueta ocupa 16x5 px, que con su
    /// glScalef(0.05625) son 0.9 x 0.28125 bloques.
    pub fn nueva_flecha(
        x: f32,
        y: f32,
        z: f32,
        xd: f32,
        yd: f32,
        zd: f32,
        de_jugador: bool,
        dueno: Option<u32>,
        velocidad: f32,
        dano: i32,
    ) -> Self {
        // 90 = flecha normal; 91 = flecha morada de los esqueletos en 0.25.
        // Son tiles que el jar deja de relleno, para no pisar ningun pixel de
        // terrain.png que el original si tenga (87/88 incluidos).
        let tex = if de_jugador { 90 } else { 91 };
        let mut p = Particula::new(x, y, z, 0.0, 0.0, 0.0, tex);
        p.xd = xd;
        p.yd = yd;
        p.zd = zd;
        // Arrow()::gravity = 1/velocidad y el tick resta 0.02*gravity.
        p.gravedad = 0.02 / velocidad.max(0.01);
        p.full_tile = true;
        p.es_flecha = true;
        // Arrow.java: 3 de daño para los esqueletos y 7 en las del jugador.
        p.dano = dano;
        p.de_jugador = de_jugador;
        p.dueno = dueno;
        // Arrow no tiene caducidad por edad; solo el tiempo clavada.
        p.lifetime = i32::MAX;
        p.size = 1.0;
        p.sprite_alto = 5.0 / 16.0;
        p.medio = [4.5, 1.40625];
        p.uo = 0.0;
        p.vo = 0.0;
        p
    }

    fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
        let (w, h) = (0.1f32, 0.1f32);
        self.bb = BlockBox {
            x0: x - w, x1: x + w,
            y0: y - w, y1: y + w,
            z0: z - h, z1: z + h,
        };
    }

    /// Arrow::time del jar (ticks de vuelo).
    pub fn tiempo(&self) -> i32 {
        self.age
    }

    pub fn tick(&mut self, nivel: &Nivel) {
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        // `this.age++ >= lifetime` del original: compara antes de incrementar,
        // asi que la particula vive exactamente `lifetime` ticks.
        if self.age >= self.lifetime {
            self.borrada = true;
        }
        self.age += 1;
        if self.es_flecha && self.clavada {
            // Arrow.tick con hasHit: la del esqueleto desaparece a los 20
            // ticks y la del jugador aguanta 300 (luego 1% por tick).
            self.clavada_t += 1;
            if self.de_jugador {
                if self.clavada_t >= 300 && randf() < 0.01 {
                    self.borrada = true;
                }
            } else if self.clavada_t >= 20 {
                self.borrada = true;
            }
            return;
        }
        if self.es_flecha {
            // Arrow: roce 0.998 en los tres ejes antes de la gravedad.
            self.xd *= 0.998;
            self.yd *= 0.998;
            self.zd *= 0.998;
        }
        self.zd -= self.gravedad;
        let (xa, ya, za) = (self.xd, self.yd, self.zd);
        // Entity.move con la caja de 0.2x0.2
        let area = self.bb.expanded(xa, ya, za);
        let cubes = nivel.cubes(&area);
        let mut bb = self.bb;

        let mut dz = za;
        for c in &cubes { dz = c.clip_z(&bb, dz); }
        bb.move_by(0.0, 0.0, dz);

        let mut dx = xa;
        for c in &cubes { dx = c.clip_x(&bb, dx); }
        bb.move_by(dx, 0.0, 0.0);

        let mut dy = ya;
        for c in &cubes { dy = c.clip_y(&bb, dy); }
        bb.move_by(0.0, dy, 0.0);

        self.on_ground = za != dz && za < 0.0;
        if self.es_flecha && (xa != dx || ya != dy || za != dz) {
            // Arrow: al chocar se clava (hasHit) y deja de moverse.
            self.clavada = true;
            self.xd = 0.0;
            self.yd = 0.0;
            self.zd = 0.0;
        }
        if xa != dx { self.xd = 0.0; }
        if za != dz { self.zd = 0.0; }
        if ya != dy { self.yd = 0.0; }

        self.bb = bb;
        self.x = (bb.x0 + bb.x1) / 2.0;
        self.y = (bb.y0 + bb.y1) / 2.0;
        self.z = bb.z0 + 0.1;
        if !self.es_flecha {
            self.xd *= 0.98;
            self.yd *= 0.98;
            self.zd *= 0.98;
            if self.on_ground {
                self.xd *= 0.7;
                self.yd *= 0.7;
            }
        }
    }

    // Quad de cara a la camara. `der` y `arr` son los ejes derecha/arriba de la
    // camara; se anade a la malla dinamica con la textura del tile (y el trozo
    // aleatorio de 1/4 de tile que usa el original).
    pub fn vertices(&self, a: f32, der: [f32; 3], arr: [f32; 3], verts: &mut Vec<Vertex>, idx: &mut Vec<u32>) {
        let u0 = ((self.tex % 16) as f32 + if self.full_tile { 0.0 } else { self.uo / 4.0 }) / 16.0;
        let u1 = u0 + if self.full_tile { 0.0625 } else { 0.015609375 };
        let v0 = ((self.tex / 16) as f32 + if self.full_tile { 0.0 } else { self.vo / 4.0 }) / 16.0;
        let v1 = v0 + if self.full_tile { 0.0625 * self.sprite_alto } else { 0.015609375 };
        // La flecha se estira en la direccion de vuelo (el original dibuja un
        // palo largo y fino; aqui el quad es una placa de 0.9 x 0.281 bloques).
        let (der, arr) = if self.es_flecha {
            ejes_flecha(self, der, arr)
        } else {
            (der, arr)
        };
        let r = 0.1 * self.size * self.medio[0];
        let ra = 0.1 * self.size * self.medio[1];
        let cx = self.xo + (self.x - self.xo) * a;
        let cy = self.yo + (self.y - self.yo) * a;
        let cz = self.zo + (self.z - self.zo) * a;
        let base = verts.len() as u32;
        // [-der-arr], [-der+arr], [+der+arr], [+der-arr]
        let signs = [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)];
        // Orden de vertices de Particle.render: (-r,-r) es el vertice de u1/v0,
        // no el de u0/v1; con el orden anterior la textura salia girada 180.
        let uvs = [[u1, v0], [u1, v1], [u0, v1], [u0, v0]];
        for (i, (sd, sa)) in signs.iter().enumerate() {
            verts.push(Vertex {
                pos: [
                    cx + der[0] * r * sd + arr[0] * ra * sa,
                    cz + der[1] * r * sd + arr[1] * ra * sa,
                    cy + der[2] * r * sd + arr[2] * ra * sa,
                ],
                uv: uvs[i],
                shade: 0.8,
            });
        }
        // De doble cara: el original nunca activa GL_CULL_FACE, asi que el quad
        // se ve desde los dos lados igual que en el juego de verdad.
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

/// Ejes del quad de una flecha: el largo sigue la velocidad y el corto queda
/// perpendicular a ella en el plano de la camara. Asi la flecha apunta a donde
/// vuela en vez de salir siempre horizontal.
fn ejes_flecha(p: &Particula, der: [f32; 3], arr: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let v = [p.xd, p.zd, p.yd];
    let largo = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if largo < 1e-4 {
        return (der, arr);
    }
    let d = [v[0] / largo, v[1] / largo, v[2] / largo];
    let punto = arr[0] * d[0] + arr[1] * d[1] + arr[2] * d[2];
    let mut c = [
        arr[0] - d[0] * punto,
        arr[1] - d[1] * punto,
        arr[2] - d[2] * punto,
    ];
    let n = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    if n < 1e-4 {
        return (d, der);
    }
    c = [c[0] / n, c[1] / n, c[2] / n];
    (d, c)
}

// Random uniforme en [0,1) para las particulas (Math.random del original).
fn randf() -> f32 {
    crate::entity::randf()
}

// Tabla de 4x4x4 = 64 particulas, como Tile.destroy.
pub fn destruir(nivel_id_tex: u32, x: i32, y: i32, z: i32, out: &mut Vec<Particula>) {
    const SD: i32 = 4;
    for xx in 0..SD {
        for yy in 0..SD {
            for zz in 0..SD {
                let xp = x as f32 + (xx as f32 + 0.5) / SD as f32;
                let yp = y as f32 + (yy as f32 + 0.5) / SD as f32;
                let zp = z as f32 + (zz as f32 + 0.5) / SD as f32;
                out.push(Particula::new(
                    xp, yp, zp,
                    xp - x as f32 - 0.5,
                    yp - y as f32 - 0.5,
                    zp - z as f32 - 0.5,
                    nivel_id_tex,
                ));
            }
        }
    }
}
