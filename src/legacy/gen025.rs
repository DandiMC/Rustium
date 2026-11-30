//! Generador de mundos de Minecraft Classic 0.24/0.25: port de
//! `com.mojang.minecraft.level.a.a` (el `LevelGenerator` de esas builds) leido
//! del bytecode del jar original. El cuidado que hay que tener es que TODO el
//! generador comparte un unico `java.util.Random`, tambien los Perlin, asi que
//! el orden de consumo tiene que ser exacto o el mundo cambia.
//!
//! Ejes del original: b = ancho (x), c = fondo horizontal (z), d = vertical (y).
//! En el port x e y son horizontales y z es vertical, con indice
//! (z * alto + y) * ancho + x.

use super::level::Nivel;
use super::perlin::JavaRandom;
use super::tiles;
use std::f64::consts::PI;

/// Perlin 3D mejorado (clase `d`), con `at(x, y)` = `at(x, y, 0)`.
struct Perlin {
    a: Vec<i32>,
}

impl Perlin {
    fn new(r: &mut JavaRandom) -> Self {
        let mut a = vec![0i32; 512];
        for i in 0..256 {
            a[i] = i as i32;
        }
        for i in 0..256 {
            let n = (r.next_int(256 - i as i32) + i as i32) as usize;
            a.swap(i, n);
            a[i + 256] = a[i];
        }
        Perlin { a }
    }

    fn fade(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    fn lerp(t: f64, a: f64, b: f64) -> f64 {
        a + t * (b - a)
    }

    fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
        let h = hash & 15;
        let u = if h < 8 { x } else { y };
        let v = if h < 4 {
            y
        } else if h == 12 || h == 14 {
            x
        } else {
            z
        };
        (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
    }

    fn at3(&self, mut x: f64, mut y: f64, mut z: f64) -> f64 {
        let xx = (x.floor() as i32) & 255;
        let yy = (y.floor() as i32) & 255;
        let zz = (z.floor() as i32) & 255;
        x -= x.floor();
        y -= y.floor();
        z -= z.floor();
        let u = Self::fade(x);
        let v = Self::fade(y);
        let w = Self::fade(z);
        let p = &self.a;
        let aa = p[xx as usize] + yy;
        let ab = p[xx as usize + 1] + yy;
        let ba = p[aa as usize] + zz;
        let bb = p[ab as usize] + zz;
        let ca = p[aa as usize + 1] + zz;
        let cb = p[ab as usize + 1] + zz;
        Self::lerp(
            w,
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad(p[ba as usize], x, y, z),
                    Self::grad(p[bb as usize], x - 1.0, y, z),
                ),
                Self::lerp(
                    u,
                    Self::grad(p[ca as usize], x, y - 1.0, z),
                    Self::grad(p[cb as usize], x - 1.0, y - 1.0, z),
                ),
            ),
            Self::lerp(
                v,
                Self::lerp(
                    u,
                    Self::grad(p[ba as usize + 1], x, y, z - 1.0),
                    Self::grad(p[bb as usize + 1], x - 1.0, y, z - 1.0),
                ),
                Self::lerp(
                    u,
                    Self::grad(p[ca as usize + 1], x, y - 1.0, z - 1.0),
                    Self::grad(p[cb as usize + 1], x - 1.0, y - 1.0, z - 1.0),
                ),
            ),
        )
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        self.at3(x, y, 0.0)
    }
}

/// Suma de octavas (clase `b`): `suma += perlin.at(x/f, y/f) * f`.
struct Octavas {
    a: Vec<Perlin>,
}

impl Octavas {
    fn new(r: &mut JavaRandom, niveles: usize) -> Self {
        let mut a = Vec::with_capacity(niveles);
        for _ in 0..niveles {
            a.push(Perlin::new(r));
        }
        Octavas { a }
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        let mut suma = 0.0;
        let mut f = 1.0;
        for p in &self.a {
            suma += p.at(x / f, y / f) * f;
            f *= 2.0;
        }
        suma
    }
}

