// Cliente do protocolo do aylis para backends em C# (.NET 6+), via aylis-host.
//
// O aylis-host inicia este processo e conversa por stdin/stdout: uma mensagem JSON por linha.
//
//     var aylis = new Aylis();
//     aylis.Send("load", new() { ["layout"] = layout });
//     var name = aylis.Call("get", new() { ["target"] = "edtName", ["prop"] = "text" });
//     aylis.On("btn_salvar_click", ev => { ... });
//     aylis.Run("frmClientes");
//
// Os handlers rodam na thread do Run/Loop. De outras threads, use Send (seguro).

using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace AylisClient;

public sealed class AylisException(string message) : Exception(message);

/// <summary>Um evento da tela.</summary>
/// <summary>Um evento da tela. <c>Info</c>: dados extras de alguns eventos (a URL de quem
/// mandou, no <c>on_message</c> do WebView); nulo nos outros.</summary>
public sealed record AylisEvent(string Event, string Handler, string Form, string SenderName, string SenderClass, JsonNode? Args, JsonNode? Info = null)
{
    /// <summary>Num evento que pergunta (<c>on_close_query</c>, <c>before_post</c>, <c>on_key_down</c>...), o
    /// número da pergunta: a tela espera a resposta, que o cliente manda quando o handler termina.</summary>
    public long? Ask { get; init; }

    /// <summary>No <c>on_click</c> do mouse, do toque ou da caneta: onde, com que botão e com que teclas
    /// (<c>if (ev.Pointer is { Ctrl: true }) ...</c>); nulo no clique do teclado ou do código.</summary>
    public AylisPointer? Pointer { get; init; }

    /// <summary>O id de quem disparou (o do componente no form: <c>form.ComponentById</c>).</summary>
    public long SenderId { get; init; }

    /// <summary>A resposta de um evento que pergunta, gravável pelo handler: <c>ev.Reply["can_close"] = false</c>
    /// (fechar), <c>ev.Reply["key"] = ""</c> (engolir a tecla), <c>ev.Reply["key"] = "."</c> (trocar o caractere),
    /// <c>data</c>/<c>label</c> (o arrasto), <c>accept</c> (soltar aqui). Recusar com mensagem
    /// (<c>before_post</c>): <c>throw new Exception("Informe o CPF")</c>.</summary>
    public JsonObject Reply { get; } = new();
}

/// <summary>O ponteiro de um <c>on_click</c> (o campo <c>pointer</c> do evento): <c>X</c>/<c>Y</c> no
/// componente, <c>FormX</c>/<c>FormY</c> no form, <c>Button</c> (<c>primary</c>, <c>secondary</c>,
/// <c>middle</c>...), as teclas apertadas (<c>ctrl</c>, <c>shift</c>, <c>alt</c>, <c>meta</c>) e
/// <c>Kind</c> (<c>mouse</c>, <c>touch</c>, <c>pen</c>).</summary>
public sealed record AylisPointer(double X, double Y, double FormX, double FormY, string Button, IReadOnlyList<string> Modifiers, string Kind, int Clicks)
{
    public bool Ctrl => Modifiers.Contains("ctrl");
    public bool Shift => Modifiers.Contains("shift");
    public bool Alt => Modifiers.Contains("alt");
    public bool Meta => Modifiers.Contains("meta");

    internal static AylisPointer? From(JsonNode? node)
    {
        if (node is not JsonObject p)
            return null;
        static double Num(JsonNode? n) => n is JsonValue v && v.TryGetValue<double>(out var d) ? d : 0;
        var modifiers = (p["modifiers"] as JsonArray)?.Select(m => m?.ToString() ?? "").ToList() ?? [];
        return new AylisPointer(Num(p["x"]), Num(p["y"]), Num(p["form_x"]), Num(p["form_y"]), p["button"]?.ToString() ?? "",
            modifiers, p["kind"]?.ToString() ?? "", (int)Num(p["clicks"]));
    }
}

/// <summary>Um componente de um form, pelo id dele na tela (resolvido quando a instância do form
/// é montada). As classes de cada componente vêm do Components.cs gerado.</summary>
/// <summary>Uma cor do acesso tipado: RGBA (0 a 255) ou um nome do tema
/// (<c>Color.OfToken("primary")</c>), que acompanha a troca de tema.</summary>
public sealed record Color(byte R = 0, byte G = 0, byte B = 0, byte A = 255)
{
    public string? Token { get; init; }

    public static Color Rgb(byte r, byte g, byte b, byte a = 255) => new(r, g, b, a);

    /// <summary><c>#RRGGBB</c>, <c>#RRGGBBAA</c> ou <c>#RGB</c>.</summary>
    public static Color Hex(string text)
    {
        var h = text.Trim().TrimStart('#');
        if (h.Length == 3) h = string.Concat(h.Select(c => $"{c}{c}"));
        if ((h.Length != 6 && h.Length != 8) || !h.All(Uri.IsHexDigit)) throw new AylisException($"cor inválida: {text} (use #RRGGBB ou #RRGGBBAA)");
        byte N(int i) => Convert.ToByte(h.Substring(i, 2), 16);
        return new(N(0), N(2), N(4), h.Length == 8 ? N(6) : (byte)255);
    }

    public static Color OfToken(string name) => new() { Token = name.Trim() };

    /// <summary>O valor da tela (<c>#RRGGBB[AA]</c> ou um nome).</summary>
    public static Color FromJson(JsonNode? v) =>
        v is JsonValue j && j.TryGetValue<string>(out var s) && s.Length > 0 ? (s.StartsWith('#') ? Hex(s) : OfToken(s)) : new();

    public string ToJson() => Token ?? (A == 255 ? $"#{R:X2}{G:X2}{B:X2}" : $"#{R:X2}{G:X2}{B:X2}{A:X2}");
}

/// <summary>Margens (<c>margins</c>, <c>padding</c>): esquerda, cima, direita e baixo.</summary>
public sealed record Bounds(double Left = 0, double Top = 0, double Right = 0, double Bottom = 0)
{
    public static Bounds All(double v) => new(v, v, v, v);

    public static Bounds Symmetric(double horizontal, double vertical) => new(horizontal, vertical, horizontal, vertical);

    /// <summary>O valor da tela: um número, <c>[h, v]</c>, <c>[l, t, r, b]</c> ou um objeto.</summary>
    public static Bounds FromJson(JsonNode? v)
    {
        static double D(JsonNode? n) => n is JsonValue j && j.TryGetValue<double>(out var d) ? d : 0;
        return v switch
        {
            JsonValue j when j.TryGetValue<double>(out var all) => All(all),
            JsonArray { Count: 2 } a => Symmetric(D(a[0]), D(a[1])),
            JsonArray { Count: 4 } a => new(D(a[0]), D(a[1]), D(a[2]), D(a[3])),
            JsonObject o => new(D(o["left"]), D(o["top"]), D(o["right"]), D(o["bottom"])),
            _ => new(),
        };
    }

    public JsonArray ToJson() => new(Left, Top, Right, Bottom);
}

/// <summary>Uma sombra: o deslocamento (<c>Dx</c>, <c>Dy</c>), o desfoque, o espalhamento e a cor
/// (sem cor, preto a 25%). <c>null</c> no acesso tipado é sem sombra.</summary>
public sealed record Shadow(double Dx = 0, double Dy = 0, double Blur = 0, double Spread = 0, Color? Color = null)
{
    public Color ColorOrDefault => Color ?? new Color(0, 0, 0, 64);

    static string N(double v) => Math.Round(v, 3).ToString(System.Globalization.CultureInfo.InvariantCulture);

    /// <summary><c>"dx dy desfoque [espalhamento] [#cor]"</c> (vazio ou inválido: null).</summary>
    public static Shadow? FromJson(JsonNode? v)
    {
        var text = v is JsonValue j && j.TryGetValue<string>(out var s) ? s : "";
        var numbers = new List<double>();
        Color? color = null;
        foreach (var token in text.Replace(',', ' ').Split(' ', StringSplitOptions.RemoveEmptyEntries))
        {
            if (double.TryParse(token.EndsWith("px") ? token[..^2] : token, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var n)) numbers.Add(n);
            else if (color is null && token.StartsWith('#')) color = AylisClient.Color.Hex(token);
            else return null;
        }
        if (numbers.Count < 2 || numbers.Count > 4) return null;
        return new Shadow(numbers[0], numbers[1], numbers.Count > 2 ? numbers[2] : 0, numbers.Count > 3 ? numbers[3] : 0, color);
    }

    public string ToJson() => $"{N(Dx)} {N(Dy)} {N(Blur)}{(Spread != 0 ? " " + N(Spread) : "")} {ColorOrDefault.ToJson()}";
}

/// <summary>Uma curva de suavização: uma das prontas (<c>Easing.OutQuad</c>) ou a Bézier cúbica
/// (<c>Easing.CubicBezier(0.2, 0, 0, 1)</c>), como o <c>cubic-bezier()</c> do CSS.</summary>
public sealed record Easing(string Name, double[]? Bezier = null)
{
    public static readonly string[] Names = ["linear", "in_quad", "out_quad", "in_out_quad", "out_cubic", "in_out_cubic", "out_back"];
    public static readonly Easing Linear = new("linear"), InQuad = new("in_quad"), OutQuad = new("out_quad"), InOutQuad = new("in_out_quad"),
        OutCubic = new("out_cubic"), InOutCubic = new("in_out_cubic"), OutBack = new("out_back");

    public static Easing CubicBezier(double x1, double y1, double x2, double y2) => new("", [x1, y1, x2, y2]);

    static string N(double v) => Math.Round(v, 3).ToString(System.Globalization.CultureInfo.InvariantCulture);

