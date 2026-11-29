package io.github.iamcaominhtien.kakemono;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.concurrent.TimeUnit;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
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
        byte[] data = "not really a library".getBytes(StandardCharsets.UTF_8);
        Path first = Native.extract(new ByteArrayInputStream(data), cache, "linux-x86_64", "libkakemono_jni.so");
        assertTrue(first.startsWith(cache), first.toString());
        assertArrayEquals(data, Files.readAllBytes(first));
        long modified = Files.getLastModifiedTime(first).toMillis();
        Path again = Native.extract(new ByteArrayInputStream(data), cache, "linux-x86_64", "libkakemono_jni.so");
        assertEquals(first, again);
        assertEquals(modified, Files.getLastModifiedTime(again).toMillis());
        Files.writeString(first, "damaged");
        Path repaired = Native.extract(new ByteArrayInputStream(data), cache, "linux-x86_64", "libkakemono_jni.so");
        assertArrayEquals(data, Files.readAllBytes(repaired));
        // Other bytes go to a folder of their own.
        Path other = Native.extract(new ByteArrayInputStream(new byte[] {1, 2}), cache, "linux-x86_64", "libkakemono_jni.so");
        assertNotEquals(first.getParent(), other.getParent());
        assertTrue(Native.cacheDir().isAbsolute() || Native.cacheDir().getNameCount() > 0);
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
        assertEquals(Document.version(), result.output);
        try (var copies = Files.walk(dir.resolve("cache"))) {
            assertEquals(1, copies.filter(path -> path.endsWith(Native.fileName(platform))).count());
        }
    }

    @Test
    void aJvmLoadsTheLibraryFromItsLibraryPath(@TempDir Path dir) throws Exception {
        Result result = java(dir, List.of("-Djava.library.path=" + LIBRARY.getParent()), null);
        assertEquals(0, result.code, result.errors);
        assertEquals(Document.version(), result.output);
    }

    @Test
    void aJvmWithoutTheLibrarySaysWhichJarToAdd(@TempDir Path dir) throws Exception {
        // A release build would download the library: not here.
        Result result = java(dir, List.of("-Djava.library.path=" + dir, "-Dkakemono.cache.dir=" + dir.resolve("cache"),
                "-Dkakemono.native.download=false"), null);
        assertNotEquals(0, result.code);
        String version = Native.releaseManifest().getProperty("version", "<version>");
        assertTrue(result.errors.contains("kakemono-native-" + version + "-" + Native.platform() + ".jar"), result.errors);
    }

    @Test
    void theNativeJarsAreOnTheGitHubRelease() {
        assertEquals(
                URI.create("https://github.com/iamcaominhtien/kakemono/releases/download/v1.2.3/kakemono-native-1.2.3-linux-x86_64.jar"),
                Native.nativeUri("", "1.2.3", "linux-x86_64"));
        assertEquals(URI.create("https://mirror.example/kakemono/1.2.3/kakemono-native-1.2.3-macos-aarch64.jar"),
                Native.nativeUri("https://mirror.example/kakemono/{version}", "1.2.3", "macos-aarch64"));
        // A development build has no release manifest; a release names every platform's library.
        java.util.Properties manifest = Native.releaseManifest();
        assertTrue(manifest.isEmpty() || manifest.getProperty(Native.platform(), "").matches("[0-9a-f]{64}"),
                manifest.toString());
    }

    @Test
    void aDownloadedLibraryIsKeptOnlyWithItsDigest(@TempDir Path dir) throws Exception {
        byte[] library = "a library".getBytes(StandardCharsets.UTF_8);
        String digest = sha256(library);
        Path cache = dir.resolve("cache");
        assertNull(Native.cached(cache, "linux-x86_64", "libkakemono_jni.so", digest));
        HttpServer server = serve(nativeJar(library, "linux-x86_64", "libkakemono_jni.so"), "/1.0.0/");
        try {
            String base = "http://127.0.0.1:" + server.getAddress().getPort() + "/{version}/";
            URI uri = Native.nativeUri(base, "1.0.0", "linux-x86_64");
            Path got = Native.download(uri, cache, "linux-x86_64", "libkakemono_jni.so", digest);
            assertArrayEquals(library, Files.readAllBytes(got));
            assertEquals(got, Native.cached(cache, "linux-x86_64", "libkakemono_jni.so", digest));

            String wrong = sha256(new byte[] {1});
            IOException mismatch = assertThrows(IOException.class,
                    () -> Native.download(uri, dir.resolve("other"), "linux-x86_64", "libkakemono_jni.so", wrong));
            assertTrue(mismatch.getMessage().contains("SHA-256"), mismatch.getMessage());
            assertTrue(Files.notExists(dir.resolve("other")));

            IOException missing = assertThrows(IOException.class, () -> Native.download(
                    Native.nativeUri(base, "2.0.0", "linux-x86_64"), cache, "linux-x86_64", "libkakemono_jni.so", digest));
            assertTrue(missing.getMessage().contains("HTTP 404"), missing.getMessage());

            IOException absent = assertThrows(IOException.class,
                    () -> Native.download(uri, cache, "linux-x86_64", "other.so", digest));
            assertTrue(absent.getMessage().contains("holds no"), absent.getMessage());
        } finally {
            server.stop(0);
        }
        // A damaged copy is not loaded.
        Files.writeString(Native.cached(cache, "linux-x86_64", "libkakemono_jni.so", digest), "damaged");
        assertNull(Native.cached(cache, "linux-x86_64", "libkakemono_jni.so", digest));
    }

    @Test
    void aJvmDownloadsTheLibraryOfItsReleaseOnce(@TempDir Path dir) throws Exception {
        String platform = Native.platform();
        byte[] library = Files.readAllBytes(LIBRARY);
        Path manifest = dir.resolve("classes" + Native.MANIFEST);
        Files.createDirectories(manifest.getParent());
        Files.writeString(manifest, "version=9.9.9\n" + platform + "=" + sha256(library) + "\n");
        String classes = dir.resolve("classes").toString();
        String cache = "-Dkakemono.cache.dir=" + dir.resolve("cache");
        String noLibraryPath = "-Djava.library.path=" + dir;

        Result offline = java(dir, List.of(cache, noLibraryPath, "-Dkakemono.native.download=false"), classes);
        assertNotEquals(0, offline.code);
        assertTrue(offline.errors.contains("kakemono-native-9.9.9-" + platform + ".jar"), offline.errors);

        HttpServer server = serve(nativeJar(library, platform, Native.fileName(platform)), "/9.9.9/");
        String url = "-Dkakemono.native.url=http://127.0.0.1:" + server.getAddress().getPort() + "/{version}/";
        try {
            Result first = java(dir, List.of(cache, noLibraryPath, url), classes);
            assertEquals(0, first.code, first.errors);
            assertEquals(Document.version(), first.output);
        } finally {
            server.stop(0);
        }
        // From the cache, without the server.
        Result again = java(dir, List.of(cache, noLibraryPath, url), classes);
        assertEquals(0, again.code, again.errors);
        assertEquals(Document.version(), again.output);
    }

    /** A native JAR holding {@code library} for {@code platform}. */
    private static byte[] nativeJar(byte[] library, String platform, String file) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            zip.putNextEntry(new ZipEntry("META-INF/MANIFEST.MF"));
            zip.write("Manifest-Version: 1.0\n".getBytes(StandardCharsets.UTF_8));
            zip.putNextEntry(new ZipEntry(Native.entryName(platform, file)));
            zip.write(library);
        }
        return bytes.toByteArray();
    }

    /** A local HTTP server: {@code jar} at every path under {@code prefix}, 404 elsewhere. */
    private static HttpServer serve(byte[] jar, String prefix) throws IOException {
        HttpServer server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        server.createContext("/", exchange -> {
            boolean found = exchange.getRequestURI().getPath().startsWith(prefix);
            exchange.sendResponseHeaders(found ? 200 : 404, found ? jar.length : -1);
            try (OutputStream out = exchange.getResponseBody()) {
                if (found) {
                    out.write(jar);
                }
            }
        });
        server.start();
        return server;
    }

    private static String sha256(byte[] data) throws NoSuchAlgorithmException {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(data));
    }

    /** The exit code of a JVM, the version it wrote, and its error output. */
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
        Path version = dir.resolve("version.txt");
        command.add(LoadCheck.class.getName());
        command.add(version.toString());
        Path errors = dir.resolve("errors.txt");
        Process process = new ProcessBuilder(command).directory(dir.toFile()).redirectError(errors.toFile()).start();
        process.getInputStream().transferTo(java.io.OutputStream.nullOutputStream());
        assertTrue(process.waitFor(60, TimeUnit.SECONDS), "the JVM did not end");
        String written = Files.isRegularFile(version) ? Files.readString(version) : "";
        return new Result(process.exitValue(), written, Files.readString(errors));
    }
}
