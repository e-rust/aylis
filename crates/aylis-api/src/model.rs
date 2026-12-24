//! O cadastro das rotas sem o servidor: o que os componentes guardam, lido também direto do JSON
//! dos DataModules, e a conferência (a mesma ao ligar o servidor, ao gerar código e na IDE).

use std::collections::{BTreeMap, HashMap, HashSet};

use aylis_core::{Date, PropEnum};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ApiAuthModes;
pub use crate::crud::{Table, TableJob, TableRoute, tables_of};

/// Um enum de propriedade; o padrão é a primeira variante.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $(#[$fdoc:meta])* $first:ident = $ftext:literal, $( $(#[$vdoc:meta])* $variant:ident = $text:literal ),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub enum $name {
            $(#[$fdoc])*
            #[default]
            $first,
            $( $(#[$vdoc])* $variant ),*
        }

        impl PropEnum for $name {
            const NAMES: &'static [&'static str] = &[$ftext, $($text),*];
            fn from_index(index: usize) -> Option<Self> {
                [Self::$first, $(Self::$variant),*].get(index).copied()
            }
            fn index(self) -> usize {
                self as usize
            }
        }
    };
}

choices! {
    /// Como uma rota conversa com quem chama.
    ApiRouteKind {
        /// Um pedido e uma resposta.
        Request = "request",
        /// Uma conexão que fica aberta, com mensagens nos dois sentidos (um chat, a edição em conjunto).
        WebSocket = "websocket",
        /// Uma conexão que fica aberta, só do servidor para quem chama (SSE: avisar a tela).
        Events = "events",
    }
}

impl ParamType {
    /// Chega num formulário (`multipart/form-data`), e não em JSON.
    pub fn is_file(self) -> bool {
        matches!(self, Self::File | Self::Files)
    }
}

impl ApiRouteKind {
    /// A conexão fica aberta depois da resposta.
    pub fn is_live(self) -> bool {
        self != Self::Request
    }

    /// As letras da lista de rotas, no lugar do método.
    pub fn label(self, method: ApiMethod) -> &'static str {
        match self {
            Self::Request => method.verb(),
            Self::WebSocket => "WS",
            Self::Events => "SSE",
        }
    }
}

/// O fim do nome das funções de uma rota WebSocket que recebem a mensagem e o fim da conexão
/// (`conversar_message`, `conversar_close`), ao lado da que a abre (`conversar`).
pub const MESSAGE_SUFFIX: &str = "_message";
pub const CLOSE_SUFFIX: &str = "_close";

choices! {
    /// O método HTTP de uma rota.
    ApiMethod { Get = "get", Post = "post", Put = "put", Patch = "patch", Delete = "delete" }
}

impl ApiMethod {
    /// Como vai no HTTP (`GET`).
    pub fn verb(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }

    /// O pedido leva corpo.
    pub fn has_body(self) -> bool {
        matches!(self, Self::Post | Self::Put | Self::Patch)
    }
}

choices! {
    /// Quem pode chamar uma rota.
    ApiAccess {
        /// Só quem se identificou (pelo `auth` do servidor).
        Authenticated = "authenticated",
        /// Qualquer um (o login, a consulta de status).
        Public = "public",
    }
}

choices! {
    /// Uma opção que o módulo ou o parâmetro pode tomar do de cima (o servidor, o módulo) ou
    /// decidir por si.
    ApiInherit {
        /// Como o de cima diz.
        Inherit = "inherit",
        /// Ligada aqui, diga o de cima o que disser.
        Yes = "yes",
        /// Desligada aqui.
        No = "no",
    }
}

impl ApiInherit {
    /// O valor que vale, dado o de cima.
    pub fn resolve(self, above: bool) -> bool {
        match self {
            ApiInherit::Inherit => above,
            ApiInherit::Yes => true,
            ApiInherit::No => false,
        }
    }
}

choices! {
    /// Como as respostas de texto vão compactadas, para quem aceita.
    ApiCompression {
        /// Em gzip, que todo cliente entende.
        Gzip = "gzip",
        /// Em Brotli, menor, para quem aceita (os navegadores, por HTTPS), e em gzip para os outros.
        Brotli = "brotli",
        /// Como estão.
        None = "none",
    }
}

choices! {
    /// A compactação de um módulo, de uma rota ou de uma tabela, que pode tomar a do de cima.
    ApiCompressionChoice {
        /// Como o de cima diz.
        Inherit = "inherit",
        Gzip = "gzip",
        Brotli = "brotli",
        None = "none",
    }
}

impl ApiCompressionChoice {
    /// O modo que vale, dado o de cima.
    pub fn resolve(self, above: ApiCompression) -> ApiCompression {
        match self {
            Self::Inherit => above,
            Self::Gzip => ApiCompression::Gzip,
            Self::Brotli => ApiCompression::Brotli,
            Self::None => ApiCompression::None,
        }
    }
}

impl From<ApiCompression> for ApiCompressionChoice {
    fn from(mode: ApiCompression) -> Self {
        match mode {
            ApiCompression::Gzip => Self::Gzip,
            ApiCompression::Brotli => Self::Brotli,
            ApiCompression::None => Self::None,
        }
    }
}

choices! {
    /// O que uma rota ocupada faz com o pedido que chega.
    ApiBusy {
        /// Recusa na hora (429 ou 409), e quem chama tenta de novo.
        Reject = "reject",
        /// Deixa esperando a vez, até o `request_timeout`.
        Wait = "wait",
    }
}

choices! {
    /// De quem são os pedidos que o limite por minuto de uma rota conta.
    ApiRateBy {
        /// De cada usuário; numa rota pública, de cada endereço.
        Caller = "caller",
        /// De cada endereço.
        Address = "address",
        /// De todos juntos.
        Everyone = "everyone",
    }
}

choices! {
    /// Como uma rota reconhece um pedido que chegou repetido, para não fazer duas vezes.
    ApiRepeat {
        /// Não confere: cada pedido é um pedido.
        Off = "off",
        /// Pelo cabeçalho `Idempotency-Key`, quando vem: o repetido recebe a resposta do primeiro.
        Key = "key",
        /// O mesmo, e sem o cabeçalho o pedido é recusado.
        KeyRequired = "key_required",
        /// Pelo conteúdo: o mesmo pedido, da mesma pessoa, em seguida (o clique duplo).
        Content = "content",
    }
}

choices! {
    /// Para quem serve a resposta que uma rota guardou.
    ApiCacheBy {
        /// Cada usuário tem a sua; numa rota pública, uma para todos.
        Caller = "caller",
        /// Uma para todos os que podem chamar a rota: só se ela não muda com quem chama.
        Everyone = "everyone",
    }
}

choices! {
    /// De onde vêm os arquivos que a API entrega.
    ApiFilesSource {
        /// De uma pasta do computador, lidos a cada pedido: trocar um arquivo já vale.
        Folder = "folder",
        /// De uma pasta dos `assets` do projeto, que vai dentro do executável: atendem da memória.
        Project = "project",
        /// Só os que o código põe na memória.
        Memory = "memory",
    }
}

/// Um pedaço da chave do `lock_by`.
#[derive(Clone, Debug, PartialEq)]
pub enum LockPart {
    Param(String),
    /// `@user`: quem chama.
    User,
    /// `@user.empresa`: um dado de quem chama.
    Claim(String),
    /// `@address`: de onde chama.
    Address,
}

choices! {
    /// Como o servidor identifica quem chama.
    ApiAuth {
        /// `Authorization: Bearer <JWT>`, assinado com o segredo do servidor (HS256).
        Jwt = "jwt",
        /// Uma chave num cabeçalho; quem confere é o `auth_handler`.
        ApiKey = "api_key",
        /// `Authorization: Basic`; quem confere é o `auth_handler`.
        Basic = "basic",
        /// O `auth_handler` lê o pedido como quiser.
        Custom = "custom",
    }
}

choices! {
    /// De onde vem um parâmetro. `form`: do corpo quando o pedido tem corpo (JSON ou formulário),
    /// e da query quando não tem (a mesma rota para o GET e o POST, como as APIs que leem os dois).
    ParamPlace { Path = "path", Query = "query", Header = "header", Body = "body", Form = "form" }
}

choices! {
    /// O tipo de um parâmetro.
    ParamType {
        Text = "text",
        Integer = "integer",
        Number = "number",
        Boolean = "boolean",
        /// `aaaa-mm-dd`.
        Date = "date",
        /// Uma lista (na query, o nome repetido).
        List = "list",
        /// Um objeto JSON (só no corpo).
        Object = "object",
        /// Um arquivo num campo do corpo: a rota passa a receber um formulário (`multipart/form-data`),
        /// como o de uma página. O mínimo e o máximo são o tamanho, em bytes; os valores aceitos, as
        /// extensões (`pdf;jpg`).
        File = "file",
        /// Vários arquivos no mesmo campo; o mínimo e o máximo são quantos.
        Files = "files",
    }
}

choices! {
    /// Quem vê a página da documentação do servidor.
    ApiDocs {
        /// Só quem está neste computador, como no desenvolvimento.
        Local = "local",
        /// Quem alcança a API: ela mostra todas as rotas, com os parâmetros.
        Public = "public",
        Off = "off",
    }
}

choices! {
    /// Quem vê a página das estatísticas do servidor.
    ApiStats {
        /// Com o `metrics_token_env`, quem tem o token; sem ele, só quem está neste computador.
        Auto = "auto",
        /// Só quem está neste computador, sem token.
        Local = "local",
        /// Quem alcança a API, sem token: ela mostra os caminhos, os erros e os comandos do banco.
        Public = "public",
        Off = "off",
    }
}

/// Uma resposta de uma rota, para a documentação.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiReply {
    /// O status (`200`, `404`).
    pub status: i64,
    /// Quando a rota responde isso; vazio: o que o status quer dizer.
    pub description: String,
    /// Um corpo de exemplo, em JSON; o formato sai dele.
    pub example: String,
}

choices! {
    /// Como os parâmetros de uma regra se combinam (o `rules` da [`ApiRoute`](crate::ApiRoute)).
    ApiRuleKind {
        /// Exatamente um deles.
        OneOf = "one_of",
        /// Ao menos um deles.
        AnyOf = "any_of",
        /// No máximo um deles (nenhum também vale).
        Exclusive = "exclusive",
        /// Todos ou nenhum.
        AllOrNone = "all_or_none",
    }
}

/// Uma regra entre os parâmetros de uma rota, como está gravada no form: o servidor a confere
/// antes do handler e recusa com 400, dizendo a regra.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiRule {
    /// Um [`ApiRuleKind`].
    pub kind: String,
    /// Os parâmetros, separados por `;`; um grupo vai junto, com `+` (`cpf;cnpj` ou
    /// `codigo;nome+nascimento`): o grupo conta como um, e vem inteiro.
    pub params: String,
    /// O que dizer a quem chamou; vazio: o texto da regra.
    pub message: String,
}

