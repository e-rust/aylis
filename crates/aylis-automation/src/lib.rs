//! # aylis-automation
//!
//! Comandar e olhar um app do Aylis por fora, em JSON: o Inspetor e o hot reload da IDE (pelo
//! canal de desenvolvimento), os roteiros de teste (`aylis-tool script`, os testes do projeto), o
//! `app_command` do MCP da IDE e o componente `McpServer` do app.
//!
//! Cada comando é um objeto com `cmd` ([`execute`]); quem olha de fora usa o
//! [`execute_outside`], que mascara os campos de senha.
//!
//! ## Comandos
//!
//! | `cmd` | Campos | Resultado |
//! |---|---|---|
//! | `load` | `layout` (documento ou nó), `parent`? | `{id, name}` |
//! | `create` | `class`, `parent`?, `name`?, `props`? | `{id}` |
//! | `set` | `target`, `prop` e `value` ou `props` | — |
//! | `get` | `target`, `prop` ou `props: [..]` | valor ou objeto |
//! | `free`, `focus` | `target` | — |
//! | `click` | `target`, `modifiers`?, `x`?, `y`?, `button`?, `double`? | — (sem os opcionais, o clique do componente; com eles, o mouse de verdade no ponto: `x`/`y` dentro do componente, padrão o meio; `modifiers`: `"Ctrl+Shift"` ou `["ctrl", "shift"]`; `button`: `left`, `right`, `middle`) |
//! | `drag` | `from`, `to`?, `from_x`?, `from_y`?, `to_x`?, `to_y`?, `modifiers`?, `button`?, `steps`?, `screen_x`?, `screen_y`? | — (aperta em `from`, anda em `steps` passos, padrão 10, e solta em `to`: o arrastar e soltar entre componentes e o arrastar dentro de um, como o mouse; `to` noutro form: de uma janela do app para outra; sem `to`: solta fora de todas, no ponto `screen_x`/`screen_y` da tela) |
//! | `drag_window` | `form`, `to`, `to_x`?, `to_y`? | `{received}` (a janela inteira do form arrastada pela barra de título até `to`, noutro form: a faixa de abas com `accept_forms` recebe o form com `dockable`) |
//! | `find` | `name` | id ou `null` |
//! | `save` | `target` | documento de layout |
//! | `theme` | `theme` (JSON de tema) ou `name: "light"/"dark"` | — |
//! | `locale` | `locale: "pt-BR"/"en-US"` | — |
//! | `data` | `target` (ClientDataSet), `op`, ... (veja abaixo) | depende |
//! | `batch` | `commands: [..]` | lista de resultados |
//! | `create_form` | `name`, `new`? | cria um form do projeto; se já existe, devolve o mesmo (com `new: true`, mais uma instância, outra janela): `{id, name}` |
//! | `show` | `target` (form) | abre numa janela (como `Show`) |
//! | `show_modal` | `target` (form), `container`?, `handler`? | abre como modal; ao fechar, o `handler` recebe o evento `on_modal_result` com o resultado (`"ok"`, `"cancel"`...). Com `container` (um componente de outro form, como a página de uma aba), o modal fica só nele (`Ui::show_modal_in`): o resto da tela continua respondendo |
//! | `close` | `target`? | fecha o form (passa pelo `on_close_query`; devolve se fechou); sem `target`, encerra o aplicativo |
//! | `modal_result` | `target` (form), `result` | define o resultado (num modal, fecha) |
//! | `tree` | `target` (opcional) | árvore de componentes (id, nome, classe, caminho, filhos) |
//! | `props` | `target` | todas as propriedades: nome, tipo, categoria, opções e valor |
//! | `highlight` | `target` | destaca o controle na tela por um instante |
//! | `tr` | `text` | o texto traduzido para o idioma atual |
//! | `set_language` | `language` (`en-US`) | troca o idioma: formatos, traduções e textos abertos |
//! | `put_resource` | `path`, `base64` | guarda um arquivo na memória (`Ui::put_resource`): a imagem colada que o `Image` e o `Markdown` mostram pelo caminho |
//! | `remove_resource` | `path` | tira da memória; devolve se estava lá |
//! | `toast` | `text` | aviso rápido que some sozinho |
//! | `message_dlg` | `text`, `kind` (`information`, `warning`, `error`, `confirmation`), `buttons` (`["yes", "no"]`), `icon`?, `icon_color`?, `handler`? | caixa de mensagem; o handler recebe `on_modal_result`. `icon` (nome de ícone) e `icon_color` (token do tema ou `#cor`) trocam o ícone do tipo |
//! | `prompt` | `title`, `label`, `value`?, `required`?, `icon`?, `icon_color`?, `handler`? | a pergunta com um campo de texto (OK e Cancelar); o handler recebe `on_prompt_result` com o texto (ou `null` no Cancelar). `required` não deixa confirmar vazio |
//! | `execute` | `target` (OpenDialog, SaveDialog ou MessageDialog) | abre o diálogo; o resultado chega em `on_select`/`on_cancel` ou `on_close` |
//! | `media` | `target` (MediaPlayer ou VideoPlayer), `op`: `play`, `pause`, `stop`, `seek` (`seconds`), `position`, `duration`, `playing`, `ready` | depende da operação |
//!
//! `target`/`parent` é o **nome** do componente, um **caminho** com pontos
//! (`frmClientes.btnSalvar`, sem ambiguidade quando dois forms têm componentes com o
//! mesmo nome) ou o **id** numérico.
//!
//! Operações de `data`: `load` (`rows`), `load_columns` (`fields`, `columns`: uma lista de valores
//! por campo, para a carga grande), `append` (`rows`, `has_more`), `reconcile`
//! (`results`), `first`, `prior`, `next`, `last`, `move_to` (`index`), `edit`, `insert`,
//! `append_record`, `post`, `cancel`, `delete`, `apply`, `cancel_updates`, `refresh`,
//! `set_value` (`field`, `value`), `set_text` (`field`, `text`), `value` (`field`),
//! `text` (`field`), `record`, `info`, `delta`, `set_has_more` (`value`),
//! `set_values` (`values`: objeto com vários campos, numa ida e volta só), `locate`
//! (`field`, `value`), `set_filter` (`filter`), `set_index` (`index`), `lookup`
//! (`key_fields`, `keys`, `result_field`), `set_index_name` (`name`), `set_param`
//! (`name`, `value`), `revert_record`, `field_texts` (`field`, `texts`) e `field_error`
//! (`field`, `message`).

pub mod inspect;
pub mod mcp;
pub mod script;

use aylis_core::platform::LocaleInfo;
use aylis_core::{ComponentId, EventArgs, ModalResult, PointerButton, PropEnum, PropValue, Theme, Ui};
use aylis_data::json::{json_to_value, value_to_json};
use aylis_data::{DataSet, data_set};
use serde_json::{Map, Value, json};

