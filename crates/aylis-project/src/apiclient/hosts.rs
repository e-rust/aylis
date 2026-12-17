//! O cliente de uma API nas linguagens que falam com a tela pelo protocolo: Python, C#, Java, Go, C++
//! e Free Pascal. O código gerado só junta os valores de cada rota: quem monta o pedido e o manda é o
//! Aylis, pelo `HttpClient` do form (o comando `api_call`), e a base comum de cada linguagem está no
//! cliente do protocolo dela (`clients/`, o `ApiBase`).
//!
//! Em todas, o que a rota exige é argumento, e o que é opcional fica junto: argumentos com nome no
//! Python e no C#, e um `...Options` no último argumento nas outras.

use serde_json::Value;

use super::{Body, Client, Field, Group, Input, Kind, Operation, Place, Reply, Ty, TypeDef, camel, pascal};

/// A marca de um arquivo que é da geração (e que ela pode apagar).
pub(crate) const MARK: &str = "Gerado pela IDE do Aylis a cada \"Gerar código\": não edite.";

const TITLE: &str = "o cliente da API, com uma função por rota.";

/// Os argumentos que o código gerado acrescenta aos da rota, e os nomes que ele usa.
const OWN: &str = "socket events file options content parts api reply self";

/// Um texto entre aspas, com o escape do JSON (vale nas cinco linguagens que usam aspas duplas).
fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

/// O nome, com `_` no fim se for uma palavra da linguagem ou um nome que o código gerado usa.
pub(crate) fn free(name: String, words: &str) -> String {
    if words.split_whitespace().any(|w| w == name) { name + "_" } else { name }
}

/// Os tipos de um grupo levam o nome dele na frente (dois módulos podem ter um `listar`), e os
/// repetidos viram o primeiro igual.
fn named(ty: &Ty, group: &Group, prefix: &str) -> Ty {
    match ty {
        Ty::Named(n) => {
            let same = group.types.iter().find_map(|d| match d {
                TypeDef::Alias(name, other) if name == n => Some(other),
                _ => None,
            });
            Ty::Named(format!("{prefix}{}", same.unwrap_or(n)))
        }
        Ty::List(of) if **of == Ty::Date => Ty::List(Box::new(Ty::Text)),
        Ty::List(of) => Ty::List(Box::new(named(of, group, prefix))),
        other => other.clone(),
    }
}

struct Arg<'a> {
    input: &'a Input,
    ty: Ty,
}

/// Uma rota pronta para escrever: os argumentos obrigatórios, os opcionais e a resposta.
struct Call<'a> {
    c: &'a Operation,
    required: Vec<Arg<'a>>,
    optional: Vec<Arg<'a>>,
    reply: Reply,
    /// O tipo dos opcionais (`AnexosListarOptions`).
    options: String,
}

struct Type {
    name: String,
    fields: Vec<(Field, Ty)>,
}

struct Prepared<'a> {
    group: &'a Group,
    prefix: String,
    calls: Vec<Call<'a>>,
    types: Vec<Type>,
}

fn prepare(client: &Client) -> Vec<Prepared<'_>> {
    client
        .groups
        .iter()
        .map(|group| {
            let prefix = pascal(&group.name);
            let args = |c: &'_ Operation, required: bool| -> Vec<(usize, Ty)> { c.params.iter().enumerate().filter(|(_, p)| p.required == required).map(|(i, p)| (i, named(&p.ty, group, &prefix))).collect() };
            let calls = group
                .calls
                .iter()
                .map(|c| Call {
                    c,
                    required: args(c, true).into_iter().map(|(i, ty)| Arg { input: &c.params[i], ty }).collect(),
                    optional: args(c, false).into_iter().map(|(i, ty)| Arg { input: &c.params[i], ty }).collect(),
                    reply: match &c.reply {
                        Reply::Json(ty) => Reply::Json(named(ty, group, &prefix)),
                        other => other.clone(),
                    },
                    options: format!("{prefix}{}Options", pascal(&c.name)),
                })
                .collect();
            let types = group
                .types
                .iter()
                .filter_map(|d| match d {
                    TypeDef::Struct(name, fields) => Some(Type { name: format!("{prefix}{name}"), fields: fields.iter().map(|f| (f.clone(), named(&f.ty, group, &prefix))).collect() }),
                    TypeDef::Alias(..) => None,
                })
                .collect();
            Prepared { group, prefix, calls, types }
        })
        .collect()
}

