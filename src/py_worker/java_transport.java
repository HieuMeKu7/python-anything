package pythonanything;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.*;
import java.util.concurrent.*;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Java 17+ scalar transport. Paths are supplied explicitly by a trusted harness. */
public final class JvmWorker {
    private JvmWorker() {}
    public static final class Failure extends RuntimeException {
        public final String kind;
        Failure(String kind, String message) { super(message); this.kind = kind; }
    }
    private static Failure bad(String why) { return new Failure("protocol", why); }
    private static final Set<String> REMOTE = Set.of("import", "protocol", "bridge", "port");
    private static final ExecutorService IO = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "python-stdio"); t.setDaemon(true); return t;
    });
    private static Process process;
    private static InputStream input;
    private static OutputStream output;
    private static long seq;
    private static int max;
    static { Runtime.getRuntime().addShutdownHook(new Thread(JvmWorker::close)); }

    private static int setting(String key, int fallback) {
        String raw = System.getenv("PYTHON_ANYTHING_" + key);
        if (raw == null) return fallback;
        try {
            int n = Integer.parseInt(raw);
            if (n > 0 || (n == 0 && "CALL_MS".equals(key))) return n;
        } catch (NumberFormatException ignored) {}
        throw bad("expected positive " + key);
    }

    // P4 replies for this statically restricted slice are flat JSON scalars.
    // Validate punctuation, exact primitive type and duplicate keys, not just a parsed map.
    private static final Pattern FIELD = Pattern.compile(
        "\\s*\"([a-z_]+)\"\\s*:\\s*(null|-?(?:0|[1-9][0-9]*+)|\"(?:[^\"\\\\\\x00-\\x1f]++|\\\\(?:[\"\\\\/bfnrt]|u[0-9a-fA-F]{4}))*+\")\\s*([,}])");
    static Map<String,Object> parse(String line) {
        if (!line.startsWith("{")) throw bad("object expected");
        Matcher m = FIELD.matcher(line);
        Map<String,Object> out = new HashMap<>();
        int pos = 1;
        while (true) {
            if (!m.region(pos, line.length()).lookingAt() || out.containsKey(m.group(1)))
                throw bad("invalid or duplicate field");
            out.put(m.group(1), PythonAnythingJson.parse(m.group(2)));
            pos = m.end();
            if ("}".equals(m.group(3))) break;
        }
        if (pos != line.length()) throw bad("trailing bytes");
        return out;
    }

    private static Map<String,Object> frame() throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        for (int n = 0; n < max; n++) {
            int b = input.read();
            if (b < 0) throw new Failure("exited", "worker closed stdout");
            if (b == '\n') return parse(bytes.toString(StandardCharsets.US_ASCII));
            if (b > 127) throw bad("expected the ASCII JSON p4 writer");
            bytes.write(b);
        }
        throw new Failure("reply-size", "worker reply too long");
    }

    private static Map<String,Object> exchange(long id, Map<String,Object> request) throws IOException {
        String text = PythonAnythingJson.write(request) + "\n";
        output.write(text.getBytes(StandardCharsets.UTF_8)); output.flush();
        Map<String,Object> reply = frame();
        if (!Long.valueOf(id).equals(reply.get("id"))) throw bad("reply id");
        if (reply.containsKey("failure")) {
            if (!reply.keySet().equals(Set.of("id", "failure", "error"))
                    || !(reply.get("failure") instanceof String k) || !REMOTE.contains(k)
                    || !(reply.get("error") instanceof String message)) throw bad("failure shape");
            throw new Failure(k, message);
        }
        return reply;
    }

    private static <T> T bounded(Callable<T> f, int ms) {
        Future<T> work = IO.submit(f);
        try { return ms == 0 ? work.get() : work.get(ms, TimeUnit.MILLISECONDS); }
        catch (TimeoutException e) { throw new Failure("timeout","worker deadline"); }
        catch (InterruptedException e) {
            Thread.currentThread().interrupt(); throw new Failure("interrupted","I/O interrupted");
        } catch (ExecutionException e) {
            if (e.getCause() instanceof Failure failure) throw failure;
            throw new Failure(e.getCause() instanceof IOException ? "exited" : "protocol",
                              e.getCause().toString());
        } finally { work.cancel(true); }
    }

    private static void start() {
        max = setting("MAX_REPLY_BYTES", 128 * 1024 * 1024);
        Path py = Path.of(Objects.requireNonNull(System.getenv("PYTHON_ANYTHING_PYTHON")));
        Path worker = Path.of(Objects.requireNonNull(System.getProperty("python-anything.worker")));
        if (!py.isAbsolute() || !worker.isAbsolute()) throw bad("absolute paths required");
        ProcessBuilder b = new ProcessBuilder(py.toString(), "-I", "-S", worker.toString(), "--stdio");
        b.directory(worker.getParent().getParent().toFile());
        b.redirectError(ProcessBuilder.Redirect.DISCARD);
        b.environment().clear();
        try {
            process = b.start();
            input = new BufferedInputStream(process.getInputStream());
            output = process.getOutputStream();
        } catch (IOException e) { throw new Failure("start", e.toString()); }
        bounded(() -> {
            if (!frame().equals(Map.of("ready", 1L))) throw bad("ready");
            if (!exchange(0, Map.of("id",0,"ping",true)).equals(Map.of("id",0L,"ok","pong")))
                throw bad("ping");
            return null;
        }, setting("START_MS", 15000));
    }

    public static synchronized int call(String fn, String arg) {
        Map<String,Object> r;
        try {
            if (process == null) start();
            long id = ++seq;
            r = bounded(() -> exchange(id, Map.of("id",id,"fn",fn,"args",Collections.singletonList(arg))),
                       setting("CALL_MS", 120000));
            if (r.containsKey("stdout")) {
                if (!(r.remove("stdout") instanceof String printed)) throw bad("stdout");
                System.out.print(printed);
            }
            if (r.keySet().equals(Set.of("id","ok"))) {
                Object v = r.get("ok");
                if (!(v instanceof Long n) || n < Integer.MIN_VALUE || n > Integer.MAX_VALUE)
                    throw new Failure("bridge", "not a signed 32-bit integer");
                return n.intValue();
            }
            if (!r.keySet().equals(Set.of("id","error","error_type"))
                    || !"IllegalArgumentException".equals(r.get("error_type"))
                    || !(r.get("error") instanceof String)) throw bad("application shape");
        } catch (Failure f) { close(); throw f; }
          catch (RuntimeException e) { close(); throw new Failure("bridge", e.toString()); }
        // The sole allowed application throw is outside all I/O and codec handlers.
        throw new IllegalArgumentException((String)r.get("error"));
    }
    public static synchronized void close() {
        if (process == null) return;
        process.destroyForcibly();
        try { process.waitFor(2, TimeUnit.SECONDS); }
        catch (InterruptedException e) { Thread.currentThread().interrupt(); }
        finally { process = null; }
    }
}
