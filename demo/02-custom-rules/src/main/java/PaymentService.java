import java.util.Date;

@interface Transactional {}

class RestTemplate {
    String getForObject(String url) { return "ok"; }
}

public class PaymentService {
    private RestTemplate restTemplate;

    @Transactional
    private void charge(String currency, int amount) {
        if (currency == "USD") {
            // javalint:ignore system-out-print -- demo inline warning suppression
            System.out.println("Charging USD");
        }
        if (amount == amount) {
            restTemplate.getForObject("https://pay.example.com");
        }
    }
}
