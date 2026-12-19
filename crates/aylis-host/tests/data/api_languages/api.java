package api;

import dev.aylis.*;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.util.Objects;

public final class DmPrincipalApi {
    private record Soma(double soma, Object dia, Object volta) {}

    public static ApiResponse somar(Requests.DmPrincipalSomarRequest req, ApiContext ctx) {
        return ApiResponse.json(new Soma(req.a + Objects.requireNonNullElse(req.b, 0.0), req.dia, req.volta));
    }

    public static ApiResponse ecoar(Requests.DmPrincipalEcoarRequest req, ApiContext ctx) {
        return ApiResponse.json(Aylis.obj("nomeCompleto", req.nome_completo, "ligado", req.ligado, "lista", req.lista, "dados", req.dados));
    }

    public static ApiResponse pedir(Requests.DmPrincipalPedirRequest req, ApiContext ctx) {
        Requests.DmPrincipalPedirRequestPedido pedido = req.pedido;
        java.util.List<Requests.DmPrincipalPedirRequestPedidoItens> itens = pedido.itens;
        long total = itens == null ? -1 : itens.stream().mapToLong(i -> i.qtd).sum();
        String primeiro = itens == null || itens.isEmpty() ? "" : itens.get(0).produto;
        return ApiResponse.json(Aylis.obj("numero", pedido.numero, "cliente", pedido.cliente.nome_completo, "vip", pedido.cliente.vip, "total", total, "primeiro", primeiro, "left", req.area_left));
    }

    public static ApiResponse recusar(Requests.DmPrincipalRecusarRequest req, ApiContext ctx) {
        throw ApiError.conflict("O mês já fechou");
    }

    public static ApiResponse quebrar(Requests.DmPrincipalQuebrarRequest req, ApiContext ctx) throws Exception {
        throw new Exception("segredo interno");
    }

    public static ApiResponse relatorio(Requests.DmPrincipalRelatorioRequest req, ApiContext ctx) {
        return ApiResponse.bytes("text/csv", "a;b\n1;ç\n".getBytes(StandardCharsets.UTF_8)).withStatus(202).withHeader("x-linhas", "2").withDownload("relatorio.csv");
    }

    public static ApiResponse esperar(Requests.DmPrincipalEsperarRequest req, ApiContext ctx) throws Exception {
        Thread.sleep(300);
        return ApiResponse.noContent();
    }

    public static ApiResponse enviar(Requests.DmPrincipalEnviarRequest req, ApiContext ctx) {
        ApiFile f = req.arquivo;
        File path = new File(System.getenv("TEST_DIR"), "enviado.bin");
        f.save(path.getPath());
        long bytes = 0;
        for (byte b : f.bytes()) bytes += b & 0xff;
        return ApiResponse.created(Aylis.obj("nome", f.name, "tipo", f.contentType, "tamanho", f.size, "bytes", bytes, "gravado", path.length(), "legenda", req.legenda));
    }

    public static ApiResponse gravar(Requests.DmPrincipalGravarRequest req, ApiContext ctx) throws Exception {
        return ctx.transaction(db -> {
            String sql = "insert into contas (nome, saldo) values (:nome, :saldo)";
            long gravadas = db.execute(sql, "nome", req.nome, "saldo", 10);
            if (Boolean.TRUE.equals(req.falhar)) throw ApiError.badRequest("falhou no meio");
            gravadas += db.execute(sql, "nome", req.nome, "saldo", -10);
            return ApiResponse.json(Aylis.obj("gravadas", gravadas));
        });
    }

    public static ApiResponse contas(Requests.DmPrincipalContasRequest req, ApiContext ctx) {
        Object marks = ctx.db().value("select count(*) from marcas");
        return ApiResponse.json(ctx.db("db").query("select id, nome, saldo from contas order by id")).withHeader("x-marcas", String.valueOf(marks));
    }

    public static ApiResponse entrar(Requests.DmPrincipalEntrarRequest req, ApiContext ctx) {
        if (!ctx.verifyPassword(req.senha, ctx.hashPassword("s3nha ç"))) throw ApiError.unauthorized();
        return ApiResponse.json(ctx.openSession(new ApiUser(7, "ler").withClaim("empresa", 3)));
    }

    public static ApiResponse renovar(Requests.DmPrincipalRenovarRequest req, ApiContext ctx) throws Exception {
        return ApiResponse.json(ctx.renewSession(req.token, user -> {
            // O banco no meio da troca.
            if (ctx.db().value("select count(*) from contas") == null) throw ApiError.unauthorized();
            return new ApiUser(user.id, "ler").withClaim("empresa", user.claims.get("empresa"));
        }));
    }

    public static ApiResponse eu(Requests.DmPrincipalEuRequest req, ApiContext ctx) {
        return ApiResponse.json(Aylis.obj("id", ctx.user.id, "empresa", ctx.user.claims.get("empresa"), "kind", ctx.user.claims.get("kind")));
    }

    public static ApiResponse sair(Requests.DmPrincipalSairRequest req, ApiContext ctx) {
        ctx.closeSession();
        return ApiResponse.noContent();
    }

    public static ApiResponse avisar(Requests.DmPrincipalAvisarRequest req, ApiContext ctx) {
        return ApiResponse.json(Aylis.obj("enviados", ctx.sockets("avisos").send(Aylis.obj("texto", req.texto))));
    }

    public static void ouvir(Requests.DmPrincipalOuvirRequest req, ApiSocket socket, ApiContext ctx) {
        socket.join("avisos");
    }

    public static void conversar(Requests.DmPrincipalConversarRequest req, ApiSocket socket, ApiContext ctx) {
        if (req.sala.equals("proibida")) throw ApiError.forbidden();
        socket.join(req.sala);
        socket.send("bem-vindo a " + req.sala);
    }

    public static void conversar_message(Requests.DmPrincipalConversarRequest req, ApiMessage message, ApiSocket socket, ApiContext ctx) {
        if (message.data != null) {
            byte[] back = new byte[message.data.length];
            for (int i = 0; i < back.length; i++) back[i] = message.data[back.length - 1 - i];
            socket.send(back);
            return;
        }
        Object texto = message.read().get("texto");
        ApiSockets room = ctx.sockets(req.sala);
        room.send(ApiMessage.json(Aylis.obj("sala", req.sala, "texto", texto, "ligados", room.count())).withEvent("fala"));
    }

    public static void conversar_close(Requests.DmPrincipalConversarRequest req, ApiSocket socket, ApiContext ctx) {
        ctx.sockets(req.sala).send("saiu de " + req.sala);
    }

    public static ApiUser quem(ApiCredentials credentials, ApiContext ctx) {
        if (credentials.kind().equals("token")) return credentials.user().withClaim("kind", "token");
        return switch (credentials.key()) {
            case "robo" -> new ApiUser("robo", "ler");
            case "fraco" -> new ApiUser("fraco");
            default -> throw ApiError.unauthorized();
        };
    }

    public static void marcar(ApiContext ctx) {
        ctx.db().execute("insert into marcas (quando) values (:quando)", "quando", "agora");
    }

    public static void conferir(ApiChange change, ApiContext ctx) {
        if (change.value("valor") instanceof Number n && n.longValue() < 0) throw ApiError.badRequest("valor negativo");
        change.after.put("situacao", "conferido " + ctx.db().value("select 1 + 1"));
    }
}
