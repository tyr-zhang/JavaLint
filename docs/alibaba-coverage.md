# Alibaba Java Coding Guidelines coverage

javalint's `alibaba` preset implements the syntax-checkable items of the
[Alibaba Java Coding Guidelines](https://alibaba.github.io/Alibaba-Java-Coding-Guidelines/).
Severity mapping: manual 【强制】 → `error`, 【推荐】 → `warning` (each rule's
default severity).

Usage:

```bash
javalint --select alibaba src/
```

```toml
# .javalint/javalint.toml
select = ["alibaba"]
```

## Covered items

### 命名规约 (naming)

| Manual item | Rule |
|---|---|
| 【强制】类名 UpperCamelCase | `class-name-pascal-case` |
| 【强制】方法/变量名 lowerCamelCase | `method-name-camel-case`, `variable-name-camel-case` |
| 【强制】常量 UPPER_SNAKE_CASE | `constant-name-upper-snake-case` |
| 【强制】POJO 布尔属性不加 is 前缀 | `boolean-pojo-no-is-prefix` |
| 【强制】包名全小写 | `package-name-lowercase` |
| 【强制】抽象类名 Abstract/Base 开头 | `abstract-class-prefix` |
| 【强制】异常类名以 Exception 结尾 | `exception-class-suffix` |

### 格式规约 (style)

| Manual item | Rule |
|---|---|
| 【强制】大括号必须使用（即使单行） | `braces-required` |
| 【强制】双斜线注释后一个空格 | 未实现（v1 移除，噪音/价值比不佳） |
| 【强制】单行不超过 120 字符 | `line-too-long` |
| long 字面量大写 L | `long-suffix-uppercase` |
| (基础卫生) 缩进/行尾空白/文件末尾换行 | `indentation-tabs`, `trailing-whitespace`, `missing-newline-at-eof` |

### OOP / 异常 / 控制语句 / 并发 / 集合

| Manual item | Rule |
|---|---|
| 【强制】不要捕获 RuntimeException 及其子类 | `no-catch-runtime-exception` |
| 【强制】不允许直接抛出 Exception/RuntimeException/Throwable | `throw-generic-exception` |
| 【强制】捕获异常要处理，不能吞掉 | `empty-catch` |
| 【强制】异常必须走日志框架 | `no-print-stack-trace`, `system-out-print` |
| 【强制】equals 重写必须同时重写 hashCode | `equals-without-hashcode` |
| 【强制】POJO 必须重写 toString（Lombok 豁免） | `pojo-tostring-required` |
| 【强制】Object 方法重写必须加 @Override | `missing-override-annotation` |
| 【强制】常量放 equals 左侧防 NPE | `equals-constant-first` |
| 【强制】switch 必须有 default | `switch-without-default` |
| 【推荐】控制语句嵌套不超过 3 层（近似） | `deep-nesting` |
| 【强制】不允许 Executors 创建线程池 | `thread-pool-not-executors` |
| 【强制】不允许直接 new Thread | `thread-create-directly` |
| 【强制】foreach 内不得 add/remove 集合元素 | `foreach-no-add-remove` |
| 【推荐】循环内字符串拼接用 StringBuilder（字面量近似） | `string-concat-in-loop` |
| 【推荐】集合初始化指定大小 | `collection-initial-size` |
| 【强制】类必须有 Javadoc 含 @author | 未实现（v1 移除，噪音过大；可用 p3c 补充） |
| 死代码（间接相关） | `unused-import`, `unused-local-variable`, `unused-private-field` |

## Not covered (by design)

These manual sections need capabilities javalint v1 deliberately does not
have (type resolution, dataflow, cross-file analysis) or are not
code-checkable at all:

- 命名缩写审查、service/dao 方法命名约定（语义层面）
- POJO 包装类型强制、POJO 不设默认值、序列化 serialVersionUID（需要类型/结构判定）
- 通过实例访问静态成员、过时类/方法调用（需要成员解析）
- 集合并发修改的完整数据流分析（已有语法近似）
- 注释覆盖率、日志保留策略、事务/锁语义
- 单元测试、安全规约（脱敏/注入上下文）、MySQL、工程结构章节

Teams needing full-manual coverage should pair javalint with Alibaba's own
p3c (PMD-based) tooling; javalint covers the fast, low-noise, syntax-level
slice of the manual with zero JVM dependency.