    public static Easing FromJson(JsonNode? v)
    {
        var text = (v is JsonValue j && j.TryGetValue<string>(out var s) ? s : "").Trim();
        if (text.StartsWith("cubic-bezier(") && text.EndsWith(')'))
        {
            var parts = text[13..^1].Split(',').Select(p => double.TryParse(p, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var d) ? (double?)d : null).ToArray();
            return parts.Length == 4 && parts.All(p => p.HasValue) ? CubicBezier(parts[0]!.Value, parts[1]!.Value, parts[2]!.Value, parts[3]!.Value) : Linear;
        }
        var css = new Dictionary<string, double[]> { ["ease"] = [0.25, 0.1, 0.25, 1], ["ease-in"] = [0.42, 0, 1, 1], ["ease-out"] = [0, 0, 0.58, 1], ["ease-in-out"] = [0.42, 0, 0.58, 1] };
        if (css.TryGetValue(text.ToLowerInvariant(), out var b)) return new("", b);
        var plain = text.Replace('-', '_').ToLowerInvariant();
        return Names.Contains(plain) ? new(plain) : Linear;
    }

    public string ToJson() => Bezier is { } b ? $"cubic-bezier({string.Join(", ", b.Select(N))})" : Name;
}

/// <summary>Um ponto (<c>X</c>, <c>Y</c>).</summary>
public readonly record struct Point(double X, double Y)
{
    /// <summary><c>"0.5,0 1,1 0,1"</c> (os que não são pontos ficam de fora).</summary>
    public static Point[] ListFromJson(JsonNode? v)
    {
        var text = v is JsonValue j && j.TryGetValue<string>(out var s) ? s : "";
        var c = System.Globalization.CultureInfo.InvariantCulture;
        return text.Split(' ', StringSplitOptions.RemoveEmptyEntries)
            .Select(p => p.Split(','))
            .Where(p => p.Length == 2 && double.TryParse(p[0], System.Globalization.NumberStyles.Float, c, out _) && double.TryParse(p[1], System.Globalization.NumberStyles.Float, c, out _))
            .Select(p => new Point(double.Parse(p[0], c), double.Parse(p[1], c)))
            .ToArray();
    }

    public static string ListToJson(IEnumerable<Point> points) =>
        string.Join(" ", points.Select(p => $"{p.X.ToString(System.Globalization.CultureInfo.InvariantCulture)},{p.Y.ToString(System.Globalization.CultureInfo.InvariantCulture)}"));
}

public class AylisComponent(Aylis aylis, long id, string name)
{
    public Aylis Aylis { get; } = aylis;
    public long Id { get; } = id;
    public string Name { get; } = name;

    protected JsonNode? GetProp(string prop) => Aylis.Call("get", new() { ["target"] = Id, ["prop"] = prop });

    protected void SetProp(string prop, JsonNode? value) => Aylis.Send("set", new() { ["target"] = Id, ["props"] = new JsonObject { [prop] = value } });

    /// <summary>A referência a outro componente (<c>PopupMenu</c>, <c>DataSource</c>), ou null.</summary>
    protected AylisComponent? GetRef(string prop) => ComponentOf(Aylis.Call("get", new() { ["target"] = Id, ["prop"] = prop, ["ref"] = true }));

    protected void SetRef(string prop, AylisComponent? component) => SetProp(prop, component is null ? null : JsonValue.Create(component.Id));

    /// <summary>O componente que a tela devolveu com <c>"ref": true</c> (o id e o nome), ou null.</summary>
    protected AylisComponent? ComponentOf(JsonNode? info) =>
        info is JsonObject o && o["id"] is JsonValue id ? new AylisComponent(Aylis, id.GetValue<long>(), o["name"]?.ToString() ?? "") : null;

    public void SetFocus() => Aylis.Send("focus", new() { ["target"] = Id });
}

/// <summary>Por que um pedido a uma API não deu certo. A <c>Message</c> já serve para o usuário.</summary>
public sealed class ApiFault : Exception
{
    /// <summary>O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo).</summary>
    public int Status { get; }
    /// <summary>Os campos recusados, com o motivo de cada um.</summary>
    public IReadOnlyList<(string Field, string Message)> Fields { get; }
    /// <summary>O corpo da resposta, como veio.</summary>
    public string Body { get; }
    /// <summary>Falta entrar, ou o token venceu.</summary>
    public bool IsUnauthorized => Status == 401;
    /// <summary>A API não respondeu.</summary>
    public bool IsOffline => Status == 0;

    internal ApiFault(JsonObject fault) : base(fault["message"]?.ToString() ?? "")
    {
        Status = fault["status"]?.GetValue<int>() ?? 0;
        Fields = (fault["fields"] as JsonArray ?? new()).Select(f => (f?["field"]?.ToString() ?? "", f?["message"]?.ToString() ?? "")).ToList();
        Body = fault["body"]?.ToString() ?? "";
    }
}

/// <summary>Um arquivo para o campo de um formulário de uma API: os bytes, ou um do disco
/// (<see cref="FromFile"/>).</summary>
public sealed class ApiUpload(string name, byte[] body, string type = "")
{
    private string path = "";

    /// <summary>O nome que a API recebe.</summary>
    public string Name { get; } = name;
    public byte[] Body { get; } = body;
    /// <summary>O Content-Type; vazio: o da extensão do nome.</summary>
    public string Type { get; } = type;

    /// <summary>Um arquivo do computador da tela, lido por ela. É o que serve para um arquivo grande: os
    /// bytes não passam pela ligação entre a tela e o código.</summary>
    public static ApiUpload FromFile(string path) => new("", []) { path = path };

    internal JsonNode Write() => path.Length > 0
        ? new JsonObject { ["path"] = path }
        : new JsonObject { ["name"] = Name, ["type"] = Type, ["body"] = Convert.ToBase64String(Body) };
}

/// <summary>A resposta de uma rota como veio: o status, os cabeçalhos (em minúsculas) e os bytes.</summary>
public sealed record ApiReply(int Status, IReadOnlyDictionary<string, string> Headers, byte[] Body)
{
    public string Text => Encoding.UTF8.GetString(Body);
}

/// <summary>A base do cliente gerado de uma API (<c>src/Clients</c>). Os pedidos vão pelo HttpClient
/// do form, com o <c>BaseUrl</c>, os limites e a credencial dele.</summary>
public abstract class ApiBase(AylisComponent http, string? keyHeader = null)
{
    /// <summary>Manda o token em todos os pedidos deste HttpClient.</summary>
    public void SignIn(string token) => Credential("Authorization", $"Bearer {token}");

    /// <summary>Esquece a credencial.</summary>
    public void SignOut()
    {
        Credential("Authorization", null);
        if (keyHeader != null) Credential(keyHeader, null);
    }

    protected void Credential(string header, string? value) =>
        http.Aylis.Call("api_credential", new() { ["target"] = http.Id, ["header"] = header, ["value"] = value });

    protected void PasswordCredential(string user, string password) =>
        http.Aylis.Call("api_credential", new() { ["target"] = http.Id, ["user"] = user, ["password"] = password });

    internal JsonNode? CallJson(string method, string path, JsonObject parts) =>
        JsonNode.Parse(http.Aylis.ApiCall(http, method, path, parts)["body"]!.ToString());

    internal void CallDone(string method, string path, JsonObject parts) => http.Aylis.ApiCall(http, method, path, parts);

    internal ApiReply CallRaw(string method, string path, JsonObject parts)
    {
        parts["bytes"] = true;
        var reply = http.Aylis.ApiCall(http, method, path, parts);
        return new ApiReply(reply["status"]!.GetValue<int>(), reply["headers"]!.AsObject().ToDictionary(h => h.Key, h => h.Value?.ToString() ?? ""), Convert.FromBase64String(reply["body"]!.ToString()));
    }

    internal string CallSave(string method, string path, string file, JsonObject parts)
    {
        parts["save_to"] = file;
        return http.Aylis.ApiCall(http, method, path, parts)["file"]!.ToString();
    }

    internal void OpenSocket(AylisComponent socket, string path, JsonObject parts)
    {
        parts["socket"] = socket.Id;
        parts["key_header"] = keyHeader;
        http.Aylis.ApiCall(http, "GET", path, parts);
    }

    internal void OpenEvents(AylisComponent events, string path, JsonObject parts)
    {
        parts["events"] = events.Id;
        http.Aylis.ApiCall(http, "GET", path, parts);
    }

    // A leitura e a escrita dos valores: um campo que veio null fica com o valor vazio.
    internal static string ReadText(JsonNode? v) => v?.ToString() ?? "";
    internal static long ReadInt(JsonNode? v) => v is null ? 0 : v.AsValue().TryGetValue<long>(out var n) ? n : (long)v.GetValue<double>();
    internal static double ReadFloat(JsonNode? v) => v?.GetValue<double>() ?? 0;
    internal static bool ReadBool(JsonNode? v) => v?.GetValue<bool>() ?? false;
    internal static List<T> ReadList<T>(JsonNode? v, Func<JsonNode?, T> read) => (v as JsonArray)?.Select(read).ToList() ?? new();
    internal static JsonArray? WriteList<T>(IEnumerable<T>? list, Func<T, JsonNode?> write) => list is null ? null : new(list.Select(write).ToArray());
    internal static JsonObject Compact(JsonObject o)
    {
        foreach (var name in o.Where(f => f.Value is null).Select(f => f.Key).ToList()) o.Remove(name);
        return o;
    }
    internal static JsonNode? WriteDate(DateOnly? v) => v?.ToString("yyyy-MM-dd", System.Globalization.CultureInfo.InvariantCulture);
}

/// <summary>A base dos forms: cada form aberto na tela tem a sua
/// instância (duas janelas do mesmo form, duas instâncias), com os componentes resolvidos ao
/// abrir. A classe gerada de cada form monta os componentes em <c>Bind</c>.</summary>
public class AylisForm(Aylis aylis, long id, string name) : AylisComponent(aylis, id, name)
{
    private readonly List<AylisComponent> parts = [];

    /// <summary>Monta os componentes a partir da lista da tela (a classe gerada sobrescreve).</summary>
    public virtual void Bind(JsonArray list) { }

