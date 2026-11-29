package io.github.iamcaominhtien.kakemono;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Finding and loading the JNI library: the platform names, the cache, each way of loading it. */
class NativeTest {
    private static final Path LIBRARY = Path.of(System.getProperty("kakemono.library.path"));

    @Test
    void platformsAndFilesAreNamedAsTheNativeArtifacts() {
        String platform = Native.platform();
        assertTrue(platform.matches("(linux|linux-musl|macos|windows)-(x86_64|aarch64)"), platform);
        assertEquals("kakemono_jni.dll", Native.fileName("windows-x86_64"));
        assertEquals("libkakemono_jni.dylib", Native.fileName("macos-aarch64"));
        assertEquals("libkakemono_jni.so", Native.fileName("linux-musl-x86_64"));
        // This JVM is not on musl (CI and development run on glibc).
        assertEquals(platform.startsWith("linux-musl"), Native.isMusl());
    }

    @Test
    void theLibraryIsCopiedOnceAndADamagedCopyIsReplaced(@TempDir Path cache) throws IOException {
        String before = System.getProperty("kakemono.cache.dir");
        System.setProperty("kakemono.cache.dir", cache.toString());
        try {
            byte[] data = "not really a library".getBytes(StandardCharsets.UTF_8);
            Path first = Native.extract(new ByteArrayInputStream(data), "linux-x86_64", "libkakemono_jni.so");
            assertTrue(first.startsWith(cache), first.toString());
            assertArrayEquals(data, Files.readAllBytes(first));
            long modified = Files.getLastModifiedTime(first).toMillis();
            Path again = Native.extract(new ByteArrayInputStream(data), "linux-x86_64", "libkakemono_jni.so");
            assertEquals(first, again);
            assertEquals(modified, Files.getLastModifiedTime(again).toMillis());
            Files.writeString(first, "damaged");
            Path repaired = Native.extract(new ByteArrayInputStream(data), "linux-x86_64", "libkakemono_jni.so");
            assertArrayEquals(data, Files.readAllBytes(repaired));
            // Other bytes go to a folder of their own.
            Path other = Native.extract(new ByteArrayInputStream(new byte[] {1, 2}), "linux-x86_64", "libkakemono_jni.so");
            assertNotEquals(first.getParent(), other.getParent());
            assertEquals(cache, Native.cacheDir());
        } finally {
            if (before == null) {
                System.clearProperty("kakemono.cache.dir");
            } else {
                System.setProperty("kakemono.cache.dir", before);
            }
        }
    }

    @Test
    void aJvmLoadsTheLibraryFromTheClassPath(@TempDir Path dir) throws Exception {
        String platform = Native.platform();
        Path resource = dir.resolve("classes/io/github/iamcaominhtien/kakemono/native/" + platform)
                .resolve(Native.fileName(platform));
        Files.createDirectories(resource.getParent());
        Files.copy(LIBRARY, resource);
        Result result = java(dir, List.of("-Dkakemono.cache.dir=" + dir.resolve("cache")),
                dir.resolve("classes").toString());
        assertEquals(0, result.code, result.errors);
        assertEquals(Document.version(), result.output.strip());
        try (var copies = Files.walk(dir.resolve("cache"))) {
            assertEquals(1, copies.filter(path -> path.endsWith(Native.fileName(platform))).count());
        }
    }

    @Test
    void aJvmLoadsTheLibraryFromItsLibraryPath(@TempDir Path dir) throws Exception {
        Result result = java(dir, List.of("-Djava.library.path=" + LIBRARY.getParent()), null);
        assertEquals(0, result.code, result.errors);
        assertEquals(Document.version(), result.output.strip());
    }

    @Test
    void aJvmWithoutTheLibrarySaysWhichArtifactToAdd(@TempDir Path dir) throws Exception {
        Result result = java(dir, List.of("-Djava.library.path=" + dir), null);
        assertNotEquals(0, result.code);
        assertTrue(result.errors.contains("io.github.iamcaominhtien:kakemono-native (classifier " + Native.platform()),
                result.errors);
    }

    /** The exit code, standard output and error output of a JVM. */
    private record Result(int code, String output, String errors) {}

    /**
     * Runs {@link LoadCheck} in a JVM of its own, with this one's class path (and {@code extra}
     * before it) but without {@code kakemono.library.path}; with this JVM's JaCoCo agent, if any.
     */
    private static Result java(Path dir, List<String> properties, String extra) throws Exception {
        List<String> command = new ArrayList<>();
        command.add(Path.of(System.getProperty("java.home"), "bin", "java").toString());
        for (String argument : ManagementFactory.getRuntimeMXBean().getInputArguments()) {
            if (argument.startsWith("-javaagent:") && argument.contains("jacoco")) {
                command.add(argument);
            }
        }
        command.addAll(properties);
        command.add("-cp");
        // Surefire runs the tests from a jar that only names the class path.
        String classPath = System.getProperty("surefire.test.class.path", System.getProperty("java.class.path"));
        command.add(extra == null ? classPath : extra + java.io.File.pathSeparator + classPath);
        command.add(LoadCheck.class.getName());
        Path errors = dir.resolve("errors.txt");
        Process process = new ProcessBuilder(command).directory(dir.toFile()).redirectError(errors.toFile()).start();
        String output = new String(process.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
        assertTrue(process.waitFor(60, TimeUnit.SECONDS), "the JVM did not end");
        return new Result(process.exitValue(), output, Files.readString(errors));
    }
}
