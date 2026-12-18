//! O documento OpenAPI como a página o usa: as rotas, o pedido de teste montado com o que foi
//! preenchido e o código para copiar. Sem tela: dá para testar sozinho.

use aylis::json::serde_json::{self, Value};

/// Como a rota conversa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Http,
    WebSocket,
    Events,
}

/// Uma rota do documento.
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub id: String,
    pub group: String,
    /// `GET`, `POST`...
    pub verb: String,
    pub path: String,
    pub kind: Kind,
    pub op: Value,
    /// Onde a busca procura.
    words: String,
}

impl Route {
    /// O que aparece na etiqueta: o método ou o tipo da conexão.
    pub fn label(&self) -> &str {
        match self.kind {
            Kind::Http => &self.verb,
            Kind::WebSocket => "WS",
            Kind::Events => "SSE",
        }
    }

    pub fn title(&self) -> String {
        format!("{} {}", self.label(), self.path)
    }

    pub fn matches(&self, words: &[String]) -> bool {
        words.iter().all(|w| self.words.contains(w))
    }
}

const VERBS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// As rotas, na ordem dos assuntos do documento.
pub fn routes(spec: &Value) -> Vec<Route> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut all = Vec::new();
    for tag in spec["tags"].as_array().into_iter().flatten() {
        for (path, item) in spec["paths"].as_object().into_iter().flatten() {
            for verb in VERBS {
                let op = &item[verb];
                if !op["tags"].as_array().is_some_and(|t| t.contains(&tag["name"])) {
                    continue;
                }
                let kind = match op["x-aylis-kind"].as_str() {
                    Some("websocket") => Kind::WebSocket,
                    Some("events") => Kind::Events,
                    _ => Kind::Http,
                };
                let mut route = Route { id: text(&op["operationId"]), group: text(&tag["name"]), verb: verb.to_uppercase(), path: path.clone(), kind, op: op.clone(), words: String::new() };
                route.words = format!("{} {} {}", route.title(), text(&op["summary"]), route.group).to_lowercase();
                all.push(route);
            }
        }
    }
    all
}

/// Onde um campo vai no pedido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Path,
    Query,
    Header,
    /// Um campo de um formulário.
    Form,
    /// O corpo inteiro é um arquivo.
    File,
}

/// Um campo para preencher.
#[derive(Clone, Debug)]
pub struct Field {
    pub name: String,
    pub place: Place,
    pub required: bool,
    pub schema: Value,
    pub description: String,
}

impl Field {
    pub fn is_list(&self) -> bool {
        self.schema["type"] == "array"
    }

    /// Recebe arquivos.
    pub fn is_file(&self) -> bool {
        let one = if self.is_list() { &self.schema["items"] } else { &self.schema };
        self.place == Place::File || one["format"] == "binary"
    }

    /// Os valores aceitos, quando são fixos e só um vale.
    pub fn choices(&self) -> Option<Vec<String>> {
        if self.is_list() {
            return None;
        }
        if self.schema["type"] == "boolean" {
            return Some(vec!["true".into(), "false".into()]);
        }
        self.schema["enum"].as_array().map(|all| all.iter().map(plain).collect())
    }

    /// O que ele aceita, numa linha. `default_word`: a palavra "padrão" no idioma da página.
    pub fn about(&self, default_word: &str) -> String {
        let s = &self.schema;
        let kind = s["type"].as_str().unwrap_or("json");
        let mut out = vec![s["format"].as_str().filter(|f| *f != "int64").map_or(kind.to_string(), |f| format!("{kind} ({f})"))];
        let limit = |names: [&str; 3]| names.iter().find_map(|n| s.get(*n)).map(plain);
        let (low, high) = (limit(["minimum", "minLength", "minItems"]), limit(["maximum", "maxLength", "maxItems"]));
        if low.is_some() || high.is_some() {
            out.push(format!("{}…{}", low.unwrap_or_default(), high.unwrap_or_default()));
        }
        if let Some(values) = s["enum"].as_array().or_else(|| s["items"]["enum"].as_array()) {
            out.push(values.iter().map(plain).collect::<Vec<_>>().join(" | "));
        }
        if let Some(value) = s.get("default") {
            out.push(format!("{default_word}: {}", plain(value)));
        }
        out.join(" · ")
    }
}

/// Um valor como se escreve num campo.
pub fn plain(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_string)
}

/// Um valor como se mostra: o JSON arrumado em linhas.
pub fn pretty(value: &Value) -> String {
    value.as_str().map_or_else(|| serde_json::to_string_pretty(value).unwrap_or_default(), str::to_string)
}

