//! O app no firewall do Windows ([`aylis_core::firewall`]), pela interface do próprio Windows
//! (`INetFwPolicy2`): ler não pede administrador; liberar pede só a elevação dessa interface (o
//! UAC do "Firewall do Windows"), sem abrir outro programa nem shell.

use aylis_core::firewall::{FirewallBlock, FirewallStatus};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND, VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::NetworkManagement::WindowsFirewall::{
    INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_ACTION_BLOCK, NET_FW_PROFILE_TYPE2, NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE,
    NET_FW_PROFILE2_PUBLIC, NET_FW_RULE_DIR_IN, NetFwPolicy2, NetFwRule,
};
use windows::Win32::System::Com::{
    BIND_OPTS, BIND_OPTS2, BIND_OPTS3, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoGetObject, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Ole::IEnumVARIANT;
use windows::Win32::System::Variant::{VARIANT, VT_UNKNOWN, VariantChangeType};
use windows::core::{BSTR, IUnknown, Interface, w};

const PROFILES: [NET_FW_PROFILE_TYPE2; 3] = [NET_FW_PROFILE2_DOMAIN, NET_FW_PROFILE2_PRIVATE, NET_FW_PROFILE2_PUBLIC];
/// Os três tipos de rede (uma regra de "todas" vem com todos os bits).
const ALL: i32 = NET_FW_PROFILE2_DOMAIN.0 | NET_FW_PROFILE2_PRIVATE.0 | NET_FW_PROFILE2_PUBLIC.0;

/// O COM só durante a chamada; numa thread que já o tinha, só conta mais um.
struct Com(bool);

impl Com {
    fn new() -> Com {
        // SAFETY: liga o COM nesta thread; o par `CoUninitialize` só roda quando ligou.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: o par do `CoInitializeEx` que deu certo nesta thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// O que uma regra de entrada ligada diz deste programa: libera ou bloqueia, e em que redes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    allow: bool,
    profiles: i32,
}

/// O firewall numa rede: ligado, bloqueando tudo o que entra, e o que faz com quem não tem regra.
#[derive(Clone, Copy, Debug)]
struct Network {
    profile: i32,
    enabled: bool,
    block_all: bool,
    default_allows: bool,
}

/// A situação do programa nas redes ligadas agora, dadas as regras dele.
fn judge(networks: &[Network], rules: &[Rule]) -> FirewallStatus {
    let public_network = networks.iter().any(|n| n.profile == NET_FW_PROFILE2_PUBLIC.0);
    let block = networks
        .iter()
        .filter(|n| n.enabled)
        .map(|n| {
            let mut here = rules.iter().filter(|r| r.profiles & n.profile != 0);
            if n.block_all {
                FirewallBlock::AllInbound
            } else if here.clone().any(|r| !r.allow) {
                FirewallBlock::Rule
            } else if here.any(|r| r.allow) || n.default_allows {
                FirewallBlock::None
            } else {
                FirewallBlock::NotAllowed
            }
        })
        .find(|b| *b != FirewallBlock::None)
        .unwrap_or_default();
    FirewallStatus { allowed: block == FirewallBlock::None, block, public_network }
}

fn exe_path() -> Result<String, String> {
    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
}

/// As regras de entrada deste programa (ligadas ou não).
fn rules_of(policy: &INetFwPolicy2, exe: &str) -> windows::core::Result<Vec<INetFwRule>> {
    let exe = exe.to_lowercase();
    let mut out = Vec::new();
    // SAFETY: as interfaces são do COM desta thread; cada item é uma VARIANT local que o crate
    // libera.
    unsafe {
        let list: IEnumVARIANT = policy.Rules()?._NewEnum()?.cast()?;
        loop {
            let mut item = [VARIANT::default()];
            let mut fetched = 0u32;
            if list.Next(&mut item, &mut fetched).is_err() || fetched == 0 {
                return Ok(out);
            }
            let mut unknown = VARIANT::default();
            if VariantChangeType(&mut unknown, &item[0], Default::default(), VT_UNKNOWN).is_err() {
                continue;
            }
            let Ok(rule) = IUnknown::try_from(&unknown).and_then(|u| u.cast::<INetFwRule>()) else { continue };
            if rule.ApplicationName().is_ok_and(|a| a.to_string().to_lowercase() == exe) && rule.Direction().ok() == Some(NET_FW_RULE_DIR_IN) {
                out.push(rule);
            }
        }
    }
}

fn read(policy: &INetFwPolicy2, exe: &str) -> windows::core::Result<FirewallStatus> {
    // SAFETY: só leitura, nas interfaces do COM desta thread.
    unsafe {
        let current = policy.CurrentProfileTypes()?;
        let mut networks = Vec::new();
        for p in PROFILES.into_iter().filter(|p| current & p.0 != 0) {
            networks.push(Network {
                profile: p.0,
                enabled: policy.get_FirewallEnabled(p)? != VARIANT_FALSE,
                block_all: policy.get_BlockAllInboundTraffic(p)? != VARIANT_FALSE,
                default_allows: policy.get_DefaultInboundAction(p)? == NET_FW_ACTION_ALLOW,
            });
        }
        let rules: Vec<Rule> = rules_of(policy, exe)?
            .iter()
            .filter(|r| r.Enabled().is_ok_and(|e| e != VARIANT_FALSE))
            .map(|r| Rule { allow: r.Action().ok() == Some(NET_FW_ACTION_ALLOW), profiles: r.Profiles().unwrap_or(0) })
            .collect();
        Ok(judge(&networks, &rules))
    }
}

/// O app no firewall agora; `None`: a leitura falhou.
pub(crate) fn status() -> Option<FirewallStatus> {
    let _com = Com::new();
    let exe = exe_path().ok()?;
    // SAFETY: cria a interface de leitura do firewall nesta thread.
    let policy: INetFwPolicy2 = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.ok()?;
    read(&policy, &exe).ok()
}

/// A mesma interface com o administrador (o UAC aparece aqui, na frente da janela `owner`).
fn elevated_policy(owner: isize) -> Result<INetFwPolicy2, String> {
    let options = BIND_OPTS3 {
        Base: BIND_OPTS2 {
            Base: BIND_OPTS { cbStruct: size_of::<BIND_OPTS3>() as u32, ..Default::default() },
            dwClassContext: CLSCTX_LOCAL_SERVER.0,
            ..Default::default()
        },
        hwnd: HWND(owner as *mut _),
    };
    // SAFETY: as opções têm o tamanho dito no `cbStruct` e vivem até o fim da chamada.
    unsafe { CoGetObject(w!("Elevation:Administrator!new:{E2B3C97F-6AE1-41AC-817A-F6F92166D7DD}"), Some((&raw const options).cast())) }.map_err(|e| {
        if e.code() == ERROR_CANCELLED.to_hresult() {
            aylis_core::messages::t("O administrador foi recusado.")
        } else {
            e.message()
        }
    })
}

/// Libera este programa: tira o bloqueio dele nas redes pedidas e cria a regra que libera, se
/// ainda não houver. `name`: o nome da regra no painel do Windows.
pub(crate) fn allow(public: bool, name: &str, owner: isize) -> Result<FirewallStatus, String> {
    let _com = Com::new();
    let exe = exe_path()?;
    let policy = elevated_policy(owner)?;
    let wanted = if public { ALL } else { ALL & !NET_FW_PROFILE2_PUBLIC.0 };
    change(&policy, &exe, name, wanted).map_err(|e| e.message())?;
    read(&policy, &exe).map_err(|e| e.message())
}

/// Libera ou tira o programa `exe`, com a regra `name`, em todas as redes, no processo já elevado.
pub(crate) fn set_program(exe: &str, name: &str, allowed: bool) -> Result<(), String> {
    let _com = Com::new();
    // SAFETY: cria a interface do firewall nesta thread.
    let policy: INetFwPolicy2 = unsafe { CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.message())?;
    if allowed { change(&policy, exe, name, ALL) } else { remove(&policy, exe, name) }.map_err(|e| e.message())
}

/// Tira as regras `name` do programa `exe`; as outras dele, e as de outro programa com o mesmo nome,
/// ficam.
fn remove(policy: &INetFwPolicy2, exe: &str, name: &str) -> windows::core::Result<()> {
    // SAFETY: as interfaces são do COM desta thread.
    unsafe {
        let list = policy.Rules()?;
        for (index, rule) in rules_of(policy, exe)?.into_iter().enumerate() {
            if rule.Name()? == name {
                remove_rule(&list, &rule, index)?;
            }
        }
    }
    Ok(())
}

/// O `Remove` tira pelo nome, que outro programa pode ter igual: a regra ganha antes um nome só dela.
fn remove_rule(list: &INetFwRules, rule: &INetFwRule, index: usize) -> windows::core::Result<()> {
    let unique = BSTR::from(format!("aylis-remove-{}-{index}", std::process::id()));
    // SAFETY: as interfaces são do COM desta thread, e o texto vive durante as chamadas.
    unsafe {
        rule.SetName(&unique)?;
        list.Remove(&unique)
    }
}

fn change(policy: &INetFwPolicy2, exe: &str, name: &str, wanted: i32) -> windows::core::Result<()> {
    // SAFETY: as interfaces são do COM desta thread, e os textos vivem durante cada chamada.
    unsafe {
        let list = policy.Rules()?;
        let mut allowed = 0;
        for (index, rule) in rules_of(policy, exe)?.into_iter().enumerate() {
            let profiles = rule.Profiles()? & ALL;
            if rule.Action()? == NET_FW_ACTION_BLOCK {
                let left = profiles & !wanted;
                if left == profiles {
                    continue;
                }
                if left != 0 {
                    // O bloqueio continua nas redes que o app não pediu (a pública).
                    rule.SetProfiles(left)?;
                    continue;
                }
                remove_rule(&list, &rule, index)?;
            } else if rule.Enabled()? != VARIANT_FALSE {
                allowed |= profiles;
            }
        }
        if allowed & wanted == wanted {
            return Ok(());
        }
        let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
        rule.SetName(&BSTR::from(name))?;
        rule.SetApplicationName(&BSTR::from(exe))?;
        rule.SetDirection(NET_FW_RULE_DIR_IN)?;
        rule.SetAction(NET_FW_ACTION_ALLOW)?;
        rule.SetProfiles(wanted)?;
        rule.SetEnabled(VARIANT_TRUE)?;
        list.Add(&rule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRIVATE: Network = Network { profile: NET_FW_PROFILE2_PRIVATE.0, enabled: true, block_all: false, default_allows: false };

    /// O bloqueio vale mais que a liberação, só conta na rede ligada, e o firewall desligado não
    /// barra ninguém.
    #[test]
    fn the_rules_of_the_current_network_decide() {
        let block = |networks: &[Network], rules: &[Rule]| judge(networks, rules).block;
        let allow = Rule { allow: true, profiles: PRIVATE.profile };
        let deny = Rule { allow: false, profiles: i32::MAX };
        assert_eq!(block(&[PRIVATE], &[]), FirewallBlock::NotAllowed);
        assert_eq!(block(&[PRIVATE], &[allow]), FirewallBlock::None);
        assert_eq!(block(&[PRIVATE], &[allow, deny]), FirewallBlock::Rule);
        assert_eq!(block(&[Network { enabled: false, ..PRIVATE }], &[deny]), FirewallBlock::None);
        assert_eq!(block(&[Network { block_all: true, ..PRIVATE }], &[allow]), FirewallBlock::AllInbound);
        assert_eq!(block(&[Network { default_allows: true, ..PRIVATE }], &[]), FirewallBlock::None);
        let public = Network { profile: NET_FW_PROFILE2_PUBLIC.0, ..PRIVATE };
        assert_eq!(judge(&[PRIVATE, public], &[allow]), FirewallStatus { allowed: false, block: FirewallBlock::NotAllowed, public_network: true });
        assert!(judge(&[], &[]).allowed, "sem rede, nada barra");
    }

    /// A leitura de verdade não pede administrador e responde.
    #[test]
    fn the_real_firewall_is_read_without_elevation() {
        assert!(status().is_some());
    }
}
