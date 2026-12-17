// A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs).

#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <stdexcept>

#include "../aylis.hpp"
#include "../clients/anexos.hpp"
#include "../clients/loja.hpp"
#include "forms.hpp"

namespace frm_principal {

static std::string repeat(const std::string& part, int times) {
    std::string out;
    for (int i = 0; i < times; i++) out += part;
    return out;
}

static std::string id;
// Uns 2 MB.
static const std::string big = repeat("olá", 500000);
static bool sent = false, deleted = false, gone = false;

static std::string env(const char* name) {
    const char* v = std::getenv(name);
    return v ? v : "";
}

static void finish(aylis::Aylis& app, const std::string& text) {
    std::ofstream(env("TEST_DIR") + "/out.txt", std::ios::binary) << text;
    app.send("close");
}

static void must(bool ok, const std::string& what) {
    if (!ok) throw std::runtime_error(what);
}

template <class F>
static void guarded(aylis::Aylis& app, const char* name, F body) {
    try {
        body();
    } catch (const std::exception& e) {
        finish(app, std::string(name) + ": " + e.what());
    }
}

static void check_end(aylis::Aylis& app) {
    if (sent && deleted && gone) finish(app, "ok");
}

static clients::anexos::Anexos api() { return clients::anexos::Anexos(frmPrincipal.httpApi); }

static clients::loja::PedidosItem item(const std::string& nome, long long qtd) {
    clients::loja::PedidosItem out;
    out.nome = nome;
    out.qtd = qtd;
    return out;
}

static void check_loja() {
    clients::loja::Loja loja(frmPrincipal.httpLoja);
    loja.sign_in_with_key("chave");
    clients::loja::PedidosPedido pedido;
    pedido.id = 9007199254740993LL;
    pedido.class_ = "ação \"1\"";
    pedido.itens = {item("a", 2)};
    pedido.matriz = {{1, 2}, {}};
    pedido.valor_total = 1.5;
    pedido.cliente = item("c", 0);
    pedido.notas = std::vector<double>{0.5};
    pedido.extra = aylis::Json::object({{"x", 1}});
    clients::loja::PedidosGravarOptions options;
    options.tag = std::vector<std::string>{"a b", "c"};
    options.x_loja = 7;
    auto same = loja.pedidos.gravar("2026-02-01", {pedido}, options);
    must(same.size() == 1 && same[0].write_().dump() == pedido.write_().dump(), "o pedido: " + (same.empty() ? std::string() : same[0].write_().dump()));
    must(same[0].id == pedido.id && !same[0].type && !same[0].pago && same[0].cliente->nome == "c", "os opcionais");
    loja.sign_in_with_password("ana", "s:1");
    must(!loja.pedidos.mudar(3, "n").item, "o item vazio");
    clients::loja::PedidosMudarOptions change;
    change.end = true;
    change.item = item("z", 1);
    auto changed = loja.pedidos.mudar(3, "n", change);
    must(changed.nome == "n" && changed.end == true && changed.item->nome == "z", "o mudar");
    // Maior que uma mensagem da ponte: o corpo vem em pedaços.
    const std::string text = repeat("ç\"\\\n", 200000);
    must(loja.pedidos.mudar(3, text).nome == text, "o texto grande");

    aylis::ApiUpload doc;
    doc.name = "a.bin";
    doc.body = std::string("\0\xff", 2);
    clients::loja::PedidosAnexarOptions more;
    more.copias = 2;
    more.outros = std::vector<aylis::ApiUpload>{aylis::ApiUpload::from_file(env("TEST_DIR") + "/disco.txt")};
    const std::string form = loja.pedidos.anexar("olá", doc, more).body;
    const std::vector<std::string> parts = {"name=\"nome\"\r\n\r\nolá", "filename=\"a.bin\"", "name=\"copias\"\r\n\r\n2", "filename=\"disco.txt\"\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ndo disco", std::string("\r\n\0\xff\r\n", 6)};
    for (const auto& part : parts) must(form.find(part) != std::string::npos, "o formulário: " + part + " em " + form);
    must(loja.pedidos.anexar("a", doc).body.find("outros") == std::string::npos, "o que não foi dado");
}

void ao_abrir(aylis::Aylis& app, aylis_components::Form) {
    guarded(app, "ao_abrir", [&] {
        frmPrincipal.httpLoja.set_base_url(env("TEST_LOJA_URL"));
        check_loja();
        frmPrincipal.httpApi.set_base_url(env("TEST_API_URL"));
        must(!api().status.consultar().name.empty(), "o status");
        bool refused = false;
        try {
            api().conta.entrar("admin", "errada");
        } catch (const aylis::ApiFault& e) {
            refused = e.status == 401 && std::string(e.what()).find("HTTP") == std::string::npos;
        }
        must(refused, "a recusa");
        api().sign_in(api().conta.entrar("admin", env("TEST_PASSWORD")).token);
        api().anexos.acompanhar(frmPrincipal.evtAvisos);
    });
}

void avisos_open(aylis::Aylis& app, aylis_components::EventStreamClient) {
    guarded(app, "avisos_open", [&] {
        auto made = api().anexos.enviar("ação & nota #1.txt", big);
        must(made.size == 2000000 && made.owner == "admin", "o envio");
        clients::anexos::AnexosListarOptions options;
        options.search = "nota";
        options.limit = 5;
        must(api().anexos.listar(options).items.at(0).id == made.id, "a lista");
        must(api().anexos.baixar(made.id).body == big, "o download");
        auto file = api().anexos.baixar_to(made.id, env("TEST_DIR") + "/copia.txt");
        std::ifstream input(file, std::ios::binary);
        std::stringstream content;
        content << input.rdbuf();
        must(content.str() == big, "o arquivo");
        id = made.id;
        api().anexos.conversar(frmPrincipal.wsConversa, id);
    });
}

void avisos_event(aylis::Aylis& app, aylis_components::EventStreamClient, aylis_components::ServerEvent value) {
    guarded(app, "avisos_event", [&] {
        if (value.event == "enviado") {
            // Chega no meio da espera de outro pedido: uma espera dentro da outra.
            must(api().anexos.listar().items.size() == 1, "a lista de dentro");
            sent = true;
        }
        if (value.event == "apagado") deleted = true;
        check_end(app);
    });
}

void avisos_error(aylis::Aylis& app, aylis_components::EventStreamClient, std::string value) { finish(app, "os avisos: " + value); }

void conversa_open(aylis::Aylis& app, aylis_components::WebSocketClient sender) {
    guarded(app, "conversa_open", [&] { sender.send("chegou?"); });
}

void conversa_message(aylis::Aylis& app, aylis_components::WebSocketClient, std::string value) {
    guarded(app, "conversa_message", [&] {
        must(value.find("\"text\":\"chegou?\"") != std::string::npos, "a mensagem: " + value);
        api().anexos.excluir(id);
        int status = 0;
        try {
            api().anexos.consultar(id);
        } catch (const aylis::ApiFault& e) {
            status = e.status;
        }
        must(status == 404, "o apagado");
        gone = true;
        check_end(app);
    });
}

}  // namespace frm_principal
