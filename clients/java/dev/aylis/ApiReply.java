package dev.aylis;

import java.nio.charset.StandardCharsets;
import java.util.Map;

/** A resposta de uma rota como veio: o status, os cabeçalhos (em minúsculas) e os bytes. */
public record ApiReply(int status, Map<String, String> headers, byte[] body) {
    public String text() {
        return new String(body, StandardCharsets.UTF_8);
    }
}