thread_local! {
    /// As marcas do profiler abertas por um roteiro (`profile_begin`): o nome e o começo.
    static PROFILE_MARKS: std::cell::RefCell<Vec<(String, f64)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Roda um comando de quem olha o app de fora (veja [`execute_outside`]).
    static OUTSIDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// [`execute`] para quem olha o app de fora: a IDE pelo canal de desenvolvimento (o Inspetor,
/// o `app_command` do MCP da IDE) e o agente do `McpServer`. Igual ao do backend, menos o
/// valor dos campos de senha, que sai mascarado (`aylis_core::secret`): o backend é o app e
/// lê a senha (o login precisa dela); quem olha de fora, não.
pub fn execute_outside(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    let before = OUTSIDE.with(|o| o.replace(true));
    let result = execute(ui, command);
    OUTSIDE.with(|o| o.set(before));
    result
}

/// O comando que roda agora é de quem olha de fora ([`execute_outside`])?
fn outside() -> bool {
    OUTSIDE.with(std::cell::Cell::get)
}

/// Tira o valor dos campos de senha de um form gravado (`password: true` no objeto).
fn mask_saved(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.get("password") == Some(&Value::Bool(true)) {
                for prop in aylis_core::secret::VALUE_PROPS {
                    if let Some(Value::String(text)) = map.get_mut(*prop) {
                        *text = aylis_core::secret::mask(text);
                    }
                }
            }
            map.values_mut().for_each(mask_saved);
        }
        Value::Array(list) => list.iter_mut().for_each(mask_saved),
        _ => {}
    }
}

/// Registra todas as classes padrão (controles, dados e controles de dados). Sem a feature `ui`,
/// só os componentes não visuais.
#[cfg(not(feature = "ui"))]
pub fn register_all(ui: &mut Ui) {
    aylis_controls_system::register(ui);
    aylis_data::register(ui);
    mcp::register(ui);
    aylis_api::register(ui);
    aylis_db::register(ui);
    #[cfg(feature = "http")]
    aylis_providers::net::register(ui);
}

/// Registra todas as classes padrão (controles, dados e controles de dados).
#[cfg(feature = "ui")]
pub fn register_all(ui: &mut Ui) {
    aylis_controls::register(ui);
    aylis_data::register(ui);
    aylis_dbcontrols::register(ui);
    aylis_providers::register(ui);
    aylis_media::register(ui);
    aylis_vector::register(ui);
    aylis_markdown::register(ui);
    aylis_webview::register(ui);
    mcp::register(ui);
    aylis_api::register(ui);
    aylis_db::register(ui);
}

/// O `icon` e o `icon_color` do `message_dlg` e do `prompt` (sem nenhum dos dois, o do tipo).
#[cfg(feature = "ui")]
fn dialog_icon(ui: &mut Ui, dialog: ComponentId, obj: &serde_json::Map<String, Value>) {
    let icon = obj.get("icon").and_then(Value::as_str).unwrap_or_default();
    let color = obj.get("icon_color").and_then(Value::as_str).filter(|c| !c.trim().is_empty()).map(aylis_core::ColorRef::from);
    if !icon.is_empty() || color.is_some() {
        aylis_controls::set_dialog_icon(ui, dialog, icon, color);
    }
}

