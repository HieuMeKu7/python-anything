    private static void load(String unused) throws Exception {
        Class<?> owner = Class.forName("__OWNER__", false, PythonAnythingDriver.class.getClassLoader());
        Method method = owner.getDeclaredMethod("__METHOD__", Integer.class);
        if (!Modifier.isPublic(owner.getModifiers()) || !Modifier.isFinal(owner.getModifiers())
                || owner.isInterface() || !Modifier.isStatic(method.getModifiers())
                || !Modifier.isPublic(method.getModifiers()) || method.isBridge() || method.isSynthetic()
                || method.isVarArgs() || method.getTypeParameters().length != 0
                || method.getGenericReturnType() != Integer.class
                || !java.util.Arrays.equals(method.getGenericParameterTypes(), new Type[]{Integer.class})
                || java.util.Arrays.stream(owner.getMethods())
                   .filter(m -> m.getName().equals("__METHOD__")).count() != 1) {
            throw new IllegalStateException("expected one static (Integer) -> Integer method");
        }
        if (__REPLAY__) {
            if (owner.getDeclaredFields().length != 0
                    || !owner.getProtectionDomain().getCodeSource().getLocation().equals(
                        PythonAnythingDriver.class.getProtectionDomain().getCodeSource().getLocation())) {
                throw new IllegalStateException("Kotlin replay must use the generated wrapper");
            }
        } else {
            java.lang.reflect.Field instance = owner.getDeclaredField("INSTANCE");
            if (instance.getType() != owner || !Modifier.isStatic(instance.getModifiers())
                    || java.util.Arrays.stream(owner.getDeclaredMethods()).anyMatch(
                        m -> m.getName().equals("__METHOD__$default"))
                    || java.util.Arrays.stream(method.getDeclaredAnnotations()).noneMatch(
                        a -> a.annotationType().getName().equals("kotlin.jvm.JvmStatic"))) {
                throw new IllegalStateException("expected a Kotlin object with @JvmStatic");
            }
        }
        METHODS.put("__METHOD__", method);
    }

    private static boolean boxedArg(List<?> args) {
        if (args == null || args.size() != 1) return false;
        Object arg = args.get(0);
        return arg == null || (arg instanceof Long n && n >= Integer.MIN_VALUE && n <= Integer.MAX_VALUE);
    }
