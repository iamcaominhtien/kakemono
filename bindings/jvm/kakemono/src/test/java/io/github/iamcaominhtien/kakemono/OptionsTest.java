package io.github.iamcaominhtien.kakemono;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** Every option is written under the name the other bindings use; outputs and errors as values. */
class OptionsTest {
    @Test
    void everyOptionIsWrittenUnderItsName() {
        assertEquals("{\"maxTokens\":256,\"tokenizer\":\"cl100k_base\"}",
                new ChunkOptions().maxTokens(256).tokenizer("cl100k_base").toJson());
        assertEquals("{\"equations\":\"image\",\"scale\":2.0,\"imageDir\":\"img\"}",
                new DocxOptions().equations(Equations.IMAGE).scale(2).imageDir("img").toJson());
        assertEquals("{\"equations\":\"mathml\",\"scale\":3.0,\"maxMathWidthEm\":30.0,\"cover\":false,\"modified\":\"2024-01-01T00:00:00Z\"}",
                new EpubOptions().equations(Equations.MATHML).scale(3).maxMathWidthEm(30).cover(false)
                        .modified("2024-01-01T00:00:00Z").toJson());
        assertEquals("{\"mode\":\"hard\",\"equations\":\"image\",\"scale\":1.5,\"pageImage\":\"svg-only\",\"embedFonts\":false,"
                        + "\"inlineImages\":false,\"imageDir\":\"pics\"}",
                new HtmlOptions().mode(Mode.HARD).equations(Equations.IMAGE).scale(1.5).pageImage(PageImage.SVG_ONLY)
                        .embedFonts(false).inlineImages(false).imageDir("pics").toJson());
        assertEquals("{\"equations\":\"image\",\"scale\":2.0,\"imageDir\":\"a\",\"inlineImages\":true}",
                new JsonOptions().equations(Equations.IMAGE).scale(2).imageDir("a").inlineImages(true).toJson());
        assertEquals("{\"equations\":\"image\",\"scale\":2.0,\"imageDir\":\"a\"}",
                new LatexOptions().equations(Equations.IMAGE).scale(2).imageDir("a").toJson());
        assertEquals("{\"mode\":\"medium\",\"equations\":\"image\",\"scale\":2.0,\"imageDir\":\"a\",\"inlineImages\":true}",
                new MarkdownOptions().mode(Mode.MEDIUM).equations(Equations.IMAGE).scale(2).imageDir("a")
                        .inlineImages(true).toJson());
        assertEquals("{\"equations\":\"image\",\"scale\":2.0,\"imageDir\":\"a\",\"layout\":\"book\"}",
                new TypstOptions().equations(Equations.IMAGE).scale(2).imageDir("a").layout(TypstLayout.BOOK).toJson());
        assertEquals("{\"jobs\":1,\"pngCompression\":\"high\",\"content\":\"{}\",\"contentDir\":\"d\"}",
                new OpenOptions().jobs(1).pngCompression(PngCompression.HIGH).content("{}").contentDir("d").toJson());
        // Setting null takes the default again; cancel and timeout are not options of the JSON.
        assertEquals("{}", new StopOptions().cancel(new CancelToken()).timeout(Duration.ofSeconds(1)).timeout(null).toJson());
        assertEquals("{}", new LatexOptions().imageDir("a").imageDir(null).toJson());
        assertEquals("{}", new HtmlOptions().mode(null).equations(null).pageImage(null).toJson());
        assertEquals("{}", new MarkdownOptions().mode(null).equations(null).toJson());
        assertEquals("{}", new TypstOptions().equations(null).layout(null).toJson());
        assertEquals("{}", new OpenOptions().pngCompression(null).toJson());
        assertEquals("{}", new DocxOptions().equations(null).toJson());
        assertEquals("{}", new EpubOptions().equations(null).toJson());
        assertEquals("{}", new JsonOptions().equations(null).toJson());
        assertEquals("{}", new LatexOptions().equations(null).toJson());
    }