/// Executa um comando e devolve o resultado.
pub fn execute(ui: &mut Ui, command: &Value) -> Result<Value, String> {
    let obj = command.as_object().ok_or("o comando deve ser um objeto JSON")?;
    let cmd = obj.get("cmd").and_then(Value::as_str).ok_or("falta \"cmd\"")?;
    match cmd {
        "load" => {
            let layout = obj.get("layout").ok_or("falta \"layout\"")?;
            let document = if layout.get("root").is_some() { layout.clone() } else { json!({ "root": layout }) };
            let parent = optional_target(ui, obj.get("parent"))?;
            let id = aylis_json::load_value(ui, &document, parent).map_err(|e| e.to_string())?;
            aylis_data::open_active(ui);
            Ok(json!({ "id": id.to_u64(), "name": ui.name(id) }))
        }
        "create" => {
            let class = string(obj, "class")?;
            let parent = optional_target(ui, obj.get("parent"))?;
            let id = ui.create(class, parent).map_err(|e| e.to_string())?;
            let setup = (|| {
                if let Some(name) = obj.get("name").and_then(Value::as_str) {
                    ui.set_name(id, name).map_err(|e| e.to_string())?;
                }
                if let Some(props) = obj.get("props") {
                    let props = props.as_object().ok_or("\"props\" deve ser um objeto")?;
                    // Os valores de quem nasce não disparam o `on_change` (como ao carregar).
                    ui.without_change_events(|ui| aylis_json::set_props(ui, id, props))?;
                }
                Ok::<_, String>(())
            })();
            if let Err(e) = setup {
                ui.free(id);
                return Err(e);
            }
            aylis_data::open_active(ui);
            Ok(json!({ "id": id.to_u64() }))
        }
        "set" => {
            let id = target(ui, obj)?;
            // Uma propriedade só (`prop` e `value`, como no `get`) ou várias (`props`).
            if let Some(name) = obj.get("prop").and_then(Value::as_str) {
                let value = obj.get("value").ok_or("falta \"value\" (com \"prop\")")?;
                let mut one = Map::new();
                one.insert(name.to_string(), value.clone());
                aylis_json::set_props(ui, id, &one)?;
                return Ok(Value::Null);
            }
            let props = obj.get("props").and_then(Value::as_object).ok_or("informe \"prop\" e \"value\", ou \"props\" (objeto)")?;
            aylis_json::set_props(ui, id, props)?;
            Ok(Value::Null)
        }
        "get" => {
            let id = target(ui, obj)?;
            if let Some(name) = obj.get("prop").and_then(Value::as_str) {
                // `"ref": true`: a referência a outro componente com o id, o nome e a classe
                // (o acesso tipado das linguagens monta o objeto dele), ou `null`.
                if obj.get("ref").and_then(Value::as_bool) == Some(true) {
                    let value = ui.get_prop(id, name).map_err(|e| e.to_string())?;
                    return Ok(match value.to_component() {
                        Ok(Some(c)) => json!({ "id": c.to_u64(), "name": ui.name(c).unwrap_or_default(), "class": ui.class_name(c).unwrap_or_default() }),
                        _ => Value::Null,
                    });
                }
                return get(ui, id, name);
            }
            let names = obj.get("props").and_then(Value::as_array).ok_or("informe \"prop\" ou \"props\"")?;
            let mut out = Map::new();
            for name in names {
                let name = name.as_str().ok_or("\"props\" deve ser uma lista de nomes")?;
                out.insert(name.to_string(), get(ui, id, name)?);
            }
            Ok(Value::Object(out))
        }
        "free" => {
            let id = target(ui, obj)?;
            ui.free(id);
            Ok(Value::Null)
        }
        // Um método do componente: {"cmd": "invoke", "target": "pbDesenho", "method": "undo", "args": []}
        "invoke" => {
            let id = target(ui, obj)?;
            let method = string(obj, "method")?;
            // Os comandos dos players pelo `invoke` também (o `seek` dava "não tem o método";
            // o relatório do player de música, 21/11): o mesmo que o `media`.
            if matches!(ui.class_name(id), Some("MediaPlayer" | "VideoPlayer")) && MEDIA_OPS.contains(&method) {
                let mut media_cmd = obj.clone();
                media_cmd.insert("op".into(), json!(method));
                if let Some(seconds) = obj.get("args").and_then(Value::as_array).and_then(|a| a.first()).cloned() {
                    media_cmd.insert("seconds".into(), seconds);
                }
                return media(ui, &media_cmd);
            }
            let args: Vec<PropValue> = obj.get("args").and_then(Value::as_array).map(|a| a.iter().map(json_arg).collect()).unwrap_or_default();
            let result = ui.invoke(id, method, &args)?;
            // `"ref": true`: o componente devolvido com o id, o nome e a classe (como no `get`).
            if obj.get("ref").and_then(Value::as_bool) == Some(true) {
                return Ok(match result.to_component() {
                    Ok(Some(c)) => json!({ "id": c.to_u64(), "name": ui.name(c).unwrap_or_default(), "class": ui.class_name(c).unwrap_or_default() }),
                    _ => Value::Null,
                });
            }
            Ok(aylis_json::prop_to_json(ui, &result))
        }
        "click" => {
            let id = target(ui, obj)?;
            // Sem ponto, botão nem tecla: o clique do componente (vale mesmo coberto).
            if !["modifiers", "x", "y", "button", "double"].iter().any(|k| obj.contains_key(*k)) {
                ui.click(id);
                return Ok(Value::Null);
            }
            let (root, at) = point_in(ui, id, obj.get("x"), obj.get("y"))?;
            let mut event = aylis_core::PointerEvent { position: at, button: button(obj)?, modifiers: modifiers(obj)?, click_count: 1, ..Default::default() };
            ui.pointer_move(root, event);
            ui.pointer_down(root, event);
            ui.pointer_up(root, event);
            if obj.get("double").and_then(Value::as_bool) == Some(true) {
                event.click_count = 2;
                ui.pointer_down(root, event);
                ui.pointer_up(root, event);
            }
            ui.process_events();
            Ok(Value::Null)
        }
        // A rodinha do mouse sobre um componente: `notches` dentes (positivo = para cima, como
        // a roda de verdade; cada um vale o passo do app, `wheel_step`) ou `delta_x`/`delta_y`
        // em pixels contínuos (o touchpad). O `on_wheel` recebe o mesmo de uma roda de verdade.
        "wheel" => {
            let id = target(ui, obj)?;
            let (root, at) = point_in(ui, id, obj.get("x"), obj.get("y"))?;
            let number = |k: &str| obj.get(k).and_then(Value::as_f64).map(|v| v as f32);
            let (delta, lines) = match number("notches") {
                Some(n) => {
                    let step = ui.scroll_options().wheel_step;
                    (aylis_core::PointF::new(0.0, n * step), true)
                }
                None if obj.contains_key("delta_x") || obj.contains_key("delta_y") => {
                    (aylis_core::PointF::new(number("delta_x").unwrap_or(0.0), number("delta_y").unwrap_or(0.0)), false)
                }
                None => return Err("wheel: falta \"notches\" ou \"delta_y\"/\"delta_x\"".into()),
            };
            ui.pointer_move(root, aylis_core::PointerEvent { position: at, ..Default::default() });
            ui.wheel(root, aylis_core::WheelEvent { position: at, delta, modifiers: modifiers(obj)?, touch: false, lines });
            ui.process_events();
            Ok(Value::Null)
        }
        // Arrasta de um componente a outro (ou dentro de um) com o mouse de verdade: aperta,
        // anda em passos e solta, com as teclas que vierem (Ctrl, Shift...). O arrastar e
        // soltar do Aylis, a barra, o controle deslizante e o designer veem o mesmo que veriam
        // com a mão.
        "drag" => {
            let from = resolve(ui, obj.get("from").ok_or("falta \"from\"")?)?;
            let (root, start) = point_in(ui, from, obj.get("from_x"), obj.get("from_y"))?;
            let steps = obj.get("steps").and_then(Value::as_u64).unwrap_or(10).clamp(1, 200) as usize;
            let event = aylis_core::PointerEvent { position: start, button: button(obj)?, modifiers: modifiers(obj)?, click_count: 1, ..Default::default() };
            // Sem `to`: solta fora de todas as janelas, no ponto da tela `screen_x`/`screen_y`
            // (a aba arrastada para longe vira janela ali).
            let Some(to) = obj.get("to") else {
                let screen = |k: &str| obj.get(k).and_then(Value::as_i64).map(|v| v as i32).ok_or(format!("drag sem \"to\": falta \"{k}\""));
                let (x, y) = (screen("screen_x")?, screen("screen_y")?);
                start_drag_between_forms(ui, root, start, event)?;
                ui.drag_over_form(root, None, aylis_core::PointF::default());
                ui.set_screen_pointer(Some(aylis_core::ScreenPointer { x, y, scale: 1.0 }));
                ui.pointer_up(root, aylis_core::PointerEvent { position: aylis_core::PointF::new(-1.0e6, -1.0e6), ..event });
                ui.process_events();
                return Ok(Value::Null);
            };
            let to = resolve(ui, to)?;
            let (end_root, end) = point_in(ui, to, obj.get("to_x"), obj.get("to_y"))?;
            // Para outro form (outra janela do app): começa o arrasto neste, passa por cima do
            // outro como a plataforma diz quando o mouse sai da janela, e solta lá.
            if end_root != root {
                start_drag_between_forms(ui, root, start, event)?;
                for _ in 0..steps.min(3) {
                    ui.drag_over_form(root, Some(end_root), end);
                    ui.process_events();
                }
                ui.pointer_up(root, aylis_core::PointerEvent { position: aylis_core::PointF::new(-1.0e6, -1.0e6), ..event });
                ui.process_events();
                return Ok(Value::Null);
            }
            ui.pointer_move(root, event);
            ui.pointer_down(root, event);
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let at = aylis_core::PointF::new(start.x + (end.x - start.x) * t, start.y + (end.y - start.y) * t);
                ui.pointer_move(root, aylis_core::PointerEvent { position: at, ..event });
                ui.process_events();
            }
            ui.pointer_up(root, aylis_core::PointerEvent { position: end, ..event });
            ui.process_events();
            Ok(Value::Null)
        }
        // A janela inteira de um form arrastada pela barra de título até um componente de outro
        // form (a faixa de abas com `accept_forms`), como a plataforma faz durante o arrasto.
        "drag_window" => {
            let form = resolve(ui, obj.get("form").ok_or("falta \"form\"")?)?;
            let form = ui.root_of(form);
            let to = resolve(ui, obj.get("to").ok_or("falta \"to\"")?)?;
            let (end_root, end) = point_in(ui, to, obj.get("to_x"), obj.get("to_y"))?;
            if end_root == form {
                return Err("drag_window: \"to\" está no próprio form".into());
            }
            ui.window_drag_over(form, Some((end_root, end)));
            let received = ui.window_drag_end(form);
            ui.process_events();
            Ok(json!({ "received": received }))
        }
        // Os itens que o controle desenha (abas, linhas, itens de menu, células).
        "items" => {
            let id = target(ui, obj)?;
            let items: Vec<Value> = ui
                .access_items(id)
                .into_iter()
                .map(|it| {
                    serde_json::json!({
                        "role": format!("{:?}", it.role).to_lowercase(),
                        "name": it.name,
                        "selected": it.selected,
                        "checked": it.checked,
                        "disabled": it.disabled,
                        "parent": it.parent,
                        "row": it.row,
                        "column": it.column,
                        "level": it.level,
                        "expanded": it.expanded,
                    })
                })
                .collect();
            Ok(Value::Array(items))
        }
        // Clica num item pelo texto (`"item": "Clientes"`) ou pela posição (`"index": 2`);
        // `"action"`: `click` (padrão), `select`, `expand` ou `collapse`.
        "click_item" => {
            use aylis_core::automation::ItemAction;
            let id = target(ui, obj)?;
            let action = match obj.get("action").and_then(Value::as_str).unwrap_or("click") {
                "select" => ItemAction::Select,
                "expand" => ItemAction::Expand,
                "collapse" => ItemAction::Collapse,
                _ => ItemAction::Click,
            };
            let named = obj.get("item").and_then(Value::as_str).and_then(|name| ui.access_items(id).iter().position(|i| i.name.trim().eq_ignore_ascii_case(name.trim())));
            let done = match (named, obj.get("index").and_then(Value::as_u64)) {
                (Some(i), _) => ui.access_action(id, i, action),
                (None, Some(i)) => ui.access_action(id, i as usize, action),
                _ => return Err("click_item: informe \"item\" (o texto) ou \"index\"".into()),
            };
            if done { Ok(Value::Null) } else { Err("item não encontrado ou sem ação".into()) }
        }
        "focus" => {
            let id = target(ui, obj)?;
            Ok(Value::Bool(ui.set_focus(id)))
        }
        // Rola as caixas em volta do controle até ele aparecer, sem dar o foco (o `focus` já
        // rola sozinho).
        "scroll_into_view" => {
            let id = target(ui, obj)?;
            ui.scroll_into_view(id);
            Ok(Value::Null)
        }
        // O controle com foco no form (o nome; `null` sem foco).
        "focused" => {
            let form = target(ui, obj)?;
            let root = ui.root_of(form);
            Ok(ui.focused(root).and_then(|f| ui.name(f).map(|n| Value::String(n.to_string()))).unwrap_or(Value::Null))
        }
        // Uma tecla no form (`"Enter"`, `"Shift+Tab"`, `"Alt+S"`), como se fosse apertada:
        // vai ao controle com foco, e valem o Tab, as `tab_keys` e o Alt+letra.
        // `modifiers` soma às da própria tecla (`{"key": "A", "modifiers": "Ctrl"}` é o Ctrl+A).
        "key" => {
            let form = target(ui, obj)?;
            let root = ui.root_of(form);
            let (mut modifiers, key) = aylis_core::parse_shortcut(string(obj, "key")?).ok_or("tecla inválida (ex.: \"Enter\", \"Shift+Tab\", \"Ctrl+A\", \"Alt+S\")")?;
            let extra = self::modifiers(obj)?;
            modifiers.shift |= extra.shift;
            modifiers.ctrl |= extra.ctrl;
            modifiers.alt |= extra.alt;
            modifiers.meta |= extra.meta;
            let event = aylis_core::KeyEvent { key, modifiers, ..Default::default() };
            ui.key_down(root, event);
            ui.key_up(root, event);
            Ok(Value::Null)
        }
        // Texto digitado no controle com foco (passa pelos caracteres liberados e bloqueados).
        "type" => {
            let form = target(ui, obj)?;
            let root = ui.root_of(form);
            ui.text_input(root, string(obj, "text")?);
            Ok(Value::Null)
        }
        // Próximo / anterior na ordem do Tab.
        "focus_next" | "focus_prev" => {
            let form = target(ui, obj)?;
            let root = ui.root_of(form);
            Ok(Value::Bool(ui.focus_next(root, cmd == "focus_next")))
        }
        "find" => {
            let name = string(obj, "name")?;
            Ok(ui.find(name).map_or(Value::Null, |id| Value::from(id.to_u64())))
        }
        "save" => {
            let id = target(ui, obj)?;
            let mut saved = aylis_json::save_value(ui, id).map_err(|e| e.to_string())?;
            if outside() {
                mask_saved(&mut saved);
            }
            Ok(saved)
        }
        "theme" => {
            let theme = match (obj.get("theme"), obj.get("name").and_then(Value::as_str)) {
                (Some(theme), _) => aylis_json::theme_from_value(theme).map_err(|e| e.to_string())?,
                (None, Some("dark")) => Theme::dark(),
                (None, Some("light")) => Theme::light(),
                _ => return Err("informe \"theme\" (JSON) ou \"name\": \"light\"/\"dark\"".into()),
            };
            ui.set_theme(theme);
            Ok(Value::Null)
        }
        "locale" => {
            let locale = LocaleInfo::for_language(string(obj, "locale")?);
            ui.services_mut().locale = Some(Box::new(locale));
            Ok(Value::Null)
        }
        "data" => data(ui, obj),
        "batch" => {
            let commands = obj.get("commands").and_then(Value::as_array).ok_or("falta \"commands\" (lista)")?;
            Ok(Value::Array(
                commands
                    .iter()
                    .map(|c| execute(ui, c).unwrap_or_else(|e| json!({ "error": e })))
                    .collect(),
            ))
        }
        "create_form" => {
            // `new`: mais uma instância (outra janela do mesmo form), mesmo que ele já exista.
            let name = string(obj, "name")?;
            let fresh = obj.get("new").and_then(Value::as_bool).unwrap_or(false);
            let id = if fresh { ui.create_form_instance(name) } else { ui.create_form(name) }.map_err(|e| e.to_string())?;
            aylis_data::open_active(ui);
            Ok(json!({ "id": id.to_u64(), "name": ui.name(id) }))
        }
        "show" => {
            let id = target(ui, obj)?;
            ui.show(id).map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        "show_modal" => {
            let id = target(ui, obj)?;
            let handler = obj.get("handler").and_then(Value::as_str).map(str::to_string);
            let container = obj.get("container").map(|c| resolve(ui, c)).transpose()?;
            let on_close = move |ui: &mut Ui, result: ModalResult| {
                if let Some(handler) = handler {
                    let args = EventArgs::Value(PropValue::Enum(result.name().to_string()));
                    ui.call_handler(id, "on_modal_result", &handler, &args);
                }
            };
            // `container`: o modal só numa parte da tela (a página de uma aba).
            match container {
                Some(container) => ui.show_modal_in(id, container, on_close),
                None => ui.show_modal(id, on_close),
            }
            .map_err(|e| e.to_string())?;
            Ok(Value::Null)
        }
        // Os componentes de uma instância de form (o cliente monta a classe do form com eles):
        // {"cmd": "components", "target": 4294967300} → [{"name", "id", "class"}...]. Só os
        // do próprio form (um form embutido num frame é outra instância).
        "components" => {
            let form = target(ui, obj)?;
            let mut out = Vec::new();
            // Pelo escopo: o que flutua fora do lugar (o Popover aberto na raiz) é do form de
            // onde veio.
            let mut stack: Vec<_> = ui.scope_children(form).collect();
            while let Some(id) = stack.pop() {
                if ui.form_of(id) != form {
                    continue;
                }
                if let Some(name) = ui.name(id).filter(|n| !n.is_empty()) {
                    out.push(json!({ "name": name, "id": id.to_u64(), "class": ui.class_name(id).unwrap_or_default() }));
                }
                stack.extend(ui.scope_children(id));
            }
            Ok(Value::Array(out))
        }
        "close" => match obj.get("target") {
            Some(t) => {
                let id = resolve(ui, t)?;
                Ok(Value::Bool(ui.close(id)))
            }
            None => {
                ui.request_close();
                Ok(Value::Null)
            }
        },
        "media" => media(ui, obj),
        "tree" => {
            let root = optional_target(ui, obj.get("target"))?;
            // `depth` (níveis abaixo da raiz) e `visible_only` para não trazer a árvore inteira.
            let depth = obj.get("depth").and_then(Value::as_u64).map_or(usize::MAX, |d| d as usize);
            let visible_only = obj.get("visible_only").and_then(Value::as_bool).unwrap_or(false);
            Ok(inspect::tree_with(ui, root, depth, visible_only))
        }
        "props" => {
            let id = target(ui, obj)?;
            Ok(inspect::props(ui, id))
        }
        // Onde o componente ficou depois do layout: relativo ao form e ao pai.
        "rect" => {
            let id = target(ui, obj)?;
            ui.layout();
            let abs = ui.absolute_rect(id).ok_or("componente sem posição")?;
            let own = ui.bounds(id).ok_or("componente sem posição")?;
            Ok(serde_json::json!({ "x": abs.x, "y": abs.y, "width": abs.width, "height": abs.height, "in_parent": [own.x, own.y, own.width, own.height] }))
        }
        "highlight" => {
            let id = target(ui, obj)?;
            inspect::highlight(ui, id)?;
            Ok(Value::Null)
        }
        // `values`: os `{0}`, `{1}`... do texto (o texto traduzido muda a ordem se precisar).
        "tr" => {
            let text = ui.tr(string(obj, "text")?);
            Ok(Value::String(match obj.get("values").and_then(Value::as_array) {
                Some(values) => fill_values(&text, values, 0),
                None => text,
            }))
        }
        // A quantidade: `count`, a forma do singular (`one`) e a do plural (`other`, a chave da
        // tradução); `{0}` é a quantidade e `values` vêm em `{1}`, `{2}`...
        "tr_plural" => {
            let count = obj.get("count").and_then(Value::as_f64).ok_or("falta \"count\" (número)")?;
            let text = ui.tr_plural(count, string(obj, "one")?, string(obj, "other")?);
            Ok(Value::String(match obj.get("values").and_then(Value::as_array) {
                Some(values) => fill_values(&text, values, 1),
                None => text,
            }))
        }
        "set_language" => {
            aylis_project::i18n::set_language(ui, string(obj, "language")?);
            Ok(Value::Null)
        }
        "put_resource" => {
            let bytes = aylis_core::image::decode_base64(string(obj, "base64")?).ok_or("put_resource: \"base64\" não é base64")?;
            ui.put_resource(string(obj, "path")?, bytes);
            Ok(Value::Null)
        }
        "remove_resource" => Ok(Value::Bool(ui.remove_resource(string(obj, "path")?))),
        #[cfg(feature = "ui")]
        "toast" => {
            aylis_controls::toast(ui, string(obj, "text")?);
            Ok(Value::Null)
        }
        // A marca à mão do profiler num roteiro: mede do começo ao fim. Desligado, não guarda nada.
        "profile_begin" => {
            let name = string(obj, "name")?.to_string();
            PROFILE_MARKS.with(|m| m.borrow_mut().push((name, aylis_core::profile::now())));
            Ok(Value::Null)
        }
        "profile_end" => {
            if let Some((name, start)) = PROFILE_MARKS.with(|m| m.borrow_mut().pop()) {
                aylis_core::profile::record(aylis_core::profile::Lane::Mark, &name, start, (aylis_core::profile::now() - start).max(0.0));
            }
            Ok(Value::Null)
        }
        #[cfg(feature = "ui")]
        "message_dlg" => {
            use aylis_controls::DlgKind;
            let text = string(obj, "text")?.to_string();
            let kind = match obj.get("kind").and_then(Value::as_str).unwrap_or("information") {
                "warning" => DlgKind::Warning,
                "error" => DlgKind::Error,
                "confirmation" => DlgKind::Confirmation,
                _ => DlgKind::Information,
            };
            let buttons: Vec<ModalResult> = obj
                .get("buttons")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|b| b.as_str().and_then(ModalResult::from_name)).collect())
                .unwrap_or_default();
            let handler = obj.get("handler").and_then(Value::as_str).map(str::to_string);
            let form = aylis_controls::message_dlg(ui, &text, kind, &buttons, move |ui, result| {
                if let (Some(handler), Some(main)) = (handler, ui.main_form()) {
                    let args = EventArgs::Value(PropValue::Enum(result.name().to_string()));
                    ui.call_handler(main, "on_modal_result", &handler, &args);
                }
            });
            dialog_icon(ui, form, obj);
            Ok(json!(ui.path_of(form)))
        }
        // A pergunta com um campo (o `prompt`): o texto no OK, `null` no Cancelar.
        #[cfg(feature = "ui")]
        "prompt" => {
            let title = obj.get("title").and_then(Value::as_str).unwrap_or_default().to_string();
            let label = obj.get("label").and_then(Value::as_str).unwrap_or_default().to_string();
            let value = obj.get("value").and_then(Value::as_str).unwrap_or_default().to_string();
            let handler = obj.get("handler").and_then(Value::as_str).map(str::to_string);
            let form = aylis_controls::prompt(ui, &title, &label, &value, move |ui, text| {
                if let (Some(handler), Some(main)) = (handler, ui.main_form()) {
                    let args = EventArgs::Value(text.map_or(PropValue::Null, PropValue::String));
                    ui.call_handler(main, "on_prompt_result", &handler, &args);
                }
            });
            if obj.get("required").and_then(Value::as_bool) == Some(true) {
                aylis_controls::set_prompt_required(ui, form, true);
            }
            dialog_icon(ui, form, obj);
            Ok(json!(ui.path_of(form)))
        }
        #[cfg(feature = "ui")]
        "execute" => {
            let id = target(ui, obj)?;
            if ui.get::<aylis_controls::MessageDialog>(id).is_some() {
                aylis_controls::MessageDialog::execute(ui, id);
            } else {
                aylis_controls::OpenDialog::execute(ui, id);
            }
            Ok(Value::Null)
        }
        "modal_result" => {
            let id = target(ui, obj)?;
            let name = string(obj, "result")?;
            let result = ModalResult::from_name(name).ok_or_else(|| format!("resultado '{name}' inválido (use {})", ModalResult::NAMES.join(", ")))?;
            ui.set_modal_result(id, result);
            Ok(Value::Null)
        }
        other => Err(format!("comando desconhecido '{other}'")),
    }
}

