// rule: ceb-no-hsg-import, ceb-controller-api-boundary, ceb-no-private-transactional, ceb-prefer-tx-helper, ceb-use-ceb-exception, ceb-use-json-helper, ceb-no-legacy-date, ceb-no-string-equality
import com.hisunglobal.hbs.common.exception.KontException; // expect: ceb-no-hsg-import
import java.util.Date; // expect: ceb-no-legacy-date

@interface RestController {}
@interface InnerApi {}
@interface Transactional {}
class ObjectMapper {}

@RestController // expect: ceb-controller-api-boundary
class MissingBoundaryController {}

@RestController
@InnerApi
class GoodBoundaryController {}

class CebServiceFixture {
    @Transactional // expect: ceb-no-private-transactional
    private void privateTx() {}

    @Transactional // expect: ceb-prefer-tx-helper
    public void declarativeTx(String code) {
        if (code == "OK") {} // expect: ceb-no-string-equality
        if (code == null) {}
        ObjectMapper mapper = new ObjectMapper(); // expect: ceb-use-json-helper
        throw new RuntimeException("boom"); // expect: ceb-use-ceb-exception
    }
}
