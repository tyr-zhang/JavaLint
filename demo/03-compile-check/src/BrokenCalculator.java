/**
 * Demonstrates two-phase compile + lint (`compile.enabled = true`).
 * Run: javalint demo/03-compile-check
 */
public class BrokenCalculator {
    public int add(Integer a, int b) {
        if (a == 0) {
            System.out.println("zero");
        }
        // Real compile error caught by javac: incompatible types
        String sum = a + b;
        return b;
    }
}
