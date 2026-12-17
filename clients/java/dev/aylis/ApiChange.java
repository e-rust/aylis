package dev.aylis;

import java.util.LinkedHashMap;
import java.util.Map;

/** Um registro de um {@code ApiTable} prestes a ser gravado. */
public final class ApiChange {
    public final String table;
    /** {@code insert}, {@code update} ou {@code delete}. */
    public final String kind;
    public final Map<String, Object> key;
    /** O registro como está no banco (vazio numa inclusão). */
    public final Map<String, Object> before;
    /** O que vai ser gravado: a função muda, tira e acrescenta à vontade. */
    public final Map<String, Object> after;

    ApiChange(Map<?, ?> value) {
        table = ApiValues.string(value.get("table"));
        kind = ApiValues.string(value.get("kind"));
        key = copy(value.get("key"));
        before = copy(value.get("old"));
        after = copy(value.get("new"));
    }

    private static Map<String, Object> copy(Object value) {
        Map<String, Object> out = new LinkedHashMap<>();
        if (value instanceof Map<?, ?> m) m.forEach((k, v) -> out.put(String.valueOf(k), v));
        return out;
    }

    /** O valor da coluna depois de gravar. */
    public Object value(String column) {
        return after.containsKey(column) ? after.get(column) : before.get(column);
    }
}