    private static JsonObject? Find(JsonArray list, string name) => list.OfType<JsonObject>().FirstOrDefault(c => c["name"]?.ToString() == name);

    /// <summary>O componente do form; o que falta ou mudou de classe: o form não bate com o código.</summary>
    protected T Resolve<T>(JsonArray list, string name, string cls, Func<Aylis, long, string, T> make) where T : AylisComponent
    {
        var item = Find(list, name) ?? throw new AylisException($"o form {Name} não bate com o código: falta o componente {name} ({cls})");
        if (item["class"]?.ToString() != cls) throw new AylisException($"o form {Name} não bate com o código: {name} é {item["class"]} no form e {cls} no código");
        var part = make(Aylis, item["id"]!.GetValue<long>(), name);
        parts.Add(part);
        return part;
    }

    /// <summary>Um componente que só existe em algumas plataformas (null se não está aqui).</summary>
    protected T? ResolveOptional<T>(JsonArray list, string name, Func<Aylis, long, string, T> make) where T : AylisComponent
    {
        if (Find(list, name) is not JsonObject item) return null;
        var part = make(Aylis, item["id"]!.GetValue<long>(), name);
        parts.Add(part);
        return part;
    }

    /// <summary>O componente deste form com o id (o do evento).</summary>
    public AylisComponent? ComponentById(long id) => id == Id ? this : parts.FirstOrDefault(p => p.Id == id);

    public void Show() => Aylis.Send("show", new() { ["target"] = Id });

    public void Close() => Aylis.Send("close", new() { ["target"] = Id });
}

public class Aylis
{
    /// <summary>As classes dos forms registradas (o Components.cs gerado registra): como criar
    /// a instância e como torná-la a atual (o frmX gerado aponta para a janela do evento).</summary>
    private static readonly Dictionary<string, (Func<Aylis, long, string, AylisForm> Make, Action<AylisForm> Activate)> formClasses = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>Registra a classe de um form: cada form com esse nome aberto na tela vira uma
    /// instância dela.</summary>
    public static void RegisterFormClass(string name, Func<Aylis, long, string, AylisForm> make, Action<AylisForm> activate) => formClasses[name] = (make, activate);

    /// <summary>As instâncias dos forms, pelo id do form na tela.</summary>
    private readonly Dictionary<long, AylisForm> forms = new();

    /// <summary>A instância do form da tela (criada e montada na primeira vez), já como a atual;
    /// null se a classe dele não foi registrada. Um form que não bate com o código lança
    /// AylisException.</summary>
    public AylisForm? FormInstance(string form, long id)
    {
        if (!formClasses.TryGetValue(form, out var entry)) return null;
        if (!forms.TryGetValue(id, out var instance))
        {
            instance = entry.Make(this, id, form);
            instance.Bind((JsonArray)Call("components", new() { ["target"] = id })!.DeepClone());
            forms[id] = instance;
        }
        entry.Activate(instance);
        return instance;
    }

    /// <summary>Cria o form na tela e devolve a instância dele; <c>another</c>: mais uma janela do mesmo form.</summary>
    public AylisForm? CreateForm(string form, bool another = false)
    {
        var created = Call("create_form", new() { ["name"] = form, ["new"] = another });
        return FormInstance(form, created!["id"]!.GetValue<long>());
    }

    private readonly TextReader? input;
    private readonly TextWriter? output;
    // Numa sessão (Server.Serve): as mensagens chegam por aqui e saem pelo servidor.
    private readonly System.Collections.Concurrent.BlockingCollection<JsonObject?>? inbox;
    private readonly System.Collections.Concurrent.ConcurrentQueue<Action> posted = new();
    private readonly object writeLock = new();
    private readonly Dictionary<string, Action<AylisEvent>> handlers = new();
    private readonly Queue<JsonObject> queued = new();
    private int nextId;
    // Esperando um diálogo (MessageDlg, ShowModal): os eventos rodam já (os do modal); e os
    // handlers rodando (um evento que pergunta roda mesmo durante um Call).
    private int waiting;
    private int running;
    // As respostas dos eventos que perguntam em andamento (a última é a do handler que roda), para
    // o Reply do handler tipado, que não recebe o evento.
    private readonly List<JsonObject?> replies = new();
    // A thread que lê (a do Loop): um Call de outra thread leria a mesma entrada.
    private int owner;

    public Aylis()
    {
        // UTF-8 sem BOM nos dois sentidos (o console do Windows usaria a página de código).
        var utf8 = new UTF8Encoding(false);
        input = new StreamReader(Console.OpenStandardInput(), utf8);
        output = new StreamWriter(Console.OpenStandardOutput(), utf8) { AutoFlush = true, NewLine = "\n" };
    }

    /// <summary>A conexão de uma sessão (sem o stdin e o stdout, que são do servidor).</summary>
    private protected Aylis(bool session)
    {
        _ = session;
        inbox = new System.Collections.Concurrent.BlockingCollection<JsonObject?>();
    }

    /// <summary>Entrega uma mensagem à sessão (o servidor chama); null: a tela saiu.</summary>
    internal void Deliver(JsonObject? message) => inbox?.Add(message);

    /// <summary>Roda <c>action</c> na thread do Loop desta tela (de qualquer thread).</summary>
    public void Post(Action action)
    {
        posted.Enqueue(action);
        // Numa sessão, a caixa de entrada acorda o Loop; no desktop, a tela devolve o eco (wake).
        if (inbox != null) inbox.Add(new JsonObject { ["event"] = "__post" });
        else Send("wake");
    }

    /// <summary>Como o <c>Post</c>, ligado a um form: se ele foi liberado até lá (a janela fechou e
    /// saiu), <c>action</c> não roda.</summary>
    public void PostTo(AylisForm owner, Action action) => Post(() => { if (!freed.Contains(owner.Id)) action(); });

    /// <summary>Os forms liberados na tela (o aviso <c>__freed</c>).</summary>
    private readonly HashSet<long> freed = new();

    /// <summary>A versão do protocolo do aylis que este cliente fala (o hello).</summary>
    public const int Protocol = 1;
    private bool greeted;

    private void Write(JsonObject message)
    {
        // A primeira mensagem para a tela: a versão do protocolo (a tela recusa tudo antes).
        if (!greeted)
        {
            greeted = true;
            Write(new JsonObject { ["cmd"] = "hello", ["protocol"] = Protocol, ["client"] = "csharp", ["features"] = new JsonArray("done") });
        }
        if (this is Session session)
        {
            message["session"] = session.Number;
            session.Server.Write(message);
            return;
        }
        var text = message.ToJsonString();
        lock (writeLock) output!.WriteLine(text);
    }

    /// <summary>As rotas de uma API (o <c>OnApi...</c>): uma thread lê a entrada, entrega os pedidos e
    /// deixa aqui o resto, para um evento demorado não segurar a API.</summary>
    private ApiCalls? api;
    private System.Collections.Concurrent.BlockingCollection<JsonObject?>? events;

    private void OnApi(string name, Func<ApiContext, JsonObject, JsonObject> handler)
    {
        if (api == null)
        {
            api = new ApiCalls(Write);
            events = new();
            new Thread(() =>
            {
                for (;;)
                {
                    var message = ReadInput();
                    if (message != null && api.Receive(message)) continue;
                    events.Add(message);
                    if (message != null) continue;
                    api.Close();
                    return;
                }
            }) { IsBackground = true }.Start();
        }
        api.Handlers[name] = handler;
    }

    /// <summary>Registra a função de uma rota da API pelo nome do cadastro (<c>dmClientes.obter</c>). Roda
    /// em várias threads ao mesmo tempo. O código gerado chama.</summary>
    public void OnApiRoute(string name, Func<ApiValues, ApiContext, ApiResponse> handler)
        => OnApi(name, (ctx, m) => handler(new ApiValues(ctx, (JsonObject)m["request"]!), ctx).Body);

    /// <summary>Quem abre ou fecha uma rota WebSocket ou de eventos.</summary>
    public void OnApiSocket(string name, Action<ApiValues, ApiSocket, ApiContext> handler)
        => OnApi(name, (ctx, m) => { handler(new ApiValues(ctx, (JsonObject)m["request"]!), new ApiSocket(ctx, m["socket"]!), ctx); return new(); });

    /// <summary>Quem recebe as mensagens de uma rota WebSocket.</summary>
    public void OnApiMessage(string name, Action<ApiValues, ApiMessage, ApiSocket, ApiContext> handler)
        => OnApi(name, (ctx, m) =>
        {
            var body = m["message"]!;
            var message = body["text"] is { } text ? new ApiMessage(text.ToString()) : new ApiMessage(Convert.FromBase64String(body["base64"]!.ToString()));
            handler(new ApiValues(ctx, (JsonObject)m["request"]!), message, new ApiSocket(ctx, m["socket"]!), ctx);
            return new();
        });

    /// <summary>Quem confere as credenciais (o <c>auth_handler</c>).</summary>
    public void OnApiAuth(string name, Func<ApiCredentials, ApiContext, ApiUser> handler)
        => OnApi(name, (ctx, m) =>
        {
            var c = m["credentials"]!;
            string Text(string field) => c[field]?.ToString() ?? "";
            return new() { ["user"] = handler(new ApiCredentials(Text("kind"), ApiUser.From(c["user"]), Text("provider"), Text("key"), Text("name"), Text("password")), ctx).ToNode() };
        });

    /// <summary>Uma tarefa agendada (<c>ApiTask</c>).</summary>
    public void OnApiTask(string name, Action<ApiContext> handler) => OnApi(name, (ctx, _) => { handler(ctx); return new(); });

    /// <summary>Quem confere cada registro de um <c>ApiTable</c> antes de gravar.</summary>
    public void OnApiTable(string name, Action<ApiChange, ApiContext> handler)
        => OnApi(name, (ctx, m) =>
        {
            var change = new ApiChange(m["change"]!);
            handler(change, ctx);
            return new() { ["new"] = change.New };
        });

