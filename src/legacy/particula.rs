// Particle / ParticleEngine de la familia B (rd-160052 .. rd-161348).
//
// Al romper un bloque el original suelta 4x4x4 = 64 particulas con la textura
// del tile, con fisica propia (gravedad 0.04, roce 0.98, 0.7 al tocar el suelo),
// y las dibuja como quads siempre de cara a la camara.

use super::level::Nivel;
use crate::render::Vertex;
use crate::world::BlockBox;

/// Que tick y que atlas usa la particula. Las normales y el polvo de terreno
/// salen de `terrain.png`; el humo y las gotas de lluvia de 0.27 salen de
/// `particles.png`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Normal,
    Terreno,
    Humo,
    Agua,
}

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
    /// Color del quad. RubyDung dibuja las particulas a 0.8 y 0.24/0.25 a
    /// 0.6 * getBrightness; el polvo de picado usa el brillo de su build.
    brillo: f32,
    clase: Clase,
    /// 0 = terrain.png, 1 = particles.png.
    capa: u8,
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
    /// Direccion de vuelo en el impacto. Al clavarse la velocidad se pone a
    /// cero y el render necesita el eje original para orientar el quad.
    dir_clavada: [f32; 3],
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
            brillo: 0.8,
            clase: Clase::Normal,
            capa: 0,
            borrada: false,
            full_tile: false,
            sprite_alto: 1.0,
            medio: [1.0, 1.0],
            dano: 0,
            de_jugador: false,
            es_flecha: false,
            dueno: None,
            clavada: false,
            dir_clavada: [0.0, 0.0, -1.0],
            clavada_t: 0,
            gravedad: 0.04,
        };
        // setSize(0.2, 0.2) + heightOffset = bbHeight/2 + setPos
        p.set_pos(x, y, z);
        // La posicion anterior nace igual que la actual: antes xo/yo/zo
        // quedaban en (0,0,0) y el primer barrido de una flecha recorria todo
        // el mundo desde el origen hasta el esqueleto (matando la flecha en
        // el sitio si la caja del jugador caia dentro).
        p.xo = x;
        p.yo = y;
        p.zo = z;
        let (r1, r2, r3) = (randf(), randf(), randf());
        p.xd = xa + (r1 * 2.0 - 1.0) * 0.4;
        p.yd = ya + (r2 * 2.0 - 1.0) * 0.4;
        p.zd = za + (r3 * 2.0 - 1.0) * 0.4;
        let speed = (randf() + randf() + 1.0) * 0.15;
        let dd = (p.xd * p.xd + p.yd * p.yd + p.zd * p.zd).sqrt();
        // `this.yd = ... + 0.1` del jar: el empuje vertical va en el eje de
        // altura, que en el port es la z (en tick la gravedad tambien resta en
        // zd). Antes se sumaba a yd, que aqui es el fondo.
        p.xd = p.xd / dd * speed * 0.4;
        p.yd = p.yd / dd * speed * 0.4;
        p.zd = p.zd / dd * speed * 0.4 + 0.1;
        p.uo = randf() * 3.0;
        p.vo = randf() * 3.0;
        p.size = randf() * 0.5 + 0.5;
        p.lifetime = (4.0 / (randf() * 0.9 + 0.1)) as i32;
        p
    }

    /// SmokeParticle de 0.27: sale del constructor normal con la velocidad
    /// multiplicada por 0,1, color gris aleatorio (0..0,3) y vida 8/(0,2..1).
    /// Cada tick cambia de tile en `particles.png` (7,6,...,0), sube 0,004 y
    /// conserva el roce 0,96; no usa la gravedad normal.
    pub fn nueva_humo(x: f32, y: f32, z: f32) -> Self {
        let mut p = Particula::new(x, y, z, 0.0, 0.0, 0.0, 0);
        p.clase = Clase::Humo;
        p.capa = 1;
        p.xd *= 0.1;
        p.yd *= 0.1;
        p.zd *= 0.1;
        let c = randf() * 0.3;
        p.brillo = c;
        p.tex = 0;
        p.lifetime = (8.0 / (randf() * 0.8 + 0.2)) as i32;
        p
    }

    /// WaterDropParticle de 0.27: gotita de `particles.png` tile 16, caja de
    /// 0,01 (el dibujo conserva el size aleatorio del constructor), blanca y
    /// con gravedad propia de 0,06 por tick.
    pub fn nueva_agua(x: f32, y: f32, z: f32) -> Self {
        let mut p = Particula::new(x, y, z, 0.0, 0.0, 0.0, 16);
        p.clase = Clase::Agua;
        p.capa = 1;
        p.xd *= 0.3;
        p.yd *= 0.3;
        p.zd = randf() * 0.2 + 0.1;
        p.brillo = 1.0;
        p.lifetime = (8.0 / (randf() * 0.8 + 0.2)) as i32;
        p.set_caja(0.005);
        p
    }

    /// TerrainParticle de 0.27: mismo quad que el polvo, pero con el color 0,6
    /// del jar y la gravedad del tile (`Tile.am`). La TNT tiene `am = 0` porque
    /// su constructor no llama a `a(SoundType,...)`.
    pub fn nueva_terreno(
        x: f32,
        y: f32,
        z: f32,
        xa: f32,
        ya: f32,
        za: f32,
        tex: u32,
        gravedad: f32,
    ) -> Self {
        let mut p = Particula::new(x, y, z, xa, ya, za, tex);
        p.clase = Clase::Terreno;
        p.brillo = 0.6;
        p.gravedad = gravedad;
        p
    }

    pub fn usa_particulas(&self) -> bool {
        self.capa == 1
    }

    /// setSize del jar: solo cambia la caja de colisión, no el size del dibujo.
    fn set_caja(&mut self, radio: f32) {
        self.bb = BlockBox {
            x0: self.x - radio,
            x1: self.x + radio,
            y0: self.y - radio,
            y1: self.y + radio,
            z0: self.z - radio,
            z1: self.z + radio,
        };
    }

    /// Entity.move con la caja actual; devuelve qué ejes chocaron.
    fn mover(&mut self, nivel: &Nivel, xa: f32, ya: f32, za: f32) -> (bool, bool, bool) {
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
        self.bb = bb;
        self.x = (bb.x0 + bb.x1) / 2.0;
        self.y = (bb.y0 + bb.y1) / 2.0;
        self.z = (bb.z0 + bb.z1) / 2.0;
        (xa != dx, ya != dy, za != dz)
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
        // Particle.scale(0.6): setSize(0.12, 0.12) y size *= 0.6. La caja de
        // colision no se toca: el jar no vuelve a llamar a setPos tras scale(),
        // asi que sigue siendo la de 0.2 del constructor y solo cambia el dibujo.
        p.size *= 0.6;
        // ParticleEngine.render de 0.25: glColor4f(0.6 * getBrightness).
        p.brillo = 0.6;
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
        // WaterDropParticle no usa `age`: descuenta `lifetime` despues de
        // mover, asi que no puede caer en el corte normal de Particle.
        if self.clase != Clase::Agua && self.age >= self.lifetime {
            self.borrada = true;
        }
        self.age += 1;
        if self.clase == Clase::Humo {
            // SmokeParticle.tick: sin gravedad, sube 0,004, roce 0,96 y el tile
            // va bajando de 7 a 0 conforme avanza la vida.
            let t = 7 - ((self.age << 3) / self.lifetime.max(1));
            self.tex = t.max(0) as u32;
            self.zd += 0.004;
            let (cx, cy, cz) = self.mover(nivel, self.xd, self.yd, self.zd);
            if cx { self.xd = 0.0; }
            if cy { self.yd = 0.0; }
            if cz { self.zd = 0.0; }
            self.xd *= 0.96;
            self.yd *= 0.96;
            self.zd *= 0.96;
            if self.on_ground {
                self.xd *= 0.7;
                self.yd *= 0.7;
            }
            return;
        }
        if self.clase == Clase::Agua {
            // WaterDropParticle.tick: cae 0,06, roce 0,98 y se borra al azar al
            // tocar el suelo; la vida se descuenta después de mover.
            self.zd -= 0.06;
            let (cx, cy, cz) = self.mover(nivel, self.xd, self.yd, self.zd);
            if cx { self.xd = 0.0; }
            if cy { self.yd = 0.0; }
            if cz { self.zd = 0.0; }
            self.xd *= 0.98;
            self.yd *= 0.98;
            self.zd *= 0.98;
            if self.lifetime <= 0 {
                self.borrada = true;
            } else {
                self.lifetime -= 1;
            }
            if self.on_ground {
                if randf() < 0.5 {
                    self.borrada = true;
                }
                self.xd *= 0.7;
                self.yd *= 0.7;
            }
            return;
        }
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
        let (cx, cy, cz) = self.mover(nivel, xa, ya, za);
        if self.es_flecha && (cx || cy || cz) {
            // Arrow: al chocar se clava (hasHit) y deja de moverse. La
            // direccion del vuelo se guarda antes de anular la velocidad: el
            // render la usa para que la flecha clavada apunte a donde iba.
            self.clavada = true;
            self.dir_clavada = [xa, ya, za];
            self.xd = 0.0;
            self.yd = 0.0;
            self.zd = 0.0;
        }
        if cx { self.xd = 0.0; }
        if cz { self.zd = 0.0; }
        if cy { self.yd = 0.0; }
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
        // particles.png usa el mismo atlas de 16x16 tiles, pero cada sprite
        // ocupa el tile entero (humo 0..7, gota 16); terrain.png sigue usando
        // el trozo de 1/4 de tile del polvo y la flecha.
        let (u0, u1, v0, v1) = if self.capa == 1 {
            let u = (self.tex % 16) as f32 / 16.0;
            let v = (self.tex / 16) as f32 / 16.0;
            (u, u + 0.0624375, v, v + 0.0624375)
        } else {
            let u0 = ((self.tex % 16) as f32 + if self.full_tile { 0.0 } else { self.uo / 4.0 }) / 16.0;
            let u1 = u0 + if self.full_tile { 0.0625 } else { 0.015609375 };
            let v0 = ((self.tex / 16) as f32 + if self.full_tile { 0.0 } else { self.vo / 4.0 }) / 16.0;
            let v1 = v0 + if self.full_tile { 0.0625 * self.sprite_alto } else { 0.015609375 };
            (u0, u1, v0, v1)
        };
        // La flecha es un modelo de seis quads girado en el espacio, no un
        // cartel: se dibuja aparte con su propia geometria.
        if self.es_flecha {
            self.vertices_flecha(a, verts, idx);
            return;
        }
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
                shade: self.brillo,
            });
        }
        // De doble cara: el original nunca activa GL_CULL_FACE, asi que el quad
        // se ve desde los dos lados igual que en el juego de verdad.
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }

    /// Arrow.render del jar: seis quads en vez de un cartel. Cuatro planos de
    /// 0,9 x 0,225 girados 45 + 90k alrededor del eje (cada uno lleva la
    /// silueta entera de item/arrows.png) y un cuadrado de 0,225 en la cola
    /// con el trozo del asta. Escala 0,05625 y el centro baja 0,125
    /// (heightOffset/2 = 0,25/2).
    fn vertices_flecha(&self, a: f32, verts: &mut Vec<Vertex>, idx: &mut Vec<u32>) {
        const S: f32 = 0.05625;
        let cx = self.xo + (self.x - self.xo) * a;
        let cy = self.yo + (self.y - self.yo) * a;
        // Arrow.render del jar: glTranslatef(x, y - heightOffset/2, z).
        // heightOffset = 0.25, asi que el dibujo baja 0.125 desde el centro
        // de la entidad. El spawn del esqueleto ya pone ese centro sobre el
        // suelo (juego.rs).
        let cz = self.zo + (self.z - self.zo) * a - 0.125;
        // Eje en ejes del port: x, fondo (y) y alto (z). Clavada, la velocidad
        // ya es cero: se usa la direccion que traia al chocar.
        let mut d = if self.clavada && self.es_flecha {
            self.dir_clavada
        } else {
            [self.xd, self.yd, self.zd]
        };
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if l < 1e-4 {
            d = [0.0, 0.0, -1.0];
        } else {
            d = [d[0] / l, d[1] / l, d[2] / l];
        }
        // Base perpendicular estable; si la flecha vuela casi vertical se usa
        // el eje de fondo para que el producto vectorial no se anule.
        let arriba = if d[2].abs() > 0.99 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut u = [
            arriba[1] * d[2] - arriba[2] * d[1],
            arriba[2] * d[0] - arriba[0] * d[2],
            arriba[0] * d[1] - arriba[1] * d[0],
        ];
        let n = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-4);
        u = [u[0] / n, u[1] / n, u[2] / n];
        let w = [
            d[1] * u[2] - d[2] * u[1],
            d[2] * u[0] - d[0] * u[2],
            d[0] * u[1] - d[1] * u[0],
        ];
        let tu = (self.tex % 16) as f32 / 16.0;
        let tv = (self.tex / 16) as f32 / 16.0;
        let (u1, v5, v10) = (
            tu + 1.0 / 16.0,
            tv + 5.0 / 256.0,
            tv + 10.0 / 256.0,
        );
        let u5 = tu + 5.0 / 256.0;
        // Vertex.pos va en orden (x, alto, fondo): d[1] es la profundidad y
        // d[2] la altura, asi que la salida cruza esos dos ejes como el resto
        // de las particulas.
        let punto = |fwd: f32, p1: [f32; 3], p2: [f32; 3], a1: f32, a2: f32| -> [f32; 3] {
            [
                cx + d[0] * fwd * S + p1[0] * a1 * S + p2[0] * a2 * S,
                cz + d[2] * fwd * S + p1[2] * a1 * S + p2[2] * a2 * S,
                cy + d[1] * fwd * S + p1[1] * a1 * S + p2[1] * a2 * S,
            ]
        };
        let mut quad = |esquinas: [[f32; 3]; 4], uvs: [[f32; 2]; 4]| {
            let base = verts.len() as u32;
            for i in 0..4 {
                verts.push(Vertex {
                    pos: esquinas[i],
                    uv: uvs[i],
                    shade: self.brillo,
                });
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        };
        // Los cuatro planos largos. El jar arranca con un giro de 45 grados
        // sobre el eje y repite cada 90.
        for k in 0..4 {
            let ang = std::f32::consts::FRAC_PI_4 + k as f32 * std::f32::consts::FRAC_PI_2;
            let (sa, ca) = ang.sin_cos();
            let p = [
                u[0] * ca + w[0] * sa,
                u[1] * ca + w[1] * sa,
                u[2] * ca + w[2] * sa,
            ];
            quad(
                [
                    punto(-8.0, p, w, -2.0, 0.0),
                    punto(8.0, p, w, -2.0, 0.0),
                    punto(8.0, p, w, 2.0, 0.0),
                    punto(-8.0, p, w, 2.0, 0.0),
                ],
                [[tu, tv], [u1, tv], [u1, v5], [tu, v5]],
            );
        }
        // Cuadrado de la cola (x=-7 del jar) girado 45 grados sobre el eje.
        let (sa, ca) = std::f32::consts::FRAC_PI_4.sin_cos();
        let p = [
            u[0] * ca + w[0] * sa,
            u[1] * ca + w[1] * sa,
            u[2] * ca + w[2] * sa,
        ];
        let q = [
            d[1] * p[2] - d[2] * p[1],
            d[2] * p[0] - d[0] * p[2],
            d[0] * p[1] - d[1] * p[0],
        ];
        quad(
            [
                punto(-7.0, p, q, -2.0, -2.0),
                punto(-7.0, p, q, -2.0, 2.0),
                punto(-7.0, p, q, 2.0, 2.0),
                punto(-7.0, p, q, 2.0, -2.0),
            ],
            [[tu, v5], [u5, v5], [u5, v10], [tu, v10]],
        );
    }
}