/// Uma regra conferida.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub kind: ApiRuleKind,
    /// Os grupos, cada um com os nomes dele (um nome sozinho é um grupo de um).
    pub groups: Vec<Vec<String>>,
    pub message: String,
}

impl Rule {
    /// O texto da regra (`exatamente um de: cpf, cnpj`), para a mensagem e a documentação.
    pub fn text(&self) -> String {
        let what = match self.kind {
            ApiRuleKind::OneOf => "exatamente um de",
            ApiRuleKind::AnyOf => "ao menos um de",
            ApiRuleKind::Exclusive => "no máximo um de",
            ApiRuleKind::AllOrNone => "todos ou nenhum de",
        };
        format!("{what}: {}", self.names())
    }

    /// Os grupos como a mensagem os mostra (`cpf, cnpj` ou `codigo, nome + nascimento`).
    pub fn names(&self) -> String {
        self.groups.iter().map(|g| g.join(" + ")).collect::<Vec<_>>().join(", ")
    }

    /// O que está errado no pedido, pelos nomes que vieram nele (os padrões não contam).
    pub fn broken(&self, sent: &dyn Fn(&str) -> bool) -> Option<Broken> {
        // Um grupo que veio pela metade é o primeiro erro: os nomes dele vão juntos.
        for g in self.groups.iter().filter(|g| g.len() > 1) {
            let count = g.iter().filter(|n| sent(n)).count();
            if count > 0 && count < g.len() {
                return Some(Broken::Together(g.join(", ")));
            }
        }
        let present = self.groups.iter().filter(|g| g.iter().any(|n| sent(n))).count();
        let ok = match self.kind {
            ApiRuleKind::OneOf => present == 1,
            ApiRuleKind::AnyOf => present >= 1,
            ApiRuleKind::Exclusive => present <= 1,
            ApiRuleKind::AllOrNone => present == 0 || present == self.groups.len(),
        };
        (!ok).then_some(Broken::Rule)
    }
}

/// O que uma regra recusou.
#[derive(Clone, Debug, PartialEq)]
pub enum Broken {
    /// Um grupo veio pela metade: os nomes dele vão juntos.
    Together(String),
    /// A regra em si (a mensagem dela, ou o texto do tipo).
    Rule,
}

/// Um parâmetro de uma rota, como está gravado no form.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiParam {
    pub name: String,
    /// Um [`ParamPlace`]; vazio: `path` se o caminho o cita, `body` para um arquivo, `query` se não.
    pub place: String,
    /// Um [`ParamType`]; vazio: texto.
    pub kind: String,
    /// Obrigatório (os do caminho sempre são).
    pub required: bool,
    /// O valor quando não vem.
    pub default: String,
    /// O menor valor (número, data) ou tamanho (texto, lista); vazio: sem limite.
    pub min: String,
    /// O maior valor ou tamanho; vazio: sem limite.
    pub max: String,
    /// Os valores aceitos, separados por `;`.
    pub values: String,
    pub description: String,
    /// Um [`ApiInherit`] (vazio: `inherit`): o nome na query e no formulário sem diferenciar
    /// maiúsculas (`?TOP=` vale pelo `top`). O de cima é o `case_insensitive_params` do módulo.
    pub case_insensitive: String,
    /// Os campos de um objeto (ou de cada objeto de uma lista) do corpo, conferidos como os
    /// parâmetros e, no código, um tipo próprio. Podem ter campos também.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<ApiParam>,
}

/// Um parâmetro conferido.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub place: ParamPlace,
    pub kind: ParamType,
    pub required: bool,
    pub default: Option<Value>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub values: Vec<String>,
    pub description: String,
    /// Como o parâmetro diz; o servidor resolve com o módulo e o servidor (`case_insensitive`).
    pub case: ApiInherit,
    /// O nome vale sem diferenciar maiúsculas (já resolvido pelo servidor).
    pub case_insensitive: bool,
    /// Os campos do objeto, ou de cada objeto da lista (vazio: o objeto como vier).
    pub fields: Vec<Param>,
}

/// O que um valor recusado tem de errado.
#[derive(Clone, Debug, PartialEq)]
pub enum Invalid {
    Type(ParamType),
    Min(String),
    Max(String),
    Choice(String),
    /// Um obrigatório que não veio (um campo de um objeto).
    Missing,
    /// Um campo de um objeto (`.cliente.nome`, `[2].qtd`), com o tipo dele e o que tem de errado.
    Field { at: String, kind: ParamType, inner: Box<Invalid> },
}

impl Invalid {
    fn inside(self, at: String, kind: ParamType) -> Invalid {
        match self {
            Invalid::Field { at: rest, kind, inner } => Invalid::Field { at: at + &rest, kind, inner },
            other => Invalid::Field { at, kind, inner: Box::new(other) },
        }
    }
}

impl Param {
    fn parse(p: &ApiParam, path: &[String]) -> Result<Param, String> {
        let name = p.name.trim().to_string();
        if !valid_param_name(&name) {
            return Err(format!("parâmetro com nome inválido: '{}' (letras, dígitos, _, - e, na query e no corpo, . e [ ] como em area.left e itens[0])", p.name));
        }
        let in_path = path.contains(&name);
        let kind = match p.kind.trim() {
            "" => ParamType::Text,
            text => ParamType::from_name(text).ok_or_else(|| format!("{name}: tipo desconhecido '{text}'"))?,
        };
        let place = match p.place.trim() {
            "" if in_path => ParamPlace::Path,
            "" if kind.is_file() => ParamPlace::Body,
            "" => ParamPlace::Query,
            text => ParamPlace::from_name(text).ok_or_else(|| format!("{name}: lugar desconhecido '{text}'"))?,
        };
        if (place == ParamPlace::Path) != in_path {
            return Err(if in_path { format!("{name}: está no caminho, e o lugar diz '{}'", place.name()) } else { format!("{name}: o caminho não tem {{{name}}}") });
        }
        // O ponto e os colchetes são dos nomes de formulário (`area.left`, `itens[0]`).
        if name.contains(['.', '[', ']']) && matches!(place, ParamPlace::Path | ParamPlace::Header) {
            return Err(format!("{name}: o ponto e os colchetes só valem no nome de um parâmetro da query ou do corpo"));
        }
        let case = match p.case_insensitive.trim() {
            "" => ApiInherit::Inherit,
            text => ApiInherit::from_name(text).ok_or_else(|| format!("{name}: case_insensitive desconhecido '{text}' (inherit, yes ou no)"))?,
        };
        if (kind == ParamType::Object || kind.is_file()) && place != ParamPlace::Body || kind == ParamType::List && matches!(place, ParamPlace::Path | ParamPlace::Header) {
            return Err(format!("{name}: o tipo '{}' não vale em '{}'", kind.name(), place.name()));
        }
        let limit = |text: &str, what: &str| -> Result<Option<f64>, String> {
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let value = if kind == ParamType::Date { Date::parse_iso(text).map(|d| d.to_days() as f64) } else { text.replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite()) };
            value.map(Some).ok_or_else(|| format!("{name}: {what} inválido '{text}'"))
        };
        let (min, max) = (limit(&p.min, "mínimo")?, limit(&p.max, "máximo")?);
        if min.zip(max).is_some_and(|(a, b)| a > b) {
            return Err(format!("{name}: o mínimo passa do máximo"));
        }
        let fields = Self::parse_fields(&name, kind, place, &p.fields)?;
        let mut param = Param {
            fields,
            place,
            kind,
            required: p.required || place == ParamPlace::Path,
            default: None,
            min,
            max,
            values: p.values.split(';').map(str::trim).filter(|v| !v.is_empty()).map(|v| if kind.is_file() { v.trim_start_matches('.').to_lowercase() } else { v.to_string() }).collect(),
            description: p.description.trim().to_string(),
            case,
            case_insensitive: false,
            name,
        };
        if !p.default.is_empty() && place != ParamPlace::Path {
            let value = match kind {
                _ if kind.is_file() => None,
                ParamType::List | ParamType::Object => serde_json::from_str(&p.default).ok().filter(|v| param.check(v).is_ok()),
                _ => param.from_text(&p.default).ok(),
            };
            param.default = Some(value.ok_or_else(|| format!("{}: o valor padrão '{}' não vale para o parâmetro", param.name, p.default))?);
        }
        Ok(param)
    }

    /// Os campos de um objeto: só no corpo, num `object` ou numa `list` (de objetos).
    fn parse_fields(name: &str, kind: ParamType, place: ParamPlace, list: &[ApiParam]) -> Result<Vec<Param>, String> {
        if list.is_empty() {
            return Ok(Vec::new());
        }
        if !matches!(kind, ParamType::Object | ParamType::List) || place != ParamPlace::Body {
            return Err(format!("{name}: os campos (fields) são de um object ou de uma list de objetos, no corpo"));
        }
        let mut out: Vec<Param> = Vec::new();
        let mut seen: HashMap<String, String> = HashMap::new();
        for f in list {
            let at = format!("{name}.{}", f.name.trim());
            if f.name.contains(['.', '[', ']']) {
                return Err(format!("{at}: o nome de um campo é só letras, dígitos, _ e -"));
            }
            if !matches!(f.place.trim(), "" | "body") {
                return Err(format!("{at}: um campo fica onde o objeto está (sem place)"));
            }
            let child = Param::parse(&ApiParam { place: "body".into(), ..f.clone() }, &[]).map_err(|e| format!("{name}.{e}"))?;
            if !child.field().starts_with(|c: char| c.is_ascii_lowercase()) {
                return Err(format!("{at}: o nome do campo precisa começar por letra"));
            }
            if child.kind.is_file() {
                return Err(format!("{at}: um arquivo não fica dentro de um objeto"));
            }
            if let Some(other) = seen.insert(child.field(), child.name.clone()) {
                return Err(if other.eq_ignore_ascii_case(&child.name) { format!("{name}: campo repetido: {}", child.name) } else { format!("{name}: {other} e {} viram o mesmo campo no código", child.name) });
            }
            out.push(child);
        }
        Ok(out)
    }

    /// Conferido e completo: o valor com os padrões dos campos que não vieram.
    pub fn accept(&self, mut value: Value) -> Result<Value, Invalid> {
        self.check(&value)?;
        self.complete(&mut value);
        Ok(value)
    }

    fn complete(&self, value: &mut Value) {
        if self.fields.is_empty() {
            return;
        }
        let one = |object: &mut Value| {
            let Some(map) = object.as_object_mut() else { return };
            for f in &self.fields {
                match map.get_mut(&f.name) {
                    Some(v) if !v.is_null() => f.complete(v),
                    _ => {
                        if let Some(d) = &f.default {
                            map.insert(f.name.clone(), d.clone());
                        }
                    }
                }
            }
        };
        match value {
            Value::Array(items) => items.iter_mut().for_each(one),
            object => one(object),
        }
    }

    /// Os campos de um objeto: os obrigatórios, o tipo e os limites de cada um.
    fn check_fields(&self, value: &Value) -> Result<(), Invalid> {
        let one = |object: &Value, at: String| -> Result<(), Invalid> {
            let Some(map) = object.as_object() else { return Err(Invalid::Type(ParamType::Object).inside(at, ParamType::Object)) };
            for f in &self.fields {
                let here = format!("{at}.{}", f.name);
                match map.get(&f.name) {
                    None | Some(Value::Null) if f.required => return Err(Invalid::Missing.inside(here, f.kind)),
                    None | Some(Value::Null) => {}
                    Some(v) => f.check(v).map_err(|e| e.inside(here, f.kind))?,
                }
            }
            Ok(())
        };
        match value {
            Value::Array(items) => items.iter().enumerate().try_for_each(|(i, item)| one(item, format!("[{i}]"))),
            object => one(object, String::new()),
        }
    }

    /// O handler sempre recebe um valor (senão, `Option`).
    pub fn always(&self) -> bool {
        self.required || self.default.is_some()
    }

    /// O valor de um texto (o caminho, a query, um cabeçalho), no tipo e conferido.
    pub fn from_text(&self, text: &str) -> Result<Value, Invalid> {
        let wrong = || Invalid::Type(self.kind);
        let value = match self.kind {
            ParamType::Text | ParamType::Date => Value::String(text.to_string()),
            ParamType::Integer => Value::from(text.trim().parse::<i64>().map_err(|_| wrong())?),
            ParamType::Number => serde_json::Number::from_f64(text.trim().parse::<f64>().map_err(|_| wrong())?).map(Value::Number).ok_or_else(wrong)?,
            ParamType::Boolean => match text.trim() {
                "true" | "1" => Value::Bool(true),
                "false" | "0" => Value::Bool(false),
                _ => return Err(wrong()),
            },
            ParamType::List | ParamType::Object | ParamType::File | ParamType::Files => return Err(wrong()),
        };
        self.check(&value)?;
        Ok(value)
    }

    /// Confere o tipo, os limites e os valores aceitos.
    pub fn check(&self, value: &Value) -> Result<(), Invalid> {
        let size = match (self.kind, value) {
            (ParamType::Text, Value::String(s)) => s.chars().count() as f64,
            (ParamType::Integer, v) if v.is_i64() => v.as_i64().unwrap_or_default() as f64,
            (ParamType::Number, Value::Number(n)) => n.as_f64().unwrap_or_default(),
            (ParamType::Boolean, Value::Bool(_)) => return Ok(()),
            (ParamType::Object, Value::Object(_)) if self.fields.is_empty() => return Ok(()),
            // Os campos são conferidos logo abaixo; um objeto não tem tamanho.
            (ParamType::Object, Value::Object(_)) => return self.check_fields(value),
            // Só o formato inteiro (`2026-12-15`): o `parse_iso` sozinho aceita `2026-1-5`.
            (ParamType::Date, Value::String(s)) if s.len() == 10 => Date::parse_iso(s).ok_or(Invalid::Type(self.kind))?.to_days() as f64,
            (ParamType::List | ParamType::Files, Value::Array(a)) => a.len() as f64,
            // Só o resumo do arquivo: o conteúdo vai à parte.
            (ParamType::File, Value::Object(f)) => f["size"].as_f64().unwrap_or_default(),
            _ => return Err(Invalid::Type(self.kind)),
        };
        let shown = |v: f64| if self.kind == ParamType::Date { Date::from_days(v as i64).map(|d| d.to_string()).unwrap_or_default() } else { v.to_string() };
        if let Some(min) = self.min.filter(|m| size < *m) {
            return Err(Invalid::Min(shown(min)));
        }
        if let Some(max) = self.max.filter(|m| size > *m) {
            return Err(Invalid::Max(shown(max)));
        }
        if !self.fields.is_empty() {
            self.check_fields(value)?;
        }
        if !self.values.is_empty() {
            let allowed = |v: &Value| {
                let text = v["extension"].as_str().or(v.as_str()).map_or_else(|| v.to_string(), str::to_string);
                self.values.contains(&text)
            };
            let ok = if let Value::Array(items) = value { items.iter().all(allowed) } else { allowed(value) };
            if !ok {
                return Err(Invalid::Choice(self.values.join(", ")));
            }
        }
        Ok(())
    }

    /// O nome do campo no código gerado (`X-Empresa` → `x_empresa`, `area.left` → `area_left`,
    /// `itens[0]` → `itens_0`).
    pub fn field(&self) -> String {
        field_of(&self.name)
    }

    /// O nome que veio no pedido é o deste parâmetro.
    pub fn named(&self, name: &str) -> bool {
        if self.case_insensitive { name.eq_ignore_ascii_case(&self.name) } else { name == self.name }
    }
}

