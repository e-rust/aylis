package dev.aylis;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Function;

/** A base do cliente gerado de uma API ({@code src/clients}). Os pedidos vão pelo HttpClient do form,
 *  com o {@code baseUrl}, os limites e a credencial dele. */
public abstract class ApiBase {
    private final Aylis.AylisComponent http;
    private final String keyHeader;

    protected ApiBase(Aylis.AylisComponent http, String keyHeader) {
        this.http = http;
        this.keyHeader = keyHeader;
    }

    /** Manda o token em todos os pedidos deste HttpClient. */
    public void signIn(String token) {
        credential("Authorization", "Bearer " + token);
    }

    /** Esquece a credencial. */
    public void signOut() {
        credential("Authorization", null);
        if (keyHeader != null) credential(keyHeader, null);
    }

    protected void credential(String header, String value) {
        http.aylis.call("api_credential", Aylis.obj("target", http.id, "header", header, "value", value));
    }

    protected void passwordCredential(String user, String password) {
        http.aylis.call("api_credential", Aylis.obj("target", http.id, "user", user, "password", password));
    }

    protected Object callJson(String method, String path, Map<String, Object> parts) {
        return Aylis.Json.parse(readText(http.aylis.apiCall(http, method, path, parts).get("body")));
    }

    protected void callDone(String method, String path, Map<String, Object> parts) {
        http.aylis.apiCall(http, method, path, parts);
    }

    protected ApiReply callRaw(String method, String path, Map<String, Object> parts) {
        parts.put("bytes", true);
        Map<String, Object> reply = http.aylis.apiCall(http, method, path, parts);
        Map<String, String> headers = new LinkedHashMap<>();
        if (reply.get("headers") instanceof Map<?, ?> m) m.forEach((k, v) -> headers.put(String.valueOf(k), readText(v)));
        return new ApiReply((int) readInt(reply.get("status")), headers, Base64.getDecoder().decode(readText(reply.get("body"))));
    }

    protected String callSave(String method, String path, String file, Map<String, Object> parts) {
        parts.put("save_to", file);
        return readText(http.aylis.apiCall(http, method, path, parts).get("file"));
    }

    protected void openSocket(Aylis.AylisComponent socket, String path, Map<String, Object> parts) {
        parts.put("socket", socket.id);
        parts.put("key_header", keyHeader);
        http.aylis.apiCall(http, "GET", path, parts);
    }

    protected void openEvents(Aylis.AylisComponent events, String path, Map<String, Object> parts) {
        parts.put("events", events.id);
        http.aylis.apiCall(http, "GET", path, parts);
    }

    // A leitura e a escrita dos valores: um campo que veio null fica com o valor vazio.

    protected static String readText(Object v) {
        return v == null ? "" : v.toString();
    }

    protected static long readInt(Object v) {
        return v instanceof Number n ? n.longValue() : 0;
    }

    protected static double readFloat(Object v) {
        return v instanceof Number n ? n.doubleValue() : 0;
    }

    protected static boolean readBool(Object v) {
        return Boolean.TRUE.equals(v);
    }

    protected static <T> List<T> readList(Object v, Function<Object, T> read) {
        List<T> out = new ArrayList<>();
        if (v instanceof List<?> list) list.forEach(one -> out.add(read.apply(one)));
        return out;
    }

    /** {@code null} continua {@code null}. */
    protected static <T> T orNull(Object v, Function<Object, T> read) {
        return v == null ? null : read.apply(v);
    }

    protected static <T> List<Object> writeList(List<T> list, Function<T, Object> write) {
        if (list == null) return null;
        List<Object> out = new ArrayList<>();
        list.forEach(one -> out.add(write.apply(one)));
        return out;
    }

    /** Sem os campos que ficaram sem valor. */
    protected static Map<String, Object> compact(Map<String, Object> values) {
        values.values().removeIf(v -> v == null);
        return values;
    }

    protected static String writeDate(LocalDate v) {
        return v == null ? null : v.toString();
    }

    protected static String writeBytes(byte[] body) {
        return Base64.getEncoder().encodeToString(body);
    }
}