/// Os parâmetros da rota (o caminho, a consulta e os cabeçalhos).
pub fn parameters(op: &Value) -> Vec<Field> {
    let place = |p: &Value| match p["in"].as_str() {
        Some("path") => Place::Path,
        Some("header") => Place::Header,
        _ => Place::Query,
    };
    let field = |p: &Value| Field { name: plain(&p["name"]), place: place(p), required: p["required"] == true, schema: p["schema"].clone(), description: p["description"].as_str().unwrap_or_default().into() };
    op["parameters"].as_array().into_iter().flatten().map(field).collect()
}

/// O corpo que a rota recebe.
pub enum Body {
    None,
    /// Em JSON, com o exemplo.
    Json(String),
    /// Os campos de um formulário ou o arquivo que é o corpo inteiro.
    Fields(Vec<Field>),
}

pub fn body(op: &Value) -> Body {
    let content = &op["requestBody"]["content"];
    if let Some(json) = content.get("application/json") {
        return Body::Json(json.get("example").map(pretty).unwrap_or_default());
    }
    if let Some(form) = content.get("multipart/form-data") {
        let schema = &form["schema"];
        let required = |name: &String| schema["required"].as_array().is_some_and(|r| r.iter().any(|n| n == name));
        let field = |(name, s): (&String, &Value)| Field { name: name.clone(), place: Place::Form, required: required(name), schema: s.clone(), description: s["description"].as_str().unwrap_or_default().into() };
        return Body::Fields(schema["properties"].as_object().into_iter().flatten().map(field).collect());
    }
    if content.as_object().is_none_or(|c| c.is_empty()) {
        return Body::None;
    }
    Body::Fields(vec![Field { name: String::new(), place: Place::File, required: op["requestBody"]["required"] == true, schema: Value::Null, description: String::new() }])
}

/// Uma credencial preenchida na página: o nome do esquema e o usuário e a senha ou só o valor.
#[derive(Clone, Debug, Default)]
pub struct Secret {
    pub scheme: String,
    pub user: String,
    pub value: String,
}