/// Uma parte do pedido: uma lista de valores com nome (`query`, `fields`...) ou um valor só.
enum Part {
    Values(&'static str, Vec<(String, String)>),
    One(&'static str, String),
}

impl Call<'_> {
    /// As partes do pedido, com o valor de cada argumento escrito por `value` (que recebe se ele é
    /// opcional) e o corpo em bytes por `bytes`.
    fn parts(&self, value: impl Fn(&Arg<'_>, bool) -> String, bytes: &str) -> Vec<Part> {
        let of = |place: Place| -> Vec<(String, String)> {
            let all = self.required.iter().map(|a| (a, false)).chain(self.optional.iter().map(|a| (a, true)));
            all.filter(|(a, _)| a.input.place == place).map(|(a, optional)| (a.input.wire.clone(), value(a, optional))).collect()
        };
        let named = [("path_values", Place::Path), ("query", Place::Query), ("headers", Place::Header)];
        let mut out: Vec<Part> = named.into_iter().map(|(k, p)| (k, of(p))).filter(|(_, v)| !v.is_empty()).map(|(k, v)| Part::Values(k, v)).collect();
        match self.c.body {
            Body::Fields => out.push(Part::Values("fields", of(Place::Body))),
            Body::Form => {
                // O `files` vai também vazio: é ele que diz que o corpo é um formulário.
                let is_file = |wire: &str| self.c.params.iter().any(|p| p.place == Place::Body && p.wire == wire && p.ty.is_file());
                let (files, fields): (Vec<_>, Vec<_>) = of(Place::Body).into_iter().partition(|(wire, _)| is_file(wire));
                out.push(Part::Values("files", files));
                out.push(Part::Values("fields", fields));
            }
            Body::Whole => out.extend(of(Place::Body).pop().map(|(_, v)| Part::One("json", v))),
            Body::Bytes => {
                out.push(Part::One("body", bytes.to_string()));
                out.push(Part::One("content_type", quoted(&self.c.content_type)));
            }
            Body::None => {}
        }
        out
    }

    /// As funções da rota: ela e, se cabe, a que grava a resposta num arquivo (`true`).
    fn forms(&self, group: &Group) -> Vec<bool> {
        let saves = self.c.kind == Kind::Request && self.reply == Reply::Raw && self.c.method == "GET" && !group.calls.iter().any(|o| o.name == format!("{}_to", self.c.name));
        if saves { vec![false, true] } else { vec![false] }
    }

    /// O que a função faz, em linhas.
    fn about(&self, save: bool) -> Vec<String> {
        let mut out = vec![if self.c.summary.is_empty() { self.c.label() } else { format!("{} ({})", self.c.summary, self.c.label()) }];
        if self.c.deprecated {
            out.push("A API marcou esta rota como obsoleta.".into());
        }
        match self.c.kind {
            Kind::WebSocket => out.push("Liga o WebSocketClient nesta rota: as mensagens chegam no on_message dele.".into()),
            Kind::Events => out.push("Liga o EventStreamClient nesta rota: os eventos chegam no on_event dele, e ele volta sozinho se a conexão cair.".into()),
            Kind::Request if save => out.push("Grava a resposta no arquivo, aos poucos, sem guardá-la na memória.".into()),
            Kind::Request => {}
        }
        let args = self.required.iter().chain(&self.optional).filter(|a| !a.input.about.is_empty());
        out.extend(args.map(|a| format!("{}: {}", a.input.field, a.input.about)));
        out
    }
}

// ---------------------------------------------------------------------------
// Python

pub(crate) const PYTHON_WORDS: &str = "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with datetime Any";

fn py_doc(indent: &str, lines: &[String]) -> String {
    let clean = |l: &String| l.replace('\\', "\\\\").replace("\"\"\"", "'''");
    match lines {
        [one] if !one.ends_with('"') => format!("{indent}\"\"\"{}\"\"\"\n", clean(one)),
        _ => format!("{indent}\"\"\"{}\n{indent}\"\"\"\n", lines.iter().map(clean).collect::<Vec<_>>().join(&format!("\n{indent}"))),
    }
}

pub(super) fn python(client: &Client) -> String {
    fn ty(t: &Ty) -> String {
        match t {
            Ty::Text => "str".into(),
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Date => "datetime.date".into(),
            Ty::Any => "Any".into(),
            Ty::File => "ApiUpload".into(),
            Ty::List(of) => format!("list[{}]", ty(of)),
            Ty::Named(n) => n.clone(),
        }
    }
    fn read(t: &Ty, e: &str) -> String {
        match t {
            Ty::Text | Ty::Date => format!("{e} or \"\""),
            Ty::Int => format!("{e} or 0"),
            Ty::Float => format!("{e} or 0.0"),
            Ty::Bool => format!("{e} or False"),
            Ty::Any | Ty::File => e.into(),
            Ty::List(of) if matches!(**of, Ty::Named(_) | Ty::List(_)) => format!("[{} for one in {e} or []]", read(of, "one")),
            Ty::List(_) => format!("{e} or []"),
            Ty::Named(n) => format!("{n}._read({e})"),
        }
    }
    fn write(t: &Ty, e: &str, optional: bool) -> String {
        let some = |text: String| if optional { format!("None if {e} is None else {text}") } else { text };
        match t {
            Ty::Date => format!("self._api._date({e})"),
            Ty::List(of) if matches!(**of, Ty::Named(_) | Ty::List(_) | Ty::File) => some(format!("[{} for one in {e}]", write(of, "one", false))),
            Ty::Named(_) | Ty::File => some(format!("{e}._write()")),
            _ => e.into(),
        }
    }
    let name = |field: &str| free(field.to_string(), &format!("{PYTHON_WORDS} {OWN}"));
    let api = pascal(&client.name);
    let groups = prepare(client);
    let fields: String = groups.iter().map(|g| format!("        #: {}\n        self.{} = {}Routes(self)\n", g.group.title, free(g.group.name.clone(), PYTHON_WORDS), g.prefix)).collect();
    let mut sign = String::new();
    if let Some(key) = &client.key_header {
        sign.push_str(&format!("\n    def sign_in_with_key(self, key: str) -> None:\n        \"\"\"Manda a chave de API em todos os pedidos.\"\"\"\n        self._credential({}, value=key)\n", quoted(key)));
    }
    if client.basic {
        sign.push_str("\n    def sign_in_with_password(self, user: str, password: str) -> None:\n        \"\"\"Manda o usuário e a senha em todos os pedidos.\"\"\"\n        self._credential(\"Authorization\", user=user, password=password)\n");
    }
    let mut out = format!(
        "{}\nfrom __future__ import annotations\n\nimport datetime  # noqa: F401\nfrom dataclasses import dataclass\nfrom typing import Any  # noqa: F401\n\nfrom aylis_client import ApiBase, ApiReply, ApiUpload, AylisComponent  # noqa: F401\n\n#: Onde a API atende, segundo a documentação dela.\nORIGIN = {}\n\n\nclass {api}(ApiBase):\n    \"\"\"Os pedidos vão pelo HttpClient do form: {api}(frmX.httpApi).\"\"\"\n\n    def __init__(self, http: AylisComponent):\n        super().__init__(http, {})\n{fields}{sign}",
        py_doc("", &[format!("{}: {TITLE}", client.title), MARK.into()]),
        quoted(&client.origin),
        client.key_header.as_ref().map_or("None".into(), |k| quoted(k)),
    );
    for g in &groups {
        out.push_str(&format!("\n\nclass {}Routes:\n{}\n    def __init__(self, api: {api}):\n        self._api = api\n", g.prefix, py_doc("    ", std::slice::from_ref(&g.group.title))));
        for call in &g.calls {
            for save in call.forms(g.group) {
                let mut args = vec!["self".to_string()];
                match call.c.kind {
                    Kind::WebSocket => args.push("socket: AylisComponent".into()),
                    Kind::Events => args.push("events: AylisComponent".into()),
                    Kind::Request => {}
                }
                args.extend(call.required.iter().map(|a| format!("{}: {}", name(&a.input.field), ty(&a.ty))));
                args.extend((call.c.body == Body::Bytes).then(|| "content: bytes".to_string()));
                args.extend(save.then(|| "file: str".to_string()));
                if !call.optional.is_empty() {
                    args.push("*".into());
                    args.extend(call.optional.iter().map(|a| format!("{}: {} | None = None", name(&a.input.field), ty(&a.ty))));
                }
                let parts: String = call
                    .parts(|a, optional| write(&a.ty, &name(&a.input.field), optional), "self._api._bytes(content)")
                    .iter()
                    .map(|p| match p {
                        Part::Values(k, v) => format!(", {k}={{{}}}", v.iter().map(|(w, e)| format!("{}: {e}", quoted(w))).collect::<Vec<_>>().join(", ")),
                        Part::One(k, v) => format!(", {k}={v}"),
                    })
                    .collect();
                let (method, path) = (quoted(call.c.method), quoted(&call.c.path));
                let (result, body) = match (call.c.kind, &call.reply) {
                    (Kind::WebSocket, _) => ("None".into(), format!("self._api._socket(socket, {path}{parts})")),
                    (Kind::Events, _) => ("None".into(), format!("self._api._events(events, {path}{parts})")),
                    _ if save => ("str".into(), format!("return self._api._save({method}, {path}, file{parts})")),
                    (_, Reply::Done) => ("None".into(), format!("self._api._done({method}, {path}{parts})")),
                    (_, Reply::Raw) => ("ApiReply".into(), format!("return self._api._raw({method}, {path}{parts})")),
                    (_, Reply::Json(t)) => (ty(t), format!("reply = self._api._json({method}, {path}{parts})\n        return {}", read(t, "reply"))),
                };
                out.push_str(&format!("\n    def {}{}({}) -> {result}:\n{}        {body}\n", free(call.c.name.clone(), PYTHON_WORDS), if save { "_to" } else { "" }, args.join(", "), py_doc("        ", &call.about(save))));
            }
        }
        for t in &g.types {
            // Os que têm valor padrão vêm depois.
            let mut sorted: Vec<_> = t.fields.iter().collect();
            sorted.sort_by_key(|(f, _)| f.optional);
            let fields: String = sorted.iter().map(|(f, t)| format!("    {}: {}\n", name(&f.ident), if f.optional { format!("{} | None = None", ty(t)) } else { ty(t) })).collect();
            let reads: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let e = format!("v.get({})", quoted(&f.wire));
                    let value = match t {
                        Ty::Named(_) | Ty::List(_) if f.optional => format!("None if {e} is None else {}", read(t, &e)),
                        _ if f.optional => e,
                        _ => read(t, &e),
                    };
                    format!("            {}={value},\n", name(&f.ident))
                })
                .collect();
            let writes: String = t.fields.iter().map(|(f, t)| format!("            {}: {},\n", quoted(&f.wire), write(t, &format!("self.{}", name(&f.ident)), f.optional))).collect();
            out.push_str(&format!("\n\n@dataclass\nclass {0}:\n{fields}\n    @staticmethod\n    def _read(v: Any) -> {0}:\n        v = v or {{}}\n        return {0}(\n{reads}        )\n\n    def _write(self) -> dict[str, Any]:\n        return ApiBase._compact({{\n{writes}        }})\n", t.name));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// C#

pub(crate) const CSHARP_WORDS: &str = "abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while v one";
const CSHARP_MEMBERS: &str = "Equals ToString GetType GetHashCode MemberwiseClone Finalize Read Write";

fn cs_doc(indent: &str, lines: &[String]) -> String {
    let clean = |l: &String| l.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("{indent}/// <summary>{}</summary>\n", lines.iter().map(clean).collect::<Vec<_>>().join(&format!("<br/>\n{indent}/// ")))
}

pub(super) fn csharp(client: &Client) -> String {
    fn ty(t: &Ty) -> String {
        match t {
            Ty::Text => "string".into(),
            Ty::Int => "long".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Date => "DateOnly".into(),
            Ty::Any => "JsonNode?".into(),
            Ty::File => "ApiUpload".into(),
            Ty::List(of) => format!("List<{}>", ty(of)),
            Ty::Named(n) => n.clone(),
        }
    }
    fn maybe(t: &Ty) -> String {
        if *t == Ty::Any { ty(t) } else { ty(t) + "?" }
    }
    fn read(t: &Ty, e: &str) -> String {
        match t {
            Ty::Text | Ty::Date => format!("ReadText({e})"),
            Ty::Int => format!("ReadInt({e})"),
            Ty::Float => format!("ReadFloat({e})"),
            Ty::Bool => format!("ReadBool({e})"),
            Ty::Any | Ty::File => format!("{e}?.DeepClone()"),
            Ty::List(of) => format!("ReadList({e}, one => {})", read(of, "one")),
            Ty::Named(n) => format!("{n}.Read({e})"),
        }
    }
    fn write(t: &Ty, e: &str) -> String {
        match t {
            Ty::Date => format!("WriteDate({e})"),
            Ty::Any => format!("{e}?.DeepClone()"),
            Ty::List(of) => format!("WriteList({e}, one => {})", write(of, "one")),
            Ty::Named(_) | Ty::File => format!("{e}?.Write()"),
            _ => e.into(),
        }
    }
    let name = |field: &str| free(camel(field), &format!("{CSHARP_WORDS} {OWN}"));
    let api = pascal(&client.name);
    let groups = prepare(client);
    // Um membro não pode ter o nome da própria classe.
    let names = |g: &Prepared<'_>| if g.prefix == api { (format!("{}Routes", g.prefix), format!("{}Group", g.prefix)) } else { (g.prefix.clone(), format!("{}Routes", g.prefix)) };
    let mut body = String::new();
    let mut made = String::new();
    for g in &groups {
        let (property, class) = names(g);
        made.push_str(&format!("        {property} = new(this);\n"));
        body.push_str(&format!("\n{}    public {class} {property} {{ get; }}\n", cs_doc("    ", std::slice::from_ref(&g.group.title))));
    }
    if let Some(key) = &client.key_header {
        body.push_str(&format!("\n    /// <summary>Manda a chave de API em todos os pedidos.</summary>\n    public void SignInWithKey(string key) => Credential({}, key);\n", quoted(key)));
    }
    if client.basic {
        body.push_str("\n    /// <summary>Manda o usuário e a senha em todos os pedidos.</summary>\n    public void SignInWithPassword(string user, string password) => PasswordCredential(user, password);\n");
    }
    for g in &groups {
        let (_, class) = names(g);
        body.push_str(&format!("\n{}    public sealed class {class}\n    {{\n        private readonly {api} api;\n\n        internal {class}({api} api) => this.api = api;\n", cs_doc("    ", std::slice::from_ref(&g.group.title))));
        for call in &g.calls {
            for save in call.forms(g.group) {
                let mut args: Vec<String> = Vec::new();
                match call.c.kind {
                    Kind::WebSocket => args.push("AylisComponent socket".into()),
                    Kind::Events => args.push("AylisComponent events".into()),
                    Kind::Request => {}
                }
                args.extend(call.required.iter().map(|a| format!("{} {}", ty(&a.ty), name(&a.input.field))));
                args.extend((call.c.body == Body::Bytes).then(|| "byte[] content".to_string()));
                args.extend(save.then(|| "string file".to_string()));
                args.extend(call.optional.iter().map(|a| format!("{} {} = null", maybe(&a.ty), name(&a.input.field))));
                let parts: Vec<String> = call
                    .parts(|a, _| write(&a.ty, &name(&a.input.field)), "Convert.ToBase64String(content)")
                    .iter()
                    .map(|p| match p {
                        Part::Values(k, v) => format!("[\"{k}\"] = new JsonObject {{ {} }}", v.iter().map(|(w, e)| format!("[{}] = {e}", quoted(w))).collect::<Vec<_>>().join(", ")),
                        Part::One(k, v) => format!("[\"{k}\"] = {v}"),
                    })
                    .collect();
                let parts = if parts.is_empty() { "new()".to_string() } else { format!("new() {{ {} }}", parts.join(", ")) };
                let (method, path) = (quoted(call.c.method), quoted(&call.c.path));
                let (result, code) = match (call.c.kind, &call.reply) {
                    (Kind::WebSocket, _) => ("void".into(), format!("api.OpenSocket(socket, {path}, {parts})")),
                    (Kind::Events, _) => ("void".into(), format!("api.OpenEvents(events, {path}, {parts})")),
                    _ if save => ("string".into(), format!("api.CallSave({method}, {path}, file, {parts})")),
                    (_, Reply::Done) => ("void".into(), format!("api.CallDone({method}, {path}, {parts})")),
                    (_, Reply::Raw) => ("ApiReply".into(), format!("api.CallRaw({method}, {path}, {parts})")),
                    (_, Reply::Json(t)) => (ty(t), read(t, &format!("api.CallJson({method}, {path}, {parts})"))),
                };
                let own = free(pascal(&call.c.name), &format!("{CSHARP_MEMBERS} {class}"));
                body.push_str(&format!("\n{}        public {result} {own}{}({}) =>\n            {code};\n", cs_doc("        ", &call.about(save)), if save { "To" } else { "" }, args.join(", ")));
            }
        }
        body.push_str("    }\n");
        for t in &g.types {
            let own = |f: &Field| free(pascal(&f.ident), &format!("{CSHARP_MEMBERS} {}", t.name));
            let fields: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let start = match t {
                        _ if f.optional => "",
                        Ty::Text | Ty::Date => " = \"\";",
                        Ty::List(_) | Ty::Named(_) => " = new();",
                        _ => "",
                    };
                    format!("        public {} {} {{ get; set; }}{start}\n", if f.optional { maybe(t) } else { ty(t) }, own(f))
                })
                .collect();
            let reads: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let e = format!("v?[{}]", quoted(&f.wire));
                    let value = if f.optional && *t != Ty::Any { format!("{e} is null ? null : {}", read(t, &e)) } else { read(t, &e) };
                    format!("            {} = {value},\n", own(f))
                })
                .collect();
            let writes: String = t.fields.iter().map(|(f, t)| format!("            [{}] = {},\n", quoted(&f.wire), write(t, &own(f)))).collect();
            body.push_str(&format!("\n    public sealed class {0}\n    {{\n{fields}\n        internal static {0} Read(JsonNode? v) => new()\n        {{\n{reads}        }};\n\n        internal JsonObject Write() => Compact(new()\n        {{\n{writes}        }});\n    }}\n", t.name));
        }
    }
    format!(
        "// {title}: {TITLE}\n// {MARK}\n\n#nullable enable\n\nusing System.Text.Json.Nodes;\nusing AylisClient;\n\nnamespace App.Clients;\n\n/// <summary>Os pedidos vão pelo HttpClient do form: <c>new {api}(FrmX.httpApi)</c>.</summary>\npublic sealed class {api} : ApiBase\n{{\n    /// <summary>Onde a API atende, segundo a documentação dela.</summary>\n    public const string Origin = {origin};\n\n    public {api}(AylisComponent http) : base(http, {key})\n    {{\n{made}    }}\n{body}}}\n",
        title = client.title,
        origin = quoted(&client.origin),
        key = client.key_header.as_ref().map_or("null".into(), |k| quoted(k)),
    )
}