/// O nome de um parâmetro: letras, dígitos, `_` e `-`, e também `.` e `[ ]` (os nomes de
/// formulário), sem começar nem acabar num separador.
fn valid_param_name(name: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || "_-.[]".contains(c);
    let starts = name.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    // Colchetes em pares, sem um dentro do outro.
    let mut open = false;
    for c in name.chars() {
        match c {
            '[' if open => return false,
            '[' => open = true,
            ']' if !open => return false,
            ']' => open = false,
            _ => {}
        }
    }
    starts && !open && name.chars().all(ok) && !name.ends_with(['.', '-']) && !name.contains("..")
}

/// O campo do código gerado para um nome de parâmetro.
pub fn field_of(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 && (chars[i - 1].is_ascii_lowercase() || chars[i - 1].is_ascii_digit()) {
            out.push('_');
        }
        match c {
            '-' | '.' | '[' | ']' => {
                if !out.is_empty() && !out.ends_with('_') {
                    out.push('_');
                }
            }
            c => out.push(c.to_ascii_lowercase()),
        }
    }
    out.trim_end_matches('_').to_string()
}

/// Uma rota como está nos componentes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    /// O nome do componente.
    pub name: String,
    pub kind: ApiRouteKind,
    /// O método desta rota. Um componente com vários (`methods`) vira uma rota por método, com o
    /// mesmo nome e o mesmo handler.
    pub method: ApiMethod,
    /// Todos os métodos do componente (para mostrar e para conferir).
    pub methods: crate::ApiMethods,
    /// O caminho dentro do módulo (`/{id}`; vazio: o do módulo).
    pub path: String,
    pub access: ApiAccess,
    /// As permissões exigidas (todas), separadas por `;`.
    pub permission: String,
    /// A função do fonte do DataModule.
    pub handler: String,
    pub summary: String,
    pub params: Vec<ApiParam>,
    /// As regras entre os parâmetros (um de dois, todos ou nenhum...).
    pub rules: Vec<ApiRule>,
    /// O corpo chega aos pedaços ao handler (um arquivo), sem passar inteiro pela memória.
    pub stream_body: bool,
    /// O maior corpo desta rota, em bytes; 0: o do servidor.
    pub max_body: i64,
    /// Pedidos ao mesmo tempo; 0: sem limite.
    pub max_concurrent: u32,
    /// Um pedido por vez para o mesmo valor destes parâmetros, separados por `;`.
    pub lock_by: String,
    /// A trava é dividida com as rotas que têm o mesmo nome aqui; vazio: só desta.
    pub lock_name: String,
    pub when_busy: ApiBusy,
    /// Pedidos por minuto; 0: sem limite.
    pub rate_limit: u32,
    pub rate_by: ApiRateBy,
    pub repeat: ApiRepeat,
    /// Por quanto tempo um repetido é reconhecido, em milissegundos; 0: o padrão do modo.
    pub repeat_window: u32,
    /// Por quanto tempo a resposta fica guardada, em milissegundos; 0: não fica.
    pub cache_time: u32,
    pub cache_by: ApiCacheBy,
    /// Os nomes com que o guardado é limpo, separados por `;`.
    pub cache_names: String,
    /// Por quanto tempo quem recebeu usa a resposta sem perguntar de novo, em milissegundos.
    pub cache_browser: u32,
    /// O que esta rota limpa quando dá certo: os nomes do `cache_names` das outras, separados por `;`.
    pub cache_clear: String,
    pub compression: ApiCompressionChoice,
    pub compress_responses: ApiInherit,
    /// Para a documentação: o texto longo, as respostas e se ela está em desuso.
    pub description: String,
    pub replies: Vec<ApiReply>,
    pub deprecated: bool,
    pub enabled: bool,
    /// Saiu de um `ApiTable`: o servidor a atende sozinho, e o `handler` é só o nome dela.
    pub table: Option<TableRoute>,
}

impl Route {
    /// Como a rota aparece nas listas: o método (`GET`), os métodos dela (`GET POST`, `ANY` para
    /// todos) ou o tipo da que fica aberta (`WS`, `SSE`).
    pub fn verbs(&self) -> String {
        match self.methods.methods().len() {
            _ if self.kind.is_live() || self.table.is_some() => self.kind.label(self.method).to_string(),
            0 | 1 => self.kind.label(self.method).to_string(),
            5 => "ANY".into(),
            _ => self.methods.methods().into_iter().map(ApiMethod::verb).collect::<Vec<_>>().join(" "),
        }
    }

    /// É a primeira das rotas de um mesmo componente (as outras são os outros métodos dele).
    pub fn is_first_method(&self) -> bool {
        self.table.is_some() || self.method == self.methods.first() || self.methods.is_empty()
    }

    /// Uma rota por método do `methods` (sem nenhum, ela mesma, que a conferência acusa).
    pub fn each_method(self) -> Vec<Route> {
        let list = self.methods.methods();
        if list.len() <= 1 {
            return vec![Route { method: list.first().copied().unwrap_or(self.method), ..self }];
        }
        list.into_iter().map(|method| Route { method, ..self.clone() }).collect()
    }

    /// O que forma a chave do `lock_by`, conferido com os parâmetros da rota.
    pub fn lock_parts(&self, params: &[Param]) -> Result<Vec<LockPart>, String> {
        let mut out = Vec::new();
        for name in self.lock_by.split(';').map(str::trim).filter(|n| !n.is_empty()) {
            out.push(match name.strip_prefix('@') {
                None if params.iter().any(|p| p.name == name) => LockPart::Param(name.to_string()),
                None => return Err(format!("lock_by: a rota não tem o parâmetro '{name}'")),
                Some("address") => LockPart::Address,
                Some(who) if who == "user" || who.starts_with("user.") && who.len() > 5 => {
                    if self.access == ApiAccess::Public {
                        return Err(format!("lock_by: numa rota pública não há usuário ('{name}')"));
                    }
                    who.strip_prefix("user.").map_or(LockPart::User, |c| LockPart::Claim(c.to_string()))
                }
                Some(_) => return Err(format!("lock_by: '{name}' não existe (use um parâmetro, @user, @user.campo ou @address)")),
            });
        }
        Ok(out)
    }

    /// Os nomes do `cache_names` ou do `cache_clear`, conferidos com os parâmetros da rota.
    pub fn cache_list(property: &str, list: &str, params: &[Param]) -> Result<Vec<String>, String> {
        let names: Vec<String> = list.split(';').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect();
        for name in &names {
            let mut rest = name.as_str();
            while let Some((_, after)) = rest.split_once('{') {
                let (param, after) = after.split_once('}').ok_or_else(|| format!("{property}: falta fechar a chave em '{name}'"))?;
                if !params.iter().any(|p| p.name == param) {
                    return Err(format!("{property}: a rota não tem o parâmetro '{param}'"));
                }
                rest = after;
            }
        }
        Ok(names)
    }

