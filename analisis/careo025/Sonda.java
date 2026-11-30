import java.lang.reflect.*;
import java.util.Random;

/**
 * Sonda: crea los filtros del generador en el mismo orden que el original,
 * consumiendo del mismo java.util.Random (sembrado como el generador parcheado),
 * y vuelca sus valores en una rejilla. Sirve para comprobar si el stream de
 * nextInt y la construccion de los Perlin del port coinciden con el jar.
 */
public class Sonda {
    static Method at(Class<?> c) throws Exception {
        Method m = c.getMethod("a", double.class, double.class);
        m.setAccessible(true);
        return m;
    }

    public static void main(String[] args) throws Exception {
        long semilla = args.length > 0 ? Long.parseLong(args[0]) : 1234567L;
        Random r = new Random(semilla);

        Class<?> b = Class.forName("com.mojang.minecraft.level.a.a.b");
        Class<?> c = Class.forName("com.mojang.minecraft.level.a.a.c");
        Constructor<?> cb = b.getDeclaredConstructor(Random.class, int.class);
        Constructor<?> cc = c.getDeclaredConstructor(Class.forName("com.mojang.minecraft.level.a.a.a"),
                Class.forName("com.mojang.minecraft.level.a.a.a"));
        cb.setAccessible(true);
        cc.setAccessible(true);

        Object[] f = new Object[8];
        f[0] = cc.newInstance(cb.newInstance(r, 8), cb.newInstance(r, 8)); // warp1
        f[1] = cc.newInstance(cb.newInstance(r, 8), cb.newInstance(r, 8)); // warp2
        f[2] = cb.newInstance(r, 6);                                      // oct6
        f[3] = cc.newInstance(cb.newInstance(r, 8), cb.newInstance(r, 8)); // warp1e
        f[4] = cc.newInstance(cb.newInstance(r, 8), cb.newInstance(r, 8)); // warp2e
        f[5] = cb.newInstance(r, 8);                                      // oct8
        f[6] = cb.newInstance(r, 8);                                      // oct8a
        f[7] = cb.newInstance(r, 8);                                      // oct8b

        String[] nombres = { "warp1", "warp2", "oct6", "warp1e", "warp2e", "oct8", "oct8a", "oct8b" };
        double[][] puntos = {
            { 0.0, 0.0 }, { 1.3, 1.3 }, { 10.7, 3.2 }, { 33.8, 41.6 }, { 100.0, 100.0 },
            { 255.7, 199.3 }, { 332.8, 71.5 }, { 128.0, 128.0 }
        };
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < f.length; i++) {
            Method m = at(f[i].getClass());
            for (double[] p : puntos) {
                sb.append(nombres[i]).append(' ')
                  .append(String.format(java.util.Locale.ROOT, "%.17g %.17g %.17g%n",
                          p[0], p[1], ((Double) m.invoke(f[i], p[0], p[1])).doubleValue()));
            }
        }
        System.out.print(sb);
    }
}
