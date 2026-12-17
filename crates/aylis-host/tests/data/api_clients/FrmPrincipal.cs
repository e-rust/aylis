// A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs).

using System.Text;
using System.Text.Json.Nodes;
using App.Clients;
using AylisClient;
using static App.Forms.Components;

namespace App.Forms;

public static class FrmPrincipal
{
    static string id = "";
    // Uns 2 MB.
    static readonly string Big = string.Concat(Enumerable.Repeat("olá", 500_000));
    static bool sent, deleted, gone;

    static string Env(string name) => Environment.GetEnvironmentVariable(name)!;
    static Anexos Api() => new(frmPrincipal.httpApi);

    static void Must(bool ok, string what)
    {
        if (!ok) throw new Exception(what);
    }

    static void Finish(Aylis aylis, string text)
    {
        File.WriteAllText(Path.Combine(Env("TEST_DIR"), "out.txt"), text);
        aylis.Send("close");
    }

    static void Guarded(Aylis aylis, string name, Action body)
    {
        try { body(); }
        catch (Exception e) { Finish(aylis, $"{name}: {e.GetType().Name}: {e.Message}"); }
    }

    static void CheckEnd(Aylis aylis)
    {
        if (sent && deleted && gone) Finish(aylis, "ok");
    }

    static void CheckLoja()
    {
        var loja = new Loja(frmPrincipal.httpLoja);
        loja.SignInWithKey("chave");
        var pedido = new Loja.PedidosPedido
        {
            Id = 9007199254740993, Class = "ação \"1\"",
            Itens = new() { new() { Nome = "a", Qtd = 2 } }, Matriz = new() { new() { 1, 2 }, new() },
            ValorTotal = 1.5, Cliente = new() { Nome = "c" }, Notas = new() { 0.5 }, Extra = JsonNode.Parse("{\"x\":[1]}"),
        };
        var same = loja.Pedidos.Gravar(new DateOnly(2026, 2, 1), new() { pedido }, tag: new() { "a b", "c" }, xLoja: 7)[0];
        Must(same.Id == pedido.Id && same.Class == pedido.Class && same.Itens[0].Qtd == 2 && same.Matriz[0][1] == 2 && same.Matriz[1].Count == 0, "o pedido");
        Must(same.Type is null && same.Pago is null && same.ValorTotal == 1.5 && same.Cliente!.Nome == "c" && same.Notas![0] == 0.5 && same.Extra!["x"]![0]!.GetValue<int>() == 1, "os opcionais");
        loja.SignInWithPassword("ana", "s:1");
        Must(loja.Pedidos.Mudar(3, "n").Item is null, "o item vazio");
        var changed = loja.Pedidos.Mudar(3, "n", end: true, item: new() { Nome = "z", Qtd = 1 });
        Must(changed.Nome == "n" && changed.End == true && changed.Item!.Nome == "z", "o mudar");
        // Maior que uma mensagem da ponte: o corpo vem em pedaços.
        var big = string.Concat(Enumerable.Repeat("ç\"\\\n", 200_000));
        Must(loja.Pedidos.Mudar(3, big).Nome == big, "o texto grande");
        var form = loja.Pedidos.Anexar("olá", new ApiUpload("a.bin", [0, 255]), copias: 2, outros: new() { ApiUpload.FromFile(Path.Combine(Env("TEST_DIR"), "disco.txt")) });
        foreach (var part in new[] { "name=\"nome\"\r\n\r\nolá", "filename=\"a.bin\"", "name=\"copias\"\r\n\r\n2", "filename=\"disco.txt\"\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ndo disco" })
            Must(form.Text.Contains(part), $"o formulário: {part} em {form.Text}");
        Must(form.Body.AsSpan().IndexOf(new byte[] { 13, 10, 0, 255, 13, 10 }) > 0, "os bytes");
        Must(!loja.Pedidos.Anexar("a", new ApiUpload("b", [])).Text.Contains("outros"), "o que não foi dado");
    }

    public static void ao_abrir(Aylis aylis, AylisUi.Form sender) => Guarded(aylis, "ao_abrir", () =>
    {
        frmPrincipal.httpLoja.BaseUrl = Env("TEST_LOJA_URL");
        CheckLoja();
        frmPrincipal.httpApi.BaseUrl = Env("TEST_API_URL");
        var api = Api();
        Must(api.Status.Consultar().Name != "", "o status");
        ApiFault? refused = null;
        try { api.Conta.Entrar("admin", "errada"); }
        catch (ApiFault e) { refused = e; }
        Must(refused is { IsUnauthorized: true } && !refused.Message.Contains("HTTP"), "a recusa");
        api.SignIn(api.Conta.Entrar("admin", Env("TEST_PASSWORD")).Token);
        api.AnexosRoutes.Acompanhar(frmPrincipal.evtAvisos);
    });

    public static void avisos_open(Aylis aylis, AylisUi.EventStreamClient sender) => Guarded(aylis, "avisos_open", () =>
    {
        var api = Api();
        var item = api.AnexosRoutes.Enviar("ação & nota #1.txt", Encoding.UTF8.GetBytes(Big));
        Must(item.Size == 2_000_000 && item.Owner == "admin", "o envio");
        Must(api.AnexosRoutes.Listar(search: "nota", limit: 5).Items[0].Id == item.Id, "a lista");
        Must(Encoding.UTF8.GetString(api.AnexosRoutes.Baixar(item.Id).Body) == Big, "o download");
        var file = api.AnexosRoutes.BaixarTo(item.Id, Path.Combine(Env("TEST_DIR"), "copia.txt"));
        Must(File.ReadAllText(file) == Big, "o arquivo");
        id = item.Id;
        api.AnexosRoutes.Conversar(frmPrincipal.wsConversa, id);
    });

    public static void avisos_event(Aylis aylis, AylisUi.EventStreamClient sender, global::App.Forms.ServerEvent value) => Guarded(aylis, "avisos_event", () =>
    {
        if (value.Event == "enviado")
        {
            // Chega no meio da espera de outro pedido: uma espera dentro da outra.
            Must(Api().AnexosRoutes.Listar().Items.Count == 1, "a lista de dentro");
            sent = true;
        }
        if (value.Event == "apagado") deleted = true;
        CheckEnd(aylis);
    });

    public static void avisos_error(Aylis aylis, AylisUi.EventStreamClient sender, string value) => Finish(aylis, "os avisos: " + value);

    public static void conversa_open(Aylis aylis, AylisUi.WebSocketClient sender) => Guarded(aylis, "conversa_open", () => sender.Send("chegou?"));

    public static void conversa_message(Aylis aylis, AylisUi.WebSocketClient sender, string value) => Guarded(aylis, "conversa_message", () =>
    {
        Must(value.Contains("\"text\":\"chegou?\""), "a mensagem: " + value);
        Api().AnexosRoutes.Excluir(id);
        int status = 0;
        try { Api().AnexosRoutes.Consultar(id); }
        catch (ApiFault e) { status = e.Status; }
        Must(status == 404, $"o apagado: {status}");
        gone = true;
        CheckEnd(aylis);
    });
}