    /// As funções do fonte que a rota chama: a do `handler` e, no WebSocket, as duas ao lado dela.
    pub fn functions(&self) -> Vec<String> {
        let ends: &[&str] = if self.kind == ApiRouteKind::WebSocket { &["", MESSAGE_SUFFIX, CLOSE_SUFFIX] } else { &[""] };
        ends.iter().map(|end| format!("{}{end}", self.handler)).collect()
    }

    /// Por quanto tempo um pedido repetido é reconhecido, em milissegundos.
    pub fn repeat_time(&self) -> u64 {
        match (self.repeat_window, self.repeat) {
            // O tempo de um clique duplo ou de um programa que insiste.
            (0, ApiRepeat::Content) => 10_000,
            // Um dia: quem ficou sem rede ainda pode tentar de novo amanhã.
            (0, _) => 86_400_000,
            (n, _) => u64::from(n),
        }
    }

    pub fn permissions(&self) -> Vec<String> {
        self.permission.split(';').map(str::trim).filter(|p| !p.is_empty()).map(str::to_string).collect()
    }

    /// Os parâmetros conferidos; os do caminho que ninguém descreveu entram como texto.
    /// As regras conferidas: cada nome é um parâmetro da rota, sem repetir, e há o que combinar.
    pub fn checked_rules(&self, params: &[Param]) -> Result<Vec<Rule>, String> {
        let mut out = Vec::new();
        for r in &self.rules {
            let kind = ApiRuleKind::from_name(r.kind.trim()).ok_or_else(|| format!("regra com tipo desconhecido '{}' (one_of, any_of, exclusive ou all_or_none)", r.kind))?;
            let groups: Vec<Vec<String>> = r.params.split(';').map(str::trim).filter(|g| !g.is_empty()).map(|g| g.split('+').map(|n| n.trim().to_string()).collect()).collect();
            let mut seen = HashSet::new();
            for name in groups.iter().flatten() {
                let Some(p) = params.iter().find(|p| p.name == *name) else { return Err(format!("regra {}: a rota não tem o parâmetro '{name}'", kind.name())) };
                if p.place == ParamPlace::Path {
                    return Err(format!("regra {}: {name} está no caminho e sempre vem", kind.name()));
                }
                if !seen.insert(name.clone()) {
                    return Err(format!("regra {}: {name} aparece duas vezes", kind.name()));
                }
            }
            if groups.len() < 2 {
                return Err(format!("regra {}: diga ao menos dois parâmetros (ou grupos com +), separados por ;", kind.name()));
            }
            out.push(Rule { kind, groups, message: r.message.clone() });
        }
        Ok(out)
    }

    pub fn checked_params(&self, full_path: &str) -> Result<Vec<Param>, String> {
        let in_path = path_params(full_path)?;
        let mut out: Vec<Param> = Vec::new();
        for p in &self.params {
            out.push(Param::parse(p, &in_path)?);
        }
        for name in &in_path {
            if !out.iter().any(|p| p.name == *name) {
                out.push(Param::parse(&ApiParam { name: name.clone(), ..Default::default() }, &in_path)?);
            }
        }
        let mut fields: HashMap<String, &str> = HashMap::new();
        for p in &out {
            let field = p.field();
            if !field.starts_with(|c: char| c.is_ascii_lowercase()) {
                return Err(format!("{}: o nome do parâmetro precisa começar por letra", p.name));
            }
            match fields.insert(field.clone(), &p.name) {
                Some(other) if other.eq_ignore_ascii_case(&p.name) => return Err(format!("parâmetro repetido: {}", p.name)),
                Some(other) => return Err(format!("{other} e {} viram o mesmo campo no código ({field}): mude um dos nomes", p.name)),
                None => {}
            }
            // O `form` vale em qualquer método: sem corpo, vem da query.
            if p.place == ParamPlace::Body && !self.method.has_body() {
                return Err(format!("{}: {} não leva corpo", p.name, self.method.verb()));
            }
        }
        Ok(out)
    }
}

/// Um módulo com as rotas dele.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Module {
    /// O DataModule (o fonte dos handlers).
    pub form: String,
    pub name: String,
    pub title: String,
    pub path: String,
    pub description: String,
    pub enabled: bool,
    /// O caminho sem diferenciar maiúsculas (o de cima é o `case_insensitive_paths` do servidor).
    pub case_insensitive_paths: ApiInherit,
    /// Os nomes dos parâmetros sem diferenciar maiúsculas (o de cima é o do servidor).
    pub case_insensitive_params: ApiInherit,
    pub compression: ApiCompressionChoice,
    pub compress_responses: ApiInherit,
    pub routes: Vec<Route>,
}

impl Module {
    /// O nome mostrado: o título ou, sem ele, o do componente.
    pub fn label(&self) -> &str {
        if self.title.trim().is_empty() { &self.name } else { self.title.trim() }
    }

    /// O caminho inteiro de uma rota, com o prefixo do servidor.
    pub fn full_path(&self, base: &str, route: &Route) -> String {
        join_path(&[base, &self.path, &route.path])
    }

    /// Como vão as respostas de uma rota: o modo que vale para ela, ou `none` se o
    /// `compress_responses` as deixa de fora. O módulo já com o do servidor ([`with_server`]).
    pub fn route_compression(&self, route: &Route) -> ApiCompression {
        let mode = route.compression.resolve(self.compression.resolve(ApiCompression::default()));
        if route.compress_responses.resolve(self.compress_responses.resolve(true)) { mode } else { ApiCompression::None }
    }
}

/// Junta pedaços de caminho, com uma barra entre eles e nenhuma no fim.
pub fn join_path(parts: &[&str]) -> String {
    let joined: Vec<&str> = parts.iter().map(|p| p.trim().trim_matches('/')).filter(|p| !p.is_empty()).collect();
    format!("/{}", joined.join("/"))
}

/// Os parâmetros de um caminho (`/clientes/{id}` → `id`), conferindo o caminho.
pub fn path_params(path: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if let Some(name) = part.strip_prefix('{').and_then(|p| p.strip_suffix('}')) {
            if !is_identifier(name) {
                return Err(format!("parâmetro inválido no caminho: '{part}'"));
            }
            if out.iter().any(|n| n == name) {
                return Err(format!("o caminho repete o parâmetro {part}"));
            }
            out.push(name.to_string());
        } else if !part.chars().all(|c| c.is_ascii_alphanumeric() || "-_.~".contains(c)) || part == "." || part == ".." {
            return Err(format!("trecho inválido no caminho: '{part}' (letras sem acento, dígitos, - _ . ~ ou {{parametro}} no trecho inteiro)"));
        }
    }
    Ok(out)
}

/// Um nome que serve de função ou de campo no código gerado.
pub fn is_identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Um problema do cadastro, com o componente que o tem.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub form: String,
    pub component: String,
    pub message: String,
    /// Só falta escrever (a rota sem handler): o servidor liga mesmo assim, e ela responde 501.
    pub pending: bool,
}

/// Confere os módulos: caminhos, parâmetros, handlers e rotas repetidas. As desligadas também
/// são conferidas, menos na repetição.
pub fn check(modules: &[Module]) -> Vec<Problem> {
    let mut out = check_each(modules);
    // A rota com vários métodos aparece uma vez por método: o mesmo problema, uma vez só.
    let mut seen = HashSet::new();
    out.retain(|p| seen.insert((p.form.clone(), p.component.clone(), p.message.clone())));
    out
}

