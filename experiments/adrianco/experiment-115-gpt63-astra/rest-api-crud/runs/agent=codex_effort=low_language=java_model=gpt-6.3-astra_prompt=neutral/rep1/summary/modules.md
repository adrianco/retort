# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| Books.java | Spring Boot app + REST controller for a book collection, backed by H2 via JdbcClient | `Books`, `main()`, `list`, `get`, `create`, `replace`, `delete`, `health` |
| BooksTest.java | `@SpringBootTest` + MockMvc integration tests against the API | 4 test methods: `lifecycle`, `filter`, `validation`, `health` |
| pom.xml | Maven build (Spring Boot 3.5.16 parent, web/jdbc/validation/h2), single-file src/test layout | build config |
| README.md | Setup and run instructions (JDK 17, Maven) + sample curl requests | docs |
