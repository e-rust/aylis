package aylis

// As rotas de uma API (ApiServer): o servidor roda na tela, e o código, aqui.

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"runtime/debug"
	"strconv"
	"strings"
	"sync"
	"time"
)

// ApiError é a recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outro erro é
// um 500, e o texto dele fica só no log.
type ApiError struct {
	Status  int    `json:"status"`
	Message string `json:"message"`
	// O que está errado em cada parâmetro: o nome e o motivo.
	Fields [][2]string `json:"fields"`
	// Só para o log.
	Detail string `json:"detail"`
	// Em quantos segundos vale tentar de novo.
	RetryAfter *int64 `json:"retry_after"`
}

func (e *ApiError) Error() string {
	if e.Message == "" {
		return e.Detail
	}
	return e.Message
}

// ApiBadRequest é o 400.
func ApiBadRequest(message string) *ApiError { return &ApiError{Status: 400, Message: message} }

// ApiInvalid é o 400 de um parâmetro errado.
func ApiInvalid(field, message string) *ApiError {
	return &ApiError{Status: 400, Message: message, Fields: [][2]string{{field, message}}}
}

// ApiUnauthorized é o 401.
func ApiUnauthorized() *ApiError { return &ApiError{Status: 401, Message: "Não autorizado"} }

// ApiForbidden é o 403.
func ApiForbidden() *ApiError { return &ApiError{Status: 403, Message: "Sem permissão"} }

// ApiNotFound é o 404: ApiNotFound("Cliente") diz "Cliente não encontrado".
func ApiNotFound(what string) *ApiError {
	return &ApiError{Status: 404, Message: what + " não encontrado"}
}

// ApiConflict é o 409.
func ApiConflict(message string) *ApiError { return &ApiError{Status: 409, Message: message} }

// ApiNotImplemented é o 501.
func ApiNotImplemented() *ApiError {
	return &ApiError{Status: 501, Message: "Rota ainda não implementada"}
}

// ApiResponse é a resposta de uma rota.
type ApiResponse struct {
	body    M
	headers map[string]string
}

func apiResponse(body M) *ApiResponse {
	headers := map[string]string{}
	body["headers"] = headers
	return &ApiResponse{body, headers}
}

// ApiJSON é o 200 com o valor em JSON (um M, um struct, uma lista).
func ApiJSON(value any) *ApiResponse { return apiResponse(M{"json": value}) }

// ApiCreated é o 201 de um cadastro novo.
func ApiCreated(value any) *ApiResponse { return ApiJSON(value).WithStatus(201) }

// ApiText é o 200 com um texto.
func ApiText(text string) *ApiResponse { return apiResponse(M{"text": text}) }

// ApiBytes é o 200 com bytes.
func ApiBytes(contentType string, body []byte) *ApiResponse {
	return apiResponse(M{"base64": base64.StdEncoding.EncodeToString(body), "content_type": contentType})
}

// ApiSendFile manda um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar
// de onde parou.
func ApiSendFile(path, contentType string) *ApiResponse {
	return apiResponse(M{"file": path, "content_type": contentType})
}

// ApiNoContent é o 204.
func ApiNoContent() *ApiResponse { return apiResponse(M{}) }

// WithStatus troca o status.
func (r *ApiResponse) WithStatus(status int) *ApiResponse {
	r.body["status"] = status
	return r
}

// WithHeader acrescenta um cabeçalho.
func (r *ApiResponse) WithHeader(name, value string) *ApiResponse {
	r.headers[name] = value
	return r
}

// WithDownload faz o navegador gravar com este nome, em vez de abrir.
func (r *ApiResponse) WithDownload(name string) *ApiResponse {
	r.body["download"] = name
	return r
}

// ApiUser é quem chamou.
type ApiUser struct {
	ID          string   `json:"id"`
	Permissions []string `json:"permissions"`
	// O que mais vai no token (a empresa, o nome).
	Claims M `json:"claims"`
}