fn check_each(modules: &[Module]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut seen: HashMap<(ApiMethod, String), String> = HashMap::new();
    let mut folded: HashMap<(ApiMethod, String), (String, bool, String)> = HashMap::new();
    let mut handlers: BTreeMap<(String, String), (ApiRouteKind, Vec<Param>)> = BTreeMap::new();
    // O que se pode limpar: uma rota desligada conta, para ligar e desligar não virar erro noutra.
    let cached: HashSet<String> = modules.iter().flat_map(|m| &m.routes).filter(|r| r.cache_time > 0).flat_map(|r| r.cache_names.split(';').map(|n| without_values(n.trim()))).collect();
    for m in modules {
        out.extend(tables_of(&m.routes).into_iter().flat_map(|t| t.problems(&m.form)));
        for r in &m.routes {
            if r.handler.trim().is_empty() {
                let message = format!("a rota {} {} está sem handler", r.method.verb(), m.full_path("", r));
                out.push(Problem { form: m.form.clone(), component: r.name.clone(), message, pending: true });
            }
            let mut problem = |message: String| out.push(Problem { form: m.form.clone(), component: r.name.clone(), message, pending: false });
            if r.methods.is_empty() && r.table.is_none() {
                problem("diga ao menos um método no methods (get, post, put, patch, delete ou any)".into());
            }
            let full = m.full_path("", r);
            let params = match r.checked_params(&full) {
                Ok(p) => p,
                Err(e) => {
                    problem(e);
                    continue;
                }
            };
            if let Err(e) = r.checked_rules(&params) {
                problem(e);
            }
            if !r.handler.trim().is_empty() && !is_identifier(&r.handler) {
                problem(format!("nome de handler inválido: '{}'", r.handler));
            } else if !r.handler.trim().is_empty() && r.table.is_none() {
                // O pedido tipado tem o nome do handler: duas rotas no mesmo, só com os mesmos campos.
                let key = (m.form.clone(), r.handler.clone());
                let shape = |list: &[Param]| {
                    let mut fields: Vec<_> = list.iter().map(|p| (p.field(), p.kind.index(), p.always())).collect();
                    fields.sort();
                    fields
                };
                match handlers.get(&key) {
                    Some((kind, _)) if *kind != r.kind => problem(format!("o handler {} atende duas rotas de tipos diferentes", r.handler)),
                    Some((_, other)) if shape(other) != shape(&params) => problem(format!("o handler {} atende duas rotas com parâmetros diferentes", r.handler)),
                    Some(_) => {}
                    None => {
                        handlers.insert(key, (r.kind, params));
                    }
                }
            }
            if r.stream_body && r.checked_params(&full).is_ok_and(|p| p.iter().any(|p| p.place == ParamPlace::Body)) {
                problem("com o corpo aos pedaços, a rota não tem parâmetros do corpo: ponha-os no caminho, na query ou nos cabeçalhos, ou leia o formulário no handler (o ctx.form)".into());
            }
            if r.kind.is_live() {
                if r.method != ApiMethod::Get {
                    problem("uma rota que fica aberta (websocket ou events) é sempre GET".into());
                }
                if r.stream_body || r.max_concurrent > 0 || !r.lock_by.trim().is_empty() {
                    problem("uma rota que fica aberta não usa stream_body, max_concurrent nem lock_by: eles são de um pedido que termina".into());
                }
                let taken = r.functions();
                if let Some(other) = modules.iter().filter(|o| o.form == m.form).flat_map(|o| &o.routes).find(|o| taken[1..].contains(&o.handler)) {
                    problem(format!("o handler {} é o nome de uma das funções desta rota: troque um dos dois", other.handler));
                }
            }
            if r.access == ApiAccess::Public && !r.permissions().is_empty() {
                problem("rota pública não confere permissão: tire a permissão ou proteja a rota".into());
            }
            let params = r.checked_params(&full).unwrap_or_default();
            if let Err(e) = r.lock_parts(&params) {
                problem(e);
            }
            if r.lock_by.trim().is_empty() && !r.lock_name.trim().is_empty() {
                problem("o lock_name divide a trava do lock_by: diga no lock_by de qual valor ela é".into());
            }
            if r.repeat != ApiRepeat::Off && r.method == ApiMethod::Get {
                problem("o repeat é para o que grava: um GET pode ser repetido à vontade".into());
            }
            if r.repeat == ApiRepeat::Content && r.stream_body {
                problem("com o corpo aos pedaços, o servidor não vê o conteúdo: use repeat = key".into());
            }
            if let Err(e) = Route::cache_list("cache_names", &r.cache_names, &params) {
                problem(e);
            }
            let clears = Route::cache_list("cache_clear", &r.cache_clear, &params).unwrap_or_else(|e| {
                problem(e);
                Vec::new()
            });
            if r.cache_time > 0 && (r.method != ApiMethod::Get || r.kind.is_live()) {
                problem("o cache_time é para as rotas GET que respondem e terminam".into());
            }
            if r.cache_time == 0 && (!r.cache_names.trim().is_empty() || r.cache_browser > 0) {
                problem("o cache_names e o cache_browser são das respostas guardadas: diga no cache_time por quanto tempo".into());
            }
            if r.kind.is_live() && !r.cache_clear.trim().is_empty() {
                problem("numa rota que fica aberta, limpe o cache pelo código (o ctx.clear_cache)".into());
            }
            for name in clears.iter().filter(|n| *n != "*" && !cached.contains(&without_values(n))) {
                problem(format!("cache_clear: nenhuma rota guarda com o nome '{name}' no cache_names"));
            }
            for (i, reply) in r.replies.iter().enumerate() {
                if !(100..600).contains(&reply.status) {
                    problem(format!("a resposta {} da documentação tem o status {}: ele vai de 100 a 599", i + 1, reply.status));
                } else if r.replies[..i].iter().any(|o| o.status == reply.status) {
                    problem(format!("o status {} aparece duas vezes nas respostas da documentação", reply.status));
                }
            }
            if !(m.enabled && r.enabled) {
                continue;
            }
            // `/clientes/{id}` e `/clientes/{codigo}` são a mesma rota.
            let pattern = full.split('/').map(|p| if p.starts_with('{') { "{}" } else { p }).collect::<Vec<_>>().join("/");
            let place = format!("{}.{}", m.form, r.name);
            // Sem diferenciar maiúsculas, `/Clientes` e `/clientes` também (só quando um dos dois
            // compara assim: com os dois exatos, são duas rotas).
            let lower = pattern.to_ascii_lowercase();
            let folds = m.case_insensitive_paths == ApiInherit::Yes;
            match folded.get(&(r.method, lower.clone())) {
                Some((other, other_folds, other_pattern)) if (folds || *other_folds) && *other_pattern != pattern => {
                    problem(format!("rota repetida sem diferenciar maiúsculas: {} {full} e {other} (pelo case_insensitive_paths)", r.method.verb()));
                }
                Some(_) => {}
                None => {
                    folded.insert((r.method, lower), (place.clone(), folds, pattern.clone()));
                }
            }
            if let Some(other) = seen.insert((r.method, pattern), place) {
                problem(format!("rota repetida: {} {full} também está em {other}", r.method.verb()));
            }
        }
    }
    out
}

/// O `ApiServer` de um projeto, o que interessa para chamar uma rota.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerInfo {
    pub form: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub base_path: String,
    pub auth: ApiAuthModes,
    pub api_key_header: String,
    /// Para a documentação.
    pub title: String,
    pub version: String,
    pub description: String,
    /// O JSON Schema dos erros (o formato do `on_error_response`); vazio: o `problem+json`.
    pub error_schema: String,
    pub docs: ApiDocs,
    pub docs_path: String,
    pub docs_page: String,
    pub metrics: bool,
    pub metrics_token_env: String,
    pub metrics_days: u32,
    pub stats: ApiStats,
    pub stats_path: String,
    pub stats_page: String,
    pub stats_file: String,
    pub stats_days: u32,
    pub stats_calls: u32,
    /// Os sites que podem chamar a API pelo navegador, separados por `;`.
    pub cors_origins: String,
    /// Os cabeçalhos a mais que eles podem mandar, separados por `;`.
    pub cors_headers: String,
    /// Os proxies que dizem o endereço de quem chama, separados por `;`.
    pub trusted_proxies: String,
    /// O caminho das rotas sem diferenciar maiúsculas (o módulo pode mudar).
    pub case_insensitive_paths: bool,
    /// Os nomes dos parâmetros da query e do formulário sem diferenciar maiúsculas.
    pub case_insensitive_params: bool,
    /// O `%2F` do caminho vale como barra para achar a rota.
    pub decode_slashes: bool,
    pub compression: ApiCompression,
    /// As respostas das rotas também vão compactadas (o módulo e a rota podem mudar).
    pub compress_responses: bool,
    /// Quantas recusas do mesmo endereço o bloqueiam (0: nenhuma), em quanto tempo e por
    /// quanto tempo, em milissegundos.
    pub block_after: u32,
    pub block_window: u32,
    pub block_time: u32,
}

/// Uma rede: o endereço e quantos bits dele contam.
pub type Network = (std::net::IpAddr, u8);

/// Os endereços do `trusted_proxies`: um IP (`10.0.0.2`) ou uma rede (`172.16.0.0/12`).
pub fn proxy_list(text: &str) -> Result<Vec<Network>, String> {
    text.split([';', '\n', '\r'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|item| {
            let (ip, bits) = item.split_once('/').map_or((item, None), |(ip, b)| (ip, Some(b)));
            let network = ip.parse::<std::net::IpAddr>().ok().and_then(|ip| {
                let ip = ip.to_canonical();
                let most = if ip.is_ipv4() { 32 } else { 128 };
                Some((ip, bits.map_or(Some(most), |b| b.parse().ok())?)).filter(|(_, b)| *b <= most)
            });
            network.ok_or_else(|| format!("trusted_proxies: '{item}' não é um IP (10.0.0.2) nem uma rede (172.16.0.0/12)"))
        })
        .collect()
}

/// O endereço está numa das redes.
pub fn in_networks(ip: std::net::IpAddr, networks: &[Network]) -> bool {
    use std::net::IpAddr::{V4, V6};
    networks.iter().any(|(net, bits)| match (ip, net) {
        (V4(a), V4(b)) => (u32::from(a) ^ u32::from(*b)).checked_shr(32 - u32::from(*bits)).unwrap_or(0) == 0,
        (V6(a), V6(b)) => (u128::from(a) ^ u128::from(*b)).checked_shr(128 - u32::from(*bits)).unwrap_or(0) == 0,
        _ => false,
    })
}

/// As origens do `cors_origins`, como o navegador as manda (sem a barra do fim nem a porta padrão).
/// Uma que ele nunca mandaria (com caminho, sem `https://`) é um erro: a comparação falharia calada.
pub fn cors_list(text: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for item in text.split([';', '\n', '\r']).map(str::trim).filter(|o| !o.is_empty()) {
        let wrong = |why: &str| Err(format!("cors_origins: '{item}' {why} (o certo é como https://app.exemplo.com ou http://localhost:5173)"));
        let origin = if item == "*" {
            item.to_string()
        } else {
            let lower = item.trim_end_matches('/').to_ascii_lowercase();
            let Some((scheme, host)) = lower.split_once("://") else { return wrong("está sem o protocolo") };
            if scheme.is_empty() || host.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) {
                return wrong("não é um endereço");
            }
            if host.contains('*') {
                return wrong("tem curinga: cadastre cada subdomínio, ou só * para qualquer site");
            }
            if !host.chars().all(|c| c.is_ascii_alphanumeric() || "-._:[]".contains(c)) {
                return wrong("tem mais que o protocolo, o domínio e a porta");
            }
            let standard = match scheme {
                "http" => ":80",
                "https" => ":443",
                _ => "",
            };
            format!("{scheme}://{}", host.strip_suffix(standard).unwrap_or(host))
        };
        if !out.contains(&origin) {
            out.push(origin);
        }
    }
    Ok(out)
}

