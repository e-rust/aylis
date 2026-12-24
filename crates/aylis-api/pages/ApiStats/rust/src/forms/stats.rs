//! A página das estatísticas da API: os totais, o movimento, as rotas, os bancos e os comandos SQL. Os
//! números vêm da própria API: os de agora (`data.json`), os guardados num período (`history.json`) e as
//! chamadas de uma rota (`calls.json`).
//!
//! Personalize à vontade: o visual está no form `stats`, e as contas, no `numbers.rs`.

use aylis::data::{data_set, format::format_date_time_with};
use aylis::json::serde_json::{self, Value};
use aylis::prelude::*;

use crate::browser;
use crate::generated::{ChartSeries, ChartSeriesPoint, FrmStats};
use crate::numbers::{self, Live, Period, Point, Totals};

#[derive(Default)]
pub struct Data {
    token: String,
    /// Os períodos que a API guarda; vazio: só os números de agora.
    periods: Vec<Period>,
    /// Os dias guardados de quando os períodos foram montados.
    days: u64,
    period: Option<Period>,
    /// O agrupamento, em segundos.
    group: u32,
    /// O último histórico lido e quando.
    past: Option<Value>,
    past_at: f64,
    live: Live,
    /// Conta os pedidos: a resposta de um período que já foi trocado é descartada.
    turn: u32,
    waiting: bool,
    /// As linhas que estão nas grades, para só trocar o que mudou.
    shown: [Value; 3],
    /// A rota das chamadas na tela, e as linhas lidas.
    route: String,
    calls: Vec<Value>,
}

