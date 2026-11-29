# kakemono for Java and Kotlin

Convert PDF papers, Word documents (`.docx`, `.doc`), Excel workbooks, PowerPoint presentations, EPUB books and web pages to
Markdown, HTML, Word, LaTeX, Typst, EPUB, editable JSON and chunks for RAG, from the JVM (Java 17+,
Kotlin). The work is done by [kakemono](https://github.com/iamcaominhtien/kakemono), a Rust
library, through JNI.

```xml
<dependency>
  <groupId>io.github.iamcaominhtien</groupId>
  <artifactId>kakemono</artifactId>
  <version>0.20.0</version>
</dependency>
```

The native library of your platform (about 15 MB) is downloaded from the project's GitHub release
the first time kakemono is used, checked against the SHA-256 this JAR holds, and kept in the
user's cache: see [Native library](#native-library) to run offline.

```java
try (Document doc = Document.open(Path.of("paper.pdf"))) {
    doc.toMarkdown().writeTo(Path.of("out/paper.md"));             // and out/images/
    List<Chunk> chunks = doc.toChunks(new ChunkOptions().maxTokens(512));
    byte[] docx = doc.toDocx().data();
    String html = doc.toHtml(new HtmlOptions().mode(Mode.HARD_95)).text();
}
```

```kotlin
Document.open(Path.of("paper.pdf")).use { doc ->
    val md = doc.toMarkdown(MarkdownOptions().mode(Mode.MEDIUM)).text()
}
```

A `Document` is read and analysed once; it can be written from several threads at once, and
`close()` waits for the calls running on it. A conversion blocks its thread (a native call: a
virtual thread stays pinned to its carrier), so run many at once on a bounded pool of platform
threads. Errors are `KakemonoException`s with a `kind()`
(`INVALID_ARGUMENT`, `DOCUMENT`, `INTERNAL`, `CANCELLED`, `TIMED_OUT`). `jobs` (default: one thread per core) is per
document: a server converting several documents at once should set `new OpenOptions().jobs(1)`.

Every call can be stopped from another thread, or after a time limit: give its options a
`CancelToken` (`.cancel(token)`) or a `.timeout(Duration)` (`toPdf` and `analyze` take
`StopOptions`). Once `token.cancel()` is called or the time is up, the call throws soon after
(normally within a page) a `KakemonoException` of kind `CANCELLED` or `TIMED_OUT`; the document
stays usable.

```java
CancelToken token = new CancelToken();          // token.cancel() from any thread
doc.toMarkdown(new MarkdownOptions().cancel(token).timeout(Duration.ofSeconds(30)));
```

## LangChain4j

`io.github.iamcaominhtien:kakemono-langchain4j` adds a `DocumentParser` (Markdown, with `format`,
`title` and `page_count` metadata) and `KakemonoSegments`, chunks as `TextSegment`s with their
`section` and `pages`:

```java
Document doc = FileSystemDocumentLoader.loadDocument(path, new KakemonoDocumentParser());
List<TextSegment> segments = KakemonoSegments.of(path, new ChunkOptions().maxTokens(512));
```

## Native library

Maven Central holds only the Java code: its publishing limits are smaller than one release of the
native libraries (8 platforms, about 120 MB). Each GitHub release holds them instead, one JAR per
platform: `kakemono-native-<version>-<platform>.jar`, for `linux-x86_64`, `linux-aarch64`,
`linux-musl-x86_64`, `linux-musl-aarch64`, `macos-x86_64`, `macos-aarch64`, `windows-x86_64` and
`windows-aarch64`. (Up to 0.22.3 they were also the Maven artifact `kakemono-native`.)

The library is looked for, in order:

1. at `-Dkakemono.library.path` (the library file itself);
2. on the class path: a `kakemono-native-<version>-<platform>.jar` you add there, copied once to
   the cache folder (a library cannot be loaded from inside a JAR);
3. in the cache folder, from an earlier run;
4. downloaded from `https://github.com/iamcaominhtien/kakemono/releases/download/v<version>/`
   (through the JVM's proxy settings), and loaded only when its SHA-256 is the one this JAR
   names. `-Dkakemono.native.url` replaces that folder (a mirror; `{version}` in it is replaced),
   and `-Dkakemono.native.download=false` turns the download off;
5. on `java.library.path`.

The cache folder is `-Dkakemono.cache.dir`, by default the user's cache (`$XDG_CACHE_HOME`,
`~/.cache`, `%LOCALAPPDATA%`): set it when that folder is `noexec`. To run without network (a
container image, a build server), add the platform's JAR to the class path, or download it while
building the image and set `-Dkakemono.library.path`. Build it with
`cargo build --release -p kakemono-jni` in `bindings/`; `mvn verify` here tests with it.
