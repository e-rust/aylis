//! As duas páginas que a API mostra (a documentação e as estatísticas), na tela Rotas: o cadastro das
//! estatísticas e a escolha entre a página pronta e a personalizada, um projeto web dentro do projeto.

use aylis_api::model::{ApiStats, DEFAULT_STATS_CALLS, DEFAULT_STATS_DAYS};
use aylis_tools::apipages;

use super::*;

/// Na ordem do [`ApiStats`], sem o `off` (é a caixa do alto que desliga).
const WHO: [&str; 3] = ["Quem tem o token (sem token, só este computador)", "Só este computador", "Público na rede, sem token"];

const PAGE: [&str; 2] = ["A pronta do Aylis", "Personalizada"];

/// Grava o que a API guarda e mostra dos próprios números.
pub fn save_stats(state: &Shared, server: &ServerInfo) -> Result<(), String> {
    change(state, &server.form, |doc| {
        let id = find(doc, &server.name)?;
        doc.begin_change();
        let values = [
            ("metrics", json!(server.metrics)),
            ("metrics_token_env", json!(server.metrics_token_env)),
            ("stats", json!(server.stats.name())),
            ("stats_path", json!(server.stats_path)),
            ("stats_page", json!(server.stats_page)),
            ("stats_file", json!(server.stats_file)),
            ("stats_days", json!(server.stats_days)),
            ("stats_calls", json!(server.stats_calls)),
        ];
        set_all(doc, id, &values)?;
        doc.select(Some(id));
        Ok(())
    })
}

/// A linha "Página": a pronta ou a personalizada, que se abre noutra janela da IDE e se publica nos
/// `assets` do projeto. Devolve o combo.
pub(super) fn page_line(ui: &mut Ui, body: ComponentId, state: &Shared, server: &ServerInfo, page: ApiPage, error: ComponentId) -> ComponentId {
    let line = field(ui, body, "Página");
    let publish = tool(ui, line, "Publicar", 90.0, "");
    let open = tool(ui, line, "Abrir o projeto", 130.0, "");
    for id in [publish, open] {
        ui.control_mut(id).unwrap().set_align(Align::Right).set_margins([4.0, 0.0, 0.0, 0.0]);
        ui.control_mut(id).unwrap().set_visible(crate::lite::can(crate::lite::Capability::Disk));
    }
    let choice = combo(ui, line, &PAGE, PAGE[usize::from(!server.page_folder(page).is_empty())]);
    let enable: Redraw = Rc::new(move |ui: &mut Ui| {
        let custom = index_of(ui, choice) == 1;
        for id in [publish, open] {
            ui.control_mut(id).unwrap().set_enabled(custom);
        }
    });
    enable(ui);
    ui.on(choice, "on_change", move |ui, _, _| enable(ui));
    let say = move |ui: &mut Ui, text: String, token: &str| {
        let color = ui.theme().color(token);
        let _ = ui.set_prop(error, "text", text);
        let _ = ui.set_prop(error, "color", color);
    };
    {
        let state = state.clone();
        ui.on_click(open, move |ui, _| {
            let Some(project) = state.borrow().project.clone() else { return };
            let opened = apipages::customize(&project, page).and_then(|custom| {
                if crate::actions::running_tests() {
                    return Ok(custom);
                }
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                std::process::Command::new(exe).arg(&custom.path).spawn().map_err(|e| e.to_string())?;
                Ok(custom)
            });
            match opened {
                Ok(custom) => {
                    let text = ui.tr("O projeto da página está em {}: depois de mudar, publique").replace("{}", &custom.path.display().to_string());
                    say(ui, text, "text_muted");
                }
                Err(e) => say(ui, format!("⚠ {e}"), "danger"),
            }
        });
    }
    let (state, server) = (state.clone(), server.clone());
    ui.on_click(publish, move |ui, _| {
        if !crate::trust::allowed(&state) {
            return;
        }
        let Some(project) = state.borrow().project.clone() else { return };
        let (title, done) = (ui.tr("Publicando a página {}").replace("{}", page.project()), ui.tr("Página publicada em {}"));
        let server = server.clone();
        let started = crate::jobs::start(&state, crate::jobs::Slot::Main, title, move |control, sender| {
            apipages::customize(&project, page)?;
            let out = apipages::publish_custom(&project, &server, page, control, &mut |e| sender.send(crate::jobs::Msg::Event(e)))?;
            Ok(done.replace("{}", &out.display().to_string()))
        });
        let text = if started { ui.tr("Publicando: acompanhe nas Mensagens. A API mostra a página na próxima compilação") } else { state.borrow().status.clone() };
        say(ui, text, "text_muted");
    });
    choice
}

/// A pasta que a escolha da linha "Página" grava (vazia: a pronta).
pub(super) fn page_chosen(ui: &Ui, choice: ComponentId, server: &ServerInfo, page: ApiPage) -> String {
    if index_of(ui, choice) == 1 { apipages::output(server, page) } else { String::new() }
}