#[allow(non_snake_case)]
impl FrmStats {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: crate::generated::Form) {
        ui.set_theme_mode(ThemeMode::System);
        let page = browser::page_url(&self.httpApi.base_url(ui));
        // A página fala só com a API que a entregou, pelo mesmo protocolo.
        self.httpApi.set_allow_http(ui, true);
        self.httpApi.set_base_url(ui, page);
        self.refresh(ui);
    }

    pub fn tmr_refresh_timer(&mut self, ui: &mut Ui, _sender: crate::generated::Timer) {
        if !self.data.waiting {
            self.refresh(ui);
        }
    }

    fn request(&self, path: &str) -> HttpRequest {
        let request = HttpRequest::get(path);
        if self.data.token.is_empty() { request } else { request.bearer(&self.data.token) }
    }

    /// Lê os números de agora e, na hora deles, os guardados.
    fn refresh(&mut self, ui: &mut Ui) {
        self.data.turn += 1;
        self.data.waiting = true;
        let (form, turn) = (self.form.id, self.data.turn);
        let now = HttpClient::fetch(ui, self.httpApi.id, self.request("data.json"));
        // Um grupo novo só aparece quando ele termina.
        let due = self.data.past.is_none() || ui.time() - self.data.past_at >= f64::from(self.data.group.min(60));
        let past = self.data.period.filter(|_| due).map(|p| HttpClient::fetch(ui, self.httpApi.id, self.request(&format!("history.json?minutes={}&step={}", p.minutes(), self.data.group))));
        let both = async move {
            let now = read(now.await)?;
            let past = match past {
                Some(past) => Some(read(past.await)?),
                None => None,
            };
            Ok((now, past))
        };
        ui.spawn_local(form, both, move |ui, reply: Result<(Value, Option<Value>), Fault>| {
            ui.with_form::<FrmStats>(form, move |f, ui| {
                if f.data.turn == turn {
                    f.data.waiting = false;
                    f.answer(ui, reply);
                }
            });
        });
    }

    /// Outro período ou agrupamento: o que está na tela já não vale.
    fn reload(&mut self, ui: &mut Ui) {
        self.data.past = None;
        self.refresh(ui);
    }

    /// Os períodos, na primeira vez e se a API religou guardando outros dias. Começa no último dia.
    fn offer(&mut self, ui: &mut Ui, days: u64) -> bool {
        if self.data.days == days {
            return false;
        }
        self.data.days = days;
        self.data.periods = if days == 0 { Vec::new() } else { Period::all(u32::try_from(days).unwrap_or(u32::MAX).min(3650)) };
        let chosen = self.data.periods.iter().position(|p| *p == Period::Days(1));
        self.data.period = chosen.map(|i| self.data.periods[i]);
        let names: Vec<String> = self
            .data
            .periods
            .iter()
            .map(|p| match p {
                Period::Hour => ui.tr("1 hora"),
                Period::Days(1) => ui.tr("24 horas"),
                Period::Days(days) => ui.tr("{0} dias").replace("{0}", &days.to_string()),
            })
            .collect();
        self.segPeriod.set_items(ui, &names);
        self.segPeriod.set_item_index(ui, chosen.unwrap_or_default() as i64);
        self.segPeriod.set_visible(ui, days > 0);
        self.layGroup.set_visible(ui, days > 0);
        self.offer_groups(ui);
        days > 0
    }

    fn offer_groups(&mut self, ui: &mut Ui) {
        let Some(period) = self.data.period else { return };
        let groups = numbers::groups(period);
        self.data.group = period.group();
        self.segGroup.set_items(ui, &groups.iter().map(|g| g.1).collect::<Vec<_>>());
        self.segGroup.set_item_index(ui, groups.iter().position(|g| g.0 == self.data.group).unwrap_or_default() as i64);
    }

    fn answer(&mut self, ui: &mut Ui, reply: Result<(Value, Option<Value>), Fault>) {
        let token = matches!(reply, Err(Fault::Token));
        self.pnlToken.set_visible(ui, token);
        self.tmrRefresh.set_enabled(ui, !token);
        let error = match &reply {
            Err(Fault::Token) if !self.data.token.is_empty() => ui.tr("O token não confere"),
            Err(Fault::Other(e)) => format!("{} ({e})", ui.tr("A API não respondeu")),
            _ => String::new(),
        };
        self.lblError.set_text(ui, &error);
        self.lblError.set_visible(ui, !error.is_empty());
        match reply {
            Ok((now, past)) => {
                if past.is_some() {
                    (self.data.past, self.data.past_at) = (past, ui.time());
                }
                // Na primeira resposta se sabe o que ela guarda: falta ler.
                if self.offer(ui, now["days"].as_u64().unwrap_or_default()) {
                    return self.reload(ui);
                }
                let past = self.data.past.take();
                self.show(ui, &now, past.as_ref());
                self.data.past = past;
            }
            Err(Fault::Token) => {
                self.sbPage.set_visible(ui, false);
                self.pnlCalls.set_visible(ui, false);
                ui.set_focus(self.edtToken.id);
            }
            // Os últimos números ficam na tela, com o aviso.
            Err(Fault::Other(_)) => {}
        }
    }

    fn show(&mut self, ui: &mut Ui, now: &Value, past: Option<&Value>) {
        let title = now["title"].as_str().unwrap_or_default();
        let name = format!("{title} · {}", ui.tr("Estatísticas"));
        browser::set_page_title(&name);
        self.lblTitle.set_text(ui, name);
        let since = now["since"].as_i64().unwrap_or_default() / 1000;
        let since = moment(ui, since, &format!("{} hh:nn", ui.locale().short_date_format));
        self.lblSince.set_text(ui, format!("{} {since}", ui.tr("No ar desde")));
        self.sbPage.set_visible(ui, self.data.route.is_empty());
        self.pnlCalls.set_visible(ui, !self.data.route.is_empty());
        self.btnCalls.set_visible(ui, now["calls"] == true);

        self.data.live.add(now);
        let from = past.unwrap_or(now);
        let total = Totals::of(from["routes"].as_array().map_or(&[], Vec::as_slice));
        self.kpiRequests.set_value(ui, total.requests);
        self.kpiFailed.set_value(ui, total.failed_percent());
        self.kpiAverage.set_value(ui, total.average_ms());
        let from = with_buckets(from, now);
        self.kpiSlow.set_value(ui, numbers::slowest_of_all(&from));
        self.kpiRunning.set_value(ui, now["running"].as_f64().unwrap_or_default());
        for (card, bytes) in [(self.kpiSent, total.bytes_out), (self.kpiReceived, total.bytes_in)] {
            let (unit, size) = numbers::size_unit(bytes);
            card.set_suffix(ui, unit);
            card.set_value(ui, bytes / size);
        }
        let points = match past {
            Some(past) => numbers::history(past),
            None => self.data.live.points.clone(),
        };
        self.draw(ui, &points);

        let other = ui.tr("(fora das rotas)");
        self.fill(ui, 0, numbers::routes(&from, &other));
        let pools = numbers::pools(now);
        self.layDatabase.set_visible(ui, pools.as_array().is_some_and(|p| !p.is_empty()));
        self.fill(ui, 1, pools);
        self.fill(ui, 2, numbers::statements(&from));
    }

    fn draw(&mut self, ui: &mut Ui, points: &[Point]) {
        let labels: Vec<String> = points.iter().map(|p| moment(ui, p.moment as i64, "yyyy-mm-dd hh:nn:ss")).collect();
        // Com muitos pontos, as marcas cobririam a linha.
        let point = if points.len() > 120 { ChartSeriesPoint::None } else { ChartSeriesPoint::Circle };
        let line = |name: String, color: &str, value: &dyn Fn(&Point) -> f64| ChartSeries { name, values: points.iter().map(value).collect(), color: Some(ui.theme().color(color)), point, ..Default::default() };
        let requests = [
            line(ui.tr("Pedidos"), "primary", &|p| p.requests),
            line(ui.tr("Recusados"), "warning", &|p| p.refused),
            line(ui.tr("Falhas"), "danger", &|p| p.failed),
        ];
        let (unit, size) = numbers::network_unit(points);
        let network = [line(ui.tr("Enviado"), "primary", &|p| p.sent / size), line(ui.tr("Recebido"), "success", &|p| p.received / size)];
        let times = [line(ui.tr("Tempo médio (ms)"), "primary", &|p| p.average_ms)];
        let group = if self.data.period.is_some() { self.data.group } else { numbers::LIVE_GROUP as u32 };
        let group = numbers::GROUPS.iter().find(|g| g.0 == group).map_or("", |g| g.1);
        self.chtRequests.set_title(ui, ui.tr("Pedidos a cada {0}").replace("{0}", group));
        self.chtNetwork.set_title(ui, format!("{} ({unit})", ui.tr("Rede")));
        for (chart, series) in [(self.chtRequests, &requests[..]), (self.chtNetwork, &network[..]), (self.chtTimes, &times[..])] {
            chart.set_labels(ui, &labels);
            chart.set_series(ui, series);
        }
    }

    /// Troca as linhas de uma grade, sem perder a escolhida.
    fn fill(&mut self, ui: &mut Ui, index: usize, rows: Value) {
        if self.data.shown[index] == rows {
            return;
        }
        let (cds, key, grid) = [(self.cdsRoutes.id, "route", self.grdRoutes), (self.cdsPools.id, "database", self.grdPools), (self.cdsStatements.id, "key", self.grdStatements)][index];
        let mut set = data_set(ui, cds);
        let chosen = set.text(key).unwrap_or_default();
        if let Err(e) = set.load_json(&rows) {
            eprintln!("{key}: {e}");
            return;
        }
        let _ = set.locate(key, chosen.as_str());
        let count = rows.as_array().map_or(0, Vec::len);
        grid.set_height(ui, 46.0 + 30.0 * count.clamp(2, 14) as f64);
        self.data.shown[index] = rows;
    }

    pub fn seg_period_change(&mut self, ui: &mut Ui, _sender: crate::generated::SegmentedControl, value: i64) {
        let period = usize::try_from(value).ok().and_then(|i| self.data.periods.get(i)).copied();
        if period.is_some() && period != self.data.period {
            self.data.period = period;
            self.offer_groups(ui);
            self.reload(ui);
        }
    }

    pub fn seg_group_change(&mut self, ui: &mut Ui, _sender: crate::generated::SegmentedControl, value: i64) {
        let Some(period) = self.data.period else { return };
        let Some((group, _)) = usize::try_from(value).ok().and_then(|i| numbers::groups(period).get(i)) else { return };
        if *group != self.data.group {
            self.data.group = *group;
            self.reload(ui);
        }
    }

    /// As chamadas da rota escolhida na grade.
    fn open_calls(&mut self, ui: &mut Ui) {
        if !self.btnCalls.visible(ui) {
            return;
        }
        let (code, name) = {
            let set = data_set(ui, self.cdsRoutes.id);
            (set.text("code").unwrap_or_default(), set.text("route").unwrap_or_default())
        };
        if code.is_empty() {
            return;
        }
        self.data.route = code;
        self.lblCalls.set_text(ui, name);
        self.sbPage.set_visible(ui, false);
        self.pnlCalls.set_visible(ui, true);
        ui.set_focus(self.grdCalls.id);
        self.load_calls(ui, None);
    }

    /// `before`: as de antes desta, depois das que já estão na tela.
    fn load_calls(&mut self, ui: &mut Ui, before: Option<i64>) {
        if before.is_none() {
            self.data.calls.clear();
            self.fill_calls(ui);
        }
        self.btnMore.set_visible(ui, false);
        self.lblCallsNote.set_text(ui, ui.tr("Carregando…"));
        let (form, route) = (self.form.id, self.data.route.clone());
        let mut path = format!("calls.json?route={}", browser::encode(&route));
        if let Some(id) = before {
            path.push_str(&format!("&before={id}"));
        }
        let reply = HttpClient::fetch(ui, self.httpApi.id, self.request(&path));
        ui.spawn_local(form, async move { read(reply.await) }, move |ui, reply| {
            ui.with_form::<FrmStats>(form, move |f, ui| {
                if f.data.route == route {
                    f.show_calls(ui, reply);
                }
            });
        });
    }

    fn show_calls(&mut self, ui: &mut Ui, reply: Result<Value, Fault>) {
        let found = match reply {
            Ok(found) => found,
            Err(Fault::Token) => return self.refresh(ui),
            Err(Fault::Other(e)) => return self.lblCallsNote.set_text(ui, format!("{} ({e})", ui.tr("A API não respondeu"))),
        };
        self.data.calls.extend(numbers::calls(&found, |ms| DateTime::from_unix_local(ms.div_euclid(1000), 0).map(|d| d.to_string()).unwrap_or_default()));
        self.fill_calls(ui);
        self.btnMore.set_visible(ui, found["more"] == true);
        let note = match self.data.calls.len() {
            0 => String::new(),
            count => ui.tr("As últimas {0}. O tempo vai até o fim do envio").replace("{0}", &count.to_string()),
        };
        self.lblCallsNote.set_text(ui, note);
    }

    fn fill_calls(&mut self, ui: &mut Ui) {
        if let Err(e) = data_set(ui, self.cdsCalls.id).load_json(&Value::Array(self.data.calls.clone())) {
            eprintln!("calls: {e}");
        }
    }

    pub fn btn_calls_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.open_calls(ui);
    }

    pub fn grd_routes_dbl_click(&mut self, ui: &mut Ui, sender: crate::generated::DataGrid, value: aylis::prelude::PointerEvent) {
        // No cabeçalho, o duplo clique é dele.
        if ui.get::<aylis::prelude::DataGrid>(sender.id).is_some_and(|g| g.row_at(value.position.y).is_some()) {
            self.open_calls(ui);
        }
    }

    pub fn grd_routes_key_down(&mut self, ui: &mut Ui, _sender: crate::generated::DataGrid, value: aylis::prelude::KeyEvent) -> Result<(), String> {
        if value.key == Key::Enter {
            // Sem isso, o Enter também abriria o texto da célula.
            ui.suppress_key();
            self.open_calls(ui);
        }
        Ok(())
    }

    pub fn btn_back_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.data.route.clear();
        self.pnlCalls.set_visible(ui, false);
        self.sbPage.set_visible(ui, true);
        ui.set_focus(self.grdRoutes.id);
    }

    pub fn btn_reload_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.load_calls(ui, None);
    }

    pub fn btn_more_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        let last = self.data.calls.last().and_then(|c| c["id"].as_i64());
        self.load_calls(ui, last);
    }

    pub fn form_key_down(&mut self, ui: &mut Ui, _sender: crate::generated::Form, value: aylis::prelude::KeyEvent) -> Result<(), String> {
        if value.key == Key::Escape && !self.data.route.is_empty() {
            self.btn_back_click(ui, self.btnBack);
        }
        Ok(())
    }

    pub fn btn_token_click(&mut self, ui: &mut Ui, _sender: crate::generated::Button) {
        self.data.token = self.edtToken.text(ui).trim().to_string();
        self.refresh(ui);
    }

    pub fn edt_token_key_down(&mut self, ui: &mut Ui, _sender: crate::generated::Edit, value: aylis::prelude::KeyEvent) -> Result<(), String> {
        if value.key == Key::Enter {
            self.btn_token_click(ui, self.btnToken);
        }
        Ok(())
    }
}

/// Um instante (segundos desde 1970) no horário e no idioma de quem vê.
fn moment(ui: &Ui, seconds: i64, pattern: &str) -> String {
    DateTime::from_unix_local(seconds, 0).map(|d| format_date_time_with(Some(d.date), Some(d.time), pattern, &ui.locale())).unwrap_or_default()
}

/// Por que os números não vieram.
enum Fault {
    /// Falta o token, ou ele não confere.
    Token,
    Other(String),
}

fn read(reply: Result<HttpResponse, impl std::fmt::Display>) -> Result<Value, Fault> {
    let reply = reply.map_err(|e| Fault::Other(e.to_string()))?;
    match reply.status {
        401 => Err(Fault::Token),
        _ if reply.ok() => serde_json::from_slice(&reply.body).map_err(|e| Fault::Other(e.to_string())),
        status => {
            let body: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
            Err(Fault::Other(format!("{status} {}", body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or_default()).trim().to_string()))
        }
    }
}

/// As rotas e os comandos com os limites das faixas de tempo, que só o `data.json` traz.
fn with_buckets(from: &Value, now: &Value) -> Value {
    serde_json::json!({ "routes": from["routes"], "statements": from["statements"], "time_buckets": now["time_buckets"] })
}
