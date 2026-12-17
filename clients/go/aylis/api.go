package aylis

import (
	"encoding/base64"
	"encoding/json"
	"errors"
	"strings"
	"time"
)

// O maior corpo que o código recebe de uma API: a tela pode estar no navegador de qualquer um, e não
// enche a memória do servidor.
const apiReplyMax = 256 * 1024 * 1024

// ApiFault é por que um pedido a uma API não deu certo. O texto (Error()) já serve para o usuário.
type ApiFault struct {
	// O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo).
	Status  int    `json:"status"`
	Message string `json:"message"`
	// Os campos recusados, com o motivo de cada um.
	Fields []ApiFieldFault `json:"fields"`
	// O corpo da resposta, como veio.
	Body string `json:"body"`
}

// ApiFieldFault é um campo recusado.
type ApiFieldFault struct {
	Field   string `json:"field"`
	Message string `json:"message"`
}

func (f *ApiFault) Error() string { return f.Message }

// IsUnauthorized diz se falta entrar, ou se o token venceu.
func (f *ApiFault) IsUnauthorized() bool { return f.Status == 401 }

// IsOffline diz se a API não respondeu.
func (f *ApiFault) IsOffline() bool { return f.Status == 0 }

// ApiUpload é um arquivo para o campo de um formulário de uma API: os bytes, ou um do disco (veja
// ApiUploadFile).
type ApiUpload struct {
	// Name é o nome que a API recebe.
	Name string `json:"name,omitempty"`
	// Type é o Content-Type; vazio: o da extensão do nome.
	Type string `json:"type,omitempty"`
	Body []byte `json:"body"`
	// Path é um arquivo do computador da tela, lido por ela.
	Path string `json:"path,omitempty"`
}

// ApiUploadFile manda um arquivo do computador da tela, lido por ela. É o que serve para um arquivo
// grande: os bytes não passam pela ligação entre a tela e o código.
func ApiUploadFile(path string) ApiUpload { return ApiUpload{Path: path} }

// ApiReply é a resposta de uma rota como veio: o status, os cabeçalhos (em minúsculas) e os bytes.
type ApiReply struct {
	Status  int
	Headers map[string]string
	Body    []byte
}

// ApiBase é a base do cliente gerado de uma API (src/clients). Os pedidos vão pelo HttpClient do
// form, com o BaseUrl, os limites e a credencial dele.
type ApiBase struct {
	App  *Aylis
	HTTP Ref
	// O cabeçalho da chave de API, se a API aceita uma.
	KeyHeader string
}

// Opt é o endereço de um valor, para os campos opcionais: ListarOptions{Busca: aylis.Opt("nota")}.
func Opt[T any](value T) *T { return &value }

// SignIn manda o token em todos os pedidos deste HttpClient.
func (b ApiBase) SignIn(token string) error {
	return b.Credential(M{"header": "Authorization", "value": "Bearer " + token})
}

// SignOut esquece a credencial.
func (b ApiBase) SignOut() error {
	if b.KeyHeader != "" {
		if err := b.Credential(M{"header": b.KeyHeader}); err != nil {
			return err
		}
	}
	return b.Credential(M{"header": "Authorization"})
}

// Credential põe ou tira uma credencial (o código gerado usa).
func (b ApiBase) Credential(fields M) error {
	fields["target"] = b.HTTP.ComponentID()
	_, err := b.App.Call("api_credential", fields)
	return err
}

// Call chama uma rota e espera a resposta, com os eventos rodando (o código gerado usa). A recusa
// da API volta como *ApiFault.
func (b ApiBase) Call(method, path string, parts M) (M, error) {
	parts["target"] = b.HTTP.ComponentID()
	parts["method"] = method
	parts["path"] = path
	result, err := b.App.waitCall("api_call", parts)
	if err != nil {
		return nil, err
	}
	reply, _ := result.(M)
	if fault, ok := reply["fault"]; ok {
		out := &ApiFault{}
		text, _ := json.Marshal(fault)
		if err := json.Unmarshal(text, out); err != nil {
			return nil, err
		}
		return nil, out
	}
	// Uma resposta grande vem em pedaços: a ponte não aceita uma mensagem enorme da tela.
	more := reply["more"]
	if more == nil {
		return reply, nil
	}
	var body strings.Builder
	first, _ := reply["body"].(string)
	body.WriteString(first)
	for more != nil {
		result, err := b.App.Call("api_part", M{"more": more})
		if err != nil {
			return nil, err
		}
		part, _ := result.(M)
		text, _ := part["body"].(string)
		body.WriteString(text)
		more = part["more"]
		if text == "" || body.Len() > apiReplyMax {
			return nil, errors.New("a resposta da API é grande demais para o código: grave-a em disco (a função To)")
		}
	}
	reply["body"] = body.String()
	return reply, nil
}

// CallJSON chama a rota e lê a resposta em out.
func (b ApiBase) CallJSON(method, path string, parts M, out any) error {
	reply, err := b.Call(method, path, parts)
	if err != nil {
		return err
	}
	body, _ := reply["body"].(string)
	return json.Unmarshal([]byte(body), out)
}

// CallRaw chama a rota e devolve a resposta como veio.
func (b ApiBase) CallRaw(method, path string, parts M) (ApiReply, error) {
	parts["bytes"] = true
	reply, err := b.Call(method, path, parts)
	if err != nil {
		return ApiReply{}, err
	}
	out := ApiReply{Status: int(number(reply["status"])), Headers: map[string]string{}}
	headers, _ := reply["headers"].(M)
	for name, value := range headers {
		out.Headers[name], _ = value.(string)
	}
	body, _ := reply["body"].(string)
	out.Body, err = base64.StdEncoding.DecodeString(body)
	return out, err
}

// CallSave chama a rota e grava a resposta em file; devolve o caminho.
func (b ApiBase) CallSave(method, path, file string, parts M) (string, error) {
	parts["save_to"] = file
	reply, err := b.Call(method, path, parts)
	if err != nil {
		return "", err
	}
	out, _ := reply["file"].(string)
	return out, nil
}

// OpenSocket liga um WebSocketClient na rota.
func (b ApiBase) OpenSocket(socket Ref, path string, parts M) error {
	parts["socket"] = socket.ComponentID()
	parts["key_header"] = b.KeyHeader
	_, err := b.Call("GET", path, parts)
	return err
}

// OpenEvents liga um EventStreamClient na rota.
func (b ApiBase) OpenEvents(events Ref, path string, parts M) error {
	parts["events"] = events.ComponentID()
	_, err := b.Call("GET", path, parts)
	return err
}

// ApiDate escreve uma data como a API espera (nil continua nil).
func ApiDate(value *time.Time) any {
	if value == nil {
		return nil
	}
	return value.Format("2006-01-02")
}