// Can diz se o usuário tem a permissão.
func (u *ApiUser) Can(permission string) bool {
	for _, p := range u.Permissions {
		if p == permission {
			return true
		}
	}
	return false
}

// UnmarshalJSON lê as Claims com os inteiros como int64.
func (u *ApiUser) UnmarshalJSON(data []byte) error {
	var raw struct {
		ID          string
		Permissions []string
		Claims      json.RawMessage
	}
	if err := json.Unmarshal(data, &raw); err != nil {
		return err
	}
	u.ID, u.Permissions, u.Claims = raw.ID, raw.Permissions, M(apiMap(raw.Claims))
	return nil
}

// ApiCredentials é o que o pedido trouxe para se identificar. Kind: token e openid (com o User já
// conferido), api_key (a Key), basic (Name e Password) ou custom.
type ApiCredentials struct {
	Kind     string   `json:"kind"`
	User     *ApiUser `json:"user"`
	Provider string   `json:"provider"`
	Key      string   `json:"key"`
	Name     string   `json:"name"`
	Password string   `json:"password"`
}

// ApiMessage é uma mensagem de uma rota que fica aberta: o texto ou, com Data, bytes.
type ApiMessage struct {
	Text  string
	Data  []byte
	Event string
	ID    string
}

// ApiMessageJSON é a mensagem com o valor em JSON e o nome do evento ("": sem).
func ApiMessageJSON(value any, event string) ApiMessage {
	text, err := json.Marshal(value)
	if err != nil {
		Log("mensagem inválida:", err)
	}
	return ApiMessage{Text: string(text), Event: event}
}

// Read lê o JSON que chegou em dest; um texto que não serve é um 400.
func (m ApiMessage) Read(dest any) error {
	data := m.Data
	if data == nil {
		data = []byte(m.Text)
	}
	if json.Unmarshal(data, dest) != nil {
		return ApiBadRequest("A mensagem não está no formato esperado")
	}
	return nil
}

// apiMessage: um ApiMessage, um texto, bytes ou um valor, que vai em JSON.
func apiMessage(value any) M {
	var m ApiMessage
	switch v := value.(type) {
	case ApiMessage:
		m = v
	case string:
		m = ApiMessage{Text: v}
	case []byte:
		m = ApiMessage{Data: v}
	default:
		m = ApiMessageJSON(v, "")
	}
	out := M{"event": m.Event, "id": m.ID}
	if m.Data != nil {
		out["base64"] = base64.StdEncoding.EncodeToString(m.Data)
	} else {
		out["text"] = m.Text
	}
	return out
}

// ApiSockets é quem está ligado num grupo, ou as conexões de um usuário.
type ApiSockets struct {
	ctx     *ApiContext
	by, who string
}

func (s *ApiSockets) ask(fields M) (int, error) {
	fields[s.by] = s.who
	var n int
	err := s.ctx.Ask("sockets", fields, &n)
	return n, err
}

// Send manda a todos (um ApiMessage, um texto, bytes ou um valor, que vai em JSON) e diz a quantos.
func (s *ApiSockets) Send(message any) (int, error) { return s.ask(M{"message": apiMessage(message)}) }

// Count diz quantos estão ligados.
func (s *ApiSockets) Count() (int, error) { return s.ask(M{}) }

// Close fecha as conexões.
func (s *ApiSockets) Close() error {
	_, err := s.ask(M{"close": true})
	return err
}

// ApiSocket é a conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com
// ela depois, ponha-a num grupo (Join) e use o ctx.Sockets.
type ApiSocket struct {
	ctx *ApiContext
	ID  string `json:"id"`
	// Os grupos em que está.
	Groups []string `json:"groups"`
}

// Send manda uma mensagem (um ApiMessage, um texto, bytes ou um valor, que vai em JSON).
func (s *ApiSocket) Send(message any) { s.ctx.tell("send", M{"message": apiMessage(message)}) }

