package com.example.ceb;

import com.hisunglobal.hbs.framework.data.GenericDTO;

@interface RestController {}
@interface PostMapping { String value() default ""; }

// Missing @InnerApi / @OuterApi / @AdminApi / @XxlJobApi boundary annotation.
@RestController
public class LoanDisburseController {
    @PostMapping("/disburse/submit")
    public String submit(String applyNo) {
        if (applyNo == "TEMP") {
            throw new RuntimeException("invalid applyNo");
        }
        return applyNo;
    }
}
