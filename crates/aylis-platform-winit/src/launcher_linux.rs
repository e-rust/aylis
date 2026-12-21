//! O `Taskbar` no Linux: o número e o progresso no ícone do app no dock, pelo sinal
//! `com.canonical.Unity.LauncherEntry.Update` (o Ubuntu Dock, o Dash to Dock, o Plank e o
//! gerenciador de tarefas do KDE leem). O app tem um ícone só: vale o primeiro `Taskbar` com
//! algo a mostrar. O ícone é achado pelo `.desktop` com o nome do `app_id` do app. Sem barramento
//! (ou sem quem leia o sinal), nada aparece e nada falha. Os botões da miniatura e as tarefas do
//! clique direito são do Windows.

use aylis_core::{TaskbarProgress, TaskbarSpec, Ui};

/// O que o ícone mostra: o número (o `badge` que é número) e o progresso (0 a 1).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Entry {
    pub count: Option<i64>,
    pub progress: Option<f64>,
    pub urgent: bool,
}

/// O que o `Taskbar` pede, no formato do sinal.
pub(crate) fn entry_of(spec: &TaskbarSpec) -> Entry {
    let count = spec.badge.trim().parse::<i64>().ok().filter(|n| *n > 0);
    let progress = match spec.progress {
        TaskbarProgress::Normal | TaskbarProgress::Paused | TaskbarProgress::Error => Some(f64::from(spec.value.clamp(0.0, 100.0)) / 100.0),
        TaskbarProgress::None | TaskbarProgress::Indeterminate => None,
    };
    Entry { count, progress, urgent: spec.progress == TaskbarProgress::Error }
}

#[derive(Default)]
pub(crate) struct Launcher {
    last: Entry,
    conn: Option<zbus::blocking::Connection>,
}

impl Launcher {
    /// Manda o que mudou (barato: só compara quando nada mudou).
    pub(crate) fn sync(&mut self, ui: &Ui, app_id: &str) {
        let wanted = ui.taskbars().into_iter().map(|(_, _, spec)| entry_of(&spec)).find(|e| *e != Entry::default()).unwrap_or_default();
        if wanted == self.last {
            return;
        }
        let Some(id) = crate::keyboard_capture::linux_app_id(app_id) else { return };
        if self.conn.is_none() {
            self.conn = zbus::blocking::Connection::session().ok();
        }
        let Some(conn) = &self.conn else { return };
        use zbus::zvariant::Value;
        let mut props: std::collections::HashMap<&str, Value> = std::collections::HashMap::new();
        props.insert("count", Value::from(wanted.count.unwrap_or(0)));
        props.insert("count-visible", Value::from(wanted.count.is_some()));
        props.insert("progress", Value::from(wanted.progress.unwrap_or(0.0)));
        props.insert("progress-visible", Value::from(wanted.progress.is_some()));
        props.insert("urgent", Value::from(wanted.urgent));
        let uri = format!("application://{id}.desktop");
        let path = format!("/com/canonical/unity/launcherentry/{}", std::process::id());
        let _ = conn.emit_signal(None::<&str>, path.as_str(), "com.canonical.Unity.LauncherEntry", "Update", &(uri.as_str(), props));
        self.last = wanted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_number_and_the_progress_become_the_signal() {
        let spec = TaskbarSpec { badge: "3".into(), progress: TaskbarProgress::Normal, value: 40.0, ..Default::default() };
        assert_eq!(entry_of(&spec), Entry { count: Some(3), progress: Some(0.4), urgent: false });
        // O ponto (não é número) não vira contagem; o indeterminado não tem valor.
        let spec = TaskbarSpec { badge: "•".into(), progress: TaskbarProgress::Indeterminate, ..Default::default() };
        assert_eq!(entry_of(&spec), Entry::default());
        let spec = TaskbarSpec { progress: TaskbarProgress::Error, value: 150.0, ..Default::default() };
        assert_eq!(entry_of(&spec), Entry { count: None, progress: Some(1.0), urgent: true });
    }
}