// Join entra num grupo. Confira antes se quem chama pode ver o assunto.
func (s *ApiSocket) Join(group string) { s.ctx.tell("join", M{"group": group}) }

// Leave sai de um grupo.
func (s *ApiSocket) Leave(group string) { s.ctx.tell("leave", M{"group": group}) }

// Close fecha a conexão.
func (s *ApiSocket) Close() { s.ctx.tell("close", M{}) }

// ApiFile é um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um caminho.
type ApiFile struct {
	ctx         *ApiContext
	field       string
	index       int
	Name        string
	ContentType string
	Size        int64
}

// Bytes é o conteúdo.
func (f *ApiFile) Bytes() ([]byte, error) {
	return f.ctx.pieces("file", M{"name": f.field, "index": f.index})
}

// Save grava no disco, sem passar pela memória deste programa.
func (f *ApiFile) Save(path string) error {
	return f.ctx.Ask("save_file", M{"name": f.field, "index": f.index, "path": path}, nil)
}

// ApiDb é o banco da API (o Database do projeto), com o pool e o usuário nas triggers.
type ApiDb struct {
	ctx  *ApiContext
	name string
}

func (db *ApiDb) ask(op, sql string, params M, dest any) error {
	if params == nil {
		params = M{}
	}
	return db.ctx.Ask(op, M{"db": db.name, "sql": sql, "params": params}, dest)
}

type apiRows struct {
	Columns []string
	Rows    [][]json.RawMessage
}

// Query são as linhas, cada uma com as colunas pelo nome:
// db.Query("select * from x where id = :id", aylis.M{"id": 3}). Um inteiro vem como int64.
func (db *ApiDb) Query(sql string, params M) ([]M, error) {
	var found apiRows
	if err := db.ask("query", sql, params, &found); err != nil {
		return nil, err
	}
	rows := make([]M, 0, len(found.Rows))
	for _, row := range found.Rows {
		one := M{}
		for i, name := range found.Columns {
			one[name] = apiValue(row[i])
		}
		rows = append(rows, one)
	}
	return rows, nil
}

// QueryInto lê as linhas numa lista de struct (dest é o ponteiro para ela), com os nomes do JSON.
func (db *ApiDb) QueryInto(dest any, sql string, params M) error {
	var found apiRows
	if err := db.ask("query", sql, params, &found); err != nil {
		return err
	}
	rows := make([]map[string]json.RawMessage, 0, len(found.Rows))
	for _, row := range found.Rows {
		one := map[string]json.RawMessage{}
		for i, name := range found.Columns {
			one[name] = row[i]
		}
		rows = append(rows, one)
	}
	data, err := json.Marshal(rows)
	if err != nil {
		return err
	}
	return json.Unmarshal(data, dest)
}

// First é a primeira linha (nil: nenhuma).
func (db *ApiDb) First(sql string, params M) (M, error) {
	rows, err := db.Query(sql, params)
	if err != nil || len(rows) == 0 {
		return nil, err
	}
	return rows[0], nil
}

// Value é a primeira coluna da primeira linha (nil: nenhuma, ou nula).
func (db *ApiDb) Value(sql string, params M) (any, error) {
	var found apiRows
	if err := db.ask("query", sql, params, &found); err != nil || len(found.Rows) == 0 {
		return nil, err
	}
	return apiValue(found.Rows[0][0]), nil
}

// Execute roda um comando e devolve quantas linhas mudou.
func (db *ApiDb) Execute(sql string, params M) (int64, error) {
	var n int64
	err := db.ask("execute", sql, params, &n)
	return n, err
}

// Transaction é tudo ou nada: confirma quando job termina; um erro ou um panic desfaz.
func (db *ApiDb) Transaction(job func(db *ApiDb) error) error {
	if err := db.ctx.Ask("begin", M{"db": db.name}, nil); err != nil {
		return err
	}
	done := false
	defer func() {
		if !done {
			db.ctx.Ask("rollback", nil, nil)
		}
	}()
	if err := job(db); err != nil {
		return err
	}
	done = true
	return db.ctx.Ask("commit", nil, nil)
}

