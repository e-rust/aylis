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
const PRIVATE_GUIDES: &[&str] = &["historico-decisoes.md", "testes-em-dispositivos.md", "roteiro-de-conferencia.md", "proposta-llm-ci.md", "plano.md", "ajustes-pendentes.md", "gpu-por-monitor.md", "testes-do-banco.md", "levantamento-dos-testes.md", "versoes.md"];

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
    ("ComboBox", "Lista suspensa: mostra a opção escolhida e abre a lista para trocar. Os itens vêm da lista `items`."),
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
        PropKind::List => "lista de textos (`[\"a\", \"b\"]`)".into(),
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
    ("on_error", "algo falhou, com o motivo (para mostrar ou registrar)"),
    ("on_first_show", "a página apareceu pela primeira vez, antes do `on_show`: a hora de montar o conteúdo pesado"),
    ("on_moved", "a divisória foi solta (ou andou pelo teclado), com o tamanho final"),
    ("on_collapse", "o painel foi recolhido ou reaberto pelo usuário"),
    ("on_progress", "o andamento mudou"),
    ("on_model", "um modelo ficou pronto, foi baixado ou apagado"),
    ("on_models", "a resposta da lista de modelos já baixados"),
    ("on_partial", "um pedaço da resposta chegou, antes do fim"),
    ("on_level", "o volume do som ouvido mudou"),
    ("on_add_word", "o usuário escolheu \"Adicionar ao dicionário\", com a palavra (o app grava onde quiser)"),
    (
        "on_server_query",
        "o dataset pede ao backend os registros (o filtro, a ordem e a página que a tela quer), em vez de filtrar na tela: o handler responde com as linhas (veja o guia [Gravar as alterações](../guias/gravar-alteracoes.md))",
    ),
];

/// O exemplo escrito à mão, quando o geral não ensina: o do player somava "!" ao `file` dentro do
/// `on_ready`, abria um arquivo inexistente e entrava num laço de `on_error`.
fn class_example(class: &str, event: &str, field: &str) -> Option<String> {
    match (class, event) {
        ("VideoPlayer" | "MediaPlayer", "on_ready") => Some(format!(
            "        // O arquivo abriu: a duração já vale.\n        let duration = self.{field}.duration(ui);\n        println!(\"{{duration:.1}} s\");\n        self.{field}.play(ui);\n"
        )),
        _ => None,
    }
}