    /// <summary>De um evento: manda a quem está ligado num grupo da API (nas rotas, o
    /// <c>ctx.Sockets</c>).</summary>
    public void ApiSend(string group, object? message) => Send("api_send", new() { ["group"] = group, ["message"] = ApiMessage.From(message) });

    /// <summary>Como o <c>ApiSend</c>, a todas as conexões de um usuário.</summary>
    public void ApiSendUser(string user, object? message) => Send("api_send", new() { ["user"] = user, ["message"] = ApiMessage.From(message) });

    /// <summary>De um evento: limpa as respostas guardadas com este nome (nas rotas, o
    /// <c>ctx.ClearCache</c>).</summary>
    public void ApiClearCache(string name) => Send("api_clear_cache", new() { ["name"] = name });

    private JsonObject? Read() => events != null ? events.Take() : ReadInput();

    private JsonObject? ReadInput()
    {
        if (inbox != null) return inbox.Take();
        for (string? line; (line = input!.ReadLine()) != null;)
        {
            if (line.Trim().Length == 0) continue;
            if (JsonNode.Parse(line) is JsonObject o) return o;
        }
        return null;
    }

    private static JsonObject Message(string cmd, JsonObject? fields)
    {
        var message = new JsonObject { ["cmd"] = cmd };
        if (fields != null)
            foreach (var (k, v) in fields) message[k] = v?.DeepClone();
        return message;
    }

    /// <summary>Dentro de um evento que pergunta: grava um campo da resposta, como o
    /// <c>ev.Reply[name]</c> do handler que recebe o evento inteiro (o tipado não o recebe).
    /// <c>Reply("key", "")</c> no <c>on_key_down</c> engole a tecla; uma exceção recusa. Fora de
    /// um evento que pergunta, não faz nada.</summary>
    public void Reply(string name, JsonNode? value)
    {
        if (replies.Count > 0 && replies[^1] is JsonObject current) current[name] = value;
    }

    /// <summary>Envia um comando sem esperar resposta (erros chegam como evento "error").</summary>
    public void Send(string cmd, JsonObject? fields = null) => Write(Message(cmd, fields));

    /// <summary>Marca um trecho no profiler da IDE (a faixa "Marcas"):
    /// <c>using (aylis.Profile("consulta")) { ... }</c>.</summary>
    public IDisposable Profile(string name)
    {
        Send("profile_begin", new() { ["name"] = name });
        return new ProfileMark(this);
    }

    private sealed class ProfileMark : IDisposable
    {
        private readonly Aylis aylis;
        public ProfileMark(Aylis aylis) => this.aylis = aylis;
        public void Dispose() => aylis.Send("profile_end");
    }

    /// <summary>As respostas de um Call de fora que chegaram durante um de dentro.</summary>
    private readonly Dictionary<int, JsonObject> answers = new();

    /// <summary>O maior corpo que o código recebe de uma API: a tela pode estar no navegador de
    /// qualquer um, e não enche a memória do servidor.</summary>
    private const int ApiReplyMax = 256 * 1024 * 1024;

    /// <summary>Chama uma rota pelo HttpClient <paramref name="http"/> e espera a resposta, com os
    /// eventos rodando (o cliente gerado de uma API usa: veja <see cref="ApiBase"/>). Uma recusa
    /// lança <see cref="ApiFault"/>.</summary>
    public JsonObject ApiCall(AylisComponent http, string method, string path, JsonObject parts)
    {
        parts["target"] = http.Id;
        parts["method"] = method;
        parts["path"] = path;
        var reply = WaitForNode("api_call", parts) as JsonObject ?? new JsonObject();
        if (reply["fault"] is JsonObject fault) throw new ApiFault(fault);
        // Uma resposta grande vem em pedaços: a ponte não aceita uma mensagem enorme da tela.
        if (reply["more"] is not { } first) return reply;
        var body = new System.Text.StringBuilder(reply["body"]!.ToString());
        for (JsonNode? more = first; more is not null;)
        {
            var part = Call("api_part", new JsonObject { ["more"] = more.GetValue<long>() })!;
            var text = part["body"]!.ToString();
            body.Append(text);
            more = part["more"];
            if (text.Length == 0 || body.Length > ApiReplyMax) throw new AylisException("a resposta da API é grande demais para o código: grave-a em disco (a função To)");
        }
        reply["body"] = body.ToString();
        return reply;
    }

    /// <summary>Envia um comando e espera o resultado (só na thread do Loop).</summary>
    public JsonNode? Call(string cmd, JsonObject? fields = null)
    {
        // A resposta chega pela leitura da thread do Loop: de outra thread, as duas leriam a mesma
        // entrada (use Post).
        var me = Environment.CurrentManagedThreadId;
        if (owner == 0) owner = me;
        else if (owner != me) throw new AylisException($"Call(\"{cmd}\") de outra thread: leia na thread do Loop (Post) ou antes de iniciar a thread");
        var id = ++nextId;
        var message = Message(cmd, fields);
        message["id"] = id;
        Write(message);
        for (;;)
        {
            var reply = (answers.Remove(id, out var early) ? early : Read()) ?? throw new AylisException("a tela foi fechada");
            if (reply["id"] is JsonValue v && v.TryGetValue<int>(out var got) && got == id)
            {
                if (reply["error"] is JsonNode error) throw new AylisException(error.ToString());
                return reply["result"];
            }
            if (reply["id"] is JsonValue other && other.TryGetValue<int>(out var outer))
            {
                answers[outer] = reply;
                continue;
            }
            // Esperando um diálogo, os eventos (os do modal) rodam já; um evento que pergunta também
            // (o Post do próprio backend dispara o before_post).
            var kind = reply["event"]?.ToString();
            if (kind == "__post" && waiting > 0)
            {
                RunPosted();
                continue;
            }
            if (kind == "ping" && waiting > 0)
            {
                Send("pong"); // a sincronia dos roteiros: o que veio antes já rodou
                continue;
            }
            if (kind != null && kind != "closed" && kind != "ping" && kind != "__post" && (waiting > 0 || (reply["ask"] != null && running < 8)))
            {
                HandleEvent(reply);
                continue;
            }
            queued.Enqueue(reply);
        }
    }

    /// <summary>O valor de um campo decimal (Currency, BCD) como <c>decimal</c>, exato: o protocolo manda o
    /// texto, e ele nunca passa por <c>double</c>. <c>null</c> se o campo é nulo.</summary>
    public decimal? FieldDecimal(string dataSet, string field)
    {
        var value = Call("data", new() { ["target"] = dataSet, ["op"] = "value", ["field"] = field });
        return value is null ? null : decimal.Parse(value is JsonValue v && v.TryGetValue<string>(out var s) ? s : value.ToJsonString(), System.Globalization.NumberStyles.Number, System.Globalization.CultureInfo.InvariantCulture);
    }

    /// <summary>O texto no idioma do aplicativo (locales/&lt;idioma&gt;.json do projeto);
    /// <c>{0}</c>, <c>{1}</c>... no texto traduzido recebem os <paramref name="values"/>:
    /// <c>Tr("Olá, {0}", nome)</c>.</summary>
    public string Tr(string text, params object?[] values)
    {
        var fields = new JsonObject { ["text"] = text };
        if (values.Length > 0) fields["values"] = TrValues(values);
        return Call("tr", fields)?.ToString() ?? text;
    }

    /// <summary>A quantidade no idioma do aplicativo: <c>TrPlural(n, "{0} arquivo", "{0} arquivos")</c>;
    /// <c>{0}</c> é a quantidade, e os <paramref name="values"/> vão para <c>{1}</c>, <c>{2}</c>...</summary>
    public string TrPlural(double count, string one, string other, params object?[] values)
    {
        var fields = new JsonObject { ["count"] = count, ["one"] = one, ["other"] = other };
        if (values.Length > 0) fields["values"] = TrValues(values);
        return Call("tr_plural", fields)?.ToString() ?? other;
    }

    /// <summary>Os valores do <c>{n}</c> como JSON (o texto vai como está; o resto, como JSON).</summary>
    private static JsonArray TrValues(object?[] values)
    {
        var list = new JsonArray();
        foreach (var value in values)
            list.Add(value is JsonNode node ? node.DeepClone() : JsonSerializer.SerializeToNode(value));
        return list;
    }

    /// <summary>Troca o idioma com o app aberto (formatos e textos da tela).</summary>
    public void SetLanguage(string language) => Send("set_language", new() { ["language"] = language });

    /// <summary>Guarda um arquivo na memória da tela com o caminho <c>path</c> (<c>anexos/1.png</c>):
    /// o <c>image</c> de um <c>Image</c> ou a imagem de um <c>Markdown</c> com esse caminho mostram
    /// estes bytes. Tire com <c>RemoveResource</c> quando não precisar mais (o Aylis não limpa sozinho).</summary>
    public void PutResource(string path, byte[] bytes) => Send("put_resource", new() { ["path"] = path, ["base64"] = Convert.ToBase64String(bytes) });

    /// <summary>Tira da memória um arquivo de <c>PutResource</c>.</summary>
    public void RemoveResource(string path) => Send("remove_resource", new() { ["path"] = path });

    /// <summary>Caixa de mensagem que espera: devolve o botão
    /// (<c>"yes"</c>, <c>"no"</c>, <c>"ok"</c>...). Enquanto espera, os eventos continuam rodando.</summary>
    public string MessageDlg(string text, string kind = "information", params string[] buttons)
        => MessageDlg(text, kind, buttons, "", "");

    /// <summary>A caixa de mensagem com outro ícone: <paramref name="icon"/> (nome de ícone) e
    /// <paramref name="iconColor"/> (token do tema, como <c>"danger"</c>, ou <c>"#rrggbb"</c>).</summary>
    public string MessageDlg(string text, string kind, string[] buttons, string icon, string iconColor = "")
    {
        var list = new JsonArray();
        foreach (var b in buttons.Length == 0 ? new[] { "ok" } : buttons) list.Add(b);
        var fields = new JsonObject { ["text"] = text, ["kind"] = kind, ["buttons"] = list };
        DialogIcon(fields, icon, iconColor);
        return WaitFor("message_dlg", fields);
    }