/// As operações do comando `media` (e do `invoke` num player).
const MEDIA_OPS: &[&str] = &["play", "pause", "stop", "seek", "position", "duration", "playing", "ready"];

#[cfg(not(feature = "ui"))]
fn media(_: &mut Ui, _: &Map<String, Value>) -> Result<Value, String> {
    Err("este programa não tem os players de mídia (console ou serviço)".into())
}

/// Comandos dos players de mídia.
#[cfg(feature = "ui")]
fn media(ui: &mut Ui, obj: &Map<String, Value>) -> Result<Value, String> {
    use aylis_media::{MediaPlayer, VideoPlayer};
    let id = target(ui, obj)?;
    let op = string(obj, "op")?;
    let video = ui.get::<VideoPlayer>(id).is_some();
    if !video && ui.get::<MediaPlayer>(id).is_none() {
        return Err("o alvo não é um MediaPlayer nem um VideoPlayer".into());
    }
    let seconds = obj.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);
    Ok(match (op, video) {
        ("play", true) => VideoPlayer::play(ui, id).map(|_| Value::Null)?,
        ("play", false) => MediaPlayer::play(ui, id).map(|_| Value::Null)?,
        ("pause", true) => {
            VideoPlayer::pause(ui, id);
            Value::Null
        }
        ("pause", false) => {
            MediaPlayer::pause(ui, id);
            Value::Null
        }
        ("stop", true) => {
            VideoPlayer::stop(ui, id);
            Value::Null
        }
        ("stop", false) => {
            MediaPlayer::stop(ui, id);
            Value::Null
        }
        ("seek", true) => {
            VideoPlayer::seek(ui, id, seconds);
            Value::Null
        }
        ("seek", false) => {
            MediaPlayer::seek(ui, id, seconds);
            Value::Null
        }
        ("position", true) => json!(VideoPlayer::position(ui, id)),
        ("position", false) => json!(MediaPlayer::position(ui, id)),
        ("duration", true) => json!(VideoPlayer::duration(ui, id)),
        ("duration", false) => json!(MediaPlayer::duration(ui, id)),
        ("playing", true) => json!(VideoPlayer::is_playing(ui, id)),
        ("playing", false) => json!(MediaPlayer::is_playing(ui, id)),
        ("ready", true) => json!(VideoPlayer::is_ready(ui, id)),
        ("ready", false) => json!(MediaPlayer::is_ready(ui, id)),
        (other, _) => return Err(format!("operação de mídia desconhecida '{other}'")),
    })
}