/// O "Quando" de um evento que numa classe é outra coisa (o `on_click` do ícone da bandeja não
/// vem do Enter nem do Espaço). Vale antes do [`EVENT_NOTES`].
const CLASS_EVENT_NOTES: &[(&str, &str, &str)] = &[
    // Os de mídia, desenho e animação.
    ("MediaPlayer", "on_ready", "o arquivo abriu: a duração já vale e o `play` começa na hora"),
    ("MediaPlayer", "on_end", "tocou até o fim (com `looping`, não chega)"),
    ("MediaPlayer", "on_error", "o arquivo não abriu ou parou no meio, com o motivo"),
    ("MediaPlayer", "on_audio_focus_change", "outro app tomou ou devolveu a vez do som, ou o fone saiu (com `audio_focus`)"),
    ("VideoPlayer", "on_ready", "o arquivo abriu: o primeiro quadro está à mostra, e a duração e o tamanho já valem"),
    ("VideoPlayer", "on_end", "tocou até o fim, mesmo escondido (com `looping`, não chega)"),
    ("VideoPlayer", "on_error", "o arquivo não abriu ou parou no meio, com o motivo (que também aparece no controle)"),
    ("VideoPlayer", "on_frame", "um quadro novo foi mostrado, com o tempo dele em segundos: dezenas por segundo, só trabalho leve"),
    ("VideoPlayer", "on_audio_focus_change", "outro app tomou ou devolveu a vez do som, ou o fone saiu (com `audio_focus`)"),
    ("Playlist", "on_track_change", "a faixa mudou, com o índice dela (-1: a lista acabou ou foi parada)"),
    ("Playlist", "on_error", "uma faixa não abriu, com o motivo: a lista segue para a próxima"),
    ("MediaSession", "on_command", "um botão dos controles do sistema (o fone, a tela de bloqueio, as teclas de mídia), com o nome do comando"),
    ("MediaSession", "on_seek", "o usuário arrastou a posição nos controles do sistema, com os segundos"),
    ("MediaInfo", "on_loaded", "a leitura do `source` terminou: o título, o artista, a duração e a capa já valem"),
    ("MediaInfo", "on_probe", "o `probe` de um arquivo terminou, com os dados dele"),
    ("MediaInfo", "on_error", "o arquivo não pôde ser lido, com o motivo"),
    ("CameraView", "on_ready", "a câmera abriu: a imagem começou a chegar"),
    ("CameraView", "on_photo", "a foto foi gravada, com o caminho dela"),
    ("CameraView", "on_recorded", "a gravação do vídeo terminou, com o caminho do arquivo"),
    ("CameraView", "on_error", "a câmera não abriu (a permissão, outro app usando) ou a gravação falhou, com o motivo"),
    ("Microphone", "on_devices_changed", "um microfone entrou ou saiu, ou o padrão mudou"),
    ("Microphone", "on_others_change", "mudaram os outros apps que usam o microfone, em JSON"),
    ("Microphone", "on_error", "o microfone não abriu (a permissão, o aparelho saiu), com o motivo"),
    ("AudioOutput", "on_devices_changed", "uma saída de som entrou ou saiu (um fone conectou), ou a padrão mudou"),
    ("AudioLevels", "on_levels_change", "o volume de algum app ou aparelho mudou no mixer do sistema"),
    ("AudioLevels", "on_mute_change", "um app ou aparelho ficou mudo ou voltou a ter som"),
    ("ScreenCapture", "on_start", "a captura começou, com o código que a repete sem perguntar de novo (vazio onde não há)"),
    ("ScreenCapture", "on_stop", "a captura parou (pelo `stop` ou pelo usuário, na barra do sistema)"),
    ("ScreenCapture", "on_error", "a captura não começou ou caiu, com o motivo"),
    ("VideoPacketDecoder", "on_start", "o primeiro quadro foi decodificado"),
    ("VideoPacketDecoder", "on_keyframe_needed", "a imagem se perdeu: peça um quadro inteiro a quem manda o vídeo"),
    ("VideoPacketDecoder", "on_error", "os pacotes não puderam ser decodificados, com o motivo"),
    ("SeekBar", "on_seek", "o usuário soltou o arraste ou andou pelo teclado, com os segundos escolhidos: busque no player aqui"),
    ("Waveform", "on_seek", "o usuário soltou o arraste ou andou pelo teclado, com os segundos escolhidos, se a posição mudou"),
    ("MediaCard", "on_select", "a caixa do canto foi clicada, ou Espaço com o foco: marcar é do app, pelo `selected`"),
    ("MediaCard", "on_context", "o botão direito sobre o cartão, com a posição"),
    ("MediaCard", "on_rename", "o campo do nome foi confirmado (Enter ou sair dele), com o nome novo"),
    ("CropBox", "on_end", "o arraste da seleção terminou, ou uma tecla a mudou, com a seleção"),
    ("CropBox", "on_tap", "um clique no miolo da seleção, sem arrastar"),
    ("Lottie", "on_end", "a animação chegou ao fim, sem o `repeat`: ela para no último quadro"),
    ("Lottie", "on_error", "a `source` não existe no projeto ou não é uma animação Lottie, com o motivo (uma vez por `source`)"),
    ("FloatAnimation", "on_finish", "a animação chegou ao fim, com o valor final já valendo (não na `looping`, na parada nem na volta do gatilho)"),
    ("ColorAnimation", "on_finish", "a animação chegou ao fim, com a cor final já valendo (não na `looping`, na parada nem na volta do gatilho)"),
    ("PaintCanvas", "on_zoom_change", "o Ctrl+roda ou a pinça mudou o zoom (com `zoomable`), com o zoom novo"),
    ("NodeGraph", "on_node_restore", "o desfazer ou o refazer trouxe de volta um nó apagado, com o id dele: o app refaz o que guardava dele"),
    ("TimeAndSales", "on_trade_click", "o clique num negócio, ou Enter com ele escolhido, com o negócio"),
    // Os do aparelho.
    ("Location", "on_change", "chegou uma medida nova, ou o `available` mudou (a permissão negada, o GPS desligado)"),
    ("Location", "on_permission_change", "a situação da permissão mudou (`permission`): o usuário respondeu, ou a trocou nas configurações"),
    ("Battery", "on_change", "a carga (`level`) ou o `charging` mudou"),
    ("Network", "on_change", "a rede mudou: conectou, caiu ou trocou de tipo"),
    ("MotionSensor", "on_change", "chegou uma medida nova do acelerômetro, ou o `available` mudou"),
    ("Compass", "on_change", "o rumo mudou, ou o `available` mudou"),
    ("ProximitySensor", "on_change", "algo chegou perto do aparelho ou se afastou, ou o `available` mudou"),
    ("LightSensor", "on_change", "a luz do ambiente mudou, ou o `available` mudou"),
    ("Screen", "on_change", "um monitor entrou, saiu ou mudou de resolução"),
    ("Screen", "on_transparency_change", "os \"Efeitos de transparência\" do sistema foram ligados ou desligados"),
    ("Screen", "on_capture", "a resposta do `capture_monitor` ou do `capture_system_window`, em JSON"),
    ("Screen", "on_session_change", "a sessão do usuário foi bloqueada ou desbloqueada, conectada ou desconectada"),
    ("Gamepad", "on_button_down", "um botão foi apertado, com o nome dele (`a`, `lb`, `start`, `button_3`)"),
    ("Gamepad", "on_button_up", "um botão foi solto, com o nome dele"),
    ("Gamepad", "on_change", "um analógico, um gatilho ou um eixo mexeu"),
    ("Gamepad", "on_connect", "o controle do `index` conectou (o nome está em `device_name`)"),
    ("Gamepad", "on_disconnect", "o controle do `index` saiu (o nome ainda está em `device_name`)"),
    ("Gamepad", "on_device_change", "qualquer controle entrou ou saiu: a posição (`index`), o nome (`name`) e se conectou (`connected`)"),
    ("Phone", "on_call_state", "o estado das ligações do aparelho mudou (tocando, em curso, nenhuma)"),
    ("BackgroundService", "on_message", "a lógica sem tela mandou uma mensagem (guardada enquanto a tela estava fechada)"),
    ("BackgroundService", "on_timeout", "o sistema encerrou o serviço pelo tempo do tipo dele: o `active` já desligou"),
    ("BackgroundService", "on_error", "o sistema não deixou o serviço subir, com o motivo: o `active` já desligou"),
    ("Bluetooth", "on_found", "a busca achou um aparelho (o endereço, o nome e o sinal)"),
    ("Bluetooth", "on_connected", "a conexão abriu, com o aparelho"),
    ("Bluetooth", "on_disconnected", "a conexão caiu ou foi fechada, com o aparelho"),
    ("Bluetooth", "on_value", "chegou o valor de uma característica (lida, ou avisada pelo aparelho)"),
    ("Bluetooth", "on_written", "a gravação terminou"),
    ("Bluetooth", "on_received", "chegaram dados pela conexão serial"),
    ("Permissions", "on_result", "o usuário respondeu o pedido: cada permissão com a resposta"),
    ("Biometrics", "on_success", "a digital, o rosto ou a senha do aparelho conferiu"),
    ("Biometrics", "on_fail", "não deu para conferir, com o motivo"),
    ("Biometrics", "on_cancel", "o usuário desistiu"),
    ("AppLink", "on_link", "um link do app o abriu (dos `deep_links` do projeto), com o endereço"),
    ("AppLink", "on_shared", "outro app compartilhou um texto ou arquivos com este"),
    ("AppLink", "on_result", "o outro app respondeu ao `request`"),
    ("UrlScheme", "on_link", "um endereço do esquema do app foi aberto, com ele inteiro"),
    ("InputSimulator", "on_ready", "o sistema liberou a simulação: já dá para mandar teclas e o mouse"),
    ("Nfc", "on_tag", "uma etiqueta foi encostada, com o que há nela"),
    ("Nfc", "on_written", "a etiqueta foi gravada"),
    ("PushNotifications", "on_token", "o aparelho foi registrado: o token para mandar ao servidor do app (com o `provider`)"),
    ("PushNotifications", "on_call_token", "o iPhone tem o endereço do push de chamada (outro, além do `token`), para mandar ao servidor do app; vazio: deixou de valer"),
    ("PushNotifications", "on_message", "uma mensagem chegou com o app aberto, com os dados dela"),
    ("PushNotifications", "on_opened", "o usuário tocou na notificação da mensagem, com os dados dela"),
    ("PushTrigger", "on_trigger", "uma mensagem casou com o filtro, com os dados dela"),
    ("PushTrigger", "on_error", "a ação falhou, ou a mensagem veio com dados que não são um objeto JSON"),
    ("WakeAppAction", "on_open", "o app abriu pela ação, com os dados"),
    ("WakeAppAction", "on_button", "um botão da notificação foi tocado, com o id dele"),
    ("WakeAppAction", "on_timeout", "o `timeout` acabou sem resposta, com os dados"),
    ("NotifyAction", "on_click", "a notificação foi tocada, com os dados"),
    ("NotifyAction", "on_button", "um botão da notificação foi tocado, com o id dele"),
    ("NotifyAction", "on_reply", "o usuário respondeu na própria notificação: o botão, o texto e os dados"),
    // Os dos provedores e do que os usa.
    ("WmiQuery", "on_done", "a consulta do `execute_async` terminou, com o número de linhas"),
    ("WmiQuery", "on_event", "chegou um evento do WMI, em JSON"),
    ("HunspellSpellChecker", "on_error", "o dicionário do idioma não foi achado (com os caminhos procurados) ou não abriu; uma vez por idioma"),
    ("Updater", "on_update_available", "o `check` achou uma versão nova: a versão, o endereço, o SHA-256 e o tamanho"),
    ("Updater", "on_no_update", "o `check` respondeu que esta já é a versão mais nova"),
    ("Updater", "on_downloaded", "o instalador baixou e a assinatura conferiu"),
    ("TextRecognizer", "on_recognized", "o texto da imagem foi lido"),
    ("InkRecognizer", "on_recognized", "o texto escrito à mão foi lido"),
    ("BarcodeScanner", "on_scanned", "a leitura da imagem terminou, com os códigos achados"),
    ("CodeScanner", "on_scanned", "a tela do sistema leu um código"),
    ("DocumentScanner", "on_scanned", "o usuário terminou de digitalizar, com as páginas"),
    ("FaceDetector", "on_detected", "a análise da imagem terminou, com os rostos achados"),
    ("FaceMeshDetector", "on_detected", "a análise da imagem terminou, com as malhas dos rostos"),
    ("ObjectDetector", "on_detected", "a análise da imagem terminou, com os objetos achados"),
    ("PoseDetector", "on_detected", "a análise da imagem terminou, com a pose do corpo"),
    ("ImageLabeler", "on_labeled", "a análise da imagem terminou, com o que há nela"),
    ("SelfieSegmenter", "on_segmented", "a pessoa foi separada do fundo, com a máscara"),
    ("SubjectSegmenter", "on_segmented", "os assuntos foram separados do fundo, com as máscaras"),
    ("LanguageIdentifier", "on_identified", "a língua do texto foi identificada"),
    ("Translator", "on_translated", "a tradução ficou pronta"),
    ("SmartReply", "on_suggested", "as respostas sugeridas ficaram prontas"),
    ("EntityExtractor", "on_extracted", "os endereços, datas, telefones e outros dados do texto foram achados"),
    ("LanguageModel", "on_answer", "a resposta inteira ficou pronta"),
    ("LanguageAgent", "on_answer", "a resposta inteira ficou pronta"),
    ("DecisionModel", "on_decided", "a decisão ficou pronta"),
    ("ImageDescriber", "on_text", "a descrição da imagem ficou pronta"),
    ("TextSummarizer", "on_text", "o resumo ficou pronto"),
    ("TextProofreader", "on_text", "o texto corrigido ficou pronto"),
    ("TextRewriter", "on_text", "o texto reescrito ficou pronto"),
    ("SpeechRecognizer", "on_speech", "a frase inteira foi reconhecida"),
    ("SpeechTranslator", "on_speech", "a frase inteira foi reconhecida e traduzida"),
    ("SpeechSynthesizer", "on_spoken", "a fala acabou"),
    ("SpeechSynthesizer", "on_voices", "a resposta da lista de vozes da língua"),
    ("TextEmbedder", "on_embedded", "o vetor do texto ficou pronto"),
    ("HttpClient", "on_response", "a resposta chegou inteira (também a de erro do servidor: confira o status)"),
    ("HttpClient", "on_error", "o pedido não chegou ao servidor ou a resposta não veio (sem rede, o prazo), com o motivo"),
    ("EventStreamClient", "on_open", "o servidor aceitou a conexão"),
    ("EventStreamClient", "on_event", "chegou um evento do servidor"),
    ("WebSocketClient", "on_open", "a conexão abriu"),
    ("WebSocketClient", "on_message", "chegou uma mensagem de texto"),
    ("WebSocketClient", "on_binary", "chegou uma mensagem binária"),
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
        let when = event_note(class, e.name).unwrap_or("—");
        let _ = writeln!(s, "| `{}` | {when} | {label} | {question} |", e.name);
    }
    s
}