// ---------------------------------------------------------------------------
// Java

pub(crate) const JAVA_WORDS: &str = "abstract assert boolean break byte case catch char class const continue default do double else enum extends final finally float for goto if implements import instanceof int interface long native new package private protected public return short static strictfp super switch synchronized this throw throws transient try void volatile while true false null var v m";
const JAVA_METHODS: &str = "wait notify notifyAll getClass hashCode toString equals clone finalize";

fn java_doc(indent: &str, lines: &[String]) -> String {
    // O `\u` vale também dentro de um comentário.
    let clean = |l: &&String| l.replace('\\', "\\\\").replace('&', "&amp;").replace('<', "&lt;").replace('@', "&#64;");
    let lines: Vec<String> = lines.iter().filter(|l| !l.is_empty()).map(|l| clean(&l)).collect();
    if lines.is_empty() { String::new() } else { format!("{indent}/** {} */\n", lines.join(&format!("<br>\n{indent} *  "))) }
}

pub(super) fn java(client: &Client) -> String {
    fn boxed(t: &Ty) -> String {
        match t {
            Ty::Text => "String".into(),
            Ty::Int => "Long".into(),
            Ty::Float => "Double".into(),
            Ty::Bool => "Boolean".into(),
            Ty::Date => "LocalDate".into(),
            Ty::Any => "Object".into(),
            Ty::File => "ApiUpload".into(),
            Ty::List(of) => format!("List<{}>", boxed(of)),
            Ty::Named(n) => n.clone(),
        }
    }
    fn ty(t: &Ty) -> String {
        match t {
            Ty::Int => "long".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "boolean".into(),
            other => boxed(other),
        }
    }
    /// A função que lê o tipo (para as listas e os opcionais).
    fn reader(t: &Ty) -> String {
        match t {
            Ty::Text | Ty::Date => "one -> readText(one)".into(),
            Ty::Int => "one -> readInt(one)".into(),
            Ty::Float => "one -> readFloat(one)".into(),
            Ty::Bool => "one -> readBool(one)".into(),
            Ty::Any | Ty::File => "one -> one".into(),
            Ty::List(of) => format!("list -> readList(list, {})", reader(of)),
            Ty::Named(n) => format!("{n}::read"),
        }
    }
    fn read(t: &Ty, e: &str) -> String {
        match t {
            Ty::Text | Ty::Date => format!("readText({e})"),
            Ty::Int => format!("readInt({e})"),
            Ty::Float => format!("readFloat({e})"),
            Ty::Bool => format!("readBool({e})"),
            Ty::Any | Ty::File => e.into(),
            Ty::List(of) => format!("readList({e}, {})", reader(of)),
            Ty::Named(n) => format!("{n}.read({e})"),
        }
    }
    fn write(t: &Ty, e: &str, optional: bool) -> String {
        match t {
            Ty::Date => format!("writeDate({e})"),
            Ty::List(of) => match &**of {
                Ty::Named(n) => format!("writeList({e}, {n}::write)"),
                Ty::File => format!("writeList({e}, ApiUpload::write)"),
                Ty::List(inner) => format!("writeList({e}, list -> {})", write(&Ty::List(inner.clone()), "list", false)),
                _ => e.into(),
            },
            Ty::Named(_) | Ty::File if optional => format!("{e} == null ? null : {e}.write()"),
            Ty::Named(_) | Ty::File => format!("{e}.write()"),
            _ => e.into(),
        }
    }
    let name = |field: &str| free(camel(field), &format!("{JAVA_WORDS} {OWN}"));
    let list = |args: &[(String, String)]| args.iter().map(|(t, n)| format!("{t} {n}")).collect::<Vec<_>>().join(", ");
    let api = pascal(&client.name);
    let groups = prepare(client);
    let mut fields = String::new();
    let mut body = String::new();
    if let Some(key) = &client.key_header {
        body.push_str(&format!("\n    /** Manda a chave de API em todos os pedidos. */\n    public void signInWithKey(String key) {{\n        credential({}, key);\n    }}\n", quoted(key)));
    }
    if client.basic {
        body.push_str("\n    /** Manda o usuário e a senha em todos os pedidos. */\n    public void signInWithPassword(String user, String password) {\n        passwordCredential(user, password);\n    }\n");
    }
    for g in &groups {
        let title = java_doc("    ", std::slice::from_ref(&g.group.title));
        fields.push_str(&format!("{title}    public final {0}Routes {1} = new {0}Routes(this);\n", g.prefix, free(camel(&g.group.name), JAVA_WORDS)));
        body.push_str(&format!("\n{title}    public static final class {0}Routes {{\n        private final {api} api;\n\n        {0}Routes({api} api) {{\n            this.api = api;\n        }}\n", g.prefix));
        for call in &g.calls {
            for save in call.forms(g.group) {
                let mut args: Vec<(String, String)> = Vec::new();
                match call.c.kind {
                    Kind::WebSocket => args.push(("Aylis.AylisComponent".into(), "socket".into())),
                    Kind::Events => args.push(("Aylis.AylisComponent".into(), "events".into())),
                    Kind::Request => {}
                }
                args.extend(call.required.iter().map(|a| (ty(&a.ty), name(&a.input.field))));
                args.extend((call.c.body == Body::Bytes).then(|| ("byte[]".to_string(), "content".to_string())));
                args.extend(save.then(|| ("String".to_string(), "file".to_string())));
                let value = |a: &Arg<'_>, optional: bool| {
                    let n = name(&a.input.field);
                    write(&a.ty, &if optional { format!("options.{n}") } else { n }, optional)
                };
                let parts: Vec<String> = call
                    .parts(value, "writeBytes(content)")
                    .iter()
                    .map(|p| match p {
                        Part::Values(k, v) => format!("\"{k}\", Aylis.obj({})", v.iter().map(|(w, e)| format!("{}, {e}", quoted(w))).collect::<Vec<_>>().join(", ")),
                        Part::One(k, v) => format!("\"{k}\", {v}"),
                    })
                    .collect();
                let parts = format!("Aylis.obj({})", parts.join(", "));
                let (method, path) = (quoted(call.c.method), quoted(&call.c.path));
                let (result, code) = match (call.c.kind, &call.reply) {
                    (Kind::WebSocket, _) => ("void".into(), format!("api.openSocket(socket, {path}, {parts})")),
                    (Kind::Events, _) => ("void".into(), format!("api.openEvents(events, {path}, {parts})")),
                    _ if save => ("String".into(), format!("api.callSave({method}, {path}, file, {parts})")),
                    (_, Reply::Done) => ("void".into(), format!("api.callDone({method}, {path}, {parts})")),
                    (_, Reply::Raw) => ("ApiReply".into(), format!("api.callRaw({method}, {path}, {parts})")),
                    (_, Reply::Json(t)) => (ty(t), read(t, &format!("api.callJson({method}, {path}, {parts})"))),
                };
                let give = if result == "void" { "" } else { "return " };
                let own = format!("{}{}", free(camel(&call.c.name), &format!("{JAVA_WORDS} {JAVA_METHODS}")), if save { "To" } else { "" });
                let doc = java_doc("        ", &call.about(save));
                if !call.optional.is_empty() {
                    let given: String = args.iter().map(|(_, n)| format!("{n}, ")).collect();
                    body.push_str(&format!("\n{doc}        public {result} {own}({}) {{\n            {give}{own}({given}new {}());\n        }}\n", list(&args), call.options));
                    args.push((call.options.clone(), "options".into()));
                }
                body.push_str(&format!("\n{doc}        public {result} {own}({}) {{\n            {give}{code};\n        }}\n", list(&args)));
            }
        }
        body.push_str("    }\n");
        for call in g.calls.iter().filter(|c| !c.optional.is_empty()) {
            let o = &call.options;
            let fields: String = call.optional.iter().map(|a| format!("{}        public {} {};\n", java_doc("        ", std::slice::from_ref(&a.input.about)), boxed(&a.ty), name(&a.input.field))).collect();
            let setters: String = call.optional.iter().map(|a| format!("\n        public {o} {0}({1} v) {{\n            {0} = v;\n            return this;\n        }}\n", name(&a.input.field), boxed(&a.ty))).collect();
            let about = java_doc("    ", &[format!("Os opcionais de {}: o que fica sem valor não vai.", call.c.label())]);
            body.push_str(&format!("\n{about}    public static final class {o} {{\n{fields}{setters}    }}\n"));
        }
        for t in &g.types {
            let fields: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let start = match t {
                        _ if f.optional => String::new(),
                        Ty::Text | Ty::Date => " = \"\"".into(),
                        Ty::List(_) => " = new ArrayList<>()".into(),
                        Ty::Named(n) => format!(" = new {n}()"),
                        _ => String::new(),
                    };
                    format!("        public {} {}{start};\n", if f.optional { boxed(t) } else { ty(t) }, name(&f.ident))
                })
                .collect();
            let reads: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let e = format!("m.get({})", quoted(&f.wire));
                    let value = if f.optional && *t != Ty::Any { format!("orNull({e}, {})", reader(t)) } else { read(t, &e) };
                    format!("            made.{} = {value};\n", name(&f.ident))
                })
                .collect();
            let writes = t.fields.iter().map(|(f, t)| format!("{}, {}", quoted(&f.wire), write(t, &name(&f.ident), f.optional))).collect::<Vec<_>>().join(", ");
            body.push_str(&format!("\n    public static final class {0} {{\n{fields}\n        static {0} read(Object v) {{\n            Map<?, ?> m = v instanceof Map<?, ?> given ? given : Map.of();\n            {0} made = new {0}();\n{reads}            return made;\n        }}\n\n        Map<String, Object> write() {{\n            return compact(Aylis.obj({writes}));\n        }}\n    }}\n", t.name));
        }
    }
    format!(
        "// {title}: {TITLE}\n// {MARK}\n\npackage clients;\n\nimport dev.aylis.ApiBase;\nimport dev.aylis.ApiReply;\nimport dev.aylis.ApiUpload;\nimport dev.aylis.Aylis;\nimport java.time.LocalDate;\nimport java.util.ArrayList;\nimport java.util.List;\nimport java.util.Map;\n\n/** Os pedidos vão pelo HttpClient do form: {{@code new {api}(frmX.httpApi)}}. */\n@SuppressWarnings(\"unused\")\npublic final class {api} extends ApiBase {{\n    /** Onde a API atende, segundo a documentação dela. */\n    public static final String ORIGIN = {origin};\n\n{fields}\n    public {api}(Aylis.AylisComponent http) {{\n        super(http, {key});\n    }}\n{body}}}\n",
        title = client.title.replace('\\', "\\\\"),
        origin = quoted(&client.origin),
        key = client.key_header.as_ref().map_or("null".into(), |k| quoted(k)),
    )
}

