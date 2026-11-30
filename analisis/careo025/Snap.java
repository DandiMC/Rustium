import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Random;
import jdk.internal.org.objectweb.asm.ClassReader;
import jdk.internal.org.objectweb.asm.ClassVisitor;
import jdk.internal.org.objectweb.asm.ClassWriter;
import jdk.internal.org.objectweb.asm.MethodVisitor;
import jdk.internal.org.objectweb.asm.Opcodes;

/**
 * Ejecuta el generador del jar 0.25 y vuelca el byte[] de bloques en cada
 * cambio de etapa (cada llamada a i.b(String) = mensaje de progreso).
 *
 * Sirve para localizar en que etapa el port se separa del jar: cada foto se
 * compara con el volcado equivalente del port.
 *
 * Uso: java --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED \
 *          -classpath stubout:jar025:. Snap <dir_salida> <semilla>
 */
public final class Snap {
    private static Object gen;
    private static String dir = "tmp/careo025";
    private static int n = 0;

    /** Llamada desde el generador parcheado antes de cada mensaje de progreso. */
    public static void captura(Object g) throws Exception {
        Field f = g.getClass().getDeclaredField("f");
        f.setAccessible(true);
        byte[] blocks = (byte[]) f.get(g);
        Field e = g.getClass().getDeclaredField("e");
        e.setAccessible(true);
        Random r = (Random) e.get(g);
        Field semilla = Random.class.getDeclaredField("seed");
        semilla.setAccessible(true);
        long estado = ((java.util.concurrent.atomic.AtomicLong) semilla.get(r)).get();
        System.out.println("estado " + n + " " + estado);
        Region region = Region.get();
        String nombre = region.nombre(n);
        File out = new File(dir, String.format("jar_snap_%02d_%s.bin", n, nombre.replaceAll("[^A-Za-z0-9]", "")));
        try (FileOutputStream os = new FileOutputStream(out)) {
            os.write(blocks);
        }
        System.out.println("foto " + n + " " + nombre + " " + blocks.length);
        n++;
    }

    private static int gusanos = 0;

    /** Primer gusano del carving: cabecera completa, en bits para comparar exacto. */
    public static void gusano(float x, float y, float z, int len, float a1, float a2, float f10) {
        if (gusanos++ >= 4) {
            return;
        }
        System.out.println("gusano x=" + bits(x) + " y=" + bits(y) + " z=" + bits(z)
                + " len=" + len + " a1=" + bits(a1) + " a2=" + bits(a2) + " f10=" + bits(f10)
                + " estado=" + estado());
    }

    /** Semilla interna del Random del generador. */
    private static long estado() {
        try {
            Field e = gen.getClass().getDeclaredField("e");
            e.setAccessible(true);
            Random r = (Random) e.get(gen);
            Field semilla = Random.class.getDeclaredField("seed");
            semilla.setAccessible(true);
            return ((java.util.concurrent.atomic.AtomicLong) semilla.get(r)).get();
        } catch (ReflectiveOperationException ex) {
            throw new RuntimeException(ex);
        }
    }

    private static String bits(float v) {
        return Integer.toHexString(Float.floatToRawIntBits(v));
    }

    /** Etiquetas de las fotos, en el orden en que el generador las produce. */
    static final class Region {
        private final String[] nombres = {
            "inicio", "raising", "eroding", "soiling", "carving", "watering",
            "melting", "growing", "planting", "niceworld", "spawning", "extra",
        };
        private static Region instancia = new Region();

        static Region get() {
            return instancia;
        }

        String nombre(int i) {
            return i < nombres.length ? nombres[i] : ("extra" + i);
        }
    }

