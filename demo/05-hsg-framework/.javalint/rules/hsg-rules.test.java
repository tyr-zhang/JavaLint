// rule: hsg-no-ceb-import, hsg-controller-require-entrance, hsg-no-private-transactional, hsg-transactional-require-rollback-for, hsg-no-feign-in-transactional, hsg-no-private-async, hsg-use-kont-exception, hsg-no-string-equality
import com.fusionbank.ceb.framework.common.exception.CebException; // expect: hsg-no-ceb-import

@interface RestController {}
@interface PostMapping { String value() default ""; }
@interface Entrance {}
@interface Transactional { Class<?>[] rollbackFor() default {}; }
@interface Async {}
class CoreFeignClient {
    void post() {}
}

@RestController
class HsgControllerFixture {
    @PostMapping("/bad") // expect: hsg-controller-require-entrance
    public void missingEntrance() {}

    @Entrance
    @PostMapping("/ok")
    public void withEntrance() {}
}

class HsgServiceFixture {
    private CoreFeignClient coreFeignClient;

    @Transactional(rollbackFor = Exception.class) // expect: hsg-no-private-transactional
    private void privateTx() {}

    @Transactional // expect: hsg-transactional-require-rollback-for
    public void txCallingCore(String acctNo) {
        if (acctNo == "000") {} // expect: hsg-no-string-equality
        coreFeignClient.post(); // expect: hsg-no-feign-in-transactional
        throw new RuntimeException("fail"); // expect: hsg-use-kont-exception
    }

    @Async // expect: hsg-no-private-async
    private void badAsync() {}

    @Async
    public void goodAsync() {}
}
