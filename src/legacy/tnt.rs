// PrimedTnt de 0.27 SURVIVAL TEST (item/PrimedTnt.class).
//
// Cubo de 0.98 (heightOffset 0.49) con la textura de TNT, vida de 40 ticks,
// gravedad 0.04, roce 0.98 y rebote -0.5 en el suelo. Al agotarse la mecha
// explota con radio 4 (Level.explode) y suelta 100 particulas de terreno con
// la textura de TNT. El jar parpadea con alfa 0,4/0,6/0,9; el pipeline de
// particulas no lleva alfa por vertice, asi que aqui se dibuja opaco.

use super::level::Nivel;
use super::tiles;
use crate::render::Vertex;
use crate::world::BlockBox;

/// setSize(0.98, 0.98): medio lado y heightOffset.
const MEDIO: f32 = 0.49;
/// PrimedTnt.life.
pub const MECHA: i32 = 40;

pub struct Tnt {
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
    /// Ticks que le quedan de mecha; <= 0 explota.
    pub life: i32,
    pub borrado: bool,
}

impl Tnt {
    /// `new PrimedTnt(level, x, y, z)`: velocidad aleatoria de 0.02 en el
    /// plano horizontal y 0.2 hacia arriba. El jar calcula el angulo en
    /// radianes y lo pasa a `sin` como si fueran grados; se conserva.
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        let mut t = Tnt {
            xo: 0.0,
            yo: 0.0,
            zo: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            xd: 0.0,
            yd: 0.0,
            zd: 0.0,
            bb: BlockBox {
                x0: 0.0,
                x1: 0.0,
                y0: 0.0,
                y1: 0.0,
                z0: 0.0,
                z1: 0.0,
            },
            on_ground: false,
            life: MECHA,
            borrado: false,
        };
        t.set_pos(x, y, z);
        let f4 = crate::entity::randf() * std::f32::consts::TAU;
        t.xd = -(f4 * std::f32::consts::PI / 180.0).sin() * 0.02;
        t.yd = 0.2;
        t.zd = -(f4 * std::f32::consts::PI / 180.0).cos() * 0.02;
        t
    }

    fn set_pos(&mut self, x: f32, y: f32, z: f32) {
        self.x = x;
        self.y = y;
        self.z = z;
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
        // Entity.setPos deja z en el centro de la caja.
        self.z = self.bb.z0 + MEDIO;
    }

    /// PrimedTnt.tick. Devuelve true cuando la mecha llega a cero.
    pub fn tick(&mut self, nivel: &Nivel) -> bool {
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
        self.life -= 1;
        if self.life <= 0 {
            self.borrado = true;
            return true;
        }
        false
    }

    fn mover(&mut self, nivel: &Nivel) {
        let (xa, ya, za) = (self.xd, self.yd, self.zd);
        let area = self.bb.expanded(xa, ya, za);
        let cubes = nivel.cubes(&area);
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

        self.on_ground = za != dz && za < 0.0;
        self.bb = bb;
        self.x = (bb.x0 + bb.x1) / 2.0;
        self.y = (bb.y0 + bb.y1) / 2.0;
        self.z = bb.z0 + MEDIO;
    }

    /// Cubo de TNT del jar: `glTranslate(x-0.5, y-0.5, z-0.5)` y las seis
    /// caras de `Tile.render` con las texturas 8/9/10. En el motor la vertical
    /// es la z, asi que se escribe [x, z, y].
    pub fn vertices(&self, a: f32, out: &mut Vec<Vertex>) {
        let cx = self.xo + (self.x - self.xo) * a - 0.5;
        let cy = self.yo + (self.y - self.yo) * a - 0.5;
        let cz = self.zo + (self.z - self.zo) * a - 0.5;
        // Esquinas por cara en el orden de `Tile.render`, con la vertical en
        // el segundo hueco (aqui z) y el fondo en el tercero (aqui y).
        const CARAS: [[[f32; 3]; 4]; 6] = [
            // abajo
            [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
            // arriba
            [[1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]],
            // fondo
            [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
            // frente
            [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
            // x-
            [[0.0, 1.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            // x+
            [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]],
        ];
        let uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        for (cara, esquinas) in CARAS.iter().enumerate() {
            let tex = tiles::textura(tiles::TNT, cara);
            let u0 = (tex % 16) as f32 / 16.0;
            let v0 = (tex / 16) as f32 / 16.0;
            const DUV: f32 = 0.0624375;
            for (i, e) in esquinas.iter().enumerate() {
                out.push(Vertex {
                    pos: [cx + e[0], cz + e[1], cy + e[2]],
                    uv: [u0 + uvs[i][0] * DUV, v0 + uvs[i][1] * DUV],
                    shade: 1.0,
                });
            }
        }
    }
}