// ApiContext é o pedido em volta dos parâmetros. Vale só dentro da função da rota.
type ApiContext struct {
	write   func(M)
	number  int64
	mu      sync.Mutex
	answers chan map[string]json.RawMessage
	closed  <-chan struct{}

	Method string `json:"method"`
	Path   string `json:"path"`
	// O método e o caminho como no cadastro.
	Route string `json:"route"`
	Query string `json:"query"`
	// Os cabeçalhos, com o nome em minúsculas.
	Headers   map[string]string `json:"headers"`
	Remote    string            `json:"remote"`
	RequestID string            `json:"request_id"`
	// Quem chamou (nil numa rota pública).
	User *ApiUser `json:"user"`
}

// Header é o cabeçalho ("": não veio).
func (c *ApiContext) Header(name string) string { return c.Headers[strings.ToLower(name)] }

// Ask é um pedido ao servidor da API, pelo nome (docs/api.md tem a lista); dest recebe a resposta
// (nil: não interessa).
func (c *ApiContext) Ask(op string, fields M, dest any) error {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.send("api_ask", op, fields)
	var answer map[string]json.RawMessage
	select {
	case answer = <-c.answers:
	case <-c.closed:
		return &ApiError{Status: 503, Detail: "o servidor fechou"}
	}
	if raw, ok := answer["error"]; ok {
		failed := &ApiError{}
		if err := json.Unmarshal(raw, failed); err != nil {
			return err
		}
		return failed
	}
	if raw, ok := answer["result"]; ok && dest != nil {
		return json.Unmarshal(raw, dest)
	}
	return nil
}

func (c *ApiContext) tell(op string, fields M) { c.send("api_tell", op, fields) }

func (c *ApiContext) send(cmd, op string, fields M) {
	message := M{"cmd": cmd, "api": c.number, "op": op}
	for k, v := range fields {
		message[k] = v
	}
	c.write(message)
}

type apiPiece struct {
	Base64 []byte
	More   bool
}

func (c *ApiContext) pieces(op string, fields M) ([]byte, error) {
	body := []byte{}
	for {
		fields["offset"] = len(body)
		var piece apiPiece
		if err := c.Ask(op, fields, &piece); err != nil {
			return nil, err
		}
		body = append(body, piece.Base64...)
		if !piece.More {
			return body, nil
		}
	}
}

// Body é o corpo como veio.
func (c *ApiContext) Body() ([]byte, error) { return c.pieces("body", M{}) }

// Read é o próximo pedaço do corpo de uma rota com stream_body (vazio: acabou).
func (c *ApiContext) Read() ([]byte, error) {
	var piece apiPiece
	err := c.Ask("read", nil, &piece)
	return piece.Base64, err
}

// SaveBody grava o corpo de uma rota com stream_body num arquivo e devolve o tamanho.
func (c *ApiContext) SaveBody(path string) (int64, error) {
	var size int64
	err := c.Ask("save_body", M{"path": path}, &size)
	return size, err
}

// Db é o banco da API ou, com um nome, outro Database.
func (c *ApiContext) Db(name ...string) *ApiDb { return &ApiDb{c, strings.Join(name, "")} }

// Transaction é uma transação do banco da API: um erro desfaz.
func (c *ApiContext) Transaction(job func(db *ApiDb) error) error { return c.Db().Transaction(job) }

// IssueToken é o JWT do usuário, para a resposta do login.
func (c *ApiContext) IssueToken(user *ApiUser) (string, error) {
	var token string
	err := c.Ask("issue_token", M{"user": user.filled()}, &token)
	return token, err
}

// filled: sem listas nulas no JSON.
func (u *ApiUser) filled() M {
	permissions, claims := u.Permissions, u.Claims
	if permissions == nil {
		permissions = []string{}
	}
	if claims == nil {
		claims = M{}
	}
	return M{"id": u.ID, "permissions": permissions, "claims": claims}
}

