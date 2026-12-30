package com.example.hsg;

@interface Service {}
@interface Transactional { Class<?>[] rollbackFor() default {}; }
@interface Async {}

class CoreFeignClient {
    void debit(String accountNo) {}
}

@Service
public class FundTransferService {
    private CoreFeignClient coreFeignClient;

    @Transactional
    public void executeTransfer(String accountNo) {
        coreFeignClient.debit(accountNo);
    }

    @Async
    private void sendReceiptAsync(String accountNo) {
        System.out.println("receipt: " + accountNo);
    }
}