// ---------------------------------------------------------------------------
// Go

pub(crate) const GO_WORDS: &str = "break default func interface select case defer go map struct chan else goto package switch const fallthrough if range type continue for import return var aylis time out err r nil";

fn go_doc(indent: &str, lines: &[String]) -> String {
    lines.iter().filter(|l| !l.is_empty()).map(|l| format!("{indent}// {l}\n")).collect()
}

pub(super) fn go(client: &Client) -> String {
    fn ty(t: &Ty) -> String {
        match t {
            Ty::Text => "string".into(),
            Ty::Int => "int64".into(),
            Ty::Float => "float64".into(),
            Ty::Bool => "bool".into(),
            Ty::Date => "time.Time".into(),
            Ty::Any => "any".into(),
            Ty::File => "aylis.ApiUpload".into(),
            Ty::List(of) => format!("[]{}", ty(of)),
            Ty::Named(n) => n.clone(),
        }
    }
    /// Um opcional: um ponteiro, menos no que já pode ficar sem valor.
    fn maybe(t: &Ty) -> String {
        if matches!(t, Ty::Any | Ty::List(_)) { ty(t) } else { format!("*{}", ty(t)) }
    }
    let name = |field: &str| free(camel(field), &format!("{GO_WORDS} {OWN}"));
    let api = &client.name;
    let groups = prepare(client);
    let mut body = String::new();
    let (mut fields, mut made) = (String::new(), String::new());
    for g in &groups {
        fields.push_str(&format!("{}\t{1} {1}Routes\n", go_doc("\t", std::slice::from_ref(&g.group.title)), g.prefix));
        made.push_str(&format!("\t\t{0}: {0}Routes{{base}},\n", g.prefix));
    }
    if let Some(key) = &client.key_header {
        body.push_str(&format!("\n// SignInWithKey manda a chave de API em todos os pedidos.\nfunc (c Client) SignInWithKey(key string) error {{\n\treturn c.Credential(aylis.M{{\"header\": {}, \"value\": key}})\n}}\n", quoted(key)));
    }
    if client.basic {
        body.push_str("\n// SignInWithPassword manda o usuário e a senha em todos os pedidos.\nfunc (c Client) SignInWithPassword(user, password string) error {\n\treturn c.Credential(aylis.M{\"user\": user, \"password\": password})\n}\n");
    }
    for g in &groups {
        body.push_str(&format!("\n// {0}Routes: {1}\ntype {0}Routes struct{{ base aylis.ApiBase }}\n", g.prefix, g.group.title));
        for call in &g.calls {
            for save in call.forms(g.group) {
                let mut args: Vec<String> = Vec::new();
                match call.c.kind {
                    Kind::WebSocket => args.push("socket aylis.Ref".into()),
                    Kind::Events => args.push("events aylis.Ref".into()),
                    Kind::Request => {}
                }
                args.extend(call.required.iter().map(|a| format!("{} {}", name(&a.input.field), ty(&a.ty))));
                args.extend((call.c.body == Body::Bytes).then(|| "content []byte".to_string()));
                args.extend(save.then(|| "file string".to_string()));
                args.extend((!call.optional.is_empty()).then(|| format!("options {}", call.options)));
                let value = |a: &Arg<'_>, optional: bool| {
                    let e = if optional { format!("options.{}", pascal(&a.input.field)) } else { name(&a.input.field) };
                    if a.ty == Ty::Date { format!("aylis.ApiDate({}{e})", if optional { "" } else { "&" }) } else { e }
                };
                let parts: Vec<String> = call
                    .parts(value, "content")
                    .iter()
                    .map(|p| match p {
                        Part::Values(k, v) => format!("\"{k}\": aylis.M{{{}}}", v.iter().map(|(w, e)| format!("{}: {e}", quoted(w))).collect::<Vec<_>>().join(", ")),
                        // Um `[]byte` vira base64 no JSON do Go.
                        Part::One(k, v) => format!("\"{k}\": {v}"),
                    })
                    .collect();
                let parts = format!("aylis.M{{{}}}", parts.join(", "));
                let (method, path) = (quoted(call.c.method), quoted(&call.c.path));
                let (result, code) = match (call.c.kind, &call.reply) {
                    (Kind::WebSocket, _) => ("error".into(), format!("return r.base.OpenSocket(socket, {path}, {parts})")),
                    (Kind::Events, _) => ("error".into(), format!("return r.base.OpenEvents(events, {path}, {parts})")),
                    _ if save => ("(string, error)".into(), format!("return r.base.CallSave({method}, {path}, file, {parts})")),
                    (_, Reply::Done) => ("error".into(), format!("_, err := r.base.Call({method}, {path}, {parts})\n\treturn err")),
                    (_, Reply::Raw) => ("(aylis.ApiReply, error)".into(), format!("return r.base.CallRaw({method}, {path}, {parts})")),
                    (_, Reply::Json(t)) => (format!("(out {}, err error)", ty(t)), format!("err = r.base.CallJSON({method}, {path}, {parts}, &out)\n\treturn")),
                };
                let own = format!("{}{}", pascal(&call.c.name), if save { "To" } else { "" });
                let mut doc = call.about(save);
                doc[0] = format!("{own}: {}", doc[0]);
                body.push_str(&format!("\n{}func (r {}Routes) {own}({}) {result} {{\n\t{code}\n}}\n", go_doc("", &doc), g.prefix, args.join(", ")));
            }
        }
        for call in g.calls.iter().filter(|c| !c.optional.is_empty()) {
            let fields: String = call.optional.iter().map(|a| format!("{}\t{} {}\n", go_doc("\t", std::slice::from_ref(&a.input.about)), pascal(&a.input.field), maybe(&a.ty))).collect();
            body.push_str(&format!("\n// {0} são os opcionais de {1}: o que fica nil não vai (veja aylis.Opt).\ntype {0} struct {{\n{fields}}}\n", call.options, call.c.label()));
        }
        for t in &g.types {
            let tag = |f: &Field| quoted(&format!("{}{}", f.wire.replace('`', ""), if f.optional { ",omitempty" } else { "" }));
            let fields: String = t.fields.iter().map(|(f, t)| format!("\t{} {} `json:{}`\n", pascal(&f.ident), if f.optional { maybe(t) } else { ty(t) }, tag(f))).collect();
            body.push_str(&format!("\n// {0} é um tipo da API.\ntype {0} struct {{\n{fields}}}\n", t.name));
        }
    }
    let imports = if body.contains("time.Time") { "import (\n\t\"time\"\n\n\t\"aylis.dev/cliente/aylis\"\n)" } else { "import \"aylis.dev/cliente/aylis\"" };
    format!(
        "// Package {api} é de {title}: {TITLE}\n// {MARK}\npackage {api}\n\n{imports}\n\n// Origin é onde a API atende, segundo a documentação dela.\nconst Origin = {origin}\n\n// Client manda os pedidos pelo HttpClient do form.\ntype Client struct {{\n\taylis.ApiBase\n{fields}}}\n\n// New cria o cliente: {api}.New(app, frmX.HttpApi).\nfunc New(app *aylis.Aylis, http aylis.Ref) Client {{\n\tbase := aylis.ApiBase{{App: app, HTTP: http, KeyHeader: {key}}}\n\treturn Client{{\n\t\tApiBase: base,\n{made}\t}}\n}}\n{body}",
        title = client.title,
        origin = quoted(&client.origin),
        key = quoted(client.key_header.as_deref().unwrap_or_default()),
    )
}