/// Os cabeçalhos do `cors_headers`, em minúsculas; `*`: os que o navegador pedir.
pub fn cors_header_list(text: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for item in text.split([';', ',', '\n', '\r']).map(str::trim).filter(|h| !h.is_empty()) {
        if item != "*" && !header_name(item) {
            return Err(format!("cors_headers: '{item}' não é o nome de um cabeçalho (o certo é como X-Empresa, ou * para qualquer um)"));
        }
        let name = item.to_ascii_lowercase();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    Ok(out)
}

/// Um nome de cabeçalho HTTP (o `token` da RFC 9110; o `*` sozinho não conta).
pub fn header_name(name: &str) -> bool {
    !name.is_empty() && name != "*" && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// Confere o que é do servidor.
pub fn check_server(server: &ServerInfo) -> Vec<Problem> {
    let problem = |message| Problem { form: server.form.clone(), component: server.name.clone(), message, pending: false };
    let pages = ApiPage::ALL.into_iter().filter(|p| !server.page_folder(*p).is_empty() && asset_folder(server.page_folder(*p)).is_none());
    let pages = pages.map(|p| format!("{}: a página fica numa pasta dos assets do projeto (assets/{}), e não em '{}'", p.property(), p.folder(), server.page_folder(p)));
    let stats = server.page_path(ApiPage::Stats);
    let off = (stats.is_some() && !server.metrics).then(|| "o stats_path mostra as métricas: ligue também o metrics".to_string());
    let same = (stats.is_some() && stats == server.page_path(ApiPage::Docs)).then(|| "o docs_path e o stats_path não podem ser o mesmo".to_string());
    let schema = server.error_schema.trim();
    let schema = (!schema.is_empty() && !matches!(serde_json::from_str::<Value>(schema), Ok(Value::Object(_)))).then(|| "o error_schema é um JSON Schema: um objeto JSON, como {\"type\": \"object\"}".to_string());
    let block = (server.block_after > 0 && (server.block_window == 0 || server.block_time == 0)).then(|| "o block_after conta as recusas no block_window e bloqueia pelo block_time: os dois precisam de um tempo".to_string());
    cors_list(&server.cors_origins).err().into_iter().chain(cors_header_list(&server.cors_headers).err()).chain(proxy_list(&server.trusted_proxies).err()).chain(pages).chain(off).chain(same).chain(schema).chain(block).map(problem).collect()
}

impl ServerInfo {
    /// O modo de credencial de um pedido de teste, se ninguém disser: o primeiro (sem nenhum, o token
    /// de um provedor, que também vai no `Bearer`).
    pub fn default_mode(&self) -> ApiAuth {
        self.auth.modes().first().copied().unwrap_or_default()
    }

    /// Onde chamar a partir deste computador (`http://127.0.0.1:8080`).
    pub fn origin(&self) -> String {
        let host = match self.address.trim() {
            "" | "0.0.0.0" | "::" | "localhost" => "127.0.0.1".to_string(),
            ip if ip.contains(':') => format!("[{ip}]"),
            ip => ip.to_string(),
        };
        format!("http://{host}:{}", self.port)
    }
}

/// O `ApiServer` de um DataModule gravado.
pub fn server_in(layout: &Value) -> Option<ServerInfo> {
    fn find(node: &Value) -> Option<&Value> {
        if node["class"] == "ApiServer" {
            return Some(node);
        }
        children(node).find_map(find)
    }
    let root = layout.get("root").unwrap_or(layout);
    let node = find(root)?;
    let header = text(node, "api_key_header");
    Some(ServerInfo {
        form: text(root, "name"),
        name: text(node, "name"),
        address: text(node, "address"),
        port: node["port"].as_u64().and_then(|p| u16::try_from(p).ok()).unwrap_or(DEFAULT_PORT),
        base_path: text(node, "base_path"),
        auth: match &node["auth"] {
            Value::Null => ApiAuthModes::default(),
            _ => ApiAuthModes::parse(&text(node, "auth")).unwrap_or_default(),
        },
        api_key_header: if header.is_empty() { DEFAULT_KEY_HEADER.into() } else { header },
        title: text(node, "title"),
        version: text(node, "version"),
        description: text(node, "description"),
        error_schema: text(node, "error_schema"),
        docs: choice(node, "docs"),
        docs_path: if node["docs_path"].is_null() { DEFAULT_DOCS_PATH.into() } else { text(node, "docs_path") },
        docs_page: text(node, "docs_page"),
        metrics: node["metrics"].as_bool().unwrap_or(false),
        metrics_token_env: text(node, "metrics_token_env"),
        metrics_days: node["metrics_days"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
        stats: choice(node, "stats"),
        stats_path: text(node, "stats_path"),
        stats_page: text(node, "stats_page"),
        stats_file: text(node, "stats_file"),
        stats_days: node["stats_days"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(DEFAULT_STATS_DAYS),
        stats_calls: node["stats_calls"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(DEFAULT_STATS_CALLS),
        cors_origins: text(node, "cors_origins"),
        cors_headers: text(node, "cors_headers"),
        trusted_proxies: text(node, "trusted_proxies"),
        case_insensitive_paths: node["case_insensitive_paths"].as_bool().unwrap_or(false),
        case_insensitive_params: node["case_insensitive_params"].as_bool().unwrap_or(false),
        decode_slashes: node["decode_slashes"].as_bool().unwrap_or(false),
        compression: choice(node, "compression"),
        compress_responses: node["compress_responses"].as_bool().unwrap_or(true),
        block_after: number(node, "block_after"),
        block_window: if node["block_window"].is_null() { DEFAULT_BLOCK_WINDOW } else { number(node, "block_window") },
        block_time: if node["block_time"].is_null() { DEFAULT_BLOCK_TIME } else { number(node, "block_time") },
    })
}

/// A porta de um `ApiServer` novo.
pub const DEFAULT_PORT: u16 = 8080;
/// Por quantos dias um `ApiServer` novo guarda as estatísticas, e quantas chamadas de cada rota.
pub const DEFAULT_STATS_DAYS: u32 = 30;
pub const DEFAULT_STATS_CALLS: u32 = 10_000;
/// Em quanto tempo contar as recusas de um endereço (um minuto) e por quanto tempo bloqueá-lo (15).
pub const DEFAULT_BLOCK_WINDOW: u32 = 60_000;
pub const DEFAULT_BLOCK_TIME: u32 = 15 * 60_000;
/// O caminho da documentação de um `ApiServer` novo.
pub const DEFAULT_DOCS_PATH: &str = "/docs";
/// O cabeçalho da chave de um `ApiServer` novo.
pub const DEFAULT_KEY_HEADER: &str = "X-Api-Key";

/// Um pedido pronto para mandar a uma rota (o Testar da tela Rotas, o `aylis-tool routes`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    /// Um formulário no lugar do `body`: os campos, na ordem.
    pub form: Vec<(String, CallPart)>,
}

/// Um campo de um formulário a mandar.
#[derive(Clone, Debug, PartialEq)]
pub enum CallPart {
    Text(String),
    /// O caminho do arquivo neste computador.
    File(String),
}

/// Um formulário pronto: o `Content-Type` e o corpo. `read` lê cada arquivo.
pub fn form_body(parts: &[(String, CallPart)], read: impl Fn(&str) -> Result<Vec<u8>, String>) -> Result<(String, Vec<u8>), String> {
    let escape = |s: &str| s.replace('"', "%22").replace('\r', "%0D").replace('\n', "%0A");
    let parts: Vec<(String, Vec<u8>)> = parts
        .iter()
        .map(|(name, part)| {
            let head = format!("Content-Disposition: form-data; name=\"{}\"", escape(name));
            Ok(match part {
                CallPart::Text(text) => (format!("{head}\r\n\r\n"), text.clone().into_bytes()),
                CallPart::File(path) => {
                    let file = path.rsplit(['/', '\\']).next().unwrap_or_default();
                    let kind = crate::context::content_type_of(file.rsplit_once('.').map_or("", |(_, e)| e));
                    (format!("{head}; filename=\"{}\"\r\nContent-Type: {kind}\r\n\r\n", escape(file)), read(path)?)
                }
            })
        })
        .collect::<Result<_, String>>()?;
    // Uma marca que nenhum conteúdo tem.
    let mark = (0u64..)
        .map(|n| format!("aylis-form-{n:08}"))
        .find(|m| !parts.iter().any(|(_, bytes)| bytes.windows(m.len()).any(|w| w == m.as_bytes())))
        .unwrap_or_default();
    let mut out = Vec::new();
    for (head, bytes) in parts {
        out.extend_from_slice(format!("--{mark}\r\n{head}").as_bytes());
        out.extend_from_slice(&bytes);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{mark}--\r\n").as_bytes());
    Ok((format!("multipart/form-data; boundary={mark}"), out))
}

/// Monta o pedido de uma rota com os valores em texto (nome, valor; vazio: não manda). Um valor
/// que não serve para o tipo vai como texto: é para ver a recusa da API. A credencial é o token,
/// a chave ou `usuario:senha`, conforme o modo (um dos do `auth` do servidor).
pub fn call(server: &ServerInfo, module: &Module, route: &Route, values: &[(String, String)], mode: ApiAuth, credential: &str) -> Result<Call, String> {
    let mut url = module.full_path(&server.base_path, route);
    let params = route.checked_params(&url)?;
    let (mut query, mut headers, mut body, mut form) = (Vec::new(), Vec::new(), serde_json::Map::new(), Vec::new());
    let files = params.iter().any(|p| p.kind.is_file());
    for p in &params {
        let value = values.iter().find(|(n, _)| *n == p.name).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
        let Some(value) = value else {
            if p.place == ParamPlace::Path {
                return Err(format!("informe {}: ele faz parte do caminho", p.name));
            }
            continue;
        };
        match p.place {
            ParamPlace::Path => url = url.replace(&format!("{{{}}}", p.name), &percent_encode(value)),
            ParamPlace::Query | ParamPlace::Form if p.kind == ParamType::List => query.extend(value.split(';').map(|v| format!("{}={}", p.name, percent_encode(v.trim())))),
            ParamPlace::Query | ParamPlace::Form => query.push(format!("{}={}", p.name, percent_encode(value))),
            ParamPlace::Header => headers.push((p.name.clone(), header_value(value)?)),
            ParamPlace::Body if p.kind == ParamType::Files => form.extend(value.split(';').map(|v| (p.name.clone(), CallPart::File(v.trim().into())))),
            ParamPlace::Body if files => form.push((p.name.clone(), if p.kind == ParamType::File { CallPart::File(value.trim().into()) } else { CallPart::Text(value.into()) })),
            ParamPlace::Body => {
                let value = match p.kind {
                    ParamType::Text | ParamType::Date => Value::from(value),
                    _ => serde_json::from_str(value).unwrap_or_else(|_| Value::from(value)),
                };
                body.insert(p.name.clone(), value);
            }
        }
    }
    let credential = credential.trim();
    if !credential.is_empty() {
        let (name, value) = match mode {
            ApiAuth::Jwt => ("Authorization", format!("Bearer {}", credential.trim_start_matches("Bearer "))),
            ApiAuth::ApiKey => (server.api_key_header.as_str(), credential.to_string()),
            ApiAuth::Basic => ("Authorization", format!("Basic {}", aylis_core::image::encode_base64(credential.as_bytes()))),
            ApiAuth::Custom => ("Authorization", credential.to_string()),
        };
        headers.push((name.to_string(), header_value(&value)?));
    }
    if !query.is_empty() {
        url = format!("{url}?{}", query.join("&"));
    }
    let body = params.iter().any(|p| p.place == ParamPlace::Body && !files).then(|| Value::Object(body).to_string());
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    Ok(Call { method: route.method.verb(), url: format!("{}{url}", server.origin()), headers, body, form })
}

/// Um valor de cabeçalho, sem quebra de linha (que abriria outro cabeçalho).
fn header_value(text: &str) -> Result<String, String> {
    if text.chars().any(char::is_control) {
        return Err("um cabeçalho não aceita quebra de linha".into());
    }
    Ok(text.to_string())
}

pub(crate) fn percent_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Um provedor de login externo (o `ApiOpenId`), como está no componente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Provider {
    pub form: String,
    pub name: String,
    pub issuer: String,
    pub audience: String,
    pub permissions_claim: String,
    pub user_prefix: String,
    pub enabled: bool,
}

/// O prefixo de usuário de um `ApiOpenId` novo.
pub const DEFAULT_USER_PREFIX: &str = "openid:";
/// O campo das permissões de um `ApiOpenId` novo.
pub const DEFAULT_PERMISSIONS_CLAIM: &str = "permissions";

impl Provider {
    /// Os públicos aceitos, um por um.
    pub fn audiences(&self) -> Vec<String> {
        self.audience.split(';').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect()
    }
}

/// Um endereço de onde se aceitam as chaves de um provedor: `https`, ou `http` neste computador (um
/// Keycloak de desenvolvimento). Por `http` na rede, quem estivesse no caminho trocaria as chaves.
pub fn is_safe_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let host = if authority.starts_with('[') { authority.split_inclusive(']').next().unwrap_or_default() } else { authority.split(':').next().unwrap_or_default() };
    scheme == "https" || scheme == "http" && matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

/// Confere os provedores ligados.
pub fn check_providers(providers: &[Provider]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (i, p) in providers.iter().enumerate().filter(|(_, p)| p.enabled) {
        let mut problem = |message: String| out.push(Problem { form: p.form.clone(), component: p.name.clone(), message, pending: false });
        if !is_safe_url(p.issuer.trim()) {
            problem(format!("issuer inválido: '{}' (o endereço https do provedor)", p.issuer));
        }
        if p.audiences().is_empty() {
            // Sem isso, um token que o provedor deu a qualquer outro site serviria aqui.
            problem("diga no audience o código do seu aplicativo no provedor".into());
        }
        if p.user_prefix.trim().is_empty() {
            problem("o user_prefix não pode ficar vazio: ele impede que um usuário do provedor se passe por um dos seus".into());
        }
        if let Some(other) = providers[..i].iter().find(|o| o.enabled && (o.issuer.trim() == p.issuer.trim() || o.user_prefix.trim() == p.user_prefix.trim())) {
            problem(format!("repete o issuer ou o user_prefix de {}", other.name));
        }
    }
    out
}

/// Os provedores de um DataModule gravado.
pub fn providers_in(layout: &Value) -> Vec<Provider> {
    fn walk(node: &Value, form: &str, out: &mut Vec<Provider>) {
        if node["class"] == "ApiOpenId" {
            let or = |key: &str, default: &str| if node[key].is_null() { default.to_string() } else { text(node, key) };
            out.push(Provider {
                form: form.to_string(),
                name: text(node, "name"),
                issuer: text(node, "issuer"),
                audience: text(node, "audience"),
                permissions_claim: or("permissions_claim", DEFAULT_PERMISSIONS_CLAIM),
                user_prefix: or("user_prefix", DEFAULT_USER_PREFIX),
                enabled: node["enabled"].as_bool().unwrap_or(true),
            });
        }
        children(node).for_each(|c| walk(c, form, out));
    }
    let root = layout.get("root").unwrap_or(layout);
    let mut out = Vec::new();
    walk(root, root["name"].as_str().unwrap_or_default(), &mut out);
    out
}

/// Uma tarefa agendada (o `ApiTask`), como está no componente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub form: String,
    pub name: String,
    /// Milissegundos; 0: só pelas horas do `at`.
    pub every: u32,
    pub at: String,
    pub handler: String,
    pub enabled: bool,
}

/// O menor `every`.
pub const SHORTEST_TASK: u32 = 1000;

/// Quando uma tarefa roda.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    every: i64,
    /// Os segundos do dia, na hora local.
    at: Vec<i64>,
}

const DAY: i64 = 86_400;

impl Task {
    pub fn schedule(&self) -> Result<Schedule, String> {
        let at = self.at.split(';').map(str::trim).filter(|t| !t.is_empty()).map(|text| {
            let time = aylis_core::Time::parse_iso(text).ok_or_else(|| format!("at: '{text}' não é uma hora (03:00)"))?;
            Ok(i64::from(time.hour()) * 3600 + i64::from(time.minute()) * 60 + i64::from(time.second()))
        }).collect::<Result<Vec<i64>, String>>()?;
        if at.is_empty() && self.every == 0 {
            return Err("diga de quanto em quanto tempo ela roda (every) ou as horas do dia (at)".into());
        }
        if self.every != 0 && self.every < SHORTEST_TASK {
            return Err("o every é de no mínimo 1 segundo".into());
        }
        Ok(Schedule { every: i64::from(self.every), at })
    }
}

impl Schedule {
    /// A próxima hora depois de `after`, em milissegundos desde 1970 (UTC).
    pub fn next(&self, after: i64) -> Option<i64> {
        self.next_in(after, aylis_core::platform::local_offset)
    }

    fn next_in(&self, after: i64, offset: impl Fn(i64) -> i64) -> Option<i64> {
        let every = (self.every > 0).then(|| (after.div_euclid(self.every) + 1) * self.every);
        let now = after.div_euclid(1000);
        let today = (now + offset(now)).div_euclid(DAY);
        let times = self.at.iter().filter_map(|time| {
            // Três dias: na troca do horário de verão, a hora de hoje pode já ter passado.
            (0..3).find_map(|d| {
                let local = (today + d) * DAY + time;
                let utc = local - offset(local - offset(local));
                Some(utc * 1000).filter(|t| *t > after)
            })
        });
        times.chain(every).min()
    }

    /// Por quanto tempo lembrar que uma hora já rodou: passa da diferença entre os relógios das cópias.
    pub fn memory(&self) -> std::time::Duration {
        std::time::Duration::from_secs(DAY as u64)
    }
}

/// Confere as tarefas ligadas.
pub fn check_tasks(tasks: &[Task]) -> Vec<Problem> {
    let mut out = Vec::new();
    for t in tasks.iter().filter(|t| t.enabled) {
        let mut problem = |message: String, pending| out.push(Problem { form: t.form.clone(), component: t.name.clone(), message, pending });
        if let Err(e) = t.schedule() {
            problem(e, false);
        }
        match t.handler.trim() {
            "" => problem("a tarefa está sem handler".into(), true),
            h if !is_identifier(h) => problem(format!("handler inválido: '{h}'"), false),
            _ => {}
        }
    }
    out
}

/// As tarefas de um DataModule gravado.
pub fn tasks_in(layout: &Value) -> Vec<Task> {
    fn walk(node: &Value, form: &str, out: &mut Vec<Task>) {
        if node["class"] == "ApiTask" {
            out.push(Task { form: form.to_string(), name: text(node, "name"), every: number(node, "every"), at: text(node, "at"), handler: text(node, "handler"), enabled: node["enabled"].as_bool().unwrap_or(true) });
        }
        children(node).for_each(|c| walk(c, form, out));
    }
    let root = layout.get("root").unwrap_or(layout);
    let mut out = Vec::new();
    walk(root, root["name"].as_str().unwrap_or_default(), &mut out);
    out
}

/// Os arquivos de um site (o `ApiFiles`), como estão no componente.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub form: String,
    pub name: String,
    pub path: String,
    pub source: ApiFilesSource,
    pub folder: String,
    pub index: String,
    pub single_page: bool,
    /// Milissegundos.
    pub cache_browser: u32,
    /// O `Content-Security-Policy` das respostas; vazio: nenhum.
    pub content_security_policy: String,
    pub enabled: bool,
}

/// No `content_security_policy`, os hashes dos scripts escritos na própria página.
pub const CSP_SCRIPTS: &str = "{scripts}";

/// A página de um `ApiFiles` novo.
pub const DEFAULT_INDEX: &str = "index.html";

impl Default for Site {
    fn default() -> Self {
        Self { form: String::new(), name: String::new(), path: "/".into(), source: ApiFilesSource::default(), folder: String::new(), index: DEFAULT_INDEX.into(), single_page: false, cache_browser: 0, content_security_policy: String::new(), enabled: true }
    }
}

impl Site {
    /// O caminho em que atende, sem a barra do fim (`/app`; a raiz: `/`).
    pub fn full_path(&self) -> String {
        join_path(&[&self.path])
    }

    /// A pasta dentro do projeto, com `/` e sem a barra do fim (`assets/site`).
    pub fn project_folder(&self) -> Result<String, String> {
        asset_folder(&self.folder).ok_or_else(|| format!("com source = project, a pasta fica dentro dos assets do projeto (assets/site), e não em '{}'", self.folder))
    }
}

/// Uma pasta dos `assets` do projeto, com `/` e sem a barra do fim. `None`: fora deles, que são os que
/// vão no executável, ou os `assets` inteiros, que têm também os arquivos do programa.
pub fn asset_folder(folder: &str) -> Option<String> {
    let folder = folder.trim().replace('\\', "/");
    let parts: Vec<&str> = folder.trim_start_matches("./").split('/').filter(|p| !p.is_empty()).collect();
    (parts.len() >= 2 && parts[0] == "assets" && !parts.iter().any(|p| p.starts_with('.') || p.contains(':'))).then(|| parts.join("/"))
}

/// Uma das páginas que a própria API mostra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiPage {
    Docs,
    Stats,
}

impl ApiPage {
    pub const ALL: [ApiPage; 2] = [ApiPage::Docs, ApiPage::Stats];

    /// A propriedade do `ApiServer` com a pasta da página personalizada.
    pub fn property(self) -> &'static str {
        match self {
            ApiPage::Docs => "docs_page",
            ApiPage::Stats => "stats_page",
        }
    }

    /// O projeto da página pronta, em `crates/aylis-api/pages`.
    pub fn project(self) -> &'static str {
        match self {
            ApiPage::Docs => "ApiDocs",
            ApiPage::Stats => "ApiStats",
        }
    }

    /// A pasta da pronta em `resources/pages`, e a sugerida para a personalizada nos `assets`.
    pub fn folder(self) -> &'static str {
        match self {
            ApiPage::Docs => "docs",
            ApiPage::Stats => "stats",
        }
    }
}