/// O cabeçalho da primeira credencial preenchida que a rota aceita.
pub fn credential(spec: &Value, op: &Value, secrets: &[Secret]) -> Option<(String, String)> {
    op["security"].as_array()?.iter().filter_map(|need| need.as_object()?.keys().next()).find_map(|name| {
        let scheme = &spec["components"]["securitySchemes"][name];
        let secret = secrets.iter().find(|s| s.scheme == *name)?;
        if scheme["scheme"] == "basic" {
            return (!secret.user.is_empty()).then(|| ("Authorization".into(), format!("Basic {}", base64(format!("{}:{}", secret.user, secret.value).as_bytes()))));
        }
        let value = secret.value.trim();
        if value.is_empty() {
            return None;
        }
        Some(if scheme["type"] == "apiKey" { (plain(&scheme["name"]), value.to_string()) } else { ("Authorization".into(), format!("Bearer {}", value.trim_start_matches("Bearer "))) })
    })
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for part in bytes.chunks(3) {
        let n = part.iter().chain([&0, &0]).take(3).fold(0u32, |n, b| n << 8 | u32::from(*b));
        for i in 0..4 {
            out.push(if i <= part.len() { ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Um arquivo escolhido.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upload {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// O que foi preenchido num campo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filled {
    pub text: String,
    pub files: Vec<Upload>,
}

/// O corpo do pedido pronto.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Payload {
    #[default]
    None,
    Text(String),
    File(Upload),
    Form(Vec<(String, Result<String, Upload>)>),
}

/// Um pedido pronto para mandar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Call {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// O cabeçalho da credencial.
    pub credential: Option<(String, String)>,
    pub payload: Payload,
}

/// Monta o pedido. O erro é o nome do campo obrigatório que ficou vazio.
pub fn call(origin: &str, route: &Route, fields: &[(Field, Filled)], json: Option<String>, credential: Option<(String, String)>) -> Result<Call, String> {
    let (mut path, mut query, mut headers, mut form) = (route.path.clone(), Vec::new(), Vec::new(), Vec::new());
    let mut payload = Payload::None;
    for (field, filled) in fields {
        let text = filled.text.trim();
        let empty = if field.is_file() { filled.files.is_empty() } else { text.is_empty() };
        if empty {
            if field.required {
                return Err(field.name.clone());
            }
            continue;
        }
        match field.place {
            Place::Path => path = path.replace(&format!("{{{}}}", field.name), &encode(text)),
            Place::Query if field.is_list() => query.extend(text.split(';').map(str::trim).filter(|v| !v.is_empty()).map(|v| format!("{}={}", encode(&field.name), encode(v)))),
            Place::Query => query.push(format!("{}={}", encode(&field.name), encode(text))),
            Place::Header => headers.push((field.name.clone(), text.to_string())),
            Place::File => payload = Payload::File(filled.files[0].clone()),
            Place::Form if field.is_file() => form.extend(filled.files.iter().map(|f| (field.name.clone(), Err(f.clone())))),
            Place::Form => form.push((field.name.clone(), Ok(filled.text.clone()))),
        }
    }
    if fields.iter().any(|(f, _)| f.place == Place::Form) {
        payload = Payload::Form(form);
    }
    if let Some(json) = json {
        headers.push(("Content-Type".into(), "application/json".into()));
        payload = Payload::Text(json);
    }
    if matches!(payload, Payload::File(_)) {
        headers.push(("Content-Type".into(), "application/octet-stream".into()));
    }
    let query = if query.is_empty() { String::new() } else { format!("?{}", query.join("&")) };
    Ok(Call { method: route.verb.clone(), url: format!("{}{path}{query}", origin.trim_end_matches('/')), headers, credential, payload })
}

/// Um texto dentro de um endereço.
pub fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

impl Call {
    /// Todos os cabeçalhos, com o da credencial.
    pub fn all_headers(&self) -> impl Iterator<Item = &(String, String)> {
        self.credential.iter().chain(&self.headers)
    }

    /// Os bytes do corpo e, num formulário, o `Content-Type` dele.
    pub fn body(&self) -> (Vec<u8>, Option<String>) {
        match &self.payload {
            Payload::None => (Vec::new(), None),
            Payload::Text(text) => (text.clone().into_bytes(), None),
            Payload::File(file) => (file.bytes.clone(), None),
            Payload::Form(parts) => {
                // Uma marca que não aparece em nenhum dos conteúdos.
                let has = |mark: &str| parts.iter().any(|(_, v)| v.as_ref().map_or_else(|f| find(&f.bytes, mark.as_bytes()), |t| t.contains(mark)));
                let mark = (0..).map(|n| format!("aylis-form-{n}")).find(|m| !has(m)).unwrap_or_default();
                let clean = |s: &str| s.replace('"', "%22").replace(['\r', '\n'], " ");
                let mut out = Vec::new();
                for (name, value) in parts {
                    out.extend(format!("--{mark}\r\nContent-Disposition: form-data; name=\"{}\"", clean(name)).into_bytes());
                    match value {
                        Ok(text) => out.extend(format!("\r\n\r\n{text}").into_bytes()),
                        Err(file) => {
                            out.extend(format!("; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n", clean(&file.name)).into_bytes());
                            out.extend(&file.bytes);
                        }
                    }
                    out.extend(b"\r\n");
                }
                out.extend(format!("--{mark}--\r\n").into_bytes());
                (out, Some(format!("multipart/form-data; boundary={mark}")))
            }
        }
    }

    /// O mesmo pedido no terminal.
    pub fn curl(&self) -> String {
        let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
        let mut parts = vec![format!("curl -X {} {}", self.method, quote(&self.url))];
        parts.extend(self.all_headers().map(|(k, v)| format!("-H {}", quote(&format!("{k}: {v}")))));
        match &self.payload {
            Payload::None => {}
            Payload::Text(text) => parts.push(format!("-d {}", quote(text))),
            Payload::File(file) => parts.push(format!("--data-binary {}", quote(&format!("@{}", file.name)))),
            Payload::Form(all) => parts.extend(all.iter().map(|(name, value)| match value {
                Ok(text) => format!("--form-string {}", quote(&format!("{name}={text}"))),
                Err(file) => format!("-F {}", quote(&format!("{name}=@{}", file.name))),
            })),
        }
        parts.join(" \\\n  ")
    }

    /// O endereço de um WebSocket e os protocolos com a credencial: uma página não escolhe os
    /// cabeçalhos dele. `None` nos protocolos: com usuário e senha não dá.
    pub fn socket(&self) -> (String, Option<Vec<String>>) {
        let protocols = match &self.credential {
            None => Some(Vec::new()),
            Some((name, value)) if name == "Authorization" => value.strip_prefix("Bearer ").map(|t| vec!["bearer".into(), t.into()]),
            Some((_, value)) => Some(vec!["api-key".into(), encode(value)]),
        };
        (self.url.replacen("http", "ws", 1), protocols)
    }

    /// Como uma página liga numa rota que fica aberta.
    pub fn javascript(&self, kind: Kind) -> String {
        let text = |s: &str| Value::from(s).to_string();
        if kind == Kind::WebSocket {
            let (url, protocols) = self.socket();
            let protocols = protocols.filter(|p| !p.is_empty()).map(|p| format!(", {}", Value::from(p))).unwrap_or_default();
            return format!("const socket = new WebSocket({}{protocols});\nsocket.onmessage = (e) => console.log(e.data);\nsocket.onopen = () => socket.send(\"…\");", text(&url));
        }
        // O EventSource do navegador não manda cabeçalhos: com eles, é pelo fetch.
        let headers: serde_json::Map<String, Value> = self.all_headers().map(|(k, v)| (k.clone(), v.as_str().into())).collect();
        if headers.is_empty() {
            return format!("const events = new EventSource({});\nevents.onmessage = (e) => console.log(e.data);\nevents.addEventListener(\"…\", (e) => console.log(e.data));", text(&self.url));
        }
        format!(
            "const response = await fetch({}, {{ headers: {} }});\nconst reader = response.body.pipeThrough(new TextDecoderStream()).getReader();\nfor (;;) {{\n  const {{ value, done }} = await reader.read();\n  if (done) break;\n  console.log(value);\n}}",
            text(&self.url),
            Value::Object(headers)
        )
    }
}

fn find(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|w| w == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aylis::json::serde_json::json;

    fn sample() -> Value {
        json!({
            "tags": [{ "name": "Clientes" }],
            "components": { "securitySchemes": { "basic": { "type": "http", "scheme": "basic" }, "key": { "type": "apiKey", "name": "X-Api-Key" } } },
            "paths": { "/api/clientes/{id}": { "get": {
                "tags": ["Clientes"], "operationId": "obter", "summary": "Um cliente", "security": [{ "basic": [] }, { "key": [] }],
                "parameters": [
                    { "name": "id", "in": "path", "required": true, "schema": { "type": "integer", "minimum": 1 } },
                    { "name": "tags", "in": "query", "schema": { "type": "array", "items": { "type": "string" } } }
                ]
            } } }
        })
    }

    #[test]
    fn a_route_becomes_a_request() {
        let spec = sample();
        let routes = routes(&spec);
        let route = &routes[0];
        assert!(route.matches(&["clientes".into(), "get".into()]) && !route.matches(&["post".into()]));
        let fields = parameters(&route.op);
        assert_eq!(fields[0].about("padrão"), "integer · 1…");
        let fill = |id: &str| fields.iter().cloned().zip([id, "a; b"].map(|t| Filled { text: t.into(), ..Default::default() })).collect::<Vec<_>>();
        assert_eq!(call("http://x", route, &fill(" "), None, None), Err("id".into()));
        let secrets = [Secret { scheme: "key".into(), value: "segredo".into(), ..Default::default() }];
        let made = call("http://x/", route, &fill("7/8"), None, credential(&spec, &route.op, &secrets)).unwrap();
        assert_eq!(made.url, "http://x/api/clientes/7%2F8?tags=a&tags=b");
        assert_eq!(made.curl(), "curl -X GET 'http://x/api/clientes/7%2F8?tags=a&tags=b' \\\n  -H 'X-Api-Key: segredo'");
        assert_eq!(made.socket(), ("ws://x/api/clientes/7%2F8?tags=a&tags=b".into(), Some(vec!["api-key".into(), "segredo".into()])));
    }

    #[test]
    fn the_user_and_the_password_in_base64() {
        let secrets = [Secret { scheme: "basic".into(), user: "Aladdin".into(), value: "open sesame".into() }];
        let spec = sample();
        let op = &spec["paths"]["/api/clientes/{id}"]["get"];
        assert_eq!(credential(&spec, op, &secrets).unwrap().1, "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
        assert_eq!([base64(b"a"), base64(b"ab"), base64(b"")], ["YQ==", "YWI=", ""]);
    }

    #[test]
    fn a_form_never_breaks_with_the_mark_inside_a_file() {
        let file = Upload { name: "a\"\r\n.txt".into(), bytes: b"--aylis-form-0".to_vec() };
        let made = Call { payload: Payload::Form(vec![("doc".into(), Err(file)), ("nome".into(), Ok("Zé".into()))]), ..Default::default() };
        let (body, kind) = made.body();
        assert_eq!(kind.unwrap(), "multipart/form-data; boundary=aylis-form-1");
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains("filename=\"a%22  .txt\"") && text.ends_with("Zé\r\n--aylis-form-1--\r\n"), "{text}");
    }
}