/// Os valores de `values` nos `{first}`, `{first + 1}`... do texto (texto como está, número e
/// o resto em JSON).
fn fill_values(text: &str, values: &[Value], first: usize) -> String {
    let mut out = text.to_string();
    for (i, v) in values.iter().enumerate() {
        let shown = match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        out = out.replace(&format!("{{{}}}", first + i), &shown);
    }
    out
}

fn string<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    obj.get(key).and_then(Value::as_str).ok_or_else(|| format!("falta \"{key}\" (texto)"))
}

/// `"nome"` ou id numérico.
pub fn resolve(ui: &Ui, value: &Value) -> Result<ComponentId, String> {
    match value {
        // Um nome solto que está em mais de um lugar (frames diferentes com o mesmo `lblTotal`):
        // pegar o primeiro mexia no componente errado sem avisar (relatório do InsightDB, 11/11).
        Value::String(name) if !name.is_empty() && !name.contains('.') => {
            // O caso comum (um só com o nome) pelo índice, sem percorrer a árvore a cada
            // comando (a enxurrada de cotações, 26/11); o resto monta a mensagem.
            if ui.count_named(name) == 1 {
                if let Some(id) = ui.find(name) {
                    return Ok(id);
                }
            }
            let found = named_everywhere(ui, name);
            match found.as_slice() {
                [one] => Ok(*one),
                [] => ui.find_path(name).ok_or_else(|| format!("componente '{name}' não encontrado")),
                many => Err(format!(
                    "o nome '{name}' está em {} lugares; use o caminho ou o id: {}",
                    many.len(),
                    many.iter().map(|&id| format!("{} (id {})", ui.path_of(id), id.to_u64())).collect::<Vec<_>>().join(", ")
                )),
            }
        }
        Value::String(name) => ui.find_path(name).ok_or_else(|| format!("componente '{name}' não encontrado")),
        Value::Number(n) => {
            let id = ComponentId::from_u64(n.as_u64().ok_or("id inválido")?);
            if ui.contains(id) { Ok(id) } else { Err(format!("componente {n} não existe (ou foi liberado)")) }
        }
        other => Err(format!("alvo inválido: {other} (use o nome ou o id)")),
    }
}

