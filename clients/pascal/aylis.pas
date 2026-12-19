{ Cliente do protocolo do aylis para backends em Free Pascal / Lazarus, via aylis-host.

  O aylis-host inicia este processo e conversa por stdin/stdout: uma mensagem JSON por
  linha. Usa a unit fpjson (fcl-json), que vem com o Free Pascal.

    Aylis := TAylis.Create;
    Aylis.Send('load', TJSONObject.Create(['layout', GetJSON(Texto)]));
    Name := Aylis.Call('get', TJSONObject.Create(['target', 'edtName', 'prop', 'text'])).AsString;
    Aylis.OnEvent('btn_salvar_click', @Self.BtnSalvarClick);
    Aylis.Run('frmClientes');

  Os objetos passados a Send/Call passam a ser do cliente (ele libera). O resultado de
  Call é do cliente também: copie o que precisar (Clone) antes da próxima chamada.

  Trabalho pesado vai para uma thread própria (TThread). De lá, Send pode (gravar
  propriedades, mostrar progresso: a escrita tem trava); Call não (a resposta chega pela
  mesma leitura da thread dos handlers). Para voltar à thread dos handlers no fim (fechar o
  form de progresso, ler a tela), use Post:

    Aylis.Post(@Self.Terminou); }
unit aylis;

{$mode objfpc}{$H+}{$modeswitch advancedrecords}

interface

uses
  // Fora do Windows, as threads são do cthreads, que tem de ser o primeiro.
  {$ifdef unix}cthreads,{$endif}
  Classes, SysUtils, SyncObjs, fpjson, jsonparser, Contnrs, FmtBCD, Variants, base64;

const
  { A versão do protocolo do aylis que este cliente fala (o hello). }
  AylisProtocol = 1;

type
  EAylis = class(Exception);

  TAylis = class;

  { Handler de evento: Sender é o cliente; Event traz event, handler, form, sender, args (e,
    no on_click do mouse, pointer: veja AylisPointer). }
  TAylisHandler = procedure(Aylis: TAylis; Event: TJSONObject) of object;

  { Um trabalho para a thread dos handlers (Post). }
  TAylisProc = procedure of object;

  TAylisForm = class;

  { Uma cor do acesso tipado: RGBA (0 a 255) ou um nome do tema (AylisColorToken('primary')),
    que acompanha a troca de tema. }
  TAylisColor = record
    R, G, B, A: Byte;
    Token: string;
  end;

  { Margens (margins, padding): esquerda, cima, direita e baixo. }
  TAylisBounds = record
    Left, Top, Right, Bottom: Double;
  end;

  { Uma sombra: o deslocamento (Dx, Dy), o desfoque, o espalhamento e a cor. Sem sombra:
    Valid = False. }
  TAylisShadow = record
    Dx, Dy, Blur, Spread: Double;
    Color: TAylisColor;
    Valid: Boolean;
  end;

  { Uma curva de suavização: uma das prontas (Name: 'out_quad') ou a Bézier cúbica
    (IsBezier, com X1, Y1, X2, Y2), como o cubic-bezier() do CSS. }
  TAylisEasing = record
    Name: string;
    IsBezier: Boolean;
    X1, Y1, X2, Y2: Double;
  end;

  { Um ponto (X, Y). }
  TAylisPoint = record
    X, Y: Double;
  end;
  TAylisPointArray = array of TAylisPoint;

  { Um componente de um form, pelo id dele na tela (resolvido quando a instância do form é
    montada). As classes de cada componente (TButton, TLabel...) vêm da unit gerada
    (ayliscomponents), com as propriedades tipadas. }
  TAylisComponent = class(TPersistent)
  private
    FAylis: TAylis;
    FId: Int64;
    FName: string;
    FRefs: TObjectList;
  protected
    { Lê uma propriedade (o resultado é do cliente: use antes da próxima chamada). }
    function GetProp(const Prop: string): TJSONData;
    procedure SetProp(const Prop: string; Value: TJSONData);
    function Invoke(const Method: string; Args: TJSONArray): TJSONData;
    { A referência a outro componente (PopupMenu, DataSource); nil se não há. O objeto é
      deste componente (liberado com ele). }
    function GetRef(const Prop: string): TAylisComponent;
    procedure SetRef(const Prop: string; Value: TAylisComponent);
    { O componente que a tela devolveu com "ref": true (o id e o nome); nil se não há. }
    function ComponentOf(Info: TJSONData): TAylisComponent;
  public
    constructor Create(AAylis: TAylis; AId: Int64; const AName: string); virtual;
    destructor Destroy; override;
    procedure SetFocus;
    { O cliente (Aylis.Call, Aylis.Send, Aylis.Post) e o id e o nome na tela. }
    property Aylis: TAylis read FAylis;
    property Id: Int64 read FId;
    property Name: string read FName;
  end;
  TAylisComponentClass = class of TAylisComponent;

  { Um evento de um form com instância: o componente que disparou (Sender) e a mensagem
    (Event: event, handler, form, sender, args). }
  TAylisFormEvent = procedure(Sender: TAylisComponent; Event: TJSONObject) of object;

  { Os eventos que perguntam (a tela espera a resposta), com var; os outros
    (before_post, before_delete, on_validate) são TAylisFormEvent e recusam com raise. }
  TAylisCloseQueryEvent = procedure(Sender: TAylisComponent; var CanClose: Boolean) of object;
  { A tecla Voltar do celular (on_back): Handled := True quando o app tratou. }
  TAylisBackEvent = procedure(Sender: TAylisComponent; var Handled: Boolean) of object;
  { Key é o nome da tecla ('a', 'enter', 'f2'); Key := '' engole (o Key := 0). }
  TAylisKeyEvent = procedure(Sender: TAylisComponent; var Key: string; Event: TJSONObject) of object;
  { Key é o caractere digitado; Key := '' engole, Key := '.' troca. }
  TAylisKeyPressEvent = procedure(Sender: TAylisComponent; var Key: string) of object;
  TAylisDragStartEvent = procedure(Sender: TAylisComponent; var Data, Caption: string) of object;
  TAylisDragOverEvent = procedure(Sender: TAylisComponent; const Data: string; var Accept: Boolean) of object;
  { O on_intercept de um EventInterceptor: Info traz o form, o sender, o event, os args e o
    handler do evento interceptado; Cancel := True faz o handler dele não rodar. }
  TAylisInterceptEvent = procedure(Sender: TAylisComponent; Info: TJSONObject; var Cancel: Boolean) of object;

  { A base dos forms: cada form aberto na tela tem a sua instância
    (duas janelas do mesmo form, duas instâncias), com os componentes como campos published
    (a classe base gerada de cada form declara e monta) e o estado do usuário em campos
    private. Os handlers são métodos published, achados pelo nome do layout. }
  TAylisForm = class(TAylisComponent)
  private
    FComponents: TList;
  protected
    { Monta os componentes a partir da lista da tela ([{name, id, class}]); a classe base
      gerada de cada form sobrescreve. Um componente que o código espera e o form não tem
      (ou de outra classe) é um erro: o form não bate com o código. }
    procedure BindComponents(List: TJSONArray); virtual;
    function Resolve(List: TJSONArray; const AName, AClass: string; AType: TAylisComponentClass): TAylisComponent;
    function ResolveOptional(List: TJSONArray; const AName: string; AType: TAylisComponentClass): TAylisComponent;
  public
    constructor Create(AAylis: TAylis; AId: Int64; const AName: string); override;
    destructor Destroy; override;
    { O componente deste form com o id (nil se não é dele). }
    function ComponentById(AId: Int64): TAylisComponent;
    procedure Show;
    procedure Close;
  end;
  TAylisFormClass = class of TAylisForm;

  { Os handlers tipados de um form (gerados em aylisforms.pas): chama o handler com quem
    disparou e o valor do evento no tipo; False se o handler não é tipado (vai pelo nome, com
    o evento inteiro). }
  TAylisTypedDispatch = function(Instance: TAylisForm; const Handler: string; Sender: TAylisComponent; Msg: TJSONObject): Boolean;

  { ----- As rotas de uma API (ApiServer): o servidor roda na tela, e o código, aqui -----

    Os objetos criados dentro de uma função da API (TApiResponse, TApiUser, TApiMessage) e os que
    o Ctx devolve (as linhas do banco, os tokens) são liberados sozinhos quando ela termina: não
    chame Free neles. Um deles dentro de outro JSON vai como cópia: TJSONObject.Create(['linhas',
    Linhas.Clone]). }

  { A recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outra exceção é um
    500, e o texto dela fica só no log. }
  EApiError = class(EAylis)
  public
    Status: Integer;
    { Só para o log. }
    Detail: string;
    { O que está errado em cada parâmetro: pares [nome, motivo]. }
    Fields: TJSONArray;
    { Em quantos segundos vale tentar de novo (-1: não diz). }
    RetryAfter: Int64;
    constructor Create(AStatus: Integer; const AMessage: string; const ADetail: string = '');
    constructor BadRequest(const AMessage: string);
    { Um parâmetro errado. }
    constructor Invalid(const Field, AMessage: string);
    constructor Unauthorized;
    constructor Forbidden;
    constructor NotFound(const What: string);
    constructor Conflict(const AMessage: string);
    constructor NotImplemented;
    constructor FromJson(Value: TJSONObject);
    destructor Destroy; override;
    function ToJson: TJSONObject;
  end;

  { A resposta de uma rota. }
  TApiResponse = class
  private
    FBody: TJSONObject;
    FValue: TJSONData;
    FHeaders: TJSONObject;
    function ToJson: TJSONObject;
  public
    constructor Create;
    { 200 com o valor em JSON. }
    constructor Json(Value: TJSONData);
    { O 201 de um cadastro novo. }
    constructor Created(Value: TJSONData);
    constructor Text(const AText: string);
    constructor Bytes(const ContentType: string; const Body: RawByteString);
    { Um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar de onde
      parou. }
    constructor SendFile(const Path: string; const ContentType: string = '');
    constructor NoContent;
    destructor Destroy; override;
    function WithStatus(Status: Integer): TApiResponse;
    function WithHeader(const Name, Value: string): TApiResponse;
    { O navegador grava com este nome, em vez de abrir. }
    function WithDownload(const Name: string): TApiResponse;
  end;

  { Quem chamou. }
  TApiUser = class
  public
    Id: string;
    Permissions: TStringList;
    { O que mais vai no token (a empresa, o nome). }
    Claims: TJSONObject;
    { AClaims passa a ser do usuário. }
    constructor Create(const AId: string; const APermissions: array of string; AClaims: TJSONObject = nil);
    constructor FromJson(Value: TJSONObject);
    destructor Destroy; override;
    function Can(const Permission: string): Boolean;
    function ToJson: TJSONObject;
  end;

  { O que o pedido trouxe para se identificar. Kind: 'token' e 'openid' (com o User já
    conferido), 'api_key' (a Key), 'basic' (Name e Password) ou 'custom'. }
  TApiCredentials = class
  public
    Kind: string;
    User: TApiUser;
    Provider, Key, Name, Password: string;
  end;

  { Uma mensagem de uma rota que fica aberta: um texto ou, com Binary, bytes. }
  TApiMessage = class
  public
    Data: RawByteString;
    Binary: Boolean;
    Event, Id: string;
    constructor Create(const AText: string; const AEvent: string = ''; const AId: string = '');
    { Value passa a ser da mensagem. }
    constructor Json(Value: TJSONData; const AEvent: string = ''; const AId: string = '');
    constructor Bytes(const AData: RawByteString);
    { O JSON que chegou; um texto que não é um objeto JSON é um 400. }
    function Read: TJSONObject;
    function ToJson: TJSONObject;
  end;

  TApiContext = class;

  { Quem está ligado num grupo, ou as conexões de um usuário. }
  TApiSockets = class
  private
    FCtx: TApiContext;
    FBy, FWho: string;
    function Ask(Fields: TJSONObject): Integer;
  public
    { Manda a todos e diz a quantos. }
    function Send(Msg: TApiMessage): Integer; overload;
    function Send(const Text: string): Integer; overload;
    function Count: Integer;
    procedure Close;
  end;

  { A conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com ela
    depois, ponha-a num grupo (Join) e use o Ctx.Sockets. }
  TApiSocket = class
  private
    FCtx: TApiContext;
  public
    Id: string;
    { Os grupos em que está. }
    Groups: TStringList;
    constructor Create(ACtx: TApiContext; Value: TJSONObject);
    destructor Destroy; override;
    procedure Send(Msg: TApiMessage); overload;
    procedure Send(const Text: string); overload;
    { Entra num grupo. Confira antes se quem chama pode ver o assunto. }
    procedure Join(const Group: string);
    procedure Leave(const Group: string);
    procedure Close;
  end;

  { Um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um caminho. }
  TApiFile = class
  private
    FCtx: TApiContext;
    FField: string;
    FIndex: Integer;
  public
    Name, ContentType: string;
    Size: Int64;
    function Bytes: RawByteString;
    { Grava no disco, sem passar pela memória deste programa. }
    procedure Save(const Path: string);
  end;
  TApiFiles = array of TApiFile;

  { O banco da API (o Database do projeto), com o pool e o usuário nas triggers. Os parâmetros
    passam a ser do cliente: Ctx.Db.Query('select * from x where id = :id',
    TJSONObject.Create(['id', 3])). }
  TApiDb = class
  private
    FCtx: TApiContext;
    FName: string;
    function Ask(const Op, SQL: string; Params: TJSONObject): TJSONData;
  public
    { As linhas: uma lista de objetos com as colunas. }
    function Query(const SQL: string; Params: TJSONObject = nil): TJSONArray;
    { A primeira linha, ou nil. }
    function First(const SQL: string; Params: TJSONObject = nil): TJSONObject;
    { A primeira coluna da primeira linha, ou nil. }
    function Value(const SQL: string; Params: TJSONObject = nil): TJSONData;
    { Roda um comando e devolve quantas linhas mudou. }
    function Execute(const SQL: string; Params: TJSONObject = nil): Int64;
    { Tudo ou nada: sem o Commit (uma exceção no meio), o que foi gravado é desfeito no fim da
      função. }
    procedure StartTransaction;
    procedure Commit;
    procedure Rollback;
  end;

  { Confere o usuário de uma renovação: devolve como ele está agora, ou recusa com um EApiError. }
  TApiCheck = function(User: TApiUser; Ctx: TApiContext): TApiUser;

  { O pedido em volta dos parâmetros. Vale só dentro da função da rota. }
  TApiContext = class
  private
    FCalls: TObject;
    FNumber: Int64;
    FOwned: TFPList;
    FAnswers: TObjectQueue;
    FLock, FAsking: TCriticalSection;
    FSignal: TEventObject;
    procedure Tell(const Cmd, Op: string; Fields: TJSONObject);
    procedure Answer(Msg: TJSONObject);
    function Pieces(const Op: string; Fields: TJSONObject): RawByteString;
    function SocketsOf(const By, Who: string): TApiSockets;
  public
    Method, Path: string;
    { O método e o caminho como no cadastro. }
    Route: string;
    Query, Remote, RequestId: string;
    { Os cabeçalhos, com o nome em minúsculas. }
    Headers: TJSONObject;
    { Quem chamou (nil numa rota pública). }
    User: TApiUser;
    constructor Create(ACalls: TObject; ANumber: Int64; Value: TJSONObject);
    destructor Destroy; override;
    { Item passa a ser do Ctx, que o libera no fim da função. }
    procedure Keep(Item: TObject);
    { O cabeçalho ('': não veio). }
    function Header(const Name: string): string;
    { Um pedido ao servidor da API, pelo nome (docs/api.md tem a lista). Fields passa a ser do
      cliente. }
    function Ask(const Op: string; Fields: TJSONObject = nil): TJSONData;
    { O corpo como veio. }
    function Body: RawByteString;
    { O próximo pedaço do corpo de uma rota com stream_body (vazio: acabou). }
    function Read: RawByteString;
    { Grava o corpo de uma rota com stream_body num arquivo e devolve o tamanho. }
    function SaveBody(const FileName: string): Int64;
    { O banco da API, ou outro Database pelo nome. }
    function Db(const Name: string = ''): TApiDb;
    { O JWT do usuário, para a resposta do login. }
    function IssueToken(AUser: TApiUser): string;
    { Abre uma sessão: os tokens de acesso e de renovação, prontos para devolver. }
    function OpenSession(AUser: TApiUser): TJSONData;
    { Troca o token de renovação (a recusa do Check fecha a sessão). }
    function RenewSession(const Token: string; Check: TApiCheck): TJSONData;
    procedure CloseSession;
    { Um pedido por vez com este nome, até o fim da função; ocupado, é um 409. }
    procedure Lock(const Name: string);
    { Limpa as respostas guardadas com este nome (o cache_names das rotas). }
    procedure ClearCache(const Name: string);
    { Quem está ligado e entrou no grupo. }
    function Sockets(const Group: string): TApiSockets;
    function UserSockets(const UserId: string): TApiSockets;
    { O que se guarda no lugar da senha. }
    function HashPassword(const Password: string): string;
    { Confere a senha com o que foi guardado ('': não há usuário, e leva o mesmo tempo). }
    function VerifyPassword(const Password, Stored: string): Boolean;
  end;

  { Um registro de um ApiTable prestes a ser gravado. }
  TApiChange = class
  public
    Table: string;
    { 'insert', 'update' ou 'delete'. }
    Kind: string;
    Key: TJSONObject;
    { O registro como está no banco (vazio numa inclusão). }
    Before: TJSONObject;
    { O que vai ser gravado: a função muda, tira e acrescenta à vontade. }
    After: TJSONObject;
    constructor Create(Value: TJSONObject);
    destructor Destroy; override;
    { O valor da coluna depois de gravar (nil: não há). }
    function Value(const Column: string): TJSONData;
  end;

  TApiValues = class;
  TApiValuesList = array of TApiValues;

  { Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui. }
  TApiValues = class
  private
    FCtx: TApiContext;
  public
    Values: TJSONObject;
    constructor Create(ACtx: TApiContext; AValues: TJSONObject);
    function Has(const Name: string): Boolean;
    function AsText(const Name: string): string;
    function AsInteger(const Name: string): Int64;
    function AsNumber(const Name: string): Double;
    function AsBoolean(const Name: string): Boolean;
    function AsDate(const Name: string): TDateTime;
    { nil: não veio. }
    function AsList(const Name: string): TJSONArray;
    function AsObject(const Name: string): TJSONObject;
    function AsFiles(const Name: string): TApiFiles;
    function AsFile(const Name: string): TApiFile;
    { Um opcional (Null: não veio). }
    function Optional(const Name: string): Variant;
    function OptionalDate(const Name: string): Variant;
    { Os campos de um objeto, para o tipo gerado dele (nil: não veio). }
    function AsFields(const Name: string): TApiValues;
    { Os campos de cada objeto de uma lista (vazia: não veio). }
    function AsFieldsList(const Name: string): TApiValuesList;
  end;

  { As funções da API. Rodam em várias threads ao mesmo tempo. }
  TApiRouteFunc = function(Values: TApiValues; Ctx: TApiContext): TApiResponse;
  TApiSocketFunc = procedure(Values: TApiValues; Socket: TApiSocket; Ctx: TApiContext);
  TApiMessageFunc = procedure(Values: TApiValues; Msg: TApiMessage; Socket: TApiSocket; Ctx: TApiContext);
  TApiAuthFunc = function(Credentials: TApiCredentials; Ctx: TApiContext): TApiUser;
  TApiTaskFunc = procedure(Ctx: TApiContext);
  TApiTableFunc = procedure(Change: TApiChange; Ctx: TApiContext);

  TAylis = class
  private
    { As rotas de uma API (o OnApi...). }
    FApi: TObject;
    FHandlers: TStringList;
    { As instâncias dos forms (TAylisForm), pelo id do form na tela. }
    FForms: TList;
    FQueued: TObjectQueue;
    { As respostas de um Call de fora que chegaram durante um de dentro. }
    FAnswers: TObjectList;
    FLastResult: TJSONData;
    { A resposta do evento-pergunta que roda agora (nil fora de um), e quantos rodam um dentro
      do outro (um evento-pergunta roda mesmo durante um Call). }
    FReply: TJSONObject;
    FAskDepth: Integer;
    { Os forms liberados na tela (o aviso __freed): os PostTo deles não rodam. }
    FFreed: TList;
    { Esperando um diálogo (MessageDlg, ShowModal): os eventos rodam já (os do modal). }
    FWaiting: Integer;
    FNextId: Integer;
    { A escrita vem de qualquer thread (Send numa TThread); a leitura, só da dos handlers. }
    FWriteLock: TCriticalSection;
    FPostLock: TCriticalSection;
    FPosted: TList;
    FOwner: TThreadID;
    { Já mandou o hello (a primeira mensagem, com a versão do protocolo). }
    FGreeted: Boolean;
    procedure CloseApi;
    procedure OnApi(const Name: string; Kind: Integer; Func: Pointer);
    procedure Greet;
    function MakeMessage(const Cmd: string; Fields: TJSONObject): TJSONObject;
    procedure RunPosted;
    function FormInstance(const Form: string; FormId: Int64): TAylisForm;
    function DispatchToForm(Msg: TJSONObject): Boolean;
    procedure CallFormMethod(Method: TMethod; Sender: TAylisComponent; Msg: TJSONObject);
    procedure HandleEvent(Msg: TJSONObject);
    procedure HandleNested(Got: TJSONObject);
    function FieldText(const DataSet, Field: string): string;
    procedure FormsFreed(Msg: TJSONObject);
    function WaitFor(const Cmd: string; Fields: TJSONObject): string;
    { A resposta adiada como veio (TJSONNull no Cancelar do Prompt); fica com o TAylis. }
    function WaitForData(const Cmd: string; Fields: TJSONObject): TJSONData;
    procedure DialogIcon(Fields: TJSONObject; const Icon, IconColor: string);
  protected
    { Escreve e lê uma mensagem (no stdin e no stdout; numa sessão, pelo servidor). }
    procedure WriteMessage(Msg: TJSONObject); virtual;
    function ReadMessage: TJSONObject; virtual;
    { Uma mensagem que não é resposta nem evento conhecido (as sessões tratam o "__post"). }
    procedure Special(Msg: TJSONObject); virtual;
  public
    constructor Create;
    destructor Destroy; override;
    { Envia um comando sem esperar resposta (erros chegam como evento "error"). }
    procedure Send(const Cmd: string; Fields: TJSONObject = nil);
    { Marca um trecho no profiler da IDE (a faixa "Marcas"): ProfileBegin('consulta'); ...
      ProfileEnd; }
    procedure ProfileBegin(const Name: string);
    procedure ProfileEnd;
    { Envia um comando e espera o resultado. Só da thread dos handlers. }
    function Call(const Cmd: string; Fields: TJSONObject = nil): TJSONData;
    { Chama uma rota pelo HttpClient Http e espera a resposta, com os eventos rodando (o cliente
      gerado de uma API usa: veja TApiBase). Uma recusa levanta EApiFault. O resultado é do
      TAylis: use antes da próxima chamada. }
    function ApiCall(Http: TAylisComponent; const Method, Path: string; Parts: TJSONObject): TJSONObject;
    { Roda Job na thread dos handlers, de qualquer thread: a
      tela devolve um eco que acorda o Loop, e Job roda na vez dele, entre os eventos. }
    procedure Post(Job: TAylisProc); overload;
    { Como o Post, ligado a um form: se o form foi liberado até lá (a janela fechou e saiu),
      o Job não roda (rodar com o form já liberado daria Access Violation). }
    procedure PostTo(Owner: TAylisForm; Job: TAylisProc);
    { Dentro de um evento-pergunta (o evento veio com "ask"): um campo da resposta (can_close,
      key, data, label, accept), que o cliente manda quando o handler termina. Os handlers
      com var (TAylisCloseQueryEvent...) já respondem sozinhos. }
    procedure Reply(const Name: string; Value: Boolean); overload;
    procedure Reply(const Name, Value: string); overload;
    { Handler pelo nome usado no layout ('frmClientes.nome': só daquele form). }
    procedure OnEvent(const Name: string; Handler: TAylisHandler);
    { Registra a função de uma rota da API pelo nome do cadastro ('dmClientes.obter'). Roda em várias
      threads ao mesmo tempo. O código gerado chama. }
    procedure OnApiRoute(const Name: string; Func: TApiRouteFunc);
    { Quem abre ou fecha uma rota WebSocket ou de eventos. }
    procedure OnApiSocket(const Name: string; Func: TApiSocketFunc);
    { Quem recebe as mensagens de uma rota WebSocket. }
    procedure OnApiMessage(const Name: string; Func: TApiMessageFunc);
    { Quem confere as credenciais (o auth_handler). }
    procedure OnApiAuth(const Name: string; Func: TApiAuthFunc);
    { Uma tarefa agendada (ApiTask). }
    procedure OnApiTask(const Name: string; Func: TApiTaskFunc);
    { Quem confere cada registro de um ApiTable antes de gravar. }
    procedure OnApiTable(const Name: string; Func: TApiTableFunc);
    { De um evento: manda a quem está ligado num grupo da API (nas rotas, o Ctx.Sockets). Value
      passa a ser do cliente. }
    procedure ApiSend(const Group: string; const Text: string); overload;
    procedure ApiSend(const Group: string; Value: TJSONData; const Event: string = ''); overload;
    { Como o ApiSend, a todas as conexões de um usuário. }
    procedure ApiSendUser(const UserId: string; const Text: string);
    { De um evento: limpa as respostas guardadas com este nome (nas rotas, o Ctx.ClearCache). }
    procedure ApiClearCache(const Name: string);
    { Cria o form na tela e devolve a instância dele; Another: mais uma janela do mesmo form, mesmo que ele já exista. }
    function CreateForm(const Form: string; Another: Boolean = False): TAylisForm; overload;
    { O mesmo pela classe do form (`Aylis.CreateForm(TFrmProgresso)`): sem o nome em texto
      no código. }
    function CreateForm(FormClass: TAylisFormClass; Another: Boolean = False): TAylisForm; overload;
    { O valor de um campo decimal (Currency, BCD) no tipo exato:
      o protocolo manda o texto, e ele nunca passa por Double. Nulo: 0. }
    function FieldAsCurrency(const DataSet, Field: string): Currency;
    function FieldAsBCD(const DataSet, Field: string): TBCD;
    // O texto no idioma do aplicativo (locales/<idioma>.json do projeto); {0}, {1}... no texto
    // traduzido recebem os Values: Tr('Olá, {0}', [Nome]).
    function Tr(const Text: string): string; overload;
    function Tr(const Text: string; const Values: array of const): string; overload;
    // A quantidade no idioma do aplicativo: TrPlural(N, '{0} arquivo', '{0} arquivos'); {0} é
    // a quantidade, e os Values vão para {1}, {2}...
    function TrPlural(Count: Double; const One, Other: string): string; overload;
    function TrPlural(Count: Double; const One, Other: string; const Values: array of const): string; overload;
    { Troca o idioma com o app aberto (formatos e textos da tela). }
    procedure SetLanguage(const Language: string);
    { Guarda um arquivo na memória da tela com o caminho Path (anexos/1.png): o image de um Image
      ou a imagem de um Markdown com esse caminho mostram estes bytes. Tire com RemoveResource
      quando não precisar mais (o Aylis não limpa sozinho). }
    procedure PutResource(const Path: string; const Data: RawByteString);
    { Tira da memória um arquivo de PutResource. }
    procedure RemoveResource(const Path: string);
    { Caixa de mensagem que espera: devolve o botão ('yes', 'no',
      'ok'...). Kind: information, warning, error, confirmation. Enquanto espera, os eventos
      continuam rodando (os Post também). }
    function MessageDlg(const Text: string; const Kind: string; const Buttons: array of string): string; overload;
    { A caixa de mensagem com outro ícone: Icon (nome de ícone) e IconColor (token do tema,
      como 'danger', ou '#rrggbb'); vazios, fica o do tipo. }
    function MessageDlg(const Text: string; const Kind: string; const Buttons: array of string;
      const Icon: string; const IconColor: string = ''): string; overload;
    { A pergunta com um campo de texto (OK e Cancelar), que espera, como o InputQuery: Value
      entra como o valor inicial e sai com o texto digitado; False no Cancelar. Required não
      deixa confirmar vazio. Enquanto espera, os eventos continuam rodando. }
    function Prompt(const Title, LabelText: string; var Value: string; Required: Boolean = False;
      const Icon: string = ''; const IconColor: string = ''): Boolean;
    { Abre o form como modal e espera ele fechar: devolve o
      resultado ('ok', 'cancel'...). Com Container (um componente de outro form, como a página
      de uma aba), o modal fica só nele e o resto da tela continua respondendo. }
    function ShowModal(Form: TAylisForm; Container: TAylisComponent = nil): string;
    { Abre o form e trata os eventos até a tela fechar. }
    procedure Run(const Form: string);
    { Trata os eventos até a tela fechar. }
    procedure Loop;
  end;

  TAylisServer = class;
  TAylisUser = class;
  TAylisSession = class;

  { Um trabalho para rodar na thread de uma tela (Post, Broadcast). }
  TAylisJob = procedure(Session: TAylisSession) of object;

  { Uma tela da ponte com --sessions (aylis-host --bridge ... --sessions): um processo atende
    todas as telas e cada uma ganha uma instância da sua subclasse, numa thread própria (um
    handler demorado não trava as outras; uma exceção fica nela). Guarde o estado da tela nos
    campos da subclasse (nunca em variáveis globais, que são de todas). A API é a do TAylis.

      TContador = class(TAylisSession)
        Total: Integer;
        procedure Started; override;   // OnEvent(...); Run('frmVendas');
      end;
      TAylisServer.Serve(TContador); }
  TAylisSession = class(TAylis)
  private
    FServer: TAylisServer;
    FNumber: Integer;
    FUser: TAylisUser;
    FLock: TCriticalSection;
    FSignal: TEventObject;
    FInbox: TStringList;
    FJobs: TList;
  protected
    procedure WriteMessage(Msg: TJSONObject); override;
    function ReadMessage: TJSONObject; override;
    procedure Special(Msg: TJSONObject); override;
  public
    constructor Create(AServer: TAylisServer; ANumber: Integer); virtual;
    destructor Destroy; override;
    { Entrega uma mensagem a esta tela (o servidor chama). }
    procedure Deliver(const Line: string);
    { Roda Job(Self) na thread desta tela (de qualquer thread). }
    procedure Post(Job: TAylisJob); overload;
    { A tela conectou: monte o estado e abra o form. }
    procedure Started; virtual; abstract;
    { A tela saiu (fechou o app ou caiu a rede). }
    procedure Ended; virtual;
    { Liga esta tela ao usuário Id: as telas do mesmo usuário dividem o mesmo TAylisUser. }
    procedure Login(const Id: string);
    { Solta o usuário desta tela (sozinho, ao fechar). }
    procedure Logout;
    property Number: Integer read FNumber;
    property User: TAylisUser read FUser;
    property Server: TAylisServer read FServer;
  end;

  TAylisSessionClass = class of TAylisSession;

  { O usuário logado, dividido pelas telas dele. Data guarda o que vale para todas (o
    carrinho, as preferências); use Lock.Enter/Lock.Leave quando duas telas podem mexer ao
    mesmo tempo. }
  TAylisUser = class
  private
    FId: string;
    FSessions: TList;
  public
    Data: TJSONObject;
    Lock: TCriticalSection;
    constructor Create(const AId: string);
    destructor Destroy; override;
    { Roda Job(tela) na thread de cada tela do usuário (atualizar todas). }
    procedure Broadcast(Job: TAylisJob);
    property Id: string read FId;
  end;

  { O processo das sessões: lê o stdin e entrega cada mensagem à tela dela. }
  TAylisServer = class
  private
    FLock: TCriticalSection;
    FWriteLock: TCriticalSection;
    FSessions: TList;
    FUsers: TStringList;
    function UserOf(const Id: string): TAylisUser;
    procedure Leave(AUser: TAylisUser; Session: TAylisSession);
    procedure Forget(Session: TAylisSession);
  public
    constructor Create;
    destructor Destroy; override;
    procedure WriteLine(const Text: string);
    { Atende as telas da ponte com --sessions: uma instância de SessionClass por tela. }
    class procedure Serve(SessionClass: TAylisSessionClass);
  end;

