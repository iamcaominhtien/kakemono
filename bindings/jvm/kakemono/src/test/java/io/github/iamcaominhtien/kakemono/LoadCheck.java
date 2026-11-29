package io.github.iamcaominhtien.kakemono;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Writes the version of the JNI library, loaded as {@link Native} finds it, to the file {@code
 * args[0]} (run in a JVM of its own by {@link NativeTest}).
 */
final class LoadCheck {
    private LoadCheck() {
        // Only main.
    }

    public static void main(String[] args) throws IOException {
        Files.writeString(Path.of(args[0]), Document.version());
    }
}