impl ServerInfo {
    /// O caminho de uma página; `None`: o servidor não a mostra.
    pub fn page_path(&self, page: ApiPage) -> Option<String> {
        let (on, path) = match page {
            ApiPage::Docs => (self.docs != ApiDocs::Off, &self.docs_path),
            ApiPage::Stats => (self.stats != ApiStats::Off, &self.stats_path),
        };
        (on && !path.trim().is_empty()).then(|| join_path(&[path])).map(|p| p.trim_end_matches('/').to_string())
    }

    /// A pasta da personalizada (vazia: a pronta).
    pub fn page_folder(&self, page: ApiPage) -> &str {
        match page {
            ApiPage::Docs => self.docs_page.trim(),
            ApiPage::Stats => self.stats_page.trim(),
        }
    }
}

/// Confere os sites ligados.
pub fn check_sites(sites: &[Site]) -> Vec<Problem> {
    let mut out = Vec::new();
    for (i, s) in sites.iter().enumerate().filter(|(_, s)| s.enabled) {
        let mut problem = |message: String| out.push(Problem { form: s.form.clone(), component: s.name.clone(), message, pending: false });
        match path_params(&s.full_path()) {
            Ok(params) if params.is_empty() => {}
            Ok(_) => problem("o caminho dos arquivos não tem parâmetros".into()),
            Err(e) => problem(e),
        }
        match s.source {
            ApiFilesSource::Folder if s.folder.trim().is_empty() => problem("diga no folder a pasta dos arquivos, ou use source = memory".into()),
            ApiFilesSource::Project => {
                if let Err(e) = s.project_folder() {
                    problem(e);
                }
            }
            _ => {}
        }
        let index = s.index.trim();
        if index.is_empty() || index.contains(['/', '\\', ':']) || index.starts_with('.') {
            problem(format!("index_page inválido: '{}' (o nome da página, como index.html)", s.index));
        }
        // Um cabeçalho que não sai deixaria o site sem a proteção que alguém achou que pôs.
        if !s.content_security_policy.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
            problem("content_security_policy: numa linha só, sem acentos (default-src 'self'; img-src *)".into());
        }
        if let Some(other) = sites[..i].iter().find(|o| o.enabled && o.full_path() == s.full_path()) {
            problem(format!("o caminho {} já é do {}", s.full_path(), other.name));
        }
    }
    out
}