/// Os números da API: se ela os guarda, onde, por quanto tempo, e a página que os mostra.
pub(super) fn stats_dialog(ui: &mut Ui, state: &Shared, server: ServerInfo, saved: Redraw) {
    let d = new_dialog(ui, "Estatísticas da API", 640.0, 540.0);
    let was_on = server.stats != ApiStats::Off && !server.stats_path.trim().is_empty();
    let on = check_box(ui, d.body, "Mostrar a página das estatísticas", was_on);
    let line = field(ui, d.body, "Caminho");
    let path = edit(ui, line, if was_on { &server.stats_path } else { "/stats" });
    let line = field(ui, d.body, "Quem vê a página");
    let who = combo(ui, line, &WHO, WHO[server.stats.index().min(WHO.len() - 1)]);
    let line = field(ui, d.body, "Variável do token");
    let token = edit(ui, line, &server.metrics_token_env);
    let _ = ui.set_prop(token, "placeholder", "o nome da variável de ambiente com a senha da página");
    let number = |ui: &mut Ui, caption: &str, value: u32, default: u32| {
        let line = field(ui, d.body, caption);
        let id = edit(ui, line, &value.to_string());
        let _ = ui.set_prop(id, "placeholder", default.to_string());
        id
    };
    let days = number(ui, "Guardar por (dias)", server.stats_days, DEFAULT_STATS_DAYS);
    let calls = number(ui, "Chamadas por rota", server.stats_calls, DEFAULT_STATS_CALLS);
    let line = field(ui, d.body, "Arquivo (SQLite)");
    let file = edit(ui, line, &server.stats_file);
    let _ = ui.set_prop(file, "placeholder", "data/<programa>-stats.db, ao lado do programa");
    let page = page_line(ui, d.body, state, &server, ApiPage::Stats, d.error);
    let hint = label(ui, d.body, "Os dois cliques numa rota mostram as últimas chamadas dela, com o IP, o usuário e o tempo: são dados pessoais, guardados só nesse arquivo e pelo prazo acima. Chamadas 0: nenhuma é guardada. Dias 0: nada vai para o disco.", Align::Top, 60.0);
    let _ = ui.set_prop(hint, "wrap", true);
    muted(ui, hint);
    let address = label(ui, d.body, "", Align::Top, 24.0);
    muted(ui, address);
    let show: Redraw = {
        let origin = server.origin();
        Rc::new(move |ui: &mut Ui| {
            let path = text_of(ui, path);
            let text = if checked(ui, on) && !path.is_empty() {
                ui.tr("Com o programa no ar: {}").replace("{}", &format!("{origin}{}", model::join_path(&[&path])))
            } else {
                ui.tr("O programa não mostra as estatísticas")
            };
            let _ = ui.set_prop(address, "text", text);
            // Só a primeira escolha usa o token.
            let uses_token = index_of(ui, who) == ApiStats::Auto.index();
            ui.control_mut(token).unwrap().set_enabled(uses_token);
        })
    };
    show(ui);
    for id in [on, path, who] {
        let show = show.clone();
        ui.on(id, "on_change", move |ui, _, _| show(ui));
    }
    let read = Rc::new(move |ui: &Ui| -> Result<ServerInfo, String> {
        let number = |id: ComponentId, default: u32, message: &str| match text_of(ui, id) {
            text if text.is_empty() => Ok(default),
            text => text.parse::<u32>().map_err(|_| ui.tr(message)),
        };
        let on = checked(ui, on);
        let path = text_of(ui, path);
        if on && path.is_empty() {
            return Err(ui.tr("informe o caminho da página"));
        }
        let new = ServerInfo {
            // Desligar a página não desliga as métricas, que outros podem ler.
            metrics: server.metrics || on,
            metrics_token_env: text_of(ui, token),
            stats: ApiStats::from_index(index_of(ui, who)).unwrap_or_default(),
            stats_path: if on { path } else { String::new() },
            stats_page: page_chosen(ui, page, &server, ApiPage::Stats),
            stats_file: text_of(ui, file),
            stats_days: number(days, DEFAULT_STATS_DAYS, "os dias são um número inteiro")?,
            stats_calls: number(calls, DEFAULT_STATS_CALLS, "as chamadas por rota são um número inteiro")?,
            ..server.clone()
        };
        if !model::path_params(&model::join_path(&[&new.stats_path]))?.is_empty() {
            return Err(ui.tr("o caminho da página não tem parâmetros"));
        }
        match model::check_server(&new).into_iter().next() {
            Some(p) => Err(p.message),
            None => Ok(new),
        }
    });
    let (state, read2) = (state.clone(), read.clone());
    run(
        ui,
        d,
        move |ui| read(ui).map(|_| ()),
        move |ui| match read2(ui).and_then(|new| save_stats(&state, &new)) {
            Ok(()) => saved(ui),
            Err(e) => state.borrow_mut().status = format!("⚠ {e}"),
        },
    );
    ui.set_focus(path);
}
