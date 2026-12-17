// A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs).

package forms;

import static forms.Components.frmPrincipal;

import clients.Anexos;
import clients.Loja;
import dev.aylis.ApiFault;
import dev.aylis.Aylis;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.List;
import java.util.Map;

public final class FrmPrincipal {
    static String id = "";
    // Uns 2 MB.
    static final String BIG = "olá".repeat(500_000);
    static boolean sent, deleted, gone;

    interface Body {
        void run() throws Exception;
    }

    static Anexos api() {
        return new Anexos(frmPrincipal.httpApi);
    }

    static void must(boolean ok, String what) {
        if (!ok) throw new IllegalStateException(what);
    }

    static void finish(Aylis aylis, String text) {
        try {
            Files.writeString(Path.of(System.getenv("TEST_DIR"), "out.txt"), text);
        } catch (java.io.IOException e) {
            System.err.println(e);
        }
        aylis.send("close");
    }

    static void guarded(Aylis aylis, String name, Body body) {
        try {
            body.run();
        } catch (Exception e) {
            finish(aylis, name + ": " + e);
        }
    }

    static void checkEnd(Aylis aylis) {
        if (sent && deleted && gone) finish(aylis, "ok");
    }

    static Loja.PedidosItem item(String nome, long qtd) {
        var out = new Loja.PedidosItem();
        out.nome = nome;
        out.qtd = qtd;
        return out;
    }

    static void checkLoja() {
        var loja = new Loja(frmPrincipal.httpLoja);
        loja.signInWithKey("chave");
        var pedido = new Loja.PedidosPedido();
        pedido.id = 9007199254740993L;
        pedido.class_ = "ação \"1\"";
        pedido.itens = List.of(item("a", 2));
        pedido.matriz = List.of(List.of(1L, 2L), List.of());
        pedido.valorTotal = 1.5;
        pedido.cliente = item("c", 0);
        pedido.notas = List.of(0.5);
        pedido.extra = Map.of("x", List.of(1));
        var same = loja.pedidos.gravar(LocalDate.of(2026, 2, 1), List.of(pedido), new Loja.PedidosGravarOptions().tag(List.of("a b", "c")).xLoja(7L)).get(0);
        must(same.id == pedido.id, "o id: " + same.id);
        must(same.class_.equals(pedido.class_) && same.itens.get(0).qtd == 2 && same.matriz.equals(pedido.matriz), "o pedido");
        must(same.type == null && same.pago == null && same.valorTotal == 1.5 && same.cliente.nome.equals("c") && same.notas.equals(pedido.notas) && same.extra instanceof Map<?, ?> m && m.containsKey("x"), "os opcionais");
        loja.signInWithPassword("ana", "s:1");
        must(loja.pedidos.mudar(3, "n").item == null, "o item vazio");
        var changed = loja.pedidos.mudar(3, "n", new Loja.PedidosMudarOptions().end(true).item(item("z", 1)));
        must(changed.nome.equals("n") && changed.end && changed.item.nome.equals("z"), "o mudar");
        // Maior que uma mensagem da ponte: o corpo vem em pedaços.
        var big = "ç\"\\\n".repeat(200_000);
        must(loja.pedidos.mudar(3, big).nome.equals(big), "o texto grande");
        var disk = dev.aylis.ApiUpload.fromFile(java.nio.file.Path.of(System.getenv("TEST_DIR"), "disco.txt").toString());
        var form = loja.pedidos.anexar("olá", new dev.aylis.ApiUpload("a.bin", new byte[] {0, -1}), new Loja.PedidosAnexarOptions().copias(2L).outros(List.of(disk)));
        for (var part : List.of("name=\"nome\"\r\n\r\nolá", "filename=\"a.bin\"", "name=\"copias\"\r\n\r\n2", "filename=\"disco.txt\"\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ndo disco"))
            must(form.text().contains(part), "o formulário: " + part + " em " + form.text());
        must(new String(form.body(), java.nio.charset.StandardCharsets.ISO_8859_1).contains("\r\n\0\377\r\n"), "os bytes");
        must(!loja.pedidos.anexar("a", new dev.aylis.ApiUpload("b", new byte[0])).text().contains("outros"), "o que não foi dado");
    }

    public static void ao_abrir(Aylis aylis, Components.Form sender) {
        guarded(aylis, "ao_abrir", () -> {
            frmPrincipal.httpLoja.setBaseUrl(System.getenv("TEST_LOJA_URL"));
            checkLoja();
            frmPrincipal.httpApi.setBaseUrl(System.getenv("TEST_API_URL"));
            must(!api().status.consultar().name.isEmpty(), "o status");
            ApiFault refused = null;
            try {
                api().conta.entrar("admin", "errada");
            } catch (ApiFault e) {
                refused = e;
            }
            must(refused != null && refused.isUnauthorized() && !refused.getMessage().contains("HTTP"), "a recusa");
            api().signIn(api().conta.entrar("admin", System.getenv("TEST_PASSWORD")).token);
            api().anexos.acompanhar(frmPrincipal.evtAvisos);
        });
    }

    public static void avisos_open(Aylis aylis, Components.EventStreamClient sender) {
        guarded(aylis, "avisos_open", () -> {
            var item = api().anexos.enviar("ação & nota #1.txt", BIG.getBytes(StandardCharsets.UTF_8));
            must(item.size == 2_000_000 && item.owner.equals("admin"), "o envio");
            must(api().anexos.listar(new Anexos.AnexosListarOptions().search("nota").limit(5L)).items.get(0).id.equals(item.id), "a lista");
            must(new String(api().anexos.baixar(item.id).body(), StandardCharsets.UTF_8).equals(BIG), "o download");
            var file = api().anexos.baixarTo(item.id, Path.of(System.getenv("TEST_DIR"), "copia.txt").toString());
            must(Files.readString(Path.of(file)).equals(BIG), "o arquivo");
            id = item.id;
            api().anexos.conversar(frmPrincipal.wsConversa, id);
        });
    }

    public static void avisos_event(Aylis aylis, Components.EventStreamClient sender, Components.ServerEvent value) {
        guarded(aylis, "avisos_event", () -> {
            if (value.event().equals("enviado")) {
                // Chega no meio da espera de outro pedido: uma espera dentro da outra.
                must(api().anexos.listar().items.size() == 1, "a lista de dentro");
                sent = true;
            }
            if (value.event().equals("apagado")) deleted = true;
            checkEnd(aylis);
        });
    }

    public static void avisos_error(Aylis aylis, Components.EventStreamClient sender, String value) {
        finish(aylis, "os avisos: " + value);
    }

    public static void conversa_open(Aylis aylis, Components.WebSocketClient sender) {
        guarded(aylis, "conversa_open", () -> sender.send("chegou?"));
    }

    public static void conversa_message(Aylis aylis, Components.WebSocketClient sender, String value) {
        guarded(aylis, "conversa_message", () -> {
            must(value.contains("\"text\":\"chegou?\""), "a mensagem: " + value);
            api().anexos.excluir(id);
            int status = 0;
            try {
                api().anexos.consultar(id);
            } catch (ApiFault e) {
                status = e.status;
            }
            must(status == 404, "o apagado: " + status);
            gone = true;
            checkEnd(aylis);
        });
    }
}