/// O "Quando" de um evento: o da classe ou o comum.
fn event_note(class: &str, event: &str) -> Option<&'static str> {
    CLASS_EVENT_NOTES
        .iter()
        .find(|(c, n, _)| *c == class && *n == event)
        .map(|(_, _, w)| *w)
        .or_else(|| EVENT_NOTES.iter().find(|(n, _)| *n == event).map(|(_, w)| *w))
}

/// As propriedades que só existem com o app rodando (a `latitude` da `Location`, o `token` do
/// push): fora do Object Inspector e do form, mas são o que o código lê.
fn runtime_table(props: &[&PropInfo], docs: &std::collections::HashMap<String, String>) -> String {
    let mut s = String::from("### Em execução\n\nO código lê estas; elas não aparecem no Object Inspector nem vão para o form.\n\n| Propriedade | Tipo | O que diz |\n|---|---|---|\n");
    for p in props {
        let what = docs.get(p.name).map_or(String::new(), |d| d.replace('|', "\\|"));
        let _ = writeln!(s, "| `{}` | {} | {what} |", p.name, kind_text(p.kind));
    }
    s.push('\n');
    s
}

/// As propriedades que o usuário vê e muda, na ordem em que servem de exemplo. As outras (a
/// `dead_zone` do `Joystick`, as `diagonals` do `DirectionPad`) são ajustes do form: somar 10 a
/// uma zona de 0 a 1 ou trocar as diagonais a cada aperto não faz sentido.
const EXAMPLE_PROPS: &[&str] = &["text", "caption", "title", "value", "checked", "position", "item_index", "tab_index", "page", "step", "open", "expanded", "source"];

