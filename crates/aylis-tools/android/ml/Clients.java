// Gerado pelo Aylis: os detectores do ML Kit, guardados entre um pedido e outro.
package dev.aylis.ml;

import java.io.Closeable;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Criar um detector carrega o modelo (dezenas de ms a segundos), e o que segue um objeto só
 * lembra dele no mesmo detector: os últimos quatro ficam guardados pelas opções.
 */
final class Clients {
    interface Maker<T> {
        T make() throws Exception;
    }

    private static final LinkedHashMap<String, Closeable> OPEN = new LinkedHashMap<String, Closeable>(8, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Closeable> oldest) {
            return size() > 4;
        }
    };

    private Clients() {}

    @SuppressWarnings("unchecked")
    static <T extends Closeable> T get(Call call, String item, Maker<T> maker) throws Exception {
        String key = item + call.request;
        synchronized (OPEN) {
            Closeable client = OPEN.get(key);
            if (client == null) {
                client = maker.make();
                OPEN.put(key, client);
            }
            return (T) client;
        }
    }
}
