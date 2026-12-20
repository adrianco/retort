package collection;

import org.junit.jupiter.api.Test;
import org.springframework.beans.factory.annotation.Autowired;
import org.springframework.boot.test.autoconfigure.web.servlet.AutoConfigureMockMvc;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.test.web.servlet.MockMvc;
import org.springframework.transaction.annotation.Transactional;
import static org.springframework.test.web.servlet.request.MockMvcRequestBuilders.*;
import static org.springframework.test.web.servlet.result.MockMvcResultMatchers.*;

@SpringBootTest(properties="spring.datasource.url=jdbc:h2:mem:tests")
@AutoConfigureMockMvc
@Transactional
class BooksTest {
    @Autowired MockMvc mvc;
    static final String DATA = """
        {"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"001"}
        """;

    String create(String data) throws Exception {
        return mvc.perform(post("/books").contentType("application/json").content(data))
                .andExpect(status().isCreated()).andExpect(jsonPath("$.id").isNumber())
                .andReturn().getResponse().getHeader("Location");
    }

    @Test void lifecycle() throws Exception {
        String path = create(DATA);
        mvc.perform(get(path)).andExpect(status().isOk())
                .andExpect(jsonPath("$.year").value(1965)).andExpect(jsonPath("$.isbn").value("001"));
        mvc.perform(put(path).contentType("application/json").content(DATA.replace("Dune","Dune Messiah")))
                .andExpect(status().isOk());
        mvc.perform(get(path)).andExpect(jsonPath("$.title").value("Dune Messiah"));
        mvc.perform(delete(path)).andExpect(status().isNoContent());
        mvc.perform(get(path)).andExpect(status().isNotFound());
        mvc.perform(delete(path)).andExpect(status().isNotFound());
        mvc.perform(put(path).contentType("application/json").content(DATA)).andExpect(status().isNotFound());
    }

    @Test void filter() throws Exception {
        create(DATA);
        create("{\"title\":\"Emma\",\"author\":\"Jane Austen\"}");
        mvc.perform(get("/books")).andExpect(jsonPath("$.length()").value(2));
        mvc.perform(get("/books").param("author","Jane Austen"))
                .andExpect(jsonPath("$.length()").value(1)).andExpect(jsonPath("$[0].title").value("Emma"));
    }

    @Test void validation() throws Exception {
        mvc.perform(post("/books").contentType("application/json").content("{\"author\":\"A\"}"))
                .andExpect(status().isBadRequest());
        mvc.perform(put(create(DATA)).contentType("application/json").content(DATA.replace("Frank Herbert"," ")))
                .andExpect(status().isBadRequest());
    }

    @Test void health() throws Exception {
        mvc.perform(get("/health")).andExpect(status().isOk()).andExpect(jsonPath("$.status").value("UP"));
    }
}
