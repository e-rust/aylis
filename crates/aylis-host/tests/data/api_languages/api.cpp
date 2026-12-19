#include "routes.hpp"

#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <thread>

namespace api_principal {

using aylis::Json;

/// O valor de um opcional, ou nulo.
template <class T>
Json maybe(const std::optional<T>& value) {
    return value ? Json(*value) : Json();
}

aylis::ApiResponse somar(const api::DmPrincipalSomarRequest& req, aylis::ApiContext&) {
    return aylis::ApiResponse::json({{"soma", static_cast<double>(req.a) + req.b.value_or(0)}, {"dia", req.dia}, {"volta", maybe(req.volta)}});
}

aylis::ApiResponse ecoar(const api::DmPrincipalEcoarRequest& req, aylis::ApiContext&) {
    return aylis::ApiResponse::json({{"nomeCompleto", req.nome_completo}, {"ligado", maybe(req.ligado)}, {"lista", req.lista}, {"dados", req.dados}});
}

aylis::ApiResponse pedir(const api::DmPrincipalPedirRequest& req, aylis::ApiContext&) {
    const api::DmPrincipalPedirRequestPedido& pedido = req.pedido;
    long long total = -1;
    std::string primeiro;
    if (pedido.itens) {
        total = 0;
        for (const api::DmPrincipalPedirRequestPedidoItens& item : *pedido.itens) total += item.qtd;
        if (!pedido.itens->empty()) primeiro = pedido.itens->front().produto;
    }
    return aylis::ApiResponse::json({{"numero", pedido.numero}, {"cliente", pedido.cliente.nome_completo}, {"vip", maybe(pedido.cliente.vip)}, {"total", total}, {"primeiro", primeiro}, {"left", req.area_left}});
}

aylis::ApiResponse recusar(const api::DmPrincipalRecusarRequest&, aylis::ApiContext&) { throw aylis::ApiError::conflict("O mês já fechou"); }

aylis::ApiResponse quebrar(const api::DmPrincipalQuebrarRequest&, aylis::ApiContext&) { throw std::runtime_error("segredo interno"); }

aylis::ApiResponse relatorio(const api::DmPrincipalRelatorioRequest&, aylis::ApiContext&) {
    return aylis::ApiResponse::bytes("text/csv", "a;b\n1;ç\n").with_status(202).with_header("x-linhas", "2").with_download("relatorio.csv");
}

aylis::ApiResponse esperar(const api::DmPrincipalEsperarRequest&, aylis::ApiContext&) {
    std::this_thread::sleep_for(std::chrono::milliseconds(300));
    return aylis::ApiResponse::no_content();
}

aylis::ApiResponse enviar(const api::DmPrincipalEnviarRequest& req, aylis::ApiContext&) {
    const aylis::ApiFile& f = req.arquivo;
    const auto path = std::filesystem::u8path(std::getenv("TEST_DIR")) / "enviado.bin";
    f.save(path.u8string());
    long long bytes = 0;
    for (unsigned char c : f.bytes()) bytes += c;
    return aylis::ApiResponse::created({{"nome", f.name}, {"tipo", f.content_type}, {"tamanho", Json(f.size)}, {"bytes", Json(bytes)},
                                        {"gravado", Json(static_cast<long long>(std::filesystem::file_size(path)))}, {"legenda", maybe(req.legenda)}});
}

aylis::ApiResponse gravar(const api::DmPrincipalGravarRequest& req, aylis::ApiContext& ctx) {
    return ctx.transaction([&](const aylis::ApiDb& db) {
        const std::string sql = "insert into contas (nome, saldo) values (:nome, :saldo)";
        long long gravadas = db.execute(sql, {{"nome", req.nome}, {"saldo", 10}});
        if (req.falhar.value_or(false)) throw aylis::ApiError::bad_request("falhou no meio");
        gravadas += db.execute(sql, {{"nome", req.nome}, {"saldo", -10}});
        return aylis::ApiResponse::json({{"gravadas", Json(gravadas)}});
    });
}

aylis::ApiResponse contas(const api::DmPrincipalContasRequest&, aylis::ApiContext& ctx) {
    const Json marks = ctx.db().value("select count(*) from marcas");
    return aylis::ApiResponse::json(Json::array(ctx.db("db").query("select id, nome, saldo from contas order by id"))).with_header("x-marcas", marks.str());
}

aylis::ApiResponse entrar(const api::DmPrincipalEntrarRequest& req, aylis::ApiContext& ctx) {
    if (!ctx.verify_password(req.senha, ctx.hash_password("s3nha ç"))) throw aylis::ApiError::unauthorized();
    return aylis::ApiResponse::json(ctx.open_session(aylis::ApiUser("7", {"ler"}, {{"empresa", 3}})));
}

aylis::ApiResponse renovar(const api::DmPrincipalRenovarRequest& req, aylis::ApiContext& ctx) {
    return aylis::ApiResponse::json(ctx.renew_session(req.token, [&](const aylis::ApiUser& user) {
        // O banco no meio da troca.
        if (ctx.db().value("select count(*) from contas").is_null()) throw aylis::ApiError::unauthorized();
        return aylis::ApiUser(user.id, {"ler"}, user.claims);
    }));
}

aylis::ApiResponse eu(const api::DmPrincipalEuRequest&, aylis::ApiContext& ctx) {
    return aylis::ApiResponse::json({{"id", ctx.user->id}, {"empresa", ctx.user->claims["empresa"]}, {"kind", ctx.user->claims["kind"]}});
}

aylis::ApiResponse sair(const api::DmPrincipalSairRequest&, aylis::ApiContext& ctx) {
    ctx.close_session();
    return aylis::ApiResponse::no_content();
}

aylis::ApiResponse avisar(const api::DmPrincipalAvisarRequest& req, aylis::ApiContext& ctx) {
    return aylis::ApiResponse::json({{"enviados", ctx.sockets("avisos").send(aylis::ApiMessage::json({{"texto", req.texto}}))}});
}

void ouvir(const api::DmPrincipalOuvirRequest&, aylis::ApiSocket& socket, aylis::ApiContext&) { socket.join("avisos"); }

void conversar(const api::DmPrincipalConversarRequest& req, aylis::ApiSocket& socket, aylis::ApiContext&) {
    if (req.sala == "proibida") throw aylis::ApiError::forbidden();
    socket.join(req.sala);
    socket.send("bem-vindo a " + req.sala);
}

void conversar_message(const api::DmPrincipalConversarRequest& req, const aylis::ApiMessage& message, aylis::ApiSocket& socket, aylis::ApiContext& ctx) {
    if (message.binary) {
        socket.send(aylis::ApiMessage::bytes(std::string(message.data.rbegin(), message.data.rend())));
        return;
    }
    const Json fala = message.read();
    const auto room = ctx.sockets(req.sala);
    room.send(aylis::ApiMessage::json({{"sala", req.sala}, {"texto", fala["texto"]}, {"ligados", room.count()}}, "fala"));
}

void conversar_close(const api::DmPrincipalConversarRequest& req, aylis::ApiSocket&, aylis::ApiContext& ctx) { ctx.sockets(req.sala).send("saiu de " + req.sala); }

aylis::ApiUser quem(const aylis::ApiCredentials& credentials, aylis::ApiContext&) {
    if (credentials.kind == "token") {
        aylis::ApiUser user = credentials.user.value();
        user.claims.set("kind", "token");
        return user;
    }
    if (credentials.key == "robo") return aylis::ApiUser("robo", {"ler"});
    if (credentials.key == "fraco") return aylis::ApiUser("fraco");
    throw aylis::ApiError::unauthorized();
}

void marcar(aylis::ApiContext& ctx) { ctx.db().execute("insert into marcas (quando) values (:quando)", {{"quando", "agora"}}); }

void conferir(aylis::ApiChange& change, aylis::ApiContext& ctx) {
    if (change.value("valor").number() < 0) throw aylis::ApiError::bad_request("valor negativo");
    change.after.set("situacao", "conferido " + ctx.db().value("select 1 + 1").str());
}

}  // namespace api_principal
