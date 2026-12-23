//! A documentação da página do aylis (`examples/Landing`): os guias de `docs/` e a referência de
//! cada componente registrado (a paleta, a descrição, as propriedades com o nome do Object
//! Inspector e o tipo, os eventos e quais perguntam), num índice que a tela de documentação
//! lê. Refeita com `aylis-tool docs` (a referência sai do próprio registro, então não fica
//! velha); o teste confere que toda classe tem página.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use aylis_core::{ControlBase, PropInfo, PropKind, prop_infos_of, question::question_fields};
use serde_json::{Value, json};

use crate::document::new_document_ui;
use crate::lang::property_label;
use crate::nonvisual;

/// Os guias de `docs/` que não vão para a página (histórico interno e roteiros de teste).
const PRIVATE_GUIDES: &[&str] = &["historico-decisoes.md", "testes-em-dispositivos.md", "roteiro-de-conferencia.md", "proposta-llm-ci.md", "plano.md", "ajustes-pendentes.md", "gpu-por-monitor.md", "testes-do-banco.md", "levantamento-dos-testes.md"];

/// "Comece aqui": a visão geral e os tutoriais, nesta ordem (o resto de `docs/` vai para os
/// guias).
const START_HERE: &[&str] = &["README.md", "tutorial-primeiro-projeto.md", "tutorial-componente.md"];

/// Para que serve, escrito para a página: onde o comentário do código é curto demais ("Botão.")
/// ou não existe. As outras classes usam o comentário da classe no código.
const DESCRIPTIONS: &[(&str, &str)] = &[
    ("Button", "Botão que dispara uma ação: texto, ícone opcional (à esquerda, à direita ou em cima) e os estilos do tema (contorno, plano, flutuante...). Pode ficar marcado (`checkable`) e, num diálogo, fechar o form com um `modal_result`."),
    ("Label", "Texto fixo na tela: um título, uma legenda, a explicação de um campo. Quebra linhas (`wrap`), cresce com o texto (`auto_size`) e segue a fonte e a cor do tema."),
    ("Edit", "Campo de texto de uma linha para o usuário digitar: nome, e-mail, busca. Tem texto de ajuda (`placeholder`), máscara de caracteres permitidos, senha e sugestões."),
    ("Memo", "Campo de texto de várias linhas: observações, descrições, código. Rola, quebra linhas e pode mostrar os números das linhas e realçar a sintaxe."),
    ("CheckBox", "Caixa de marcação para uma opção de sim ou não (\"Lembrar de mim\"), com o texto ao lado; clicar no texto também marca."),
    ("ComboBox", "Lista suspensa: mostra a opção escolhida e abre a lista para trocar. Os itens vêm de `items`, separados por `;`."),
    ("NumberBox", "Campo numérico com setas para aumentar e diminuir, mínimo, máximo, passo e casas decimais."),
    ("Chart", "Gráfico de linhas, barras, áreas, pizza e outros tipos, com legenda e eixos; as séries vêm por código ou ligadas aos dados."),
    ("DataGrid", "Grade de registros ligada a um `DataSource`: colunas pelos campos do dataset, edição na célula, ordenação, filtro e milhões de linhas sem travar."),
    ("MapView", "Mapa interativo de blocos (como os mapas da web): arrastar, aproximar com a roda e marcadores nas coordenadas."),
    ("NodeGraph", "Editor de nós ligados por cabos: fluxos, roteamento de áudio, automações. Arrastar os nós, ligar as portas e aproximar."),
    ("TitleBar", "Barra de título própria da janela, desenhada pelo Aylis: o título, os botões de minimizar, maximizar e fechar e espaço para os seus controles. Com `border_style = custom` no form; no Windows 11, o mouse parado no maximizar abre o menu de layouts do sistema (Snap), e os cantos da janela vêm do sistema (`window_corners` do form)."),
    ("Markdown", "Mostra texto em Markdown com as cores e fontes do tema: títulos, listas, tabelas, código realçado, imagens e links, com seleção e cópia."),
    ("CodeEditor", "Editor de código com realce de sintaxe, números de linha, minimapa e dobra de blocos, para mostrar ou editar código dentro do app."),
    ("TabStrip", "Faixa de abas como as de um navegador: fechar, acrescentar, arrastar para reordenar e mostrar a página da aba escolhida."),
    ("Fan", "Ventilador de supervisório: gira quando ligado e muda de cor no alarme."),
    ("Motor", "Motor de supervisório: o símbolo com o estado (ligado, desligado, em alarme) nas cores da indústria."),
    ("Pump", "Bomba de supervisório: o símbolo com o rotor girando quando ligada e o estado em cor."),
    ("DragImage", "A imagem que acompanha o mouse durante um arrastar e soltar."),
    ("Frame", "Um pedaço de tela reaproveitável (um form dentro de outro), com os seus próprios componentes e eventos."),
    ("Layout", "Contêiner sem desenho próprio: agrupa os controles e os arruma pelo alinhamento (`align`), margens e espaçamento."),
];

/// Os guias de cada componente (o "Veja também" da página).
const SEE_ALSO: &[(&str, &str, &str)] = &[
    ("ClientDataSet", "Gravar as alterações no banco", "../guias/gravar-alteracoes.md"),
    ("DataSource", "Gravar as alterações no banco", "../guias/gravar-alteracoes.md"),
    ("EventInterceptor", "Interceptar eventos num lugar só", "../guias/interceptador.md"),
    ("ApplicationEvents", "Interceptar eventos num lugar só", "../guias/interceptador.md"),
];

/// As classes que só se registram com uma feature que a IDE não liga (os leitores de documento
/// do `aylis-providers`, como o `DocViewer` do `aylis-docview`): fora da referência, para a página
/// sair igual com qualquer combinação de features (no `test-all` o cargo junta as do workspace).
const FEATURE_ONLY: &[&str] = &["CalamineSheets", "HayroPdf", "OfficeText"];

/// Subcomponentes e raízes, que têm página mas ficam no fim do índice.
const SUBCOMPONENTS: &[&str] = &["Form", "DataModule", "Field", "Column", "MenuItem", "TabItem", "ReportBand"];

