# xxe-unsafe-xml

DocumentBuilderFactory / SAXParserFactory / XMLInputFactory instances that
do not disable external entities allow XXE: attacker-supplied XML reads
files, performs SSRF, or exfiltrates data through DOCTYPE entities. Call
`setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)`
(or equivalent factory settings) before parsing.

Type-free approximation: javalint checks that the enclosing method
mentions `setFeature`; a precise per-parser dataflow check is out of scope.

## Bad

```java
Document doc = DocumentBuilderFactory.newInstance()
    .newDocumentBuilder().parse(input);
```

## Good

```java
DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
Document doc = f.newDocumentBuilder().parse(input);
```