// Random uniforme en [0,1) para las particulas (Math.random del original).
fn randf() -> f32 {
    crate::entity::randf()
}

/// Punto donde Tile.a(Level,x,y,z,cara,ParticleEngine) crea el polvo de picado.
/// `r` son tres aleatorios en [0,1) y la normal viene en ejes del port
/// (x, fondo, alto). El jar recorre las caras en el orden y- (0), y+ (1),
/// z- (2), z+ (3), x- (4), x+ (5); aqui la y del jar es la altura, o sea la z
/// del port, y su z es el fondo, o sea la y del port.
pub fn polvo_en_cara(bx: i32, by: i32, bz: i32, n: (i32, i32, i32), r: [f32; 3]) -> [f32; 3] {
    let d = 0.1f32;
    let azar = 1.0 - d * 2.0;
    let mut p = [
        bx as f32 + r[0] * azar + d,
        by as f32 + r[1] * azar + d,
        bz as f32 + r[2] * azar + d,
    ];
    match n {
        (-1, 0, 0) => p[0] = bx as f32 - d,
        (1, 0, 0) => p[0] = bx as f32 + 1.0 + d,
        (0, -1, 0) => p[1] = by as f32 - d,
        (0, 1, 0) => p[1] = by as f32 + 1.0 + d,
        (0, 0, -1) => p[2] = bz as f32 - d,
        (0, 0, 1) => p[2] = bz as f32 + 1.0 + d,
        _ => {}
    }
    p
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_empuje_vertical_del_constructor_va_en_el_alto() {
        // Particle.<init>: `yd = ... + 0.1` con la y vertical del jar. En el
        // port la vertical es z, asi que el fondo (yd) ha de quedar centrado.
        let mut alto = 0.0;
        let mut fondo = 0.0;
        for _ in 0..400 {
            let p = Particula::new(8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 3);
            alto += p.zd;
            fondo += p.yd;
        }
        assert!(alto / 400.0 > 0.09, "la vertical media fue {}", alto / 400.0);
        assert!((fondo / 400.0).abs() < 0.02, "el fondo medio fue {}", fondo / 400.0);
    }

    #[test]
    fn el_polvo_del_jar_sube_poco_y_sale_chico() {
        // setPower(0.2): la vertical se queda pegada al 0.1 del constructor y
        // scale(0.6) deja el quad en 0.06-0.12 bloques de lado.
        for _ in 0..400 {
            let p = Particula::nueva_grieta(8.0, 8.0, 8.0, 3);
            assert!(p.zd > 0.06 && p.zd < 0.15, "zd {}", p.zd);
            assert!(p.yd.abs() < 0.04, "yd {}", p.yd);
            assert!(p.xd.abs() < 0.04, "xd {}", p.xd);
            let radio = 0.1 * p.size;
            assert!(radio > 0.029 && radio < 0.061, "radio {}", radio);
        }
    }

    #[test]
    fn las_particulas_normales_miden_lo_que_el_jar() {
        // Particle.render: r = 0.1 * size, con size en 0.5..1. El `medio` solo
        // es mayor en la flecha (4.5 x 1.40625).
        let p = Particula::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3);
        let mut verts = Vec::new();
        let mut idx = Vec::new();
        p.vertices(0.0, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], &mut verts, &mut idx);
        let ancho = (verts[2].pos[0] - verts[0].pos[0]).abs();
        let alto = (verts[1].pos[1] - verts[0].pos[1]).abs();
        assert!((ancho - 0.2 * p.size).abs() < 1e-5, "ancho {}", ancho);
        assert!((alto - 0.2 * p.size).abs() < 1e-5, "alto {}", alto);
    }

    #[test]
    fn el_polvo_nace_en_la_cara_apuntada() {
        // Las seis caras de Tile.a(...,cara,...) con la conversion de ejes del
        // port: 0 = abajo, 1 = arriba, 2 = fondo-, 3 = fondo+, 4 = x-, 5 = x+.
        let (bx, by, bz) = (10, 20, 30);
        let casos = [
            ((0, 0, -1), 2, bz as f32 - 0.1),
            ((0, 0, 1), 2, bz as f32 + 1.1),
            ((0, -1, 0), 1, by as f32 - 0.1),
            ((0, 1, 0), 1, by as f32 + 1.1),
            ((-1, 0, 0), 0, bx as f32 - 0.1),
            ((1, 0, 0), 0, bx as f32 + 1.1),
        ];
        for (normal, eje, esperado) in casos {
            for r in [[0.0, 0.0, 0.0], [0.5, 0.5, 0.5], [0.999, 0.999, 0.999]] {
                let p = polvo_en_cara(bx, by, bz, normal, r);
                assert!((p[eje] - esperado).abs() < 1e-5, "{:?} -> {:?}", normal, p);
                // En los otros dos ejes queda dentro del bloque (con el d=0.1).
                for (i, base) in [(0usize, bx as f32), (1, by as f32), (2, bz as f32)] {
                    if i != eje {
                        assert!(p[i] >= base + 0.1 - 1e-4 && p[i] <= base + 0.9 + 1e-4);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas_027 {
    use super::*;

    #[test]
    fn el_humo_y_la_gota_usan_particles_png() {
        let humo = Particula::nueva_humo(4.0, 5.0, 6.0);
        assert!(humo.usa_particulas());
        assert_eq!(humo.tex, 0);
        assert!(humo.brillo >= 0.0 && humo.brillo < 0.3);
        assert!(humo.lifetime >= 8 && humo.lifetime <= 40);
        // El constructor aleatorio puede dejarlo con una vertical negativa
        // pequena; el tick de SmokeParticle le suma 0,004 cada vez.
        assert!(humo.zd > -0.04, "zd {}", humo.zd);

        let gota = Particula::nueva_agua(4.0, 5.0, 6.0);
        assert!(gota.usa_particulas());
        assert_eq!(gota.tex, 16);
        assert!((gota.bb.x1 - gota.bb.x0 - 0.01).abs() < 1e-6);
        assert!(gota.zd >= 0.1);

        let terr = Particula::nueva_terreno(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 8, 0.0);
        assert!(!terr.usa_particulas());
        assert!((terr.brillo - 0.6).abs() < 1e-6);
        assert_eq!(terr.gravedad, 0.0);
    }
}
