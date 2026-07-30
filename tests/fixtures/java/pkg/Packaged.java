package pkg;

public class Packaged {
    public static class Inner {
        public String describe() {
            return Packaged.class.getName();
        }
    }
}
