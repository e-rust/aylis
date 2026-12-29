//! Projeto → Opções do projeto → Android: o que vai no manifesto (versão, SDK, tela, permissões,
//! recursos e links que abrem o app) e o manifesto final como sai no publicar. As permissões
//! que os componentes pedem aparecem com o motivo e não saem; as que a Play Store restringe
//! têm aviso. O XML a mais fica em `android/manifest-extra.xml` (mesclado e conferido).

use aylis_controls::{CheckBox, DlgKind, message_dlg};
use aylis_core::{Align, ComponentId, ModalResult, PropValue, Ui};
use aylis_project::AndroidOptions;
use aylis_tools::env::ANDROID_ALL_ABIS;
use aylis_tools::publish::{ANDROID_MANIFEST_EXTRA, ANDROID_RESTRICTED, android_manifest_preview, android_required_permissions};

use crate::app::{Ids, refresh};
use crate::dialogs::{self, edit, field, text_of};
use crate::state::Shared;
use crate::widgets::{label, muted};

const ARMV7: &str = "armeabi-v7a";

fn check(ui: &mut Ui, parent: ComponentId, text: &str, on: bool) -> ComponentId {
    let c = ui.add(CheckBox::new(text), parent);
    ui.control_mut(c).unwrap().set_align(Align::Client);
    let _ = ui.set_prop(c, "checked", on);
    c
}

fn checked(ui: &Ui, id: ComponentId) -> bool {
    matches!(ui.get_prop(id, "checked"), Ok(PropValue::Bool(true)))
}

fn number(text: &str) -> Result<u32, String> {
    let t = text.trim();
    if t.is_empty() { Ok(0) } else { t.parse().map_err(|_| format!("'{t}' não é um número")) }
}