fn kind_text(kind: PropKind) -> String {
    match kind {
        PropKind::Bool => "lógico".into(),
        PropKind::Int => "inteiro".into(),
        PropKind::Float => "número".into(),
        PropKind::String => "texto".into(),
        PropKind::Color => "cor".into(),
        PropKind::Enum(names) => format!("um de: {}", names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")),
        PropKind::Set(names) => format!("vários de: {}", names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")),
        PropKind::Bounds => "número ou lista de números".into(),
        PropKind::Component => "componente".into(),
        PropKind::Event => "evento".into(),
        PropKind::Angle => "ângulo (graus)".into(),
        PropKind::Duration => "duração (ms)".into(),
        PropKind::Shadow => "sombra".into(),
        PropKind::Easing => "curva de suavização".into(),
        PropKind::Date => "data (ISO, `2026-10-24`)".into(),
        PropKind::Time => "hora (`14:30`)".into(),
        PropKind::DateTime => "dia e hora (ISO, `2026-11-12T14:30`)".into(),
        PropKind::List => "lista de textos (separados por `;`)".into(),
        PropKind::NumberList => "lista de números (separados por `;`)".into(),
        PropKind::ColorList => "lista de cores (separadas por `;`)".into(),
        PropKind::PointList => "pontos `x,y` (separados por espaço)".into(),
        PropKind::Record(r) => format!("registro `{}`", r.name),
        PropKind::RecordList(r) => format!("lista de `{}`", r.name),
        PropKind::StyleName => "variante do tema (`primary`, `outline`...)".into(),
        PropKind::ThemeName => "nome de um tema".into(),
        PropKind::FormName => "nome de um form do projeto".into(),
    }
}

/// A categoria com o nome do Object Inspector (`@Layout` na tabela de nomes).
fn category_label(category: &str) -> String {
    let label = property_label(&format!("@{category}"));
    if label.starts_with('@') { category.to_string() } else { label }
}

fn prop_table(props: &[&PropInfo], docs: &std::collections::HashMap<String, String>) -> String {
    let mut by_category: BTreeMap<&str, Vec<&PropInfo>> = BTreeMap::new();
    for p in props {
        by_category.entry(p.category).or_default().push(p);
    }
    let mut s = String::new();
    for (category, list) in by_category {
        let _ = writeln!(s, "### {}\n\n| Propriedade | No Object Inspector | Tipo | O que faz |\n|---|---|---|---|", category_label(category));
        for p in list {
            let mut kind = kind_text(p.kind);
            if p.read_only {
                kind.push_str(" (somente leitura)");
            }
            let what = docs.get(p.name).map_or(String::new(), |d| d.replace('|', "\\|"));
            let _ = writeln!(s, "| `{}` | {} | {kind} | {what} |", p.name, property_label(p.name));
        }
        s.push('\n');
    }
    s
}

/// Quando o evento chega, para a tabela de eventos (a página do `ClientDataSet` só tinha o nome
/// do `on_server_query`; conferência de 08/11). Os que não estão aqui ficam com o rótulo.
const EVENT_NOTES: &[(&str, &str)] = &[
    ("on_click", "o clique (ou Enter e Espaço com o foco)"),
    ("on_dbl_click", "o duplo clique"),
    ("on_change", "o valor mudou (pelo usuário ou pelo código)"),
    ("on_hover_word", "o mouse parou numa palavra pelo tempo da dica (`word` e `index`; uma vez por palavra)"),
    ("on_emoji_hint", "a dica do emoji sob o mouse vai aparecer, com `emoji_hints` (responder `hint` troca o texto)"),
    ("on_show", "o form abriu"),
    ("on_close", "o form fechou"),
    ("on_close_query", "o form vai fechar: `Err` recusa (o X não fecha)"),
    ("on_pointer_down_outside", "apertou fora do componente, dos de dentro e das listas abertas por eles; só com ele à vista. O clique segue para quem foi clicado. O botão que abre o painel também está fora dele"),
    ("on_child_pointer_down", "apertou num componente de dentro, em qualquer nível; a posição é a deste componente"),
    ("on_pointer_enter_within", "o mouse entrou no componente ou num dos de dentro; passar de um para o outro não conta de novo"),
    ("on_pointer_leave_within", "o mouse saiu do componente e de todos os de dentro"),
    ("on_swipe", "o dedo deslizou rápido para um lado (`direction`: `left`, `right`, `up` ou `down`) sem ter rolado nada nesse eixo; sobe para os pais até um tratar"),
    ("on_swipe_action", "o toque numa ação da linha deslizada (`swipe_actions`): o item (`index`) e a ação (`action`)"),
    ("on_back", "a tecla Voltar do celular, no form do topo: responda `handled` (ou `Err`) quando o app tratar (voltar a tela de dentro); sem isso, o de sempre"),
    ("on_create", "o componente foi criado (o DataModule, ao abrir o app)"),
    ("on_timer", "a cada `interval` ms, com `enabled`"),
    ("on_resize", "o tamanho mudou"),
    ("on_resize_end", "o usuário parou de redimensionar a janela (no Windows, ao soltar a borda; fora dele, 300 ms sem tamanho novo)"),
    ("on_scale_change", "a escala da janela mudou (outro monitor, outra escala no sistema), com a escala nova"),
    ("on_monitor_change", "a janela foi para outro monitor, com o índice dele (o mesmo do `form_monitor` e da propriedade `monitor`)"),
    ("on_key_down", "uma tecla com o foco no componente"),
    ("on_capture_change", "o teclado foi preso (`true`: a janela ganhou o foco) ou solto (`false`)"),
    ("before_post", "o registro vai ser gravado: `Err` recusa, com a mensagem"),
    ("after_post", "o registro foi gravado"),
    ("before_delete", "o registro vai ser apagado: `Err` recusa"),
    ("after_scroll", "o registro atual mudou"),
    (
        "on_server_query",
        "o dataset pede ao backend os registros (o filtro, a ordem e a página que a tela quer), em vez de filtrar na tela: o handler responde com as linhas (veja o guia [Gravar as alterações](../guias/gravar-alteracoes.md))",
    ),
];

/// O "Quando" de um evento que numa classe é outra coisa (o `on_click` do ícone da bandeja não
/// vem do Enter nem do Espaço). Vale antes do [`EVENT_NOTES`].
const CLASS_EVENT_NOTES: &[(&str, &str, &str)] = &[
    ("TrayIcon", "on_click", "o clique no ícone da bandeja"),
    ("TrayIcon", "on_dbl_click", "o duplo clique no ícone da bandeja"),
    ("TrayIcon", "on_menu", "um item do menu do ícone foi escolhido (com o texto do item), pelo mouse ou pelo teclado"),
    ("TrayIcon", "on_context", "o clique direito no ícone: `Err` não abre o menu (a resposta adiada abre quando chegar)"),
    // Eventos comuns que a classe usa de um jeito próprio: com a nota, entram na página dela.
    ("PushButtons", "on_click", "um botão foi apertado (soltar em cima dele, ou Espaço/Enter), com o texto dele; o `item_index` fica com o índice"),
    ("Valve", "on_click", "o clique (ou Espaço/Enter): o app decide abrir ou fechar"),
    ("Motor", "on_click", "o clique (ou Espaço/Enter): o app decide ligar ou desligar"),
    ("Pump", "on_click", "o clique (ou Espaço/Enter): o app decide ligar ou desligar"),
    ("Fan", "on_click", "o clique (ou Espaço/Enter): o app decide ligar ou desligar"),
    ("SlideItem", "on_click", "o toque ou clique sem deslizar"),
    ("SlideItem", "on_left", "a linha foi deslizada para a esquerda até o fim (a ação da direita)"),
    ("SlideItem", "on_right", "a linha foi deslizada para a direita até o fim (a ação da esquerda)"),
    ("Banner", "on_close", "o × foi apertado e solto (ou Enter, Espaço ou Esc com o foco): a faixa já sumiu"),
    ("Popover", "on_open", "abriu: já está no lugar do `placement`, ainda antes de aparecer; mude o `left`/`top` (ou o tamanho) para outro lugar, e ele acompanha o componente com essa distância"),
    ("Popover", "on_close", "fechou (pelo clique fora, pelo Esc ou pelo `close()`), depois da saída das animações `trigger: open`"),
    ("WebView", "on_devtools_result", "a resposta de um `devtools_call`, em JSON: `{\"id\": 1, \"result\": {...}}` ou `{\"id\": 1, \"error\": \"...\"}`"),
    ("WebView", "on_devtools_event", "um evento ligado pelo `devtools_subscribe`, em JSON: `{\"method\": \"Network.requestWillBeSent\", \"params\": {...}}`"),
    ("Snackbar", "on_close", "cada mensagem sumiu (pelo prazo, pela ação ou pelo Esc)"),
    ("Snackbar", "on_action", "a ação foi apertada e solta (ou Enter e Espaço com o foco); o aviso fecha em seguida"),
    ("ToastStack", "on_dismiss", "o usuário fechou um aviso (o clique ou Enter, Delete e Esc), com o número dele"),
    ("Joystick", "on_change", "o botão mudou de lugar (o arraste ou as setas): o app lê `x` e `y`"),
    ("Joystick", "on_release", "o botão foi solto (ou a última seta)"),
    ("TimingEditor", "on_change", "os tempos mudaram no arraste, no formato do CSS (`300ms ease-out 100ms`)"),
    ("TimingEditor", "on_commit", "o usuário soltou o mouse depois de mudar (ou usou o teclado), no formato do CSS"),
    ("EmptyState", "on_action", "o botão foi apertado e solto (ou Enter e Espaço com o foco)"),
    ("Breadcrumb", "on_change", "uma parte anterior foi escolhida (soltar nela, ou Enter e Espaço), com o índice; a atual não navega"),
    ("Chip", "on_close", "o × foi apertado e solto (ou Delete e Backspace com o foco): o app tira o chip"),
    ("Chip", "on_click", "o clique (soltar em cima, ou Espaço e Enter com o foco); com `checkable`, vem depois do `on_change`"),
    ("SplitButton", "on_dropdown", "a seta foi apertada e solta: o menu do `popup_menu` abre em seguida"),
    ("RangeSlider", "on_change", "uma das pontas mudou (o arraste ou o teclado): o app lê `low` e `high`"),
    ("ApiServer", "on_request", "um pedido foi atendido: o método, o caminho, o status, o tempo e o usuário"),
    ("ApiServer", "on_error", "o servidor não ligou (a porta em uso, o segredo que falta, duas rotas iguais), com o motivo"),
    ("SystemCall", "on_answer", "a chamada recebida foi atendida fora do app (a notificação, o fone, o carro, o relógio), com o id; ela já está em curso"),
    ("SystemCall", "on_reject", "a chamada recebida foi recusada fora do app, com o id"),
    ("SystemCall", "on_end", "a chamada acabou fora do app (o fone, o carro, o relógio, o tempo do toque), com o id e o motivo (`reason`); o `end` do próprio app não avisa"),
    ("SystemCall", "on_hold", "o sistema pôs a chamada em espera (`held`: uma ligação de celular atendida) ou a tirou dela"),
    ("SystemCall", "on_dtmf", "um dígito do teclado da chamada no sistema (o carro, o fone), com o id"),
    ("SystemCall", "on_audio_route", "a saída do som mudou, ou as que há (um fone Bluetooth conectou): a atual (`route`) e as disponíveis (`available`)"),
    ("SystemCall", "on_error", "o sistema recusou a chamada (outra em curso, o limite) ou a troca da saída do som, com o motivo"),
];

fn event_table(class: &str, events: &[&PropInfo]) -> String {
    let mut s = String::from("| Evento | Quando | No Object Inspector | Pergunta |\n|---|---|---|---|\n");
    for e in events {
        let question = match question_fields(e.name) {
            Some([]) => "sim (recusar com a exceção)".to_string(),
            Some(fields) => format!("sim: {}", fields.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ")),
            None => String::new(),
        };
        let label = property_label(e.name);
        let label = if label == e.name { "—".to_string() } else { label };
        let when = CLASS_EVENT_NOTES
            .iter()
            .find(|(c, n, _)| *c == class && *n == e.name)
            .map(|(_, _, w)| *w)
            .or_else(|| EVENT_NOTES.iter().find(|(n, _)| *n == e.name).map(|(_, w)| *w))
            .unwrap_or("—");
        let _ = writeln!(s, "| `{}` | {when} | {label} | {question} |", e.name);
    }
    s
}

/// O título de um guia (a primeira linha `# ...`).
fn title_of(text: &str, fallback: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix("# ")).map(str::trim).unwrap_or(fallback).to_string()
}

/// Grava a documentação em `out` (`guias/`, `componentes/` e `indice.json`) a partir de
/// `docs` (os guias). Devolve quantas páginas escreveu.
pub fn write(out: &Path, docs: &Path) -> std::io::Result<usize> {
    let guides_dir = out.join("guias");
    let components_dir = out.join("componentes");
    std::fs::create_dir_all(&guides_dir)?;
    std::fs::create_dir_all(&components_dir)?;
    let mut pages = 0;

    // Os guias: copiados de docs/, com o README como entrada.
    let mut guides = Vec::new();
    let mut names: Vec<String> = std::fs::read_dir(docs)?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".md") && !PRIVATE_GUIDES.contains(&n.as_str()))
        .collect();
    names.sort_by_key(|n| (n != "README.md", n.clone()));
    // "Comece aqui": a visão geral e os tutoriais, na ordem de leitura; o resto, nos guias.
    let mut start = Vec::new();
    let root = docs.parent().unwrap_or(docs);
    for name in names {
        let text = include_sources(&std::fs::read_to_string(docs.join(&name))?, root);
        std::fs::write(guides_dir.join(&name), &text)?;
        let title = if name == "README.md" { "Visão geral".to_string() } else { title_of(&text, &name) };
        let page = json!({ "titulo": title, "arquivo": format!("guias/{name}") });
        match START_HERE.iter().position(|s| *s == name) {
            Some(order) => start.push((order, page)),
            None => guides.push(page),
        }
        pages += 1;
    }
    start.sort_by_key(|(order, _)| *order);
    let start: Vec<Value> = start.into_iter().map(|(_, page)| page).collect();

    // A referência: uma página por classe, agrupada pela aba da paleta.
    let ui = new_document_ui(false);
    let classes: Vec<_> = ui.registry().iter().copied().filter(|c| !FEATURE_ONLY.contains(&c.name)).collect();
    let all: Vec<(&str, Vec<PropInfo>, bool)> = classes
        .iter()
        .map(|c| {
            let component = (c.create)();
            (c.name, prop_infos_of(component.as_ref()), component.control().is_some())
        })
        .collect();
    // As camadas de cada classe (o `Panel` sobre o `Rectangle`): de onde vem o texto de cada
    // propriedade.
    let layers: Vec<Vec<&'static str>> = classes
        .iter()
        .map(|c| {
            let component = (c.create)();
            let mut names = vec![c.name];
            let mut layer = component.inner();
            while let Some(l) = layer {
                names.push(l.class_name());
                layer = l.inner();
            }
            names
        })
        .collect();
    let field_docs = docs.parent().map(source_field_docs).unwrap_or_default();
    // A imagem de cada componente visual, no topo da página dele.
    let visual: Vec<&str> = all.iter().filter(|(name, _, v)| *v && !SUBCOMPONENTS.contains(name)).map(|(name, _, _)| *name).collect();
    let pictured = component_images(&components_dir.join("img"), &visual)?;
    // O que todo controle visual tem (o `ControlBase`): numa página só, sem repetir em cada uma.
    let common: Vec<&'static str> = ControlBase::PROPS.iter().map(|p| p.name).collect();
    let mut by_category: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let from_sources = docs.parent().map(source_descriptions).unwrap_or_default();
    // Os exemplos de uso escritos à mão (`examples/DocsUsage`), por classe.
    let usage = docs.parent().map(usage_examples).unwrap_or_default();
    for ((info, (name, props, is_visual)), layers) in classes.iter().zip(&all).zip(&layers) {
        let prop_docs = prop_docs_of(&field_docs, layers, false);
        let shown: Vec<&PropInfo> = props.iter().filter(|p| !p.runtime).collect();
        let own_props: Vec<&PropInfo> =
            shown.iter().copied().filter(|p| p.kind != PropKind::Event && !(*is_visual && common.contains(&p.name))).collect();
        // Um evento comum (o `on_click`) entra quando a classe tem nota própria para ele.
        let own_note = |e: &str| CLASS_EVENT_NOTES.iter().any(|(c, n, _)| c == name && *n == e);
        let events: Vec<&PropInfo> = shown
            .iter()
            .copied()
            .filter(|p| p.kind == PropKind::Event && (!(*is_visual && common.contains(&p.name)) || own_note(p.name)))
            .collect();
        let mut s = format!("# {name}\n\n");
        if pictured.contains(*name) {
            let _ = writeln!(s, "![{name}](img/{name}.png)\n");
        }
        // Para que serve: a dos não visuais (escrita para a paleta) ou o comentário da classe
        // no código.
        let description = match (DESCRIPTIONS.iter().find(|(c, _)| c == name), nonvisual::description(name)) {
            (Some((_, d)), _) => d.to_string(),
            (None, "") => from_sources.get(*name).cloned().unwrap_or_default(),
            (None, d) => d.to_string(),
        };
        if !description.is_empty() {
            let _ = writeln!(s, "{description}\n");
        }
        let _ = writeln!(
            s,
            "**Paleta:** {} · **{}**{}\n",
            info.category,
            if *is_visual { "controle visual" } else { "componente não visual" },
            if *is_visual { " · também tem as [propriedades e eventos comuns a todo controle](controles.md)" } else { "" }
        );
        // Logo abaixo da demonstração ao vivo (que a Landing mostra acima da página): o caso
        // de uso de verdade, com o form e o código que o teste do `examples/DocsUsage` roda.
        for example in usage.get(*name).into_iter().flatten() {
            s.push_str(&usage_section(example));
        }
        s.push_str("## Propriedades\n\n");
        if own_props.is_empty() {
            s.push_str("Só as comuns.\n\n");
        } else {
            s.push_str(&prop_table(&own_props, &prop_docs));
        }
        if !events.is_empty() {
            s.push_str("## Eventos\n\n");
            s.push_str(&event_table(name, &events));
            s.push('\n');
        }
        for (_, title, link) in SEE_ALSO.iter().filter(|(c, _, _)| c == name) {
            let _ = writeln!(s, "**Veja também:** [{title}]({link})\n");
        }
        // Como no código do app: o componente do form já vem com o tipo dele (`self.Nome1`, o
        // acesso tipado que a IDE gera) e o evento chega num método do form, ligado no form.
        s.push_str("## Em código\n\n");
        let field = format!("{name}1");
        let (event, handler) = match events.first() {
            Some(e) => (e.name, aylis_project::codegen::default_handler_name(&field, e.name)),
            None => ("on_show", "form_show".to_string()),
        };
        let _ = writeln!(
            s,
            "No form, o `{field}` com o evento ligado (no Object Inspector, na aba Eventos):\n\n```json\n{{ \"class\": \"{name}\", \"name\": \"{field}\"{} }}\n```\n",
            if events.is_empty() { String::new() } else { format!(", \"{event}\": \"{handler}\"") }
        );
        let _ = writeln!(s, "E o handler, um método do form (`self.{field}` já é um `{name}`):\n\n```rust\nimpl FrmPrincipal {{");
        let _ = writeln!(s, "    pub fn {handler}(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {{");
        // Um nome de arquivo (o `icons` do `TrayIcon`) não serve de exemplo de texto: com o `!`
        // no fim, ele vira um arquivo que não existe.
        match own_props.iter().find(|p| matches!(p.kind, PropKind::String | PropKind::Bool | PropKind::Float | PropKind::Int) && !p.name.contains("icon")) {
            Some(p) => {
                // Lê e grava pelo componente tipado (o tipo do valor é o da propriedade).
                let novo = match p.kind {
                    PropKind::Bool => "!atual",
                    PropKind::Float => "atual + 10.0",
                    PropKind::Int => "atual + 1",
                    _ => "format!(\"{atual}!\")",
                };
                let _ = writeln!(s, "        let atual = self.{field}.{}(ui);", p.name);
                let _ = writeln!(s, "        self.{field}.set_{}(ui, {novo});", p.name);
            }
            None => {
                let _ = writeln!(s, "        let _ = &self.{field};");
            }
        }
        s.push_str("    }\n}\n```\n");
        if events.is_empty() {
            s.push_str("\n(Sem eventos próprios: o exemplo usa o `on_show` do form.)\n");
        }
        // O texto escrito à mão para o componente (`docs/componentes/<Classe>.md`: exemplos e
        // explicações maiores), no fim da página; cada `## propriedade` dele também vai para o
        // `component_docs` do MCP.
        if let Ok(extra) = std::fs::read_to_string(docs.join("componentes").join(format!("{name}.md"))) {
            let _ = write!(s, "\n## Mais sobre o {name}\n\n{}\n", extra.trim());
        }
        std::fs::write(components_dir.join(format!("{name}.md")), s)?;
        pages += 1;
        let section = if SUBCOMPONENTS.contains(name) { "Formulários e subcomponentes".to_string() } else { info.category.to_string() };
        by_category.entry(section).or_default().push(json!({ "titulo": name, "arquivo": format!("componentes/{name}.md") }));
    }
    // As comuns.
    let base: Vec<&PropInfo> = ControlBase::PROPS.iter().filter(|p| !p.runtime).collect();
    let (base_events, base_props): (Vec<&PropInfo>, Vec<&PropInfo>) = base.into_iter().partition(|p| p.kind == PropKind::Event);
    let mut s = String::from("# Propriedades e eventos comuns a todo controle\n\nTodo controle visual (o que tem `ControlBase`) tem estas, além das próprias.\n\n## Propriedades\n\n");
    s.push_str(&prop_table(&base_props, &prop_docs_of(&field_docs, &[], true)));
    s.push_str("## Eventos\n\n");
    s.push_str(&event_table("", &base_events));
    std::fs::write(components_dir.join("controles.md"), s)?;
    pages += 1;

    let mut sections = vec![json!({ "secao": "Comece aqui", "paginas": start }), json!({ "secao": "Guias", "paginas": guides })];
    sections.push(json!({ "secao": "Componentes", "paginas": [{ "titulo": "Comuns a todo controle", "arquivo": "componentes/controles.md" }] }));
    let last = by_category.remove("Formulários e subcomponentes");
    // Na ordem das abas da paleta da IDE (Standard primeiro); as que não estão nela, depois.
    let mut by_category: Vec<(String, Vec<Value>)> = by_category.into_iter().collect();
    by_category.sort_by_key(|(section, _)| (crate::panels::CATEGORY_ORDER.iter().position(|c| c == section).unwrap_or(usize::MAX), section.clone()));
    for (section, mut list) in by_category {
        list.sort_by(|a, b| a["titulo"].as_str().cmp(&b["titulo"].as_str()));
        sections.push(json!({ "secao": format!("Componentes: {section}"), "paginas": list }));
    }
    if let Some(list) = last {
        sections.push(json!({ "secao": "Componentes: formulários e subcomponentes", "paginas": list }));
    }
    // As telas dos tutoriais (o projeto do tutorial está no repositório), gravadas em
    // `docs/img` e copiadas de lá: uma geração por vez no processo. Duas juntas (os testes rodam
    // em paralelo) gravavam a mesma imagem enquanto a outra a copiava, e o Windows recusa
    // gravar num arquivo que a cópia tem aberto ("arquivo em uso").
    static DOCS_IMG: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = DOCS_IMG.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(root) = docs.parent() {
        tutorial_images(&docs.join("img"), root)?;
    }
    // As imagens dos guias (as dos tutoriais e as que os guias citarem) vão junto com eles.
    if let Ok(images) = std::fs::read_dir(docs.join("img")) {
        std::fs::create_dir_all(guides_dir.join("img"))?;
        for image in images.flatten() {
            std::fs::copy(image.path(), guides_dir.join("img").join(image.file_name()))?;
        }
    }
    std::fs::write(out.join("indice.json"), serde_json::to_string_pretty(&json!({ "secoes": sections })).unwrap_or_default() + "\n")?;
    Ok(pages)
}