/// Os sites de um DataModule gravado.
pub fn sites_in(layout: &Value) -> Vec<Site> {
    fn walk(node: &Value, form: &str, out: &mut Vec<Site>) {
        if node["class"] == "ApiFiles" {
            let or = |key: &str, default: &str| if node[key].is_null() { default.to_string() } else { text(node, key) };
            out.push(Site {
                form: form.to_string(),
                name: text(node, "name"),
                path: or("path", "/"),
                source: choice(node, "source"),
                folder: text(node, "folder"),
                index: or("index_page", DEFAULT_INDEX),
                single_page: node["single_page"].as_bool().unwrap_or(false),
                cache_browser: number(node, "cache_browser"),
                content_security_policy: text(node, "content_security_policy"),
                enabled: node["enabled"].as_bool().unwrap_or(true),
            });
        }
        children(node).for_each(|c| walk(c, form, out));
    }
    let root = layout.get("root").unwrap_or(layout);
    let mut out = Vec::new();
    walk(root, root["name"].as_str().unwrap_or_default(), &mut out);
    out
}

/// Os módulos de um DataModule gravado (o JSON do form).
pub fn modules_in(layout: &Value) -> Vec<Module> {
    fn walk(node: &Value, form: &str, out: &mut Vec<Module>) {
        if node["class"] == "ApiModule" {
            out.push(Module {
                form: form.to_string(),
                name: text(node, "name"),
                title: text(node, "title"),
                path: text(node, "path"),
                description: text(node, "description"),
                enabled: node["enabled"].as_bool().unwrap_or(true),
                case_insensitive_paths: choice(node, "case_insensitive_paths"),
                case_insensitive_params: choice(node, "case_insensitive_params"),
                compression: choice(node, "compression"),
                compress_responses: choice(node, "compress_responses"),
                routes: children(node)
                    .flat_map(|c| match c["class"].as_str() {
                        Some("ApiRoute") => route_in(c).each_method(),
                        Some("ApiTable") => std::sync::Arc::new(crate::crud::table_in(c)).routes(),
                        _ => Vec::new(),
                    })
                    .collect(),
            });
            return;
        }
        children(node).for_each(|c| walk(c, form, out));
    }
    let root = layout.get("root").unwrap_or(layout);
    let mut out = Vec::new();
    walk(root, root["name"].as_str().unwrap_or_default(), &mut out);
    out
}

/// Os módulos com o que eles tomam do servidor já decidido (o `inherit` vira o valor dele).
pub fn with_server(server: Option<&ServerInfo>, mut modules: Vec<Module>) -> Vec<Module> {
    let (paths, params) = server.map_or((false, false), |s| (s.case_insensitive_paths, s.case_insensitive_params));
    let (compression, responses) = server.map_or((ApiCompression::default(), true), |s| (s.compression, s.compress_responses));
    let fixed = |on: bool| if on { ApiInherit::Yes } else { ApiInherit::No };
    for m in &mut modules {
        m.case_insensitive_paths = fixed(m.case_insensitive_paths.resolve(paths));
        m.case_insensitive_params = fixed(m.case_insensitive_params.resolve(params));
        m.compression = m.compression.resolve(compression).into();
        m.compress_responses = fixed(m.compress_responses.resolve(responses));
    }
    modules
}

/// O caminho de uma rota para comparar sem maiúsculas: a parte fixa em minúsculas, os
/// `{parâmetros}` como estão.
pub fn folded_path(path: &str) -> String {
    path.split('/').map(|p| if p.starts_with('{') { p.to_string() } else { p.to_ascii_lowercase() }).collect::<Vec<_>>().join("/")
}

/// Os erros dos parâmetros das rotas de um form (`rotX: parâmetro com nome inválido...`): o que
/// impede a rota de entrar no código gerado. O MCP recusa, na hora de mudar o form, o que traz um
/// erro novo (antes ele só aparecia ao executar; relatado por um app, 18/12).
pub fn param_problems(layout: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for m in modules_in(layout) {
        for r in m.routes.iter().filter(|r| r.table.is_none()) {
            if let Err(e) = r.checked_params(&m.full_path("", r)) {
                out.push(format!("{}.{}: {e}", m.form, r.name));
            }
        }
    }
    out
}

pub(crate) fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

/// `cliente {id}` e `cliente {codigo}` são o mesmo nome do cache, com o valor de cada rota.
fn without_values(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some((before, (_, after))) = rest.split_once('{').and_then(|(b, r)| Some((b, r.split_once('}')?))) {
        out.push_str(before);
        out.push_str("{}");
        rest = after;
    }
    out + rest
}

/// Um texto; a propriedade de lista também pode estar gravada como lista do JSON.
pub(crate) fn text(node: &Value, key: &str) -> String {
    match &node[key] {
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(";"),
        other => other.as_str().unwrap_or_default().to_string(),
    }
}

pub(crate) fn choice<T: PropEnum + Default>(node: &Value, key: &str) -> T {
    node[key].as_str().and_then(T::from_name).unwrap_or_default()
}

pub(crate) fn number(node: &Value, key: &str) -> u32 {
    node[key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

fn route_in(node: &Value) -> Route {
    let methods = match &node["methods"] {
        Value::Null => crate::ApiMethods::GET,
        Value::Array(list) => crate::ApiMethods::from_names(list.iter().filter_map(Value::as_str)).unwrap_or(crate::ApiMethods::NONE),
        other => crate::ApiMethods::parse(other.as_str().unwrap_or_default()).unwrap_or(crate::ApiMethods::NONE),
    };
    Route {
        name: text(node, "name"),
        kind: choice(node, "kind"),
        method: methods.first(),
        methods,
        path: text(node, "path"),
        access: choice(node, "access"),
        permission: text(node, "permission"),
        handler: text(node, "handler"),
        summary: text(node, "summary"),
        // A lista vai no form como JSON ou como o texto dele.
        params: match &node["params"] {
            Value::String(s) => params_from_text(s),
            other => serde_json::from_value(other.clone()).unwrap_or_default(),
        },
        rules: match &node["rules"] {
            Value::String(s) => rules_from_text(s),
            other => serde_json::from_value(other.clone()).unwrap_or_default(),
        },
        stream_body: node["stream_body"].as_bool().unwrap_or(false),
        max_body: node["max_body"].as_i64().unwrap_or(0),
        max_concurrent: number(node, "max_concurrent"),
        lock_by: text(node, "lock_by"),
        lock_name: text(node, "lock_name"),
        when_busy: choice(node, "when_busy"),
        rate_limit: number(node, "rate_limit"),
        rate_by: choice(node, "rate_by"),
        repeat: choice(node, "repeat"),
        repeat_window: number(node, "repeat_window"),
        cache_time: number(node, "cache_time"),
        cache_by: choice(node, "cache_by"),
        cache_names: text(node, "cache_names"),
        cache_browser: number(node, "cache_browser"),
        cache_clear: text(node, "cache_clear"),
        compression: choice(node, "compression"),
        compress_responses: choice(node, "compress_responses"),
        description: text(node, "description"),
        replies: match &node["replies"] {
            Value::String(s) => replies_from_text(s),
            other => serde_json::from_value(other.clone()).unwrap_or_default(),
        },
        deprecated: node["deprecated"].as_bool().unwrap_or(false),
        enabled: node["enabled"].as_bool().unwrap_or(true),
        table: None,
    }
}

/// As respostas do texto de uma propriedade `replies`.
pub fn replies_from_text(text: &str) -> Vec<ApiReply> {
    serde_json::from_str(text).unwrap_or_default()
}

/// As regras do texto de uma propriedade `rules`.
pub fn rules_from_text(text: &str) -> Vec<ApiRule> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Os parâmetros do texto de uma propriedade `params`.
pub fn params_from_text(text: &str) -> Vec<ApiParam> {
    serde_json::from_str(text).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;

    fn schedule(every: u32, at: &str) -> Result<Schedule, String> {
        Task { every, at: at.into(), ..Default::default() }.schedule()
    }

    #[test]
    fn the_next_time_of_a_task() {
        let at = |text: &str| aylis_core::DateTime::parse_iso(text).unwrap().to_unix();
        let brasilia = |_| -3 * HOUR;
        // Às 3h de Brasília são 6h em UTC.
        let night = schedule(0, "03:00; 15:30").unwrap();
        let next = |after: &str| night.next_in(at(after) * 1000, brasilia).unwrap() / 1000;
        assert_eq!(next("2026-12-16T05:59:59"), at("2026-12-16T06:00:00"));
        assert_eq!(next("2026-12-16T06:00:00"), at("2026-12-16T18:30:00"), "a mesma hora não volta");
        assert_eq!(next("2026-12-16T18:30:00"), at("2026-12-17T06:00:00"));
        // De hora em hora, na hora cheia; com os dois, o que vier antes.
        let both = schedule(3_600_000, "03:10").unwrap();
        assert_eq!(both.next_in(at("2026-12-16T05:12:00") * 1000, brasilia), Some(at("2026-12-16T06:00:00") * 1000));
        assert_eq!(both.next_in(at("2026-12-16T06:00:00") * 1000, brasilia), Some(at("2026-12-16T06:10:00") * 1000));
    }

    #[test]
    fn the_day_the_clock_changes() {
        // O relógio volta uma hora à 0h (o fim do horário de verão): 2h → 3h UTC de diferença.
        let change = 1_000 * DAY;
        let offset = |utc: i64| if utc < change { -2 * HOUR } else { -3 * HOUR };
        let s = schedule(0, "03:00").unwrap();
        let mut after = (change - DAY) * 1000;
        let mut gaps = Vec::new();
        for _ in 0..4 {
            let next = s.next_in(after, offset).unwrap();
            assert_eq!((next / 1000 + offset(next / 1000)).rem_euclid(DAY), 3 * HOUR, "sempre às 3h do lugar");
            gaps.push((next - after) / 1000);
            after = next;
        }
        assert_eq!(gaps[1..], [25 * HOUR, DAY, DAY]);
    }

    #[test]
    fn a_task_without_a_time_is_a_problem() {
        assert!(schedule(0, "").unwrap_err().contains("every"));
        assert!(schedule(500, "").unwrap_err().contains("1 segundo"));
        assert!(schedule(0, "25:00").unwrap_err().contains("25:00"));
        let layout = serde_json::json!({ "root": { "class": "DataModule", "name": "dm", "children": [
            { "class": "ApiTask", "name": "a", "at": ["03:00", "04:00"], "handler": "limpar" },
            { "class": "ApiTask", "name": "b", "every": 60000 },
            { "class": "ApiTask", "name": "c", "handler": "x y", "every": 60000 },
            { "class": "ApiTask", "name": "d", "enabled": false }] } });
        let found: Vec<_> = check_tasks(&tasks_in(&layout)).into_iter().map(|p| (p.component, p.pending)).collect();
        assert_eq!(found, [("b".to_string(), true), ("c".to_string(), false)]);
    }
}
