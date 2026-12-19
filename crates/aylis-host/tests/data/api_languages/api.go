package api

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"time"

	"aylis.dev/cliente/aylis"
)

type DmPrincipal struct{}

func (DmPrincipal) somar(req DmPrincipalSomarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	soma := float64(req.A)
	if req.B != nil {
		soma += *req.B
	}
	var volta any
	if req.Volta != nil {
		volta = req.Volta.Format("2006-01-02")
	}
	return aylis.ApiJSON(aylis.M{"soma": soma, "dia": req.Dia.Format("2006-01-02"), "volta": volta}), nil
}

func (DmPrincipal) ecoar(req DmPrincipalEcoarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return aylis.ApiJSON(aylis.M{"nomeCompleto": req.NomeCompleto, "ligado": req.Ligado, "lista": req.Lista, "dados": req.Dados}), nil
}

func (DmPrincipal) pedir(req DmPrincipalPedirRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	pedido := req.Pedido
	total, primeiro := int64(-1), ""
	if pedido.Itens != nil {
		total = 0
		for _, item := range pedido.Itens {
			total += item.Qtd
		}
		if len(pedido.Itens) > 0 {
			primeiro = pedido.Itens[0].Produto
		}
	}
	return aylis.ApiJSON(aylis.M{"numero": pedido.Numero, "cliente": pedido.Cliente.NomeCompleto, "vip": pedido.Cliente.Vip, "total": total, "primeiro": primeiro, "left": req.AreaLeft}), nil
}

func (DmPrincipal) recusar(req DmPrincipalRecusarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return nil, aylis.ApiConflict("O mês já fechou")
}

func (DmPrincipal) quebrar(req DmPrincipalQuebrarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return nil, errors.New("segredo interno")
}

func (DmPrincipal) relatorio(req DmPrincipalRelatorioRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return aylis.ApiBytes("text/csv", []byte("a;b\n1;ç\n")).WithStatus(202).WithHeader("x-linhas", "2").WithDownload("relatorio.csv"), nil
}

func (DmPrincipal) esperar(req DmPrincipalEsperarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	time.Sleep(300 * time.Millisecond)
	return aylis.ApiNoContent(), nil
}

func (DmPrincipal) enviar(req DmPrincipalEnviarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	f := req.Arquivo
	path := filepath.Join(os.Getenv("TEST_DIR"), "enviado.bin")
	if err := f.Save(path); err != nil {
		return nil, err
	}
	info, err := os.Stat(path)
	if err != nil {
		return nil, err
	}
	content, err := f.Bytes()
	if err != nil {
		return nil, err
	}
	total := 0
	for _, b := range content {
		total += int(b)
	}
	return aylis.ApiCreated(aylis.M{"nome": f.Name, "tipo": f.ContentType, "tamanho": f.Size, "bytes": total, "gravado": info.Size(), "legenda": req.Legenda}), nil
}

func (DmPrincipal) gravar(req DmPrincipalGravarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	var gravadas int64
	err := ctx.Transaction(func(db *aylis.ApiDb) error {
		for _, saldo := range []int{10, -10} {
			n, err := db.Execute("insert into contas (nome, saldo) values (:nome, :saldo)", aylis.M{"nome": req.Nome, "saldo": saldo})
			if err != nil {
				return err
			}
			gravadas += n
			if req.Falhar != nil && *req.Falhar {
				return aylis.ApiBadRequest("falhou no meio")
			}
		}
		return nil
	})
	if err != nil {
		return nil, err
	}
	return aylis.ApiJSON(aylis.M{"gravadas": gravadas}), nil
}

type conta struct {
	ID    int64  `json:"id"`
	Nome  string `json:"nome"`
	Saldo int64  `json:"saldo"`
}

func (DmPrincipal) contas(req DmPrincipalContasRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	marks, err := ctx.Db().Value("select count(*) from marcas", nil)
	if err != nil {
		return nil, err
	}
	rows := []conta{}
	if err := ctx.Db("db").QueryInto(&rows, "select id, nome, saldo from contas order by id", nil); err != nil {
		return nil, err
	}
	return aylis.ApiJSON(rows).WithHeader("x-marcas", fmt.Sprint(marks)), nil
}