// OpenSession abre uma sessão: os tokens de acesso e de renovação, prontos para devolver.
func (c *ApiContext) OpenSession(user *ApiUser) (M, error) {
	var tokens M
	err := c.Ask("open_session", M{"user": user.filled()}, &tokens)
	return tokens, err
}

// RenewSession troca o token de renovação. check recebe quem entrou e devolve o usuário como está
// agora, ou recusa com um ApiError (e a sessão fecha).
func (c *ApiContext) RenewSession(token string, check func(user *ApiUser) (*ApiUser, error)) (M, error) {
	var found struct{ Check *ApiUser }
	if err := c.Ask("renew_session", M{"token": token}, &found); err != nil {
		return nil, err
	}
	answer := M{}
	user, err := check(found.Check)
	var refused *ApiError
	switch {
	case errors.As(err, &refused):
		answer["error"] = refused.filled()
	case err != nil:
		return nil, err
	default:
		answer["user"] = user.filled()
	}
	var tokens M
	err = c.Ask("checked", answer, &tokens)
	return tokens, err
}

// CloseSession fecha a sessão de quem chamou.
func (c *ApiContext) CloseSession() error { return c.Ask("close_session", nil, nil) }

// Lock deixa um pedido por vez com este nome, até o fim da função; ocupado, é um 409.
func (c *ApiContext) Lock(name string) error { return c.Ask("lock", M{"name": name}, nil) }

// ClearCache limpa as respostas guardadas com este nome (o cache_names das rotas).
func (c *ApiContext) ClearCache(name string) error {
	return c.Ask("clear_cache", M{"name": name}, nil)
}

// Sockets é quem está ligado e entrou no grupo.
func (c *ApiContext) Sockets(group string) *ApiSockets { return &ApiSockets{c, "group", group} }

// UserSockets são as conexões de um usuário.
func (c *ApiContext) UserSockets(user string) *ApiSockets { return &ApiSockets{c, "user", user} }

// HashPassword é o que se guarda no lugar da senha.
func (c *ApiContext) HashPassword(password string) (string, error) {
	var hash string
	err := c.Ask("hash_password", M{"password": password}, &hash)
	return hash, err
}

// VerifyPassword confere a senha com o que foi guardado ("": não há usuário, e leva o mesmo tempo).
func (c *ApiContext) VerifyPassword(password, stored string) (bool, error) {
	var hash any
	if stored != "" {
		hash = stored
	}
	var good bool
	err := c.Ask("verify_password", M{"password": password, "hash": hash}, &good)
	return good, err
}

// ApiChange é um registro de um ApiTable prestes a ser gravado.
type ApiChange struct {
	Table string
	// insert, update ou delete.
	Kind string
	Key  M
	// O registro como está no banco (vazio numa inclusão).
	Old M
	// O que vai ser gravado: a função muda, tira e acrescenta à vontade.
	New M
}

// Value é o valor da coluna depois de gravar.
func (c *ApiChange) Value(column string) any {
	if v, ok := c.New[column]; ok {
		return v
	}
	return c.Old[column]
}

// ApiValues são os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui.
type ApiValues struct {
	ctx *ApiContext
	raw map[string]json.RawMessage
}

// Has diz se o parâmetro veio.
func (v *ApiValues) Has(name string) bool {
	raw, ok := v.raw[name]
	return ok && string(raw) != "null"
}

func (v *ApiValues) read(name string, dest any) {
	if v.Has(name) {
		if err := json.Unmarshal(v.raw[name], dest); err != nil {
			Log("o parâmetro", name+":", err)
		}
	}
}

// Text é um texto.
func (v *ApiValues) Text(name string) (out string) { v.read(name, &out); return }

// Integer é um inteiro.
func (v *ApiValues) Integer(name string) (out int64) { v.read(name, &out); return }

// Number é um número.
func (v *ApiValues) Number(name string) (out float64) { v.read(name, &out); return }

