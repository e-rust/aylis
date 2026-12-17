package dev.aylis;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** A recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outra exceção é um 500,
 *  e o texto dela fica só no log. */
public final class ApiError extends RuntimeException {
    /** Um parâmetro errado, com o motivo. */
    public record Field(String field, String message) {}

    public final int status;
    public final transient List<Field> fields = new ArrayList<>();
    /** Só para o log. */
    public final String detail;
    /** Em quantos segundos vale tentar de novo ({@code null}: não diz). */
    public Long retryAfter;
    private final String text;

    public ApiError(int status, String message) {
        this(status, message, "");
    }

    public ApiError(int status, String message, String detail) {
        super(message.isEmpty() ? detail : message);
        this.status = status;
        this.text = message;
        this.detail = detail;
    }

    public static ApiError badRequest(String message) {
        return new ApiError(400, message);
    }

    /** Um parâmetro errado. */
    public static ApiError invalid(String field, String message) {
        ApiError error = new ApiError(400, message);
        error.fields.add(new Field(field, message));
        return error;
    }

    public static ApiError unauthorized() {
        return new ApiError(401, "Não autorizado");
    }

    public static ApiError forbidden() {
        return new ApiError(403, "Sem permissão");
    }

    public static ApiError notFound(String what) {
        return new ApiError(404, what + " não encontrado");
    }

    public static ApiError conflict(String message) {
        return new ApiError(409, message);
    }

    public static ApiError notImplemented() {
        return new ApiError(501, "Rota ainda não implementada");
    }

    Map<String, Object> toJson() {
        List<Object> pairs = new ArrayList<>();
        for (Field f : fields) pairs.add(List.of(f.field(), f.message()));
        return Aylis.obj("status", status, "message", text, "fields", pairs, "detail", detail, "retry_after", retryAfter);
    }

    static ApiError from(Map<?, ?> value) {
        ApiError error = new ApiError((int) ApiValues.whole(value.get("status")), ApiValues.string(value.get("message")), ApiValues.string(value.get("detail")));
        if (value.get("retry_after") instanceof Number n) error.retryAfter = n.longValue();
        if (value.get("fields") instanceof List<?> pairs) {
            for (Object pair : pairs) {
                if (pair instanceof List<?> p && p.size() == 2) error.fields.add(new Field(ApiValues.string(p.get(0)), ApiValues.string(p.get(1))));
            }
        }
        return error;
    }
}