// ---------------------------------------------------------------------------
// C++

pub(crate) const CPP_WORDS: &str = "alignas alignof and asm auto bool break case catch char class concept const constexpr continue decltype default delete do double else enum explicit export extern false float for friend goto if inline int long mutable namespace new noexcept not nullptr operator or private protected public register requires return short signed sizeof static struct switch template this throw true try typedef typeid typename union unsigned using virtual void volatile wchar_t while xor std aylis out v";

pub(super) fn cpp(client: &Client) -> String {
    fn ty(t: &Ty) -> String {
        match t {
            Ty::Text | Ty::Date => "std::string".into(),
            Ty::Int => "long long".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Any => "aylis::Json".into(),
            Ty::File => "aylis::ApiUpload".into(),
            Ty::List(of) => format!("std::vector<{}>", ty(of)),
            Ty::Named(n) => n.clone(),
        }
    }
    fn maybe(t: &Ty) -> String {
        format!("std::optional<{}>", ty(t))
    }
    fn arg(t: &Ty) -> String {
        if matches!(t, Ty::Int | Ty::Float | Ty::Bool) { ty(t) } else { format!("const {}&", ty(t)) }
    }
    // Uma barra no fim da linha emendaria a de baixo no comentário.
    let doc = |indent: &str, lines: &[String]| -> String { lines.iter().filter(|l| !l.is_empty()).map(|l| format!("{indent}/// {}\n", l.trim_end_matches('\\'))).collect() };
    let name = |field: &str| free(field.to_string(), &format!("{CPP_WORDS} {OWN}"));
    let api = pascal(&client.name);
    let groups = prepare(client);
    let mut body = String::new();
    for g in &groups {
        for t in &g.types {
            let start = |t: &Ty| match t {
                Ty::Int | Ty::Float => " = 0",
                Ty::Bool => " = false",
                _ => "",
            };
            let fields: String = t.fields.iter().map(|(f, t)| if f.optional { format!("    {} {};\n", maybe(t), name(&f.ident)) } else { format!("    {} {}{};\n", ty(t), name(&f.ident), start(t)) }).collect();
            let reads: String = t.fields.iter().map(|(f, t)| format!("        out.{} = aylis::api_read<{}>(v[{}]);\n", name(&f.ident), if f.optional { maybe(t) } else { ty(t) }, quoted(&f.wire))).collect();
            let writes: String = t.fields.iter().map(|(f, _)| format!("        {}out.set({}, aylis::api_write({}));\n", if f.optional { format!("if ({}) ", name(&f.ident)) } else { String::new() }, quoted(&f.wire), name(&f.ident))).collect();
            body.push_str(&format!("\nstruct {0} {{\n{fields}\n    static {0} read_(const aylis::Json& v) {{\n        {0} out;\n{reads}        return out;\n    }}\n    aylis::Json write_() const {{\n        aylis::Json out = aylis::Json::object();\n{writes}        return out;\n    }}\n}};\n", t.name));
        }
        for call in g.calls.iter().filter(|c| !c.optional.is_empty()) {
            let fields: String = call.optional.iter().map(|a| format!("{}    {} {};\n", doc("    ", std::slice::from_ref(&a.input.about)), maybe(&a.ty), name(&a.input.field))).collect();
            body.push_str(&format!("\n/// Os opcionais de {}: o que fica vazio não vai.\nstruct {} {{\n{fields}}};\n", call.c.label(), call.options));
        }
        body.push_str(&format!("\n{}class {1}Routes {{\npublic:\n    explicit {1}Routes(aylis::ApiBase base) : base_(std::move(base)) {{}}\n", doc("", std::slice::from_ref(&g.group.title)), g.prefix));
        for call in &g.calls {
            for save in call.forms(g.group) {
                let mut args: Vec<String> = Vec::new();
                match call.c.kind {
                    Kind::WebSocket => args.push("const aylis::Component& socket".into()),
                    Kind::Events => args.push("const aylis::Component& events".into()),
                    Kind::Request => {}
                }
                args.extend(call.required.iter().map(|a| format!("{} {}", arg(&a.ty), name(&a.input.field))));
                args.extend((call.c.body == Body::Bytes).then(|| "const std::string& content".to_string()));
                args.extend(save.then(|| "const std::string& file".to_string()));
                args.extend((!call.optional.is_empty()).then(|| format!("const {}& options = {{}}", call.options)));
                let value = |a: &Arg<'_>, optional: bool| format!("aylis::api_write({}{})", if optional { "options." } else { "" }, name(&a.input.field));
                let parts: String = call
                    .parts(value, "aylis::api_base64(content)")
                    .iter()
                    .map(|p| match p {
                        Part::Values(k, v) => format!("        parts.set(\"{k}\", aylis::Json::object({{{}}}));\n", v.iter().map(|(w, e)| format!("{{{}, {e}}}", quoted(w))).collect::<Vec<_>>().join(", ")),
                        Part::One(k, v) => format!("        parts.set(\"{k}\", {v});\n"),
                    })
                    .collect();
                let (method, path) = (quoted(call.c.method), quoted(&call.c.path));
                let (result, code) = match (call.c.kind, &call.reply) {
                    (Kind::WebSocket, _) => ("void".into(), format!("base_.open_socket(socket, {path}, std::move(parts))")),
                    (Kind::Events, _) => ("void".into(), format!("base_.open_events(events, {path}, std::move(parts))")),
                    _ if save => ("std::string".into(), format!("return base_.call_save({method}, {path}, file, std::move(parts))")),
                    (_, Reply::Done) => ("void".into(), format!("base_.call_done({method}, {path}, std::move(parts))")),
                    (_, Reply::Raw) => ("aylis::ApiReply".into(), format!("return base_.call_raw({method}, {path}, std::move(parts))")),
                    (_, Reply::Json(t)) => (ty(t), format!("return base_.call_json<{}>({method}, {path}, std::move(parts))", ty(t))),
                };
                body.push_str(&format!("\n{}    {result} {}{}({}) const {{\n        aylis::Json parts = aylis::Json::object();\n{parts}        {code};\n    }}\n", doc("    ", &call.about(save)), free(call.c.name.clone(), CPP_WORDS), if save { "_to" } else { "" }, args.join(", ")));
            }
        }
        body.push_str("\nprivate:\n    aylis::ApiBase base_;\n};\n");
    }
    let fields: String = groups.iter().map(|g| format!("{}    {}Routes {}{{*this}};\n", doc("    ", std::slice::from_ref(&g.group.title)), g.prefix, free(g.group.name.clone(), CPP_WORDS))).collect();
    let mut sign = String::new();
    if let Some(key) = &client.key_header {
        sign.push_str(&format!("\n    /// Manda a chave de API em todos os pedidos.\n    void sign_in_with_key(const std::string& key) const {{ credential({{{{\"header\", {}}}, {{\"value\", key}}}}); }}\n", quoted(key)));
    }
    if client.basic {
        sign.push_str("\n    /// Manda o usuário e a senha em todos os pedidos.\n    void sign_in_with_password(const std::string& user, const std::string& password) const { credential({{\"user\", user}, {\"password\", password}}); }\n");
    }
    format!(
        "// {title}: {TITLE}\n// {MARK}\n\n#pragma once\n\n#include <optional>\n#include <string>\n#include <utility>\n#include <vector>\n\n#include \"../aylis.hpp\"\n\nnamespace clients {{\nnamespace {own} {{\n\n/// Onde a API atende, segundo a documentação dela.\ninline constexpr const char* origin = {origin};\n{body}\n/// Os pedidos vão pelo HttpClient do form: `{api} api(httpApi);`.\nclass {api} : public aylis::ApiBase {{\npublic:\n    explicit {api}(const aylis::Component& http) : aylis::ApiBase(http, {key}) {{}}\n{sign}\n{fields}}};\n\n}}  // namespace {own}\n}}  // namespace clients\n",
        title = client.title.trim_end_matches('\\'),
        own = client.name,
        origin = quoted(&client.origin),
        key = quoted(client.key_header.as_deref().unwrap_or_default()),
    )
}

