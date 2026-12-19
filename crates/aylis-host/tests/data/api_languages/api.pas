unit api_principal;

{$mode objfpc}{$H+}

interface

uses
  SysUtils, Classes, Variants, fpjson, aylis, apirequests;

function somar(Req: TDmPrincipalSomarRequest; Ctx: TApiContext): TApiResponse;
function ecoar(Req: TDmPrincipalEcoarRequest; Ctx: TApiContext): TApiResponse;
function pedir(Req: TDmPrincipalPedirRequest; Ctx: TApiContext): TApiResponse;
function recusar(Req: TDmPrincipalRecusarRequest; Ctx: TApiContext): TApiResponse;
function quebrar(Req: TDmPrincipalQuebrarRequest; Ctx: TApiContext): TApiResponse;
function relatorio(Req: TDmPrincipalRelatorioRequest; Ctx: TApiContext): TApiResponse;
function esperar(Req: TDmPrincipalEsperarRequest; Ctx: TApiContext): TApiResponse;
function enviar(Req: TDmPrincipalEnviarRequest; Ctx: TApiContext): TApiResponse;
function gravar(Req: TDmPrincipalGravarRequest; Ctx: TApiContext): TApiResponse;
function contas(Req: TDmPrincipalContasRequest; Ctx: TApiContext): TApiResponse;
function entrar(Req: TDmPrincipalEntrarRequest; Ctx: TApiContext): TApiResponse;
function renovar(Req: TDmPrincipalRenovarRequest; Ctx: TApiContext): TApiResponse;
function eu(Req: TDmPrincipalEuRequest; Ctx: TApiContext): TApiResponse;
function sair(Req: TDmPrincipalSairRequest; Ctx: TApiContext): TApiResponse;
function avisar(Req: TDmPrincipalAvisarRequest; Ctx: TApiContext): TApiResponse;
procedure ouvir(Req: TDmPrincipalOuvirRequest; Socket: TApiSocket; Ctx: TApiContext);
procedure conversar(Req: TDmPrincipalConversarRequest; Socket: TApiSocket; Ctx: TApiContext);
procedure conversar_message(Req: TDmPrincipalConversarRequest; Msg: TApiMessage; Socket: TApiSocket; Ctx: TApiContext);
procedure conversar_close(Req: TDmPrincipalConversarRequest; Socket: TApiSocket; Ctx: TApiContext);
function quem(Credentials: TApiCredentials; Ctx: TApiContext): TApiUser;
procedure marcar(Ctx: TApiContext);
procedure conferir(Change: TApiChange; Ctx: TApiContext);

implementation

function somar(Req: TDmPrincipalSomarRequest; Ctx: TApiContext): TApiResponse;
var
  Soma: Double;
begin
  Soma := Req.A;
  if not VarIsNull(Req.B) then
    Soma := Soma + Req.B;
  Result := TApiResponse.Json(TJSONObject.Create(['soma', Soma, 'dia', FormatDateTime('yyyy-mm-dd', Req.Dia), 'volta', ApiJson(Req.Volta)]));
end;

