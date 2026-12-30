import java.util.HashMap;
import java.util.Map;

@interface Transactional {}

/**
 * Sample file containing common mistakes in AI-generated Java code.
 * Run: javalint --format compact demo/01-quickstart
 */
public class OrderService {
    static Map<String, String> cache = new HashMap<>();

    @Transactional
    private void placeOrder(String status, Integer retryCount) throws InterruptedException {
        if (status == "PAID") {
            System.out.println("already paid");
        }
        if (retryCount == 3) {
            Thread.sleep(500);
        }
        String sql = "SELECT * FROM orders WHERE status = '" + status + "'";
        try {
            execute(sql);
        } catch (Exception e) {
        }
    }

    private void execute(String sql) {}
}
