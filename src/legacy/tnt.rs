// PrimedTnt de 0.27 SURVIVAL TEST (item/PrimedTnt.class).
//
// Cubo de 0.98 (heightOffset 0.49) con la textura de TNT, vida de 40 ticks,
// gravedad 0.04, roce 0.98 y rebote -0.5 en el suelo. Al agotarse la mecha
// explota con radio 4 (Level.explode) y suelta 100 particulas de terreno con
// la textura de TNT. El jar parpadea con alfa 0,4/0,6/0,9; el pipeline de
// particulas no lleva alfa por vertice, asi que aqui se dibuja opaco.
//
// El jar no empuja la TNT: PrimedTnt no sobrescribe Entity.isPushable()
// (devuelve false), BasicAI solo empuja entidades isPushable() y
// Player.aiStep solo llama a playerTouch(); en 0.27 PrimedTnt ni lo tiene.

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
    /// En el jar `yd` es la vertical y `zd` el otro eje horizontal; en el
    /// port la vertical es `z`, asi que el 0.2 va en `zd` y el pequeño
    /// desvio horizontal va en `yd` (antes estaba cambiado y la TNT salia
    /// siempre despedida hacia +y).
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self::new_con_mecha(x, y, z, MECHA)
    }

    /// `PrimedTnt` con mecha configurable (0.30-s usa nextInt(10)+5 en la
    /// reaccion en cadena de la explosion).
    pub fn new_con_mecha(x: f32, y: f32, z: f32, mecha: i32) -> Self {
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
            life: mecha.max(1),
            borrado: false,
        };
        t.set_pos(x, y, z);
        let f4 = crate::entity::randf() * std::f32::consts::TAU;
        t.xd = -(f4 * std::f32::consts::PI / 180.0).sin() * 0.02;
        t.yd = -(f4 * std::f32::consts::PI / 180.0).cos() * 0.02;
        t.zd = 0.2;
        t
    }

    /// Caja actual para raycast y colision.
    pub fn caja(&self) -> &BlockBox {
        &self.bb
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
        // Esquinas por cara en el orden de `Tile.renderFace`, con la vertical
        // en el segundo hueco (aqui z) y el fondo en el tercero (aqui y). Cada
        // esquina lleva su propia UV: con una sola tabla para las seis caras el
        // texto de la TNT salia del reves y espejado en los laterales.
        const CARAS: [[[f32; 5]; 4]; 6] = [
            // abajo
            [[0.0, 0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 1.0, 1.0, 1.0]],
            // arriba
            [[1.0, 1.0, 1.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 1.0, 0.0, 1.0]],
            // fondo
            [[0.0, 1.0, 0.0, 1.0, 0.0], [1.0, 1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0, 1.0]],
            // frente
            [[0.0, 1.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0, 1.0], [1.0, 0.0, 1.0, 1.0, 1.0], [1.0, 1.0, 1.0, 1.0, 0.0]],
            // x-
            [[0.0, 1.0, 1.0, 1.0, 0.0], [0.0, 1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0, 1.0]],
            // x+
            [[1.0, 0.0, 1.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0, 0.0], [1.0, 1.0, 1.0, 0.0, 0.0]],
        ];
        for (cara, esquinas) in CARAS.iter().enumerate() {
            let tex = tiles::textura(tiles::TNT, cara);
            let u0 = (tex % 16) as f32 / 16.0;
            let v0 = (tex / 16) as f32 / 16.0;
            const DUV: f32 = 0.0624375;
            for e in esquinas.iter() {
                out.push(Vertex {
                    pos: [cx + e[0], cz + e[1], cy + e[2]],
                    uv: [u0 + e[3] * DUV, v0 + e[4] * DUV],
                    shade: 1.0,
                });
            }
        }
    }

    /// PrimedTnt.render: el cubo se dibuja una segunda vez, sin textura y con
    /// blending aditivo (GL_SRC_ALPHA, GL_ONE), con este alfa parpadeante.
    pub fn alfa(&self) -> f32 {
        let mut a = ((self.life / 4 + 1) % 2) as f32 * 0.4;
        if self.life <= 16 {
            a = ((self.life + 1) % 2) as f32 * 0.6;
        }
        if self.life <= 2 {
            a = 0.9;
        }
        a
    }

    /// Segundo pase del cubo: 36 vertices blancos (6 por cara) con `shade`
    /// como alfa. El pipeline aditivo del renderer lo mezcla sobre el cubo
    /// texturado, igual que el jar.
    pub fn vertices_alfa(&self, a: f32, out: &mut Vec<Vertex>) {
        const CARAS: [[[f32; 3]; 4]; 6] = [
            [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
            [[1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]],
            [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
            [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
            [[0.0, 1.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            [[1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0]],
        ];
        let cx = self.xo + (self.x - self.xo) * a - 0.5;
        let cy = self.yo + (self.y - self.yo) * a - 0.5;
        let cz = self.zo + (self.z - self.zo) * a - 0.5;
        let alfa = self.alfa();
        for esquinas in CARAS.iter() {
            for i in [0usize, 1, 2, 0, 2, 3] {
                let e = esquinas[i];
                out.push(Vertex {
                    pos: [cx + e[0], cz + e[1], cy + e[2]],
                    uv: [0.0, 0.0],
                    shade: alfa,
                });
            }
        }
    }
}

#[cfg(test)]
mod pruebas_alfa {
    use super::*;

    #[test]
    fn la_tnt_salta_hacia_arriba_y_no_siempre_hacia_el_mismo_lado() {
        // PrimedTnt (jar 0.27/0.30-s): yd = 0.2 (vertical) y zd =
        // -cos(angulo)*0.02 (horizontal). En el port la vertical es z.
        let mut nivel = Nivel::new(0x544E54);
        for x in 8..=12 {
            for y in 8..=12 {
                for z in 28..=40 {
                    nivel.set(x, y, z, tiles::AIRE);
                }
            }
        }
        for x in 8..=12 {
            for y in 8..=12 {
                nivel.set(x, y, 30, tiles::PIEDRA);
            }
        }
        let mut t = Tnt::new(10.5, 10.5, 31.5);
        assert!((t.zd - 0.2).abs() < 1e-6, "zd vertical = {}", t.zd);
        assert!(t.xd.abs() <= 0.02 * (6.2832 * std::f32::consts::PI / 180.0).sin() + 1e-6);
        assert!((t.yd + 0.02).abs() <= 0.0002, "yd horizontal = {}", t.yd);
        let (x0, y0) = (t.x, t.y);
        let mut max_z = t.z;
        for _ in 0..20 {
            t.tick(&nivel);
            max_z = max_z.max(t.z);
        }
        let dx = t.x - x0;
        let dy = t.y - y0;
        let desvio = (dx * dx + dy * dy).sqrt();
        assert!(max_z > 31.7, "no salto: max_z = {max_z}");
        assert!(dx.abs() < 0.05, "dx={dx}");
        // El constructor del jar (angulo en radianes pasado a grados) deja
        // cos ~ 1: el desvio horizontal es pequeno y hacia -y, no el +y de
        // 0,2 fijo que tenia el port con los ejes cambiados.
        assert!(dy < -0.15 && dy > -0.3, "dy={dy}");
        assert!(desvio < 0.35, "se fue de lado: dx={dx} dy={dy}");
    }

    #[test]
    fn la_tnt_parpadea_con_los_alfas_del_jar() {
        let mut t = Tnt::new(0.0, 0.0, 0.0);
        assert!((t.alfa() - 0.4).abs() < 1e-6);
        t.life = 39;
        assert_eq!(t.alfa(), 0.0);
        t.life = 16;
        assert!((t.alfa() - 0.6).abs() < 1e-6);
        t.life = 2;
        assert!((t.alfa() - 0.9).abs() < 1e-6);

        let mut v = Vec::new();
        t.vertices_alfa(0.0, &mut v);
        assert_eq!(v.len(), 36);
        assert!(v.iter().all(|x| (x.shade - 0.9).abs() < 1e-6));
    }
}