    /// <summary>A pergunta com um campo de texto (OK e Cancelar), que espera: devolve o texto
    /// digitado, ou <c>null</c> no Cancelar. <paramref name="required"/> não deixa confirmar vazio.
    /// Enquanto espera, os eventos continuam rodando.</summary>
    public string? Prompt(string title, string label, string value = "", bool required = false, string icon = "", string iconColor = "")
    {
        var fields = new JsonObject { ["title"] = title, ["label"] = label, ["value"] = value };
        if (required) fields["required"] = true;
        DialogIcon(fields, icon, iconColor);
        return WaitForNode("prompt", fields)?.ToString();
    }

    /// <summary>Abre o form como modal e espera ele fechar: devolve o
    /// resultado (<c>"ok"</c>, <c>"cancel"</c>...). Com <paramref name="container"/> (um componente
    /// de outro form, como a página de uma aba), o modal fica só nele e o resto da tela continua
    /// respondendo.</summary>
    public string ShowModal(AylisForm form, AylisComponent? container = null)
    {
        var fields = new JsonObject { ["target"] = form.Id };
        if (container is not null) fields["container"] = container.Id;
        return WaitFor("show_modal", fields);
    }

    /// <summary>Os campos opcionais <c>icon</c> e <c>icon_color</c> do <c>message_dlg</c> e do <c>prompt</c>.</summary>
    private static void DialogIcon(JsonObject fields, string icon, string iconColor)
    {
        if (!string.IsNullOrEmpty(icon)) fields["icon"] = icon;
        if (!string.IsNullOrEmpty(iconColor)) fields["icon_color"] = iconColor;
    }

    private string WaitFor(string cmd, JsonObject fields) => WaitForNode(cmd, fields)?.ToString() ?? "";

    private JsonNode? WaitForNode(string cmd, JsonObject fields)
    {
        fields["wait"] = true;
        waiting++;
        // O que chegou antes (enquanto outro Call esperava) roda já.
        for (var n = queued.Count; n > 0; n--)
        {
            var m = queued.Dequeue();
            var k = m["event"]?.ToString();
            if (k == "__post") RunPosted();
            else if (k == "ping") Send("pong");
            else if (k != null && k != "closed" && k != "error") HandleEvent(m);
            else queued.Enqueue(m);
        }
        try { return Call(cmd, fields); }
        finally { waiting--; }
    }

    /// <summary>Handler pelo nome usado no layout ("frmClientes.nome": só daquele form).</summary>
    public void On(string name, Action<AylisEvent> handler) => handlers[name] = handler;

    /// <summary>Abre o form e trata os eventos até a tela fechar.</summary>
    public void Run(string? form = null)
    {
        Call("run", new JsonObject { ["form"] = form });
        // A instância do form principal antes do primeiro evento (o código pode usar frmX).
        if (form != null && Call("find", new() { ["name"] = form }) is JsonValue found && found.TryGetValue<long>(out var formId))
            FormInstance(form, formId);
        Loop();
    }

    /// <summary>Trata os eventos até a tela fechar.</summary>
    public void Loop()
    {
        for (;;)
        {
            var message = queued.Count > 0 ? queued.Dequeue() : Read();
            if (message == null) return;
            var kind = message["event"]?.ToString();
            if (kind == null) continue;
            if (kind == "closed") return;
            if (kind == "__post")
            {
                RunPosted();
                continue;
            }
            // Sincronia (roteiros de teste): responde depois de tratar tudo que veio antes.
            if (kind == "ping")
            {
                Send("pong");
                continue;
            }
            if (kind == "error")
            {
                Log("erro na tela:", message["message"]);
                continue;
            }
            HandleEvent(message);
        }
    }

    private void RunPosted()
    {
        while (posted.TryDequeue(out var job))
        {
            try { job(); }
            catch (Exception e) { Log("erro no post", e.Message); }
        }
    }

    /// <summary>Roda o handler do evento. Um evento que pergunta (com <c>ask</c>) recebe a resposta
    /// quando o handler termina: o <c>ev.Reply</c> ou, com exceção, a recusa com a mensagem (a tela
    /// mostra).</summary>
    private void HandleEvent(JsonObject message)
    {
        // Forms liberados na tela: as instâncias saem e os PostTo deles não rodam.
        if (message["event"]?.ToString() == "__freed")
        {
            if (message["forms"] is JsonArray ids)
                foreach (var id in ids)
                    if (id is JsonValue v && v.TryGetValue<long>(out var freedId)) { freed.Add(freedId); forms.Remove(freedId); }
            return;
        }
        var kind = message["event"]?.ToString() ?? "";
        long? ask = message["ask"] is JsonValue a && a.TryGetValue<long>(out var n) ? n : null;
        var ev = new AylisEvent(kind, message["handler"]?.ToString() ?? "", message["form"]?.ToString() ?? "",
            message["sender"]?["name"]?.ToString() ?? "", message["sender"]?["class"]?.ToString() ?? "", message["args"], message["info"]) { Ask = ask, Pointer = AylisPointer.From(message["pointer"]), SenderId = message["sender"]?["id"] is JsonValue sid && sid.TryGetValue<long>(out var senderId) ? senderId : 0 };
        running++;
        replies.Add(ask != null ? ev.Reply : null);
        try
        {
            if (!handlers.TryGetValue($"{ev.Form}.{ev.Handler}", out var handler) && !handlers.TryGetValue(ev.Handler, out handler))
                Log("evento sem handler:", ev.Handler);
            else
            {
                // A janela do evento vira a atual (frmX aponta para ela durante o handler).
                if (message["form_id"] is JsonValue fid && fid.TryGetValue<long>(out var formId)) FormInstance(ev.Form, formId);
                handler(ev);
            }
            if (ask != null) Send("answer", new() { ["ask"] = ask, ["values"] = ev.Reply.DeepClone() });
        }
        catch (Exception e)
        {
            if (ask != null)
                Send("answer", new() { ["ask"] = ask, ["error"] = e.Message });
            else
            {
                Log("erro no handler", ev.Handler, e.Message);
                // A tela mostra o erro ao usuário.
                Send("exception", new() { ["message"] = e.Message, ["path"] = ev.Form, ["handler"] = ev.Handler });
            }
        }
        finally
        {
            running--;
            replies.RemoveAt(replies.Count - 1);
            // O handler terminou: a tela deixa de mostrar o backend ocupado.
            if (message["seq"] is JsonValue s && s.TryGetValue<long>(out var seq)) Send("done", new() { ["seq"] = seq });
        }
    }

    /// <summary>Escreve no console do aylis-host (o stdout é do protocolo).</summary>
    public static void Log(params object?[] args)
    {
        var err = new StreamWriter(Console.OpenStandardError(), new UTF8Encoding(false)) { AutoFlush = true };
        err.WriteLine("[backend] " + string.Join(" ", args.Select(a => a?.ToString())));
    }
}

/// <summary>Uma tela da ponte com <c>--sessions</c> (<c>aylis-host --bridge ... --sessions</c>):
/// um processo atende todas as telas e cada uma roda numa thread própria (um handler demorado
/// não trava as outras; uma exceção fica nela). Guarde o estado da tela em variáveis locais do
/// <c>started</c> passado ao <see cref="Server.Serve"/> (nunca em campos estáticos, que são de
/// todas). A API é a do <see cref="Aylis"/>.</summary>
public sealed class Session : Aylis
{
    /// <summary>O número da tela na ponte.</summary>
    public int Number { get; }
    /// <summary>O usuário logado (o mesmo nas telas dele); nulo antes do <see cref="Login"/>.</summary>
    public User? User { get; private set; }
    public Server Server { get; }

    internal Session(Server server, int number) : base(true)
    {
        Server = server;
        Number = number;
    }

    /// <summary>Liga esta tela ao usuário <c>id</c>: as telas do mesmo usuário dividem o mesmo
    /// <see cref="User"/>.</summary>
    public void Login(string id)
    {
        Logout();
        User = Server.UserOf(id);
        lock (User.Lock) User.Sessions.Add(this);
    }

    /// <summary>Solta o usuário desta tela (sozinho, ao fechar).</summary>
    public void Logout()
    {
        if (User != null) Server.Leave(User, this);
        User = null;
    }
}

/// <summary>O usuário logado, dividido pelas telas dele. <c>Data</c> guarda o que vale para
/// todas (o carrinho, as preferências); use <c>lock (user.Lock)</c> quando duas telas podem
/// mexer ao mesmo tempo.</summary>
public sealed class User(string id)
{
    public string Id { get; } = id;
    public Dictionary<string, object?> Data { get; } = new();
    public object Lock { get; } = new();
    internal List<Session> Sessions { get; } = new();

    /// <summary>Roda <c>action(tela)</c> na thread de cada tela do usuário (atualizar todas).</summary>
    public void Broadcast(Action<Session> action)
    {
        Session[] sessions;
        lock (Lock) sessions = Sessions.ToArray();
        foreach (var s in sessions) s.Post(() => action(s));
    }
}

