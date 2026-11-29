package io.github.iamcaominhtien.kakemono;

/** Prints the version of the JNI library, loaded as {@link Native} finds it (run by {@link NativeTest}). */
final class LoadCheck {
    private LoadCheck() {
        // Only main.
    }

    public static void main(String[] args) {
        System.out.println(Document.version());
    }
}
