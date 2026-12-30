// rule: no-string-eq, no-self-comparison, no-private-transactional, no-http-in-tx, no-legacy-date
import java.util.Date; // expect: no-legacy-date

@interface Transactional {}
class RestTemplate {
    String getForObject(String url) { return ""; }
}

class TeamRulesFixture {
    private RestTemplate restTemplate;

    @Transactional // expect: no-private-transactional
    private void badPrivateTx(String state, int count) {
        if (state == "OPEN") {} // expect: no-string-eq
        if (state == null) {}
        if (count == count) {} // expect: no-self-comparison
        restTemplate.getForObject("https://api.example.com"); // expect: no-http-in-tx
    }

    public void cleanMethod(String state, int count) {
        if (state.equals("OPEN")) {}
        if (count == 1) {}
        restTemplate.getForObject("https://api.example.com");
    }
}
