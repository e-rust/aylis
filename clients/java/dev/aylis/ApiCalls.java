package dev.aylis;

import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

/** Os pedidos da API: cada um numa thread, sem passar pela fila dos eventos. */
public final class ApiCalls {
    /** Uma rota comum. */
    public interface Route {
        ApiResponse run(ApiValues values, ApiContext ctx) throws Exception;
    }

    /** Quem abre ou fecha uma rota WebSocket ou de eventos. */
    public interface Socket {
        void run(ApiValues values, ApiSocket socket, ApiContext ctx) throws Exception;
    }

    /** Quem recebe as mensagens de uma rota WebSocket. */
    public interface Message {
        void run(ApiValues values, ApiMessage message, ApiSocket socket, ApiContext ctx) throws Exception;
    }

    /** Quem confere as credenciais. */
    public interface Auth {
        ApiUser run(ApiCredentials credentials, ApiContext ctx) throws Exception;
    }

    /** Uma tarefa agendada. */
    public interface Task {
        void run(ApiContext ctx) throws Exception;
    }

    /** Quem confere cada registro de um {@code ApiTable}. */
    public interface Table {
        void run(ApiChange change, ApiContext ctx) throws Exception;
    }

    interface Handler {
        Map<String, Object> run(ApiContext ctx, Map<String, Object> message) throws Exception;
    }

    private final Consumer<Map<String, Object>> write;
    private final Map<Long, ApiContext> calls = new ConcurrentHashMap<>();
    final Map<String, Handler> handlers = new ConcurrentHashMap<>();
    private final ExecutorService pool = Executors.newCachedThreadPool(job -> {
        Thread t = new Thread(job, "aylis-api");
        t.setDaemon(true);
        return t;
    });

    ApiCalls(Consumer<Map<String, Object>> write) {
        this.write = write;
    }

    /** {@code true}: a mensagem era da API. */
    boolean receive(Map<String, Object> message) {
        Object kind = message.get("event");
        long api = ApiValues.whole(message.get("api"));
        if ("api_answer".equals(kind)) {
            ApiContext waiting = calls.get(api);
            if (waiting != null) waiting.answer(message);
            return true;
        }
        if (!"api".equals(kind)) return false;
        ApiContext ctx = new ApiContext(write, api, (Map<?, ?>) message.get("context"));
        calls.put(api, ctx);
        pool.execute(() -> run(ctx, api, message));
        return true;
    }

    private void run(ApiContext ctx, long api, Map<String, Object> message) {
        Map<String, Object> reply;
        String name = ApiValues.string(message.get("handler"));
        try {
            Handler handler = handlers.get(name);
            if (handler == null) throw new ApiError(501, "Rota ainda não implementada", "a função " + name + " não existe no código");
            reply = handler.run(ctx, message);
        } catch (ApiError e) {
            reply = Aylis.obj("error", e.toJson());
        } catch (Throwable e) {
            StringWriter trace = new StringWriter();
            e.printStackTrace(new PrintWriter(trace, true));
            reply = Aylis.obj("error", new ApiError(500, "", name + ": " + trace).toJson());
        }
        calls.remove(api);
        Map<String, Object> out = Aylis.obj("cmd", "api_reply", "api", api);
        out.putAll(reply);
        write.accept(out);
    }

    /** A tela saiu: quem espera uma resposta desiste. */
    void close() {
        for (ApiContext ctx : calls.values()) ctx.answer(Aylis.obj("error", new ApiError(503, "", "o servidor fechou").toJson()));
    }
}