/// Combinacion de dos filtros (clase `c`): desplaza la x del primero con el
/// valor del segundo.
struct Suma {
    a: Box<dyn Filtro>,
    b: Box<dyn Filtro>,
}

trait Filtro {
    fn at(&self, x: f64, y: f64) -> f64;
}

impl Filtro for Perlin {
    fn at(&self, x: f64, y: f64) -> f64 {
        Perlin::at(self, x, y)
    }
}

impl Filtro for Octavas {
    fn at(&self, x: f64, y: f64) -> f64 {
        Octavas::at(self, x, y)
    }
}

impl Filtro for Suma {
    fn at(&self, x: f64, y: f64) -> f64 {
        self.a.at(x + self.b.at(x, y), y)
    }
}

/// Estado del generador: el random compartido y el mundo. Los filtros NO viven
/// aqui: el original los crea como locales dentro de cada etapa, y como todos
/// chupan del mismo `Random`, donde se crean cambia el mundo entero.
struct Gen {
    b: usize,
    c: usize,
    d: usize,
    g: i32,
    r: JavaRandom,
    heights: Vec<i32>,
    f: Vec<u8>,
}

impl Gen {
    fn new(seed: i64, b: usize, c: usize, d: usize) -> Self {
        Gen {
            b,
            c,
            d,
            g: (d as i32) / 2,
            r: JavaRandom::new(seed),
            heights: vec![0; b * c],
            f: vec![0; b * c * d],
        }
    }

    fn idx(&self, x: i32, y: i32, z: i32) -> usize {
        // y vertical, z horizontal: el original indexa (y * c + z) * b + x.
        (y as usize * self.c + z as usize) * self.b + x as usize
    }

    /// Raising: alturas base del relieve, con los dos filtros deformados.
    /// Crea sus filtros aqui mismo (5 objetos = 38 Perlin = 9728 nextInt).
    fn raising(&mut self) {
        let (b, c) = (self.b, self.c);
        let oct = |r: &mut JavaRandom, n: usize| Box::new(Octavas::new(r, n));
        let warp1 = Suma { a: oct(&mut self.r, 8), b: oct(&mut self.r, 8) };
        let warp2 = Suma { a: oct(&mut self.r, 8), b: oct(&mut self.r, 8) };
        let oct6 = Octavas::new(&mut self.r, 6);
        for x in 0..b {
            for z in 0..c {
                let w = (x as f32 * 1.3) as f64;
                let wz = (z as f32 * 1.3) as f64;
                let d4 = warp1.at(w, wz) / 6.0 - 4.0;
                let mut d5 = warp2.at(w, wz) / 5.0 + 10.0 - 4.0;
                let d6 = oct6.at(x as f64, z as f64) / 8.0;
                if d6 > 0.0 {
                    d5 = d4;
                }
                let mut d7 = d4.max(d5) / 2.0;
                if d7 < 0.0 {
                    d7 *= 0.8;
                }
                self.heights[x + z * b] = d7 as i32;
            }
        }
    }

    /// Eroding: allana las zonas donde el segundo filtro es positivo.
    /// Crea sus 4 objetos (32 Perlin) al entrar, como el original.
    fn eroding(&mut self) {
        let (b, c) = (self.b, self.c);
        let oct = |r: &mut JavaRandom, n: usize| Box::new(Octavas::new(r, n));
        let warp1e = Suma { a: oct(&mut self.r, 8), b: oct(&mut self.r, 8) };
        let warp2e = Suma { a: oct(&mut self.r, 8), b: oct(&mut self.r, 8) };
        for x in 0..b {
            for z in 0..c {
                let i = x + z * b;
                let d8 = warp1e.at((x << 1) as f64, (z << 1) as f64) / 8.0;
                let n = if warp2e.at((x << 1) as f64, (z << 1) as f64) > 0.0 {
                    1
                } else {
                    0
                };
                if d8 > 2.0 {
                    let h = self.heights[i];
                    self.heights[i] = ((h - n) / 2 << 1) + n;
                }
            }
        }
    }