func (DmPrincipal) entrar(req DmPrincipalEntrarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	stored, err := ctx.HashPassword("s3nha ç")
	if err != nil {
		return nil, err
	}
	if good, err := ctx.VerifyPassword(req.Senha, stored); err != nil || !good {
		return nil, aylis.ApiUnauthorized()
	}
	tokens, err := ctx.OpenSession(&aylis.ApiUser{ID: "7", Permissions: []string{"ler"}, Claims: aylis.M{"empresa": 3}})
	return aylis.ApiJSON(tokens), err
}

func (DmPrincipal) renovar(req DmPrincipalRenovarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	tokens, err := ctx.RenewSession(req.Token, func(user *aylis.ApiUser) (*aylis.ApiUser, error) {
		// O banco no meio da troca.
		if _, err := ctx.Db().Value("select count(*) from contas", nil); err != nil {
			return nil, err
		}
		return &aylis.ApiUser{ID: user.ID, Permissions: []string{"ler"}, Claims: user.Claims}, nil
	})
	return aylis.ApiJSON(tokens), err
}

func (DmPrincipal) eu(req DmPrincipalEuRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return aylis.ApiJSON(aylis.M{"id": ctx.User.ID, "empresa": ctx.User.Claims["empresa"], "kind": ctx.User.Claims["kind"]}), nil
}

func (DmPrincipal) sair(req DmPrincipalSairRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	return aylis.ApiNoContent(), ctx.CloseSession()
}

func (DmPrincipal) avisar(req DmPrincipalAvisarRequest, ctx *aylis.ApiContext) (*aylis.ApiResponse, error) {
	n, err := ctx.Sockets("avisos").Send(aylis.M{"texto": req.Texto})
	return aylis.ApiJSON(aylis.M{"enviados": n}), err
}

func (DmPrincipal) ouvir(req DmPrincipalOuvirRequest, socket *aylis.ApiSocket, ctx *aylis.ApiContext) error {
	socket.Join("avisos")
	return nil
}

func (DmPrincipal) conversar(req DmPrincipalConversarRequest, socket *aylis.ApiSocket, ctx *aylis.ApiContext) error {
	if req.Sala == "proibida" {
		return aylis.ApiForbidden()
	}
	socket.Join(req.Sala)
	socket.Send("bem-vindo a " + req.Sala)
	return nil
}

func (DmPrincipal) conversar_message(req DmPrincipalConversarRequest, message aylis.ApiMessage, socket *aylis.ApiSocket, ctx *aylis.ApiContext) error {
	if n := len(message.Data); n > 0 {
		back := make([]byte, n)
		for i, b := range message.Data {
			back[n-1-i] = b
		}
		socket.Send(back)
		return nil
	}
	var fala struct{ Texto string }
	if err := message.Read(&fala); err != nil {
		return err
	}
	room := ctx.Sockets(req.Sala)
	online, err := room.Count()
	if err != nil {
		return err
	}
	_, err = room.Send(aylis.ApiMessageJSON(aylis.M{"sala": req.Sala, "texto": fala.Texto, "ligados": online}, "fala"))
	return err
}

func (DmPrincipal) conversar_close(req DmPrincipalConversarRequest, socket *aylis.ApiSocket, ctx *aylis.ApiContext) error {
	_, err := ctx.Sockets(req.Sala).Send("saiu de " + req.Sala)
	return err
}

func (DmPrincipal) quem(credentials aylis.ApiCredentials, ctx *aylis.ApiContext) (*aylis.ApiUser, error) {
	if credentials.Kind == "token" {
		credentials.User.Claims["kind"] = "token"
		return credentials.User, nil
	}
	switch credentials.Key {
	case "robo":
		return &aylis.ApiUser{ID: "robo", Permissions: []string{"ler"}}, nil
	case "fraco":
		return &aylis.ApiUser{ID: "fraco"}, nil
	}
	return nil, aylis.ApiUnauthorized()
}

func (DmPrincipal) marcar(ctx *aylis.ApiContext) error {
	_, err := ctx.Db().Execute("insert into marcas (quando) values (:quando)", aylis.M{"quando": "agora"})
	return err
}

func (DmPrincipal) conferir(change *aylis.ApiChange, ctx *aylis.ApiContext) error {
	if valor, ok := change.Value("valor").(int64); ok && valor < 0 {
		return aylis.ApiBadRequest("valor negativo")
	}
	n, err := ctx.Db().Value("select 1 + 1", nil)
	change.New["situacao"] = fmt.Sprintf("conferido %v", n)
	return err
}
