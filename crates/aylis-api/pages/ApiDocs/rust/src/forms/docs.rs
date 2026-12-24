//! A página da documentação da API: à esquerda, as rotas por assunto; no meio, a rota escolhida, com
//! o que ela recebe, o que responde e o teste. Tudo vem do `openapi.json` que a própria API serve.
//!
//! Personalize à vontade: o visual está nos forms (`docs`, e os repetidos `field` e `reply`), e a
//! montagem dos pedidos, no `spec.rs`.

use aylis::core::clipboard;
use aylis::json::serde_json::{self, Value};
use aylis::prelude::*;

use crate::browser;
use crate::generated::{ChipStyle, FraField, FraFieldComponents, FraReply, FrmDocs, LabelStyle, TreeNode};
use crate::spec::{self, Body, Call, Field, Filled, Kind, Place, Route, Secret, Upload};

/// As linhas que a conversa de teste guarda.
const MAX_LINES: usize = 500;

/// Um campo na tela, com os arquivos escolhidos nele.
struct Entry {
    field: Field,
    parts: FraFieldComponents,
    files: Vec<Upload>,
}

/// Os campos de uma credencial.
struct Login {
    scheme: String,
    user: Option<ComponentId>,
    value: ComponentId,
}

#[derive(Default)]
pub struct Data {
    spec: Value,
    routes: Vec<Route>,
    route: Route,
    entries: Vec<Entry>,
    logins: Vec<Login>,
    /// A rota recebe um corpo em JSON (o `memBody`).
    json: bool,
    /// O campo que pediu um arquivo.
    picking: usize,
    /// Conta os testes: a resposta de uma rota que já saiu da tela é descartada.
    turn: u32,
    answer: Option<HttpResponse>,
    lines: Vec<String>,
    /// A conexão de teste está aberta ou abrindo.
    live: bool,
}

