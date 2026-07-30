public enum Colors {
    RED("red", 0xFF0000),
    GREEN("green", 0x00FF00) {
        @Override
        public boolean bright() {
            return true;
        }
    },
    BLUE("blue", 0x0000FF);

    private final String label;

    private final int rgb;

    Colors(String label, int rgb) {
        this.label = label;
        this.rgb = rgb;
    }

    public boolean bright() {
        return false;
    }

    public String label() {
        return label;
    }
}