    @Test
    void theNamesOfEnumsAreThoseOfTheOtherBindings() {
        assertEquals(List.of("svg", "svg-only", "png"), List.of(PageImage.values()).stream().map(PageImage::value).toList());
        assertEquals(List.of("fast", "balanced", "high"),
                List.of(PngCompression.values()).stream().map(PngCompression::value).toList());
        assertEquals(List.of("auto", "article", "book"),
                List.of(TypstLayout.values()).stream().map(TypstLayout::value).toList());
    }

    @Test
    void contentIsReadFromAFileWithItsFolder(@TempDir Path dir) throws Exception {
        Path json = dir.resolve("edited.json");
        Files.writeString(json, "{\"blocks\":[]}", StandardCharsets.UTF_8);
        String written = new OpenOptions().content(json).toJson();
        assertTrue(written.startsWith("{\"content\":\"{\\\"blocks\\\":[]}\",\"contentDir\":\""), written);
        assertTrue(written.contains(dir.getFileName().toString()), written);
        assertThrows(UncheckedIOException.class, () -> new OpenOptions().content(dir.resolve("missing.json")));
        assertThrows(KakemonoException.class, () -> new HtmlOptions().scale(Double.POSITIVE_INFINITY).toJson());
    }

    @Test
    void errorKindsFollowTheirCodes() {
        assertEquals(KakemonoException.Kind.CANCELLED, new KakemonoException("m", 4).kind());
        assertEquals(KakemonoException.Kind.TIMED_OUT, new KakemonoException("m", 5).kind());
        assertEquals(KakemonoException.Kind.INTERNAL, new KakemonoException("m", 9).kind());
        assertEquals(KakemonoException.Kind.INVALID_ARGUMENT, new KakemonoException("m", 1).kind());
    }

    @Test
    void outputsCompareByContentAndWriteTheirPictures(@TempDir Path dir) throws Exception {
        OutputFile picture = new OutputFile("images/a.png", new byte[] {1, 2, 3});
        assertEquals(picture, new OutputFile("images/a.png", new byte[] {1, 2, 3}));
        assertEquals(picture.hashCode(), new OutputFile("images/a.png", new byte[] {1, 2, 3}).hashCode());
        assertNotEquals(picture, new OutputFile("images/a.png", new byte[] {1, 2}));
        assertNotEquals(picture, new OutputFile("images/b.png", new byte[] {1, 2, 3}));
        assertFalse(picture.equals("images/a.png"));
        assertEquals("OutputFile[path=images/a.png, data=3 bytes]", picture.toString());
        BinaryOutput book = new BinaryOutput(new byte[] {9}, List.of(picture));
        assertEquals(book, new BinaryOutput(new byte[] {9}, List.of(picture)));
        assertEquals(book.hashCode(), new BinaryOutput(new byte[] {9}, List.of(picture)).hashCode());
        assertNotEquals(book, new BinaryOutput(new byte[] {8}, List.of(picture)));
        assertNotEquals(book, new BinaryOutput(new byte[] {9}, List.of()));
        assertFalse(book.equals(picture));
        assertTrue(book.toString().startsWith("BinaryOutput[data=1 bytes, files=[OutputFile[path=images/a.png"));
        book.writeTo(dir.resolve("out/book.epub"));
        assertEquals(9, Files.readAllBytes(dir.resolve("out/book.epub"))[0]);
        assertEquals(3, Files.readAllBytes(dir.resolve("out/images/a.png")).length);
        // A picture path cannot leave the folder of its output.
        OutputFile outside = new OutputFile("../escape.png", new byte[] {1});
        assertThrows(java.io.IOException.class, () -> outside.writeTo(dir.resolve("out")));
        new OutputFile("top.png", new byte[] {1}).writeTo(dir);
        assertTrue(Files.isRegularFile(dir.resolve("top.png")));
    }
}
