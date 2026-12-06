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

    private JsonObject? Read()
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
            var reply = Read() ?? throw new AylisException("a tela foi fechada");
            if (reply["id"] is JsonValue v && v.TryGetValue<int>(out var got) && got == id)
            {
                if (reply["error"] is JsonNode error) throw new AylisException(error.ToString());
                return reply["result"];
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