// Boolean é um sim ou não.
func (v *ApiValues) Boolean(name string) (out bool) { v.read(name, &out); return }

// Date é um dia (a hora zero, em UTC).
func (v *ApiValues) Date(name string) time.Time {
	day, _, _ := strings.Cut(v.Text(name), "T")
	out, _ := time.Parse("2006-01-02", day)
	return out
}

// List é uma lista (nil: não veio).
func (v *ApiValues) List(name string) []any {
	out, _ := apiValue(v.raw[name]).([]any)
	return out
}

// Object é um objeto (nil: não veio).
func (v *ApiValues) Object(name string) map[string]any {
	if !v.Has(name) {
		return nil
	}
	return apiMap(v.raw[name])
}

// Files são os arquivos do campo.
func (v *ApiValues) Files(name string) []*ApiFile {
	var list []struct {
		Name        string
		ContentType string `json:"content_type"`
		Size        int64
	}
	v.read(name, &list)
	out := make([]*ApiFile, 0, len(list))
	for i, f := range list {
		out = append(out, &ApiFile{v.ctx, name, i, f.Name, f.ContentType, f.Size})
	}
	return out
}

// File é o arquivo do campo (nil: não veio).
func (v *ApiValues) File(name string) *ApiFile {
	if files := v.Files(name); len(files) > 0 {
		return files[0]
	}
	return nil
}

// Fields são os campos de um objeto, para o tipo gerado dele (nil: não veio).
func (v *ApiValues) Fields(name string) *ApiValues {
	var raw map[string]json.RawMessage
	v.read(name, &raw)
	if raw == nil {
		return nil
	}
	return &ApiValues{v.ctx, raw}
}

// FieldsList são os campos de cada objeto de uma lista (nil: não veio).
func (v *ApiValues) FieldsList(name string) []*ApiValues {
	var list []map[string]json.RawMessage
	v.read(name, &list)
	if list == nil {
		return nil
	}
	out := make([]*ApiValues, 0, len(list))
	for _, raw := range list {
		out = append(out, &ApiValues{v.ctx, raw})
	}
	return out
}

// ApiOptional é o valor de um parâmetro opcional (nil: não veio).
func ApiOptional[T any](values *ApiValues, name string, read func(string) T) *T {
	if !values.Has(name) {
		return nil
	}
	value := read(name)
	return &value
}

// apiValue lê um JSON qualquer, com os inteiros como int64 (um float64 perderia os grandes).
func apiValue(raw json.RawMessage) any {
	if len(raw) == 0 {
		return nil
	}
	decoder := json.NewDecoder(bytes.NewReader(raw))
	decoder.UseNumber()
	var value any
	if err := decoder.Decode(&value); err != nil {
		return nil
	}
	return apiNumbers(value)
}

func apiMap(raw json.RawMessage) map[string]any {
	if m, ok := apiValue(raw).(map[string]any); ok {
		return m
	}
	return map[string]any{}
}

func apiNumbers(value any) any {
	switch v := value.(type) {
	case json.Number:
		if n, err := strconv.ParseInt(v.String(), 10, 64); err == nil {
			return n
		}
		n, _ := v.Float64()
		return n
	case []any:
		for i := range v {
			v[i] = apiNumbers(v[i])
		}
	case map[string]any:
		for k := range v {
			v[k] = apiNumbers(v[k])
		}
	}
	return value
}

func (e *ApiError) filled() ApiError {
	out := *e
	if out.Fields == nil {
		out.Fields = [][2]string{}
	}
	return out
}

type apiMessageIn struct {
	API         int64                      `json:"api"`
	Handler     string                     `json:"handler"`
	Request     map[string]json.RawMessage `json:"request"`
	Context     json.RawMessage            `json:"context"`
	Credentials ApiCredentials             `json:"credentials"`
	Socket      ApiSocket                  `json:"socket"`
	Message     struct {
		Text   *string
		Base64 []byte
	} `json:"message"`
	Change struct {
		Table, Kind   string
		Key, Old, New json.RawMessage
	} `json:"change"`
}