/// Um exemplo de uso de `examples/DocsUsage`: o form (`forms/<x>.json`) e o código dele
/// (`rust/src/forms/<x>.rs`).
#[derive(Debug, Clone, PartialEq)]
struct UsageExample {
    /// As classes em cuja página o exemplo aparece.
    classes: Vec<String>,
    title: String,
    /// Os parágrafos do texto curto (cada um numa linha, para a tradução).
    paragraphs: Vec<String>,
    form: String,
    code: String,
}

/// O cabeçalho que o exemplo traz no topo do código (`//! # Button, Label: Confirmar antes de
/// cancelar`, uma linha vazia e o texto) e o código sem ele e sem o estado vazio do form, que
/// todo form tem e não ensina nada.
fn parse_usage(code: &str, form: &str) -> Option<UsageExample> {
    let mut lines = code.lines();
    let (classes, title) = lines.next()?.strip_prefix("//! # ")?.split_once(':')?;
    let mut paragraphs = vec![String::new()];
    let mut rest = Vec::new();
    for line in lines.by_ref() {
        match line.strip_prefix("//!") {
            Some(text) if text.trim().is_empty() => paragraphs.push(String::new()),
            Some(text) => {
                let last = paragraphs.last_mut().expect("sempre há um");
                if !last.is_empty() {
                    last.push(' ');
                }
                last.push_str(text.trim());
            }
            None => {
                rest.push(line);
                break;
            }
        }
    }
    rest.extend(lines);
    paragraphs.retain(|p| !p.is_empty());
    let empty_state = "/// O estado do form: cada janela aberta dele tem o seu (`self.data`).\n#[derive(Default)]\npub struct Data {}\n\n";
    let code = rest.join("\n").replace(empty_state, "").trim().to_string();
    Some(UsageExample {
        classes: classes.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect(),
        title: title.trim().to_string(),
        paragraphs,
        form: form.trim().to_string(),
        code,
    })
}

