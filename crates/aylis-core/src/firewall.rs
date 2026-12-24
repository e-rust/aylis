//! O app no firewall do sistema: se ele recebe conexões na rede atual ([`Ui::firewall_status`]) e
//! a liberação, com a confirmação de administrador ([`Ui::firewall_allow`]). Só o Windows
//! responde; nos outros a situação é desconhecida.

use crate::prop::{PropEnum, PropKind, RecordInfo};
use crate::ui::Ui;

/// Por que o app não recebe conexões.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FirewallBlock {
    /// Nada barra.
    #[default]
    None,
    /// O sistema não diz (fora do Windows, ou a leitura falhou).
    Unknown,
    /// Uma regra bloqueia este programa (o aviso do Windows foi recusado, por exemplo).
    Rule,
    /// Nenhuma regra libera este programa.
    NotAllowed,
    /// O firewall bloqueia todas as conexões de entrada; liberar o programa não resolve.
    AllInbound,
}

impl PropEnum for FirewallBlock {
    const NAMES: &'static [&'static str] = &["none", "unknown", "rule", "not_allowed", "all_inbound"];
    fn from_index(index: usize) -> Option<Self> {
        [Self::None, Self::Unknown, Self::Rule, Self::NotAllowed, Self::AllInbound].get(index).copied()
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// O app no firewall, na rede atual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirewallStatus {
    /// Recebe conexões (também quando o sistema não diz: melhor não acusar um bloqueio).
    pub allowed: bool,
    pub block: FirewallBlock,
    /// Uma das redes ligadas agora está marcada como pública.
    pub public_network: bool,
}

impl FirewallStatus {
    /// Quando o sistema não diz.
    pub const UNKNOWN: FirewallStatus = FirewallStatus { allowed: true, block: FirewallBlock::Unknown, public_network: false };

    /// Em JSON, como o `invoke` e o evento levam.
    pub fn to_json(&self) -> String {
        format!("{{\"allowed\":{},\"block\":\"{}\",\"public_network\":{}}}", self.allowed, self.block.name(), self.public_network)
    }
}

/// O registro do [`FirewallStatus`] no acesso tipado.
pub const FIREWALL_STATUS_RECORD: RecordInfo = RecordInfo {
    name: "FirewallStatus",
    fields: &[("allowed", PropKind::Bool), ("block", PropKind::Enum(FirewallBlock::NAMES)), ("public_network", PropKind::Bool)],
};

impl Ui {
    /// O app recebe conexões de outros aparelhos na rede atual? Não pede administrador. Fora do
    /// Windows, [`FirewallStatus::UNKNOWN`].
    pub fn firewall_status(&self) -> FirewallStatus {
        self.services().desktop.as_ref().and_then(|d| d.firewall_status()).unwrap_or(FirewallStatus::UNKNOWN)
    }

    /// Libera este programa no firewall para receber conexões, com a confirmação de administrador
    /// (o UAC): tira só as regras de bloqueio deste programa e cria a que libera. Vale nas redes
    /// privadas e de domínio e, com `public`, também nas públicas (o café, o aeroporto: só se o
    /// app precisar mesmo). `done` roda na tela com a situação nova, ou com o erro quando o
    /// usuário recusou.
    pub fn firewall_allow(&mut self, public: bool, done: impl FnOnce(&mut Ui, Result<FirewallStatus, String>) + Send + 'static) {
        let poster = self.poster();
        let reply: Box<dyn FnOnce(Result<FirewallStatus, String>) + Send> = Box::new(move |result| {
            poster.post(move |ui| done(ui, result));
        });
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.firewall_allow(public, reply),
            None => reply(Err(crate::messages::t("Liberar o app no firewall só existe no Windows."))),
        }
    }

    /// Abre `program` como administrador, espera ele acabar e entrega o código de saída a `done`,
    /// na tela (que continua respondendo). `hidden`: sem janela (o `netsh`, o `reg`). Recusado
    /// pelo usuário, o erro. No Windows, o UAC; no Linux, o `pkexec`.
    pub fn run_elevated_wait(&mut self, program: &str, args: &[String], hidden: bool, done: impl FnOnce(&mut Ui, Result<i32, String>) + Send + 'static) {
        let poster = self.poster();
        let reply: Box<dyn FnOnce(Result<i32, String>) + Send> = Box::new(move |result| {
            poster.post(move |ui| done(ui, result));
        });
        match self.services_mut().desktop.as_mut() {
            Some(d) => d.run_elevated_wait(program, args, hidden, reply),
            None => reply(Err(crate::messages::t("Abrir como administrador não existe nesta plataforma."))),
        }
    }
}