#[allow(non_snake_case)]
impl FrmDocs {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        ui.set_theme_mode(ThemeMode::System);
        browser::follow_page_anchor();
        let page = browser::page_url(&self.httpApi.base_url(ui));
        // A página fala só com a API que a entregou, pelo mesmo protocolo.
        self.httpApi.set_allow_http(ui, true);
        self.evtTest.set_allow_http(ui, true);
        self.wsTest.set_allow_insecure(ui, true);
        self.httpApi.set_base_url(ui, page);
        let reply = HttpClient::fetch(ui, self.httpApi.id, HttpRequest::get("openapi.json"));
        let form = self.form.id;
        ui.spawn_local(form, reply, move |ui, reply| {
            let read = reply.map_err(String::from).and_then(|r| if r.ok() { serde_json::from_slice::<Value>(&r.body).map_err(|e| e.to_string()) } else { Err(format!("{} {}", r.status, r.url)) });
            ui.with_form::<FrmDocs>(form, move |f, ui| match read {
                Ok(spec) => f.load(ui, spec),
                Err(e) => {
                    let text = format!("{} ({e})", ui.tr("A API não respondeu"));
                    f.lblTitle.set_text(ui, text);
                }
            });
        });
    }

    fn load(&mut self, ui: &mut Ui, spec: Value) {
        let info = &spec["info"];
        let title = info["title"].as_str().unwrap_or_default().to_string();
        browser::set_page_title(&title);
        self.lblTitle.set_text(ui, format!("{title}  {}", spec::plain(&info["version"])));
        self.mdAbout.set_text(ui, info["description"].as_str().unwrap_or_default());
        self.data.routes = spec::routes(&spec);
        self.data.spec = spec;
        self.build_logins(ui);
        self.fill_tree(ui, "");
        // O endereço de uma rota (`/docs/#dmClientes_rotObter`) abre nela.
        let wanted = browser::page_anchor();
        if let Some(i) = self.data.routes.iter().position(|r| !wanted.is_empty() && r.id == wanted) {
            self.open(ui, i);
        }
    }

    /// As rotas que têm as palavras procuradas, por assunto.
    fn fill_tree(&mut self, ui: &mut Ui, search: &str) {
        let words: Vec<String> = search.to_lowercase().split_whitespace().map(str::to_string).collect();
        let mut nodes: Vec<TreeNode> = Vec::new();
        for (i, r) in self.data.routes.iter().enumerate().filter(|(_, r)| r.matches(&words)) {
            if nodes.last().is_none_or(|n| n.text != r.group) {
                nodes.push(TreeNode { text: r.group.clone(), icon: "material:folder".into(), expanded: true, ..Default::default() });
            }
            if let Some(group) = nodes.last_mut() {
                group.children.push(TreeNode { text: r.title(), data: i.to_string(), ..Default::default() });
            }
        }
        self.lblNothing.set_visible(ui, nodes.is_empty());
        self.tvRoutes.set_items(ui, &nodes);
    }

    pub fn edt_search_change(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, value: String) {
        self.fill_tree(ui, &value);
    }

    pub fn tv_routes_change(&mut self, ui: &mut Ui, _sender: crate::generated::TreeView, value: String) {
        // O caminho do nó: o assunto, uma barra e o título da rota.
        if let Some(i) = self.data.routes.iter().position(|r| value == format!("{}/{}", r.group, r.title())) {
            self.open(ui, i);
        }
    }

    /// No celular, a lista e a rota se revezam.
    pub fn btn_menu_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let list = !self.pnlSide.visible(ui);
        self.show_list(ui, list);
    }

    fn show_list(&mut self, ui: &mut Ui, list: bool) {
        if self.btnMenu.visible(ui) {
            self.pnlSide.set_visible(ui, list);
            self.sbRoute.set_visible(ui, !list);
        }
    }

    /// Mostra uma rota.
    fn open(&mut self, ui: &mut Ui, index: usize) {
        self.disconnect(ui);
        self.data.turn += 1;
        self.data.route = self.data.routes[index].clone();
        let Route { op, id, kind, .. } = self.data.route.clone();
        browser::set_page_anchor(&id);
        self.show_list(ui, false);
        self.mdAbout.set_visible(ui, false);
        self.layRoute.set_visible(ui, true);

        self.chpMethod.set_text(ui, self.data.route.label());
        let style = match self.data.route.verb.as_str() {
            _ if kind != Kind::Http => ChipStyle::Outline,
            "POST" => ChipStyle::Success,
            "PUT" | "PATCH" => ChipStyle::Warning,
            "DELETE" => ChipStyle::Danger,
            _ => ChipStyle::Default,
        };
        self.chpMethod.set_style(ui, style);
        self.lblPath.set_text(ui, &self.data.route.path);
        self.chpDeprecated.set_visible(ui, op["deprecated"] == true);
        self.chpAccess.set_text(ui, if op.get("security").is_some() { "Pede autenticação" } else { "Pública" });
        let summary = op["summary"].as_str().unwrap_or_default();
        self.lblSummary.set_text(ui, summary);
        self.lblSummary.set_visible(ui, !summary.is_empty());
        let description = op["description"].as_str().unwrap_or_default();
        self.mdDescription.set_text(ui, description);
        self.mdDescription.set_visible(ui, !description.is_empty());

        clear(ui, self.layParameters.id);
        clear(ui, self.layFields.id);
        self.data.entries.clear();
        let parameters = spec::parameters(&op);
        self.lblParameters.set_visible(ui, !parameters.is_empty());
        self.layParameters.set_visible(ui, !parameters.is_empty());
        let (mut fields, mut json) = (Vec::new(), None);
        match spec::body(&op) {
            Body::None => {}
            Body::Json(example) => json = Some(example),
            Body::Fields(all) => fields = all,
        }
        self.lblBody.set_visible(ui, json.is_some() || !fields.is_empty());
        self.layFields.set_visible(ui, !fields.is_empty());
        self.data.json = json.is_some();
        self.memBody.set_visible(ui, json.is_some());
        self.memBody.set_text(ui, json.unwrap_or_default());
        let (top, below) = (self.layParameters.id, self.layFields.id);
        for (field, parent) in parameters.into_iter().map(|f| (f, top)).chain(fields.into_iter().map(|f| (f, below))) {
            self.add_field(ui, field, parent);
        }

        self.btnSend.set_visible(ui, kind == Kind::Http);
        self.btnConnect.set_visible(ui, kind != Kind::Http);
        self.btnCode.set_text(ui, if kind == Kind::Http { "curl" } else { "JavaScript" });
        self.layLive.set_visible(ui, kind != Kind::Http);
        self.laySay.set_visible(ui, kind == Kind::WebSocket);
        self.layResult.set_visible(ui, false);
        self.lblState.set_text(ui, "");
        self.data.lines.clear();
        self.memMessages.set_text(ui, "");

        clear(ui, self.layReplies.id);
        for (status, reply) in op["responses"].as_object().into_iter().flatten() {
            self.add_reply(ui, status, reply);
        }
        self.sbRoute.set_scroll_position(ui, 0.0);
    }

    fn add_field(&mut self, ui: &mut Ui, field: Field, parent: ComponentId) {
        let Ok(parts) = FraField::create_in(ui, parent) else { return };
        parts.form.set_align(ui, Align::Top);
        let name = if field.place == Place::File { ui.tr("Arquivo") } else { field.name.clone() };
        parts.lblName.set_text(ui, if field.required { format!("{name} *") } else { name.clone() });
        let about = if field.is_file() { String::new() } else { field.about(&ui.tr("padrão")) };
        parts.lblKind.set_text(ui, about);
        parts.lblNote.set_text(ui, field.description.replace('`', ""));
        parts.lblNote.set_visible(ui, !field.description.is_empty());
        if field.description.is_empty() {
            parts.form.set_height(ui, 48.0);
        }
        if let Some(mut values) = field.choices() {
            values.insert(0, String::new());
            parts.cbxValue.set_items(ui, &values);
            parts.cbxValue.set_visible(ui, true);
            parts.edtValue.set_visible(ui, false);
        }
        parts.edtValue.set_accessible_name(ui, &name);
        parts.cbxValue.set_accessible_name(ui, &name);
        if let Some(value) = field.schema.get("default") {
            parts.edtValue.set_placeholder(ui, spec::plain(value));
        }
        if field.is_file() {
            parts.edtValue.set_read_only(ui, true);
            parts.btnFile.set_visible(ui, true);
            let (form, index) = (self.form.id, self.data.entries.len());
            ui.on_click(parts.btnFile.id, move |ui, _| {
                ui.with_form::<FrmDocs>(form, move |f, ui| {
                    f.data.picking = index;
                    let many = f.data.entries.get(index).is_some_and(|e| e.field.is_list());
                    f.dlgFile.set_multiple(ui, many);
                    f.dlgFile.execute(ui);
                });
            });
        }
        self.data.entries.push(Entry { field, parts, files: Vec::new() });
    }

    pub fn dlg_file_select(&mut self, ui: &mut Ui, _sender: crate::generated::OpenDialog, files: Vec<String>) -> Result<(), String> {
        let Some(entry) = self.data.entries.get_mut(self.data.picking) else { return Ok(()) };
        let read = |path: &String| aylis::core::files::read(path).map(|bytes| Upload { name: aylis::core::files::file_name(path).to_string(), bytes }).map_err(|e| format!("{path}: {e}"));
        entry.files = files.iter().map(read).collect::<Result<_, _>>()?;
        let names: Vec<&str> = entry.files.iter().map(|f| f.name.as_str()).collect();
        entry.parts.edtValue.set_text(ui, names.join("; "));
        Ok(())
    }

    fn add_reply(&mut self, ui: &mut Ui, status: &str, reply: &Value) {
        let Ok(parts) = FraReply::create_in(ui, self.layReplies.id) else { return };
        parts.form.set_align(ui, Align::Top);
        parts.lblStatus.set_text(ui, status);
        if status >= "4" {
            parts.lblStatus.set_style(ui, LabelStyle::Error);
        }
        parts.lblText.set_text(ui, reply["description"].as_str().unwrap_or_default());
        let example = reply["content"].as_object().and_then(|c| c.values().next()).and_then(|c| c.get("example")).map(spec::pretty);
        let lines = example.as_ref().map_or(0, |e| e.lines().count().min(14));
        parts.memExample.set_visible(ui, lines > 0);
        parts.memExample.set_text(ui, example.unwrap_or_default());
        parts.form.set_height(ui, if lines > 0 { 54.0 + 20.0 * lines as f64 } else { 34.0 });
    }

    // ----- as credenciais -----

    /// Um campo por jeito de se identificar que a API aceita.
    fn build_logins(&mut self, ui: &mut Ui) {
        let schemes: Vec<(String, Value)> = self.data.spec["components"]["securitySchemes"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect();
        self.btnSignIn.set_visible(ui, !schemes.is_empty());
        let parent = self.layCredentials.id;
        let edit = |ui: &mut Ui, hint: String, secret: bool| {
            let id = ui.add(aylis::prelude::Edit::default(), parent);
            let _ = ui.set_prop(id, "width", if secret { 340.0 } else { 200.0 });
            let _ = ui.set_prop(id, "height", 36.0);
            let _ = ui.set_prop(id, "password", secret);
            let _ = ui.set_prop(id, "accessible_name", hint.as_str());
            let _ = ui.set_prop(id, "placeholder", hint);
            id
        };
        for (name, scheme) in schemes {
            let user = (scheme["scheme"] == "basic").then(|| ui.tr("Usuário")).map(|hint| edit(ui, hint, false));
            let what = if user.is_some() {
                ui.tr("Senha")
            } else if scheme["type"] == "apiKey" {
                spec::plain(&scheme["name"])
            } else {
                format!("{} ({name})", ui.tr("Token"))
            };
            let value = edit(ui, what, true);
            self.data.logins.push(Login { scheme: name, user, value });
        }
    }

    pub fn btn_sign_in_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let open = !self.pnlSignIn.visible(ui);
        self.pnlSignIn.set_visible(ui, open);
        if let (true, Some(first)) = (open, self.data.logins.first()) {
            ui.set_focus(first.user.unwrap_or(first.value));
        }
    }

    pub fn btn_open_api_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let url = format!("{}openapi.json", self.httpApi.base_url(ui));
        match ui.services_mut().links.as_mut() {
            Some(links) => links.open_url(&url),
            None => Ok(()),
        }
    }

    // ----- o teste -----

    /// O pedido com o que está preenchido.
    fn call(&self, ui: &Ui) -> Result<Call, String> {
        let text = |id: ComponentId| ui.get_prop(id, "text").ok().and_then(|v| v.to_str().ok().map(str::to_string)).unwrap_or_default();
        let secrets: Vec<Secret> = self.data.logins.iter().map(|l| Secret { scheme: l.scheme.clone(), user: l.user.map(text).unwrap_or_default(), value: text(l.value) }).collect();
        let filled = |e: &Entry| {
            let id = if e.field.choices().is_some() { e.parts.cbxValue.id } else { e.parts.edtValue.id };
            (e.field.clone(), Filled { text: text(id), files: e.files.clone() })
        };
        let fields: Vec<(Field, Filled)> = self.data.entries.iter().map(filled).collect();
        let json = self.data.json.then(|| self.memBody.text(ui));
        let who = spec::credential(&self.data.spec, &self.data.route.op, &secrets);
        let origin = browser::origin_of(&self.httpApi.base_url(ui));
        spec::call(&origin, &self.data.route, &fields, json, who).map_err(|name| format!("{name}: {}", ui.tr("obrigatório")))
    }

    fn say(&mut self, ui: &mut Ui, text: &str, bad: bool) {
        self.lblState.set_style(ui, if bad { LabelStyle::Error } else { LabelStyle::Muted });
        self.lblState.set_text(ui, text);
    }

    pub fn btn_send_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let call = match self.call(ui) {
            Ok(call) => call,
            Err(e) => return self.say(ui, &e, true),
        };
        let (body, kind) = call.body();
        let mut request = HttpRequest::new(&call.method, &call.url).body(body);
        call.all_headers().for_each(|(k, v)| request.set_header(k, v));
        if let Some(kind) = kind {
            request.set_header("Content-Type", kind);
        }
        self.data.turn += 1;
        let (form, turn, began) = (self.form.id, self.data.turn, ui.time());
        self.btnSend.set_enabled(ui, false);
        let sending = ui.tr("Enviando…");
        self.say(ui, &sending, false);
        let reply = HttpClient::fetch(ui, self.httpApi.id, request);
        ui.spawn_local(form, reply, move |ui, reply| {
            ui.with_form::<FrmDocs>(form, move |f, ui| {
                f.btnSend.set_enabled(ui, true);
                if f.data.turn != turn {
                    return;
                }
                let ms = ((ui.time() - began) * 1000.0).round();
                match reply {
                    Ok(reply) => f.show_answer(ui, reply, ms),
                    Err(e) => {
                        let text = format!("{} ({e})", ui.tr("A API não respondeu"));
                        f.say(ui, &text, true);
                    }
                }
            });
        });
    }

    fn show_answer(&mut self, ui: &mut Ui, reply: HttpResponse, ms: f64) {
        let kind = reply.header("content-type").unwrap_or_default().to_string();
        let readable = ["json", "text", "xml"].iter().any(|k| kind.contains(k)) && reply.body.len() < 1 << 20;
        let text = if !readable {
            String::new()
        } else if kind.contains("json") {
            serde_json::from_slice::<Value>(&reply.body).map_or_else(|_| reply.text(), |v| spec::pretty(&v))
        } else {
            reply.text()
        };
        self.say(ui, "", false);
        self.lblStatus.set_style(ui, if reply.ok() { LabelStyle::Default } else { LabelStyle::Error });
        self.lblStatus.set_text(ui, format!("{}   {ms} ms   {} bytes", reply.status, reply.body.len()));
        self.memHeaders.set_visible(ui, true);
        self.memHeaders.set_text(ui, reply.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n"));
        self.show_result(ui, &text);
        self.btnCopy.set_visible(ui, !text.is_empty());
        self.btnDownload.set_visible(ui, !reply.body.is_empty());
        self.data.answer = Some(reply);
    }

    fn show_result(&mut self, ui: &mut Ui, text: &str) {
        self.memResult.set_text(ui, text);
        let head = if self.memHeaders.visible(ui) { 170.0 } else { 52.0 };
        self.layResult.set_height(ui, head + 20.0 * text.lines().count().clamp(3, 24) as f64);
        self.layResult.set_visible(ui, true);
    }

    /// O mesmo pedido como código, para copiar.
    pub fn btn_code_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        match self.call(ui) {
            Ok(call) => {
                let kind = self.data.route.kind;
                let code = if kind == Kind::Http { call.curl() } else { call.javascript(kind) };
                self.lblStatus.set_style(ui, LabelStyle::Default);
                self.lblStatus.set_text(ui, if kind == Kind::Http { "curl" } else { "JavaScript" });
                self.memHeaders.set_visible(ui, false);
                self.btnDownload.set_visible(ui, false);
                self.btnCopy.set_visible(ui, true);
                self.show_result(ui, &code);
            }
            Err(e) => self.say(ui, &e, true),
        }
    }

    pub fn btn_copy_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let text = self.memResult.text(ui);
        clipboard::set_text(ui, &text);
        let done = ui.tr("Copiado");
        self.say(ui, &done, false);
    }

    pub fn btn_download_click(&mut self, _ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let Some(answer) = &self.data.answer else { return Ok(()) };
        let last = answer.url.split('?').next().and_then(|u| u.rsplit('/').next()).filter(|n| !n.is_empty()).unwrap_or("api");
        let named = answer.header("content-disposition").and_then(|d| d.split("filename=\"").nth(1)).and_then(|n| n.split('"').next());
        let ending = if answer.header("content-type").is_some_and(|k| k.contains("json")) { ".json" } else { "" };
        let name = named.map_or_else(|| format!("{last}{ending}"), str::to_string);
        browser::download(&name, &answer.body)
    }

    // ----- as rotas que ficam abertas -----

    pub fn btn_connect_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        if self.data.live {
            self.disconnect(ui);
            let ended = ui.tr("A conexão acabou");
            return self.say(ui, &ended, false);
        }
        let call = match self.call(ui) {
            Ok(call) => call,
            Err(e) => return self.say(ui, &e, true),
        };
        self.data.live = true;
        self.btnConnect.set_text(ui, "Desconectar");
        let text = ui.tr("Conectando…");
        self.say(ui, &text, false);
        if self.data.route.kind == Kind::WebSocket {
            let (url, protocols) = call.socket();
            let Some(protocols) = protocols else {
                self.disconnect(ui);
                let text = ui.tr("O navegador não manda usuário e senha num WebSocket: use um token");
                return self.say(ui, &text, true);
            };
            self.wsTest.set_url(ui, url);
            let _ = ui.set_prop(self.wsTest.id, "protocols", aylis::core::texts(protocols));
            self.wsTest.set_active(ui, true);
        } else {
            let headers: Vec<Value> = call.all_headers().map(|(name, value)| serde_json::json!({ "name": name, "value": value })).collect();
            let _ = ui.set_prop(self.evtTest.id, "headers", Value::from(headers).to_string());
            self.evtTest.set_url(ui, &call.url);
            self.evtTest.set_active(ui, true);
        }
    }

    fn disconnect(&mut self, ui: &mut Ui) {
        self.data.live = false;
        self.wsTest.set_active(ui, false);
        self.evtTest.set_active(ui, false);
        self.btnConnect.set_text(ui, "Conectar");
        self.btnSay.set_enabled(ui, false);
    }

    fn add_line(&mut self, ui: &mut Ui, line: String) {
        self.data.lines.push(line);
        let extra = self.data.lines.len().saturating_sub(MAX_LINES);
        self.data.lines.drain(..extra);
        self.memMessages.set_text(ui, self.data.lines.join("\n"));
    }

    pub fn live_open(&mut self, ui: &mut Ui, _sender: ComponentId) {
        self.btnSay.set_enabled(ui, true);
        let text = ui.tr("Conectado");
        self.say(ui, &text, false);
    }

    pub fn live_error(&mut self, ui: &mut Ui, _sender: ComponentId, error: String) {
        if self.data.live {
            self.disconnect(ui);
            let text = format!("{} ({error})", ui.tr("A conexão foi recusada: confira a credencial e os parâmetros"));
            self.say(ui, &text, true);
        }
    }

    pub fn ws_test_message(&mut self, ui: &mut Ui, _sender: crate::generated::WebSocketClient, text: String) {
        self.add_line(ui, format!("← {text}"));
    }

    pub fn ws_test_binary(&mut self, ui: &mut Ui, _sender: crate::generated::WebSocketClient, bytes: String) {
        self.add_line(ui, format!("← {} bytes", bytes.trim_end_matches('=').len() * 3 / 4));
    }

    pub fn ws_test_close(&mut self, ui: &mut Ui, _sender: crate::generated::WebSocketClient, close: WebSocketClose) {
        if self.data.live {
            self.disconnect(ui);
            let text = format!("{} ({}{}{})", ui.tr("A conexão acabou"), close.code, if close.reason.is_empty() { "" } else { " " }, close.reason);
            self.say(ui, &text, false);
        }
    }

    pub fn evt_test_event(&mut self, ui: &mut Ui, _sender: crate::generated::EventStreamClient, event: ServerEvent) {
        let id = if event.id.is_empty() { String::new() } else { format!(" #{}", event.id) };
        self.add_line(ui, format!("← {}{id}: {}", event.event, event.data));
    }

    pub fn evt_test_close(&mut self, ui: &mut Ui, _sender: crate::generated::EventStreamClient, _close: EventStreamClose) {
        if self.data.live {
            self.disconnect(ui);
            let text = ui.tr("A conexão acabou");
            self.say(ui, &text, false);
        }
    }

    pub fn btn_say_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) -> Result<(), String> {
        let text = self.edtMessage.text(ui);
        self.wsTest.send(ui, &text)?;
        self.edtMessage.set_text(ui, "");
        self.add_line(ui, format!("→ {text}"));
        Ok(())
    }

    pub fn edt_message_key_down(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, value: aylis::prelude::KeyEvent) -> Result<(), String> {
        if value.key == Key::Enter && self.btnSay.enabled(ui) {
            self.btn_say_click(ui, self.btnSay)?;
        }
        Ok(())
    }
}

/// Tira o que foi criado dentro de `parent`.
fn clear(ui: &mut Ui, parent: ComponentId) {
    let all = ui.children(parent).to_vec();
    ui.free_many(&all);
}