/// Os exemplos de uso de `examples/DocsUsage`, por classe (na ordem dos arquivos). Sem a pasta
/// (outra árvore), nenhum.
fn usage_examples(root: &Path) -> BTreeMap<String, Vec<UsageExample>> {
    let dir = root.join("examples").join("DocsUsage");
    let code_dir = dir.join("rust").join("src").join("forms");
    let mut stems: Vec<String> = std::fs::read_dir(&code_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".rs").map(str::to_string))
        .collect();
    stems.sort();
    let mut out: BTreeMap<String, Vec<UsageExample>> = BTreeMap::new();
    for stem in stems {
        let (Ok(code), Ok(form)) =
            (std::fs::read_to_string(code_dir.join(format!("{stem}.rs"))), std::fs::read_to_string(dir.join("forms").join(format!("{stem}.json"))))
        else {
            continue;
        };
        let Some(example) = parse_usage(&code.replace("\r\n", "\n"), &form.replace("\r\n", "\n")) else { continue };
        for class in &example.classes {
            out.entry(class.clone()).or_default().push(example.clone());
        }
    }
    out
}

/// A seção de um exemplo de uso na página do componente.
fn usage_section(example: &UsageExample) -> String {
    let mut s = format!("## Exemplo: {}\n\n", example.title);
    for paragraph in &example.paragraphs {
        let _ = writeln!(s, "{paragraph}\n");
    }
    let _ = writeln!(s, "O form:\n\n```json\n{}\n```\n", example.form);
    let _ = writeln!(s, "E o código dele:\n\n```rust\n{}\n```\n", example.code);
    s
}

