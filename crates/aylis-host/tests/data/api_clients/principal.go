// A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs).

package forms

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"time"

	"app/src/clients/anexos"
	"app/src/clients/loja"
	"aylis.dev/cliente/aylis"
)

// FrmPrincipal reúne os handlers do form frmPrincipal.
type FrmPrincipal struct{}

var id string

// Uns 2 MB.
var big = strings.Repeat("olá", 500_000)
var sent, deleted, gone bool

func finish(app *aylis.Aylis, text string) {
	_ = os.WriteFile(filepath.Join(os.Getenv("TEST_DIR"), "out.txt"), []byte(text), 0o644)
	app.Send("close", nil)
}

func must(ok bool, what string, more ...any) {
	if !ok {
		panic(what + " " + fmt.Sprint(more...))
	}
}

func guarded(app *aylis.Aylis, name string) {
	if e := recover(); e != nil {
		finish(app, name+": "+fmt.Sprint(e))
	}
}

func checkEnd(app *aylis.Aylis) {
	if sent && deleted && gone {
		finish(app, "ok")
	}
}

func checkLoja(app *aylis.Aylis) {
	api := loja.New(app, frmPrincipal.httpLoja)
	must(api.SignInWithKey("chave") == nil, "a chave")
	pedido := loja.PedidosPedido{
		Id: 9007199254740993, Class: "ação \"1\"", Itens: []loja.PedidosItem{{Nome: "a", Qtd: 2}}, Matriz: [][]int64{{1, 2}, {}},
		ValorTotal: aylis.Opt(1.5), Cliente: &loja.PedidosItem{Nome: "c"}, Notas: []float64{0.5}, Extra: map[string]any{"x": []any{"1"}},
	}
	same, err := api.Pedidos.Gravar(time.Date(2026, 2, 1, 0, 0, 0, 0, time.Local), []loja.PedidosPedido{pedido}, loja.PedidosGravarOptions{Tag: []string{"a b", "c"}, XLoja: aylis.Opt(int64(7))})
	must(err == nil && len(same) == 1 && reflect.DeepEqual(same[0], pedido), "o pedido", same, err)
	must(api.SignInWithPassword("ana", "s:1") == nil, "a senha")
	empty, err := api.Pedidos.Mudar(3, "n", loja.PedidosMudarOptions{})
	must(err == nil && empty.Item == nil, "o item vazio", err)
	changed, err := api.Pedidos.Mudar(3, "n", loja.PedidosMudarOptions{End: aylis.Opt(true), Item: &loja.PedidosItem{Nome: "z", Qtd: 1}})
	must(err == nil && *changed.Nome == "n" && *changed.End && changed.Item.Nome == "z", "o mudar", err)
	// Maior que uma mensagem da ponte: o corpo vem em pedaços.
	text := strings.Repeat("ç\"\\\n", 200_000)
	whole, err := api.Pedidos.Mudar(3, text, loja.PedidosMudarOptions{})
	must(err == nil && *whole.Nome == text, "o texto grande", err)

	disk := aylis.ApiUploadFile(filepath.Join(os.Getenv("TEST_DIR"), "disco.txt"))
	form, err := api.Pedidos.Anexar("olá", aylis.ApiUpload{Name: "a.bin", Body: []byte{0, 255}}, loja.PedidosAnexarOptions{Copias: aylis.Opt(int64(2)), Outros: []aylis.ApiUpload{disk}})
	must(err == nil, "o formulário", err)
	for _, part := range []string{"name=\"nome\"\r\n\r\nolá", "filename=\"a.bin\"", "name=\"copias\"\r\n\r\n2", "filename=\"disco.txt\"\r\nContent-Type: text/plain; charset=utf-8\r\n\r\ndo disco", "\r\n\x00\xff\r\n"} {
		must(strings.Contains(string(form.Body), part), "o formulário", part, string(form.Body))
	}
	form, err = api.Pedidos.Anexar("a", aylis.ApiUpload{Name: "b"}, loja.PedidosAnexarOptions{})
	must(err == nil && !strings.Contains(string(form.Body), "outros"), "o que não foi dado", err)
}

