package brsoccer;

import java.io.IOException;
import java.nio.file.Path;

/** Shares one load of the real dataset across test classes. */
final class TestData {

    private static Repository repository;

    private TestData() {
    }

    static synchronized Repository repository() {
        if (repository == null) {
            try {
                repository = Repository.load(Path.of("data", "kaggle"));
            } catch (IOException e) {
                throw new IllegalStateException("Dataset must be present under data/kaggle", e);
            }
        }
        return repository;
    }
}