/// O desenho de cada componente visual (o exemplo da galeria, no tema escuro do site), com uma
/// margem em volta: a imagem do topo da página dele. Devolve os que têm imagem (o desenho de um
/// componente que falhar fica sem ela, e a página também).
fn component_images(dir: &Path, names: &[&str]) -> std::io::Result<std::collections::HashSet<String>> {
    std::fs::create_dir_all(dir)?;
    let mut ui = new_document_ui(true);
    ui.set_design_mode(false);
    let renderer = aylis_skia::SkiaRenderer::new();
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let margin = 16.0;
    let mut done = std::collections::HashSet::new();
    for &name in names {
        let png = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let form = crate::gallery::preview_form(&mut ui, name, name)?;
            ui.layout();
            let (w, h) = ui.control(form).map(|cb| (cb.width(), cb.height()))?;
            let background = ui.theme().color("background");
            let png = renderer.render_png((w + 2.0 * margin).ceil() as u32, (h + 2.0 * margin).ceil() as u32, 1.0, background, |c| {
                aylis_core::Canvas::translate(c, margin, margin);
                ui.paint(form, c);
            });
            ui.free(form);
            png
        }));
        if let Ok(Some(png)) = png {
            std::fs::write(dir.join(format!("{name}.png")), png)?;
            done.insert(name.to_string());
        }
    }
    Ok(done)
}

