{ A conversa inteira com as duas APIs pelo cliente gerado (tests/api_clients.rs). }
unit principal;

{$mode objfpc}{$H+}

interface

uses
  SysUtils, Classes, StrUtils, Variants, fpjson, aylis, ayliscomponents, api_anexos, api_loja;

type
  TFrmPrincipal = class(TFrmPrincipalBase)
  private
    FId: string;
    FSent, FDeleted, FGone: Boolean;
    procedure Finish(const Text: string);
    procedure CheckEnd;
    procedure CheckLoja;
    function Api: TAnexos;
  published
    procedure ao_abrir(Sender: TForm);
    procedure avisos_open(Sender: TEventStreamClient);
    procedure avisos_event(Sender: TEventStreamClient; Value: TServerEvent);
    procedure avisos_error(Sender: TEventStreamClient; Value: string);
    procedure conversa_open(Sender: TWebSocketClient);
    procedure conversa_message(Sender: TWebSocketClient; Value: string);
  end;

var
  frmPrincipal: TFrmPrincipal;

implementation

{ Uns 2 MB. }
function Big: string;
begin
  Result := DupeString('olá', 500000);
end;

procedure Must(Ok: Boolean; const What: string);
begin
  if not Ok then
    raise Exception.Create(What);
end;

procedure TFrmPrincipal.Finish(const Text: string);
var
  F: TFileStream;
begin
  F := TFileStream.Create(GetEnvironmentVariable('TEST_DIR') + '/out.txt', fmCreate);
  try
    if Text <> '' then
      F.WriteBuffer(Text[1], Length(Text));
  finally
    F.Free;
  end;
  Aylis.Send('close');
end;

procedure TFrmPrincipal.CheckEnd;
begin
  if FSent and FDeleted and FGone then
    Finish('ok');
end;

function TFrmPrincipal.Api: TAnexos;
begin
  Result := AnexosApi(httpApi);
end;

procedure TFrmPrincipal.CheckLoja;
var
  Loja: TLoja;
  Pedido, Same: TPedidosPedido;
  Lista: TPedidosPedidoArray;
  Options: TPedidosGravarOptions;
  Change: TPedidosMudarOptions;
  Changed: TPedidosMudarReply;
  More: TPedidosAnexarOptions;
  Part: string;
  Text: string;
