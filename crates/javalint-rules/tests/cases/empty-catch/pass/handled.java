import java.io.IOException;

public class Handled {
    void run() {
        try {
            process();
        } catch (IOException e) {
            log(e);
        }
    }

    void log(Exception e) {}
    void process() throws IOException {}
}
