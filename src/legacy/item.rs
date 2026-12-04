// Item de 0.24/0.25: el objeto suelto del jar (item/Item.java, item/b.java y
// item/TakeEntityAnim.java).
//
// Es un cubo de 4x4x4 texels (0.25 bloques) con la ventana de 8x8 px centrada
// del tile, girado 3 grados por tick, flotando con un seno y con un segundo
// pase aditivo de brillo. Caja de 0.25 con heightOffset 0.125, cae con
// gravedad 0.04, roce 0.98, rebota en el suelo y caduca a los 6000 ticks. Se
// recoge a un bloque del jugador y vuela hacia el durante 3 ticks.

use super::level::Nivel;
use super::tiles;
use crate::render::Vertex;
use crate::world::BlockBox;

/// setSize(0.25f, 0.25f): medio lado de la caja y heightOffset.
const MEDIO: f32 = 0.125;
/// Item.age >= 6000 -> remove().
const VIDA: i32 = 6000;

pub struct Item {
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
    /// Bloque/objeto que representa (Item.resource).
    pub recurso: u8,
    /// Tile del atlas del recurso (Tile.W).
    pub tex: u32,
    rot: f32,
    tick_count: i32,
    age: i32,
    pub borrado: bool,
    /// TakeEntityAnim: >= 0 mientras vuela al jugador (sus ticks).
    pub tomando: i32,
    xorg: f32,
    yorg: f32,
    zorg: f32,
}

impl Item {
    /// `new Item(level, x, y, z, recurso)`: velocidad aleatoria (yd = 0.2 hacia
    /// arriba), giro inicial al azar y 0.25 de lado.
    pub fn nuevo(x: f32, y: f32, z: f32, recurso: u8, tex: u32) -> Self {
        let mut it = Item {
            xo: 0.0, yo: 0.0, zo: 0.0,
            x: 0.0, y: 0.0, z: 0.0,
            xd: 0.0, yd: 0.0, zd: 0.0,
            bb: BlockBox { x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0, z0: 0.0, z1: 0.0 },
            on_ground: false,
            recurso,
            tex,
            rot: randf() * 360.0,
            tick_count: 0,
            age: 0,
            borrado: false,
            tomando: -1,
            xorg: 0.0, yorg: 0.0, zorg: 0.0,
        };
        it.set_pos(x, y, z);
        // xd/zd al azar en [-0.1, 0.1]; yd (vertical) 0.2 hacia arriba.
        it.xd = randf() * 0.2 - 0.1;
        it.yd = randf() * 0.2 - 0.1;
        it.zd = 0.2;
        it
    }

    fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
        // Sin esto, el primer frame de un item recien soltado se interpola
        // desde el origen del mundo (Entity.xo nace en 0 en el jar, pero alli
        // el item se tickea antes de dibujarse).
        self.xo = x;
        self.yo = y;
        self.zo = z;
        self.bb = BlockBox {
            x0: x - MEDIO,
            x1: x + MEDIO,
            y0: y - MEDIO,
            y1: y + MEDIO,
            z0: z - MEDIO,
            z1: z + MEDIO,
        };
    }

    /// Caja para la recogida (`findEntities` usa bb.grow(1, 0, 1) del jugador).
    pub fn caja(&self) -> &BlockBox {
        &self.bb
    }

    /// Item.tick del jar.
    pub fn tick(&mut self, nivel: &Nivel) {
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        self.zd -= 0.04;
        self.mover(nivel);
        self.xd *= 0.98;
        self.yd *= 0.98;
        self.zd *= 0.98;
        if self.on_ground {
            self.xd *= 0.7;
            self.yd *= 0.7;
            self.zd *= -0.5;
        }
        self.tick_count += 1;
        self.age += 1;
        if self.age >= VIDA {
            self.borrado = true;
        }
    }

    /// Entity.move con la caja de 0.25. Item no anula las velocidades al chocar
    /// (a diferencia de las particulas); solo el rebote del suelo las toca.
    fn mover(&mut self, nivel: &Nivel) {
        let (xa, ya, za) = (self.xd, self.yd, self.zd);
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
        // Entity.move: y = bb.y0 + heightOffset (heightOffset = bbHeight/2).
        self.z = bb.z0 + MEDIO;
    }

    /// Item.playerTouch: si el jugador lo acepta, se crea el TakeEntityAnim.
    pub fn tomar(&mut self) {
        if self.tomando < 0 {
            self.tomando = 0;
            self.xorg = self.x;
            self.yorg = self.y;
            self.zorg = self.z;
        }
    }

    /// TakeEntityAnim.tick: en 3 ticks el item va del sitio donde estaba al
    /// jugador (un bloque por debajo de sus ojos) con f2 = (t/3)^2.
    pub fn tick_tomar(&mut self, px: f32, py: f32, pz: f32) {
        self.tomando += 1;
        if self.tomando >= 3 {
            self.borrado = true;
        }
        let f = self.tomando as f32 / 3.0;
        let f2 = f * f;
        self.xo = self.x;
        self.yo = self.y;
        self.zo = self.z;
        self.x = self.xorg + (px - self.xorg) * f2;
        self.y = self.yorg + (py - self.yorg) * f2;
        self.z = self.zorg + (pz - 1.0 - self.zorg) * f2;
        self.set_pos(self.x, self.y, self.z);
    }

    /// Cubo de item/b.java. `brillo` pide el pase aditivo: la misma geometria
    /// con alfa (sen(f4/10)*0.5+0.5)^4 * 0.4, que el pipeline suma al fondo.
    pub fn vertices(&self, a: f32, brillo: bool, verts: &mut Vec<Vertex>) {
        let tx = (self.tex % 16) as f32;
        let ty = (self.tex / 16) as f32;
        // g.java con f5 = f6 = 0.25: ventana de 8x8 px centrada en el tile.
        let u_s = (tx + 0.25) / 16.0;
        let u_l = (tx + 0.75) / 16.0;
        let v_s = (ty + 0.25) / 16.0;
        let v_l = (ty + 0.75) / 16.0;
        let f4 = self.rot + (self.tick_count as f32 + a) * 3.0;
        let rad = f4.to_radians();
        let (sn, cs) = rad.sin_cos();
        // Item.render: y + sen(f4/10)*0.1 + 0.1 (aqui la vertical es la z).
        let bob = (f4 / 10.0).sin() * 0.1 + 0.1;
        let cx = self.xo + (self.x - self.xo) * a;
        let cy = self.yo + (self.y - self.yo) * a;
        let cz = self.zo + (self.z - self.zo) * a + bob;
        let s = (f4 / 10.0).sin() * 0.5 + 0.5;
        let shade = if brillo { s * s * s * s * 0.4 } else { 1.0 };
        // Flores, setas y arbusto: el jar dibuja sus dos planos cruzados tambien
        // como objeto suelto (Tile.render de la clase l). El cubo de 8x8 px
        // recortaba la flor y la dejaba pequena y descentrada.
        if tiles::es_planta(self.recurso) || self.recurso == tiles::ARBUSTO {
            let u0 = (self.tex % 16) as f32 / 16.0;
            let v0 = (self.tex / 16) as f32 / 16.0;
            const DUV: f32 = 0.0624375;
            // Lado del Item: 0.25 bloques, como el cubo de b.java. La cruz se
            // centra en su vertical: antes iba de 0 a 0.25 y flotaba 0.125.
            for r in 0..2usize {
                let ang = r as f32 * std::f32::consts::PI / 2.0 + std::f32::consts::FRAC_PI_4;
                let xa = ang.sin() * MEDIO;
                let ya = ang.cos() * MEDIO;
                let q = [
                    ([-xa, MEDIO, -ya], [u0 + DUV, v0]),
                    ([xa, MEDIO, ya], [u0, v0]),
                    ([xa, -MEDIO, ya], [u0, v0 + DUV]),
                    ([-xa, -MEDIO, -ya], [u0 + DUV, v0 + DUV]),
                ];
                let mut p = [[0.0f32; 3]; 4];
                let mut uv = [[0.0f32; 2]; 4];
                for (i, (m, t)) in q.iter().enumerate() {
                    let mx = m[0] * cs + m[2] * sn;
                    let my = -m[0] * sn + m[2] * cs;
                    p[i] = [cx + mx, cz + m[1], cy + my];
                    uv[i] = *t;
                }
                for i in [0usize, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0] {
                    verts.push(Vertex {
                        pos: p[i],
                        uv: uv[i],
                        shade,
                    });
                }
            }
            return;
        }
        // Las seis caras de b.java, en texels del modelo (-2..2).
        const CARAS: [[[f32; 3]; 4]; 6] = [
            [[2.0, -2.0, 2.0], [2.0, -2.0, -2.0], [2.0, 2.0, -2.0], [2.0, 2.0, 2.0]],
            [[-2.0, -2.0, -2.0], [-2.0, -2.0, 2.0], [-2.0, 2.0, 2.0], [-2.0, 2.0, -2.0]],
            [[2.0, -2.0, 2.0], [-2.0, -2.0, 2.0], [-2.0, -2.0, -2.0], [2.0, -2.0, -2.0]],
            [[2.0, 2.0, -2.0], [-2.0, 2.0, -2.0], [-2.0, 2.0, 2.0], [2.0, 2.0, 2.0]],
            [[2.0, -2.0, -2.0], [-2.0, -2.0, -2.0], [-2.0, 2.0, -2.0], [2.0, 2.0, -2.0]],
            [[-2.0, -2.0, 2.0], [2.0, -2.0, 2.0], [2.0, 2.0, 2.0], [-2.0, 2.0, 2.0]],
        ];
        // g.java: vertice 0 -> (u menor, v mayor), 1 -> (u mayor, v mayor),
        // 2 -> (u mayor, v menor), 3 -> (u menor, v menor).
        let uvs = [[u_s, v_l], [u_l, v_l], [u_l, v_s], [u_s, v_s]];
        for cara in &CARAS {
            for (i, m) in cara.iter().enumerate() {
                // glRotatef(f4, 0, 1, 0): gira el plano horizontal del modelo.
                let mx = m[0] * cs + m[2] * sn;
                let mz = -m[0] * sn + m[2] * cs;
                verts.push(Vertex {
                    // Coordinates de render [x, z, y]: en el jar la vertical es y.
                    pos: [
                        cx + mx * 0.0625,
                        cz + m[1] * 0.0625,
                        cy + mz * 0.0625,
                    ],
                    uv: uvs[i],
                    shade,
                });
            }
        }
    }
}

fn randf() -> f32 {
    crate::entity::randf()
}