/// <summary>O processo das sessões: lê o stdin e entrega cada mensagem à tela dela.</summary>
public sealed class Server
{
    private readonly TextWriter output = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true, NewLine = "\n" };
    private readonly Dictionary<int, Session> sessions = new();
    private readonly Dictionary<string, User> users = new();

    internal void Write(JsonObject message)
    {
        var text = message.ToJsonString();
        lock (output) output.WriteLine(text);
    }

    internal User UserOf(string id)
    {
        lock (users)
        {
            if (!users.TryGetValue(id, out var user)) users[id] = user = new User(id);
            return user;
        }
    }

    internal void Leave(User user, Session session)
    {
        bool empty;
        lock (user.Lock)
        {
            user.Sessions.Remove(session);
            empty = user.Sessions.Count == 0;
        }
        if (empty) lock (users) users.Remove(user.Id);
    }

    /// <summary>Atende as telas da ponte com <c>--sessions</c>: <c>started</c> roda numa thread
    /// para cada tela que conecta (monte o estado e chame <c>Run</c>); <c>ended</c> quando ela sai.</summary>
    public static void Serve(Action<Session> started, Action<Session>? ended = null) => new Server().Run(started, ended);

    private void Run(Action<Session> started, Action<Session>? ended)
    {
        var input = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
        for (string? line; (line = input.ReadLine()) != null;)
        {
            if (line.Trim().Length == 0 || JsonNode.Parse(line) is not JsonObject message) continue;
            if (message["session"] is not JsonValue n || !n.TryGetValue<int>(out var number)) continue;
            message.Remove("session");
            var kind = message["event"]?.ToString();
            if (kind == "session_open")
            {
                var session = new Session(this, number);
                lock (sessions) sessions[number] = session;
                new Thread(() =>
                {
                    try { started(session); }
                    catch (Exception e) { Aylis.Log("erro na sessão", number, e.Message); }
                    finally
                    {
                        try { ended?.Invoke(session); }
                        catch (Exception e) { Aylis.Log("erro em ended da sessão", number, e.Message); }
                        session.Logout();
                        lock (sessions) sessions.Remove(number);
                    }
                }) { IsBackground = true, Name = $"sessao-{number}" }.Start();
                continue;
            }
            Session? target;
            lock (sessions) sessions.TryGetValue(number, out target);
            target?.Deliver(kind == "session_close" ? new JsonObject { ["event"] = "closed" } : message);
        }
    }
}

/// <summary>
/// As alterações de um <c>apply_updates</c>, para o backend gravar do jeito dele, na ordem de
/// gravar (o mestre incluído antes dos itens; as exclusões do mestre por último). Cada alteração
/// é um <c>JsonObject</c>: <c>ref</c>, <c>op</c> ("insert", "update", "delete"), <c>data_set</c>,
/// <c>key</c>, <c>old</c>, <c>new</c> e, no item incluído sob um mestre também incluído,
/// <c>master</c>. Ao aceitar o mestre com a chave gerada, os itens dele já recebem a chave antes
/// de serem gravados:
/// <code>
/// var delta = new Delta(ev.Args);
/// foreach (var c in delta.Changes)
///     if ((string?)c["op"] == "insert" &amp;&amp; (string?)c["data_set"] == "cdsPedidos")
///         delta.Accept(c, new JsonObject { ["id"] = InserirPedido(c) });
/// ev.Reply["results"] = delta.ResultsJson();
/// </code>
/// </summary>
public sealed class Delta
{
    public string DataSet { get; } = "";
    public List<JsonObject> Changes { get; } = new();
    public List<JsonObject> Results { get; } = new();

    public Delta(JsonNode? source)
    {
        if (source is JsonValue v && v.TryGetValue(out string? text)) source = JsonNode.Parse(text);
        JsonArray? list = source as JsonArray;
        if (source is JsonObject o)
        {
            DataSet = (string?)o["data_set"] ?? "";
            list = o["changes"] as JsonArray;
        }
        foreach (var item in list ?? new JsonArray())
        {
            if (item?.DeepClone() is not JsonObject c) continue;
            c["key"] ??= new JsonObject();
            c["new"] ??= new JsonObject();
            Changes.Add(c);
        }
    }

    public Delta(string json) : this(JsonNode.Parse(json)) { }

    private List<JsonObject> Of(string op, string? dataSet) =>
        Changes.Where(c => (string?)c["op"] == op && (dataSet == null || (string?)c["data_set"] == dataSet)).ToList();

    public List<JsonObject> Inserted(string? dataSet = null) => Of("insert", dataSet);
    public List<JsonObject> Updated(string? dataSet = null) => Of("update", dataSet);
    public List<JsonObject> Deleted(string? dataSet = null) => Of("delete", dataSet);
    public List<JsonObject> OfDataSet(string dataSet) => Changes.Where(c => (string?)c["data_set"] == dataSet).ToList();

    /// <summary>Gravou; <paramref name="values"/> são os que o banco definiu (a chave gerada).</summary>
    public void Accept(JsonObject change, JsonObject? values = null)
    {
        var reference = (long)change["ref"]!;
        values ??= new JsonObject();
        foreach (var other in Changes)
        {
            if (other["master"] is not JsonObject link || (long?)link["ref"] != reference || link["fields"] is not JsonObject fields) continue;
            foreach (var (detail, master) in fields)
            {
                var name = (string?)master;
                if (name == null || !values.ContainsKey(name)) continue;
                foreach (var part in new[] { "new", "key" })
                    if (other[part] is JsonObject map && map.ContainsKey(detail)) map[detail] = values[name]?.DeepClone();
            }
        }
        Results.Add(values.Count == 0 ? new JsonObject { ["ref"] = reference } : new JsonObject { ["ref"] = reference, ["values"] = values.DeepClone() });
    }

    /// <summary>Não gravou: a mensagem vai para a tela e o registro continua pendente.</summary>
    public void Reject(JsonObject change, string message) =>
        Results.Add(new JsonObject { ["ref"] = (long)change["ref"]!, ["error"] = message });

    /// <summary>Os resultados prontos para o <c>ev.Reply["results"]</c>.</summary>
    public JsonArray ResultsJson() => new(Results.Select(r => (JsonNode)r.DeepClone()).ToArray());

    /// <summary>O delta de exemplo dos selftests dos clientes (o mesmo em todas as linguagens).</summary>
    public const string Sample =
        "{\"data_set\":\"cdsPedidos\",\"changes\":["
        + "{\"ref\":1,\"op\":\"insert\",\"data_set\":\"cdsPedidos\",\"key\":{\"id\":-1},\"new\":{\"id\":-1,\"cliente\":\"Joao\"}},"
        + "{\"ref\":2,\"op\":\"insert\",\"data_set\":\"cdsItens\",\"key\":{\"id\":-2},\"new\":{\"id\":-2,\"pedido_id\":-1},"
        + "\"master\":{\"data_set\":\"cdsPedidos\",\"ref\":1,\"fields\":{\"pedido_id\":\"id\"}}},"
        + "{\"ref\":3,\"op\":\"update\",\"data_set\":\"cdsItens\",\"key\":{\"id\":10},\"old\":{\"produto\":\"A\"},\"new\":{\"produto\":\"B\"}},"
        + "{\"ref\":4,\"op\":\"delete\",\"data_set\":\"cdsPedidos\",\"key\":{\"id\":7},\"old\":{\"id\":7}}]}";

    /// <summary>O texto que todos os clientes escrevem ao conferir o Delta com o <see cref="Sample"/>.</summary>
    public static string Selftest()
    {
        var delta = new Delta(Sample);
        delta.Accept(delta.Inserted("cdsPedidos")[0], new JsonObject { ["id"] = 501 });
        var item = delta.Inserted("cdsItens")[0]["new"]!["pedido_id"];
        return $"delta {delta.Inserted().Count} {delta.Updated().Count} {delta.Deleted().Count} {item} {delta.Results.Count}";
    }
}

// ----- as rotas de uma API (ApiServer): o servidor roda na tela, e o código, aqui -----

/// <summary>A recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outra
/// exceção é um 500, e o texto dela fica só no log.</summary>
public sealed class ApiError : Exception
{
    private readonly string text;

    public ApiError(int status, string message = "", string detail = "") : base(message.Length > 0 ? message : detail)
    {
        Status = status;
        text = message;
        Detail = detail;
    }

    public int Status { get; }

    /// <summary>O que está errado em cada parâmetro.</summary>
    public List<(string Field, string Message)> Fields { get; } = new();

    /// <summary>Só para o log.</summary>
    public string Detail { get; }

    /// <summary>Em quantos segundos vale tentar de novo.</summary>
    public long? RetryAfter { get; init; }

    public static ApiError BadRequest(string message) => new(400, message);

    /// <summary>Um parâmetro errado.</summary>
    public static ApiError Invalid(string field, string message)
    {
        var error = new ApiError(400, message);
        error.Fields.Add((field, message));
        return error;
    }

    public static ApiError Unauthorized() => new(401, "Não autorizado");
    public static ApiError Forbidden() => new(403, "Sem permissão");
    public static ApiError NotFound(string what = "Registro") => new(404, what + " não encontrado");
    public static ApiError Conflict(string message) => new(409, message);
    public static ApiError NotImplemented() => new(501, "Rota ainda não implementada");

    internal JsonObject ToNode()
    {
        var fields = new JsonArray();
        foreach (var (field, message) in Fields) fields.Add(new JsonArray(field, message));
        return new() { ["status"] = Status, ["message"] = text, ["fields"] = fields, ["detail"] = Detail, ["retry_after"] = RetryAfter };
    }

    internal static ApiError From(JsonNode node)
    {
        var error = new ApiError((int?)node["status"] ?? 500, node["message"]?.ToString() ?? "", node["detail"]?.ToString() ?? "") { RetryAfter = (long?)node["retry_after"] };
        foreach (var f in node["fields"] as JsonArray ?? new()) error.Fields.Add((f![0]!.ToString(), f[1]!.ToString()));
        return error;
    }
}

/// <summary>A resposta de uma rota.</summary>
public sealed class ApiResponse
{
    internal readonly JsonObject Body;
    private readonly JsonObject headers = new();

    private ApiResponse(JsonObject body)
    {
        Body = body;
        body["headers"] = headers;
    }

    /// <summary>200 com o valor em JSON (um objeto anônimo, uma classe, um <c>JsonNode</c>...).</summary>
    public static ApiResponse Json(object? value) => new(new() { ["json"] = ApiContext.Node(value) });

    /// <summary>O 201 de um cadastro novo.</summary>
    public static ApiResponse Created(object? value) => Json(value).WithStatus(201);

    public static ApiResponse Text(string text) => new(new() { ["text"] = text });

    public static ApiResponse Bytes(string contentType, byte[] body) => new(new() { ["base64"] = Convert.ToBase64String(body), ["content_type"] = contentType });