type apiHandler func(ctx *ApiContext, m *apiMessageIn) (M, error)

// Os pedidos da API: cada um numa goroutine, sem passar pela fila dos eventos.
type apiCalls struct {
	write    func(M)
	mu       sync.Mutex
	calls    map[int64]*ApiContext
	handlers map[string]apiHandler
	closed   chan struct{}
}

// receive: true, a mensagem era da API.
func (a *apiCalls) receive(message map[string]json.RawMessage) bool {
	switch string(message["event"]) {
	case `"api_answer"`:
		var api int64
		json.Unmarshal(message["api"], &api)
		a.mu.Lock()
		waiting := a.calls[api]
		a.mu.Unlock()
		if waiting != nil {
			waiting.answers <- message
		}
		return true
	case `"api"`:
		data, _ := json.Marshal(message)
		in := &apiMessageIn{}
		if err := json.Unmarshal(data, in); err != nil {
			Log("pedido da API inválido:", err)
		}
		ctx := &ApiContext{write: a.write, number: in.API, answers: make(chan map[string]json.RawMessage, 1), closed: a.closed}
		if err := json.Unmarshal(in.Context, ctx); err != nil {
			Log("pedido da API inválido:", err)
		}
		a.mu.Lock()
		a.calls[in.API] = ctx
		handler := a.handlers[in.Handler]
		a.mu.Unlock()
		go a.run(ctx, handler, in)
		return true
	}
	return false
}

func (a *apiCalls) run(ctx *ApiContext, handler apiHandler, in *apiMessageIn) {
	reply, err := func() (out M, err error) {
		defer func() {
			if r := recover(); r != nil {
				err = fmt.Errorf("%v\n%s", r, debug.Stack())
			}
		}()
		if handler == nil {
			return nil, &ApiError{Status: 501, Message: "Rota ainda não implementada", Detail: "a função " + in.Handler + " não existe no código"}
		}
		return handler(ctx, in)
	}()
	if err != nil {
		var refused *ApiError
		if !errors.As(err, &refused) {
			refused = &ApiError{Status: 500, Detail: in.Handler + ": " + err.Error()}
		}
		reply = M{"error": refused.filled()}
	}
	a.mu.Lock()
	delete(a.calls, in.API)
	a.mu.Unlock()
	out := M{"cmd": "api_reply", "api": in.API}
	for k, v := range reply {
		out[k] = v
	}
	a.write(out)
}

// onAPI registra uma função. Na primeira, uma goroutine passa a ler a entrada: entrega os pedidos e
// deixa o resto na fila do Loop, para um evento demorado não segurar a API.
func (i *Aylis) onAPI(name string, handler apiHandler) {
	if i.api == nil {
		i.api = &apiCalls{write: i.write, calls: map[int64]*ApiContext{}, handlers: map[string]apiHandler{}, closed: make(chan struct{})}
		events, queue := make(chan item), make(chan item)
		go apiQueue(events, queue)
		go func(api *apiCalls) {
			for {
				message, err := i.readInput()
				if err != nil {
					close(api.closed)
					close(events)
					return
				}
				if !api.receive(message) {
					events <- item{msg: message}
				}
			}
		}(i.api)
		i.inbox = queue
	}
	i.api.mu.Lock()
	i.api.handlers[name] = handler
	i.api.mu.Unlock()
}

// apiQueue repassa os eventos sem limite: quem lê a entrada nunca espera.
func apiQueue(in <-chan item, out chan<- item) {
	var queue []item
	for in != nil || len(queue) > 0 {
		var next chan<- item
		var first item
		if len(queue) > 0 {
			next, first = out, queue[0]
		}
		select {
		case it, ok := <-in:
			if ok {
				queue = append(queue, it)
			} else {
				in = nil
			}
		case next <- first:
			queue = queue[1:]
		}
	}
	close(out)
}

