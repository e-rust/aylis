import * as fs from "node:fs";
import * as path from "node:path";

export async function somar(req: requests.DmPrincipalSomarRequest, ctx: ApiContext): Promise<ApiResponse> {
    void ctx;
    return ApiResponse.json({ soma: req.a + (req.b ?? 0), dia: req.dia, volta: req.volta });
}

export async function ecoar(req: requests.DmPrincipalEcoarRequest): Promise<ApiResponse> {
    return ApiResponse.json({ nomeCompleto: req.nome_completo, ligado: req.ligado, lista: req.lista, dados: req.dados });
}

export async function pedir(req: requests.DmPrincipalPedirRequest): Promise<ApiResponse> {
    const { pedido } = req;
    const itens: requests.DmPrincipalPedirRequestPedidoItens[] | null = pedido.itens;
    const total = itens === null ? -1 : itens.reduce((soma, i) => soma + i.qtd, 0);
    return ApiResponse.json({ numero: pedido.numero, cliente: pedido.cliente.nome_completo, vip: pedido.cliente.vip, total, primeiro: itens?.[0]?.produto ?? "", left: req.area_left });
}

export async function recusar(): Promise<ApiResponse> {
    throw ApiError.conflict("O mês já fechou");
}

export async function quebrar(): Promise<ApiResponse> {
    throw new Error("segredo interno");
}

export async function relatorio(): Promise<ApiResponse> {
    return ApiResponse.bytes("text/csv", new TextEncoder().encode("a;b\n1;ç\n")).withStatus(202).withHeader("x-linhas", "2").withDownload("relatorio.csv");
}

export async function esperar(): Promise<ApiResponse> {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return ApiResponse.noContent();
}

export async function enviar(req: requests.DmPrincipalEnviarRequest): Promise<ApiResponse> {
    const f = req.arquivo;
    const file = path.join(process.env.TEST_DIR!, "enviado.bin");
    await f.save(file);
    const bytes = (await f.bytes()).reduce((total, b) => total + b, 0);
    return ApiResponse.created({ nome: f.name, tipo: f.contentType, tamanho: f.size, bytes, gravado: fs.statSync(file).size, legenda: req.legenda });
}

export async function gravar(req: requests.DmPrincipalGravarRequest, ctx: ApiContext): Promise<ApiResponse> {
    return ctx.transaction(async (db) => {
        const sql = "insert into contas (nome, saldo) values (:nome, :saldo)";
        let gravadas = await db.execute(sql, { nome: req.nome, saldo: 10 });
        if (req.falhar) throw ApiError.badRequest("falhou no meio");
        gravadas += await db.execute(sql, { nome: req.nome, saldo: -10 });
        return ApiResponse.json({ gravadas });
    });
}

export async function contas(req: requests.DmPrincipalContasRequest, ctx: ApiContext): Promise<ApiResponse> {
    void req;
    // Dois pedidos ao banco ao mesmo tempo: cada resposta volta para o seu.
    const [marks, rows] = await Promise.all([ctx.db().value<number>("select count(*) from marcas"), ctx.db("db").query("select id, nome, saldo from contas order by id")]);
    return ApiResponse.json(rows).withHeader("x-marcas", String(marks));
}

export async function entrar(req: requests.DmPrincipalEntrarRequest, ctx: ApiContext): Promise<ApiResponse> {
    if (!(await ctx.verifyPassword(req.senha, await ctx.hashPassword("s3nha ç")))) throw ApiError.unauthorized();
    return ApiResponse.json(await ctx.openSession(new ApiUser(7, ["ler"], { empresa: 3 })));
}

export async function renovar(req: requests.DmPrincipalRenovarRequest, ctx: ApiContext): Promise<ApiResponse> {
    const tokens = await ctx.renewSession(req.token, async (user) => {
        // O banco no meio da troca.
        if ((await ctx.db().value("select count(*) from contas")) === null) throw ApiError.unauthorized();
        return new ApiUser(user.id, ["ler"], user.claims);
    });
    return ApiResponse.json(tokens);
}

export async function eu(req: requests.DmPrincipalEuRequest, ctx: ApiContext): Promise<ApiResponse> {
    void req;
    return ApiResponse.json({ id: ctx.user!.id, empresa: ctx.user!.claims.empresa ?? null, kind: ctx.user!.claims.kind ?? null });
}

export async function sair(req: requests.DmPrincipalSairRequest, ctx: ApiContext): Promise<ApiResponse> {
    void req;
    await ctx.closeSession();
    return ApiResponse.noContent();
}

export async function avisar(req: requests.DmPrincipalAvisarRequest, ctx: ApiContext): Promise<ApiResponse> {
    return ApiResponse.json({ enviados: await ctx.sockets("avisos").send({ texto: req.texto }) });
}

export async function ouvir(req: requests.DmPrincipalOuvirRequest, socket: ApiSocket): Promise<void> {
    void req;
    socket.join("avisos");
}

export async function conversar(req: requests.DmPrincipalConversarRequest, socket: ApiSocket): Promise<void> {
    if (req.sala === "proibida") throw ApiError.forbidden();
    socket.join(req.sala);
    socket.send(`bem-vindo a ${req.sala}`);
}

export async function conversar_message(req: requests.DmPrincipalConversarRequest, message: ApiMessage, socket: ApiSocket, ctx: ApiContext): Promise<void> {
    if (typeof message.data !== "string") {
        socket.send(message.data.slice().reverse());
        return;
    }
    const { texto } = message.read<{ texto: string }>();
    const room = ctx.sockets(req.sala);
    await room.send(ApiMessage.json({ sala: req.sala, texto, ligados: await room.count() }, "fala"));
}

export async function conversar_close(req: requests.DmPrincipalConversarRequest, socket: ApiSocket, ctx: ApiContext): Promise<void> {
    void socket;
    await ctx.sockets(req.sala).send(`saiu de ${req.sala}`);
}

export async function quem(credentials: ApiCredentials): Promise<ApiUser> {
    if (credentials.kind === "token") {
        credentials.user!.claims.kind = "token";
        return credentials.user!;
    }
    if (credentials.key === "robo") return new ApiUser("robo", ["ler"]);
    if (credentials.key === "fraco") return new ApiUser("fraco");
    throw ApiError.unauthorized();
}

export async function marcar(ctx: ApiContext): Promise<void> {
    await ctx.db().execute("insert into marcas (quando) values (:quando)", { quando: "agora" });
}

export async function conferir(change: ApiChange, ctx: ApiContext): Promise<void> {
    if (Number(change.value("valor") ?? 0) < 0) throw ApiError.badRequest("valor negativo");
    change.new.situacao = `conferido ${await ctx.db().value("select 1 + 1")}`;
}
