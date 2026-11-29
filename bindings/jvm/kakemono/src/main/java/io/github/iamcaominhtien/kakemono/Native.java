package io.github.iamcaominhtien.kakemono;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.time.Duration;
import java.util.Locale;
import java.util.Properties;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * The native methods of kakemono, and the loading of its JNI library.
 *
 * <p>The library is found, in order:
 * <ol>
 *   <li>at the path of the system property {@code kakemono.library.path};
 *   <li>on the class path, at {@code /io/github/iamcaominhtien/kakemono/native/<platform>/<file>}
 *       (the JAR {@code kakemono-native-<version>-<platform>.jar} of each GitHub release holds
 *       it), copied once to a cache folder named by its content ({@code kakemono.cache.dir}, by
 *       default the user's cache), since a library cannot be loaded from inside a JAR;
 *   <li>in that cache folder, when a release JAR names the library's SHA-256 ({@link #MANIFEST})
 *       and a copy with that SHA-256 is there;
 *   <li>downloaded once from the GitHub release of this version (the same JAR), unless {@code
 *       kakemono.native.download} is {@code false}; {@code kakemono.native.url} replaces the
 *       address of the folder that holds the JARs ({@code {version}} in it is replaced). The
 *       library is loaded only when its SHA-256 is the one this JAR names;
 *   <li>by {@link System#loadLibrary} ({@code kakemono_jni} on {@code java.library.path}).
 * </ol>
 * The native libraries are not on Maven Central, whose publishing limits are far smaller than
 * the eight of them (about 120 MB a version).
 * The platform is {@code linux-x86_64}, {@code linux-aarch64}, {@code linux-musl-x86_64},
 * {@code linux-musl-aarch64}, {@code macos-x86_64}, {@code macos-aarch64},
 * {@code windows-x86_64} or {@code windows-aarch64}.
 */
final class Native {
    /** The version of the native methods this class declares. */
    private static final int ABI_VERSION = 2;

    /**
     * The release manifest, written by the Bindings release workflow: {@code version=<version>},
     * then {@code <platform>=<SHA-256 of its library>} for each platform. A development build
     * has none, and then downloads nothing.
     */
    static final String MANIFEST = "/io/github/iamcaominhtien/kakemono/native/natives.properties";

    /** The folder of the GitHub release that holds the native JARs. */
    static final String RELEASE_URL = "https://github.com/iamcaominhtien/kakemono/releases/download/v{version}/";

    /** The largest native JAR or library a download accepts. */
    private static final long MAX_DOWNLOAD_BYTES = 512L << 20;

    static {
        load();
        int abi = abiVersion();
        if (abi != ABI_VERSION) {
            throw new UnsatisfiedLinkError(
                    "kakemono's JNI library has ABI " + abi + ", this JAR needs " + ABI_VERSION);
        }
    }

    private Native() {}

    /** The platform name of this JVM, as the native artifacts are named. */
    static String platform() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
        String cpu;
        if (arch.equals("amd64") || arch.equals("x86_64") || arch.equals("x64")) {
            cpu = "x86_64";
        } else if (arch.equals("aarch64") || arch.equals("arm64")) {
            cpu = "aarch64";
        } else {
            cpu = arch;
        }
        if (os.startsWith("windows")) {
            return "windows-" + cpu;
        }
        if (os.startsWith("mac") || os.startsWith("darwin")) {
            return "macos-" + cpu;
        }
        if (os.startsWith("linux")) {
            return (isMusl() ? "linux-musl-" : "linux-") + cpu;
        }
        return os.replace(' ', '_') + "-" + cpu;
    }

    /**
     * Whether this JVM runs on musl (Alpine): its own libraries are mapped from musl's loader.
     * (A file {@code /lib/ld-musl-*} alone is not enough: Debian can install musl beside glibc.)
     */
    static boolean isMusl() {
        try {
            String maps = Files.readString(Paths.get("/proc/self/maps"));
            return maps.contains("/ld-musl-") || maps.contains("/libc.musl-");
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }

    /** The file name of the JNI library on this platform. */
    static String fileName(String platform) {
        if (platform.startsWith("windows")) {
            return "kakemono_jni.dll";
        }
        if (platform.startsWith("macos")) {
            return "libkakemono_jni.dylib";
        }
        return "libkakemono_jni.so";
    }

    /** Loads the JNI library (see the class comment). */
    private static void load() {
        String path = System.getProperty("kakemono.library.path", "");
        if (!path.isEmpty()) {
            System.load(Paths.get(path).toAbsolutePath().toString());
            return;
        }
        String platform = platform();
        String file = fileName(platform);
        try (InputStream in = Native.class.getResourceAsStream("/" + entryName(platform, file))) {
            if (in != null) {
                System.load(extract(in, platform, file).toString());
                return;
            }
        } catch (IOException e) {
            throw linkError("cannot copy kakemono's JNI library out of its JAR: " + e, e);
        }
        String version = releaseManifest().getProperty("version", "");
        String why = loadFromRelease(platform, file);
        if (why == null) {
            return;
        }
        try {
            System.loadLibrary("kakemono_jni");
        } catch (UnsatisfiedLinkError e) {
            throw linkError(
                    "kakemono's JNI library for " + platform + " was not found, and " + why + ". Put "
                            + nativeJar(version.isEmpty() ? "<version>" : version, platform)
                            + " (on the project's GitHub releases) on the class path, or set"
                            + " -Dkakemono.library.path to the library",
                    e);
        }
    }

    /**
     * Loads the library of this JAR's release ({@link #MANIFEST}) from the cache, else from its
     * download: null when it is loaded, else why it is not.
     */
    private static String loadFromRelease(String platform, String file) {
        Properties manifest = releaseManifest();
        String digest = manifest.getProperty(platform, "");
        String version = manifest.getProperty("version", "");
        if (digest.isEmpty() || version.isEmpty()) {
            return "this JAR names no library for it (a development build)";
        }
        Path cached = cached(cacheDir(), platform, file, digest);
        if (cached != null) {
            System.load(cached.toString());
            return null;
        }
        if ("false".equals(System.getProperty("kakemono.native.download", ""))) {
            return "-Dkakemono.native.download=false";
        }
        URI uri = nativeUri(System.getProperty("kakemono.native.url", ""), version, platform);
        try {
            System.load(download(uri, cacheDir(), platform, file, digest).toString());
            return null;
        } catch (IOException | RuntimeException e) {
            return "its download failed: " + e.getMessage();
        }
    }

    /** The path of the library inside a native JAR, without a leading slash. */
    static String entryName(String platform, String file) {
        return "io/github/iamcaominhtien/kakemono/native/" + platform + "/" + file;
    }

    /** The file name of the native JAR of {@code platform}. */
    static String nativeJar(String version, String platform) {
        return "kakemono-native-" + version + "-" + platform + ".jar";
    }

    /** The release manifest ({@link #MANIFEST}), empty when this JAR has none. */
    static Properties releaseManifest() {
        Properties manifest = new Properties();
        try (InputStream in = Native.class.getResourceAsStream(MANIFEST)) {
            if (in != null) {
                manifest.load(in);
            }
        } catch (IOException e) {
            manifest.clear();
        }
        return manifest;
    }

    /**
     * The address of the native JAR of {@code platform}: in the folder {@code base} (by default
     * {@link #RELEASE_URL}), where {@code {version}} is replaced by the version.
     */
    static URI nativeUri(String base, String version, String platform) {
        String folder = (base.isEmpty() ? RELEASE_URL : base).replace("{version}", version);
        if (!folder.endsWith("/")) {
            folder += "/";
        }
        return URI.create(folder).resolve(nativeJar(version, platform));
    }

    /**
     * The copy of the library in {@code cache}, where {@link #extract} puts it, if it is there
     * with the SHA-256 {@code digest}; else null.
     */
    static Path cached(Path cache, String platform, String file, String digest) {
        Path target = cache.resolve("kakemono-" + digest.substring(0, Math.min(32, digest.length())))
                .resolve(platform)
                .resolve(file);
        try {
            if (Files.isRegularFile(target) && sha256(Files.readAllBytes(target)).equals(digest)) {
                return target;
            }
        } catch (IOException e) {
            return null;
        }
        return null;
    }

    /**
     * Downloads the native JAR at {@code uri} (through the JVM's proxy settings, following
     * redirects), takes the library out of it, and copies it to {@code cache} as {@link #extract}
     * does, but only when its SHA-256 is {@code digest}.
     */
    static Path download(URI uri, Path cache, String platform, String file, String digest) throws IOException {
        HttpClient client = HttpClient.newBuilder()
                .followRedirects(HttpClient.Redirect.NORMAL)
                .proxy(ProxySelector.getDefault())
                .connectTimeout(Duration.ofSeconds(30))
                .build();
        HttpRequest request = HttpRequest.newBuilder(uri).timeout(Duration.ofMinutes(10)).GET().build();
        HttpResponse<InputStream> response;
        try {
            response = client.send(request, HttpResponse.BodyHandlers.ofInputStream());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted while downloading " + uri, e);
        }
        try (InputStream body = response.body()) {
            if (response.statusCode() != 200) {
                throw new IOException("HTTP " + response.statusCode() + " for " + uri);
            }
            byte[] data = library(body, uri, entryName(platform, file));
            String got = sha256(data);
            if (!got.equals(digest)) {
                throw new IOException("the library of " + uri + " has the SHA-256 " + got + ", not " + digest);
            }
            return extract(new ByteArrayInputStream(data), cache, platform, file);
        }
    }

    /** The bytes of the entry {@code name} of the JAR {@code jar}, downloaded from {@code uri}. */
    private static byte[] library(InputStream jar, URI uri, String name) throws IOException {
        ZipInputStream zip = new ZipInputStream(jar);
        for (ZipEntry entry = zip.getNextEntry(); entry != null; entry = zip.getNextEntry()) {
            if (entry.getName().equals(name)) {
                byte[] data = zip.readNBytes((int) MAX_DOWNLOAD_BYTES + 1);
                if (data.length > MAX_DOWNLOAD_BYTES) {
                    throw new IOException(name + " is larger than " + MAX_DOWNLOAD_BYTES + " bytes");
                }
                return data;
            }
        }
        throw new IOException(uri + " holds no " + name);
    }

    /** An {@link UnsatisfiedLinkError} with a cause. */
    private static UnsatisfiedLinkError linkError(String message, Throwable cause) {
        UnsatisfiedLinkError error = new UnsatisfiedLinkError(message);
        error.initCause(cause);
        return error;
    }

    /**
     * Copies the library to {@code <cache>/kakemono-<sha256>/<platform>/<file>}, named by its
     * content: a file already there is loaded only when its bytes are the same, and the folder
     * is the user's own ({@code rwx------} where the file system has POSIX permissions). A copy
     * is written next to it, then renamed into place, so that processes starting together never
     * load a half-written file; when the rename fails (Windows, a library another process has
     * loaded), the copy itself is loaded.
     */
    static Path extract(InputStream in, String platform, String file) throws IOException {
        return extract(in, cacheDir(), platform, file);
    }

    /** {@link #extract(InputStream, String, String)} into the cache folder {@code cache}. */
    static Path extract(InputStream in, Path cache, String platform, String file) throws IOException {
        byte[] data = in.readAllBytes();
        String digest = sha256(data);
        Path dir = cache.resolve("kakemono-" + digest.substring(0, 32)).resolve(platform);
        Path target = dir.resolve(file);
        if (Files.isRegularFile(target) && sha256(Files.readAllBytes(target)).equals(digest)) {
            return target;
        }
        createPrivateDirectories(dir);
        Path partial = Files.createTempFile(dir, file, ".part");
        Files.write(partial, data);
        return moveIntoPlace(partial, target) ? target : partial;
    }

    /** Renames {@code partial} to {@code target}, atomically where it can: whether it could. */
    private static boolean moveIntoPlace(Path partial, Path target) {
        try {
            Files.move(partial, target, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            return true;
        } catch (AtomicMoveNotSupportedException e) {
            return moveReplacing(partial, target);
        } catch (IOException e) {
            return false;
        }
    }

    /** Renames {@code partial} to {@code target}, replacing it: whether it could. */
    private static boolean moveReplacing(Path partial, Path target) {
        try {
            Files.move(partial, target, StandardCopyOption.REPLACE_EXISTING);
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    /**
     * The cache folder: {@code kakemono.cache.dir}, else the user's cache ({@code
     * $XDG_CACHE_HOME}, {@code ~/.cache}, {@code %LOCALAPPDATA%}), else the temporary folder.
     */
    static Path cacheDir() {
        String dir = System.getProperty("kakemono.cache.dir", "");
        if (!dir.isEmpty()) {
            return Paths.get(dir);
        }
        String xdg = System.getenv("XDG_CACHE_HOME");
        if (xdg != null && !xdg.isEmpty()) {
            return Paths.get(xdg);
        }
        String local = System.getenv("LOCALAPPDATA");
        if (local != null && !local.isEmpty()) {
            return Paths.get(local);
        }
        String home = System.getProperty("user.home", "");
        if (!home.isEmpty() && Files.isDirectory(Paths.get(home))) {
            return Paths.get(home, ".cache");
        }
        return Paths.get(System.getProperty("java.io.tmpdir"));
    }

    /** Makes {@code dir} and its parents, readable and writable by this user only. */
    private static void createPrivateDirectories(Path dir) throws IOException {
        if (Files.isDirectory(dir)) {
            return;
        }
        try {
            Files.createDirectories(dir, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
        } catch (UnsupportedOperationException e) {
            Files.createDirectories(dir);
        }
    }

    /** The SHA-256 of {@code data}, in hexadecimal. */
    private static String sha256(byte[] data) {
        try {
            byte[] hash = MessageDigest.getInstance("SHA-256").digest(data);
            StringBuilder hex = new StringBuilder();
            for (byte b : hash) {
                hex.append(String.format("%02x", b));
            }
            return hex.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    static native int abiVersion();

    static native String version();

    static native int addFont(byte[] data);

    // The calls that convert take the native token {@code cancel} (0 for none) and a time limit
    // {@code timeoutMs} (0 for none).

    static native long openData(byte[] data, String options, long cancel, double timeoutMs);

    static native long openPath(String path, String options, long cancel, double timeoutMs);

    static native long openUrl(String url, String options, long cancel, double timeoutMs);

    static native long openArxiv(String id, String options, long cancel, double timeoutMs);

    static native void free(long handle);

    static native String format(long handle);

    static native int pageCount(long handle);

    static native byte[] title(long handle);

    static native String[] warnings(long handle);

    /** {@code { byte[] text (UTF-8) or null, byte[] data or null, String[] paths, byte[][] files }}. */
    static native Object[] render(long handle, String target, String options, long cancel, double timeoutMs);

    /** For each chunk: {@code { Integer id, byte[] text, Integer tokens, byte[] title or null,
     * String[] section, int[] blocks, int[] pages }}. */
    static native Object[] chunks(long handle, String options, long cancel, double timeoutMs);

    /** A new native token: a child of {@code parent} unless it is 0, timing out after {@code timeoutMs} unless it is 0. */
    static native long cancelNew(long parent, double timeoutMs);

    static native void cancelCancel(long token);

    /** 0, 4 (cancelled) or 5 (timed out). */
    static native int cancelState(long token);

    static native void cancelFree(long token);
}
