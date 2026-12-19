using System.Text;
using AylisClient;

namespace App.Api;

public static class DmPrincipalApi
{
    public static ApiResponse somar(DmPrincipalSomarRequest req, ApiContext ctx)
        => ApiResponse.Json(new { soma = req.A + (req.B ?? 0), dia = req.Dia.ToString("yyyy-MM-dd"), volta = req.Volta?.ToString("yyyy-MM-dd") });

    public static ApiResponse ecoar(DmPrincipalEcoarRequest req, ApiContext ctx)
        => ApiResponse.Json(new { nomeCompleto = req.NomeCompleto, ligado = req.Ligado, lista = req.Lista, dados = req.Dados });

    public static ApiResponse pedir(DmPrincipalPedirRequest req, ApiContext ctx)
    {
        DmPrincipalPedirRequestPedido pedido = req.Pedido;
        List<DmPrincipalPedirRequestPedidoItens>? itens = pedido.Itens;
        long total = itens is null ? -1 : itens.Sum(i => i.Qtd);
        return ApiResponse.Json(new { numero = pedido.Numero, cliente = pedido.Cliente.NomeCompleto, vip = pedido.Cliente.Vip, total, primeiro = itens is { Count: > 0 } ? itens[0].Produto : "", left = req.AreaLeft });
    }

    public static ApiResponse recusar(DmPrincipalRecusarRequest req, ApiContext ctx) => throw ApiError.Conflict("O mês já fechou");

    public static ApiResponse quebrar(DmPrincipalQuebrarRequest req, ApiContext ctx) => throw new InvalidOperationException("segredo interno");

    public static ApiResponse relatorio(DmPrincipalRelatorioRequest req, ApiContext ctx)
        => ApiResponse.Bytes("text/csv", Encoding.UTF8.GetBytes("a;b\n1;ç\n")).WithStatus(202).WithHeader("x-linhas", "2").WithDownload("relatorio.csv");

    public static ApiResponse esperar(DmPrincipalEsperarRequest req, ApiContext ctx)
    {
        Thread.Sleep(300);
        return ApiResponse.NoContent();
    }

    public static ApiResponse enviar(DmPrincipalEnviarRequest req, ApiContext ctx)
    {
        var f = req.Arquivo;
        var path = Path.Combine(Environment.GetEnvironmentVariable("TEST_DIR")!, "enviado.bin");
        f.Save(path);
        return ApiResponse.Created(new { nome = f.Name, tipo = f.ContentType, tamanho = f.Size, bytes = f.Bytes().Sum(b => (long)b), gravado = new FileInfo(path).Length, legenda = req.Legenda });
    }

    public static ApiResponse gravar(DmPrincipalGravarRequest req, ApiContext ctx) => ctx.Transaction(db =>
    {
        const string sql = "insert into contas (nome, saldo) values (:nome, :saldo)";
        var gravadas = db.Execute(sql, new { nome = req.Nome, saldo = 10 });
        if (req.Falhar ?? false) throw ApiError.BadRequest("falhou no meio");
        gravadas += db.Execute(sql, new { nome = req.Nome, saldo = -10 });
        return ApiResponse.Json(new { gravadas });
    });

    private sealed record Conta(long Id, string Nome, long Saldo);

    public static ApiResponse contas(DmPrincipalContasRequest req, ApiContext ctx)
    {
        var marks = (long)ctx.Db().Value("select count(*) from marcas")!;
        var rows = ctx.Db("db").Query<Conta>("select id, nome, saldo from contas order by id");
        return ApiResponse.Json(rows.Select(r => new { id = r.Id, nome = r.Nome, saldo = r.Saldo })).WithHeader("x-marcas", marks.ToString());
    }

    public static ApiResponse entrar(DmPrincipalEntrarRequest req, ApiContext ctx)
    {
        if (!ctx.VerifyPassword(req.Senha, ctx.HashPassword("s3nha ç"))) throw ApiError.Unauthorized();
        return ApiResponse.Json(ctx.OpenSession(new ApiUser(7, "ler") { Claims = new() { ["empresa"] = 3 } }));
    }

    public static ApiResponse renovar(DmPrincipalRenovarRequest req, ApiContext ctx) => ApiResponse.Json(ctx.RenewSession(req.Token, user =>
    {
        // O banco no meio da troca.
        if (ctx.Db().Value("select count(*) from contas") is null) throw ApiError.Unauthorized();
        return new ApiUser(user.Id, "ler") { Claims = user.Claims };
    }));

    public static ApiResponse eu(DmPrincipalEuRequest req, ApiContext ctx)
        => ApiResponse.Json(new { id = ctx.User!.Id, empresa = ctx.User.Claims["empresa"], kind = ctx.User.Claims["kind"] });

    public static ApiResponse sair(DmPrincipalSairRequest req, ApiContext ctx)
    {
        ctx.CloseSession();
        return ApiResponse.NoContent();
    }

    public static ApiResponse avisar(DmPrincipalAvisarRequest req, ApiContext ctx)
        => ApiResponse.Json(new { enviados = ctx.Sockets("avisos").Send(new { texto = req.Texto }) });

    public static void ouvir(DmPrincipalOuvirRequest req, ApiSocket socket, ApiContext ctx) => socket.Join("avisos");

    public static void conversar(DmPrincipalConversarRequest req, ApiSocket socket, ApiContext ctx)
    {
        if (req.Sala == "proibida") throw ApiError.Forbidden();
        socket.Join(req.Sala);
        socket.Send("bem-vindo a " + req.Sala);
    }

    public static void conversar_message(DmPrincipalConversarRequest req, ApiMessage message, ApiSocket socket, ApiContext ctx)
    {
        if (message.Data is { } data)
        {
            socket.Send(data.Reverse().ToArray());
            return;
        }
        var texto = message.Read()!["texto"];
        var room = ctx.Sockets(req.Sala);
        room.Send(ApiMessage.Json(new { sala = req.Sala, texto, ligados = room.Count() }, "fala"));
    }

    public static void conversar_close(DmPrincipalConversarRequest req, ApiSocket socket, ApiContext ctx) => ctx.Sockets(req.Sala).Send("saiu de " + req.Sala);

    public static ApiUser quem(ApiCredentials credentials, ApiContext ctx)
    {
        if (credentials.Kind == "token")
        {
            credentials.User!.Claims["kind"] = "token";
            return credentials.User;
        }
        return credentials.Key switch
        {
            "robo" => new ApiUser("robo", "ler"),
            "fraco" => new ApiUser("fraco"),
            _ => throw ApiError.Unauthorized(),
        };
    }

    public static void marcar(ApiContext ctx) => ctx.Db().Execute("insert into marcas (quando) values (:quando)", new { quando = "agora" });

    public static void conferir(ApiChange change, ApiContext ctx)
    {
        if ((long?)change.Value("valor") < 0) throw ApiError.BadRequest("valor negativo");
        change.New["situacao"] = $"conferido {ctx.Db().Value("select 1 + 1")}";
    }
}