// apiDone é o fim de uma função que só devolve erro. Um *ApiError nulo numa função que devolve error
// não chega aqui: o código gerado repassa o error como veio.
func apiDone(err error) (M, error) { return M{}, err }

// OnApiRoute registra a função de uma rota da API pelo nome do cadastro (dmClientes.obter). Roda em
// várias goroutines ao mesmo tempo. O código gerado chama.
func (i *Aylis) OnApiRoute(name string, handler func(values *ApiValues, ctx *ApiContext) (*ApiResponse, error)) {
	i.onAPI(name, func(ctx *ApiContext, m *apiMessageIn) (M, error) {
		reply, err := handler(&ApiValues{ctx, m.Request}, ctx)
		if err != nil {
			return nil, err
		}
		if reply == nil {
			reply = ApiNoContent()
		}
		return reply.body, nil
	})
}

// OnApiSocket registra quem abre ou fecha uma rota WebSocket ou de eventos.
func (i *Aylis) OnApiSocket(name string, handler func(values *ApiValues, socket *ApiSocket, ctx *ApiContext) error) {
	i.onAPI(name, func(ctx *ApiContext, m *apiMessageIn) (M, error) {
		m.Socket.ctx = ctx
		return apiDone(handler(&ApiValues{ctx, m.Request}, &m.Socket, ctx))
	})
}

// OnApiMessage registra quem recebe as mensagens de uma rota WebSocket.
func (i *Aylis) OnApiMessage(name string, handler func(values *ApiValues, message ApiMessage, socket *ApiSocket, ctx *ApiContext) error) {
	i.onAPI(name, func(ctx *ApiContext, m *apiMessageIn) (M, error) {
		m.Socket.ctx = ctx
		message := ApiMessage{Data: m.Message.Base64}
		if m.Message.Text != nil {
			message = ApiMessage{Text: *m.Message.Text}
		}
		return apiDone(handler(&ApiValues{ctx, m.Request}, message, &m.Socket, ctx))
	})
}

// OnApiAuth registra quem confere as credenciais (o auth_handler).
func (i *Aylis) OnApiAuth(name string, handler func(credentials ApiCredentials, ctx *ApiContext) (*ApiUser, error)) {
	i.onAPI(name, func(ctx *ApiContext, m *apiMessageIn) (M, error) {
		user, err := handler(m.Credentials, ctx)
		if err != nil {
			return nil, err
		}
		if user == nil {
			return nil, ApiUnauthorized()
		}
		return M{"user": user.filled()}, nil
	})
}

// OnApiTask registra uma tarefa agendada (ApiTask).
func (i *Aylis) OnApiTask(name string, handler func(ctx *ApiContext) error) {
	i.onAPI(name, func(ctx *ApiContext, _ *apiMessageIn) (M, error) { return apiDone(handler(ctx)) })
}

// OnApiTable registra quem confere cada registro de um ApiTable antes de gravar.
func (i *Aylis) OnApiTable(name string, handler func(change *ApiChange, ctx *ApiContext) error) {
	i.onAPI(name, func(ctx *ApiContext, m *apiMessageIn) (M, error) {
		c := m.Change
		change := &ApiChange{c.Table, c.Kind, apiMap(c.Key), apiMap(c.Old), apiMap(c.New)}
		err := handler(change, ctx)
		return M{"new": change.New}, err
	})
}

// ApiSend, de um evento, manda a quem está ligado num grupo da API (nas rotas, o ctx.Sockets).
func (i *Aylis) ApiSend(group string, message any) {
	i.Send("api_send", M{"group": group, "message": apiMessage(message)})
}

// ApiSendUser é o ApiSend a todas as conexões de um usuário.
func (i *Aylis) ApiSendUser(user string, message any) {
	i.Send("api_send", M{"user": user, "message": apiMessage(message)})
}

// ApiClearCache, de um evento, limpa as respostas guardadas com este nome (nas rotas, o
// ctx.ClearCache).
func (i *Aylis) ApiClearCache(name string) { i.Send("api_clear_cache", M{"name": name}) }