/// O tipo do valor que o evento traz, para o handler do exemplo (`valor: String`); os outros
/// eventos o exemplo só recebe.
fn event_value(event: Option<&PropInfo>) -> Option<&'static str> {
    event.map(|e| e.rust_type).filter(|t| matches!(*t, "String" | "bool" | "i64" | "f64" | "f32"))
}

/// O corpo do handler de exemplo: usa o valor que o evento traz (`value`), lê o que o componente
/// conta em execução (até três valores) ou muda uma propriedade que o usuário vê
/// ([`EXAMPLE_PROPS`]). Nunca liga nem desliga o componente (o exemplo da `Location` a desligava a
/// cada medida) nem muda a propriedade dentro do próprio `on_change`.
fn example_body(field: &str, event: &str, value: bool, own_props: &[&PropInfo], runtime: &[&PropInfo]) -> String {
    if value {
        return "        println!(\"{valor}\");\n".into();
    }
    let simple = |p: &&&PropInfo| matches!(p.kind, PropKind::String | PropKind::Bool | PropKind::Float | PropKind::Int);
    let mut s = String::new();
    let read: Vec<&str> = runtime.iter().filter(simple).take(3).map(|p| p.name).collect();
    if !read.is_empty() {
        for name in &read {
            let _ = writeln!(s, "        let {name} = self.{field}.{name}(ui);");
        }
        let shown = read.iter().map(|n| format!("{n}: {{{n}}}")).collect::<Vec<_>>().join(", ");
        let _ = writeln!(s, "        println!(\"{shown}\");");
        return s;
    }
    let Some(p) = EXAMPLE_PROPS.iter().find_map(|name| own_props.iter().filter(simple).find(|p| p.name == *name)) else {
        let _ = writeln!(s, "        println!(\"{field}: {event}\");");
        return s;
    };
    // Lê e grava pelo componente tipado (o tipo do valor é o da propriedade).
    let _ = writeln!(s, "        let atual = self.{field}.{}(ui);", p.name);
    if event == "on_change" || p.name == "source" {
        s.push_str("        println!(\"{atual}\");\n");
        return s;
    }
    let novo = match p.kind {
        PropKind::Bool => "!atual",
        PropKind::Float => "atual + 1.0",
        PropKind::Int => "atual + 1",
        _ => "format!(\"{atual}!\")",
    };
    let _ = writeln!(s, "        self.{field}.set_{}(ui, {novo});", p.name);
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
    let classes: Vec<_> = ui.registry().iter().copied().collect();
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
        let runtime: Vec<&PropInfo> = props.iter().filter(|p| p.runtime && p.kind != PropKind::Event && !(*is_visual && common.contains(&p.name))).collect();
        if !runtime.is_empty() {
            s.push_str(&runtime_table(&runtime, &prop_docs));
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
        let value = event_value(events.first().copied());
        let body = class_example(name, event, &field).unwrap_or_else(|| example_body(&field, event, value.is_some(), &own_props, &runtime));
        let (sender, param) = match value {
            Some(t) => (format!("crate::generated::{name}"), format!("valor: {t}")),
            None => ("ComponentId".to_string(), "_args: &EventArgs".to_string()),
        };
        let ui_name = if body.contains("(ui") { "ui" } else { "_ui" };
        let _ = writeln!(s, "    pub fn {handler}(&mut self, {ui_name}: &mut Ui, _sender: {sender}, {param}) {{");
        s.push_str(&body);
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

/// As propriedades só de leitura cujo método não tem o nome delas nem um comentário: o que dizem.
const PROP_NOTES: &[(&str, &str, &str)] = &[
    ("ApiServer", "running", "O servidor está no ar."),
    ("AudioLevels", "levels", "Os aparelhos de som e o volume de cada um agora, em JSON. No código, o `AudioLevels::list` devolve a lista com o tipo."),
    ("AudioOutput", "default_device", "O nome da saída de som padrão do sistema."),
    ("AudioOutput", "devices", "Os nomes das saídas de som ligadas agora."),
    ("Bluetooth", "available", "O aparelho tem Bluetooth e ele está ligado."),
    ("Bluetooth", "last_characteristic", "A característica do último valor recebido."),
    ("Bluetooth", "last_device", "O aparelho do último valor recebido."),
    ("Bluetooth", "last_text", "O último valor recebido, como texto."),
    ("Bluetooth", "last_value", "O último valor recebido, em hexadecimal (`0A1B`)."),
    ("Bluetooth", "scanning", "A procura por aparelhos está ligada."),
    ("CandleChart", "drawings", "Os desenhos feitos sobre o gráfico (linhas, retas, Fibonacci), em JSON: grave este texto e devolva-o para mostrá-los de novo."),
    ("CheckBox", "state", "O estado de agora: desmarcada, marcada ou o traço (`allow_grayed`)."),
    ("DataGrid", "top_row", "A primeira linha que aparece, a partir de 0."),
    ("DataRepeater", "scroll_offset", "Quanto a lista está rolada, em pontos."),
    ("InputSimulator", "available", "O sistema deixa simular o teclado e o mouse (Windows, macOS e Linux)."),
    ("Joystick", "x", "A posição na horizontal, de -1 (esquerda) a 1 (direita)."),
    ("Joystick", "y", "A posição na vertical, de -1 (para cima) a 1 (para baixo)."),
    ("KeyboardCapture", "available", "O sistema deixa prender o teclado (Windows e Linux)."),
    ("McpServer", "running", "O servidor está no ar."),
    ("Memo", "sel_length", "Quantas letras estão selecionadas."),
    ("Memo", "sel_text", "O texto selecionado."),
    ("Memo", "suggestions_open", "A lista de sugestões está aberta."),
    ("Nfc", "available", "O aparelho tem NFC e ele está ligado."),
    ("Nfc", "tag_id", "O identificador da última tag encostada, em hexadecimal (`04:A2:1B`)."),
    ("Nfc", "tag_type", "A tecnologia da última tag encostada, como o sistema a informa (`NfcA`, `IsoDep`)."),
    ("Nfc", "writable", "A última tag encostada aceita gravação."),
    ("Nfc", "writing", "Há uma gravação esperando a próxima tag."),
    ("OleObject", "opened", "O objeto está criado e aceita comandos."),
    ("PropertyInspector", "scroll_position", "Quanto a lista está rolada, em pontos."),
    ("ScrollBox", "scroll_position", "Quanto o conteúdo está rolado, em pontos."),
    ("SystemBars", "available", "O sistema deixa mudar as barras (Android, iPhone e navegador)."),
    ("TabStrip", "tabs", "As abas em JSON: o título, o ícone, a dica e se há alteração sem salvar."),
    ("VirtualList", "scroll_offset", "Quanto a lista está rolada, em pontos."),
    ("WmiQuery", "busy", "A consulta está em andamento."),
    ("WmiQuery", "row_count", "Quantas linhas a última consulta trouxe."),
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
    // Os métodos que leem as propriedades calculadas.
    let mut getters: Vec<(String, String, String)> = Vec::new();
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
            getters.extend(getter_docs(&lines));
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
    // O campo do mesmo nome vale mais que o método que o lê.
    for (ty, getter, doc) in getters {
        out.entry(ty).or_default().entry(getter).or_insert(doc);
    }
    for (ty, prop, doc) in PROP_NOTES {
        out.entry(ty.to_string()).or_default().entry(prop.to_string()).or_insert_with(|| doc.to_string());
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

/// Os métodos que leem um valor (`fn latitude(&self) -> f64`) com o primeiro parágrafo do
/// comentário deles: o texto das propriedades calculadas (`computed:`), que não têm campo.
fn getter_docs(lines: &[&str]) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut ty = String::new();
    let mut doc: Vec<&str> = Vec::new();
    for line in lines {
        if let Some(rest) = line.strip_prefix("impl ") {
            // Só o `impl Tipo {`: o de um trait não é da classe.
            ty = rest.trim_end().strip_suffix(" {").filter(|t| t.chars().all(|c| c.is_alphanumeric() || c == '_')).unwrap_or_default().to_string();
        } else if *line == "}" {
            ty.clear();
        }
        let text = line.trim();
        if let Some(d) = text.strip_prefix("///") {
            doc.push(d.trim());
            continue;
        }
        if let Some((name, _)) = text.strip_prefix("pub ").unwrap_or(text).strip_prefix("fn ").filter(|_| !ty.is_empty()).and_then(|r| r.split_once("(&self) -> ")) {
            let paragraph: Vec<&str> = doc.iter().copied().take_while(|l| !l.is_empty()).collect();
            if !paragraph.is_empty() {
                out.push((ty.clone(), name.to_string(), paragraph.join(" ").replace("[`", "`").replace("`]", "`")));
            }
        }
        if !text.starts_with("#[") {
            doc.clear();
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

    /// O exemplo da `Location` desligava a localização a cada medida, e a página não tinha a
    /// `latitude`: o que o código lê aparece, e o exemplo só lê.
    #[test]
    fn the_device_pages_show_what_the_code_reads() {
        let ui = new_document_ui(false);
        let docs = source_field_docs(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
        for (class, read) in [("Location", "latitude"), ("Battery", "level"), ("Gamepad", "left_x"), ("PushNotifications", "token")] {
            let component = (ui.registry().iter().find(|c| c.name == class).unwrap().create)();
            let props = prop_infos_of(component.as_ref());
            let runtime: Vec<&PropInfo> = props.iter().filter(|p| p.runtime && p.kind != PropKind::Event).collect();
            let own: Vec<&PropInfo> = props.iter().filter(|p| !p.runtime && p.kind != PropKind::Event).collect();
            let table = runtime_table(&runtime, &docs[class]);
            assert!(table.contains(&format!("| `{read}` |")), "{class}: {table}");
            for line in table.lines().filter(|l| l.starts_with("| `")) {
                assert!(!line.ends_with("|  |"), "{class}: sem o texto: {line}");
            }
            let body = example_body("X1", "on_change", false, &own, &runtime);
            assert!(!body.contains(".set_"), "{class}: {body}");
        }
    }

    /// O exemplo do `Joystick` somava 10 à zona morta (de 0 a 1), e o do `DirectionPad` trocava as
    /// diagonais a cada aperto: o exemplo usa o que o evento traz ou o que o usuário vê.
    #[test]
    fn the_code_example_makes_sense() {
        let ui = new_document_ui(false);
        let body_of = |class: &str| {
            let component = (ui.registry().iter().find(|c| c.name == class).unwrap().create)();
            let common: Vec<&str> = ControlBase::PROPS.iter().map(|p| p.name).collect();
            let props: Vec<PropInfo> = prop_infos_of(component.as_ref()).into_iter().filter(|p| !common.contains(&p.name)).collect();
            let event = props.iter().find(|p| p.kind == PropKind::Event);
            let runtime: Vec<&PropInfo> = props.iter().filter(|p| p.runtime && p.kind != PropKind::Event).collect();
            let own: Vec<&PropInfo> = props.iter().filter(|p| !p.runtime && p.kind != PropKind::Event).collect();
            example_body("X1", event.map_or("on_show", |e| e.name), event_value(event).is_some(), &own, &runtime)
        };
        let joystick = body_of("Joystick");
        assert!(joystick.contains("self.X1.x(ui)") && joystick.contains("self.X1.y(ui)"), "{joystick}");
        assert_eq!(body_of("DirectionPad"), "        println!(\"{valor}\");\n");
        for class in ui.registry().iter() {
            let body = body_of(class.name);
            for (_, rest) in body.match_indices(".set_").map(|(i, m)| (i, &body[i + m.len()..])) {
                let prop = rest.split('(').next().unwrap_or_default();
                assert!(EXAMPLE_PROPS.contains(&prop), "{}: {body}", class.name);
            }
        }
    }

    /// O exemplo do player abria um arquivo inexistente no próprio `on_ready`.
    #[test]
    fn the_player_example_does_not_change_the_file() {
        for class in ["VideoPlayer", "MediaPlayer"] {
            let body = class_example(class, "on_ready", "X1").unwrap();
            assert!(body.contains("self.X1.duration(ui)") && body.contains("self.X1.play(ui)") && !body.contains("file"), "{body}");
        }
    }

    #[test]
    fn the_media_events_say_when() {
        let ui = new_document_ui(false);
        let common: Vec<&str> = ControlBase::PROPS.iter().map(|p| p.name).collect();
        let drawing = ["Lottie", "FloatAnimation", "ColorAnimation"];
        let mut missing = Vec::new();
        for class in ui.registry().iter().filter(|c| c.category == "Media" || drawing.contains(&c.name)) {
            for p in prop_infos_of((class.create)().as_ref()) {
                if p.kind == PropKind::Event && !common.contains(&p.name) && event_note(class.name, p.name).is_none() {
                    missing.push(format!("{}.{}", class.name, p.name));
                }
            }
        }
        assert!(missing.is_empty(), "eventos sem o \"Quando\" (CLASS_EVENT_NOTES): {missing:?}");
    }

    #[test]
    fn the_device_and_provider_events_say_when() {
        let ui = new_document_ui(false);
        let common: Vec<&str> = ControlBase::PROPS.iter().map(|p| p.name).collect();
        let mut missing = Vec::new();
        for class in ui.registry().iter().filter(|c| matches!(c.category, "Device" | "Providers")) {
            let component = (class.create)();
            for p in prop_infos_of(component.as_ref()) {
                if p.kind == PropKind::Event && !common.contains(&p.name) && event_note(class.name, p.name).is_none() {
                    missing.push(format!("{}.{}", class.name, p.name));
                }
            }
        }
        assert!(missing.is_empty(), "eventos sem o \"Quando\" (CLASS_EVENT_NOTES): {missing:?}");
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
