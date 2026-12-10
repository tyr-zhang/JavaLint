# foreach-no-add-remove

Do not call `add` / `remove` / `clear` on the collection being iterated by
a foreach loop (Alibaba manual, mandatory): the iterator detects the
structural modification and throws ConcurrentModificationException.
Use `iterator.remove()` or `collection.removeIf(...)`.

## Bad

```java
for (Order order : orders) {
    if (order.isPaid()) {
        orders.remove(order);   // ConcurrentModificationException
    }
}
```

## Good

```java
orders.removeIf(Order::isPaid);
```
