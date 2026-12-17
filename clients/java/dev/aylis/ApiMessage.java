package dev.aylis;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Map;

/** Uma mensagem de uma rota que fica aberta. */
public final class ApiMessage {
    /** O texto ({@code null}: a mensagem é binária). */
    public final String text;
    public final byte[] data;
    public final String event;
    public final String id;

    private ApiMessage(String text, byte[] data, String event, String id) {
        this.text = text;
        this.data = data;
        this.event = event;
        this.id = id;
    }

    public ApiMessage(String text) {
        this(text, null, "", "");
    }

    public ApiMessage(byte[] data) {
        this(null, data, "", "");
    }

    public static ApiMessage json(Object value) {
        return new ApiMessage(Aylis.Json.write(ApiValues.plain(value)));
    }

    /** A mesma mensagem com o nome do evento. */
    public ApiMessage withEvent(String event) {
        return new ApiMessage(text, data, event, id);
    }

    public ApiMessage withId(String id) {
        return new ApiMessage(text, data, event, id);
    }

    /** O JSON que chegou (um {@code Map}); o que não for um objeto JSON é um 400. */
    @SuppressWarnings("unchecked")
    public Map<String, Object> read() {
        try {
            return (Map<String, Object>) Aylis.Json.parse(text != null ? text : new String(data, StandardCharsets.UTF_8));
        } catch (RuntimeException e) {
            throw ApiError.badRequest("A mensagem não está no formato esperado");
        }
    }

    /** Um {@code ApiMessage}, um texto, bytes ou um valor, que vai em JSON. */
    static Map<String, Object> from(Object value) {
        ApiMessage m = value instanceof ApiMessage a ? a : value instanceof String s ? new ApiMessage(s) : value instanceof byte[] b ? new ApiMessage(b) : json(value);
        Map<String, Object> out = m.data != null ? Aylis.obj("base64", Base64.getEncoder().encodeToString(m.data)) : Aylis.obj("text", m.text);
        out.put("event", m.event);
        out.put("id", m.id);
        return out;
    }
}
