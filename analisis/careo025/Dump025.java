import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Random;

/**
 * Genera un mundo con el generador real del jar 0.25
 * (com.mojang.minecraft.level.a.a) y vuelca el byte[] de bloques.
 *
 * Uso: java -classpath stubout:jar025:. Dump025 <salida.bin> <semilla>
 *
 * El generador crea su Random con new Random() dentro del constructor; por
 * reflexion se sustituye por new Random(semilla) antes de llamar a generate,
 * que es lo unico que hace falta para que el terreno sea reproducible.
 */
public final class Dump025 {
    public static void main(String[] args) throws Exception {
        String out = args[0];
        long seed = Long.parseLong(args[1]);
        int w = 256;
        int h = 256;
        int d = 64;

        Class<?> iClass = Class.forName("com.mojang.minecraft.i");
        Object progress = iClass.getConstructor().newInstance();

        Class<?> genClass = Class.forName("com.mojang.minecraft.level.a.a");
        Object gen = genClass.getConstructor(iClass).newInstance(progress);
        Field rnd = genClass.getDeclaredField("e");
        rnd.setAccessible(true);
        rnd.set(gen, new Random(seed));

        Method generate = genClass.getMethod("a", String.class, int.class, int.class, int.class);
        Object level = generate.invoke(gen, "careo", w, h, d);

        Class<?> levelClass = Class.forName("com.mojang.minecraft.level.Level");
        int lw = levelClass.getField("width").getInt(level);
        int lh = levelClass.getField("height").getInt(level);
        int ld = levelClass.getField("depth").getInt(level);
        int water = levelClass.getField("waterLevel").getInt(level);
        byte[] blocks = (byte[]) levelClass.getField("blocks").get(level);

        try (DataOutputStream os = new DataOutputStream(new FileOutputStream(out))) {
            os.writeBytes("J025");
            os.writeInt(lw);
            os.writeInt(lh);
            os.writeInt(ld);
            os.writeInt(water);
            os.writeInt(blocks.length);
            os.write(blocks);
        }
        System.out.println("jar025 " + lw + "x" + lh + "x" + ld +
                " water=" + water + " blocks=" + blocks.length + " -> " + out);
    }
}
