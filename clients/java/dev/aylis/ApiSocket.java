package dev.aylis;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** A conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com ela depois,
 *  ponha-a num grupo ({@code join}) e use o {@code ctx.sockets}. */
public final class ApiSocket {
    private final ApiContext ctx;
    public final String id;
    /** Os grupos em que está. */
    public final List<String> groups = new ArrayList<>();

    ApiSocket(ApiContext ctx, Object value) {
        this.ctx = ctx;
        Map<?, ?> m = (Map<?, ?>) value;
        id = ApiValues.string(m.get("id"));
        if (m.get("groups") instanceof List<?> list) list.forEach(g -> groups.add(String.valueOf(g)));
    }

    public void send(Object message) {
        ctx.tell("send", Aylis.obj("message", ApiMessage.from(message)));
    }

    /** Entra num grupo. Confira antes se quem chama pode ver o assunto. */
    public void join(String group) {
        ctx.tell("join", Aylis.obj("group", group));
    }

    public void leave(String group) {
        ctx.tell("leave", Aylis.obj("group", group));
    }

    public void close() {
        ctx.tell("close", Aylis.obj());
    }
}
