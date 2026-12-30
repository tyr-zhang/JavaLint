package com.example.ceb;

import java.util.Date;

@interface Service {}
@interface Transactional {}
class ObjectMapper {}

@Service
public class LoanDisburseService {
    @Transactional
    private void writeRecord(Integer amount) {
        ObjectMapper mapper = new ObjectMapper();
        if (amount == 0) {
            System.out.println("zero amount");
        }
    }

    @Transactional
    public void submitWithDeclarativeTx() {
        Date now = new Date();
    }
}