/// Todos os componentes chamados `name` (sem diferenciar maiúsculas), em todos os forms abertos.
fn named_everywhere(ui: &Ui, name: &str) -> Vec<ComponentId> {
    let mut found = Vec::new();
    let mut stack: Vec<ComponentId> = ui.roots().to_vec();
    while let Some(id) = stack.pop() {
        if ui.name(id).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            found.push(id);
        }
        stack.extend(ui.children(id).iter().copied());
    }
    found
}

/// O ponto de um comando de mouse, no form: `x`/`y` dentro do componente (padrão: o meio).
/// Devolve o form e o ponto nele.
/// Aperta em `start` no form `root` e anda até o arrasto começar (como o mouse que sai da
/// janela); erro se ali não há nada que arraste.
fn start_drag_between_forms(ui: &mut Ui, root: ComponentId, start: aylis_core::PointF, event: aylis_core::PointerEvent) -> Result<(), String> {
    ui.pointer_move(root, event);
    ui.pointer_down(root, event);
    // Na diagonal, para baixo: sai de uma faixa (a aba puxada para fora) e passa do limiar.
    for i in 1..=6 {
        let at = aylis_core::PointF::new(start.x + 6.0 * i as f32, start.y + 12.0 * i as f32);
        ui.pointer_move(root, aylis_core::PointerEvent { position: at, ..event });
        ui.process_events();
    }
    if !ui.dragging(root) {
        ui.pointer_up(root, event);
        return Err("drag: o arrasto não começou (o componente em \"from\" não arrasta)".into());
    }
    Ok(())
}

