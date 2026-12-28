import java.io.PrintWriter;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassHierarchyResolver;
import java.lang.classfile.ClassTransform;
import java.lang.classfile.CodeBuilder;
import java.lang.classfile.CodeElement;
import java.lang.classfile.CodeTransform;
import java.lang.classfile.MethodModel;
import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.instrument.ClassFileTransformer;
import java.lang.instrument.Instrumentation;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.ProtectionDomain;
import java.util.ArrayList;
import java.util.List;

/**
 * Java agent that records which vanilla methods run.
 *
 * Every net.minecraft method gets one call at its start. Bit 1 is set while the server starts, bit 2
 * once the file {@code <out>.play} exists. On exit it writes {@code phase class method descriptor}
 * for every method of every class that was loaded (phase 0: loaded but never ran).
 */
public final class MethodTrace {
    private static final int MAX = 1 << 20;
    private static final byte[] HITS = new byte[MAX];
    private static final List<String> NAMES = new ArrayList<>();
    private static volatile int phase = 1;

    private MethodTrace() {}

    public static void hit(int id) {
        // Read first: a plain store on every call would bounce the cache line between threads.
        if ((HITS[id] & phase) == 0) HITS[id] |= (byte) phase;
    }

    public static void premain(String out, Instrumentation instrumentation) {
        Path play = Path.of(out + ".play");
        Thread watcher = new Thread(() -> {
            while (!Files.exists(play)) {
                try {
                    Thread.sleep(100);
                } catch (InterruptedException e) {
                    return;
                }
            }
            phase = 2;
        }, "method-trace");
        watcher.setDaemon(true);
        watcher.start();
        Runtime.getRuntime().addShutdownHook(new Thread(() -> write(out)));
        instrumentation.addTransformer(new Transformer());
    }

    private static synchronized int register(String name) {
        NAMES.add(name);
        return NAMES.size() - 1;
    }

    private static synchronized void write(String out) {
        try (PrintWriter w = new PrintWriter(out, "UTF-8")) {
            for (int i = 0; i < NAMES.size(); i++) w.println(HITS[i] + " " + NAMES.get(i));
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    private static final class Transformer implements ClassFileTransformer {
        /** Reads superclasses from their class files: loading them here would define them twice. */
        private static final ClassFile.ClassHierarchyResolverOption HIERARCHY = ClassFile.ClassHierarchyResolverOption.of(
            ClassHierarchyResolver.ofResourceParsing(ClassLoader.getSystemClassLoader()).cached().orElse(ClassHierarchyResolver.defaultResolver()));
        private static final ClassDesc SELF = ClassDesc.of("MethodTrace");
        private static final MethodTypeDesc HIT = MethodTypeDesc.of(ConstantDescs.CD_void, ConstantDescs.CD_int);

        @Override
        public byte[] transform(ClassLoader loader, String name, Class<?> redefined, ProtectionDomain domain, byte[] bytes) {
            if (name == null || !name.startsWith("net/minecraft/")) return null;
            try {
                ClassFile classFile = ClassFile.of(HIERARCHY);
                return classFile.transformClass(classFile.parse(bytes), ClassTransform.transformingMethods(
                    (MethodModel m) -> m.code().isPresent(),
                    (builder, element) -> {
                        if (element instanceof java.lang.classfile.CodeModel code) {
                            MethodModel m = code.parent().orElseThrow();
                            int id = register(name + " " + m.methodName().stringValue() + " " + m.methodType().stringValue());
                            builder.transformCode(code, new Start(id));
                        } else {
                            builder.with(element);
                        }
                    }));
            } catch (Throwable t) {
                System.err.println("MethodTrace: " + name + ": " + t);
                return null;
            }
        }

        private record Start(int id) implements CodeTransform {
            @Override
            public void atStart(CodeBuilder b) {
                b.loadConstant(id).invokestatic(SELF, "hit", HIT);
            }

            @Override
            public void accept(CodeBuilder b, CodeElement e) {
                b.with(e);
            }
        }
    }
}