// ---------------------------------------------------------------------------
// Free Pascal

pub(crate) const PASCAL_WORDS: &str = "and array as begin case class const constructor destructor div do downto else end except exports external finalization finally for function goto if implementation in inherited initialization inline interface is label mod nil not object of on operator or out packed procedure program property raise record repeat resourcestring set shl shr string then threadvar to try type unit until uses var while with xor base result self";

/// O nome da unit: o da API solto seria o de uma unit do app.
pub(super) fn pascal_unit(name: &str) -> String {
    format!("api_{name}")
}

/// Um texto do Pascal.
fn pas_text(value: &str) -> String {
    format!("'{}'", value.chars().filter(|c| !c.is_control()).collect::<String>().replace('\'', "''"))
}

/// Um nome do Pascal, que não diferencia maiúsculas.
fn pas_name(name: &str) -> String {
    let name = pascal(name);
    if PASCAL_WORDS.split_whitespace().any(|w| name.eq_ignore_ascii_case(w)) { name + "_" } else { name }
}

/// Uma lista de listas, ou de JSON livre, fica no texto do JSON.
fn pas_loose(t: &Ty) -> bool {
    matches!(t, Ty::Any) || matches!(t, Ty::List(of) if matches!(**of, Ty::Any | Ty::List(_)))
}

