//! O `aylis-host` roda o app de qualquer projeto das outras linguagens: toda classe de
//! `aylis_build::CLASSES` que vale no desktop precisa da feature dela ligada no `aylis` do host,
//! senão o componente existe e não liga (o `FolderWatcher` sem a `folder-watcher`) ou nem é
//! registrado. O mesmo para os métodos atrás de feature (o `AppLink.move_to_trash` e a `trash`).
//!
//! Lê os dois `Cargo.toml` como texto: as features do `aylis` do host (as de todas as plataformas
//! e as de cada `[target.'cfg(...)']`) e, do `aylis`, o que cada feature liga junto (a `pdf` traz
//! a `dbcontrols`...). Um `cfg!` aqui não serviria: as features do `aylis` não chegam ao teste, e
//! as do teste somam as das `dev-dependencies`.

use std::collections::{BTreeMap, BTreeSet};

use aylis_build::Platform;

/// As plataformas do desktop, onde o host roda, e como o `cfg` do `Cargo.toml` as escreve.
const DESKTOP: [(Platform, &str); 3] = [(Platform::Windows, "windows"), (Platform::MacOs, "\"macos\""), (Platform::Linux, "\"linux\"")];

/// Os métodos atrás de feature, além das classes.
const METHODS: &[(&str, &str)] = &[("AppLink.move_to_trash", "trash")];

/// As que ficam de fora de propósito: a classe, a plataforma (`None`: todas) e o motivo.
const EXCEPTIONS: &[(&str, Option<Platform>, &str)] = &[
    ("Model3D", None, "o wgpu pesa no host de todo app, e o 3D composto na GPU pede o Skia na GPU escolhido no build"),
    ("TrayIcon", Some(Platform::Linux), "o GTK e o appindicator no pacote da IDE para Linux"),
    ("Nfc", Some(Platform::Linux), "o pcsclite no pacote da IDE para Linux"),
    ("Bluetooth", Some(Platform::Linux), "o D-Bus no pacote da IDE para Linux"),
    ("WebView", Some(Platform::Linux), "o WebKitGTK no pacote da IDE para Linux"),
];

fn read(path: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Os textos entre aspas de `text`.
fn quoted(text: &str) -> Vec<String> {
    text.split('"').skip(1).step_by(2).map(str::to_string).collect()
}

/// As features pedidas ao `aylis` em cada seção de dependências do host (não as de teste): a seção
/// (`[dependencies]` ou o `cfg` do alvo) e a lista.
fn host_features(cargo: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut entry: Option<String> = None;
    for line in cargo.lines() {
        let t = line.trim();
        if let Some(text) = entry.as_mut() {
            text.push_str(t);
            if t.ends_with('}') {
                let text = entry.take().unwrap();
                out.push((section.clone(), features_of(&text)));
            }
            continue;
        }
        if t.starts_with('[') {
            section = t.to_string();
            continue;
        }
        let dependencies = section == "[dependencies]" || (section.starts_with("[target.") && section.ends_with(".dependencies]"));
        if dependencies && t.starts_with("aylis =") {
            if t.ends_with('}') {
                out.push((section.clone(), features_of(t)));
            } else {
                entry = Some(t.to_string());
            }
        }
    }
    out
}

/// As features de uma entrada (`features = [...]`).
fn features_of(entry: &str) -> Vec<String> {
    let Some(start) = entry.find("features = [") else { return Vec::new() };
    let rest = &entry[start + "features = [".len()..];
    quoted(&rest[..rest.find(']').unwrap_or(rest.len())])
}

/// A seção vale na plataforma: a de todas, ou o `cfg` que a cita (sem `not`).
fn applies(section: &str, token: &str) -> bool {
    section == "[dependencies]" || (section.contains(token) && !section.contains("not("))
}

/// As features do `aylis` (`[features]`): o nome e as que ele liga (sem as `dep:` e as de outros
/// crates, `x/y`).
fn aylis_features(cargo: &str) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let mut inside = false;
    for line in cargo.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == "[features]";
            continue;
        }
        if !inside || t.starts_with('#') {
            continue;
        }
        let Some((name, list)) = t.split_once('=') else { continue };
        let items = quoted(list).into_iter().filter(|i| !i.starts_with("dep:") && !i.contains('/')).collect();
        out.insert(name.trim().to_string(), items);
    }
    out
}

/// As features pedidas e as que elas ligam.
fn closure(asked: &[String], graph: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut on = BTreeSet::new();
    let mut stack: Vec<String> = asked.to_vec();
    while let Some(f) = stack.pop() {
        if on.insert(f.clone()) {
            stack.extend(graph.get(&f).cloned().unwrap_or_default());
        }
    }
    on
}

#[test]
fn the_host_turns_on_the_feature_of_every_desktop_class() {
    let host = host_features(&read("Cargo.toml"));
    let graph = aylis_features(&read("../aylis/Cargo.toml"));
    assert!(host.iter().any(|(s, f)| s == "[dependencies]" && f.iter().any(|f| f == "dev")), "não achei as features do aylis no Cargo.toml do host: {host:?}");
    assert!(graph.contains_key("trash") && graph.contains_key("folder-watcher"), "não achei as [features] do aylis: {graph:?}");
    let excepted = |class: &str, platform: Platform| EXCEPTIONS.iter().any(|(c, p, _)| *c == class && p.is_none_or(|p| p == platform));
    let classes = aylis_build::CLASSES.iter().map(|(c, f)| (*c, *f)).chain(METHODS.iter().copied());
    let mut missing = Vec::new();
    let mut needless = Vec::new();
    for (class, feature) in classes.filter(|(_, f)| !f.is_empty()) {
        // Os métodos (`AppLink.x`) pela classe.
        let platforms = aylis_build::class_platforms(class);
        for (platform, token) in DESKTOP {
            if platforms.is_some_and(|p| !p.contains(&platform)) {
                continue;
            }
            let asked: Vec<String> = host.iter().filter(|(s, _)| applies(s, token)).flat_map(|(_, f)| f.clone()).collect();
            let on = closure(&asked, &graph).contains(feature);
            match (on, excepted(class, platform)) {
                (false, false) => missing.push(format!("{class} (\"{feature}\") no {}", platform.name())),
                (true, true) => needless.push(format!("{class} no {}", platform.name())),
                _ => {}
            }
        }
    }
    assert!(missing.is_empty(), "ligue no `aylis` do crates/aylis-host/Cargo.toml (ou explique em EXCEPTIONS): {missing:?}");
    assert!(needless.is_empty(), "já ligadas no host; tire de EXCEPTIONS: {needless:?}");
}