/// A lista separada por `;` (sem vazios).
fn list(text: &str) -> Vec<String> {
    text.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

pub fn open(ui: &mut Ui, state: &Shared, ids: &Ids) {
    let Some(project) = state.borrow().project.clone() else { return };
    let a = project.publish.android.clone();
    let d = dialogs::new_dialog(ui, "Android", 680.0, 844.0);
    let line = field(ui, d.body, "Identificador");
    let id = label(ui, line, &format!("{}   (Projeto → Opções)", project.identifier()), Align::Client, 0.0);
    muted(ui, id);
    let line = field(ui, d.body, "versionCode");
    let version_code = edit(ui, line, &if a.version_code == 0 { String::new() } else { a.version_code.to_string() });
    let _ = ui.set_prop(version_code, "placeholder", format!("automático ({})", project.version()));
    let line = field(ui, d.body, "minSdk / targetSdk");
    let min_sdk = edit(ui, line, &if a.min_sdk == 0 { String::new() } else { a.min_sdk.to_string() });
    let _ = ui.set_prop(min_sdk, "placeholder", "26");
    let target_sdk = edit(ui, line, &if a.target_sdk == 0 { String::new() } else { a.target_sdk.to_string() });
    let _ = ui.set_prop(target_sdk, "placeholder", aylis_tools::publish::ANDROID_TARGET_SDK.to_string());
    // A orientação vale para o Android e o iOS: fica em Opções do projeto → Geral (14/11).
    let line = field(ui, d.body, "Orientação");
    let moved = ui.tr("(em Opções do projeto → Geral: vale também no iOS)");
    let o = label(ui, line, &moved, Align::Client, 0.0);
    muted(ui, o);
    let line = field(ui, d.body, "Tela");
    let fullscreen = check(ui, line, "Tela cheia", a.fullscreen);
    let line = field(ui, d.body, "");
    let keep_on = check(ui, line, "Manter a tela acesa", a.keep_screen_on);
    let line = field(ui, d.body, "");
    let tablet = check(ui, line, "Só tablets", a.tablet_only);
    // O que aparece antes de o app pintar o primeiro quadro, no claro e no escuro.
    let line = field(ui, d.body, "Cor ao abrir");
    let window_color = edit(ui, line, &a.window_color);
    let _ = ui.set_prop(window_color, "placeholder", "#F4F6FA (tema claro)");
    let window_color_dark = edit(ui, line, &a.window_color_dark);
    let _ = ui.set_prop(window_color_dark, "placeholder", "#101418 (tema escuro)");
    let line = field(ui, d.body, "Ícone de uma cor");
    let monochrome = edit(ui, line, &a.monochrome_icon);
    let _ = ui.set_prop(monochrome, "placeholder", "assets/images/icone-forma.svg (para os ícones temáticos)");
    // A de 32 bits fica fora do padrão (dobra a compilação e o APK; o Skia dela vem do pacote
    // skia-android-armv7); marcada, o APK leva as três.
    let line = field(ui, d.body, "Arquiteturas");
    let armv7 = check(ui, line, "Também 32 bits (armeabi-v7a: TV box, celular de entrada)", a.abis.iter().any(|x| x == ARMV7));
    // As dos componentes: marcadas e travadas, com o motivo.
    let required = android_required_permissions(&project);
    let line = field(ui, d.body, "Permissões dos componentes");
    let text: Vec<String> = required.iter().map(|(p, why)| format!("☑ {} — {why}", p.trim_start_matches("android.permission."))).collect();
    let l = label(ui, line, &text.join("\n"), Align::Client, 0.0);
    let _ = ui.set_prop(l, "wrap", true);
    muted(ui, l);
    ui.control_mut(line).unwrap().set_height((text.len() as f32 * 18.0).max(30.0));
    let line = field(ui, d.body, "Mais permissões");
    let permissions = edit(ui, line, &a.permissions.join("; "));
    let _ = ui.set_prop(permissions, "placeholder", "CALL_PHONE; VIBRATE");
    let line = field(ui, d.body, "Recursos (uses-feature)");
    let features = edit(ui, line, &a.features.iter().map(|(n, r)| format!("{n}{}", if *r { "" } else { ":opcional" })).collect::<Vec<_>>().join("; "));
    let _ = ui.set_prop(features, "placeholder", "android.hardware.nfc; android.hardware.telephony:opcional");
    let line = field(ui, d.body, "Links que abrem o app");
    let links = edit(ui, line, &a.deep_links.join("; "));
    let _ = ui.set_prop(links, "placeholder", "https://empresa.com/pedido; meuapp://");
    let line = field(ui, d.body, "XML a mais");
    let extra = label(ui, line, &format!("{ANDROID_MANIFEST_EXTRA} (mesclado no publicar)"), Align::Client, 0.0);
    muted(ui, extra);
    let line = field(ui, d.body, "");
    let show = ui.add(aylis_controls::Button::new("Ver o manifesto final"), line);
    ui.control_mut(show).unwrap().set_align(Align::Left).set_width(200.0);

    let (abis, folder) = (a.abis.clone(), project.dir());
    let read = move |ui: &Ui| -> Result<AndroidOptions, String> {
        let features = list(&text_of(ui, features))
            .into_iter()
            .map(|f| match f.strip_suffix(":opcional") {
                Some(name) => (name.trim().to_string(), false),
                None => (f, true),
            })
            .collect();
        let options = AndroidOptions {
            version_code: number(&text_of(ui, version_code))?,
            min_sdk: number(&text_of(ui, min_sdk))?,
            target_sdk: number(&text_of(ui, target_sdk))?,
            fullscreen: checked(ui, fullscreen),
            keep_screen_on: checked(ui, keep_on),
            tablet_only: checked(ui, tablet),
            permissions: list(&text_of(ui, permissions)),
            features,
            deep_links: list(&text_of(ui, links)),
            // Uma lista própria (do `set_project_setting`) fica; a caixa só põe ou tira a de 32 bits.
            abis: match (checked(ui, armv7), abis.iter().any(|x| x == ARMV7)) {
                (true, false) if abis.is_empty() => ANDROID_ALL_ABIS.iter().map(|(abi, _)| abi.to_string()).collect(),
                (true, false) => abis.iter().cloned().chain([ARMV7.to_string()]).collect(),
                (false, true) => abis.iter().filter(|x| *x != ARMV7).cloned().collect(),
                _ => abis.clone(),
            },
            window_color: text_of(ui, window_color),
            window_color_dark: text_of(ui, window_color_dark),
            monochrome_icon: text_of(ui, monochrome).replace('\\', "/"),
        };
        options.window_colors()?;
        if !options.monochrome_icon.is_empty() && !folder.join(&options.monochrome_icon).is_file() {
            return Err(format!("{}: arquivo não encontrado no projeto", options.monochrome_icon));
        }
        Ok(options)
    };
    {
        let (read, project) = (read.clone(), project.clone());
        ui.on_click(show, move |ui, _| {
            let mut p = project.clone();
            match read(ui) {
                Ok(a) => p.publish.android = a,
                Err(e) => {
                    message_dlg(ui, &e, DlgKind::Error, &[ModalResult::Ok], |_, _| {});
                    return;
                }
            }
            let (text, kind) = match android_manifest_preview(&p) {
                Ok(m) => (m, DlgKind::Information),
                Err(e) => (e, DlgKind::Error),
            };
            message_dlg(ui, &text, kind, &[ModalResult::Ok], |_, _| {});
        });
    }
    let (state, ids, validate) = (state.clone(), *ids, read.clone());
    dialogs::run(
        ui,
        d,
        move |ui| {
            let a = validate(ui)?;
            let full = |p: &str| if p.contains('.') { p.to_string() } else { format!("android.permission.{p}") };
            let restricted: Vec<String> = a.permissions.iter().map(|p| full(p)).filter(|p| ANDROID_RESTRICTED.contains(&p.as_str())).collect();
            if !restricted.is_empty() {
                // Só avisa: fora da Play Store vale sem restrição.
                eprintln!("aylis-ide: permissões restritas pela Play Store: {}", restricted.join(", "));
            }
            Ok(())
        },
        move |ui| {
            let Ok(a) = read(ui) else { return };
            let restricted: Vec<String> = a
                .permissions
                .iter()
                .map(|p| if p.contains('.') { p.clone() } else { format!("android.permission.{p}") })
                .filter(|p| ANDROID_RESTRICTED.contains(&p.as_str()))
                .collect();
            let mut st = state.borrow_mut();
            let Some(mut p) = st.project.clone() else { return };
            p.publish.android = a;
            st.status = match p.save() {
                Ok(()) if restricted.is_empty() => "Opções do Android salvas".into(),
                Ok(()) => format!("⚠ A Play Store restringe {} (só aceita em apps que precisam; fora dela vale)", restricted.join(", ").replace("android.permission.", "")),
                Err(e) => format!("⚠ {e}"),
            };
            st.project = Some(p);
            drop(st);
            refresh(ui, &state, &ids);
        },
    );
}
