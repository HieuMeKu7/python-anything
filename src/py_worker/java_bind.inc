    private static void bind(Class<?> owner, String name) {
        Method found = null;
        for (Method m : owner.getMethods()) {
            if (!m.getName().equals(name)) continue;
            if (found != null || m.getDeclaringClass() != owner || !Modifier.isStatic(m.getModifiers())
                    || !Modifier.isPublic(m.getModifiers()) || m.isBridge() || m.isSynthetic()
                    || m.isVarArgs() || m.getTypeParameters().length != 0
                    || m.getGenericReturnType() != int.class
                    || !java.util.Arrays.equals(m.getGenericParameterTypes(), new Type[]{String.class})) {
                throw new IllegalStateException("ambiguous or unsupported Java method: " + name);
            }
            found = m;
        }
        if (found == null || METHODS.putIfAbsent(name, found) != null) {
            throw new IllegalStateException("missing or duplicate Java method: " + name);
        }
    }

    private static void load(String unused) throws Exception {
        Class<?> owner = Class.forName("__OWNER__", false, PythonAnythingDriver.class.getClassLoader());
        if (!Modifier.isPublic(owner.getModifiers()) || owner.isInterface()) {
            throw new IllegalStateException("expected a public Java class");
        }
__BIND__
    }


    private static boolean stringArg(List<?> args) {
        if (args == null || args.size() != 1) return false;
        Object arg = args.get(0);
        if (arg instanceof String) return true;
        if (!(arg instanceof Map<?,?> m) || m.size() != 1
                || !(m.get("$utf16") instanceof List<?> units)) return false;
        for (Object u : units) {
            if (!(u instanceof Long n) || n < 0 || n > 65535) return false;
        }
        return true;
    }