/// Um opcional simples é um `Variant`: sem valor (ou `Null`) para o que não tem.
fn pas_simple(t: &Ty) -> bool {
    matches!(t, Ty::Text | Ty::Int | Ty::Float | Ty::Bool | Ty::Date)
}

fn pas_type(t: &Ty) -> String {
    match t {
        t if pas_loose(t) => "string".into(),
        Ty::Int => "Int64".into(),
        Ty::Float => "Double".into(),
        Ty::Bool => "Boolean".into(),
        Ty::Date => "TDateTime".into(),
        Ty::File => "TApiUpload".into(),
        Ty::List(of) => match &**of {
            Ty::Int => "TApiInts".into(),
            Ty::Float => "TApiFloats".into(),
            Ty::Bool => "TApiBools".into(),
            Ty::File => "TApiUploads".into(),
            Ty::Named(n) => format!("T{n}Array"),
            _ => "TApiStrings".into(),
        },
        Ty::Named(n) => format!("T{n}"),
        _ => "string".into(),
    }
}

fn pas_read(t: &Ty, e: &str) -> String {
    let read = match t {
        t if pas_loose(t) => "ApiAny".into(),
        Ty::Int => "ApiInt".into(),
        Ty::Float => "ApiFloat".into(),
        Ty::Bool => "ApiBool".into(),
        Ty::List(of) => match &**of {
            Ty::Int => "ApiInts".into(),
            Ty::Float => "ApiFloats".into(),
            Ty::Bool => "ApiBools".into(),
            Ty::Named(n) => format!("Read{n}Array"),
            _ => "ApiStrings".into(),
        },
        Ty::Named(n) => format!("Read{n}"),
        _ => "ApiText".to_string(),
    };
    format!("{read}({e})")
}

fn pas_write(t: &Ty, e: &str, optional: bool) -> String {
    let write = match t {
        t if pas_loose(t) => "ApiParse".into(),
        t if optional && pas_simple(t) => "ApiOptional".into(),
        Ty::Date => "ApiDate".into(),
        Ty::File => "ApiUploadJson".into(),
        Ty::List(of) if **of == Ty::File => "ApiUploadsJson".into(),
        Ty::Named(n) => format!("Write{n}"),
        Ty::List(of) => match &**of {
            Ty::Named(n) => format!("Write{n}Array"),
            _ => "ApiJson".into(),
        },
        _ => "ApiJson".to_string(),
    };
    format!("{write}({e})")
}

fn pas_field(f: &str, t: &Ty, optional: bool) -> String {
    let name = pas_name(f);
    match t {
        t if optional && pas_simple(t) => format!("    {name}: Variant;\n"),
        Ty::Named(_) if optional => format!("    Has{name}: Boolean;\n    {name}: {};\n", pas_type(t)),
        _ => format!("    {name}: {};\n", pas_type(t)),
    }
}

/// A linha que acrescenta um valor ao objeto `into` (o opcional sem valor fica de fora).
fn pas_add(into: &str, wire: &str, f: &str, t: &Ty, from: &str, optional: bool) -> String {
    let name = format!("{from}{}", pas_name(f));
    let line = format!("  ApiPut({into}, {}, {});\n", pas_text(wire), pas_write(t, &name, optional));
    match t {
        Ty::Named(_) if optional => format!("  if {from}Has{} then\n  {line}", pas_name(f)),
        Ty::List(_) if optional && !pas_loose(t) => format!("  if Length({name}) > 0 then\n  {line}"),
        _ => line,
    }
}

