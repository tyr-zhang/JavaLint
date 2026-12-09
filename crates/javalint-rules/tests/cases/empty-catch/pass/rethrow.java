public class Rethrow {
    void run() {
        try {
            process();
        } catch (RuntimeException e) {
            throw new IllegalStateException(e);
        }
    }

    void process() {}
}