{ O JSON de um valor opcional de um pedido da API (o Null vira null; uma data, 2026-02-28). }
function ApiJson(const Value: Variant): TJSONData;

{ Escreve no console do aylis-host (o stdout é do protocolo). }
procedure AylisLog(const Text: string);

type
  { O ponteiro de um on_click (o campo pointer do evento): X/Y no componente, FormX/FormY no
    form, Button ('primary', 'secondary', 'middle'...), as teclas apertadas e Kind ('mouse',
    'touch', 'pen'). }
  TAylisPointer = record
    X, Y, FormX, FormY: Double;
    Button, Kind: string;
    Ctrl, Shift, Alt, Meta: Boolean;
    Clicks: Integer;
  end;

{ No on_click do mouse, do toque ou da caneta, preenche Info e devolve True; no clique do
  teclado ou do código (o evento vem sem pointer), devolve False:

    if AylisPointer(Event, P) and P.Ctrl then ... }
function AylisPointer(Event: TJSONObject; out Info: TAylisPointer): Boolean;

type
  TAylisChanges = array of TJSONObject;

  { As alterações de um apply_updates, para o backend gravar do jeito dele, na ordem de
    gravar (o mestre incluído antes dos itens; as exclusões do mestre por último). Cada
    alteração é um TJSONObject: ref, op ('insert', 'update', 'delete'), data_set, key, old,
    new e, no item incluído sob um mestre também incluído, master. Ao aceitar o mestre com a
    chave gerada, os itens dele já recebem a chave antes de serem gravados:

      Delta := TAylisDelta.Create(Event);
      try
        for C in Delta.Inserted('cdsPedidos') do
          Delta.Accept(C, TJSONObject.Create(['id', InserirPedido(C)]));
        ...
        Aylis.Reply('results', Delta.ResultsJSON);
      finally
        Delta.Free;
      end;

    As alterações são cópias (o evento pode ser liberado); os Values passados a Accept passam
    a ser do delta. }
  TAylisDelta = class
  private
    FDataSet: string;
    FChanges: TJSONArray;
    FResults: TJSONArray;
    function GetCount: Integer;
    function GetChange(Index: Integer): TJSONObject;
    function Filter(const Op, ADataSet: string): TAylisChanges;
  public
    { Source: o evento (com args), os args (o objeto com changes) ou o texto JSON. }
    constructor Create(Source: TJSONData); overload;
    constructor Create(const JSON: string); overload;
    destructor Destroy; override;
    function Inserted(const ADataSet: string = ''): TAylisChanges;
    function Updated(const ADataSet: string = ''): TAylisChanges;
    function Deleted(const ADataSet: string = ''): TAylisChanges;
    function OfDataSet(const ADataSet: string): TAylisChanges;
    { Gravou; Values são os que o banco definiu (a chave gerada). }
    procedure Accept(Change: TJSONObject; Values: TJSONObject = nil);
    { Não gravou: a mensagem vai para a tela e o registro continua pendente. }
    procedure Reject(Change: TJSONObject; const Message: string);
    { Os resultados, para o Reply('results', ...) do on_apply_updates. }
    function ResultsJSON: string;
    property DataSet: string read FDataSet;
    property Count: Integer read GetCount;
    property Changes[Index: Integer]: TJSONObject read GetChange; default;
    property Results: TJSONArray read FResults;
  end;

type
  { Um campo que a API recusou, com o motivo. }
  TApiFieldFault = record
    Field, Message: string;
  end;

  { Por que um pedido a uma API não deu certo. O Message já serve para o usuário. }
  EApiFault = class(EAylis)
  public
    { O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo). }
    Status: Integer;
    Fields: array of TApiFieldFault;
    { O corpo da resposta, como veio. }
    Body: string;
    constructor CreateFrom(Fault: TJSONObject);
    { Falta entrar, ou o token venceu. }
    function IsUnauthorized: Boolean;
    { A API não respondeu. }
    function IsOffline: Boolean;
  end;

  { A resposta de uma rota como veio: o status, os cabeçalhos (nome=valor, em minúsculas) e os
    bytes. }
  TApiReply = record
    Status: Integer;
    Headers: array of string;
    Body: TBytes;
    function Text: string;
    function Header(const Name: string): string;
  end;

  { Um arquivo para o campo de um formulário de uma API: os bytes (ApiUploadBytes) ou um do disco
    (ApiUploadFile). }
  TApiUpload = record
    { O nome que a API recebe. }
    Name: string;
    { O Content-Type; vazio: o da extensão do nome. }
    ContentType: string;
    Body: TBytes;
    { Um arquivo do computador da tela, lido por ela. }
    Path: string;
  end;
  TApiUploads = array of TApiUpload;

  TApiStrings = array of string;
  TApiInts = array of Int64;
  TApiFloats = array of Double;
  TApiBools = array of Boolean;

  { A base do cliente gerado de uma API (src/clients). Os pedidos vão pelo HttpClient do form, com o
    BaseUrl, os limites e a credencial dele. }
  TApiBase = record
    Http: TAylisComponent;
    KeyHeader: string;
    procedure Credential(const Header, Value: string);
    procedure PasswordCredential(const User, Password: string);
    { Manda o token em todos os pedidos deste HttpClient. }
    procedure SignIn(const Token: string);
    { Esquece a credencial. }
    procedure SignOut;
    { O resultado é de quem chama (libere). }
    function CallJson(const Method, Path: string; Parts: TJSONObject): TJSONData;
    procedure CallDone(const Method, Path: string; Parts: TJSONObject);
    function CallRaw(const Method, Path: string; Parts: TJSONObject): TApiReply;
    function CallSave(const Method, Path, FileName: string; Parts: TJSONObject): string;
    procedure OpenSocket(Socket: TAylisComponent; const Path: string; Parts: TJSONObject);
    procedure OpenEvents(Events: TAylisComponent; const Path: string; Parts: TJSONObject);
  end;

