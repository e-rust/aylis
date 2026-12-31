//! Os monitores e as placas de vídeo de cada janela: a lista, em que monitor cada form está, a troca de placa e o lugar da janela.

use super::*;

impl App {
    /// A área útil de um monitor (sem a barra de tarefas), em pixels físicos.
    pub(crate) fn work_rect(&self, handle: &winit::monitor::MonitorHandle) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
        match monitors::index_of(self.ui.monitors(), handle).map(|i| self.ui.monitors()[i].work_area()) {
            Some((x, y, w, h)) if w > 0 && h > 0 => (PhysicalPosition::new(x, y), PhysicalSize::new(w, h)),
            _ => (handle.position(), monitors::size(handle)),
        }
    }

    /// Os monitores mudaram? Pergunta ao sistema no máximo a cada 2 s (no Windows, sem o driver, e a
    /// leitura completa numa thread: [`monitors::MonitorReader`]) e diz a cada form em que monitor está a janela dele. O aviso do
    /// sistema ([`monitors_changed_by_system`]) confere na hora, passando pela trava; a
    /// conferência barrada pela trava fica para o fim dela ([`MonitorCheck`]).
    pub(crate) fn refresh_monitors(&mut self, event_loop: &ActiveEventLoop, force: bool) {
        #[cfg(windows)]
        let first = force;
        let notice = take_system_change();
        let force = notice || force;
        #[cfg(windows)]
        if let Some((list, took, again)) = self.monitor_reader.finished() {
            if !list.is_empty() {
                self.apply_monitors(list, took);
            }
            if again {
                self.read_monitors(monitors::handles(event_loop));
            }
        }
        if !self.monitor_check.begin(Instant::now(), force) {
            // No Wayland o monitor da janela só se sabe pelo `wl_surface.enter`, que o compositor
            // manda depois do primeiro quadro: ao criar a janela, o `current_monitor` ainda é
            // `None`. Enquanto alguma não tem monitor, confere a cada volta (barato: o winit
            // guarda as saídas da superfície), em vez de esperar a varredura de 2 s.
            if self.windows.iter().any(|w| !w.is_extra() && self.ui.form_monitor(w.form).is_none()) {
                self.sync_form_monitors();
            }
            return;
        }
        let handles = monitors::handles(event_loop);
        // Só a primeira leitura espera: a janela pode abrir num monitor pedido.
        #[cfg(windows)]
        {
            let seen = monitors::glance(&handles);
            if !first && !self.ui.monitors().is_empty() {
                if self.monitor_reader.changed(&seen, notice) {
                    self.read_monitors(handles);
                }
                self.sync_form_monitors();
                return;
            }
            self.monitor_reader.note(seen);
        }
        let start = Instant::now();
        let list = monitors::list(handles);
        self.apply_monitors(list, start.elapsed());
    }

    /// Lê os monitores em segundo plano; a volta do laço que ela acorda aplica.
    #[cfg(windows)]
    fn read_monitors(&mut self, handles: monitors::Handles) {
        let poster = self.ui.poster();
        let wake = move || {
            poster.post(|_| {});
        };
        self.monitor_reader.start(monitors::glance(&handles), move || monitors::list(handles), wake);
    }

    /// A lista lida: mudou, então vale e avisa. A leitura demorada (ou todas, com
    /// `AYLIS_MONITOR_TRACE=1`) sai no erro padrão, com o que mudou.
    fn apply_monitors(&mut self, mut list: Vec<aylis_core::monitors::Monitor>, took: Duration) {
        let known = self.ui.monitors();
        for (new, old) in list.iter_mut().filter_map(|new| known.iter().find(|m| m.device == new.device).map(|old| (new, old))) {
            new.keep_modes(old);
        }
        if took >= Duration::from_millis(500) || std::env::var_os("AYLIS_MONITOR_TRACE").is_some() {
            let changes: Vec<String> = list
                .iter()
                .map(|m| match known.iter().find(|k| k.device == m.device) {
                    Some(old) => format!("{}: {:?}", m.device, m.changes(old)),
                    None => format!("{}: novo", m.device),
                })
                .collect();
            aylis_core::stderr_line!("aylis: leitura de {} monitores em {} ms ({})", list.len(), took.as_millis(), changes.join("; "));
        }
        if list != known {
            self.ui.set_monitors(list);
            self.monitors_changed();
        }
        self.sync_form_monitors();
    }

    /// Quando o laço tem de acordar para conferir os monitores (`None`: nada pendente).
    pub(crate) fn monitor_wake(&self) -> Option<Instant> {
        self.monitor_check.wake()
    }

    /// Em que monitor está a janela de cada form.
    pub(crate) fn sync_form_monitors(&mut self) {
        let found: Vec<(ComponentId, Option<usize>)> = self
            .windows
            .iter()
            .filter(|w| !w.is_extra())
            .map(|w| (w.form, w.window.current_monitor().and_then(|m| monitors::index_of(self.ui.monitors(), &m))))
            .collect();
        for (form, index) in found {
            self.note_form_monitor(form, index);
        }
    }

    /// A janela do form está no monitor `index`. Se ela mudou para outro que não é o `monitor` do
    /// form (o usuário a arrastou, o app a pôs lá), o `monitor` trocado antes não vale mais: a
    /// próxima tela cheia fica onde a janela está, e não no monitor pedido lá atrás.
    pub(crate) fn note_form_monitor(&mut self, form: ComponentId, index: Option<usize>) {
        let before = self.ui.form_monitor(form);
        let asked = crate::window_commands::monitor_index(&self.ui, form);
        if request_expired(before, index, asked) {
            if let Some(w) = self.window_of(form) {
                w.monitor_asked.set(asked);
            }
        }
        self.ui.set_form_monitor(form, index);
    }

    /// O modo de apresentar do form: a propriedade `present` dele ou, vazia, o do projeto.
    #[cfg_attr(web, allow(dead_code))]
    pub(crate) fn present_mode(&self, form: ComponentId) -> aylis_core::gpu::PresentMode {
        if self.see_through(form) {
            return aylis_core::gpu::PresentMode::Transparent;
        }
        match self.ui.get_prop(form, "present") {
            Ok(PropValue::String(text) | PropValue::Enum(text)) => aylis_core::gpu::present_for(&text),
            _ => aylis_core::gpu::present(),
        }
    }

    /// A profundidade da saída do form (a propriedade `color_output`; sem ela, a de 8 bits).
    #[cfg_attr(web, allow(dead_code))]
    pub(crate) fn color_output(&self, form: ComponentId) -> aylis_core::gpu::ColorOutput {
        use aylis_core::PropEnum;
        match self.ui.get_prop(form, "color_output") {
            Ok(PropValue::String(text) | PropValue::Enum(text)) => aylis_core::gpu::ColorOutput::from_name(&text).unwrap_or_default(),
            _ => aylis_core::gpu::ColorOutput::Standard,
        }
    }

    /// A regra de placa de vídeo do form: a propriedade `gpu` dele ou, vazia, a do projeto.
    #[cfg_attr(web, allow(dead_code))]
    pub(crate) fn gpu_choice(&self, form: ComponentId) -> aylis_core::gpu::GpuChoice {
        match self.ui.get_prop(form, "gpu") {
            Ok(PropValue::String(text)) => aylis_core::gpu::choice_for(&text),
            _ => aylis_core::gpu::choice(),
        }
    }

    /// Com a placa que segue o monitor (Direct2D): se a janela `index` passou para um monitor
    /// de outra placa, o alvo é recriado nela e o form recebe o `on_gpu_change`. Sem a cópia de
    /// cada quadro entre as placas, a janela não trava no monitor da outra.
    ///
    /// No OpenGL quem avisa a troca é o compositor do Wayland (`App::follow_feedback`).
    ///
    /// Arrastando a janela (o laço de mover do Windows), espera soltar: o `WM_EXITSIZEMOVE`
    /// confere de novo (`win32::take_gpu_checks`), e a janela não troca de placa no meio do
    /// arraste nem várias vezes sobre a divisa. `force`: os monitores mudaram (confere mesmo
    /// no monitor de antes).
    pub(crate) fn follow_monitor(&mut self, index: usize, force: bool) {
        #[cfg(native_d2d)]
        {
            let Some(w) = self.windows.get_mut(index) else { return };
            if !force && win32::in_size_move(w.form) {
                return;
            }
            let changed = match &mut w.backend {
                Backend::D2d(d2d) => d2d.follow_monitor(&self.renderer.d2d, force),
                #[allow(unreachable_patterns)]
                _ => return,
            };
            self.after_gpu_change(index, changed);
        }
        #[cfg(not(native_d2d))]
        let _ = (index, force);
    }

    /// Linux (Wayland), `gpu = monitor`: o compositor diz a placa preferida de cada janela
    /// (o feedback do `linux-dmabuf`); a que mudou de placa troca. Barato quando nada mudou.
    #[cfg(all(native_gpu, target_os = "linux"))]
    pub(crate) fn follow_feedback(&mut self) {
        for index in 0..self.windows.len() {
            let w = &mut self.windows[index];
            let Backend::Gpu(gl) = &mut w.backend else { continue };
            let changed = gl.follow_monitor(&w.window);
            if !matches!(changed, Ok(false)) {
                self.after_gpu_change(index, changed);
            }
        }
    }

    /// A propriedade `gpu` (ou a `present`) do form mudou com o app rodando.
    pub(crate) fn update_gpu(&mut self, form: ComponentId) {
        #[cfg(native_d2d)]
        {
            let present = self.present_mode(form);
            let color = self.color_output(form);
            for index in 0..self.windows.len() {
                if self.windows[index].form != form {
                    continue;
                }
                let changed = match &mut self.windows[index].backend {
                    Backend::D2d(d2d) => d2d.set_present(&self.renderer.d2d, present),
                    #[allow(unreachable_patterns)]
                    _ => continue,
                };
                self.after_gpu_change(index, changed);
                // A profundidade (`color_output`): recria o alvo com a swap chain de 10 bits
                // ou a de 8. No OpenGL (macOS) vale ao abrir a janela.
                let changed = match &mut self.windows[index].backend {
                    Backend::D2d(d2d) => d2d.set_color_output(&self.renderer.d2d, color),
                    #[allow(unreachable_patterns)]
                    _ => continue,
                };
                self.after_gpu_change(index, changed);
            }
        }
        #[cfg(any(native_d2d, native_gpu))]
        {
            let choice = self.gpu_choice(form);
            let Some(index) = self.windows.iter().position(|w| w.form == form) else { return };
            let w = &mut self.windows[index];
            let changed = match &mut w.backend {
                #[cfg(native_d2d)]
                Backend::D2d(d2d) => d2d.set_choice(&self.renderer.d2d, choice),
                #[cfg(native_gpu)]
                Backend::Gpu(gl) => gl.set_choice(&w.window, choice),
                #[allow(unreachable_patterns)]
                _ => return,
            };
            self.after_gpu_change(index, changed);
        }
        #[cfg(not(any(native_d2d, native_gpu)))]
        let _ = form;
    }

    /// Depois de conferir a placa da janela `index`: trocou, então o quadro sai inteiro na
    /// placa nova e o form fica sabendo.
    #[cfg(any(native_d2d, native_gpu))]
    pub(crate) fn after_gpu_change(&mut self, index: usize, changed: Result<bool, Error>) {
        match changed {
            Ok(true) => {
                let w = &self.windows[index];
                let (form, adapter) = (w.form, match &w.backend {
                    #[cfg(native_d2d)]
                    Backend::D2d(d2d) => d2d.adapter(),
                    #[cfg(native_gpu)]
                    Backend::Gpu(gl) => gl.adapter(),
                    #[allow(unreachable_patterns)]
                    _ => None,
                });
                w.window.request_redraw();
                // Os pedaços extras de um form em vários monitores podem estar em outra placa:
                // o form fica com a da janela principal.
                if w.is_extra() {
                    return;
                }
                if let Some(gpu) = &adapter {
                    self.ui.set_platform_info("gpu", gpu);
                }
                self.ui.set_form_gpu(form, adapter);
            }
            Ok(false) => {}
            Err(e) => aylis_core::stderr_line!("aylis: não deu para trocar de placa ({e}); a janela fica na de antes"),
        }
    }

    /// Ajusta o form ao tamanho da janela, em unidades lógicas.
    /// Guarda onde a janela está ([`aylis_core::WindowPlacement`]); maximizada ou em tela
    /// cheia, só marca (a posição e o tamanho de antes ficam, para voltar a eles). Antes, a tela
    /// cheia gravava o retângulo dela como o lugar normal, e o `remember_placement` reabria a
    /// janela comum do tamanho do monitor (testado em 20/11).
    pub(crate) fn store_placement(&mut self, index: usize) {
        let Some(w) = self.windows.get(index) else { return };
        // Num form em vários monitores, o lugar é o dos pedaços (`span.rs`), não o da janela.
        if SINGLE_SURFACE || w.span.is_some() || w.window.is_minimized() == Some(true) {
            return;
        }
        let form = w.form;
        let mut p = self.ui.window_placement(form).unwrap_or_default();
        let full = w.window.fullscreen().is_some();
        p.maximized = w.window.is_maximized() || (full && w.maximized_before_full.get());
        // Só a tela cheia do `window_state` do form fica guardada: a pedida por código
        // (`WindowCommand::SetFullscreen`, um visualizador) reabria a janela comum em tela
        // cheia, sem moldura e sem o Maximizar (12/12).
        p.full_screen = full && self.enum_prop(form, "window_state") == "full_screen";
        if full {
            // A posição de antes fica (se ainda não há, o canto do monitor: reabre nele).
            let monitor = w.window.current_monitor();
            let at = monitor.as_ref().map(|m| m.position());
            if let Some(at) = at.filter(|_| p.width == 0 || !monitor.as_ref().is_some_and(|m| contains(m, p.x, p.y))) {
                (p.x, p.y) = (at.x, at.y);
            }
        } else if !p.maximized {
            if let Ok(at) = w.window.outer_position() {
                (p.x, p.y) = (at.x, at.y);
            }
            let size = w.window.inner_size();
            // Abaixo do mínimo do form (um pedido de fora que passou), o tamanho guardado fica o de
            // antes: a janela nunca reabre menor que o mínimo.
            let [min_w, min_h, _, _] = self.size_limits(form);
            let scale = if self.ui.physical_pixels(form) { 1.0 } else { w.window.scale_factor() };
            let small = (size.width as f64) + 0.5 < min_w * scale || (size.height as f64) + 0.5 < min_h * scale;
            if size.width > 0 && size.height > 0 && !small {
                (p.width, p.height) = (size.width, size.height);
            }
        }
        self.ui.set_window_placement(form, p);
        self.recorded_placements.insert(form, p);
        // O monitor dela agora e, com `remember_placement`, a posição para reabrir igual.
        let monitor = w.window.current_monitor();
        self.note_form_monitor(form, monitor.as_ref().and_then(|m| monitors::index_of(self.ui.monitors(), m)));
        #[cfg(not(any(web, mobile)))]
        if let Some(m) = monitor.filter(|_| matches!(self.ui.get_prop(form, "remember_placement"), Ok(PropValue::Bool(true)))) {
            let name = self.ui.name(form).unwrap_or_default().to_string();
            // A identidade do aparelho, quando o sistema dá (sobrevive à troca de porta); senão, o
            // nome do sistema.
            let known = monitors::index_of(self.ui.monitors(), &m).map(|i| self.ui.monitors()[i].device_path.clone()).filter(|p| !p.is_empty());
            let monitor = known.unwrap_or_else(|| monitors::device(&m));
            self.placements.set(&name, aylis_core::monitors::SavedPlacement { monitor, placement: p });
        }
    }

    /// A escala do sistema na janela `index` (pixels por ponto, sem o zoom): a do monitor ou,
    /// num form em pixels físicos (`physical_pixels`), 1.
    pub(crate) fn system_scale(&self, index: usize) -> f64 {
        let w = &self.windows[index];
        if self.ui.physical_pixels(w.form) { 1.0 } else { draw_scale(&w.window) }
    }

    pub(crate) fn sync_form_size(&mut self, index: usize) {
        let Some(w) = self.windows.get(index) else { return };
        #[cfg(native_gpu)]
        #[allow(irrefutable_let_patterns)] // quando só a feature `gpu` está ligada
        if let Backend::Gpu(gpu) = &w.backend {
            gpu.resize(&w.window);
        }
        let form = w.form;
        // Num form em vários monitores, o tamanho é o do form inteiro (todos os pedaços).
        let logical = match self.span_size(form).filter(|_| w.span.is_some()) {
            Some((width, height)) => LogicalSize::new(width, height),
            None => surface_size(&w.window).to_logical::<f64>(self.system_scale(index) * self.ui.form_zoom(form) as f64),
        };
        if let Some(cb) = self.ui.control_mut(form) {
            cb.set_size(logical.width as f32, logical.height as f32);
        }
        self.update_safe_area(index);
    }
}

