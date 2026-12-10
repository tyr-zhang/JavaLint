# insecure-deserialization

`ObjectInputStream.readObject()` reconstructs whatever class the byte
stream names — attacker-controlled input becomes a gadget-chain vector
(the InvokerTransformer class of exploits). Prefer JSON/protobuf with
schema validation; if Java serialization is unavoidable, validate with a
strict look-ahead filter (ObjectInputFilter).

Type-free approximation: javalint flags `readObject()` calls; custom
classes with an unrelated `readObject` method are rare — suppress with a
comment if that is you.

## Bad

```java
Order order = (Order) new ObjectInputStream(socket.getInputStream()).readObject();
```

## Good

```java
Order order = jsonMapper.readValue(bytes, Order.class);
```