fn point_in(ui: &mut Ui, id: ComponentId, x: Option<&Value>, y: Option<&Value>) -> Result<(ComponentId, aylis_core::PointF), String> {
    ui.update_layout();
    let rect = ui.absolute_rect(id).ok_or("o componente não está numa tela")?;
    let coord = |v: Option<&Value>, size: f32, name: &str| -> Result<f32, String> {
        match v {
            None | Some(Value::Null) => Ok(size / 2.0),
            Some(v) => v.as_f64().map(|n| n as f32).ok_or(format!("\"{name}\" tem de ser um número")),
        }
    };
    let at = aylis_core::PointF::new(rect.x + coord(x, rect.width, "x")?, rect.y + coord(y, rect.height, "y")?);
    Ok((ui.root_of(id), at))
}

/// As teclas seguradas de um comando de mouse ou de tecla: `"Ctrl+Shift"` ou
/// `["ctrl", "shift"]` (ctrl, shift, alt, meta/cmd/win).
fn modifiers(obj: &Map<String, Value>) -> Result<aylis_core::Modifiers, String> {
    let names: Vec<String> = match obj.get("modifiers") {
        None | Some(Value::Null) => return Ok(aylis_core::Modifiers::default()),
        Some(Value::String(s)) => s.split('+').map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).collect(),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(|s| s.trim().to_lowercase()).ok_or("\"modifiers\": uma lista de nomes")).collect::<Result<_, _>>()?,
        Some(_) => return Err("\"modifiers\": \"Ctrl+Shift\" ou [\"ctrl\", \"shift\"]".into()),
    };
    let mut m = aylis_core::Modifiers::default();
    for name in names {
        match name.as_str() {
            "ctrl" | "control" => m.ctrl = true,
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            "meta" | "cmd" | "win" => m.meta = true,
            other => return Err(format!("tecla modificadora desconhecida: {other} (use ctrl, shift, alt, meta)")),
        }
    }
    Ok(m)
}

/// O botão de um comando de mouse (`left`, o padrão; `right`; `middle`).
fn button(obj: &Map<String, Value>) -> Result<PointerButton, String> {
    match obj.get("button").and_then(Value::as_str).unwrap_or("left") {
        "left" | "primary" => Ok(PointerButton::Primary),
        "right" | "secondary" => Ok(PointerButton::Secondary),
        "middle" => Ok(PointerButton::Middle),
        other => Err(format!("botão desconhecido: {other} (use left, right, middle)")),
    }
}

fn target(ui: &Ui, obj: &Map<String, Value>) -> Result<ComponentId, String> {
    resolve(ui, obj.get("target").ok_or("falta \"target\"")?)
}

fn optional_target(ui: &Ui, value: Option<&Value>) -> Result<Option<ComponentId>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(v) => resolve(ui, v).map(Some),
    }
}

