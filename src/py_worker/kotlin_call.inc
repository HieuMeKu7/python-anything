    public static synchronized Integer call(String fn, Integer arg) {
        try {
            if (process == null) start();
            long id = ++seq;
            Map<String,Object> r = bounded(() -> exchange(id, Map.of(
                    "id", id, "fn", fn, "args", Collections.singletonList(arg))), setting("CALL_MS", 120000));
            if (r.containsKey("stdout")) {
                if (!(r.remove("stdout") instanceof String printed)) throw bad("stdout");
                System.out.print(printed);
            }
            if (!r.keySet().equals(Set.of("id", "ok"))) throw bad("expected a boxed Kotlin Int?");
            Object v = r.get("ok");
            if (v == null) return null;
            if (!(v instanceof Long n) || n < Integer.MIN_VALUE || n > Integer.MAX_VALUE)
                throw new Failure("bridge", "not a signed 32-bit integer");
            return n.intValue();
        } catch (Failure f) { close(); throw f; }
          catch (RuntimeException e) { close(); throw new Failure("bridge", e.toString()); }
    }