    /// <summary>Um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar de onde
    /// parou.</summary>
    public static ApiResponse File(string path, string contentType = "") => new(new() { ["file"] = path, ["content_type"] = contentType });

    public static ApiResponse NoContent() => new(new());

    public ApiResponse WithStatus(int status)
    {
        Body["status"] = status;
        return this;
    }

    public ApiResponse WithHeader(string name, string value)
    {
        headers[name] = value;
        return this;
    }

    /// <summary>O navegador grava com este nome, em vez de abrir.</summary>
    public ApiResponse WithDownload(string name)
    {
        Body["download"] = name;
        return this;
    }
}

/// <summary>Quem chamou.</summary>
public sealed class ApiUser
{
    public ApiUser(object id, params string[] permissions)
    {
        Id = Convert.ToString(id, System.Globalization.CultureInfo.InvariantCulture) ?? "";
        Permissions = permissions.ToList();
    }

    public string Id { get; }
    public List<string> Permissions { get; }

    /// <summary>O que mais vai no token (a empresa, o nome).</summary>
    public JsonObject Claims { get; init; } = new();

    public bool Can(string permission) => Permissions.Contains(permission);

    internal JsonObject ToNode() => new() { ["id"] = Id, ["permissions"] = ApiContext.Node(Permissions), ["claims"] = Claims.DeepClone() };

    internal static ApiUser? From(JsonNode? node) => node is null ? null
        : new ApiUser(node["id"]!.ToString(), (node["permissions"] as JsonArray ?? new()).Select(p => p!.ToString()).ToArray()) { Claims = node["claims"]?.DeepClone() as JsonObject ?? new() };
}

/// <summary>O que o pedido trouxe para se identificar. <c>Kind</c>: <c>token</c> e <c>openid</c> (com o
/// <c>User</c> já conferido), <c>api_key</c> (a <c>Key</c>), <c>basic</c> (<c>Name</c> e
/// <c>Password</c>) ou <c>custom</c>.</summary>
public sealed record ApiCredentials(string Kind, ApiUser? User, string Provider, string Key, string Name, string Password);

/// <summary>Uma mensagem de uma rota que fica aberta.</summary>
public sealed class ApiMessage
{
    public ApiMessage(string text, string eventName = "", string id = "") => (Text, Event, Id) = (text, eventName, id);
    public ApiMessage(byte[] data) => Data = data;

    /// <summary>O texto (<c>null</c>: a mensagem é binária).</summary>
    public string? Text { get; }
    public byte[]? Data { get; }
    public string Event { get; } = "";
    public string Id { get; } = "";

    public static ApiMessage Json(object? value, string eventName = "", string id = "") => new(ApiContext.Node(value)?.ToJsonString() ?? "null", eventName, id);

    /// <summary>O JSON que chegou; um texto que não é JSON é um 400.</summary>
    public JsonNode? Read()
    {
        try { return JsonNode.Parse(Text ?? Encoding.UTF8.GetString(Data!)); }
        catch (JsonException) { throw ApiError.BadRequest("A mensagem não está no formato esperado"); }
    }

    /// <summary>Um <c>ApiMessage</c>, um texto, bytes ou um valor, que vai em JSON.</summary>
    internal static JsonObject From(object? value)
    {
        var message = value switch { ApiMessage m => m, string s => new ApiMessage(s), byte[] b => new ApiMessage(b), _ => Json(value) };
        var node = message.Data is { } data ? new JsonObject { ["base64"] = Convert.ToBase64String(data) } : new JsonObject { ["text"] = message.Text };
        node["event"] = message.Event;
        node["id"] = message.Id;
        return node;
    }
}

/// <summary>Quem está ligado num grupo, ou as conexões de um usuário.</summary>
public sealed class ApiSockets
{
    private readonly ApiContext ctx;
    private readonly string by, who;

    internal ApiSockets(ApiContext ctx, string by, string who) => (this.ctx, this.by, this.who) = (ctx, by, who);

    /// <summary>Manda a todos (um <c>ApiMessage</c>, um texto, bytes ou um valor, que vai em JSON).
    /// Devolve quantos.</summary>
    public int Send(object? message) => (int)ctx.Ask("sockets", new() { [by] = who, ["message"] = ApiMessage.From(message) })!;

    public int Count() => (int)ctx.Ask("sockets", new() { [by] = who })!;

    public void Close() => ctx.Ask("sockets", new() { [by] = who, ["close"] = true });
}

/// <summary>A conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com ela
/// depois, ponha-a num grupo (<c>Join</c>) e use o <c>ctx.Sockets</c>.</summary>
public sealed class ApiSocket
{
    private readonly ApiContext ctx;

    internal ApiSocket(ApiContext ctx, JsonNode value)
    {
        this.ctx = ctx;
        Id = value["id"]!.ToString();
        Groups = (value["groups"] as JsonArray ?? new()).Select(g => g!.ToString()).ToList();
    }

    public string Id { get; }

    /// <summary>Os grupos em que está.</summary>
    public IReadOnlyList<string> Groups { get; }

    public void Send(object? message) => ctx.Tell("send", new() { ["message"] = ApiMessage.From(message) });

    /// <summary>Entra num grupo. Confira antes se quem chama pode ver o assunto.</summary>
    public void Join(string group) => ctx.Tell("join", new() { ["group"] = group });

    public void Leave(string group) => ctx.Tell("leave", new() { ["group"] = group });

    public void Close() => ctx.Tell("close", new());
}

/// <summary>Um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um
/// caminho.</summary>
public sealed class ApiFile
{
    private readonly ApiContext ctx;
    private readonly string field;
    private readonly int index;

    internal ApiFile(ApiContext ctx, string field, int index, JsonNode value)
    {
        (this.ctx, this.field, this.index) = (ctx, field, index);
        Name = value["name"]?.ToString() ?? "";
        ContentType = value["content_type"]?.ToString() ?? "";
        Size = (long?)value["size"] ?? 0;
    }

    public string Name { get; }
    public string ContentType { get; }
    public long Size { get; }

    public byte[] Bytes() => ctx.Pieces("file", new() { ["name"] = field, ["index"] = index });

    /// <summary>Grava no disco, sem passar pela memória deste programa.</summary>
    public void Save(string path) => ctx.Ask("save_file", new() { ["name"] = field, ["index"] = index, ["path"] = path });
}

/// <summary>O banco da API (o <c>Database</c> do projeto), com o pool e o usuário nas triggers.</summary>
public sealed class ApiDb
{
    private static readonly JsonSerializerOptions Loose = new() { PropertyNameCaseInsensitive = true };
    private readonly ApiContext ctx;
    private readonly string name;

    internal ApiDb(ApiContext ctx, string name) => (this.ctx, this.name) = (ctx, name);

    private JsonObject Fields(string sql, object? values) => new() { ["db"] = name, ["sql"] = sql, ["params"] = ApiContext.Node(values) ?? new JsonObject() };

    /// <summary>As linhas: <c>db.Query("select * from x where id = :id", new { id = 3 })</c>.</summary>
    public List<JsonObject> Query(string sql, object? values = null)
    {
        var found = ctx.Ask("query", Fields(sql, values))!;
        var columns = (found["columns"] as JsonArray)!.Select(c => c!.ToString()).ToList();
        var rows = new List<JsonObject>();
        foreach (var row in (found["rows"] as JsonArray)!)
        {
            var one = new JsonObject();
            for (var i = 0; i < columns.Count; i++) one[columns[i]] = row![i]?.DeepClone();
            rows.Add(one);
        }
        return rows;
    }

    /// <summary>As linhas numa classe com os nomes das colunas (sem diferença de maiúsculas).</summary>
    public List<T> Query<T>(string sql, object? values = null) => Query(sql, values).Select(r => r.Deserialize<T>(Loose)!).ToList();

    /// <summary>A primeira linha, ou <c>null</c>.</summary>
    public JsonObject? First(string sql, object? values = null) => Query(sql, values).FirstOrDefault();

    public T? First<T>(string sql, object? values = null) where T : class => First(sql, values)?.Deserialize<T>(Loose);

    /// <summary>A primeira coluna da primeira linha, ou <c>null</c>: <c>(long?)db.Value("select count(*) from x")</c>.</summary>
    public JsonNode? Value(string sql, object? values = null)
        => ctx.Ask("query", Fields(sql, values))!["rows"] is JsonArray { Count: > 0 } rows ? rows[0]![0] : null;

    /// <summary>Roda um comando e devolve quantas linhas mudou.</summary>
    public long Execute(string sql, object? values = null) => (long)ctx.Ask("execute", Fields(sql, values))!;

    /// <summary>Tudo ou nada: confirma quando <paramref name="job"/> termina; uma exceção desfaz.</summary>
    public T Transaction<T>(Func<ApiDb, T> job)
    {
        ctx.Ask("begin", new() { ["db"] = name });
        T result;
        try { result = job(this); }
        catch
        {
            ctx.Ask("rollback");
            throw;
        }
        ctx.Ask("commit");
        return result;
    }

    public void Transaction(Action<ApiDb> job) => Transaction(db => { job(db); return 0; });
}

/// <summary>O pedido em volta dos parâmetros. Vale só dentro da função da rota.</summary>
public sealed class ApiContext
{
    private readonly Action<JsonObject> write;
    private readonly long number;
    private readonly System.Collections.Concurrent.BlockingCollection<JsonObject> answers = new();

    internal ApiContext(Action<JsonObject> write, long number, JsonNode value)
    {
        this.write = write;
        this.number = number;
        Method = value["method"]!.ToString();
        Path = value["path"]!.ToString();
        Route = value["route"]!.ToString();
        Query = value["query"]!.ToString();
        Remote = value["remote"]!.ToString();
        RequestId = value["request_id"]!.ToString();
        Headers = (value["headers"] as JsonObject ?? new()).ToDictionary(h => h.Key, h => h.Value?.ToString() ?? "");
        User = ApiUser.From(value["user"]);
    }