function ecoar(Req: TDmPrincipalEcoarRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Json(TJSONObject.Create(['nomeCompleto', Req.NomeCompleto, 'ligado', ApiJson(Req.Ligado), 'lista', Req.Lista.Clone, 'dados', Req.Dados.Clone]));
end;

function pedir(Req: TDmPrincipalPedirRequest; Ctx: TApiContext): TApiResponse;
var
  Pedido: TDmPrincipalPedirRequestPedido;
  Total: Int64;
  Primeiro: string;
  I: Integer;
begin
  Pedido := Req.Pedido;
  { A lista que não veio fica vazia (o teste manda uma com itens ou nenhuma). }
  Total := -1;
  Primeiro := '';
  if Length(Pedido.Itens) > 0 then
  begin
    Total := 0;
    for I := 0 to High(Pedido.Itens) do
      Total := Total + Pedido.Itens[I].Qtd;
    Primeiro := Pedido.Itens[0].Produto;
  end;
  Result := TApiResponse.Json(TJSONObject.Create(['numero', Pedido.Numero, 'cliente', Pedido.Cliente.NomeCompleto, 'vip', ApiJson(Pedido.Cliente.Vip), 'total', Total, 'primeiro', Primeiro, 'left', Req.AreaLeft]));
end;

function recusar(Req: TDmPrincipalRecusarRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := nil;
  raise EApiError.Conflict('O mês já fechou');
end;

function quebrar(Req: TDmPrincipalQuebrarRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := nil;
  raise Exception.Create('segredo interno');
end;

function relatorio(Req: TDmPrincipalRelatorioRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Bytes('text/csv', 'a;b'#10'1;ç'#10).WithStatus(202).WithHeader('x-linhas', '2').WithDownload('relatorio.csv');
end;

function esperar(Req: TDmPrincipalEsperarRequest; Ctx: TApiContext): TApiResponse;
begin
  Sleep(300);
  Result := TApiResponse.NoContent;
end;

function enviar(Req: TDmPrincipalEnviarRequest; Ctx: TApiContext): TApiResponse;
var
  Path: string;
  Content: RawByteString;
  Total, Saved: Int64;
  I: Integer;
  F: TFileStream;
begin
  Path := IncludeTrailingPathDelimiter(GetEnvironmentVariable('TEST_DIR')) + 'enviado.bin';
  Req.Arquivo.Save(Path);
  F := TFileStream.Create(Path, fmOpenRead);
  try
    Saved := F.Size;
  finally
    F.Free;
  end;
  Content := Req.Arquivo.Bytes;
  Total := 0;
  for I := 1 to Length(Content) do
    Total := Total + Ord(Content[I]);
  Result := TApiResponse.Created(TJSONObject.Create(['nome', Req.Arquivo.Name, 'tipo', Req.Arquivo.ContentType, 'tamanho', Req.Arquivo.Size, 'bytes', Total, 'gravado', Saved, 'legenda', ApiJson(Req.Legenda)]));
end;

function gravar(Req: TDmPrincipalGravarRequest; Ctx: TApiContext): TApiResponse;
const
  SQL = 'insert into contas (nome, saldo) values (:nome, :saldo)';
var
  Db: TApiDb;
  Gravadas: Int64;
begin
  Db := Ctx.Db;
  Db.StartTransaction;
  Gravadas := Db.Execute(SQL, TJSONObject.Create(['nome', Req.Nome, 'saldo', 10]));
  // Sem o Commit, a primeira gravação é desfeita no fim da função.
  if (not VarIsNull(Req.Falhar)) and Boolean(Req.Falhar) then
    raise EApiError.BadRequest('falhou no meio');
  Gravadas := Gravadas + Db.Execute(SQL, TJSONObject.Create(['nome', Req.Nome, 'saldo', -10]));
  Db.Commit;
  Result := TApiResponse.Json(TJSONObject.Create(['gravadas', Gravadas]));
end;

function contas(Req: TDmPrincipalContasRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Json(Ctx.Db('db').Query('select id, nome, saldo from contas order by id'))
    .WithHeader('x-marcas', Ctx.Db.Value('select count(*) from marcas').AsString);
end;

function entrar(Req: TDmPrincipalEntrarRequest; Ctx: TApiContext): TApiResponse;
begin
  if not Ctx.VerifyPassword(Req.Senha, Ctx.HashPassword('s3nha ç')) then
    raise EApiError.Unauthorized;
  Result := TApiResponse.Json(Ctx.OpenSession(TApiUser.Create('7', ['ler'], TJSONObject.Create(['empresa', 3]))));
end;

function Conferido(User: TApiUser; Ctx: TApiContext): TApiUser;
begin
  // O banco no meio da troca.
  if Ctx.Db.Value('select count(*) from contas') = nil then
    raise EApiError.Unauthorized;
  Result := TApiUser.Create(User.Id, ['ler'], TJSONObject(User.Claims.Clone));
end;

function renovar(Req: TDmPrincipalRenovarRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Json(Ctx.RenewSession(Req.Token, @Conferido));
end;

function Claim(User: TApiUser; const Name: string): TJSONData;
begin
  Result := User.Claims.Find(Name);
  if Result = nil then
    Result := TJSONNull.Create
  else
    Result := Result.Clone;
end;

function eu(Req: TDmPrincipalEuRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Json(TJSONObject.Create(['id', Ctx.User.Id, 'empresa', Claim(Ctx.User, 'empresa'), 'kind', Claim(Ctx.User, 'kind')]));
end;

function sair(Req: TDmPrincipalSairRequest; Ctx: TApiContext): TApiResponse;
begin
  Ctx.CloseSession;
  Result := TApiResponse.NoContent;
end;

function avisar(Req: TDmPrincipalAvisarRequest; Ctx: TApiContext): TApiResponse;
begin
  Result := TApiResponse.Json(TJSONObject.Create(['enviados', Ctx.Sockets('avisos').Send(TApiMessage.Json(TJSONObject.Create(['texto', Req.Texto])))]));
end;

procedure ouvir(Req: TDmPrincipalOuvirRequest; Socket: TApiSocket; Ctx: TApiContext);
begin
  Socket.Join('avisos');
end;

procedure conversar(Req: TDmPrincipalConversarRequest; Socket: TApiSocket; Ctx: TApiContext);
begin
  if Req.Sala = 'proibida' then
    raise EApiError.Forbidden;
  Socket.Join(Req.Sala);
  Socket.Send('bem-vindo a ' + Req.Sala);
end;

procedure conversar_message(Req: TDmPrincipalConversarRequest; Msg: TApiMessage; Socket: TApiSocket; Ctx: TApiContext);
var
  Back: RawByteString;
  I: Integer;
  Room: TApiSockets;
  Fala: TJSONObject;
begin
  if Msg.Binary then
  begin
    Back := '';
    for I := Length(Msg.Data) downto 1 do
      Back := Back + Msg.Data[I];
    Socket.Send(TApiMessage.Bytes(Back));
    Exit;
  end;
  Fala := Msg.Read;
  Room := Ctx.Sockets(Req.Sala);
  Room.Send(TApiMessage.Json(TJSONObject.Create(['sala', Req.Sala, 'texto', Fala.Get('texto', ''), 'ligados', Room.Count]), 'fala'));
end;

procedure conversar_close(Req: TDmPrincipalConversarRequest; Socket: TApiSocket; Ctx: TApiContext);
begin
  Ctx.Sockets(Req.Sala).Send('saiu de ' + Req.Sala);
end;

function quem(Credentials: TApiCredentials; Ctx: TApiContext): TApiUser;
begin
  if Credentials.Kind = 'token' then
  begin
    Credentials.User.Claims.Strings['kind'] := 'token';
    Exit(Credentials.User);
  end;
  case Credentials.Key of
    'robo': Result := TApiUser.Create('robo', ['ler']);
    'fraco': Result := TApiUser.Create('fraco', []);
  else
    raise EApiError.Unauthorized;
  end;
end;

procedure marcar(Ctx: TApiContext);
begin
  Ctx.Db.Execute('insert into marcas (quando) values (:quando)', TJSONObject.Create(['quando', 'agora']));
end;

procedure conferir(Change: TApiChange; Ctx: TApiContext);
begin
  if (Change.Value('valor') <> nil) and (Change.Value('valor').AsInt64 < 0) then
    raise EApiError.BadRequest('valor negativo');
  Change.After.Strings['situacao'] := 'conferido ' + Ctx.Db.Value('select 1 + 1').AsString;
end;

end.