{ A leitura e a escrita dos valores de uma API: um campo que falta ou que veio null fica com o
  valor vazio; num opcional (Variant), Null. Um Variant sem valor não vai no pedido. }
function ApiFind(Data: TJSONData; const Name: string): TJSONData;
function ApiText(Data: TJSONData): string;
function ApiInt(Data: TJSONData): Int64;
function ApiFloat(Data: TJSONData): Double;
function ApiBool(Data: TJSONData): Boolean;
function ApiAny(Data: TJSONData): string;
function ApiValue(Data: TJSONData): Variant;
function ApiStrings(Data: TJSONData): TApiStrings;
function ApiInts(Data: TJSONData): TApiInts;
function ApiFloats(Data: TJSONData): TApiFloats;
function ApiBools(Data: TJSONData): TApiBools;
function ApiJson(const Value: string): TJSONData; overload;
function ApiJson(Value: Int64): TJSONData; overload;
function ApiJson(Value: Double): TJSONData; overload;
function ApiJson(Value: Boolean): TJSONData; overload;
function ApiJson(const Value: TApiStrings): TJSONData; overload;
function ApiJson(const Value: TApiInts): TJSONData; overload;
function ApiJson(const Value: TApiFloats): TJSONData; overload;
function ApiJson(const Value: TApiBools): TJSONData; overload;
function ApiOptional(const Value: Variant): TJSONData;
function ApiDate(Value: TDateTime): TJSONData;
{ Um JSON livre, escrito num texto (vazio: null). }
function ApiParse(const Text: string): TJSONData;
function ApiBytes(const Body: TBytes): TJSONData;
{ Um arquivo do computador da tela, lido por ela. É o que serve para um arquivo grande: os bytes não
  passam pela ligação entre a tela e o código. }
function ApiUploadFile(const FileName: string): TApiUpload;
function ApiUploadBytes(const Name: string; const Body: TBytes): TApiUpload;
{ Um arquivo sem nome nem caminho não vai no pedido. }
function ApiUploadJson(const Value: TApiUpload): TJSONData;
function ApiUploadsJson(const Value: TApiUploads): TJSONData;
{ Acrescenta um valor; um null não entra. }
procedure ApiPut(Into: TJSONObject; const Name: string; Value: TJSONData);

const
  { O delta de exemplo dos selftests dos clientes (o mesmo em todas as linguagens). }
  AylisSampleDelta =
    '{"data_set":"cdsPedidos","changes":[' +
    '{"ref":1,"op":"insert","data_set":"cdsPedidos","key":{"id":-1},"new":{"id":-1,"cliente":"Joao"}},' +
    '{"ref":2,"op":"insert","data_set":"cdsItens","key":{"id":-2},"new":{"id":-2,"pedido_id":-1},' +
    '"master":{"data_set":"cdsPedidos","ref":1,"fields":{"pedido_id":"id"}}},' +
    '{"ref":3,"op":"update","data_set":"cdsItens","key":{"id":10},"old":{"produto":"A"},"new":{"produto":"B"}},' +
    '{"ref":4,"op":"delete","data_set":"cdsPedidos","key":{"id":7},"old":{"id":7}}]}';

{ O texto que todos os clientes escrevem ao conferir o TAylisDelta com o AylisSampleDelta. }
function AylisDeltaSelftest: string;

{ Registra a classe de um form (na initialization da unit dele): cada form com esse nome
  aberto na tela vira uma instância dela. Global, se dado, aponta para a primeira (a
  variável global do form, como frmClientes). }
procedure RegisterForm(AClass: TAylisFormClass; const Name: string; Global: PPointer = nil);

{ Registra os handlers tipados do form (o aylisforms.pas gerado chama no RegisterForms). }
procedure RegisterTypedHandlers(const Form: string; Dispatch: TAylisTypedDispatch);

{ As cores e as margens do acesso tipado. }
function AylisRGB(R, G, B: Byte; A: Byte = 255): TAylisColor;
{ '#RRGGBB', '#RRGGBBAA' ou '#RGB' (inválida: EAylis). }
function AylisColorHex(const Text: string): TAylisColor;
function AylisColorToken(const Name: string): TAylisColor;
function AylisColorFromJSON(Data: TJSONData): TAylisColor;
function AylisColorToJSON(const C: TAylisColor): TJSONData;
function AylisBounds(ALeft, ATop, ARight, ABottom: Double): TAylisBounds;
function AylisBoundsAll(V: Double): TAylisBounds;
function AylisBoundsFromJSON(Data: TJSONData): TAylisBounds;
function AylisBoundsToJSON(const B: TAylisBounds): TJSONData;
{ A sombra ('dx dy desfoque [espalhamento] [#cor]'; inválida ou vazia: Valid = False). }
function AylisShadow(ADx, ADy, ABlur: Double; ASpread: Double; const AColor: TAylisColor): TAylisShadow;
function AylisShadowFromJSON(Data: TJSONData): TAylisShadow;
function AylisShadowToJSON(const S: TAylisShadow): TJSONData;
{ As curvas: pelo nome ('out_quad') ou a Bézier cúbica. }
function AylisEasing(const AName: string): TAylisEasing;
function AylisCubicBezier(AX1, AY1, AX2, AY2: Double): TAylisEasing;
function AylisEasingFromJSON(Data: TJSONData): TAylisEasing;
function AylisEasingToJSON(const E: TAylisEasing): TJSONData;
{ Os pontos ('0.5,0 1,1 0,1'). }
function AylisPointsFromJSON(Data: TJSONData): TAylisPointArray;
function AylisPointsToJSON(const P: TAylisPointArray): TJSONData;

implementation

var
  AylisNumbers: TFormatSettings;

function Num(V: Double): string;
begin
  Result := FloatToStr(Round(V * 1000) / 1000, AylisNumbers);
end;

function AylisShadow(ADx, ADy, ABlur: Double; ASpread: Double; const AColor: TAylisColor): TAylisShadow;
begin
  Result.Dx := ADx;
  Result.Dy := ADy;
  Result.Blur := ABlur;
  Result.Spread := ASpread;
  Result.Color := AColor;
  Result.Valid := True;
end;

function AylisShadowFromJSON(Data: TJSONData): TAylisShadow;
var
  Parts: TStringArray;
  Token: string;
  Numbers: array of Double;
  V: Double;
  HasColor: Boolean;
begin
  Result := AylisShadow(0, 0, 0, 0, AylisRGB(0, 0, 0, 64));
  Result.Valid := False;
  if (Data = nil) or (Data.JSONType <> jtString) then
    Exit;
  Numbers := nil;
  HasColor := False;
  Parts := StringReplace(Data.AsString, ',', ' ', [rfReplaceAll]).Split([' ']);
  for Token in Parts do
    if Token = '' then
      Continue
    else if TryStrToFloat(StringReplace(Token, 'px', '', []), V, AylisNumbers) then
      Insert(V, Numbers, Length(Numbers))
    else if (not HasColor) and (Token <> '') and (Token[1] = '#') then
    begin
      Result.Color := AylisColorHex(Token);
      HasColor := True;
    end
    else
      Exit;
  if (Length(Numbers) < 2) or (Length(Numbers) > 4) then
    Exit;
  Result.Dx := Numbers[0];
  Result.Dy := Numbers[1];
  if Length(Numbers) > 2 then
    Result.Blur := Numbers[2];
  if Length(Numbers) > 3 then
    Result.Spread := Numbers[3];
  Result.Valid := True;
end;

function AylisShadowToJSON(const S: TAylisShadow): TJSONData;
var
  Text: string;
  C: TJSONData;
begin
  if not S.Valid then
    Exit(TJSONString.Create(''));
  Text := Num(S.Dx) + ' ' + Num(S.Dy) + ' ' + Num(S.Blur);
  if S.Spread <> 0 then
    Text := Text + ' ' + Num(S.Spread);
  C := AylisColorToJSON(S.Color);
  try
    Result := TJSONString.Create(Text + ' ' + C.AsString);
  finally
    C.Free;
  end;
end;

function AylisEasing(const AName: string): TAylisEasing;
begin
  Result.Name := AName;
  Result.IsBezier := False;
  Result.X1 := 0;
  Result.Y1 := 0;
  Result.X2 := 1;
  Result.Y2 := 1;
end;

function AylisCubicBezier(AX1, AY1, AX2, AY2: Double): TAylisEasing;
begin
  Result := AylisEasing('');
  Result.IsBezier := True;
  Result.X1 := AX1;
  Result.Y1 := AY1;
  Result.X2 := AX2;
  Result.Y2 := AY2;
end;

function AylisEasingFromJSON(Data: TJSONData): TAylisEasing;
var
  Text: string;
  Parts: TStringArray;
  V: array[0..3] of Double;
  I: Integer;
begin
  Result := AylisEasing('linear');
  if (Data = nil) or (Data.JSONType <> jtString) then
    Exit;
  Text := Trim(Data.AsString);
  if (Copy(Text, 1, 13) = 'cubic-bezier(') and (Text[Length(Text)] = ')') then
  begin
    Parts := Copy(Text, 14, Length(Text) - 14).Split([',']);
    if Length(Parts) <> 4 then
      Exit;
    for I := 0 to 3 do
      if not TryStrToFloat(Trim(Parts[I]), V[I], AylisNumbers) then
        Exit;
    Exit(AylisCubicBezier(V[0], V[1], V[2], V[3]));
  end;
  Text := LowerCase(Text);
  if Text = 'ease' then
    Exit(AylisCubicBezier(0.25, 0.1, 0.25, 1))
  else if Text = 'ease-in' then
    Exit(AylisCubicBezier(0.42, 0, 1, 1))
  else if Text = 'ease-out' then
    Exit(AylisCubicBezier(0, 0, 0.58, 1))
  else if Text = 'ease-in-out' then
    Exit(AylisCubicBezier(0.42, 0, 0.58, 1));
  Text := StringReplace(Text, '-', '_', [rfReplaceAll]);
  if (Text = 'linear') or (Text = 'in_quad') or (Text = 'out_quad') or (Text = 'in_out_quad') or (Text = 'out_cubic') or (Text = 'in_out_cubic') or (Text = 'out_back') then
    Result := AylisEasing(Text);
end;

function AylisEasingToJSON(const E: TAylisEasing): TJSONData;
begin
  if E.IsBezier then
    Result := TJSONString.Create('cubic-bezier(' + Num(E.X1) + ', ' + Num(E.Y1) + ', ' + Num(E.X2) + ', ' + Num(E.Y2) + ')')
  else
    Result := TJSONString.Create(E.Name);
end;

function AylisPointsFromJSON(Data: TJSONData): TAylisPointArray;
var
  Pair, Text: string;
  XY: TStringArray;
  P: TAylisPoint;
begin
  Result := nil;
  if (Data = nil) or (Data.JSONType <> jtString) then
    Exit;
  Text := Data.AsString;
  for Pair in Text.Split([' ']) do
  begin
    XY := Pair.Split([',']);
    if (Length(XY) = 2) and TryStrToFloat(XY[0], P.X, AylisNumbers) and TryStrToFloat(XY[1], P.Y, AylisNumbers) then
      Insert(P, Result, Length(Result));
  end;
end;

function AylisPointsToJSON(const P: TAylisPointArray): TJSONData;
var
  I: Integer;
  Text: string;
begin
  Text := '';
  for I := 0 to High(P) do
  begin
    if I > 0 then
      Text := Text + ' ';
    Text := Text + Num(P[I].X) + ',' + Num(P[I].Y);
  end;
  Result := TJSONString.Create(Text);
end;

function AylisRGB(R, G, B: Byte; A: Byte): TAylisColor;
begin
  Result.R := R;
  Result.G := G;
  Result.B := B;
  Result.A := A;
  Result.Token := '';
end;

function AylisColorHex(const Text: string): TAylisColor;
var
  H: string;
  V: Integer;
  function Part(I: Integer): Byte;
  begin
    if not TryStrToInt('$' + Copy(H, I, 2), V) then
      raise EAylis.CreateFmt('cor inválida: %s (use #RRGGBB ou #RRGGBBAA)', [Text]);
    Result := V;
  end;
begin
  H := Trim(Text);
  if (H <> '') and (H[1] = '#') then
    Delete(H, 1, 1);
  if Length(H) = 3 then
    H := H[1] + H[1] + H[2] + H[2] + H[3] + H[3];
  if (Length(H) <> 6) and (Length(H) <> 8) then
    raise EAylis.CreateFmt('cor inválida: %s (use #RRGGBB ou #RRGGBBAA)', [Text]);
  Result := AylisRGB(Part(1), Part(3), Part(5), 255);
  if Length(H) = 8 then
    Result.A := Part(7);
end;

function AylisColorToken(const Name: string): TAylisColor;
begin
  Result := AylisRGB(0, 0, 0, 255);
  Result.Token := Trim(Name);
end;

function AylisColorFromJSON(Data: TJSONData): TAylisColor;
var
  S: string;
begin
  Result := AylisRGB(0, 0, 0, 255);
  if (Data = nil) or (Data.JSONType <> jtString) then
    Exit;
  S := Data.AsString;
  if S = '' then
    Exit;
  if S[1] = '#' then
    Result := AylisColorHex(S)
  else
    Result := AylisColorToken(S);
end;

function AylisColorToJSON(const C: TAylisColor): TJSONData;
begin
  if C.Token <> '' then
    Result := TJSONString.Create(C.Token)
  else if C.A = 255 then
    Result := TJSONString.Create(Format('#%.2X%.2X%.2X', [C.R, C.G, C.B]))
  else
    Result := TJSONString.Create(Format('#%.2X%.2X%.2X%.2X', [C.R, C.G, C.B, C.A]));
end;

function AylisBounds(ALeft, ATop, ARight, ABottom: Double): TAylisBounds;
begin
  Result.Left := ALeft;
  Result.Top := ATop;
  Result.Right := ARight;
  Result.Bottom := ABottom;
end;

function AylisBoundsAll(V: Double): TAylisBounds;
begin
  Result := AylisBounds(V, V, V, V);
end;

function AylisBoundsFromJSON(Data: TJSONData): TAylisBounds;
var
  A: TJSONArray;
  O: TJSONObject;
begin
  Result := AylisBoundsAll(0);
  if Data = nil then
    Exit;
  case Data.JSONType of
    jtNumber: Result := AylisBoundsAll(Data.AsFloat);
    jtArray:
      begin
        A := TJSONArray(Data);
        if A.Count = 2 then
          Result := AylisBounds(A.Floats[0], A.Floats[1], A.Floats[0], A.Floats[1])
        else if A.Count = 4 then
          Result := AylisBounds(A.Floats[0], A.Floats[1], A.Floats[2], A.Floats[3]);
      end;
    jtObject:
      begin
        O := TJSONObject(Data);
        Result := AylisBounds(O.Get('left', 0.0), O.Get('top', 0.0), O.Get('right', 0.0), O.Get('bottom', 0.0));
      end;
  end;
end;

function AylisBoundsToJSON(const B: TAylisBounds): TJSONData;
begin
  Result := TJSONArray.Create([B.Left, B.Top, B.Right, B.Bottom]);
end;

type
  { A thread de uma tela. }
  TSessionThread = class(TThread)
  private
    FSession: TAylisSession;
  protected
    procedure Execute; override;
  public
    constructor Create(Session: TAylisSession);
  end;

  { Um Post pendente. }
  TJobBox = class
    Job: TAylisJob;
  end;

  { Um Post pendente do TAylis (desktop). }
  TProcBox = class
    Job: TAylisProc;
    { O form dono (PostTo): liberado até lá, o Job não roda. 0: sem dono. }
    Owner: Int64;
  end;

threadvar
  { O Output desta thread já está em UTF-8. }
  OutputReady: Boolean;

constructor TSessionThread.Create(Session: TAylisSession);
begin
  FSession := Session;
  FreeOnTerminate := True;
  inherited Create(False);
end;

