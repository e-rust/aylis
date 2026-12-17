package dev.aylis;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Por que um pedido a uma API não deu certo. O {@code getMessage()} já serve para o usuário. */
public final class ApiFault extends RuntimeException {
    /** Um campo recusado, com o motivo. */
    public record Field(String field, String message) {}

    /** O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo). */
    public final int status;
    public final transient List<Field> fields = new ArrayList<>();
    /** O corpo da resposta, como veio. */
    public final String body;

    ApiFault(Map<String, Object> fault) {
        super(ApiBase.readText(fault.get("message")));
        status = (int) ApiBase.readInt(fault.get("status"));
        body = ApiBase.readText(fault.get("body"));
        if (fault.get("fields") instanceof List<?> list) {
            for (Object f : list) {
                if (f instanceof Map<?, ?> m) fields.add(new Field(ApiBase.readText(m.get("field")), ApiBase.readText(m.get("message"))));
            }
        }
    }

    /** Falta entrar, ou o token venceu. */
    public boolean isUnauthorized() {
        return status == 401;
    }

    /** A API não respondeu. */
    public boolean isOffline() {
        return status == 0;
    }
}