/// O sistema avisou que os monitores mudaram: a próxima volta do laço confere, passando pela
/// trava de 2 s. Quem chama acorda o laço (o `WM_DISPLAYCHANGE` do Windows já acorda; o
/// `NSApplicationDidChangeScreenParametersNotification` do macOS, pelo `mac_system`, acorda
/// pela fila dos avisos). Atômico: o aviso pode vir de outra thread. No Linux, o winit já
/// acorda o laço com a mudança das saídas.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub(crate) fn monitors_changed_by_system() {
    SYSTEM_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// O aviso de [`monitors_changed_by_system`], consumido.
fn take_system_change() -> bool {
    SYSTEM_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

static SYSTEM_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A trava de 2 s da conferência dos monitores e o despertar que ela deixa. Antes, a conferência
/// barrada pela trava se perdia: com o app parado, a troca de monitor só aparecia no próximo
/// evento qualquer. Agora a barrada marca um despertar único no fim da trava; feita a
/// conferência, sem outra barrada, nada fica agendado.
#[derive(Default)]
pub(crate) struct MonitorCheck {
    /// Quando conferiu pela última vez.
    last: Option<Instant>,
    /// O fim da trava, quando uma conferência foi barrada por ela.
    wake: Option<Instant>,
}

impl MonitorCheck {
    /// O intervalo mínimo entre duas conferências (a lista de monitores custa ao sistema).
    pub(crate) const GAP: Duration = Duration::from_secs(2);

    /// Pode conferir agora (`force`: o sistema avisou)? Barrada pela trava, marca o despertar no
    /// fim dela.
    pub(crate) fn begin(&mut self, now: Instant, force: bool) -> bool {
        match self.last {
            Some(last) if !force && now < last + Self::GAP => {
                self.wake = Some(last + Self::GAP);
                false
            }
            _ => {
                self.last = Some(now);
                self.wake = None;
                true
            }
        }
    }

    /// Quando o laço tem de acordar para conferir (`None`: nada pendente).
    pub(crate) fn wake(&self) -> Option<Instant> {
        self.wake
    }

}

/// A janela que foi do monitor `before` para o `now` deixa para trás o pedido do `monitor` do form
/// (`asked`)? Só ao mudar para outro que não o pedido (a ida para ele é o pedido sendo atendido).
fn request_expired(before: Option<usize>, now: Option<usize>, asked: Option<usize>) -> bool {
    before.is_some() && now.is_some() && now != before && now != asked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `monitor` trocado pelo app vale até a janela ser levada a outro monitor.
    #[test]
    fn moving_the_window_away_drops_the_asked_monitor() {
        use super::request_expired;
        assert!(!request_expired(Some(0), Some(1), Some(1)), "a ida ao monitor pedido");
        assert!(!request_expired(Some(1), Some(1), Some(1)), "parada nele");
        assert!(request_expired(Some(1), Some(0), Some(1)), "o usuário a levou para o outro");
        assert!(!request_expired(None, Some(0), Some(1)), "a janela acabou de abrir");
        assert!(!request_expired(Some(0), None, Some(1)), "o sistema ainda não disse o monitor");
    }

    #[test]
    fn a_check_barred_by_the_lock_schedules_one_wake_at_its_end() {
        let mut check = MonitorCheck::default();
        let start = Instant::now();
        assert!(check.begin(start, false), "a primeira conferência passa");
        assert_eq!(check.wake(), None, "sem barrada, nada agendado");
        let soon = start + Duration::from_millis(300);
        assert!(!check.begin(soon, false), "dentro da trava, barrada");
        assert_eq!(check.wake(), Some(start + MonitorCheck::GAP), "o despertar no fim da trava");
        // Outra barrada antes do fim não empurra o despertar.
        assert!(!check.begin(start + Duration::from_millis(900), false));
        assert_eq!(check.wake(), Some(start + MonitorCheck::GAP));
    }

    #[test]
    fn the_wake_delivers_the_check_and_leaves_nothing_scheduled() {
        let mut check = MonitorCheck::default();
        let start = Instant::now();
        check.begin(start, false);
        check.begin(start + Duration::from_millis(500), false);
        let due = check.wake().expect("despertar agendado");
        assert!(check.begin(due, false), "no despertar, a conferência passa");
        assert_eq!(check.wake(), None, "depois dela, nada fica agendado (não vira periódico)");
    }

    #[test]
    fn the_system_notice_checks_inside_the_lock_and_clears_the_wake() {
        let mut check = MonitorCheck::default();
        let start = Instant::now();
        check.begin(start, false);
        check.begin(start + Duration::from_millis(200), false);
        assert!(check.begin(start + Duration::from_millis(400), true), "o aviso do sistema passa pela trava");
        assert_eq!(check.wake(), None);
    }

    #[test]
    fn the_system_notice_flag_is_consumed_once() {
        monitors_changed_by_system();
        assert!(take_system_change());
        assert!(!take_system_change());
    }
}