    /// Soiling: capa de tierra sobre la piedra y altura del mar.
    fn soiling(&mut self) {
        let (b, c, d) = (self.b, self.c, self.d);
        let g = self.g;
        let oct8 = Octavas::new(&mut self.r, 8);
        for x in 0..b {
            for z in 0..c {
                let i = x + z * b;
                let n7 = (oct8.at(x as f64, z as f64) / 24.0) as i32 - 4;
                let h16 = self.heights[i] + g;
                let h17 = h16 + n7;
                let mut h = h16.max(h17);
                if h > d as i32 - 2 {
                    h = d as i32 - 2;
                }
                if h < 1 {
                    h = 1;
                }
                self.heights[i] = h;
                for y in 0..d {
                    let y = y as i32;
                    let mut id = tiles::AIRE;
                    if y <= h16 {
                        id = tiles::TIERRA;
                    }
                    if y <= h17 {
                        id = tiles::PIEDRA;
                    }
                    if y == 0 {
                        id = tiles::LAVA;
                    }
                    let i = self.idx(x as i32, y, z as i32);
                    self.f[i] = id;
                }
            }
        }
    }

    /// Carving: tuneles en la piedra, como gusanos que van girando.
    fn carving(&mut self) {
        let (b, c, d) = (self.b as i32, self.c as i32, self.d as i32);
        let count = self.b * self.c * self.d / 256 / 64 * 2;
        for _ in 0..count {
            let mut x = self.r.next_float() * b as f32;
            let mut y = self.r.next_float() * d as f32;
            let mut z = self.r.next_float() * c as f32;
            let len_f = (self.r.next_float() + self.r.next_float()) * 200.0;
            let mut a1 = (self.r.next_float() as f64 * PI * 2.0) as f32;
            let mut vel1 = 0.0f32;
            let mut a2 = (self.r.next_float() as f64 * PI * 2.0) as f32;
            let mut vel2 = 0.0f32;
            let f10 = self.r.next_float() * self.r.next_float();
            let len = len_f as i32;
            for j in 0..len {
                x = (x as f64 + (a1 as f64).sin() * (a2 as f64).cos()) as f32;
                z = (z as f64 + (a1 as f64).cos() * (a2 as f64).cos()) as f32;
                y = (y as f64 + (a2 as f64).sin()) as f32;
                a1 += vel1 * 0.2;
                vel1 = vel1 * 0.9 + (self.r.next_float() - self.r.next_float());
                a2 = (a2 + vel2 * 0.5) * 0.5;
                vel2 = vel2 * 0.75 + (self.r.next_float() - self.r.next_float());
                if self.r.next_float() < 0.25 {
                    continue;
                }
                let ox = x + (self.r.next_float() * 4.0 - 2.0) * 0.2;
                let oy = y + (self.r.next_float() * 4.0 - 2.0) * 0.2;
                let oz = z + (self.r.next_float() * 4.0 - 2.0) * 0.2;
                let mut rad = (d as f32 - oy) / d as f32;
                rad = 1.2 + (rad * 3.5 + 1.0) * f10;
                let rad = ((j as f64 * PI / len as f64).sin() * rad as f64) as f32;
                let r2 = rad * rad;
                let (x0, x1) = ((ox - rad) as i32, (ox + rad) as i32);
                let (y0, y1) = ((oy - rad) as i32, (oy + rad) as i32);
                let (z0, z1) = ((oz - rad) as i32, (oz + rad) as i32);
                for bx in x0..=x1 {
                    for by in y0..=y1 {
                        for bz in z0..=z1 {
                            if bx < 1 || by < 1 || bz < 1 || bx >= b - 1 || by >= d - 1 || bz >= c - 1 {
                                continue;
                            }
                            let dx = bx as f32 - ox;
                            let dy = by as f32 - oy;
                            let dz = bz as f32 - oz;
                            if dx * dx + dy * dy * 2.0 + dz * dz < r2 {
                                let i = self.idx(bx, by, bz);
                                if self.f[i] == tiles::PIEDRA {
                                    self.f[i] = tiles::AIRE;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Vetas de mena: el mismo gusano que el Carving, sin el salto aleatorio ni
    /// el radio variable por profundidad.
    fn ore(&mut self, id: u8, percent: i32) {
        let (b, c, d) = (self.b as i32, self.c as i32, self.d as i32);
        let count = (self.b * self.c * self.d / 256 / 64 * percent as usize) / 100;
        for _ in 0..count {
            let mut x = self.r.next_float() * b as f32;
            let mut y = self.r.next_float() * d as f32;
            let mut z = self.r.next_float() * c as f32;
            let len_f = (self.r.next_float() + self.r.next_float()) * 75.0 * percent as f32 / 100.0;
            let mut a1 = (self.r.next_float() as f64 * PI * 2.0) as f32;
            let mut vel1 = 0.0f32;
            let mut a2 = (self.r.next_float() as f64 * PI * 2.0) as f32;
            let mut vel2 = 0.0f32;
            let len = len_f as i32;
            for j in 0..len {
                x = (x as f64 + (a1 as f64).sin() * (a2 as f64).cos()) as f32;
                z = (z as f64 + (a1 as f64).cos() * (a2 as f64).cos()) as f32;
                y = (y as f64 + (a2 as f64).sin()) as f32;
                a1 += vel1 * 0.2;
                vel1 = vel1 * 0.9 + (self.r.next_float() - self.r.next_float());
                a2 = (a2 + vel2 * 0.5) * 0.5;
                vel2 = vel2 * 0.9 + (self.r.next_float() - self.r.next_float());
                let rad = ((j as f64 * PI / len as f64).sin() * percent as f64 / 100.0 + 1.0) as f32;
                let r2 = rad * rad;
                let (x0, x1) = ((x - rad) as i32, (x + rad) as i32);
                let (y0, y1) = ((y - rad) as i32, (y + rad) as i32);
                let (z0, z1) = ((z - rad) as i32, (z + rad) as i32);
                for bx in x0..=x1 {
                    for by in y0..=y1 {
                        for bz in z0..=z1 {
                            if bx < 1 || by < 1 || bz < 1 || bx >= b - 1 || by >= d - 1 || bz >= c - 1 {
                                continue;
                            }
                            let dx = bx as f32 - x;
                            let dy = by as f32 - y;
                            let dz = bz as f32 - z;
                            if dx * dx + dy * dy * 2.0 + dz * dz < r2 {
                                let i = self.idx(bx, by, bz);
                                if self.f[i] == tiles::PIEDRA {
                                    self.f[i] = id;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Flood fill de Classic: rellena la capa horizontal y se derrama a las
    /// capas vecinas, convirtiendo en piedra la lava que toca agua.
    fn flood(&mut self, x: i32, y: i32, z: i32, tile: u8) {
        let (b, c) = (self.b as i32, self.c as i32);
        let mut bw = 1;
        while (1 << bw) < b {
            bw += 1;
        }
        let mut ch = 1;
        while (1 << ch) < c {
            ch += 1;
        }
        let (maskx, maskz) = (b - 1, c - 1);
        let mut stack: Vec<i32> = vec![((y << ch) + z << bw) + x];
        let mut total = 0i64;
        while let Some(mut key) = stack.pop() {
            let z0 = (key >> bw) & maskz;
            let y0 = key >> (bw + ch);
            let mut xa = key & maskx;
            let mut xb = xa;
            while xa > 0 && self.f[(key - 1) as usize] == 0 {
                xa -= 1;
                key -= 1;
            }
            while xb < b && self.f[(key + xb - xa) as usize] == 0 {
                xb += 1;
            }
            let mut flag_zm = false;
            let mut flag_zp = false;
            let mut flag_y = false;
            total += (xb - xa) as i64;
            while xa < xb {
                self.f[key as usize] = tile;
                if z0 > 0 {
                    let empty = self.f[(key - b) as usize] == 0;
                    if empty && !flag_zm {
                        stack.push(key - b);
                    }
                    flag_zm = empty;
                }
                if z0 < maskz {
                    let empty = self.f[(key + b) as usize] == 0;
                    if empty && !flag_zp {
                        stack.push(key + b);
                    }
                    flag_zp = empty;
                }
                if y0 > 0 {
                    let below = self.f[(key - b * c) as usize];
                    if tile == tiles::LAVA && below == tiles::AGUA {
                        self.f[(key - b * c) as usize] = tiles::PIEDRA;
                    }
                    let empty = below == 0;
                    if empty && !flag_y {
                        stack.push(key - b * c);
                    }
                    flag_y = empty;
                }
                key += 1;
                xa += 1;
            }
        }
        let _ = total;
    }

    /// Watering: el mar del nivel 31 y unos charcos sueltos.
    fn watering(&mut self) {
        let (b, c) = (self.b as i32, self.c as i32);
        let g = self.g - 1;
        for x in 0..b {
            self.flood(x, g, 0, tiles::AGUA);
            self.flood(x, g, c - 1, tiles::AGUA);
        }
        for z in 0..c {
            self.flood(0, g, z, tiles::AGUA);
            self.flood(b - 1, g, z, tiles::AGUA);
        }
        let count = self.b * self.c / 8000;
        for _ in 0..count {
            let x = self.r.next_int(b);
            let y = g - self.r.next_int(2);
            let z = self.r.next_int(c);
            let i = self.idx(x, y, z);
            if self.f[i] == 0 {
                self.flood(x, y, z, tiles::AGUA);
            }
        }
    }

    /// Melting: lagos de lava en las cuevas, a partir del nivel del mar.
    fn melting(&mut self) {
        let (b, c) = (self.b as i32, self.c as i32);
        let count = self.b * self.c * self.d / 20000;
        let alto = (self.g - 3) as f32;
        for _ in 0..count {
            let x = self.r.next_int(b);
            let y = (self.r.next_float() * self.r.next_float() * alto) as i32;
            let z = self.r.next_int(c);
            let i = self.idx(x, y, z);
            if self.f[i] == 0 {
                self.flood(x, y, z, tiles::LAVA);
            }
        }
    }

    /// Growing: cesped y arena en la superficie, grava bajo el agua.
    /// Sus dos Perlin de 8 niveles se crean aqui, no al principio: son los
    /// ultimos del generador (16 Perlin mas) y desplazan todo lo anterior.
    fn growing(&mut self) {
        let (b, c) = (self.b, self.c);
        let mitad = self.d as i32 / 2 - 1;
        let oct8a = Octavas::new(&mut self.r, 8);
        let oct8b = Octavas::new(&mut self.r, 8);
        for x in 0..b as i32 {
            for z in 0..c as i32 {
                let hi = (x + z * b as i32) as usize;
                let bl = oct8a.at(x as f64, z as f64) > 8.0;
                let n5 = oct8b.at(x as f64, z as f64) > 12.0;
                let h = self.heights[hi];
                let above = self.f[self.idx(x, h + 1, z)];
                if (above == tiles::AGUA || above == tiles::LAVA) && h <= mitad && n5 {
                    let i = self.idx(x, h, z);
                    self.f[i] = tiles::GRAVA;
                }
                if above == 0 {
                    let id = if h <= mitad && bl {
                        tiles::ARENA
                    } else {
                        tiles::CESPED
                    };
                    let i = self.idx(x, h, z);
                    self.f[i] = id;
                }
            }
        }
    }

    /// Flores: manchas de dienteleones o rosas sobre el cesped.
    fn flores(&mut self) {
        let (b, c) = (self.b as i32, self.c as i32);
        let count = self.b * self.c / 3000;
        for i in 0..count {
            let tipo = self.r.next_int(2);
            let _progreso = i as i32 * 50 / (count as i32 - 1);
            let cx = self.r.next_int(b);
            let cz = self.r.next_int(c);
            for _ in 0..10 {
                let mut x = cx;
                let mut z = cz;
                for _ in 0..5 {
                    x += self.r.next_int(6) - self.r.next_int(6);
                    z += self.r.next_int(6) - self.r.next_int(6);
                    if x < 0 || z < 0 || x >= b || z >= c {
                        continue;
                    }
                    let h = self.heights[(x + z * b) as usize] + 1;
                    if self.f[self.idx(x, h, z)] != 0 {
                        continue;
                    }
                    let i = self.idx(x, h, z);
                    let abajo = self.f[self.idx(x, h - 1, z)];
                    if abajo != tiles::CESPED {
                        continue;
                    }
                    self.f[i] = if tipo == 0 {
                        tiles::DENTELEON
                    } else {
                        tiles::ROSA
                    };
                }
            }
        }
    }

    /// Setas: manchas en cuevas, sobre piedra y bajo la superficie.
    fn setas(&mut self) {
        let (b, c, d) = (self.b as i32, self.c as i32, self.d as i32);
        let count = self.b * self.c * self.d / 2000;
        for i in 0..count {
            let tipo = self.r.next_int(2);
            let _progreso = i as i32 * 50 / (count as i32 - 1) + 50;
            let cx = self.r.next_int(b);
            let cy = self.r.next_int(d);
            let cz = self.r.next_int(c);
            for _ in 0..20 {
                let mut x = cx;
                let mut y = cy;
                let mut z = cz;
                for _ in 0..5 {
                    x += self.r.next_int(6) - self.r.next_int(6);
                    y += self.r.next_int(2) - self.r.next_int(2);
                    z += self.r.next_int(6) - self.r.next_int(6);
                    if x < 0 || z < 0 || y < 1 || x >= b || z >= c {
                        continue;
                    }
                    if y >= self.heights[(x + z * b) as usize] - 1 {
                        continue;
                    }
                    if self.f[self.idx(x, y, z)] != 0 {
                        continue;
                    }
                    // El soporte de las setas es `a.h`, o sea piedra (las
                    // flores van sobre cesped, `a.i`).
                    let abajo = self.f[self.idx(x, y - 1, z)];
                    if abajo != tiles::PIEDRA {
                        continue;
                    }
                    let i = self.idx(x, y, z);
                    self.f[i] = if tipo == 0 {
                        tiles::CHAMPINON_MARRON
                    } else {
                        tiles::CHAMPINON_ROJO
                    };
                }
            }
        }
    }

    /// Arboles: `Level.c` es otro `Random` (creado despues de generar), asi que
    /// esta fase consume un stream nuevo con la misma semilla.
    /// `a(Level, int[])`: las posiciones salen del Random del generador
    /// (el mismo que venia usando Growing) y la forma del arbol del Random de
    /// `Level` (`c`), que arranca con la semilla y ya gasto un `nextInt()` en
    /// `Level.d` al hacer `initTransient()`.
    fn arboles(&mut self, r: &mut JavaRandom) {
        let (b, c) = (self.b as i32, self.c as i32);
        let count = self.b * self.c / 4000;
        for i in 0..count {
            let _progreso = i as i32 * 50 / (count as i32 - 1) + 50;
            let cx = self.r.next_int(b);
            let cz = self.r.next_int(c);
            for _ in 0..20 {
                let mut x = cx;
                let mut z = cz;
                for _ in 0..20 {
                    x += self.r.next_int(6) - self.r.next_int(6);
                    z += self.r.next_int(6) - self.r.next_int(6);
                    if x < 0 || z < 0 || x >= b || z >= c {
                        continue;
                    }
                    if self.r.next_int(4) != 0 {
                        continue;
                    }
                    let y = self.heights[(x + z * b) as usize] + 1;
                    self.maybe_grow_tree(r, x, y, z);
                }
            }
        }
    }

    /// `Level.maybeGrowTree`: comprueba el hueco, pone la copa y luego el tronco.
    fn maybe_grow_tree(&mut self, r: &mut JavaRandom, x: i32, y: i32, z: i32) -> bool {
        let (b, c, d) = (self.b as i32, self.c as i32, self.d as i32);
        let h = r.next_int(3) + 4;
        let mut ok = true;
        let mut yv = y;
        while yv <= y + 1 + h && ok {
            let mut rad = 1;
            if yv == y {
                rad = 0;
            }
            if yv >= y + 1 + h - 2 {
                rad = 2;
            }
            let mut xv = x - rad;
            while xv <= x + rad && ok {
                let mut zv = z - rad;
                while zv <= z + rad && ok {
                    if xv >= 0 && yv >= 0 && zv >= 0 && xv < b && yv < d && zv < c {
                        if self.f[self.idx(xv, yv, zv)] != 0 {
                            ok = false;
                        }
                    } else {
                        ok = false;
                    }
                    zv += 1;
                }
                xv += 1;
            }
            yv += 1;
        }
        if !ok {
            return false;
        }
        if self.f[self.idx(x, y - 1, z)] != tiles::CESPED || y >= d - h - 1 {
            return false;
        }
        let i = self.idx(x, y - 1, z);
        self.f[i] = tiles::TIERRA;
        let mut yy = y - 3 + h;
        while yy <= y + h {
            let dy = yy - (y + h);
            let rad = 1 - dy / 2;
            let mut dx = x - rad;
            while dx <= x + rad {
                let ox = dx - x;
                let mut dz = z - rad;
                while dz <= z + rad {
                    let oz = dz - z;
                    let mut poner = true;
                    if ox.abs() == rad && oz.abs() == rad {
                        if r.next_int(2) == 0 {
                            poner = false;
                        }
                        if dy == 0 {
                            poner = false;
                        }
                    }
                    if poner {
                        let i = self.idx(dx, yy, dz);
                        self.f[i] = tiles::HOJAS;
                    }
                    dz += 1;
                }
                dx += 1;
            }
            yy += 1;
        }
        for k in 0..h {
            let i = self.idx(x, y + k, z);
            self.f[i] = tiles::TRONCO;
        }
        true
    }
}

/// Fotos de etapa para el careo: con `RD_FOTO=<dir>` guarda el mundo tras cada
/// paso, con los mismos nombres que `analisis/careo025/Snap.java`.
fn foto(g: &Gen, n: u32, paso: &str) {
    let Ok(dir) = std::env::var("RD_FOTO") else {
        return;
    };
    let ruta = format!("{dir}/port_snap_{n:02}_{paso}.bin");
    if let Err(e) = std::fs::write(&ruta, &g.f) {
        eprintln!("no pude escribir {ruta}: {e}");
    }
    println!("estado {n} {}", g.r.estado());
}

/// Genera el mundo de 0.24/0.25 completo en `n.blocks`.
pub fn generar(n: &mut Nivel, seed: i64) {
    let mut g = Gen::new(seed, n.ancho, n.alto, n.fondo);
    foto(&g, 0, "inicio");
    g.raising();
    foto(&g, 1, "raising");
    g.eroding();
    foto(&g, 2, "eroding");
    g.soiling();
    foto(&g, 3, "soiling");
    g.carving();
    g.ore(tiles::MENA_CARBON, 90);
    g.ore(tiles::MENA_HIERRO, 70);
    g.ore(tiles::MENA_ORO, 50);
    foto(&g, 4, "carving");
    g.watering();
    foto(&g, 5, "watering");
    g.melting();
    foto(&g, 6, "melting");
    g.growing();
    foto(&g, 7, "growing");
    g.flores();
    g.setas();
    let mut r_arboles = JavaRandom::new(seed);
    r_arboles.next_int_unbounded(); // Level.d = c.nextInt() en initTransient()
    g.arboles(&mut r_arboles);
    foto(&g, 8, "planting");
    n.blocks.copy_from_slice(&g.f);
}

