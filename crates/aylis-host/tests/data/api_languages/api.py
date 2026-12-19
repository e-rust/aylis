import os
import time


def somar(req: DmPrincipalSomarRequest, ctx: ApiContext):
    return {"soma": req.a + (req.b or 0.0), "dia": req.dia, "volta": req.volta}


def ecoar(req: DmPrincipalEcoarRequest, ctx: ApiContext):
    return {"nomeCompleto": req.nome_completo, "ligado": req.ligado, "lista": req.lista, "dados": req.dados}


def pedir(req: DmPrincipalPedirRequest, ctx: ApiContext):
    pedido, itens = req.pedido, req.pedido.itens
    total = -1 if itens is None else sum(i.qtd for i in itens)
    return {"numero": pedido.numero, "cliente": pedido.cliente.nome_completo, "vip": pedido.cliente.vip, "total": total, "primeiro": itens[0].produto if itens else "", "left": req.area_left}


def recusar(req: DmPrincipalRecusarRequest, ctx: ApiContext):
    raise ApiError.conflict("O mês já fechou")


def quebrar(req: DmPrincipalQuebrarRequest, ctx: ApiContext):
    raise ValueError("segredo interno")


def relatorio(req: DmPrincipalRelatorioRequest, ctx: ApiContext):
    body = "a;b\n1;ç\n".encode()
    return ApiResponse.bytes("text/csv", body).with_status(202).with_header("x-linhas", 2).with_download("relatorio.csv")


def esperar(req: DmPrincipalEsperarRequest, ctx: ApiContext):
    time.sleep(0.3)


def enviar(req: DmPrincipalEnviarRequest, ctx: ApiContext):
    path = os.path.join(os.environ["TEST_DIR"], "enviado.bin")
    f = req.arquivo
    f.save(path)
    return ApiResponse.created({"nome": f.name, "tipo": f.content_type, "tamanho": f.size, "bytes": sum(f.bytes()), "gravado": os.path.getsize(path), "legenda": req.legenda})


def gravar(req: DmPrincipalGravarRequest, ctx: ApiContext):
    sql = "insert into contas (nome, saldo) values (:nome, :saldo)"
    with ctx.transaction() as db:
        n = db.execute(sql, nome=req.nome, saldo=10)
        if req.falhar:
            raise ApiError.bad_request("falhou no meio")
        n += db.execute(sql, nome=req.nome, saldo=-10)
    return {"gravadas": n}


def contas(req: DmPrincipalContasRequest, ctx: ApiContext):
    marks = ctx.db().value("select count(*) from marcas")
    return ApiResponse.json(ctx.db("db").query("select id, nome, saldo from contas order by id")).with_header("x-marcas", marks)


def entrar(req: DmPrincipalEntrarRequest, ctx: ApiContext):
    if not ctx.verify_password(req.senha, ctx.hash_password("s3nha ç")):
        raise ApiError.unauthorized()
    return ctx.open_session(ApiUser(7, ["ler"], empresa=3))


def renovar(req: DmPrincipalRenovarRequest, ctx: ApiContext):
    def check(user):
        # O banco no meio da troca.
        if ctx.db().value("select count(*) from contas") is None:
            raise ApiError.unauthorized()
        return ApiUser(user.id, ["ler"], **user.claims)

    return ctx.renew_session(req.token, check)


def eu(req: DmPrincipalEuRequest, ctx: ApiContext):
    return {"id": ctx.user.id, "empresa": ctx.user.claims.get("empresa"), "kind": ctx.user.claims.get("kind")}


def sair(req: DmPrincipalSairRequest, ctx: ApiContext):
    ctx.close_session()


def avisar(req: DmPrincipalAvisarRequest, ctx: ApiContext):
    return {"enviados": ctx.sockets("avisos").send({"texto": req.texto})}


def ouvir(req: DmPrincipalOuvirRequest, socket: ApiSocket, ctx: ApiContext):
    socket.join("avisos")


def conversar(req: DmPrincipalConversarRequest, socket: ApiSocket, ctx: ApiContext):
    if req.sala == "proibida":
        raise ApiError.forbidden()
    socket.join(req.sala)
    socket.send("bem-vindo a " + req.sala)


def conversar_message(req: DmPrincipalConversarRequest, message: ApiMessage, socket: ApiSocket, ctx: ApiContext):
    if isinstance(message.data, bytes):
        socket.send(message.data[::-1])
        return
    text = message.json()["texto"]
    room = ctx.sockets(req.sala)
    room.send(ApiMessage.of_json({"sala": req.sala, "texto": text, "ligados": room.count()}, event="fala"))


def conversar_close(req: DmPrincipalConversarRequest, socket: ApiSocket, ctx: ApiContext):
    ctx.sockets(req.sala).send("saiu de " + req.sala)


def quem(credentials: ApiCredentials, ctx: ApiContext) -> ApiUser:
    if credentials.kind == "token":
        credentials.user.claims["kind"] = "token"
        return credentials.user
    if credentials.key == "robo":
        return ApiUser("robo", ["ler"])
    if credentials.key == "fraco":
        return ApiUser("fraco")
    raise ApiError.unauthorized()


def marcar(ctx: ApiContext):
    ctx.db().execute("insert into marcas (quando) values (:quando)", quando="agora")


def conferir(change: ApiChange, ctx: ApiContext):
    if (change.value("valor") or 0) < 0:
        raise ApiError.bad_request("valor negativo")
    change.new["situacao"] = "conferido %d" % ctx.db().value("select 1 + 1")
