public class CommentOnly {
    void run() {
        try {
            process();
        } catch (RuntimeException e) {
            // intentionally ignored
        }
    }

    void process() {}
}