pub(super) fn free_pascal(client: &Client) -> String {
    let api = pascal(&client.name);
    let groups = prepare(client);
    let (mut types, mut heads, mut code) = (String::new(), String::new(), String::new());
    for g in &groups {
        for t in &g.types {
            let n = &t.name;
            types.push_str(&format!("\n  T{n} = record\n{}  end;\n  T{n}Array = array of T{n};\n", t.fields.iter().map(|(f, t)| pas_field(&f.ident, t, f.optional)).collect::<String>()));
            heads.push_str(&format!("function Read{n}(Data: TJSONData): T{n}; forward;\nfunction Read{n}Array(Data: TJSONData): T{n}Array; forward;\nfunction Write{n}(const Value: T{n}): TJSONData; forward;\nfunction Write{n}Array(const Value: T{n}Array): TJSONData; forward;\n"));
            let reads: String = t
                .fields
                .iter()
                .map(|(f, t)| {
                    let (name, e) = (pas_name(&f.ident), format!("ApiFind(Data, {})", pas_text(&f.wire)));
                    match t {
                        t if f.optional && pas_simple(t) => format!("  Result.{name} := ApiValue({e});\n"),
                        Ty::Named(_) if f.optional => format!("  Result.Has{name} := {e} <> nil;\n  Result.{name} := {};\n", pas_read(t, &e)),
                        _ => format!("  Result.{name} := {};\n", pas_read(t, &e)),
                    }
                })
                .collect();
            let writes: String = t.fields.iter().map(|(f, t)| pas_add("Fields", &f.wire, &f.ident, t, "Value.", f.optional)).collect();
            code.push_str(&format!(
                "\nfunction Read{n}(Data: TJSONData): T{n};\nbegin\n  Result := Default(T{n});\n{reads}end;\n\n\
                 function Read{n}Array(Data: TJSONData): T{n}Array;\nvar\n  I: Integer;\nbegin\n  Result := nil;\n  if not (Data is TJSONArray) then\n    Exit;\n  SetLength(Result, Data.Count);\n  for I := 0 to Data.Count - 1 do\n    Result[I] := Read{n}(Data.Items[I]);\nend;\n\n\
                 function Write{n}(const Value: T{n}): TJSONData;\nvar\n  Fields: TJSONObject;\nbegin\n  Fields := TJSONObject.Create;\n{writes}  Result := Fields;\nend;\n\n\
                 function Write{n}Array(const Value: T{n}Array): TJSONData;\nvar\n  I: Integer;\nbegin\n  Result := TJSONArray.Create;\n  for I := 0 to High(Value) do\n    TJSONArray(Result).Add(Write{n}(Value[I]));\nend;\n"
            ));
        }
        for call in g.calls.iter().filter(|c| !c.optional.is_empty()) {
            let fields: String = call.optional.iter().map(|a| format!("{}{}", if a.input.about.is_empty() { String::new() } else { format!("    // {}\n", a.input.about) }, pas_field(&a.input.field, &a.ty, true))).collect();
            types.push_str(&format!("\n  // Os opcionais de {}: o que fica sem valor não vai.\n  T{} = record\n{fields}  end;\n", call.c.label(), call.options));
        }
        let mut methods = String::new();
        for call in &g.calls {
            for save in call.forms(g.group) {
                let (about, own, body) = pas_call(call, &g.prefix, save);
                methods.push_str(&about);
                methods.push_str(&own);
                code.push_str(&body);
            }
        }
        types.push_str(&format!("\n  // {}\n  T{}Routes = record\n    Base: TApiBase;\n{methods}  end;\n", g.group.title, g.prefix));
    }
    let fields: String = groups.iter().map(|g| format!("    // {}\n    {}: T{}Routes;\n", g.group.title, pas_name(&g.group.name), g.prefix)).collect();
    let made: String = groups.iter().map(|g| format!("  Result.{}.Base := Result.Base;\n", pas_name(&g.group.name))).collect();
    let mut sign = String::new();
    let mut sign_code = format!("\nprocedure T{api}.SignIn(const Token: string);\nbegin\n  Base.SignIn(Token);\nend;\n\nprocedure T{api}.SignOut;\nbegin\n  Base.SignOut;\nend;\n");
    if let Some(key) = &client.key_header {
        sign.push_str("    // Manda a chave de API em todos os pedidos.\n    procedure SignInWithKey(const Key: string);\n");
        sign_code.push_str(&format!("\nprocedure T{api}.SignInWithKey(const Key: string);\nbegin\n  Base.Credential({}, Key);\nend;\n", pas_text(key)));
    }
    if client.basic {
        sign.push_str("    // Manda o usuário e a senha em todos os pedidos.\n    procedure SignInWithPassword(const User, Password: string);\n");
        sign_code.push_str(&format!("\nprocedure T{api}.SignInWithPassword(const User, Password: string);\nbegin\n  Base.PasswordCredential(User, Password);\nend;\n"));
    }
    format!(
        "// {title}: {TITLE}\n// {MARK}\nunit {unit};\n\n{{$mode objfpc}}{{$H+}}{{$modeswitch advancedrecords}}\n\ninterface\n\nuses\n  SysUtils, Variants, fpjson, aylis;\n\nconst\n  // Onde a API atende, segundo a documentação dela.\n  {api}Origin = {origin};\n\ntype{types}\n  // Os pedidos vão pelo HttpClient do form: Api := {api}Api(httpApi). É um record: nada a liberar.\n  T{api} = record\n    Base: TApiBase;\n{fields}    // Manda o token em todos os pedidos deste HttpClient.\n    procedure SignIn(const Token: string);\n    // Esquece a credencial.\n    procedure SignOut;\n{sign}  end;\n\nfunction {api}Api(Http: TAylisComponent): T{api};\n\nimplementation\n\n{heads}{code}{sign_code}\nfunction {api}Api(Http: TAylisComponent): T{api};\nbegin\n  Result := Default(T{api});\n  Result.Base.Http := Http;\n  Result.Base.KeyHeader := {key};\n{made}end;\n\nend.\n",
        title = client.title,
        unit = pascal_unit(&client.name),
        origin = pas_text(&client.origin),
        key = pas_text(client.key_header.as_deref().unwrap_or_default()),
    )
}

/// Uma rota: o comentário, a declaração no record e o corpo.
fn pas_call(call: &Call<'_>, prefix: &str, save: bool) -> (String, String, String) {
    let argument = |a: &Arg<'_>| format!("A{}", pascal(&a.input.field));
    let mut args: Vec<String> = Vec::new();
    match call.c.kind {
        Kind::WebSocket => args.push("Socket: TAylisComponent".into()),
        Kind::Events => args.push("Events: TAylisComponent".into()),
        Kind::Request => {}
    }
    for a in &call.required {
        let by = if matches!(a.ty, Ty::Int | Ty::Float | Ty::Bool | Ty::Date) { "" } else { "const " };
        args.push(format!("{by}{}: {}", argument(a), pas_type(&a.ty)));
    }
    args.extend((call.c.body == Body::Bytes).then(|| "const Content: TBytes".to_string()));
    args.extend(save.then(|| "const FileName: string".to_string()));

    let mut build = String::new();
    for (key, place) in [("path_values", Place::Path), ("query", Place::Query), ("headers", Place::Header), ("files", Place::Body), ("fields", Place::Body)] {
        let wanted = match key {
            "files" => call.c.body == Body::Form,
            "fields" => matches!(call.c.body, Body::Fields | Body::Form),
            _ => true,
        };
        if !wanted {
            continue;
        }
        let here = |a: &&Arg<'_>| a.input.place == place && (place != Place::Body || a.ty.is_file() == (key == "files"));
        let required = call.required.iter().filter(here).map(|a| format!("  ApiPut(Values, {}, {});\n", pas_text(&a.input.wire), pas_write(&a.ty, &argument(a), false)));
        let optional = call.optional.iter().filter(here).map(|a| pas_add("Values", &a.input.wire, &a.input.field, &a.ty, "Options.", true));
        let list: String = required.chain(optional).collect();
        if !list.is_empty() {
            build.push_str(&format!("  Values := TJSONObject.Create;\n{list}  Parts.Add('{key}', Values);\n"));
        }
    }
    match (call.c.body, call.required.iter().find(|a| a.input.place == Place::Body)) {
        (Body::Whole, Some(a)) => build.push_str(&format!("  Parts.Add('json', {});\n", pas_write(&a.ty, &argument(a), false))),
        (Body::Bytes, _) => build.push_str(&format!("  Parts.Add('body', ApiBytes(Content));\n  Parts.Add('content_type', {});\n", pas_text(&call.c.content_type))),
        _ => {}
    }

    let mut locals = format!("  Parts{}: TJSONObject;\n", if build.contains("Values :=") { ", Values" } else { "" });
    let (method, path) = (pas_text(call.c.method), pas_text(&call.c.path));
    let (result, run) = match (call.c.kind, &call.reply) {
        (Kind::WebSocket, _) => (None, format!("  Base.OpenSocket(Socket, {path}, Parts);\n")),
        (Kind::Events, _) => (None, format!("  Base.OpenEvents(Events, {path}, Parts);\n")),
        _ if save => (Some("string".to_string()), format!("  Result := Base.CallSave({method}, {path}, FileName, Parts);\n")),
        (_, Reply::Done) => (None, format!("  Base.CallDone({method}, {path}, Parts);\n")),
        (_, Reply::Raw) => (Some("TApiReply".into()), format!("  Result := Base.CallRaw({method}, {path}, Parts);\n")),
        (_, Reply::Json(t)) => {
            locals.push_str("  Got: TJSONData;\n");
            (Some(pas_type(t)), format!("  Got := Base.CallJson({method}, {path}, Parts);\n  try\n    Result := {};\n  finally\n    Got.Free;\n  end;\n", pas_read(t, "Got")))
        }
    };
    let kind = if result.is_some() { "function" } else { "procedure" };
    let returns = result.as_ref().map_or(String::new(), |r| format!(": {r}"));
    let name = format!("{}{}", pas_name(&call.c.name), if save { "To" } else { "" });
    let head = |owner: &str, args: &[String]| format!("{kind} {owner}{name}{}{returns};", if args.is_empty() { String::new() } else { format!("({})", args.join("; ")) });
    let owner = format!("T{prefix}Routes.");
    let about: String = call.about(save).iter().map(|l| format!("    // {l}\n")).collect();
    let (mut own, mut code) = (String::new(), String::new());
    let mut more = "";
    if !call.optional.is_empty() {
        // Sem os opcionais.
        more = " overload;";
        let given: String = args.iter().map(|a| format!("{}, ", a.trim_start_matches("const ").split(':').next().unwrap_or_default())).collect();
        own.push_str(&format!("    {}{more}\n", head("", &args)));
        code.push_str(&format!("\n{}\nbegin\n  {}{name}({given}Default(T{}));\nend;\n", head(&owner, &args), if result.is_some() { "Result := " } else { "" }, call.options));
        args.push(format!("const Options: T{}", call.options));
    }
    own.push_str(&format!("    {}{more}\n", head("", &args)));
    code.push_str(&format!("\n{}\nvar\n{locals}begin\n  Parts := TJSONObject.Create;\n{build}{run}end;\n", head(&owner, &args)));
    (about, own, code)
}