/// As telas do tutorial "Seu primeiro projeto", desenhadas sem janela com o projeto
/// `examples/OlaNome`: a tela inicial da IDE, o designer com o form e o app rodando. A IDE usa
/// uma configuração à parte (os recentes de quem roda o gerador ficam como estão).
fn tutorial_images(dir: &Path, root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let config = std::env::temp_dir().join(format!("aylis-docs-{}", std::process::id()));
    std::fs::create_dir_all(&config)?;
    crate::actions::use_private_config(&config);
    let renderer = aylis_skia::SkiaRenderer::new();
    let project = root.join("examples/OlaNome/OlaNome.aylisproj");
    // A IDE: a tela inicial e o designer com o projeto aberto (o botão escolhido, para o
    // Object Inspector aparecer preenchido).
    for (file, open) in [("tutorial-inicio.png", false), ("tutorial-designer.png", true)] {
        let state = crate::state::shared(crate::document::Document::new());
        let mut ide = crate::app::build(state.clone());
        ide.ui.services_mut().text = Some(Box::new(renderer.text_service()));
        if let Some(cb) = ide.ui.control_mut(ide.form) {
            cb.set_size(1280.0, 800.0);
        }
        if open {
            crate::actions::open_project(&mut ide.ui, &state, &ide.ids, &project);
            let mut st = state.borrow_mut();
            let button = st.doc.tree().into_iter().map(|(id, _)| id).find(|&id| st.doc.ui.name(id) == Some("btnSaudar"));
            st.doc.select(button);
        }
        ide.ui.layout();
        crate::app::refresh(&mut ide.ui, &ide.state, &ide.ids);
        ide.ui.layout();
        let background = ide.ui.theme().color("background");
        let (ui, form) = (&mut ide.ui, ide.form);
        if let Some(png) = renderer.render_png(1280, 800, 1.0, background, |c| ui.paint(form, c)) {
            std::fs::write(dir.join(file), png)?;
        }
    }
    // O app rodando, com um nome digitado e a saudação.
    let json = std::fs::read_to_string(root.join("examples/OlaNome/forms/principal.json"))?;
    let mut ui = new_document_ui(false);
    ui.set_design_mode(false);
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    aylis_project::install_assets(&mut ui, &aylis_project::Files::Dir(root.join("examples/OlaNome")));
    let form = aylis_json::load(&mut ui, &json, None).map_err(|e| std::io::Error::other(e.to_string()))?;
    for (path, text) in [("frmPrincipal.edtNome", "Maria"), ("frmPrincipal.lblResposta", "Olá, Maria!")] {
        if let Some(id) = ui.find_path(path) {
            let _ = ui.set_prop(id, "text", text);
        }
    }
    ui.layout();
    let (w, h) = ui.control(form).map_or((420.0, 260.0), |cb| (cb.width(), cb.height()));
    let background = ui.theme().color("background");
    if let Some(png) = renderer.render_png(w as u32, h as u32, 1.0, background, |c| ui.paint(form, c)) {
        std::fs::write(dir.join("tutorial-app.png"), png)?;
    }
    // O componente do tutorial: o botão com três cliques, num form claro e num escuro.
    for (file, dark) in [("tutorial-componente.png", false), ("tutorial-componente-escuro.png", true)] {
        let mut ui = new_document_ui(dark);
        ui.set_design_mode(false);
        ui.services_mut().text = Some(Box::new(renderer.text_service()));
        counter_button::register(&mut ui);
        let form = ui.add_root(aylis_controls::Form::new("frmTeste", 260.0, 84.0));
        let _ = ui.set_prop(form, "padding", 20.0);
        if let Ok(button) = ui.create("CounterButton", Some(form)) {
            let _ = ui.set_prop(button, "align", "client");
            for _ in 0..3 {
                ui.click(button);
            }
        }
        let _ = ui.show(form);
        ui.layout();
        let background = ui.theme().color("background");
        if let Some(png) = renderer.render_png(260, 84, 1.0, background, |c| ui.paint(form, c)) {
            std::fs::write(dir.join(file), png)?;
        }
    }
    let _ = std::fs::remove_dir_all(&config);
    Ok(())
}

/// O componente do tutorial (o pacote de exemplo), compilado aqui para a imagem dele sair do
/// código de verdade.
#[path = "../../../examples/pacotes/BotaoContador/src/lib.rs"]
mod counter_button;

/// Troca cada `<!-- incluir: caminho -->` de um guia pelo arquivo (do repositório) num bloco
/// de código, sem os testes: o código do tutorial é o do exemplo, que compila e é testado.
/// Para que serve cada classe: o primeiro parágrafo do comentário de documentação (`///`) do
/// tipo dela no código, achado pela lista de classes da fachada (`Image` é o `ImageView`).
/// Fica só o texto: os links viram nome e as comparações com outras bibliotecas saem.
fn source_descriptions(root: &Path) -> std::collections::HashMap<String, String> {
    let types = facade_types(root);
    // (crate, tipo) → comentário, de todos os fontes dos crates.
    let mut docs: std::collections::HashMap<(String, String), String> = std::collections::HashMap::new();
    let mut stack = vec![root.join("crates")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !matches!(path.file_name().and_then(|n| n.to_str()), Some("target" | "tests" | "examples" | "benches")) {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            // O crate do arquivo (`crates/<crate>/src/...`).
            let krate = path.strip_prefix(root.join("crates")).ok().and_then(|p| p.components().next()).map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                let Some(rest) = line.strip_prefix("pub struct ") else { continue };
                let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if docs.contains_key(&(krate.clone(), name.clone())) {
                    continue;
                }
                // As linhas `///` logo acima (pulando os atributos), na ordem.
                let mut doc = Vec::new();
                for prev in lines[..i].iter().rev() {
                    let prev = prev.trim();
                    if prev.starts_with("#[") {
                        continue;
                    }
                    match prev.strip_prefix("///") {
                        Some(d) => doc.push(d.trim()),
                        None => break,
                    }
                }
                doc.reverse();
                let paragraph: Vec<&str> = doc.into_iter().take_while(|l| !l.is_empty()).collect();
                if !paragraph.is_empty() {
                    docs.insert((krate.clone(), name), clean_description(&paragraph.join(" ")));
                }
            }
        }
    }
    // O tipo no crate de onde a classe vem (o `aylis-controls` junta os `aylis-controls-*`): um
    // `Layout` do Markdown ou um `Frame` de vídeo têm o mesmo nome de outra coisa.
    types
        .into_iter()
        .filter_map(|(class, krate, ty)| {
            let found = docs.iter().find(|((k, t), d)| *t == ty && k.starts_with(&krate) && !d.is_empty()).map(|(_, d)| d.clone());
            found.map(|d| (class, d))
        })
        .collect()
}

