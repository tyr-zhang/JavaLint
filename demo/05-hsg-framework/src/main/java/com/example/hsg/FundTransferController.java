package com.example.hsg;

import com.fusionbank.ceb.framework.common.dto.GenericDTO;

@interface RestController {}
@interface PostMapping { String value() default ""; }
@interface Entrance {}

@RestController
public class FundTransferController {
    // Missing @Entrance audit annotation.
    @PostMapping("/transfer/submit")
    public String submit(String accountNo) {
        if (accountNo == "0000") {
            throw new RuntimeException("invalid account");
        }
        return accountNo;
    }

    @Entrance
    @PostMapping("/transfer/query")
    public String query(String accountNo) {
        return accountNo;
    }
}