func (f FrmPrincipal) ao_abrir(app *aylis.Aylis, sender aylisForm) {
	defer guarded(app, "ao_abrir")
	frmPrincipal.httpLoja.SetBaseUrl(os.Getenv("TEST_LOJA_URL"))
	checkLoja(app)
	frmPrincipal.httpApi.SetBaseUrl(os.Getenv("TEST_API_URL"))
	api := anexos.New(app, frmPrincipal.httpApi)
	status, err := api.Status.Consultar()
	must(err == nil && status.Name != "", "o status", err)
	_, err = api.Conta.Entrar("admin", "errada")
	var fault *aylis.ApiFault
	must(errors.As(err, &fault) && fault.Status == 401 && !strings.Contains(fault.Message, "HTTP"), "a recusa", err)
	session, err := api.Conta.Entrar("admin", os.Getenv("TEST_PASSWORD"))
	must(err == nil, "o login", err)
	must(api.SignIn(session.Token) == nil, "o token")
	err = api.Anexos.Acompanhar(frmPrincipal.evtAvisos)
	must(err == nil, "os avisos", err)
}

func (f FrmPrincipal) avisos_open(app *aylis.Aylis, sender aylisEventStreamClient) {
	defer guarded(app, "avisos_open")
	api := anexos.New(app, frmPrincipal.httpApi)
	item, err := api.Anexos.Enviar("ação & nota #1.txt", []byte(big))
	must(err == nil && item.Size == 2_000_000 && item.Owner == "admin", "o envio", err)
	page, err := api.Anexos.Listar(anexos.AnexosListarOptions{Search: aylis.Opt("nota"), Limit: aylis.Opt(int64(5))})
	must(err == nil && page.Items[0].Id == item.Id, "a lista", err)
	reply, err := api.Anexos.Baixar(item.Id)
	must(err == nil && string(reply.Body) == big, "o download", err)
	file, err := api.Anexos.BaixarTo(item.Id, filepath.Join(os.Getenv("TEST_DIR"), "copia.txt"))
	must(err == nil, "o arquivo", err)
	content, err := os.ReadFile(file)
	must(err == nil && string(content) == big, "o arquivo", err)
	id = item.Id
	err = api.Anexos.Conversar(frmPrincipal.wsConversa, id)
	must(err == nil, "a conversa", err)
}

func (f FrmPrincipal) avisos_event(app *aylis.Aylis, sender aylisEventStreamClient, value ServerEvent) {
	defer guarded(app, "avisos_event")
	if value.Event == "enviado" {
		// Chega no meio da espera de outro pedido: uma espera dentro da outra.
		page, err := anexos.New(app, frmPrincipal.httpApi).Anexos.Listar(anexos.AnexosListarOptions{})
		must(err == nil && len(page.Items) == 1, "a lista de dentro", err)
		sent = true
	}
	if value.Event == "apagado" {
		deleted = true
	}
	checkEnd(app)
}

func (f FrmPrincipal) avisos_error(app *aylis.Aylis, sender aylisEventStreamClient, value string) {
	finish(app, "os avisos: "+value)
}

func (f FrmPrincipal) conversa_open(app *aylis.Aylis, sender aylisWebSocketClient) {
	defer guarded(app, "conversa_open")
	sender.Send("chegou?")
}

func (f FrmPrincipal) conversa_message(app *aylis.Aylis, sender aylisWebSocketClient, value string) {
	defer guarded(app, "conversa_message")
	must(strings.Contains(value, `"text":"chegou?"`), "a mensagem", value)
	api := anexos.New(app, frmPrincipal.httpApi)
	err := api.Anexos.Excluir(id)
	must(err == nil, "a exclusão", err)
	_, err = api.Anexos.Consultar(id)
	var fault *aylis.ApiFault
	must(errors.As(err, &fault) && fault.Status == 404, "o apagado", err)
	gone = true
	checkEnd(app)
}