/// Classe → (crate, tipo), pela lista de classes da fachada: `Ellipse:
/// aylis_controls::shapes::Ellipse => ...` dá `aylis-controls` e `Ellipse`.
fn facade_types(root: &Path) -> Vec<(String, String, String)> {
    let facade = std::fs::read_to_string(root.join("crates/aylis/src/lib.rs")).unwrap_or_default();
    let mut types: Vec<(String, String, String)> = Vec::new();
    for line in facade.lines() {
        let line = line.trim();
        let line = if line.starts_with("#[") { line.split_once("] ").map_or(line, |(_, r)| r) } else { line };
        if let Some((class, rest)) = line.split_once(": ").filter(|(c, r)| c.chars().all(char::is_alphanumeric) && r.contains(" => \"")) {
            let path = rest.split(" => ").next().unwrap_or_default();
            types.push((class.to_string(), path.split("::").next().unwrap_or_default().replace('_', "-"), path.rsplit("::").next().unwrap_or(path).to_string()));
        } else if let Some(path) = line.split_once("register_class::<").map(|(_, r)| r.split('>').next().unwrap_or_default()) {
            let ty = path.rsplit("::").next().unwrap_or(path).to_string();
            types.push((ty.clone(), path.split("::").next().unwrap_or_default().replace('_', "-"), ty));
        }
    }
    types
}

/// As propriedades sem campo do mesmo nome: (tipo, propriedade) ← (tipo, campo) de onde vem o
/// texto. As cores, a fonte, o arrasto e os textos raros do `ControlBase` ficam em estruturas
/// próprias, e o `translate` (traduzir os textos) é o campo `translatable`.
const PROP_FIELDS: &[(&str, &str, &str, &str)] = &[
    ("ControlBase", "fill", "ColorOverride", "fill"),
    ("ControlBase", "border_color", "ColorOverride", "border"),
    ("ControlBase", "text_color", "ColorOverride", "text"),
    ("ControlBase", "accent_color", "ColorOverride", "accent"),
    ("ControlBase", "success_color", "ColorOverride", "success"),
    ("ControlBase", "warning_color", "ColorOverride", "warning"),
    ("ControlBase", "danger_color", "ColorOverride", "danger"),
    ("ControlBase", "font_family", "FontOverride", "family"),
    ("ControlBase", "effect_invert", "Effects", "invert"),
    ("ControlBase", "effect_grayscale", "Effects", "grayscale"),
    ("ControlBase", "effect_sepia", "Effects", "sepia"),
    ("ControlBase", "effect_brightness", "Effects", "brightness"),
    ("ControlBase", "effect_contrast", "Effects", "contrast"),
    ("ControlBase", "effect_saturation", "Effects", "saturation"),
    ("ControlBase", "effect_hue", "Effects", "hue"),
    ("ControlBase", "effect_blur", "Effects", "blur"),
    ("ControlBase", "font_size", "FontOverride", "size"),
    ("ControlBase", "font_weight", "FontOverride", "weight"),
    ("ControlBase", "font_italic", "FontOverride", "italic"),
    ("ControlBase", "font_underline", "FontOverride", "underline"),
    ("ControlBase", "font_strikeout", "FontOverride", "strikeout"),
    ("ControlBase", "drag_data", "DragDecl", "data"),
    ("ControlBase", "drag_label", "DragDecl", "label"),
    ("ControlBase", "drag_image", "DragDecl", "image"),
    ("ControlBase", "drop_types", "DragDecl", "drop_types"),
    ("ControlBase", "tag_string", "RareTexts", "tag_string"),
    ("ControlBase", "accessible_name", "RareTexts", "accessible_name"),
    ("ControlBase", "hover_card", "RareTexts", "hover_card"),
    ("ControlBase", "hover_delay", "RareTexts", "hover_delay"),
    ("ControlBase", "translate_x", "ControlBase", "translate"),
    ("ControlBase", "translate_y", "ControlBase", "translate"),
    ("ControlBase", "zoom_x", "ControlBase", "zoom"),
    ("ControlBase", "zoom_y", "ControlBase", "zoom"),
    ("ControlBase", "zoom_origin_x", "ControlBase", "zoom_origin"),
    ("ControlBase", "zoom_origin_y", "ControlBase", "zoom_origin"),
    ("ControlBase", "translate", "ControlBase", "translatable"),
    ("Field", "type", "Field", "field_type"),
    ("ClientDataSet", "active", "ClientDataSet", "wants_open"),
];

/// O que cada propriedade faz: o primeiro parágrafo do comentário `///` do campo, no tipo de
/// cada camada da classe (o `Panel` herda o `radius` do `Rectangle`) e no `ControlBase`. É o texto
/// da coluna "O que faz" das páginas e do `component_docs` do MCP (decidido com o autor em 11/11:
/// a explicação fica na documentação, tirada do código, e o MCP a devolve sob demanda; só o
/// essencial, para não pesar no contexto).
pub fn source_field_docs(root: &Path) -> std::collections::HashMap<String, std::collections::HashMap<String, String>> {
    let mut out: std::collections::HashMap<String, std::collections::HashMap<String, String>> = std::collections::HashMap::new();
    // Tipo → tipo de onde vêm os campos: a classe da fachada com outro nome (`Image` é o
    // `ImageView`), o tipo que só embrulha outro (`FloatAnimation(pub PropertyAnimation)`) e o
    // feito por macro (`rotating!(Motor, ...)`, com o `pub struct $name {` dentro dela).
    let mut aliases: Vec<(String, String)> = facade_types(root).into_iter().filter(|(class, _, ty)| class != ty).map(|(class, _, ty)| (class, ty)).collect();
    let mut stack = vec![root.join("crates")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !matches!(path.file_name().and_then(|n| n.to_str()), Some("target" | "tests" | "examples" | "benches")) {
                    stack.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let lines: Vec<&str> = text.lines().collect();
            let mut i = 0;
            // As macros deste arquivo que declaram um tipo (`pub struct $name {`).
            let mut macro_name = String::new();
            let mut struct_macros: Vec<String> = Vec::new();
            while i < lines.len() {
                if let Some(m) = lines[i].strip_prefix("macro_rules! ") {
                    macro_name = m.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                }
                if let Some((ty, inner)) = lines[i].strip_prefix("pub struct ").and_then(|r| r.trim_end().strip_suffix(");")).and_then(|r| r.split_once("(pub ")) {
                    aliases.push((ty.to_string(), inner.rsplit("::").next().unwrap_or(inner).to_string()));
                }
                if let Some((m, args)) = lines[i].split_once("!(").filter(|(m, _)| struct_macros.iter().any(|s| s == m)) {
                    aliases.push((args.split(',').next().unwrap_or_default().trim().to_string(), format!("{m}!")));
                }
                // O tipo público, o de macro (pelo nome dela) e os textos raros do `ControlBase`
                // (privados, citados no `PROP_FIELDS`).
                let declared = lines[i]
                    .strip_prefix("pub struct ")
                    .map(|r| r.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>())
                    .or_else(|| lines[i].trim_start().strip_prefix("pub struct $").filter(|_| !macro_name.is_empty()).map(|_| format!("{macro_name}!")))
                    .or_else(|| lines[i].strip_prefix("struct RareTexts").map(|_| "RareTexts".to_string()));
                let Some(name) = declared.filter(|_| lines[i].trim_end().ends_with('{')) else {
                    i += 1;
                    continue;
                };
                if name.ends_with('!') {
                    struct_macros.push(macro_name.clone());
                }
                let fields = out.entry(name).or_default();
                let mut doc: Vec<&str> = Vec::new();
                i += 1;
                while i < lines.len() && lines[i].trim() != "}" {
                    let line = lines[i].trim();
                    if let Some(d) = line.strip_prefix("///") {
                        doc.push(d.trim());
                    } else if line.starts_with("#[") {
                        // atributo: o comentário continua valendo para o campo de baixo
                    } else {
                        let field = line.strip_prefix("pub ").or_else(|| line.strip_prefix("pub(crate) ")).unwrap_or(line);
                        if let Some((name, _)) = field.split_once(':').filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_')) {
                            let paragraph: Vec<&str> = doc.iter().copied().take_while(|l| !l.is_empty()).collect();
                            if !paragraph.is_empty() && !fields.contains_key(name) {
                                // Como está no código (a limpeza das descrições de classe tiraria
                                // os colchetes de `[a, b, c, d]`); só os links de documentação saem.
                                fields.insert(name.to_string(), paragraph.join(" ").replace("[`", "`").replace("`]", "`"));
                            }
                        }
                        doc.clear();
                    }
                    i += 1;
                }
            }
        }
    }
    for (alias, target) in aliases {
        if let Some(fields) = out.get(&target).cloned() {
            out.entry(alias).or_default().extend(fields);
        }
    }
    for (ty, prop, from, field) in PROP_FIELDS {
        if let Some(doc) = out.get(*from).and_then(|f| f.get(*field)).cloned() {
            out.entry(ty.to_string()).or_default().insert(prop.to_string(), doc);
        }
    }
    out
}

