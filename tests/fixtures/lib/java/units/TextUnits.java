package units;

public final class TextUnits {
    public static int width(String text) {
        if (text.isEmpty()) throw new IllegalArgumentException("empty text is not allowed");
        return text.length();
    }

    public static int firstUnit(String text) {
        if (text.isEmpty()) throw new IllegalArgumentException("empty text is not allowed");
        return text.charAt(0);
    }
}
