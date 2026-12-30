import java.util.Date;

// Test file excluded from production-only custom rules via `exclude` globs.
public class PaymentServiceTest {
    void verifyCurrency(String currency) {
        if (currency == "USD") {
            Date now = new Date();
            assert now != null;
        }
    }
}