/// O texto de cada propriedade da classe `class` (com as camadas de dentro, `layers`, e o
/// `ControlBase` dos controles visuais).
fn prop_docs_of(field_docs: &std::collections::HashMap<String, std::collections::HashMap<String, String>>, layers: &[&str], visual: bool) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let chain = layers.iter().copied().chain(visual.then_some("ControlBase"));
    for layer in chain {
        for (prop, doc) in field_docs.get(layer).into_iter().flatten() {
            out.entry(prop.clone()).or_insert_with(|| doc.clone());
        }
    }
    out
}

/// O comentário do código como texto da página: `[`X`](link)` e `[`X`]` viram `X`, os parênteses
/// que comparam com outra ferramenta (`(como o `TTreeView`)`) e o "Veja o módulo" saem.
fn clean_description(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    // Links: `[texto](destino)` → texto; `[texto]` → texto.
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find(']') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        out.push_str(&after[..end]);
        rest = &after[end + 1..];
        if rest.starts_with('(') {
            rest = rest.find(')').map_or("", |close| &rest[close + 1..]);
        }
    }
    out.push_str(rest);
    // Parênteses com comparações de outras bibliotecas.
    let mut cleaned = String::new();
    let mut rest = out.as_str();
    while let Some(open) = rest.find(" (") {
        let Some(close) = rest[open..].find(')').map(|c| open + c) else { break };
        let inside = &rest[open + 2..close];
        let foreign = inside.contains("FMX") || inside.contains("Delphi") || inside.contains("VCL") || inside.split('`').skip(1).step_by(2).any(|code| code.len() > 1 && code.starts_with('T') && code.chars().nth(1).is_some_and(char::is_uppercase));
        cleaned.push_str(&rest[..open]);
        if !foreign {
            cleaned.push_str(&rest[open..=close]);
        }
        rest = &rest[close + 1..];
    }
    cleaned.push_str(rest);
    // E fora de parênteses: ", como o `TLottieAnimation`" (com ou sem "do FMX").
    let mut cleaned = cleaned;
    for lead in [", como o `T", ", como a `T", " como o `T"] {
        while let Some(at) = cleaned.find(lead) {
            let code_start = at + lead.len() - 1;
            let Some(end) = cleaned[code_start + 1..].find('`').map(|e| code_start + 1 + e + 1) else { break };
            let tail = if cleaned[end..].starts_with(" do FMX") { end + " do FMX".len() } else { end };
            cleaned.replace_range(at..tail, "");
        }
    }
    let cleaned = cleaned.replace("Veja o módulo.", "").replace("Veja o módulo", "");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ").replace(" .", ".").replace(" ,", ",")
}

fn include_sources(text: &str, root: &Path) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let path = line.trim().strip_prefix("<!-- incluir:").and_then(|r| r.strip_suffix("-->")).map(str::trim);
        let Some(source) = path.and_then(|p| std::fs::read_to_string(root.join(p)).ok()) else {
            out.push_str(line);
            continue;
        };
        let code = source.split("\n#[cfg(test)]").next().unwrap_or_default().trim_end();
        let lang = if path.is_some_and(|p| p.ends_with(".toml")) { "toml" } else if path.is_some_and(|p| p.ends_with(".json")) { "json" } else { "rust" };
        let _ = writeln!(out, "```{lang}\n{code}\n```");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usage_header_gives_classes_title_and_text() {
        let code = "//! # RadioButton, Panel: Mostrar os campos\n//!\n//! Os botões se\n//! excluem.\n//!\n//! Outro.\n\nuse aylis::prelude::*;\n\n/// O estado do form: cada janela aberta dele tem o seu (`self.data`).\n#[derive(Default)]\npub struct Data {}\n\nimpl FrmX {}\n";
        let example = parse_usage(code, "{}\n").expect("cabeçalho válido");
        assert_eq!(example.classes, ["RadioButton", "Panel"]);
        assert_eq!(example.title, "Mostrar os campos");
        assert_eq!(example.paragraphs, ["Os botões se excluem.", "Outro."]);
        assert_eq!(example.code, "use aylis::prelude::*;\n\nimpl FrmX {}");
        let page = usage_section(&example);
        assert!(page.starts_with("## Exemplo: Mostrar os campos\n\nOs botões se excluem.\n\nOutro.\n\nO form:"), "{page}");
        // Sem o cabeçalho, não é exemplo.
        assert_eq!(parse_usage("use aylis::prelude::*;\n", "{}"), None);
    }

    #[test]
    fn every_usage_example_of_the_repository_names_registered_classes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let usage = usage_examples(&root);
        assert!(usage.len() >= 50, "as classes com exemplo em examples/DocsUsage: {}", usage.len());
        let ui = new_document_ui(false);
        for class in usage.keys() {
            assert!(ui.registry().iter().any(|c| c.name == class), "{class} não é classe registrada");
        }
    }
}
