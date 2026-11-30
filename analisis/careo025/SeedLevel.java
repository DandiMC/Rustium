import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import jdk.internal.org.objectweb.asm.ClassReader;
import jdk.internal.org.objectweb.asm.ClassVisitor;
import jdk.internal.org.objectweb.asm.ClassWriter;
import jdk.internal.org.objectweb.asm.MethodVisitor;
import jdk.internal.org.objectweb.asm.Opcodes;

/**
 * Reescribe Level.class para que su Random de los arboles (campo c) se cree con
 * una semilla fija: "new Random()" pasa a "new Random(SEMILLA)".
 *
 * El generador de 0.25 crea el Level por dentro, asi que no hay forma de
 * sembrar ese Random por reflexion antes de que crezcan los arboles. Parchear
 * la clase es lo unico que hace reproducible el mundo entero (si no, dos
 * corridas del jar solo coinciden fuera de los arboles).
 *
 * Uso: java --add-exports java.base/jdk.internal.org.objectweb.asm=ALL-UNNAMED \
 *          SeedLevel <Level.class> <salida/Level.class> <semilla>
 */
public final class SeedLevel {
    public static void main(String[] args) throws Exception {
        File in = new File(args[0]);
        File out = new File(args[1]);
        final long seed = Long.parseLong(args[2]);
        byte[] bytes = new byte[(int) in.length()];
        try (FileInputStream is = new FileInputStream(in)) {
            int leidos = 0;
            while (leidos < bytes.length) {
                int n = is.read(bytes, leidos, bytes.length - leidos);
                if (n < 0) break;
                leidos += n;
            }
        }

        ClassReader reader = new ClassReader(bytes);
        ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        ClassVisitor cv = new ClassVisitor(Opcodes.ASM9, writer) {
            @Override
            public MethodVisitor visitMethod(int access, String name, String desc,
                                             String sig, String[] exceptions) {
                MethodVisitor mv = super.visitMethod(access, name, desc, sig, exceptions);
                return new MethodVisitor(Opcodes.ASM9, mv) {
                    @Override
                    public void visitMethodInsn(int opcode, String owner, String nombre,
                                                String d, boolean itf) {
                        if (opcode == Opcodes.INVOKESPECIAL
                                && owner.equals("java/util/Random")
                                && nombre.equals("<init>") && d.equals("()V")) {
                            super.visitLdcInsn(seed);
                            super.visitMethodInsn(opcode, owner, nombre, "(J)V", itf);
                        } else {
                            super.visitMethodInsn(opcode, owner, nombre, d, itf);
                        }
                    }
                };
            }
        };
        reader.accept(cv, 0);
        out.getParentFile().mkdirs();
        try (FileOutputStream os = new FileOutputStream(out)) {
            os.write(writer.toByteArray());
        }
        System.out.println("Level parcheado (Random de arboles con semilla " + seed + ")");
    }
}