    public static void main(String[] args) throws Exception {
        dir = args[0];
        long seed = Long.parseLong(args[1]);
        int w = 256;
        int h = 256;
        int d = 64;

        Region region = Region.get();
        System.out.println("etapas: " + String.join(",", region.nombres));

        Class<?> iClass = Class.forName("com.mojang.minecraft.i");
        Object progress = iClass.getConstructor().newInstance();

        String genName = "com.mojang.minecraft.level.a.a";
        byte[] bytes = leer("tmp/jar025/" + genName.replace('.', '/') + ".class");
        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        ClassVisitor cv = new ClassVisitor(Opcodes.ASM9, writer) {
            @Override
            public MethodVisitor visitMethod(int access, String name, String desc,
                                             String sig, String[] exceptions) {
                MethodVisitor mv = super.visitMethod(access, name, desc, sig, exceptions);
                return new MethodVisitor(Opcodes.ASM9, mv) {
                    @Override
                    public void visitVarInsn(int opcode, int var) {
                        // Justo despues de f10 = r*r esta toda la cabecera del
                        // gusano de carving en los locales 15..23.
                        if (opcode == Opcodes.FSTORE && var == 23
                                && name.equals("a")
                                && desc.equals("(Ljava/lang/String;III)Lcom/mojang/minecraft/level/Level;")) {
                            super.visitVarInsn(opcode, var);
                            super.visitVarInsn(Opcodes.FLOAD, 15);
                            super.visitVarInsn(Opcodes.FLOAD, 16);
                            super.visitVarInsn(Opcodes.FLOAD, 17);
                            super.visitVarInsn(Opcodes.ILOAD, 18);
                            super.visitVarInsn(Opcodes.FLOAD, 19);
                            super.visitVarInsn(Opcodes.FLOAD, 21);
                            super.visitVarInsn(Opcodes.FLOAD, 23);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC, "Snap", "gusano",
                                    "(FFFIFFF)V", false);
                            return;
                        }
                        super.visitVarInsn(opcode, var);
                    }

                    @Override
                    public void visitMethodInsn(int opcode, String owner, String nombre,
                                                String dsc, boolean itf) {
                        if (opcode == Opcodes.INVOKEVIRTUAL && owner.equals("com/mojang/minecraft/i")
                                && nombre.equals("b") && dsc.equals("(Ljava/lang/String;)V")) {
                            super.visitVarInsn(Opcodes.ALOAD, 0);
                            super.visitMethodInsn(Opcodes.INVOKESTATIC, "Snap", "captura",
                                    "(Ljava/lang/Object;)V", false);
                        }
                        super.visitMethodInsn(opcode, owner, nombre, dsc, itf);
                    }
                };
            }
        };
        reader.accept(cv, 0);
        byte[] parcheada = writer.toByteArray();

        ClassLoader loader = new ClassLoader(Snap.class.getClassLoader()) {
            @Override
            protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                // La clase parcheada tiene que ganar al classpath: sin esto la
                // delegacion normal carga el .class original.
                if (name.equals(genName)) {
                    Class<?> c = findLoadedClass(name);
                    if (c == null) {
                        c = findClass(name);
                    }
                    if (resolve) {
                        resolveClass(c);
                    }
                    return c;
                }
                return super.loadClass(name, resolve);
            }

            @Override
            protected Class<?> findClass(String name) throws ClassNotFoundException {
                if (name.equals(genName)) {
                    return defineClass(name, parcheada, 0, parcheada.length);
                }
                return super.findClass(name);
            }
        };

        Class<?> genClass = Class.forName(genName, true, loader);
        gen = genClass.getConstructor(iClass).newInstance(progress);
        Field rnd = genClass.getDeclaredField("e");
        rnd.setAccessible(true);
        rnd.set(gen, new Random(seed));

        Method generate = genClass.getMethod("a", String.class, int.class, int.class, int.class);
        generate.invoke(gen, "careo", w, h, d);
    }

    private static byte[] leer(String ruta) throws Exception {
        File f = new File(ruta);
        byte[] b = new byte[(int) f.length()];
        try (FileInputStream is = new FileInputStream(f)) {
            int leidos = 0;
            while (leidos < b.length) {
                int k = is.read(b, leidos, b.length - leidos);
                if (k < 0) break;
                leidos += k;
            }
        }
        return b;
    }
}
