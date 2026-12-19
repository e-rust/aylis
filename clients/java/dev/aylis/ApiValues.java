package dev.aylis;

import java.lang.reflect.InvocationTargetException;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui. O que não veio é
 *  {@code null}. */
public final class ApiValues {
    private final ApiContext ctx;
    public final Map<String, Object> values;

    ApiValues(ApiContext ctx, Map<String, Object> values) {
        this.ctx = ctx;
        this.values = values;
    }

    public String text(String name) {
        Object v = values.get(name);
        return v == null ? null : v.toString();
    }

    public Long integer(String name) {
        return values.get(name) instanceof Number n ? n.longValue() : null;
    }

    public Double number(String name) {
        return values.get(name) instanceof Number n ? n.doubleValue() : null;
    }

    public Boolean bool(String name) {
        return (Boolean) values.get(name);
    }

    public LocalDate date(String name) {
        String text = text(name);
        return text == null ? null : LocalDate.parse(text.substring(0, 10));
    }

    @SuppressWarnings("unchecked")
    public List<Object> list(String name) {
        return (List<Object>) values.get(name);
    }

    @SuppressWarnings("unchecked")
    public Map<String, Object> object(String name) {
        return (Map<String, Object>) values.get(name);
    }

    public List<ApiFile> files(String name) {
        List<ApiFile> out = new ArrayList<>();
        if (values.get(name) instanceof List<?> list) {
            for (Object v : list) out.add(new ApiFile(ctx, name, out.size(), (Map<?, ?>) v));
        }
        return out;
    }

    public ApiFile file(String name) {
        List<ApiFile> all = files(name);
        return all.isEmpty() ? null : all.get(0);
    }

    /** Os campos de um objeto, para o tipo gerado dele ({@code null}: não veio). */
    @SuppressWarnings("unchecked")
    public ApiValues fields(String name) {
        return values.get(name) instanceof Map<?, ?> m ? new ApiValues(ctx, (Map<String, Object>) m) : null;
    }

    /** Os campos de cada objeto de uma lista ({@code null}: não veio). */
    @SuppressWarnings("unchecked")
    public List<ApiValues> fieldsList(String name) {
        if (!(values.get(name) instanceof List<?> list)) return null;
        List<ApiValues> out = new ArrayList<>();
        for (Object v : list) out.add(new ApiValues(ctx, (Map<String, Object>) v));
        return out;
    }

    static String string(Object value) {
        return value == null ? "" : value.toString();
    }

    static long whole(Object value) {
        return value instanceof Number n ? n.longValue() : 0;
    }

    /** O valor só com o que o JSON tem: um {@code record} vira objeto, e uma data, texto. */
    static Object plain(Object value) {
        if (value == null || value instanceof String || value instanceof Number || value instanceof Boolean) return value;
        if (value instanceof Map<?, ?> m) {
            Map<String, Object> out = new LinkedHashMap<>();
            m.forEach((k, v) -> out.put(String.valueOf(k), plain(v)));
            return out;
        }
        if (value instanceof Iterable<?> items) {
            List<Object> out = new ArrayList<>();
            items.forEach(v -> out.add(plain(v)));
            return out;
        }
        if (value instanceof Object[] items) return plain(java.util.Arrays.asList(items));
        if (value instanceof Record record) {
            Map<String, Object> out = new LinkedHashMap<>();
            for (var part : record.getClass().getRecordComponents()) {
                var read = part.getAccessor();
                // Um record que não é público (o de dentro da classe das rotas).
                read.setAccessible(true);
                try {
                    out.put(part.getName(), plain(read.invoke(record)));
                } catch (IllegalAccessException | InvocationTargetException e) {
                    throw new IllegalArgumentException("não consegui ler o campo " + part.getName(), e);
                }
            }
            return out;
        }
        return value.toString();
    }
}