    public string Method { get; }
    public string Path { get; }

    /// <summary>O método e o caminho como no cadastro.</summary>
    public string Route { get; }
    public string Query { get; }

    /// <summary>Os cabeçalhos, com o nome em minúsculas.</summary>
    public IReadOnlyDictionary<string, string> Headers { get; }
    public string Remote { get; }
    public string RequestId { get; }

    /// <summary>Quem chamou (<c>null</c> numa rota pública).</summary>
    public ApiUser? User { get; }

    public string? Header(string name) => Headers.GetValueOrDefault(name.ToLowerInvariant());

    /// <summary>O valor como JSON, sem tirar o nó de quem já o tem.</summary>
    internal static JsonNode? Node(object? value) => value is JsonNode node ? node.DeepClone() : JsonSerializer.SerializeToNode(value);

    /// <summary>Um pedido ao servidor da API, pelo nome (docs/api.md tem a lista).</summary>
    public JsonNode? Ask(string op, JsonObject? fields = null)
    {
        JsonObject answer;
        lock (answers)
        {
            Write("api_ask", op, fields ?? new());
            answer = answers.Take();
        }
        if (answer["error"] is { } error) throw ApiError.From(error);
        return answer["result"];
    }

    internal void Tell(string op, JsonObject fields) => Write("api_tell", op, fields);

    private void Write(string cmd, string op, JsonObject fields)
    {
        fields["cmd"] = cmd;
        fields["api"] = number;
        fields["op"] = op;
        write(fields);
    }

    internal void Answer(JsonObject message) => answers.Add(message);

    internal byte[] Pieces(string op, JsonObject fields)
    {
        using var body = new MemoryStream();
        for (;;)
        {
            fields["offset"] = body.Length;
            var piece = Ask(op, (JsonObject)fields.DeepClone())!;
            body.Write(Convert.FromBase64String(piece["base64"]!.ToString()));
            if (!(bool)piece["more"]!) return body.ToArray();
        }
    }

    /// <summary>O corpo como veio.</summary>
    public byte[] Body() => Pieces("body", new());

    /// <summary>O próximo pedaço do corpo de uma rota com <c>stream_body</c> (vazio: acabou).</summary>
    public byte[] Read() => Convert.FromBase64String(Ask("read")!["base64"]!.ToString());

    /// <summary>Grava o corpo de uma rota com <c>stream_body</c> num arquivo e devolve o tamanho.</summary>
    public long SaveBody(string path) => (long)Ask("save_body", new() { ["path"] = path })!;

    /// <summary>O banco da API, ou outro <c>Database</c> pelo nome.</summary>
    public ApiDb Db(string name = "") => new(this, name);

    /// <summary>Uma transação do banco da API: <c>ctx.Transaction(db => { ... })</c>.</summary>
    public T Transaction<T>(Func<ApiDb, T> job) => Db().Transaction(job);

    public void Transaction(Action<ApiDb> job) => Db().Transaction(job);

    /// <summary>O JWT do usuário, para a resposta do login.</summary>
    public string IssueToken(ApiUser user) => Ask("issue_token", new() { ["user"] = user.ToNode() })!.ToString();

    /// <summary>Abre uma sessão: os tokens de acesso e de renovação, prontos para devolver.</summary>
    public JsonNode OpenSession(ApiUser user) => Ask("open_session", new() { ["user"] = user.ToNode() })!;

    /// <summary>Troca o token de renovação. <paramref name="check"/> recebe quem entrou e devolve o
    /// usuário como está agora, ou recusa com um <see cref="ApiError"/> (e a sessão fecha).</summary>
    public JsonNode RenewSession(string token, Func<ApiUser, ApiUser> check)
    {
        var found = ApiUser.From(Ask("renew_session", new() { ["token"] = token })!["check"])!;
        JsonObject answer;
        try { answer = new() { ["user"] = check(found).ToNode() }; }
        catch (ApiError e) { answer = new() { ["error"] = e.ToNode() }; }
        return Ask("checked", answer)!;
    }

    public void CloseSession() => Ask("close_session");

    /// <summary>Um pedido por vez com este nome, até o fim da função; ocupado, é um 409.</summary>
    public void Lock(string name) => Ask("lock", new() { ["name"] = name });

    /// <summary>Limpa as respostas guardadas com este nome (o <c>cache_names</c> das rotas).</summary>
    public void ClearCache(string name) => Ask("clear_cache", new() { ["name"] = name });

    /// <summary>Quem está ligado e entrou no grupo.</summary>
    public ApiSockets Sockets(string group) => new(this, "group", group);

    public ApiSockets UserSockets(string user) => new(this, "user", user);

    /// <summary>O que se guarda no lugar da senha.</summary>
    public string HashPassword(string password) => Ask("hash_password", new() { ["password"] = password })!.ToString();

    /// <summary>Confere a senha com o que foi guardado (<c>null</c>: não há usuário, e leva o mesmo
    /// tempo).</summary>
    public bool VerifyPassword(string password, string? stored) => (bool)Ask("verify_password", new() { ["password"] = password, ["hash"] = stored })!;
}

/// <summary>Um registro de um <c>ApiTable</c> prestes a ser gravado.</summary>
public sealed class ApiChange
{
    internal ApiChange(JsonNode value)
    {
        Table = value["table"]!.ToString();
        Kind = value["kind"]!.ToString();
        Key = value["key"]?.DeepClone() as JsonObject ?? new();
        Old = value["old"]?.DeepClone() as JsonObject ?? new();
        New = value["new"]?.DeepClone() as JsonObject ?? new();
    }

    public string Table { get; }

    /// <summary><c>insert</c>, <c>update</c> ou <c>delete</c>.</summary>
    public string Kind { get; }
    public JsonObject Key { get; }

    /// <summary>O registro como está no banco (vazio numa inclusão).</summary>
    public JsonObject Old { get; }

    /// <summary>O que vai ser gravado: a função muda, tira e acrescenta à vontade.</summary>
    public JsonObject New { get; }

    /// <summary>O valor da coluna depois de gravar.</summary>
    public JsonNode? Value(string column) => New.ContainsKey(column) ? New[column] : Old[column];
}

/// <summary>Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui.</summary>
public sealed class ApiValues
{
    private readonly ApiContext ctx;

    internal ApiValues(ApiContext ctx, JsonObject values) => (this.ctx, Values) = (ctx, values);

    public JsonObject Values { get; }

    public bool Has(string name) => Values[name] is not null;
    public string Text(string name) => Values[name]?.ToString() ?? "";
    public long Integer(string name) => Values[name]?.GetValue<long>() ?? 0;
    public double Number(string name) => Values[name]?.GetValue<double>() ?? 0;
    public bool Boolean(string name) => Values[name]?.GetValue<bool>() ?? false;
    public DateOnly Date(string name) => Has(name) ? DateOnly.ParseExact(Text(name)[..10], "yyyy-MM-dd", System.Globalization.CultureInfo.InvariantCulture) : default;
    public JsonArray List(string name) => Values[name]?.DeepClone() as JsonArray ?? new();
    public JsonObject Object(string name) => Values[name]?.DeepClone() as JsonObject ?? new();
    public List<ApiFile> Files(string name) => (Values[name] as JsonArray ?? new()).Select((v, i) => new ApiFile(ctx, name, i, v!)).ToList();
    public ApiFile File(string name) => Files(name)[0];
    /// <summary>Os campos de um objeto, para o tipo gerado dele (vazio: não veio).</summary>
    public ApiValues Fields(string name) => new(ctx, Values[name] as JsonObject ?? new());
    /// <summary>Os campos de cada objeto de uma lista (vazia: não veio).</summary>
    public List<ApiValues> FieldsList(string name) => (Values[name] as JsonArray ?? new()).Select(v => new ApiValues(ctx, v as JsonObject ?? new())).ToList();
}

/// <summary>Os pedidos da API: cada um numa thread, sem passar pela fila dos eventos.</summary>
internal sealed class ApiCalls
{
    private readonly Action<JsonObject> write;
    private readonly System.Collections.Concurrent.ConcurrentDictionary<long, ApiContext> calls = new();
    public readonly System.Collections.Concurrent.ConcurrentDictionary<string, Func<ApiContext, JsonObject, JsonObject>> Handlers = new();

    public ApiCalls(Action<JsonObject> write) => this.write = write;

    /// <summary><c>true</c>: a mensagem era da API.</summary>
    public bool Receive(JsonObject message)
    {
        var kind = message["event"]?.ToString();
        if (kind != "api" && kind != "api_answer") return false;
        var api = (long)message["api"]!;
        if (kind == "api_answer")
        {
            if (calls.TryGetValue(api, out var waiting)) waiting.Answer(message);
            return true;
        }
        var ctx = new ApiContext(write, api, message["context"]!);
        calls[api] = ctx;
        // Uma thread própria: o pool do .NET cresce devagar demais para funções que esperam.
        new Thread(() => Run(ctx, api, message)) { IsBackground = true }.Start();
        return true;
    }

    private void Run(ApiContext ctx, long api, JsonObject message)
    {
        JsonObject reply;
        var name = message["handler"]!.ToString();
        try
        {
            if (!Handlers.TryGetValue(name, out var handler)) throw new ApiError(501, "Rota ainda não implementada", $"a função {name} não existe no código");
            reply = handler(ctx, message);
        }
        catch (ApiError e) { reply = new() { ["error"] = e.ToNode() }; }
        catch (Exception e) { reply = new() { ["error"] = new ApiError(500, "", $"{name}: {e}").ToNode() }; }
        calls.TryRemove(api, out _);
        reply["cmd"] = "api_reply";
        reply["api"] = api;
        write(reply);
    }

    /// <summary>A tela saiu: quem espera uma resposta desiste.</summary>
    public void Close()
    {
        foreach (var ctx in calls.Values) ctx.Answer(new() { ["error"] = new ApiError(503, "", "o servidor fechou").ToNode() });
    }
}