/// Um argumento de `invoke`: o valor JSON como ele é (sem o tipo de uma propriedade).
fn json_arg(v: &Value) -> PropValue {
    match v {
        Value::Bool(b) => PropValue::Bool(*b),
        Value::Number(n) => n.as_i64().map(PropValue::Int).unwrap_or_else(|| PropValue::Float(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => PropValue::String(s.clone()),
        Value::Null => PropValue::Null,
        other => PropValue::String(other.to_string()),
    }
}

fn get(ui: &Ui, id: ComponentId, name: &str) -> Result<Value, String> {
    let mut value = ui.get_prop(id, name).map_err(|e| e.to_string())?;
    if outside() {
        value = aylis_core::secret::outside(ui, id, name, value);
    }
    Ok(aylis_json::prop_to_json(ui, &value))
}

// ---------------------------------------------------------------------------

/// Chave vinda do JSON para comparar com valores do dataset.
fn json_key(json: &Value) -> aylis_data::Value {
    match json {
        Value::Null => aylis_data::Value::Null,
        Value::Bool(b) => aylis_data::Value::Bool(*b),
        Value::Number(n) => n.as_i64().map(aylis_data::Value::Int).unwrap_or_else(|| aylis_data::Value::Float(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => aylis_data::Value::String(s.clone()),
        other => aylis_data::Value::String(other.to_string()),
    }
}

fn data(ui: &mut Ui, obj: &Map<String, Value>) -> Result<Value, String> {
    let id = target(ui, obj)?;
    if ui.get::<aylis_data::ClientDataSet>(id).is_none() {
        return Err(format!("'{}' não é um ClientDataSet", ui.name(id).unwrap_or("?")));
    }
    let op = string(obj, "op")?;
    let mut ds = data_set(ui, id);
    let ok = |r: aylis_data::DataResult| r.map(|_| Value::Null).map_err(|e| e.message);
    match op {
        "load" => ok(ds.load_json(obj.get("rows").ok_or("falta \"rows\"")?)),
        // A carga grande no formato colunar (sem repetir os nomes dos campos em cada registro).
        "load_columns" => ok(ds.load_columns(obj.get("fields").ok_or("falta \"fields\"")?, obj.get("columns").ok_or("falta \"columns\"")?)),
        "append" => {
            let more = obj.get("has_more").and_then(Value::as_bool).unwrap_or(false);
            ok(ds.append_json(obj.get("rows").ok_or("falta \"rows\"")?, more))
        }
        // Recusas são respostas normais do app: voltam no resultado, não como erro.
        "reconcile" => {
            let results = obj.get("results").ok_or("falta \"results\"")?;
            let results = ds.parse_results(&json!({ "results": results }).to_string()).map_err(|e| e.message)?;
            let rejected: Vec<&str> = results.iter().filter_map(|r| r.error.as_deref()).collect();
            let rejected = json!({ "rejected": rejected });
            let _ = ds.reconcile(&results);
            Ok(rejected)
        }
        "first" => ok(ds.first()),
        "prior" => ok(ds.prior()),
        "next" => ok(ds.next()),
        "last" => ok(ds.last()),
        "move_to" => ok(ds.move_to(obj.get("index").and_then(Value::as_u64).ok_or("falta \"index\"")? as usize)),
        "edit" => ok(ds.edit()),
        "insert" => ok(ds.insert()),
        "append_record" => ok(ds.append()),
        "post" => ok(ds.post()),
        "cancel" => ok(ds.cancel()),
        "delete" => ok(ds.delete()),
        // Responde quando tudo foi gravado, com o número de
        // registros que não foram (o `on_apply_updates` remoto é pergunta: espera a resposta).
        "apply" => {
            let result = ds.apply_updates();
            match result {
                Err(e) if ds.apply_errors() == 0 => Err(e.message),
                _ => Ok(json!(ds.apply_errors())),
            }
        }
        "cancel_updates" => ok(ds.cancel_updates()),
        "refresh" => {
            ds.refresh_links();
            Ok(Value::Null)
        }
        "set_has_more" => ok(ds.set_has_more(obj.get("value").and_then(Value::as_bool).unwrap_or(false))),
        "set_value" => {
            let field = string(obj, "field")?;
            let json = obj.get("value").cloned().unwrap_or(Value::Null);
            let value = json_to_value(&json, ds.view().field(field).map_err(|e| e.message)?)?;
            ok(ds.set_value(field, value))
        }
        "set_text" => {
            let field = string(obj, "field")?;
            ok(ds.set_text(field, string(obj, "text")?))
        }
        // Vários campos de uma vez (uma ida e volta só): { "values": { "nome": "Ana", "limite": "100" } }.
        // Entra em edição se preciso; o primeiro erro interrompe e diz o campo.
        "set_values" => {
            let values = obj.get("values").and_then(Value::as_object).ok_or("falta \"values\" (objeto)")?;
            if !ds.state().is_editing() {
                ds.edit().map_err(|e| e.message)?;
            }
            for (field, json) in values {
                let value = json_to_value(json, ds.view().field(field).map_err(|e| e.message)?)?;
                ds.set_value(field, value).map_err(|e| format!("{field}: {}", e.message))?;
            }
            Ok(Value::Null)
        }
        "locate" => {
            let field = string(obj, "field")?;
            let json = obj.get("value").cloned().unwrap_or(Value::Null);
            let value = json_to_value(&json, ds.view().field(field).map_err(|e| e.message)?)?;
            ds.locate(field, value).map(Value::Bool).map_err(|e| e.message)
        }
        "set_filter" => ok(ds.set_filter(obj.get("filter").and_then(Value::as_str).unwrap_or_default())),
        "set_index" => ok(ds.set_index(obj.get("index").and_then(Value::as_str).unwrap_or_default())),
        "set_index_name" => ok(ds.set_index_name(obj.get("name").and_then(Value::as_str).unwrap_or_default())),
        // Parâmetro do filtro: { "name": "minimo", "value": 1000 }.
        "set_param" => {
            let name = string(obj, "name")?;
            ok(ds.set_param(name, json_key(obj.get("value").unwrap_or(&Value::Null))))
        }
        "revert_record" => ok(ds.revert_record()),
        // Resposta ao on_get_text: { "field": "valor", "texts": [[1, "um"], [2, "dois"]] }.
        "field_texts" => {
            let field = string(obj, "field")?;
            let pairs = obj.get("texts").and_then(Value::as_array).ok_or("falta \"texts\" (lista de [valor, texto])")?;
            let texts = pairs
                .iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((json_key(p.first()?), p.get(1)?.as_str().unwrap_or_default().to_string()))
                })
                .collect();
            ok(ds.set_field_texts(field, texts))
        }
        // Resposta ao on_validate: { "field": "cpf", "message": "CPF inválido" } (sem
        // message, ou null, limpa).
        "field_error" => {
            let field = string(obj, "field")?;
            let message = obj.get("message").and_then(Value::as_str).map(str::to_string);
            ok(ds.set_field_error(field, message))
        }
        "lookup" => {
            let key_fields = string(obj, "key_fields")?;
            let result = string(obj, "result_field")?;
            let keys: Vec<aylis_data::Value> = match obj.get("keys") {
                Some(Value::Array(list)) => list.iter().map(json_key).collect(),
                Some(k) => vec![json_key(k)],
                None => return Err("falta \"keys\"".into()),
            };
            Ok(ds.view().lookup(key_fields, &keys, result).map(|v| value_to_json(&v)).unwrap_or(Value::Null))
        }
        "value" => ds.value(string(obj, "field")?).map(|v| value_to_json(&v)).map_err(|e| e.message),
        "text" => ds.text(string(obj, "field")?).map(Value::String).map_err(|e| e.message),
        "record" => record(&ds),
        "info" => {
            let v = ds.view();
            Ok(json!({
                "state": format!("{:?}", v.state()).to_lowercase(),
                "rec_no": v.rec_no(),
                "count": v.record_count(),
                "changes": v.change_count(),
                "has_more": v.has_more(),
                "bof": v.bof(),
                "eof": v.eof(),
                // Situação do registro atual: "unmodified", "modified" ou "inserted".
                "status": v.update_status().map(|s| format!("{s:?}").to_lowercase()),
            }))
        }
        "delta" => {
            let changes = ds.delta_with_details().map_err(|e| e.message)?;
            let name = ds.ui().name(id).unwrap_or_default().to_string();
            serde_json::from_str(&aylis_data::json::delta_to_json(&name, &changes)).map_err(|e| e.to_string())
        }
        other => Err(format!("operação de dados desconhecida '{other}'")),
    }
}

fn record(ds: &DataSet<'_>) -> Result<Value, String> {
    let v = ds.view();
    let mut out = Map::new();
    for name in v.field_names() {
        out.insert(name.clone(), value_to_json(&v.value(&name).map_err(|e| e.message)?));
    }
    Ok(Value::Object(out))
}

// ---------------------------------------------------------------------------
