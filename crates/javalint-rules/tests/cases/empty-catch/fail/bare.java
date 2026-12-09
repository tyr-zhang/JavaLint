public class Bare {
    void run() {
        try {
            process();
        } catch (RuntimeException e) {
        }
    }

    void process() {}
}
