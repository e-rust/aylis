package dev.aylis;

import java.io.ByteArrayOutputStream;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.function.Consumer;

/** O pedido em volta dos parâmetros. Vale só dentro da função da rota. */
public final class ApiContext {
    /** Confere o usuário de uma renovação. */
    public interface Check {
        ApiUser check(ApiUser user) throws Exception;
    }

    private final Consumer<Map<String, Object>> write;
    private final long number;
    private final LinkedBlockingQueue<Map<String, Object>> answers = new LinkedBlockingQueue<>();
    public final String method;
    public final String path;
    /** O método e o caminho como no cadastro. */
    public final String route;
    public final String query;
    /** Os cabeçalhos, com o nome em minúsculas. */
    public final Map<String, String> headers = new LinkedHashMap<>();
    public final String remote;
    public final String requestId;
    /** Quem chamou ({@code null} numa rota pública). */
    public final ApiUser user;

    ApiContext(Consumer<Map<String, Object>> write, long number, Map<?, ?> value) {
        this.write = write;
        this.number = number;
        method = ApiValues.string(value.get("method"));
        path = ApiValues.string(value.get("path"));
        route = ApiValues.string(value.get("route"));
        query = ApiValues.string(value.get("query"));
        remote = ApiValues.string(value.get("remote"));
        requestId = ApiValues.string(value.get("request_id"));
        if (value.get("headers") instanceof Map<?, ?> m) m.forEach((k, v) -> headers.put(String.valueOf(k), String.valueOf(v)));
        user = ApiUser.from(value.get("user"));
    }

    /** O cabeçalho, ou {@code null}. */
    public String header(String name) {
        return headers.get(name.toLowerCase(java.util.Locale.ROOT));
    }

    /** Um pedido ao servidor da API, pelo nome (docs/api.md tem a lista). */
    public synchronized Object ask(String op, Map<String, Object> fields) {
        tell("api_ask", op, fields);
        Map<String, Object> answer;
        try {
            answer = answers.take();
        } catch (InterruptedException e) {
            throw new ApiError(503, "", "interrompido");
        }
        if (answer.get("error") instanceof Map<?, ?> error) throw ApiError.from(error);
        return answer.get("result");
    }

    void tell(String op, Map<String, Object> fields) {
        tell("api_tell", op, fields);
    }

    private void tell(String cmd, String op, Map<String, Object> fields) {
        Map<String, Object> message = Aylis.obj("cmd", cmd, "api", number, "op", op);
        if (fields != null) message.putAll(fields);
        write.accept(message);
    }

    void answer(Map<String, Object> message) {
        answers.add(message);
    }

    byte[] pieces(String op, Map<String, Object> fields) {
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        for (;;) {
            fields.put("offset", body.size());
            Map<?, ?> piece = (Map<?, ?>) ask(op, fields);
            body.writeBytes(Base64.getDecoder().decode(ApiValues.string(piece.get("base64"))));
            if (!Boolean.TRUE.equals(piece.get("more"))) return body.toByteArray();
        }
    }

    /** O corpo como veio. */
    public byte[] body() {
        return pieces("body", Aylis.obj());
    }

    /** O próximo pedaço do corpo de uma rota com {@code stream_body} (vazio: acabou). */
    public byte[] read() {
        return Base64.getDecoder().decode(ApiValues.string(((Map<?, ?>) ask("read", null)).get("base64")));
    }

    /** Grava o corpo de uma rota com {@code stream_body} num arquivo e devolve o tamanho. */
    public long saveBody(String path) {
        return ApiValues.whole(ask("save_body", Aylis.obj("path", path)));
    }

    /** O banco da API. */
    public ApiDb db() {
        return db("");
    }

    /** Outro {@code Database}, pelo nome. */
    public ApiDb db(String name) {
        return new ApiDb(this, name);
    }

    /** Uma transação do banco da API: {@code ctx.transaction(db -> { ... })}. */
    public <T> T transaction(ApiDb.Job<T> job) throws Exception {
        return db().transaction(job);
    }

    /** O JWT do usuário, para a resposta do login. */
    public String issueToken(ApiUser user) {
        return String.valueOf(ask("issue_token", Aylis.obj("user", user.toJson())));
    }

    /** Abre uma sessão: os tokens de acesso e de renovação, prontos para devolver. */
    @SuppressWarnings("unchecked")
    public Map<String, Object> openSession(ApiUser user) {
        return (Map<String, Object>) ask("open_session", Aylis.obj("user", user.toJson()));
    }

    /** Troca o token de renovação. {@code check} recebe quem entrou e devolve o usuário como está
     *  agora, ou recusa com um {@link ApiError} (e a sessão fecha). */
    @SuppressWarnings("unchecked")
    public Map<String, Object> renewSession(String token, Check check) throws Exception {
        ApiUser found = ApiUser.from(((Map<?, ?>) ask("renew_session", Aylis.obj("token", token))).get("check"));
        Map<String, Object> answer;
        try {
            answer = Aylis.obj("user", check.check(found).toJson());
        } catch (ApiError e) {
            answer = Aylis.obj("error", e.toJson());
        }
        return (Map<String, Object>) ask("checked", answer);
    }

    public void closeSession() {
        ask("close_session", null);
    }

    /** Um pedido por vez com este nome, até o fim da função; ocupado, é um 409. */
    public void lock(String name) {
        ask("lock", Aylis.obj("name", name));
    }

    /** Limpa as respostas guardadas com este nome (o {@code cache_names} das rotas). */
    public void clearCache(String name) {
        ask("clear_cache", Aylis.obj("name", name));
    }

    /** Quem está ligado e entrou no grupo. */
    public ApiSockets sockets(String group) {
        return new ApiSockets(this, "group", group);
    }

    public ApiSockets userSockets(String user) {
        return new ApiSockets(this, "user", user);
    }

    /** O que se guarda no lugar da senha. */
    public String hashPassword(String password) {
        return String.valueOf(ask("hash_password", Aylis.obj("password", password)));
    }

    /** Confere a senha com o que foi guardado ({@code null}: não há usuário, e leva o mesmo tempo). */
    public boolean verifyPassword(String password, String stored) {
        return Boolean.TRUE.equals(ask("verify_password", Aylis.obj("password", password, "hash", stored)));
    }
}