procedure TSessionThread.Execute;
begin
  // Output e StdErr são de cada thread no Free Pascal: UTF-8 aqui também.
  SetTextCodePage(Output, CP_UTF8);
  SetTextCodePage(StdErr, CP_UTF8);
  SetTextLineEnding(Output, #10);
  try
    FSession.Started;
  except
    on E: Exception do
      AylisLog('erro na sessão ' + IntToStr(FSession.Number) + ': ' + E.Message);
  end;
  try
    FSession.Ended;
  except
    on E: Exception do
      AylisLog('erro em Ended da sessão ' + IntToStr(FSession.Number) + ': ' + E.Message);
  end;
  FSession.Logout;
  FSession.Server.Forget(FSession);
end;

constructor TAylisSession.Create(AServer: TAylisServer; ANumber: Integer);
begin
  inherited Create;
  FServer := AServer;
  FNumber := ANumber;
  FLock := TCriticalSection.Create;
  FSignal := TEventObject.Create(nil, False, False, '');
  FInbox := TStringList.Create;
  FJobs := TList.Create;
end;

destructor TAylisSession.Destroy;
begin
  FJobs.Free;
  FInbox.Free;
  FSignal.Free;
  FLock.Free;
  inherited Destroy;
end;

procedure TAylisSession.WriteMessage(Msg: TJSONObject);
begin
  try
    Msg.Add('session', FNumber);
    FServer.WriteLine(Msg.AsJSON);
  finally
    Msg.Free;
  end;
end;

function TAylisSession.ReadMessage: TJSONObject;
var
  Line: string;
  Data: TJSONData;
begin
  repeat
    FLock.Enter;
    try
      if FInbox.Count > 0 then
      begin
        Line := FInbox[0];
        FInbox.Delete(0);
      end
      else
        Line := '';
    finally
      FLock.Leave;
    end;
    if Line = '' then
    begin
      FSignal.WaitFor(INFINITE);
      Continue;
    end;
    Data := GetJSON(Line);
    if Data is TJSONObject then
      Exit(TJSONObject(Data));
    Data.Free;
  until False;
end;

procedure TAylisSession.Deliver(const Line: string);
begin
  FLock.Enter;
  try
    FInbox.Add(Line);
  finally
    FLock.Leave;
  end;
  FSignal.SetEvent;
end;

procedure TAylisSession.Post(Job: TAylisJob);
var
  Box: TJobBox;
begin
  Box := TJobBox.Create;
  Box.Job := Job;
  FLock.Enter;
  try
    FJobs.Add(Box);
  finally
    FLock.Leave;
  end;
  Deliver('{"event": "__post"}');
end;

procedure TAylisSession.Special(Msg: TJSONObject);
var
  Box: TJobBox;
begin
  repeat
    FLock.Enter;
    try
      if FJobs.Count = 0 then
        Exit;
      Box := TJobBox(FJobs[0]);
      FJobs.Delete(0);
    finally
      FLock.Leave;
    end;
    try
      try
        Box.Job(Self);
      except
        on E: Exception do
          AylisLog('erro no post: ' + E.Message);
      end;
    finally
      Box.Free;
    end;
  until False;
end;

procedure TAylisSession.Ended;
begin
end;

procedure TAylisSession.Login(const Id: string);
begin
  Logout;
  FUser := FServer.UserOf(Id);
  FUser.Lock.Enter;
  try
    FUser.FSessions.Add(Self);
  finally
    FUser.Lock.Leave;
  end;
end;

procedure TAylisSession.Logout;
begin
  if FUser <> nil then
    FServer.Leave(FUser, Self);
  FUser := nil;
end;

constructor TAylisUser.Create(const AId: string);
begin
  inherited Create;
  FId := AId;
  FSessions := TList.Create;
  Data := TJSONObject.Create;
  Lock := TCriticalSection.Create;
end;

destructor TAylisUser.Destroy;
begin
  Lock.Free;
  Data.Free;
  FSessions.Free;
  inherited Destroy;
end;

procedure TAylisUser.Broadcast(Job: TAylisJob);
var
  I: Integer;
  List: array of TAylisSession;
begin
  Lock.Enter;
  try
    SetLength(List, FSessions.Count);
    for I := 0 to FSessions.Count - 1 do
      List[I] := TAylisSession(FSessions[I]);
  finally
    Lock.Leave;
  end;
  for I := 0 to High(List) do
    List[I].Post(Job);
end;

constructor TAylisServer.Create;
begin
  inherited Create;
  FLock := TCriticalSection.Create;
  FWriteLock := TCriticalSection.Create;
  FSessions := TList.Create;
  FUsers := TStringList.Create;
  FUsers.Sorted := True;
end;

destructor TAylisServer.Destroy;
begin
  FUsers.Free;
  FSessions.Free;
  FWriteLock.Free;
  FLock.Free;
  inherited Destroy;
end;

procedure TAylisServer.WriteLine(const Text: string);
begin
  FWriteLock.Enter;
  try
    Write(Output, Text, #10);
    Flush(Output);
  finally
    FWriteLock.Leave;
  end;
end;

function TAylisServer.UserOf(const Id: string): TAylisUser;
var
  I: Integer;
begin
  FLock.Enter;
  try
    I := FUsers.IndexOf(Id);
    if I < 0 then
      I := FUsers.AddObject(Id, TAylisUser.Create(Id));
    Result := TAylisUser(FUsers.Objects[I]);
  finally
    FLock.Leave;
  end;
end;

procedure TAylisServer.Leave(AUser: TAylisUser; Session: TAylisSession);
var
  Empty: Boolean;
  I: Integer;
begin
  AUser.Lock.Enter;
  try
    AUser.FSessions.Remove(Session);
    Empty := AUser.FSessions.Count = 0;
  finally
    AUser.Lock.Leave;
  end;
  if Empty then
  begin
    FLock.Enter;
    try
      I := FUsers.IndexOf(AUser.Id);
      if I >= 0 then
        FUsers.Delete(I);
    finally
      FLock.Leave;
    end;
  end;
end;

procedure TAylisServer.Forget(Session: TAylisSession);
begin
  FLock.Enter;
  try
    FSessions.Remove(Session);
  finally
    FLock.Leave;
  end;
end;

class procedure TAylisServer.Serve(SessionClass: TAylisSessionClass);
var
  Server: TAylisServer;
  Line, Kind: string;
  Data: TJSONData;
  Msg: TJSONObject;
  Number, I: Integer;
  Session, Found: TAylisSession;
begin
  DefaultSystemCodePage := CP_UTF8;
  SetTextCodePage(Input, CP_UTF8);
  SetTextCodePage(Output, CP_UTF8);
  SetTextCodePage(StdErr, CP_UTF8);
  SetTextLineEnding(Output, #10);
  Server := TAylisServer.Create;
  while not EOF(Input) do
  begin
    ReadLn(Input, Line);
    if Trim(Line) = '' then
      Continue;
    Data := GetJSON(Line);
    try
      if not (Data is TJSONObject) then
        Continue;
      Msg := TJSONObject(Data);
      if (Msg.Find('session') = nil) or (Msg.Find('session').JSONType <> jtNumber) then
        Continue;
      Number := Msg.Integers['session'];
      Msg.Delete('session');
      Kind := Msg.Get('event', '');
      if Kind = 'session_open' then
      begin
        Session := SessionClass.Create(Server, Number);
        Server.FLock.Enter;
        try
          Server.FSessions.Add(Session);
        finally
          Server.FLock.Leave;
        end;
        TSessionThread.Create(Session);
        Continue;
      end;
      Found := nil;
      Server.FLock.Enter;
      try
        for I := 0 to Server.FSessions.Count - 1 do
          if TAylisSession(Server.FSessions[I]).Number = Number then
            Found := TAylisSession(Server.FSessions[I]);
      finally
        Server.FLock.Leave;
      end;
      if Found = nil then
        Continue;
      if Kind = 'session_close' then
        Found.Deliver('{"event": "closed"}')
      else
        Found.Deliver(Msg.AsJSON);
    finally
      Data.Free;
    end;
  end;
end;

type
  THandlerBox = class
    Handler: TAylisHandler;
  end;

procedure AylisLog(const Text: string);
begin
  WriteLn(StdErr, '[backend] ', Text);
  Flush(StdErr);
end;

function AylisPointer(Event: TJSONObject; out Info: TAylisPointer): Boolean;
var
  P: TJSONData;
  Modifiers: TJSONArray;
  I: Integer;
  Name: string;
begin
  Info := Default(TAylisPointer);
  P := nil;
  if Event <> nil then
    P := Event.Find('pointer');
  Result := P is TJSONObject;
  if not Result then
    Exit;
  with TJSONObject(P) do
  begin
    Info.X := Get('x', 0.0);
    Info.Y := Get('y', 0.0);
    Info.FormX := Get('form_x', 0.0);
    Info.FormY := Get('form_y', 0.0);
    Info.Button := Get('button', '');
    Info.Kind := Get('kind', '');
    Info.Clicks := Get('clicks', 0);
    Modifiers := Find('modifiers', jtArray) as TJSONArray;
  end;
  if Modifiers <> nil then
    for I := 0 to Modifiers.Count - 1 do
    begin
      Name := Modifiers.Strings[I];
      if Name = 'ctrl' then Info.Ctrl := True
      else if Name = 'shift' then Info.Shift := True
      else if Name = 'alt' then Info.Alt := True
      else if Name = 'meta' then Info.Meta := True;
    end;
end;

{ ---------------------------------------------------------------------------
  TAylisDelta }

constructor TAylisDelta.Create(Source: TJSONData);
var
  Value, Parsed, Item: TJSONData;
  List: TJSONArray;
  Change: TJSONObject;
  I: Integer;
begin
  inherited Create;
  FChanges := TJSONArray.Create;
  FResults := TJSONArray.Create;
  Parsed := nil;
  Value := Source;
  if (Value is TJSONObject) and (TJSONObject(Value).Find('args') <> nil) then
    Value := TJSONObject(Value).Find('args');
  if Value is TJSONString then
  begin
    Parsed := GetJSON(Value.AsString);
    Value := Parsed;
  end;
  try
    List := nil;
    if Value is TJSONObject then
    begin
      FDataSet := TJSONObject(Value).Get('data_set', '');
      if TJSONObject(Value).Find('changes') is TJSONArray then
        List := TJSONArray(TJSONObject(Value).Find('changes'));
    end
    else if Value is TJSONArray then
      List := TJSONArray(Value);
    if List <> nil then
      for I := 0 to List.Count - 1 do
      begin
        Item := List[I];
        if not (Item is TJSONObject) then
          Continue;
        Change := TJSONObject(Item.Clone);
        if not (Change.Find('key') is TJSONObject) then
          Change.Add('key', TJSONObject.Create);
        if not (Change.Find('new') is TJSONObject) then
          Change.Add('new', TJSONObject.Create);
        FChanges.Add(Change);
      end;
  finally
    Parsed.Free;
  end;
end;

constructor TAylisDelta.Create(const JSON: string);
var
  Data: TJSONData;
begin
  Data := GetJSON(JSON);
  try
    Create(Data);
  finally
    Data.Free;
  end;
end;

destructor TAylisDelta.Destroy;
begin
  FChanges.Free;
  FResults.Free;
  inherited Destroy;
end;

function TAylisDelta.GetCount: Integer;
begin
  Result := FChanges.Count;
end;

function TAylisDelta.GetChange(Index: Integer): TJSONObject;
begin
  Result := FChanges.Objects[Index];
end;

function TAylisDelta.Filter(const Op, ADataSet: string): TAylisChanges;
var
  I, N: Integer;
  C: TJSONObject;
begin
  Result := nil;
  N := 0;
  for I := 0 to FChanges.Count - 1 do
  begin
    C := FChanges.Objects[I];
    if ((Op = '') or (C.Get('op', '') = Op)) and ((ADataSet = '') or (C.Get('data_set', '') = ADataSet)) then
    begin
      SetLength(Result, N + 1);
      Result[N] := C;
      Inc(N);
    end;
  end;
end;

function TAylisDelta.Inserted(const ADataSet: string): TAylisChanges;
begin
  Result := Filter('insert', ADataSet);
end;

function TAylisDelta.Updated(const ADataSet: string): TAylisChanges;
begin
  Result := Filter('update', ADataSet);
end;

function TAylisDelta.Deleted(const ADataSet: string): TAylisChanges;
begin
  Result := Filter('delete', ADataSet);
end;

function TAylisDelta.OfDataSet(const ADataSet: string): TAylisChanges;
begin
  Result := Filter('', ADataSet);
end;

procedure TAylisDelta.Accept(Change: TJSONObject; Values: TJSONObject);
var
  Ref: Int64;
  I, J: Integer;
  Other, Link, Fields, Part: TJSONObject;
  Detail, Master, PartName: string;
begin
  Ref := Change.Get('ref', Int64(0));
  if Values = nil then
    Values := TJSONObject.Create;
  for I := 0 to FChanges.Count - 1 do
  begin
    Other := FChanges.Objects[I];
    if not (Other.Find('master') is TJSONObject) then
      Continue;
    Link := TJSONObject(Other.Find('master'));
    if Link.Get('ref', Int64(-1)) <> Ref then
      Continue;
    if not (Link.Find('fields') is TJSONObject) then
      Continue;
    Fields := TJSONObject(Link.Find('fields'));
    for J := 0 to Fields.Count - 1 do
    begin
      Detail := Fields.Names[J];
      Master := Fields.Items[J].AsString;
      if Values.Find(Master) = nil then
        Continue;
      for PartName in ['new', 'key'] do
      begin
        Part := TJSONObject(Other.Find(PartName));
        if (Part <> nil) and (Part.Find(Detail) <> nil) then
          Part.Elements[Detail] := Values.Find(Master).Clone;
      end;
    end;
  end;
  if Values.Count = 0 then
  begin
    Values.Free;
    FResults.Add(TJSONObject.Create(['ref', Ref]));
  end
  else
    FResults.Add(TJSONObject.Create(['ref', Ref, 'values', Values]));
end;

procedure TAylisDelta.Reject(Change: TJSONObject; const Message: string);
begin
  FResults.Add(TJSONObject.Create(['ref', Change.Get('ref', Int64(0)), 'error', Message]));
end;

function TAylisDelta.ResultsJSON: string;
begin
  Result := FResults.AsJSON;
end;

function AylisDeltaSelftest: string;
var
  Delta: TAylisDelta;
  Item: TJSONObject;
begin
  Delta := TAylisDelta.Create(AylisSampleDelta);
  try
    Delta.Accept(Delta.Inserted('cdsPedidos')[0], TJSONObject.Create(['id', 501]));
    Item := TJSONObject(Delta.Inserted('cdsItens')[0].Find('new'));
    Result := Format('delta %d %d %d %s %d', [Length(Delta.Inserted), Length(Delta.Updated), Length(Delta.Deleted),
      Item.Find('pedido_id').AsString, Delta.Results.Count]);
  finally
    Delta.Free;
  end;
end;

{ ---------------------------------------------------------------------------
  Forms com instância }

type
  { Uma classe de form registrada: a classe e a variável global da primeira instância. }
  TFormClassBox = class
    FormClass: TAylisFormClass;
    Global: PPointer;
  end;

var
  FormClasses: TStringList;

type
  TTypedEntry = record
    Form: string;
    Dispatch: TAylisTypedDispatch;
  end;

var
  TypedHandlers: array of TTypedEntry;

procedure RegisterTypedHandlers(const Form: string; Dispatch: TAylisTypedDispatch);
begin
  SetLength(TypedHandlers, Length(TypedHandlers) + 1);
  TypedHandlers[High(TypedHandlers)].Form := Form;
  TypedHandlers[High(TypedHandlers)].Dispatch := Dispatch;
end;

{ O handler tipado do form, se há: True se tratou. }
function DispatchTyped(const Form: string; Instance: TAylisForm; const Handler: string; Sender: TAylisComponent; Msg: TJSONObject): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 0 to High(TypedHandlers) do
    if SameText(TypedHandlers[I].Form, Form) and TypedHandlers[I].Dispatch(Instance, Handler, Sender, Msg) then
      Exit(True);
end;

procedure RegisterForm(AClass: TAylisFormClass; const Name: string; Global: PPointer);
var
  Box: TFormClassBox;
begin
  if FormClasses = nil then
  begin
    FormClasses := TStringList.Create;
    FormClasses.OwnsObjects := True;
    FormClasses.CaseSensitive := False;
  end;
  Box := TFormClassBox.Create;
  Box.FormClass := AClass;
  Box.Global := Global;
  FormClasses.AddObject(Name, Box);
end;

function FormClassBox(const Name: string): TFormClassBox;
var
  I: Integer;
begin
  Result := nil;
  if FormClasses = nil then
    Exit;
  I := FormClasses.IndexOf(Name);
  if I >= 0 then
    Result := TFormClassBox(FormClasses.Objects[I]);
end;

constructor TAylisComponent.Create(AAylis: TAylis; AId: Int64; const AName: string);
begin
  inherited Create;
  FAylis := AAylis;
  FId := AId;
  FName := AName;
end;

destructor TAylisComponent.Destroy;
begin
  FRefs.Free;
  inherited Destroy;
end;

function TAylisComponent.ComponentOf(Info: TJSONData): TAylisComponent;
var
  I: Integer;
  RefId: Int64;
begin
  Result := nil;
  if (Info = nil) or (Info.JSONType <> jtObject) then
    Exit;
  RefId := TJSONObject(Info).Get('id', Int64(0));
  if FRefs = nil then
    FRefs := TObjectList.Create(True);
  for I := 0 to FRefs.Count - 1 do
    if TAylisComponent(FRefs[I]).Id = RefId then
      Exit(TAylisComponent(FRefs[I]));
  Result := TAylisComponent.Create(FAylis, RefId, TJSONObject(Info).Get('name', ''));
  FRefs.Add(Result);
end;

function TAylisComponent.GetRef(const Prop: string): TAylisComponent;
begin
  Result := ComponentOf(FAylis.Call('get', TJSONObject.Create(['target', FId, 'prop', Prop, 'ref', True])));
end;

procedure TAylisComponent.SetRef(const Prop: string; Value: TAylisComponent);
begin
  if Value = nil then
    SetProp(Prop, TJSONNull.Create)
  else
    SetProp(Prop, TJSONInt64Number.Create(Value.Id));
end;

function TAylisComponent.GetProp(const Prop: string): TJSONData;
begin
  Result := FAylis.Call('get', TJSONObject.Create(['target', FId, 'prop', Prop]));
end;

procedure TAylisComponent.SetProp(const Prop: string; Value: TJSONData);
begin
  FAylis.Send('set', TJSONObject.Create(['target', FId, 'props', TJSONObject.Create([Prop, Value])]));
end;

function TAylisComponent.Invoke(const Method: string; Args: TJSONArray): TJSONData;
begin
  Result := FAylis.Call('invoke', TJSONObject.Create(['target', FId, 'method', Method, 'args', Args]));
end;

procedure TAylisComponent.SetFocus;
begin
  FAylis.Send('focus', TJSONObject.Create(['target', FId]));
end;

constructor TAylisForm.Create(AAylis: TAylis; AId: Int64; const AName: string);
begin
  inherited Create(AAylis, AId, AName);
  FComponents := TList.Create;
end;

destructor TAylisForm.Destroy;
var
  I: Integer;
begin
  for I := 0 to FComponents.Count - 1 do
    TObject(FComponents[I]).Free;
  FComponents.Free;
  inherited Destroy;
end;

procedure TAylisForm.BindComponents(List: TJSONArray);
begin
end;

function FindIn(List: TJSONArray; const AName: string): TJSONObject;
var
  I: Integer;
begin
  Result := nil;
  for I := 0 to List.Count - 1 do
    if TJSONObject(List[I]).Get('name', '') = AName then
      Exit(TJSONObject(List[I]));
end;

function TAylisForm.Resolve(List: TJSONArray; const AName, AClass: string; AType: TAylisComponentClass): TAylisComponent;
var
  Item: TJSONObject;
begin
  Item := FindIn(List, AName);
  if Item = nil then
    raise EAylis.CreateFmt('o form %s não bate com o código: falta o componente %s (%s)', [Name, AName, AClass]);
  if Item.Get('class', '') <> AClass then
    raise EAylis.CreateFmt('o form %s não bate com o código: %s é %s no form e %s no código', [Name, AName, Item.Get('class', ''), AClass]);
  Result := AType.Create(Aylis, Item.Get('id', Int64(0)), AName);
  FComponents.Add(Result);
end;

function TAylisForm.ResolveOptional(List: TJSONArray; const AName: string; AType: TAylisComponentClass): TAylisComponent;
var
  Item: TJSONObject;
begin
  Result := nil;
  Item := FindIn(List, AName);
  if Item = nil then
    Exit;
  Result := AType.Create(Aylis, Item.Get('id', Int64(0)), AName);
  FComponents.Add(Result);
end;

function TAylisForm.ComponentById(AId: Int64): TAylisComponent;
var
  I: Integer;
begin
  if AId = Id then
    Exit(Self);
  for I := 0 to FComponents.Count - 1 do
    if TAylisComponent(FComponents[I]).Id = AId then
      Exit(TAylisComponent(FComponents[I]));
  Result := nil;
end;

procedure TAylisForm.Show;
begin
  Aylis.Send('show', TJSONObject.Create(['target', Id]));
end;

procedure TAylisForm.Close;
begin
  Aylis.Send('close', TJSONObject.Create(['target', Id]));
end;

{ A instância do form da tela (cria e monta na primeira vez); nil se a classe dele não foi
  registrada. Um form que não bate com o código levanta EAylis. }
function TAylis.FormInstance(const Form: string; FormId: Int64): TAylisForm;
var
  I: Integer;
  Box: TFormClassBox;
  List: TJSONData;
begin
  for I := 0 to FForms.Count - 1 do
    if TAylisForm(FForms[I]).Id = FormId then
      Exit(TAylisForm(FForms[I]));
  Result := nil;
  Box := FormClassBox(Form);
  if (Box = nil) or (FormId < 0) then
    Exit;
  Result := Box.FormClass.Create(Self, FormId, Form);
  try
    List := Call('components', TJSONObject.Create(['target', FormId]));
    Result.BindComponents(TJSONArray(List));
  except
    Result.Free;
    raise;
  end;
  FForms.Add(Result);
  if (Box.Global <> nil) and (Box.Global^ = nil) then
    Box.Global^ := Result;
end;

{ O evento vai para o método published da instância do form, se a classe dele está
  registrada. Devolve se tratou. }
function TAylis.DispatchToForm(Msg: TJSONObject): Boolean;
var
  Form, Handler: string;
  Instance: TAylisForm;
  Method: TMethod;
  Sender: TAylisComponent;
  SenderData: TJSONObject;
begin
  Form := Msg.Get('form', '');
  Instance := FormInstance(Form, Msg.Get('form_id', Int64(-1)));
  if Instance = nil then
    Exit(False);
  Result := True;
  Handler := Msg.Get('handler', '');
  Sender := nil;
  SenderData := TJSONObject(Msg.Find('sender'));
  if SenderData <> nil then
    Sender := Instance.ComponentById(SenderData.Get('id', Int64(-1)));
  if Sender = nil then
    Sender := Instance;
  { O handler tipado (quem disparou e o valor no tipo), se o form tem. }
  if DispatchTyped(Form, Instance, Handler, Sender, Msg) then
    Exit;
  Method.Code := Instance.MethodAddress(Handler);
  if Method.Code = nil then
  begin
    AylisLog('o form ' + Form + ' não tem o handler ' + Handler + ' (um método published de ' + Instance.ClassName + ')');
    Exit;
  end;
  Method.Data := Instance;
  CallFormMethod(Method, Sender, Msg);
end;

{ Chama o método do form com a assinatura do evento: os que perguntam com var
  (o que o handler mudar vira a resposta); os outros com (Sender, Event). }
procedure TAylis.CallFormMethod(Method: TMethod; Sender: TAylisComponent; Msg: TJSONObject);
var
  Kind, Key, Original, Data, Caption: string;
  CanClose, Accept, Cancel, Handled: Boolean;
  Args: TJSONData;
begin
  Kind := Msg.Get('event', '');
  Args := Msg.Find('args');
  if (Kind = 'on_intercept') and (Args is TJSONObject) then
  begin
    Cancel := False;
    TAylisInterceptEvent(Method)(Sender, TJSONObject(Args), Cancel);
    if Cancel then
      Reply('cancel', True);
  end
  else if Kind = 'on_close_query' then
  begin
    CanClose := True;
    TAylisCloseQueryEvent(Method)(Sender, CanClose);
    if not CanClose then
      Reply('can_close', False);
  end
  else if Kind = 'on_back' then
  begin
    Handled := False;
    TAylisBackEvent(Method)(Sender, Handled);
    if Handled then
      Reply('handled', True);
  end
  else if Kind = 'on_key_down' then
  begin
    Key := '';
    if Args is TJSONObject then
      Key := TJSONObject(Args).Get('key', '');
    Original := Key;
    TAylisKeyEvent(Method)(Sender, Key, Msg);
    if Key <> Original then
      Reply('key', Key);
  end
  else if Kind = 'on_key_press' then
  begin
    Key := '';
    if (Args <> nil) and (Args.JSONType = jtString) then
      Key := Args.AsString;
    Original := Key;
    TAylisKeyPressEvent(Method)(Sender, Key);
    if Key <> Original then
      Reply('key', Key);
  end
  else if Kind = 'on_drag_start' then
  begin
    Data := '';
    Caption := '';
    TAylisDragStartEvent(Method)(Sender, Data, Caption);
    { Sem dados, vale o drag_data do componente (para cancelar, raise). }
    if Data <> '' then
    begin
      Reply('data', Data);
      Reply('label', Caption);
    end;
  end
  else if Kind = 'on_drag_over' then
  begin
    Data := '';
    if (Args <> nil) and (Args.JSONType = jtString) then
      Data := Args.AsString;
    Accept := True;
    TAylisDragOverEvent(Method)(Sender, Data, Accept);
    if not Accept then
      Reply('accept', False);
  end
  else
    TAylisFormEvent(Method)(Sender, Msg);
end;

procedure TAylis.Reply(const Name: string; Value: Boolean);
begin
  if FReply = nil then
    Exit;
  FReply.Delete(Name);
  FReply.Add(Name, Value);
end;

procedure TAylis.Reply(const Name, Value: string);
begin
  if FReply = nil then
    Exit;
  FReply.Delete(Name);
  FReply.Add(Name, Value);
end;

function TAylis.FieldText(const DataSet, Field: string): string;
var
  Got: TJSONData;
begin
  Got := Call('data', TJSONObject.Create(['target', DataSet, 'op', 'value', 'field', Field]));
  if (Got = nil) or (Got.JSONType = jtNull) then
    Result := '0'
  else
    Result := Got.AsString;
end;

function TAylis.FieldAsCurrency(const DataSet, Field: string): Currency;
var
  Fmt: TFormatSettings;
begin
  Fmt := DefaultFormatSettings;
  Fmt.DecimalSeparator := '.';
  Fmt.ThousandSeparator := #0;
  Result := StrToCurr(FieldText(DataSet, Field), Fmt);
end;

function TAylis.FieldAsBCD(const DataSet, Field: string): TBCD;
var
  Fmt: TFormatSettings;
begin
  Fmt := DefaultFormatSettings;
  Fmt.DecimalSeparator := '.';
  Fmt.ThousandSeparator := #0;
  Result := StrToBCD(FieldText(DataSet, Field), Fmt);
end;

{ O texto que um Call devolve (o tr e o tr_plural); vazio se não veio nada. }
function CallText(Got: TJSONData): string;
begin
  if (Got <> nil) and (Got.JSONType = jtString) then
    Result := Got.AsString
  else if (Got <> nil) and (Got.JSONType <> jtNull) then
    Result := Got.AsJSON
  else
    Result := '';
end;

function TAylis.Tr(const Text: string): string;
begin
  Result := CallText(Call('tr', TJSONObject.Create(['text', Text])));
end;

function TAylis.Tr(const Text: string; const Values: array of const): string;
var
  Fields: TJSONObject;
begin
  Fields := TJSONObject.Create(['text', Text]);
  if Length(Values) > 0 then
    Fields.Add('values', TJSONArray.Create(Values));
  Result := CallText(Call('tr', Fields));
end;

function TAylis.TrPlural(Count: Double; const One, Other: string): string;
begin
  Result := TrPlural(Count, One, Other, []);
end;

function TAylis.TrPlural(Count: Double; const One, Other: string; const Values: array of const): string;
var
  Fields: TJSONObject;
begin
  Fields := TJSONObject.Create(['one', One, 'other', Other]);
  Fields.Add('count', Count);
  if Length(Values) > 0 then
    Fields.Add('values', TJSONArray.Create(Values));
  Result := CallText(Call('tr_plural', Fields));
end;

procedure TAylis.SetLanguage(const Language: string);
begin
  Send('set_language', TJSONObject.Create(['language', Language]));
end;

procedure TAylis.PutResource(const Path: string; const Data: RawByteString);
begin
  Send('put_resource', TJSONObject.Create(['path', Path, 'base64', EncodeStringBase64(Data)]));
end;

procedure TAylis.RemoveResource(const Path: string);
begin
  Send('remove_resource', TJSONObject.Create(['path', Path]));
end;

function TAylis.WaitFor(const Cmd: string; Fields: TJSONObject): string;
var
  Got: TJSONData;
begin
  Got := WaitForData(Cmd, Fields);
  if (Got <> nil) and (Got.JSONType = jtString) then
    Result := Got.AsString
  else
    Result := '';
end;

function TAylis.WaitForData(const Cmd: string; Fields: TJSONObject): TJSONData;
var
  I: Integer;
begin
  Fields.Add('wait', True);
  Inc(FWaiting);
  try
    { O que chegou antes (enquanto outro Call esperava) roda já, sem esperar o diálogo
      fechar. }
    for I := 1 to FQueued.Count do
      HandleNested(TJSONObject(FQueued.Pop));
    Result := Call(Cmd, Fields);
  finally
    Dec(FWaiting);
  end;
end;

procedure TAylis.DialogIcon(Fields: TJSONObject; const Icon, IconColor: string);
begin
  if Icon <> '' then
    Fields.Add('icon', Icon);
  if IconColor <> '' then
    Fields.Add('icon_color', IconColor);
end;

function TAylis.MessageDlg(const Text: string; const Kind: string; const Buttons: array of string): string;
begin
  Result := MessageDlg(Text, Kind, Buttons, '', '');
end;

function TAylis.MessageDlg(const Text: string; const Kind: string; const Buttons: array of string;
  const Icon: string; const IconColor: string): string;
var
  List: TJSONArray;
  Fields: TJSONObject;
  I: Integer;
begin
  List := TJSONArray.Create;
  for I := 0 to High(Buttons) do
    List.Add(Buttons[I]);
  if List.Count = 0 then
    List.Add('ok');
  Fields := TJSONObject.Create(['text', Text, 'kind', Kind, 'buttons', List]);
  DialogIcon(Fields, Icon, IconColor);
  Result := WaitFor('message_dlg', Fields);
end;

function TAylis.Prompt(const Title, LabelText: string; var Value: string; Required: Boolean;
  const Icon: string; const IconColor: string): Boolean;
var
  Fields: TJSONObject;
  Got: TJSONData;
begin
  Fields := TJSONObject.Create(['title', Title, 'label', LabelText, 'value', Value]);
  if Required then
    Fields.Add('required', True);
  DialogIcon(Fields, Icon, IconColor);
  Got := WaitForData('prompt', Fields);
  Result := (Got <> nil) and (Got.JSONType = jtString);
  if Result then
    Value := Got.AsString;
end;

function TAylis.ShowModal(Form: TAylisForm; Container: TAylisComponent): string;
var
  Fields: TJSONObject;
begin
  Fields := TJSONObject.Create(['target', Form.Id]);
  if Container <> nil then
    Fields.Add('container', Container.Id);
  Result := WaitFor('show_modal', Fields);
end;

function TAylis.CreateForm(const Form: string; Another: Boolean): TAylisForm;
var
  Created: TJSONData;
begin
  Created := Call('create_form', TJSONObject.Create(['name', Form, 'new', Another]));
  Result := FormInstance(Form, TJSONObject(Created).Get('id', Int64(-1)));
end;

function TAylis.CreateForm(FormClass: TAylisFormClass; Another: Boolean): TAylisForm;
var
  I: Integer;
begin
  if FormClasses <> nil then
    for I := 0 to FormClasses.Count - 1 do
      if TFormClassBox(FormClasses.Objects[I]).FormClass = FormClass then
        Exit(CreateForm(FormClasses[I], Another));
  raise EAylis.Create('a classe ' + FormClass.ClassName + ' não foi registrada (RegisterForm)');
end;

constructor TAylis.Create;
begin
  inherited Create;
  // Tudo em UTF-8 (o JSON do protocolo), sem conversão para a página de código.
  DefaultSystemCodePage := CP_UTF8;
  SetTextCodePage(Input, CP_UTF8);
  SetTextCodePage(Output, CP_UTF8);
  SetTextCodePage(StdErr, CP_UTF8);
  SetTextLineEnding(Output, #10);
  FHandlers := TStringList.Create;
  FHandlers.OwnsObjects := True;
  FHandlers.Sorted := True;
  FQueued := TObjectQueue.Create;
  FAnswers := TObjectList.Create(True);
  FFreed := TList.Create;
  FWriteLock := TCriticalSection.Create;
  FPostLock := TCriticalSection.Create;
  FPosted := TList.Create;
  FForms := TList.Create;
end;

destructor TAylis.Destroy;
var
  I: Integer;
begin
  CloseApi;
  while FQueued.Count > 0 do
    FQueued.Pop.Free;
  FQueued.Free;
  FAnswers.Free;
  FFreed.Free;
  for I := 0 to FPosted.Count - 1 do
    TObject(FPosted[I]).Free;
  FPosted.Free;
  FPostLock.Free;
  FWriteLock.Free;
  for I := 0 to FForms.Count - 1 do
    TObject(FForms[I]).Free;
  FForms.Free;
  FHandlers.Free;
  FLastResult.Free;
  inherited Destroy;
end;

procedure TAylis.WriteMessage(Msg: TJSONObject);
var
  Line: string;
begin
  try
    Line := Msg.AsJSON;
  finally
    Msg.Free;
  end;
  // Uma linha inteira por vez: um Send de outra thread não se mistura com o desta.
  FWriteLock.Enter;
  try
    // O Output é de cada thread no Free Pascal: o de uma TThread nova também em UTF-8.
    if not OutputReady then
    begin
      SetTextCodePage(Output, CP_UTF8);
      OutputReady := True;
    end;
    Write(Output, Line, #10);
    Flush(Output);
  finally
    FWriteLock.Leave;
  end;
end;

procedure TAylis.PostTo(Owner: TAylisForm; Job: TAylisProc);
var
  Box: TProcBox;
begin
  Box := TProcBox.Create;
  Box.Job := Job;
  Box.Owner := Owner.Id;
  FPostLock.Enter;
  try
    FPosted.Add(Box);
  finally
    FPostLock.Leave;
  end;
  Send('wake');
end;

procedure TAylis.Post(Job: TAylisProc);
var
  Box: TProcBox;
begin
  Box := TProcBox.Create;
  Box.Job := Job;
  FPostLock.Enter;
  try
    FPosted.Add(Box);
  finally
    FPostLock.Leave;
  end;
  // O Loop está parado lendo a entrada: a tela devolve {"event": "__post"} e ele acorda.
  Send('wake');
end;

procedure TAylis.RunPosted;
var
  Box: TProcBox;
begin
  repeat
    FPostLock.Enter;
    try
      if FPosted.Count = 0 then
        Exit;
      Box := TProcBox(FPosted[0]);
      FPosted.Delete(0);
    finally
      FPostLock.Leave;
    end;
    try
      try
        { O dono saiu: o trabalho é descartado. }
        if (Box.Owner = 0) or (FFreed.IndexOf(Pointer(PtrInt(Box.Owner))) < 0) then
          Box.Job();
      except
        on E: Exception do
          AylisLog('erro no post: ' + E.Message);
      end;
    finally
      Box.Free;
    end;
  until False;
end;

{ A próxima mensagem da entrada (nil: acabou). }
function ReadLineOf(var F: Text): TJSONObject;
var
  Line: string;
  Data: TJSONData;
begin
  Result := nil;
  while not EOF(F) do
  begin
    ReadLn(F, Line);
    if Trim(Line) = '' then
      Continue;
    Data := GetJSON(Line);
    if Data is TJSONObject then
      Exit(TJSONObject(Data));
    Data.Free;
  end;
end;

{ ----- As rotas de uma API (ApiServer) ----- }

type
  TApiKind = (akRoute, akSocket, akMessage, akAuth, akTask, akTable);

  TApiHandler = class
    Kind: TApiKind;
    Func: Pointer;
  end;

  { Os pedidos da API: cada um numa thread, sem passar pela fila dos eventos. Não é liberado: uma
    função ainda pode estar rodando quando o programa sai. }
  TApiCalls = class
  public
    Owner: TAylis;
    Lock, Writing: TCriticalSection;
    Contexts: TFPList;
    Handlers: TStringList;
    Closed: Boolean;
    { As outras mensagens da tela, para o Loop. }
    Inbox: TObjectQueue;
    Ended: Boolean;
    Signal: TEventObject;
    constructor Create(AOwner: TAylis);
    procedure Write(Msg: TJSONObject);
    { True: a mensagem era da API (e já não é de quem chamou). }
    function Receive(Msg: TJSONObject): Boolean;
    procedure Run(Ctx: TApiContext; Msg: TJSONObject);
    procedure Close;
    function Next: TJSONObject;
  end;

  { A thread que lê a entrada: entrega os pedidos e deixa o resto para o Loop, para um evento
    demorado não segurar a API. }
  TApiReader = class(TThread)
  private
    FCalls: TApiCalls;
    FInput: ^Text;
  protected
    procedure Execute; override;
  public
    constructor Create(ACalls: TApiCalls; var AInput: Text);
  end;

  TApiThread = class(TThread)
  private
    FCalls: TApiCalls;
    FCtx: TApiContext;
    FMsg: TJSONObject;
  protected
    procedure Execute; override;
  public
    constructor Create(ACalls: TApiCalls; ACtx: TApiContext; AMsg: TJSONObject);
  end;

threadvar
  { O pedido que esta thread atende. }
  ApiCurrent: TApiContext;

procedure ApiKeep(Item: TObject);
begin
  if ApiCurrent <> nil then
    ApiCurrent.Keep(Item);
end;

function ApiObject(Value: TJSONObject; const Name: string): TJSONObject;
begin
  Result := nil;
  if (Value <> nil) and (Value.Find(Name) is TJSONObject) then
    Result := TJSONObject(Value.Find(Name));
end;

function ApiClone(Value: TJSONObject; const Name: string): TJSONObject;
begin
  Result := ApiObject(Value, Name);
  if Result = nil then
    Result := TJSONObject.Create
  else
    Result := TJSONObject(Result.Clone);
end;

function ApiString(Value: TJSONObject; const Name: string): string;
var
  Found: TJSONData;
begin
  Result := '';
  if Value = nil then
    Exit;
  Found := Value.Find(Name);
  if (Found <> nil) and not Found.IsNull then
    Result := Found.AsString;
end;

function ApiJson(const Value: Variant): TJSONData;
begin
  case VarType(Value) and varTypeMask of
    varEmpty, varNull: Result := TJSONNull.Create;
    varBoolean: Result := TJSONBoolean.Create(Value);
    varSmallint, varInteger, varShortInt, varByte, varWord, varLongWord, varInt64, varQWord: Result := TJSONInt64Number.Create(Value);
    varSingle, varDouble, varCurrency: Result := TJSONFloatNumber.Create(Value);
    varDate: Result := TJSONString.Create(FormatDateTime('yyyy-mm-dd', Value));
  else
    Result := TJSONString.Create(string(Value));
  end;
end;

constructor EApiError.Create(AStatus: Integer; const AMessage: string; const ADetail: string);
begin
  inherited Create(AMessage);
  Status := AStatus;
  Detail := ADetail;
  Fields := TJSONArray.Create;
  RetryAfter := -1;
end;

constructor EApiError.BadRequest(const AMessage: string);
begin
  Create(400, AMessage);
end;

constructor EApiError.Invalid(const Field, AMessage: string);
begin
  Create(400, AMessage);
  Fields.Add(TJSONArray.Create([Field, AMessage]));
end;

constructor EApiError.Unauthorized;
begin
  Create(401, 'Não autorizado');
end;

constructor EApiError.Forbidden;
begin
  Create(403, 'Sem permissão');
end;

constructor EApiError.NotFound(const What: string);
begin
  Create(404, What + ' não encontrado');
end;

constructor EApiError.Conflict(const AMessage: string);
begin
  Create(409, AMessage);
end;

constructor EApiError.NotImplemented;
begin
  Create(501, 'Rota ainda não implementada');
end;

constructor EApiError.FromJson(Value: TJSONObject);
begin
  Create(Value.Get('status', 500), ApiString(Value, 'message'), ApiString(Value, 'detail'));
  if Value.Find('fields') is TJSONArray then
  begin
    Fields.Free;
    Fields := TJSONArray(Value.Find('fields').Clone);
  end;
  if (Value.Find('retry_after') <> nil) and not Value.Find('retry_after').IsNull then
    RetryAfter := Value.Find('retry_after').AsInt64;
end;

destructor EApiError.Destroy;
begin
  Fields.Free;
  inherited Destroy;
end;

function EApiError.ToJson: TJSONObject;
begin
  Result := TJSONObject.Create(['status', Status, 'message', Message, 'fields', Fields.Clone, 'detail', Detail]);
  if RetryAfter >= 0 then
    Result.Add('retry_after', RetryAfter)
  else
    Result.Add('retry_after', TJSONNull.Create);
end;

constructor TApiResponse.Create;
begin
  inherited Create;
  FBody := TJSONObject.Create;
  FHeaders := TJSONObject.Create;
  ApiKeep(Self);
end;

constructor TApiResponse.Json(Value: TJSONData);
begin
  Create;
  if Value = nil then
    Value := TJSONNull.Create;
  FValue := Value;
  // Pode já ser do Ctx (as linhas do banco, os tokens): guardar duas vezes não libera duas.
  ApiKeep(Value);
end;

constructor TApiResponse.Created(Value: TJSONData);
begin
  Json(Value);
  WithStatus(201);
end;

constructor TApiResponse.Text(const AText: string);
begin
  Create;
  FBody.Add('text', AText);
end;

constructor TApiResponse.Bytes(const ContentType: string; const Body: RawByteString);
begin
  Create;
  FBody.Add('base64', EncodeStringBase64(Body));
  FBody.Add('content_type', ContentType);
end;

constructor TApiResponse.SendFile(const Path: string; const ContentType: string);
begin
  Create;
  FBody.Add('file', Path);
  FBody.Add('content_type', ContentType);
end;

constructor TApiResponse.NoContent;
begin
  Create;
end;

destructor TApiResponse.Destroy;
begin
  FBody.Free;
  FHeaders.Free;
  inherited Destroy;
end;

function TApiResponse.WithStatus(Status: Integer): TApiResponse;
begin
  FBody.Integers['status'] := Status;
  Result := Self;
end;

function TApiResponse.WithHeader(const Name, Value: string): TApiResponse;
begin
  FHeaders.Strings[Name] := Value;
  Result := Self;
end;

function TApiResponse.WithDownload(const Name: string): TApiResponse;
begin
  FBody.Strings['download'] := Name;
  Result := Self;
end;

function TApiResponse.ToJson: TJSONObject;
begin
  Result := TJSONObject(FBody.Clone);
  Result.Add('headers', FHeaders.Clone);
  if FValue <> nil then
    Result.Add('json', FValue.Clone);
end;

constructor TApiUser.Create(const AId: string; const APermissions: array of string; AClaims: TJSONObject);
var
  P: string;
begin
  inherited Create;
  Id := AId;
  Permissions := TStringList.Create;
  for P in APermissions do
    Permissions.Add(P);
  Claims := AClaims;
  if Claims = nil then
    Claims := TJSONObject.Create;
  ApiKeep(Self);
end;

constructor TApiUser.FromJson(Value: TJSONObject);
var
  I: Integer;
  List: TJSONData;
begin
  Create(ApiString(Value, 'id'), [], ApiClone(Value, 'claims'));
  List := Value.Find('permissions');
  if List is TJSONArray then
    for I := 0 to List.Count - 1 do
      Permissions.Add(List.Items[I].AsString);
end;

destructor TApiUser.Destroy;
begin
  Permissions.Free;
  Claims.Free;
  inherited Destroy;
end;

function TApiUser.Can(const Permission: string): Boolean;
begin
  Result := Permissions.IndexOf(Permission) >= 0;
end;

function TApiUser.ToJson: TJSONObject;
var
  List: TJSONArray;
  P: string;
begin
  List := TJSONArray.Create;
  for P in Permissions do
    List.Add(P);
  Result := TJSONObject.Create(['id', Id, 'permissions', List, 'claims', Claims.Clone]);
end;

constructor TApiMessage.Create(const AText: string; const AEvent: string; const AId: string);
begin
  inherited Create;
  Data := AText;
  Event := AEvent;
  Id := AId;
  ApiKeep(Self);
end;

constructor TApiMessage.Json(Value: TJSONData; const AEvent: string; const AId: string);
begin
  Create(Value.AsJSON, AEvent, AId);
  Value.Free;
end;

constructor TApiMessage.Bytes(const AData: RawByteString);
begin
  Create('');
  Data := AData;
  Binary := True;
end;

function TApiMessage.Read: TJSONObject;
var
  Value: TJSONData;
begin
  Value := nil;
  try
    Value := GetJSON(Data);
  except
    on E: Exception do
      Value := nil;
  end;
  if Value is TJSONObject then
  begin
    ApiKeep(Value);
    Exit(TJSONObject(Value));
  end;
  Value.Free;
  raise EApiError.BadRequest('A mensagem não está no formato esperado');
end;

function TApiMessage.ToJson: TJSONObject;
begin
  Result := TJSONObject.Create(['event', Event, 'id', Id]);
  if Binary then
    Result.Add('base64', EncodeStringBase64(Data))
  else
    Result.Add('text', string(Data));
end;

function TApiSockets.Ask(Fields: TJSONObject): Integer;
begin
  Fields.Add(FBy, FWho);
  Result := FCtx.Ask('sockets', Fields).AsInteger;
end;

function TApiSockets.Send(Msg: TApiMessage): Integer;
begin
  Result := Ask(TJSONObject.Create(['message', Msg.ToJson]));
end;

function TApiSockets.Send(const Text: string): Integer;
begin
  Result := Send(TApiMessage.Create(Text));
end;

function TApiSockets.Count: Integer;
begin
  Result := Ask(TJSONObject.Create);
end;

procedure TApiSockets.Close;
begin
  FCtx.Ask('sockets', TJSONObject.Create([FBy, FWho, 'close', True]));
end;

constructor TApiSocket.Create(ACtx: TApiContext; Value: TJSONObject);
var
  I: Integer;
  List: TJSONData;
begin
  inherited Create;
  FCtx := ACtx;
  Id := ApiString(Value, 'id');
  Groups := TStringList.Create;
  List := Value.Find('groups');
  if List is TJSONArray then
    for I := 0 to List.Count - 1 do
      Groups.Add(List.Items[I].AsString);
  FCtx.Keep(Self);
end;

destructor TApiSocket.Destroy;
begin
  Groups.Free;
  inherited Destroy;
end;

procedure TApiSocket.Send(Msg: TApiMessage);
begin
  FCtx.Tell('api_tell', 'send', TJSONObject.Create(['message', Msg.ToJson]));
end;

procedure TApiSocket.Send(const Text: string);
begin
  Send(TApiMessage.Create(Text));
end;

procedure TApiSocket.Join(const Group: string);
begin
  FCtx.Tell('api_tell', 'join', TJSONObject.Create(['group', Group]));
end;

procedure TApiSocket.Leave(const Group: string);
begin
  FCtx.Tell('api_tell', 'leave', TJSONObject.Create(['group', Group]));
end;

procedure TApiSocket.Close;
begin
  FCtx.Tell('api_tell', 'close', nil);
end;

function TApiFile.Bytes: RawByteString;
begin
  Result := FCtx.Pieces('file', TJSONObject.Create(['name', FField, 'index', FIndex]));
end;

procedure TApiFile.Save(const Path: string);
begin
  FCtx.Ask('save_file', TJSONObject.Create(['name', FField, 'index', FIndex, 'path', Path]));
end;

function TApiDb.Ask(const Op, SQL: string; Params: TJSONObject): TJSONData;
begin
  if Params = nil then
    Params := TJSONObject.Create;
  Result := FCtx.Ask(Op, TJSONObject.Create(['db', FName, 'sql', SQL, 'params', Params]));
end;

function TApiDb.Query(const SQL: string; Params: TJSONObject): TJSONArray;
var
  Found: TJSONObject;
  Columns, Rows: TJSONArray;
  One: TJSONObject;
  I, J: Integer;
begin
  Found := TJSONObject(Ask('query', SQL, Params));
  Columns := Found.Arrays['columns'];
  Rows := Found.Arrays['rows'];
  Result := TJSONArray.Create;
  FCtx.Keep(Result);
  for I := 0 to Rows.Count - 1 do
  begin
    One := TJSONObject.Create;
    for J := 0 to Columns.Count - 1 do
      One.Add(Columns.Strings[J], Rows.Arrays[I].Items[J].Clone);
    Result.Add(One);
  end;
end;

function TApiDb.First(const SQL: string; Params: TJSONObject): TJSONObject;
var
  Rows: TJSONArray;
begin
  Rows := Query(SQL, Params);
  if Rows.Count = 0 then
    Exit(nil);
  Result := Rows.Objects[0];
end;

function TApiDb.Value(const SQL: string; Params: TJSONObject): TJSONData;
var
  Rows: TJSONArray;
begin
  Rows := TJSONObject(Ask('query', SQL, Params)).Arrays['rows'];
  if Rows.Count = 0 then
    Exit(nil);
  Result := Rows.Arrays[0].Items[0];
end;

function TApiDb.Execute(const SQL: string; Params: TJSONObject): Int64;
begin
  Result := Ask('execute', SQL, Params).AsInt64;
end;

procedure TApiDb.StartTransaction;
begin
  FCtx.Ask('begin', TJSONObject.Create(['db', FName]));
end;

procedure TApiDb.Commit;
begin
  FCtx.Ask('commit');
end;

procedure TApiDb.Rollback;
begin
  FCtx.Ask('rollback');
end;

constructor TApiContext.Create(ACalls: TObject; ANumber: Int64; Value: TJSONObject);
begin
  inherited Create;
  FCalls := ACalls;
  FNumber := ANumber;
  FOwned := TFPList.Create;
  FAnswers := TObjectQueue.Create;
  FLock := TCriticalSection.Create;
  FAsking := TCriticalSection.Create;
  FSignal := TEventObject.Create(nil, False, False, '');
  Method := ApiString(Value, 'method');
  Path := ApiString(Value, 'path');
  Route := ApiString(Value, 'route');
  Query := ApiString(Value, 'query');
  Remote := ApiString(Value, 'remote');
  RequestId := ApiString(Value, 'request_id');
  Headers := ApiClone(Value, 'headers');
  if ApiObject(Value, 'user') <> nil then
  begin
    User := TApiUser.FromJson(ApiObject(Value, 'user'));
    Keep(User);
  end;
end;

destructor TApiContext.Destroy;
var
  I: Integer;
begin
  for I := FOwned.Count - 1 downto 0 do
    TObject(FOwned[I]).Free;
  FOwned.Free;
  while FAnswers.Count > 0 do
    FAnswers.Pop.Free;
  FAnswers.Free;
  FSignal.Free;
  FAsking.Free;
  FLock.Free;
  Headers.Free;
  inherited Destroy;
end;

procedure TApiContext.Keep(Item: TObject);
begin
  if FOwned.IndexOf(Item) < 0 then
    FOwned.Add(Item);
end;

function TApiContext.Header(const Name: string): string;
begin
  Result := ApiString(Headers, LowerCase(Name));
end;

procedure TApiContext.Tell(const Cmd, Op: string; Fields: TJSONObject);
begin
  if Fields = nil then
    Fields := TJSONObject.Create;
  Fields.Add('cmd', Cmd);
  Fields.Add('api', FNumber);
  Fields.Add('op', Op);
  TApiCalls(FCalls).Write(Fields);
end;

procedure TApiContext.Answer(Msg: TJSONObject);
begin
  FLock.Enter;
  FAnswers.Push(Msg);
  FLock.Leave;
  FSignal.SetEvent;
end;

function TApiContext.Ask(const Op: string; Fields: TJSONObject): TJSONData;
var
  Msg: TJSONObject;
begin
  FAsking.Enter;
  try
    Tell('api_ask', Op, Fields);
    repeat
      FLock.Enter;
      Msg := TJSONObject(FAnswers.Pop);
      FLock.Leave;
      if Msg = nil then
        FSignal.WaitFor(INFINITE);
    until Msg <> nil;
  finally
    FAsking.Leave;
  end;
  try
    if ApiObject(Msg, 'error') <> nil then
      raise EApiError.FromJson(ApiObject(Msg, 'error'));
    if Msg.Find('result') = nil then
      Result := TJSONNull.Create
    else
      Result := Msg.Extract('result');
  finally
    Msg.Free;
  end;
  Keep(Result);
end;

function TApiContext.Pieces(const Op: string; Fields: TJSONObject): RawByteString;
var
  Piece: TJSONObject;
  Part: RawByteString;
  Offset: Int64;
begin
  Result := '';
  Offset := 0;
  try
    repeat
      Fields.Int64s['offset'] := Offset;
      Piece := TJSONObject(Ask(Op, TJSONObject(Fields.Clone)));
      Part := DecodeStringBase64(ApiString(Piece, 'base64'));
      Result := Result + Part;
      Inc(Offset, Length(Part));
    until not Piece.Get('more', False);
  finally
    Fields.Free;
  end;
end;

function TApiContext.Body: RawByteString;
begin
  Result := Pieces('body', TJSONObject.Create);
end;

function TApiContext.Read: RawByteString;
begin
  Result := DecodeStringBase64(ApiString(TJSONObject(Ask('read')), 'base64'));
end;

function TApiContext.SaveBody(const FileName: string): Int64;
begin
  Result := Ask('save_body', TJSONObject.Create(['path', FileName])).AsInt64;
end;

function TApiContext.Db(const Name: string): TApiDb;
begin
  Result := TApiDb.Create;
  Result.FCtx := Self;
  Result.FName := Name;
  Keep(Result);
end;

function TApiContext.IssueToken(AUser: TApiUser): string;
begin
  Result := Ask('issue_token', TJSONObject.Create(['user', AUser.ToJson])).AsString;
end;

function TApiContext.OpenSession(AUser: TApiUser): TJSONData;
begin
  Result := Ask('open_session', TJSONObject.Create(['user', AUser.ToJson]));
end;

function TApiContext.RenewSession(const Token: string; Check: TApiCheck): TJSONData;
var
  Found: TApiUser;
  Reply: TJSONObject;
begin
  Found := TApiUser.FromJson(ApiObject(TJSONObject(Ask('renew_session', TJSONObject.Create(['token', Token]))), 'check'));
  try
    Reply := TJSONObject.Create(['user', Check(Found, Self).ToJson]);
  except
    on E: EApiError do
      Reply := TJSONObject.Create(['error', E.ToJson]);
  end;
  Result := Ask('checked', Reply);
end;

procedure TApiContext.CloseSession;
begin
  Ask('close_session');
end;

procedure TApiContext.Lock(const Name: string);
begin
  Ask('lock', TJSONObject.Create(['name', Name]));
end;

procedure TApiContext.ClearCache(const Name: string);
begin
  Ask('clear_cache', TJSONObject.Create(['name', Name]));
end;

function TApiContext.SocketsOf(const By, Who: string): TApiSockets;
begin
  Result := TApiSockets.Create;
  Result.FCtx := Self;
  Result.FBy := By;
  Result.FWho := Who;
  Keep(Result);
end;

function TApiContext.Sockets(const Group: string): TApiSockets;
begin
  Result := SocketsOf('group', Group);
end;

function TApiContext.UserSockets(const UserId: string): TApiSockets;
begin
  Result := SocketsOf('user', UserId);
end;

function TApiContext.HashPassword(const Password: string): string;
begin
  Result := Ask('hash_password', TJSONObject.Create(['password', Password])).AsString;
end;

function TApiContext.VerifyPassword(const Password, Stored: string): Boolean;
var
  Fields: TJSONObject;
begin
  Fields := TJSONObject.Create(['password', Password]);
  if Stored = '' then
    Fields.Add('hash', TJSONNull.Create)
  else
    Fields.Add('hash', Stored);
  Result := Ask('verify_password', Fields).AsBoolean;
end;

constructor TApiChange.Create(Value: TJSONObject);
begin
  inherited Create;
  Table := ApiString(Value, 'table');
  Kind := ApiString(Value, 'kind');
  Key := ApiClone(Value, 'key');
  Before := ApiClone(Value, 'old');
  After := ApiClone(Value, 'new');
end;

destructor TApiChange.Destroy;
begin
  Key.Free;
  Before.Free;
  After.Free;
  inherited Destroy;
end;

function TApiChange.Value(const Column: string): TJSONData;
begin
  Result := After.Find(Column);
  if Result = nil then
    Result := Before.Find(Column);
end;

constructor TApiValues.Create(ACtx: TApiContext; AValues: TJSONObject);
begin
  inherited Create;
  FCtx := ACtx;
  Values := AValues;
end;

function TApiValues.Has(const Name: string): Boolean;
begin
  Result := (Values.Find(Name) <> nil) and not Values.Find(Name).IsNull;
end;

function TApiValues.AsText(const Name: string): string;
begin
  Result := ApiString(Values, Name);
end;

function TApiValues.AsInteger(const Name: string): Int64;
begin
  if Has(Name) then
    Result := Values.Find(Name).AsInt64
  else
    Result := 0;
end;

function TApiValues.AsNumber(const Name: string): Double;
begin
  if Has(Name) then
    Result := Values.Find(Name).AsFloat
  else
    Result := 0;
end;

function TApiValues.AsBoolean(const Name: string): Boolean;
begin
  Result := Has(Name) and Values.Find(Name).AsBoolean;
end;

function TApiValues.AsDate(const Name: string): TDateTime;
var
  S: string;
begin
  S := AsText(Name);
  if S = '' then
    Exit(0);
  Result := EncodeDate(StrToInt(Copy(S, 1, 4)), StrToInt(Copy(S, 6, 2)), StrToInt(Copy(S, 9, 2)));
end;

function TApiValues.AsList(const Name: string): TJSONArray;
begin
  Result := nil;
  if Values.Find(Name) is TJSONArray then
    Result := TJSONArray(Values.Find(Name));
end;

function TApiValues.AsObject(const Name: string): TJSONObject;
begin
  Result := ApiObject(Values, Name);
end;

function TApiValues.AsFiles(const Name: string): TApiFiles;
var
  List: TJSONArray;
  I: Integer;
  F: TApiFile;
begin
  Result := nil;
  List := AsList(Name);
  if List = nil then
    Exit;
  SetLength(Result, List.Count);
  for I := 0 to List.Count - 1 do
  begin
    F := TApiFile.Create;
    F.FCtx := FCtx;
    F.FField := Name;
    F.FIndex := I;
    F.Name := ApiString(List.Objects[I], 'name');
    F.ContentType := ApiString(List.Objects[I], 'content_type');
    F.Size := List.Objects[I].Get('size', Int64(0));
    FCtx.Keep(F);
    Result[I] := F;
  end;
end;

function TApiValues.AsFile(const Name: string): TApiFile;
var
  Files: TApiFiles;
begin
  Files := AsFiles(Name);
  if Length(Files) = 0 then
    Result := nil
  else
    Result := Files[0];
end;

function TApiValues.Optional(const Name: string): Variant;
begin
  if Has(Name) then
    Result := Values.Find(Name).Value
  else
    Result := Null;
end;

function TApiValues.OptionalDate(const Name: string): Variant;
begin
  if Has(Name) then
    Result := AsDate(Name)
  else
    Result := Null;
end;

function TApiValues.AsFields(const Name: string): TApiValues;
begin
  Result := nil;
  if Values.Find(Name) is TJSONObject then
  begin
    Result := TApiValues.Create(FCtx, TJSONObject(Values.Find(Name)));
    FCtx.Keep(Result);
  end;
end;

function TApiValues.AsFieldsList(const Name: string): TApiValuesList;
var
  List: TJSONArray;
  I: Integer;
begin
  Result := nil;
  List := AsList(Name);
  if List = nil then
    Exit;
  SetLength(Result, List.Count);
  for I := 0 to List.Count - 1 do
  begin
    Result[I] := TApiValues.Create(FCtx, List.Objects[I]);
    FCtx.Keep(Result[I]);
  end;
end;

constructor TApiCalls.Create(AOwner: TAylis);
begin
  inherited Create;
  Owner := AOwner;
  Lock := TCriticalSection.Create;
  Writing := TCriticalSection.Create;
  Contexts := TFPList.Create;
  Handlers := TStringList.Create;
  Handlers.CaseSensitive := True;
  Inbox := TObjectQueue.Create;
  Signal := TEventObject.Create(nil, False, False, '');
end;

procedure TApiCalls.Write(Msg: TJSONObject);
begin
  Writing.Enter;
  try
    if Closed then
      Msg.Free
    else
      Owner.WriteMessage(Msg);
  finally
    Writing.Leave;
  end;
end;

function TApiCalls.Receive(Msg: TJSONObject): Boolean;
var
  Kind: string;
  Number: Int64;
  Ctx: TApiContext;
  I: Integer;
begin
  Kind := Msg.Get('event', '');
  Result := (Kind = 'api') or (Kind = 'api_answer');
  if not Result then
    Exit;
  Number := Msg.Get('api', Int64(0));
  if Kind = 'api' then
  begin
    Ctx := TApiContext.Create(Self, Number, ApiObject(Msg, 'context'));
    Lock.Enter;
    Contexts.Add(Ctx);
    Lock.Leave;
    TApiThread.Create(Self, Ctx, Msg);
    Exit;
  end;
  Lock.Enter;
  try
    for I := 0 to Contexts.Count - 1 do
      if TApiContext(Contexts[I]).FNumber = Number then
      begin
        TApiContext(Contexts[I]).Answer(Msg);
        Exit;
      end;
  finally
    Lock.Leave;
  end;
  Msg.Free;
end;

procedure TApiCalls.Run(Ctx: TApiContext; Msg: TJSONObject);
var
  Reply: TJSONObject;
  Name: string;
  Handler: TApiHandler;
  Values: TApiValues;
  Socket: TApiSocket;
  Change: TApiChange;
  Credentials: TApiCredentials;
  Response: TApiResponse;
  Received: TApiMessage;
  Fields: TJSONObject;
  User: TApiUser;
  I: Integer;
begin
  Reply := nil;
  Name := ApiString(Msg, 'handler');
  try
    Lock.Enter;
    try
      I := Handlers.IndexOf(Name);
      if I < 0 then
        Handler := nil
      else
        Handler := TApiHandler(Handlers.Objects[I]);
    finally
      Lock.Leave;
    end;
    if Handler = nil then
      raise EApiError.Create(501, 'Rota ainda não implementada', 'a função ' + Name + ' não existe no código');
    Values := TApiValues.Create(Ctx, ApiClone(Msg, 'request'));
    Ctx.Keep(Values);
    Ctx.Keep(Values.Values);
    Socket := nil;
    if Handler.Kind in [akSocket, akMessage] then
      Socket := TApiSocket.Create(Ctx, ApiObject(Msg, 'socket'));
    Reply := TJSONObject.Create;
    case Handler.Kind of
      akRoute:
        begin
          Response := TApiRouteFunc(Handler.Func)(Values, Ctx);
          if Response = nil then
            Response := TApiResponse.NoContent;
          FreeAndNil(Reply);
          Reply := Response.ToJson;
        end;
      akSocket: TApiSocketFunc(Handler.Func)(Values, Socket, Ctx);
      akMessage:
        begin
          Fields := ApiObject(Msg, 'message');
          if Fields.Find('text') <> nil then
            Received := TApiMessage.Create(ApiString(Fields, 'text'))
          else
            Received := TApiMessage.Bytes(DecodeStringBase64(ApiString(Fields, 'base64')));
          TApiMessageFunc(Handler.Func)(Values, Received, Socket, Ctx);
        end;
      akAuth:
        begin
          Fields := ApiObject(Msg, 'credentials');
          Credentials := TApiCredentials.Create;
          Ctx.Keep(Credentials);
          Credentials.Kind := ApiString(Fields, 'kind');
          if ApiObject(Fields, 'user') <> nil then
            Credentials.User := TApiUser.FromJson(ApiObject(Fields, 'user'));
          Credentials.Provider := ApiString(Fields, 'provider');
          Credentials.Key := ApiString(Fields, 'key');
          Credentials.Name := ApiString(Fields, 'name');
          Credentials.Password := ApiString(Fields, 'password');
          User := TApiAuthFunc(Handler.Func)(Credentials, Ctx);
          if User = nil then
            raise EApiError.Unauthorized;
          Reply.Add('user', User.ToJson);
        end;
      akTask: TApiTaskFunc(Handler.Func)(Ctx);
      akTable:
        begin
          Change := TApiChange.Create(ApiObject(Msg, 'change'));
          Ctx.Keep(Change);
          TApiTableFunc(Handler.Func)(Change, Ctx);
          Reply.Add('new', Change.After.Clone);
        end;
    end;
  except
    on E: EApiError do
    begin
      Reply.Free;
      Reply := TJSONObject.Create(['error', E.ToJson]);
    end;
    on E: Exception do
    begin
      Reply.Free;
      Reply := TJSONObject.Create(['error', TJSONObject.Create(['status', 500, 'message', '', 'fields', TJSONArray.Create, 'detail', Name + ': ' + E.ClassName + ': ' + E.Message + LineEnding + BackTraceStrFunc(ExceptAddr)])]);
    end;
  end;
  Lock.Enter;
  Contexts.Remove(Ctx);
  Lock.Leave;
  Reply.Add('cmd', 'api_reply');
  Reply.Add('api', Ctx.FNumber);
  Write(Reply);
end;

procedure TApiCalls.Close;
var
  I: Integer;
begin
  Writing.Enter;
  Closed := True;
  Writing.Leave;
  Lock.Enter;
  // Quem espera uma resposta desiste.
  for I := 0 to Contexts.Count - 1 do
    TApiContext(Contexts[I]).Answer(TJSONObject.Create(['error', TJSONObject.Create(['status', 503, 'message', '', 'detail', 'o servidor fechou'])]));
  Lock.Leave;
end;

function TApiCalls.Next: TJSONObject;
var
  Done: Boolean;
begin
  repeat
    Lock.Enter;
    Result := TJSONObject(Inbox.Pop);
    Done := Ended;
    Lock.Leave;
    if (Result <> nil) or Done then
      Exit;
    Signal.WaitFor(INFINITE);
  until False;
end;

constructor TApiReader.Create(ACalls: TApiCalls; var AInput: Text);
begin
  FCalls := ACalls;
  // O Input é de cada thread no Free Pascal: este é o da thread principal, com o que ela já leu.
  FInput := @AInput;
  FreeOnTerminate := True;
  inherited Create(False);
end;

procedure TApiReader.Execute;
var
  Msg: TJSONObject;
begin
  SetTextCodePage(StdErr, CP_UTF8);
  repeat
    try
      Msg := ReadLineOf(FInput^);
      if Msg = nil then
        Break;
      if FCalls.Receive(Msg) then
        Continue;
      FCalls.Lock.Enter;
      FCalls.Inbox.Push(Msg);
      FCalls.Lock.Leave;
      FCalls.Signal.SetEvent;
    except
      on E: Exception do
        AylisLog('erro lendo a tela: ' + E.Message);
    end;
  until False;
  FCalls.Close;
  FCalls.Lock.Enter;
  FCalls.Ended := True;
  FCalls.Lock.Leave;
  FCalls.Signal.SetEvent;
end;

constructor TApiThread.Create(ACalls: TApiCalls; ACtx: TApiContext; AMsg: TJSONObject);
begin
  FCalls := ACalls;
  FCtx := ACtx;
  FMsg := AMsg;
  FreeOnTerminate := True;
  inherited Create(False);
end;

procedure TApiThread.Execute;
begin
  SetTextCodePage(StdErr, CP_UTF8);
  ApiCurrent := FCtx;
  try
    FCalls.Run(FCtx, FMsg);
  except
    on E: Exception do
      AylisLog('erro na API: ' + E.Message);
  end;
  ApiCurrent := nil;
  FMsg.Free;
  FCtx.Free;
end;

procedure TAylis.CloseApi;
begin
  if FApi <> nil then
    TApiCalls(FApi).Close;
end;

procedure TAylis.OnApi(const Name: string; Kind: Integer; Func: Pointer);
var
  Calls: TApiCalls;
  Handler: TApiHandler;
begin
  if FApi = nil then
  begin
    FApi := TApiCalls.Create(Self);
    TApiReader.Create(TApiCalls(FApi), Input);
  end;
  Calls := TApiCalls(FApi);
  Handler := TApiHandler.Create;
  Handler.Kind := TApiKind(Kind);
  Handler.Func := Func;
  Calls.Lock.Enter;
  Calls.Handlers.AddObject(Name, Handler);
  Calls.Lock.Leave;
end;

procedure TAylis.OnApiRoute(const Name: string; Func: TApiRouteFunc);
begin
  OnApi(Name, Ord(akRoute), Pointer(Func));
end;

procedure TAylis.OnApiSocket(const Name: string; Func: TApiSocketFunc);
begin
  OnApi(Name, Ord(akSocket), Pointer(Func));
end;

procedure TAylis.OnApiMessage(const Name: string; Func: TApiMessageFunc);
begin
  OnApi(Name, Ord(akMessage), Pointer(Func));
end;

procedure TAylis.OnApiAuth(const Name: string; Func: TApiAuthFunc);
begin
  OnApi(Name, Ord(akAuth), Pointer(Func));
end;

procedure TAylis.OnApiTask(const Name: string; Func: TApiTaskFunc);
begin
  OnApi(Name, Ord(akTask), Pointer(Func));
end;

procedure TAylis.OnApiTable(const Name: string; Func: TApiTableFunc);
begin
  OnApi(Name, Ord(akTable), Pointer(Func));
end;

procedure TAylis.ApiSend(const Group: string; const Text: string);
begin
  Send('api_send', TJSONObject.Create(['group', Group, 'message', TJSONObject.Create(['text', Text])]));
end;

procedure TAylis.ApiSend(const Group: string; Value: TJSONData; const Event: string);
begin
  Send('api_send', TJSONObject.Create(['group', Group, 'message', TJSONObject.Create(['text', Value.AsJSON, 'event', Event])]));
  Value.Free;
end;

procedure TAylis.ApiSendUser(const UserId: string; const Text: string);
begin
  Send('api_send', TJSONObject.Create(['user', UserId, 'message', TJSONObject.Create(['text', Text])]));
end;

procedure TAylis.ApiClearCache(const Name: string);
begin
  Send('api_clear_cache', TJSONObject.Create(['name', Name]));
end;

function TAylis.ReadMessage: TJSONObject;
begin
  if FApi <> nil then
    Result := TApiCalls(FApi).Next
  else
    Result := ReadLineOf(Input);
end;

function TAylis.MakeMessage(const Cmd: string; Fields: TJSONObject): TJSONObject;
var
  I: Integer;
begin
  Result := TJSONObject.Create(['cmd', Cmd]);
  if Fields <> nil then
  begin
    for I := 0 to Fields.Count - 1 do
      Result.Add(Fields.Names[I], Fields.Items[I].Clone);
    Fields.Free;
  end;
end;

procedure TAylis.Special(Msg: TJSONObject);
begin
end;

procedure TAylis.Greet;
begin
  // A primeira mensagem para a tela: a versão do protocolo (a tela recusa tudo antes).
  if FGreeted then
    Exit;
  FGreeted := True;
  WriteMessage(MakeMessage('hello', TJSONObject.Create(['protocol', AylisProtocol, 'client', 'pascal', 'features', TJSONArray.Create(['done'])])));
end;

procedure TAylis.Send(const Cmd: string; Fields: TJSONObject);
begin
  Greet;
  WriteMessage(MakeMessage(Cmd, Fields));
end;

procedure TAylis.ProfileBegin(const Name: string);
begin
  Send('profile_begin', TJSONObject.Create(['name', Name]));
end;

procedure TAylis.ProfileEnd;
begin
  Send('profile_end');
end;

function TAylis.Call(const Cmd: string; Fields: TJSONObject): TJSONData;
var
  Msg, Got: TJSONObject;
  Id: Integer;
  I: Integer;
  IdData: TJSONData;
begin
  // A resposta chega pela leitura da thread dos handlers: de outra thread, as duas leriam a
  // mesma entrada. A primeira thread que lê é a dona (numa sessão, a thread da tela).
  if FOwner = TThreadID(0) then
    FOwner := GetCurrentThreadId
  else if FOwner <> GetCurrentThreadId then
  begin
    Fields.Free;
    raise EAylis.Create('Call(''' + Cmd + ''') de outra thread: leia na thread dos handlers (Post) ou antes de iniciar a thread');
  end;
  Greet;
  Inc(FNextId);
  Id := FNextId;
  Msg := MakeMessage(Cmd, Fields);
  Msg.Add('id', Id);
  WriteMessage(Msg);
  repeat
    Got := nil;
    for I := 0 to FAnswers.Count - 1 do
      if TJSONObject(FAnswers[I]).Get('id', 0) = Id then
      begin
        Got := TJSONObject(FAnswers.Extract(FAnswers[I]));
        Break;
      end;
    if Got = nil then
      Got := ReadMessage;
    if Got = nil then
      raise EAylis.Create('a tela foi fechada');
    IdData := Got.Find('id');
    if (IdData <> nil) and (IdData.JSONType = jtNumber) and (IdData.AsInteger = Id) then
    begin
      try
        if Got.Find('error') <> nil then
          raise EAylis.Create(Got.Get('error', ''));
        FreeAndNil(FLastResult);
        if Got.Find('result') <> nil then
          FLastResult := Got.Find('result').Clone
        else
          FLastResult := TJSONNull.Create;
        Exit(FLastResult);
      finally
        Got.Free;
      end;
    end;
    if (IdData <> nil) and (IdData.JSONType = jtNumber) then
    begin
      FAnswers.Add(Got);
      Continue;
    end;
    { Um evento-pergunta roda já, mesmo esperando: o Post do próprio backend dispara o
      before_post, e a tela espera a resposta dele antes de responder ao Post. Esperando um
      diálogo (MessageDlg, ShowModal), todos os eventos rodam já (os do modal e os Post). }
    if (Got.Find('event') <> nil) and (FAskDepth < 8) and ((FWaiting > 0) or (Got.Find('ask') <> nil))
      and (Got.Get('event', '') <> 'closed') and ((Got.Get('event', '') <> 'ping') or (FWaiting > 0)) then
    begin
      HandleNested(Got);
      Continue;
    end;
    FQueued.Push(Got);
  until False;
end;

procedure TAylis.OnEvent(const Name: string; Handler: TAylisHandler);
var
  Box: THandlerBox;
  I: Integer;
begin
  Box := THandlerBox.Create;
  Box.Handler := Handler;
  I := FHandlers.IndexOf(Name);
  if I >= 0 then
    FHandlers.Delete(I);
  FHandlers.AddObject(Name, Box);
end;

procedure TAylis.Run(const Form: string);
var
  Fields: TJSONObject;
  Found: TJSONData;
begin
  // Sem form: o principal do projeto (aylis-host --project).
  Fields := TJSONObject.Create;
  if Form = '' then
    Fields.Add('form', TJSONNull.Create)
  else
    Fields.Add('form', Form);
  Call('run', Fields);
  { A instância do form principal já existe antes do primeiro evento (o código pode usar a
    variável global dele). }
  if Form <> '' then
  begin
    Found := Call('find', TJSONObject.Create(['name', Form]));
    if (Found <> nil) and (Found.JSONType = jtNumber) then
      FormInstance(Form, Found.AsInt64);
  end;
  Loop;
end;

procedure TAylis.Loop;
var
  Msg: TJSONObject;
  Kind: string;
begin
  repeat
    if FQueued.Count > 0 then
      Msg := TJSONObject(FQueued.Pop)
    else
      Msg := ReadMessage;
    if Msg = nil then
      Exit;
    try
      Kind := Msg.Get('event', '');
      if Kind = '' then
        Continue;
      if Kind = 'closed' then
        Exit;
      if Kind = '__post' then
      begin
        RunPosted;
        Special(Msg);
        Continue;
      end;
      { Sincronia (roteiros de teste): responde depois de tratar tudo que veio antes. }
      if Kind = '__freed' then
      begin
        FormsFreed(Msg);
        Continue;
      end;
      if Kind = 'ping' then
      begin
        Send('pong');
        Continue;
      end;
      if Kind = 'error' then
      begin
        AylisLog('erro na tela: ' + Msg.Get('message', ''));
        Continue;
      end;
      HandleEvent(Msg);
    finally
      Msg.Free;
    end;
  until False;
end;

{ Roda o handler do evento. Um evento-pergunta (com "ask") recebe a resposta quando o
  handler termina: os campos gravados (Reply, os var) ou, com exceção, a recusa com a
  mensagem (a tela mostra). }
{ Os forms liberados na tela: as instâncias saem (a variável global que apontava para uma
  passa a nil) e os PostTo com eles como dono não rodam mais. }
procedure TAylis.FormsFreed(Msg: TJSONObject);
var
  Ids: TJSONArray;
  I, J, K: Integer;
  Id: Int64;
  Box: TFormClassBox;
begin
  if not (Msg.Find('forms') is TJSONArray) then
    Exit;
  Ids := TJSONArray(Msg.Find('forms'));
  for I := 0 to Ids.Count - 1 do
  begin
    Id := Ids.Items[I].AsInt64;
    FFreed.Add(Pointer(PtrInt(Id)));
    for J := FForms.Count - 1 downto 0 do
      if TAylisForm(FForms[J]).Id = Id then
      begin
        if FormClasses <> nil then
          for K := 0 to FormClasses.Count - 1 do
          begin
            Box := TFormClassBox(FormClasses.Objects[K]);
            if (Box.Global <> nil) and (Box.Global^ = Pointer(FForms[J])) then
              Box.Global^ := nil;
          end;
        TAylisForm(FForms[J]).Free;
        FForms.Delete(J);
      end;
  end;
end;

{ Uma mensagem que roda já, no meio de um Call (um evento-pergunta, ou qualquer uma esperando
  um diálogo): o Post, a sincronia dos roteiros e os eventos. Libera a mensagem. }
procedure TAylis.HandleNested(Got: TJSONObject);
begin
  Inc(FAskDepth);
  try
    if Got.Get('event', '') = '__post' then
    begin
      RunPosted;
      Special(Got);
    end
    else if Got.Get('event', '') = 'ping' then
      { A sincronia dos roteiros: o que veio antes já rodou. }
      Send('pong')
    else if Got.Get('event', '') = '__freed' then
      FormsFreed(Got)
    else if Got.Get('event', '') = 'error' then
      AylisLog('erro na tela: ' + Got.Get('message', ''))
    else if Got.Get('event', '') = 'closed' then
      FQueued.Push(Got.Clone)
    else if Got.Find('event') <> nil then
      HandleEvent(Got);
  finally
    Dec(FAskDepth);
    Got.Free;
  end;
end;

procedure TAylis.HandleEvent(Msg: TJSONObject);
var
  Name, Form: string;
  I: Integer;
  Ask: TJSONData;
  Saved, Answer: TJSONObject;
  Handled: Boolean;
begin
  Name := Msg.Get('handler', '');
  Form := Msg.Get('form', '');
  Ask := Msg.Find('ask');
  Saved := FReply;
  if Ask <> nil then
    FReply := TJSONObject.Create
  else
    FReply := nil;
  try
    try
      { O form com classe registrada: o método da instância dele. }
      Handled := DispatchToForm(Msg);
      if not Handled then
      begin
        I := FHandlers.IndexOf(Form + '.' + Name);
        if I < 0 then
          I := FHandlers.IndexOf(Name);
        if I >= 0 then
          THandlerBox(FHandlers.Objects[I]).Handler(Self, Msg)
        else
          AylisLog('evento sem handler: ' + Name);
      end;
      if Ask <> nil then
      begin
        Answer := TJSONObject.Create(['ask', Ask.AsInt64]);
        Answer.Add('values', FReply);
        FReply := nil;
        Send('answer', Answer);
      end;
    except
      on E: Exception do
      begin
        if Ask <> nil then
          { Recusado: a mensagem vai para a tela (vazia, recusa calado). }
          Send('answer', TJSONObject.Create(['ask', Ask.AsInt64, 'error', E.Message]))
        else
        begin
          AylisLog('erro no handler ' + Name + ': ' + E.Message);
          { A tela mostra o erro ao usuário:
            sem isto, o clique em Salvar falharia sem ninguém saber. }
          Send('exception', TJSONObject.Create(['message', E.Message, 'path', Form, 'handler', Name]));
        end;
      end;
    end;
  finally
    FReply.Free;
    FReply := Saved;
    { O handler terminou: a tela deixa de mostrar o backend ocupado. }
    if Msg.Find('seq') <> nil then
      Send('done', TJSONObject.Create(['seq', Msg.Find('seq').AsInt64]));
  end;
end;

function TAylis.ApiCall(Http: TAylisComponent; const Method, Path: string; Parts: TJSONObject): TJSONObject;
const
  { O maior corpo que o código recebe de uma API: a tela pode estar no navegador de qualquer um, e
    não enche a memória do servidor. }
  ApiReplyMax = 256 * 1024 * 1024;
var
  Got: TJSONData;
  Body, Part: string;
  More: Int64;
begin
  Parts.Add('target', Http.Id);
  Parts.Add('method', Method);
  Parts.Add('path', Path);
  Got := WaitForData('api_call', Parts);
  if not (Got is TJSONObject) then
    raise EAylis.Create('api_call: resposta inesperada');
  Result := TJSONObject(Got);
  if Result.Find('fault') is TJSONObject then
    raise EApiFault.CreateFrom(TJSONObject(Result.Find('fault')));
  { Uma resposta grande vem em pedaços: a ponte não aceita uma mensagem enorme da tela. }
  if Result.Find('more') = nil then
    Exit;
  Body := Result.Strings['body'];
  More := Result.Int64s['more'];
  while More >= 0 do
  begin
    Got := Call('api_part', TJSONObject.Create(['more', More]));
    Part := TJSONObject(Got).Strings['body'];
    Body := Body + Part;
    More := TJSONObject(Got).Get('more', Int64(-1));
    if (Part = '') or (Length(Body) > ApiReplyMax) then
      raise EAylis.Create('a resposta da API é grande demais para o código: grave-a em disco (a função To)');
  end;
  Result.Strings['body'] := Body;
end;

constructor EApiFault.CreateFrom(Fault: TJSONObject);
var
  List: TJSONData;
  I: Integer;
begin
  inherited Create(ApiText(Fault.Find('message')));
  Status := ApiInt(Fault.Find('status'));
  Body := ApiText(Fault.Find('body'));
  List := Fault.Find('fields');
  if List is TJSONArray then
  begin
    SetLength(Fields, List.Count);
    for I := 0 to List.Count - 1 do
    begin
      Fields[I].Field := ApiText(ApiFind(List.Items[I], 'field'));
      Fields[I].Message := ApiText(ApiFind(List.Items[I], 'message'));
    end;
  end;
end;

function EApiFault.IsUnauthorized: Boolean;
begin
  Result := Status = 401;
end;

function EApiFault.IsOffline: Boolean;
begin
  Result := Status = 0;
end;

function TApiReply.Text: string;
begin
  Result := '';
  SetString(Result, PAnsiChar(Body), Length(Body));
end;

function TApiReply.Header(const Name: string): string;
var
  Line: string;
begin
  Result := '';
  for Line in Headers do
    if Pos(LowerCase(Name) + '=', Line) = 1 then
      Exit(Copy(Line, Length(Name) + 2, MaxInt));
end;

procedure TApiBase.Credential(const Header, Value: string);
var
  Fields: TJSONObject;
begin
  Fields := TJSONObject.Create(['target', Http.Id, 'header', Header]);
  if Value <> '' then
    Fields.Add('value', Value);
  Http.Aylis.Call('api_credential', Fields);
end;

procedure TApiBase.PasswordCredential(const User, Password: string);
begin
  Http.Aylis.Call('api_credential', TJSONObject.Create(['target', Http.Id, 'user', User, 'password', Password]));
end;

procedure TApiBase.SignIn(const Token: string);
begin
  Credential('Authorization', 'Bearer ' + Token);
end;

procedure TApiBase.SignOut;
begin
  Credential('Authorization', '');
  if KeyHeader <> '' then
    Credential(KeyHeader, '');
end;

function TApiBase.CallJson(const Method, Path: string; Parts: TJSONObject): TJSONData;
begin
  Result := GetJSON(ApiText(Http.Aylis.ApiCall(Http, Method, Path, Parts).Find('body')));
end;

procedure TApiBase.CallDone(const Method, Path: string; Parts: TJSONObject);
begin
  Http.Aylis.ApiCall(Http, Method, Path, Parts);
end;

function TApiBase.CallRaw(const Method, Path: string; Parts: TJSONObject): TApiReply;
var
  Got: TJSONObject;
  Headers: TJSONData;
  Bytes: string;
  I: Integer;
begin
  Result := Default(TApiReply);
  Parts.Add('bytes', True);
  Got := Http.Aylis.ApiCall(Http, Method, Path, Parts);
  Result.Status := ApiInt(Got.Find('status'));
  Headers := Got.Find('headers');
  if Headers is TJSONObject then
  begin
    SetLength(Result.Headers, Headers.Count);
    for I := 0 to Headers.Count - 1 do
      Result.Headers[I] := TJSONObject(Headers).Names[I] + '=' + ApiText(Headers.Items[I]);
  end;
  Bytes := DecodeStringBase64(ApiText(Got.Find('body')));
  SetLength(Result.Body, Length(Bytes));
  if Bytes <> '' then
    Move(Bytes[1], Result.Body[0], Length(Bytes));
end;

function TApiBase.CallSave(const Method, Path, FileName: string; Parts: TJSONObject): string;
begin
  Parts.Add('save_to', FileName);
  Result := ApiText(Http.Aylis.ApiCall(Http, Method, Path, Parts).Find('file'));
end;

procedure TApiBase.OpenSocket(Socket: TAylisComponent; const Path: string; Parts: TJSONObject);
begin
  Parts.Add('socket', Socket.Id);
  Parts.Add('key_header', KeyHeader);
  Http.Aylis.ApiCall(Http, 'GET', Path, Parts);
end;

procedure TApiBase.OpenEvents(Events: TAylisComponent; const Path: string; Parts: TJSONObject);
begin
  Parts.Add('events', Events.Id);
  Http.Aylis.ApiCall(Http, 'GET', Path, Parts);
end;

function ApiFind(Data: TJSONData; const Name: string): TJSONData;
begin
  Result := nil;
  if Data is TJSONObject then
    Result := TJSONObject(Data).Find(Name);
  if Result is TJSONNull then
    Result := nil;
end;

function ApiText(Data: TJSONData): string;
begin
  if (Data = nil) or (Data is TJSONNull) then
    Result := ''
  else if Data.JSONType in [jtArray, jtObject] then
    Result := Data.AsJSON
  else
    Result := Data.AsString;
end;

function ApiInt(Data: TJSONData): Int64;
begin
  if Data is TJSONNumber then
    Result := Data.AsInt64
  else
    Result := 0;
end;

function ApiFloat(Data: TJSONData): Double;
begin
  if Data is TJSONNumber then
    Result := Data.AsFloat
  else
    Result := 0;
end;

function ApiBool(Data: TJSONData): Boolean;
begin
  Result := (Data is TJSONBoolean) and Data.AsBoolean;
end;

function ApiAny(Data: TJSONData): string;
begin
  if Data = nil then
    Result := ''
  else
    Result := Data.AsJSON;
end;

function ApiValue(Data: TJSONData): Variant;
begin
  if (Data = nil) or (Data.JSONType in [jtNull, jtArray, jtObject]) then
    Result := Null
  else
    Result := Data.Value;
end;

function ApiStrings(Data: TJSONData): TApiStrings;
var
  I: Integer;
begin
  Result := nil;
  if not (Data is TJSONArray) then
    Exit;
  SetLength(Result, Data.Count);
  for I := 0 to Data.Count - 1 do
    Result[I] := ApiText(Data.Items[I]);
end;

function ApiInts(Data: TJSONData): TApiInts;
var
  I: Integer;
begin
  Result := nil;
  if not (Data is TJSONArray) then
    Exit;
  SetLength(Result, Data.Count);
  for I := 0 to Data.Count - 1 do
    Result[I] := ApiInt(Data.Items[I]);
end;

function ApiFloats(Data: TJSONData): TApiFloats;
var
  I: Integer;
begin
  Result := nil;
  if not (Data is TJSONArray) then
    Exit;
  SetLength(Result, Data.Count);
  for I := 0 to Data.Count - 1 do
    Result[I] := ApiFloat(Data.Items[I]);
end;

function ApiBools(Data: TJSONData): TApiBools;
var
  I: Integer;
begin
  Result := nil;
  if not (Data is TJSONArray) then
    Exit;
  SetLength(Result, Data.Count);
  for I := 0 to Data.Count - 1 do
    Result[I] := ApiBool(Data.Items[I]);
end;

function ApiJson(const Value: string): TJSONData;
begin
  Result := TJSONString.Create(Value);
end;

function ApiJson(Value: Int64): TJSONData;
begin
  Result := TJSONInt64Number.Create(Value);
end;

function ApiJson(Value: Double): TJSONData;
begin
  Result := TJSONFloatNumber.Create(Value);
end;

function ApiJson(Value: Boolean): TJSONData;
begin
  Result := TJSONBoolean.Create(Value);
end;

function ApiJson(const Value: TApiStrings): TJSONData;
var
  One: string;
begin
  Result := TJSONArray.Create;
  for One in Value do
    TJSONArray(Result).Add(One);
end;

function ApiJson(const Value: TApiInts): TJSONData;
var
  One: Int64;
begin
  Result := TJSONArray.Create;
  for One in Value do
    TJSONArray(Result).Add(One);
end;

function ApiJson(const Value: TApiFloats): TJSONData;
var
  One: Double;
begin
  Result := TJSONArray.Create;
  for One in Value do
    TJSONArray(Result).Add(One);
end;

function ApiJson(const Value: TApiBools): TJSONData;
var
  One: Boolean;
begin
  Result := TJSONArray.Create;
  for One in Value do
    TJSONArray(Result).Add(One);
end;

function ApiOptional(const Value: Variant): TJSONData;
begin
  if VarIsNull(Value) or VarIsEmpty(Value) then
    Result := TJSONNull.Create
  else if VarType(Value) = varDate then
    Result := ApiDate(VarToDateTime(Value))
  else if VarIsBool(Value) then
    Result := TJSONBoolean.Create(Boolean(Value))
  else if VarIsOrdinal(Value) then
    Result := TJSONInt64Number.Create(Int64(Value))
  else if VarIsFloat(Value) then
    Result := TJSONFloatNumber.Create(Double(Value))
  else
    Result := TJSONString.Create(string(Value));
end;

function ApiDate(Value: TDateTime): TJSONData;
begin
  Result := TJSONString.Create(FormatDateTime('yyyy"-"mm"-"dd', Value));
end;

function ApiParse(const Text: string): TJSONData;
begin
  if Trim(Text) = '' then
    Result := TJSONNull.Create
  else
    Result := GetJSON(Text);
end;

procedure ApiPut(Into: TJSONObject; const Name: string; Value: TJSONData);
begin
  if Value is TJSONNull then
    Value.Free
  else
    Into.Add(Name, Value);
end;

function ApiBytes(const Body: TBytes): TJSONData;
var
  Bytes: string;
begin
  Bytes := '';
  SetString(Bytes, PAnsiChar(Body), Length(Body));
  Result := TJSONString.Create(EncodeStringBase64(Bytes));
end;

function ApiUploadFile(const FileName: string): TApiUpload;
begin
  Result := Default(TApiUpload);
  Result.Path := FileName;
end;

function ApiUploadBytes(const Name: string; const Body: TBytes): TApiUpload;
begin
  Result := Default(TApiUpload);
  Result.Name := Name;
  Result.Body := Body;
end;

function ApiUploadJson(const Value: TApiUpload): TJSONData;
var
  Fields: TJSONObject;
begin
  if (Value.Path = '') and (Value.Name = '') then
    Exit(TJSONNull.Create);
  Fields := TJSONObject.Create;
  Fields.Add('type', Value.ContentType);
  if Value.Path <> '' then
    Fields.Add('path', Value.Path)
  else
  begin
    Fields.Add('name', Value.Name);
    Fields.Add('body', ApiBytes(Value.Body));
  end;
  Result := Fields;
end;

function ApiUploadsJson(const Value: TApiUploads): TJSONData;
var
  One: TApiUpload;
begin
  Result := TJSONArray.Create;
  for One in Value do
    TJSONArray(Result).Add(ApiUploadJson(One));
end;

initialization
  AylisNumbers := DefaultFormatSettings;
  AylisNumbers.DecimalSeparator := '.';

end.