begin
  Loja := LojaApi(httpLoja);
  Loja.SignInWithKey('chave');
  Pedido := Default(TPedidosPedido);
  Pedido.Id := 9007199254740993;
  Pedido.Class_ := 'ação "1"';
  SetLength(Pedido.Itens, 1);
  Pedido.Itens[0].Nome := 'a';
  Pedido.Itens[0].Qtd := 2;
  Pedido.Matriz := '[[1,2],[]]';
  Pedido.ValorTotal := 1.5;
  Pedido.HasCliente := True;
  Pedido.Cliente.Nome := 'c';
  SetLength(Pedido.Notas, 1);
  Pedido.Notas[0] := 0.5;
  Pedido.Extra := '{"x":[1]}';
  SetLength(Lista, 1);
  Lista[0] := Pedido;
  Options := Default(TPedidosGravarOptions);
  SetLength(Options.Tag, 2);
  Options.Tag[0] := 'a b';
  Options.Tag[1] := 'c';
  Options.XLoja := 7;
  Same := Loja.Pedidos.Gravar(EncodeDate(2026, 2, 1), Lista, Options)[0];
  Must((Same.Id = Pedido.Id) and (Same.Class_ = Pedido.Class_) and (Same.Itens[0].Qtd = 2), 'o pedido: ' + IntToStr(Same.Id) + ' ' + Same.Class_);
  Must((Pos('1', Same.Matriz) > 0) and (Pos('x', Same.Extra) > 0), 'o JSON: ' + Same.Matriz + ' ' + Same.Extra);
  Must(VarIsNull(Same.Type_) and VarIsNull(Same.Pago) and (Same.ValorTotal = 1.5) and Same.HasCliente and (Same.Cliente.Nome = 'c') and (Same.Notas[0] = 0.5), 'os opcionais');
  Loja.SignInWithPassword('ana', 's:1');
  Must(not Loja.Pedidos.Mudar(3, 'n').HasItem, 'o item vazio');
  Change := Default(TPedidosMudarOptions);
  Change.End_ := True;
  Change.HasItem := True;
  Change.Item.Nome := 'z';
  Change.Item.Qtd := 1;
  Changed := Loja.Pedidos.Mudar(3, 'n', Change);
  Must((Changed.Nome = 'n') and Changed.End_ and Changed.HasItem and (Changed.Item.Nome = 'z'), 'o mudar');
  { Maior que uma mensagem da ponte: o corpo vem em pedaços. }
  Text := DupeString('ç"\'#10, 200000);
  Must(Loja.Pedidos.Mudar(3, Text).Nome = Text, 'o texto grande');

  More := Default(TPedidosAnexarOptions);
  More.Copias := 2;
  SetLength(More.Outros, 1);
  More.Outros[0] := ApiUploadFile(GetEnvironmentVariable('TEST_DIR') + '/disco.txt');
  Text := Loja.Pedidos.Anexar('olá', ApiUploadBytes('a.bin', TBytes.Create(0, 255)), More).Text;
  for Part in TStringArray.Create('name="nome"'#13#10''#13#10'olá', 'filename="a.bin"', 'name="copias"'#13#10''#13#10'2', 'filename="disco.txt"'#13#10'Content-Type: text/plain; charset=utf-8'#13#10''#13#10'do disco', #13#10#0#255#13#10) do
    Must(Pos(Part, Text) > 0, 'o formulário: ' + Part + ' em ' + Text);
  Must(Pos('outros', Loja.Pedidos.Anexar('a', ApiUploadBytes('b', nil)).Text) = 0, 'o que não foi dado');
end;

procedure TFrmPrincipal.ao_abrir(Sender: TForm);
var
  Refused: Boolean;
begin
  try
    httpLoja.BaseUrl := GetEnvironmentVariable('TEST_LOJA_URL');
    CheckLoja;
    httpApi.BaseUrl := GetEnvironmentVariable('TEST_API_URL');
    Must(Api.Status.Consultar.Name <> '', 'o status');
    Refused := False;
    try
      Api.Conta.Entrar('admin', 'errada');
    except
      on E: EApiFault do
        Refused := (E.Status = 401) and (Pos('HTTP', E.Message) = 0);
    end;
    Must(Refused, 'a recusa');
    Api.SignIn(Api.Conta.Entrar('admin', GetEnvironmentVariable('TEST_PASSWORD')).Token);
    Api.Anexos.Acompanhar(evtAvisos);
  except
    on E: Exception do
      Finish('ao_abrir: ' + E.ClassName + ': ' + E.Message);
  end;
end;

procedure TFrmPrincipal.avisos_open(Sender: TEventStreamClient);
var
  Item: TAnexosListarReplyItems;
  Options: TAnexosListarOptions;
  Copied: TFileStream;
  Content: string;
begin
  try
    Item := Api.Anexos.Enviar('ação & nota #1.txt', BytesOf(Big));
    Must((Item.Size = 2000000) and (Item.Owner = 'admin'), 'o envio: ' + IntToStr(Item.Size));
    Options := Default(TAnexosListarOptions);
    Options.Search := 'nota';
    Options.Limit := 5;
    Must(Api.Anexos.Listar(Options).Items[0].Id = Item.Id, 'a lista');
    Must(Api.Anexos.Baixar(Item.Id).Text = Big, 'o download');
    Copied := TFileStream.Create(Api.Anexos.BaixarTo(Item.Id, GetEnvironmentVariable('TEST_DIR') + '/copia.txt'), fmOpenRead);
    try
      SetLength(Content, Copied.Size);
      Copied.ReadBuffer(Content[1], Copied.Size);
      Must(CompareByte(Content[1], Big[1], Copied.Size) = 0, 'o arquivo');
    finally
      Copied.Free;
    end;
    FId := Item.Id;
    Api.Anexos.Conversar(wsConversa, FId);
  except
    on E: Exception do
      Finish('avisos_open: ' + E.ClassName + ': ' + E.Message);
  end;
end;

procedure TFrmPrincipal.avisos_event(Sender: TEventStreamClient; Value: TServerEvent);
begin
  try
    if Value.Event = 'enviado' then
    begin
      // Chega no meio da espera de outro pedido: uma espera dentro da outra.
      Must(Length(Api.Anexos.Listar.Items) = 1, 'a lista de dentro');
      FSent := True;
    end;
    if Value.Event = 'apagado' then
      FDeleted := True;
    CheckEnd;
  except
    on E: Exception do
      Finish('avisos_event: ' + E.ClassName + ': ' + E.Message);
  end;
end;

procedure TFrmPrincipal.avisos_error(Sender: TEventStreamClient; Value: string);
begin
  Finish('os avisos: ' + Value);
end;

procedure TFrmPrincipal.conversa_open(Sender: TWebSocketClient);
begin
  Sender.Send('chegou?');
end;

procedure TFrmPrincipal.conversa_message(Sender: TWebSocketClient; Value: string);
var
  Status: Integer;
begin
  try
    Must(Pos('"text":"chegou?"', Value) > 0, 'a mensagem: ' + Value);
    Api.Anexos.Excluir(FId);
    Status := 0;
    try
      Api.Anexos.Consultar(FId);
    except
      on E: EApiFault do
        Status := E.Status;
    end;
    Must(Status = 404, 'o apagado: ' + IntToStr(Status));
    FGone := True;
    CheckEnd;
  except
    on E: Exception do
      Finish('conversa_message: ' + E.ClassName + ': ' + E.Message);
  end;
end;

initialization
  RegisterForm(TFrmPrincipal, 'frmPrincipal', @frmPrincipal);
end.
