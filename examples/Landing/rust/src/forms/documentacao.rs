//! Os eventos do form frmDocumentacao: o código é seu. A IDE só acrescenta, no fim do `impl`,
//! os handlers novos (os componentes e o registro ficam em `generated/`).
//!
//! A documentação ocupa a página inteira (o form maximizado), no jeito dos sites de
//! documentação: no topo, a busca e a volta ao site; à esquerda, as seções em árvore (cada uma
//! abre e fecha, com a página aberta marcada); no meio, a trilha, a página e "Anterior" /
//! "Próxima"; à direita, "Nesta página" (os títulos da página, que levam até eles).
//!
//! O conteúdo vem de `assets/docs` (`aylis-tool docs` refaz: os guias de `docs/` e a referência
//! de cada componente); o `indice.json` diz as seções e as páginas. Noutro idioma, o índice e
//! as páginas traduzidas vêm de `assets/docs-i18n/<língua>.json`, que no navegador fica fora do
//! wasm (o `publish.web_on_demand` do projeto) e é baixado só quando a pessoa abre a
//! documentação nesse idioma.

use std::collections::HashMap;
use std::rc::Rc;

use aylis::controls::{TreeNode, TreeView};
use aylis::prelude::*;
use serde_json::Value;

use crate::generated::{FrmDocumentacao, FrmPrincipal};

/// A pasta da documentação, dentro do projeto.
const DOCS: &str = "assets/docs/";

/// Uma página do índice.
#[derive(Clone, Default)]
struct Pagina {
    secao: String,
    titulo: String,
    arquivo: String,
}

/// A documentação traduzida de uma língua (`assets/docs-i18n/<língua>.json`).
struct Traducao {
    /// O `indice.json` traduzido.
    indice: Value,
    /// O Markdown traduzido de cada página (`guias/README.md`).
    paginas: HashMap<String, String>,
}

impl Traducao {
    fn de(bytes: &[u8]) -> Option<Traducao> {
        let mut valor: Value = serde_json::from_slice(bytes).ok()?;
        let paginas = match valor["paginas"].take() {
            Value::Object(m) => m.into_iter().filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect(),
            _ => HashMap::new(),
        };
        Some(Traducao { indice: valor["indice"].take(), paginas })
    }
}

/// O estado do form: cada janela aberta dele tem o seu (`self.data`).
#[derive(Default)]
pub struct Data {
    /// A língua em que a documentação está (`pt`, `en`...) e a tradução dela (nenhuma no
    /// português ou enquanto baixa).
    lingua: String,
    traducao: Option<Rc<Traducao>>,
    /// As seções do índice, na ordem, com as páginas de cada uma.
    secoes: Vec<(String, Vec<Pagina>)>,
    /// Todas as páginas na ordem do índice ("Anterior" e "Próxima" andam por ela).
    ordem: Vec<Pagina>,
    /// O texto de cada página, em minúsculas (a busca olha também dentro), lido na primeira
    /// busca.
    textos: Vec<String>,
    /// Os achados da busca, na ordem da lista.
    achados: Vec<Pagina>,
    /// O que foi buscado (destacado na página aberta pelos achados).
    busca: String,
    /// O texto a destacar na próxima página aberta (só a aberta por um achado da busca).
    destaque: String,
    /// Os títulos da página aberta ("Nesta página"), na ordem da lista.
    titulos: Vec<String>,
    /// O arquivo aberto (para os links relativos).
    atual: String,
    /// As páginas por onde a pessoa passou (o arquivo e o título), para voltar e avançar com
    /// os botões extras do mouse ou Alt+← e Alt+→ (`navegar`), e a posição atual nele.
    historico: Vec<(String, String)>,
    posicao: usize,
    /// `abrir` chamado por `navegar`: não mexe no histórico.
    navegando: bool,
    /// A demonstração ao vivo montada na própria página (sai ao abrir outra).
    demo: Option<ComponentId>,
}

impl FrmDocumentacao {
    pub fn form_show(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let _ = ui.set_prop(self.cbxIdioma.id, "item_index", crate::idioma_atual() as i64);
        self.data.lingua = "pt".into();
        self.montar_indice(ui);
        self.abrir(ui, "guias/README.md", "");
        self.carregar_traducao(ui);
    }

    /// O seletor de idioma: a página toda (e a página principal, ao voltar) no idioma
    /// escolhido, e a documentação traduzida.
    pub fn trocar_idioma(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let Ok(PropValue::Int(i)) = ui.get_prop(self.cbxIdioma.id, "item_index") else { return };
        if crate::trocar_idioma(ui, i.max(0) as usize) {
            if let Some(principal) = FrmPrincipal::components(ui) {
                let _ = ui.set_prop(principal.cbxIdioma.id, "item_index", i);
            }
            self.carregar_traducao(ui);
        }
    }

    /// A documentação na língua atual: no português, a original; noutra, a tradução, baixada
    /// (no navegador) sem prender a tela. Enquanto não chega, fica a que está.
    fn carregar_traducao(&mut self, ui: &mut Ui) {
        let lingua = crate::lingua_atual();
        if lingua == self.data.lingua {
            return;
        }
        self.data.lingua = lingua.clone();
        if lingua == "pt" {
            self.data.traducao = None;
            return self.refazer(ui);
        }
        let form = self.form.id;
        let pedido = ui.load_asset(&format!("assets/docs-i18n/{lingua}.json"));
        ui.spawn_local(form, pedido, move |ui, bytes| {
            let traducao = bytes.as_deref().and_then(Traducao::de).map(Rc::new);
            ui.with_form::<FrmDocumentacao>(form, move |frm, ui| {
                // Trocou de novo enquanto baixava: vale a última.
                if frm.data.lingua == lingua {
                    frm.data.traducao = traducao;
                    frm.refazer(ui);
                }
            });
        });
    }

    /// Depois de trocar de língua: o índice, a busca e a página aberta de novo.
    fn refazer(&mut self, ui: &mut Ui) {
        self.montar_indice(ui);
        self.data.textos.clear();
        let atual = self.data.atual.clone();
        self.data.navegando = true;
        self.abrir(ui, &atual, "");
        self.data.navegando = false;
        if !self.data.busca.is_empty() {
            let busca = EventArgs::Text(self.data.busca.clone());
            self.buscar(ui, self.form.id, &busca);
        }
    }

    /// As seções e a ordem das páginas, do índice da língua atual.
    fn montar_indice(&mut self, ui: &mut Ui) {
        let original;
        let indice: &Value = match &self.data.traducao {
            Some(t) => &t.indice,
            None => {
                original = ler(ui, "indice.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
                &original
            }
        };
        let texto = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        self.data.secoes = indice["secoes"]
            .as_array()
            .map(|s| {
                s.iter()
                    .map(|secao| {
                        let nome = sem_marcas(&texto(secao, "secao"));
                        let paginas = secao["paginas"]
                            .as_array()
                            .map(|p| p.iter().map(|p| Pagina { secao: nome.clone(), titulo: sem_marcas(&texto(p, "titulo")), arquivo: texto(p, "arquivo") }).collect())
                            .unwrap_or_default();
                        (nome, paginas)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.data.ordem = self.data.secoes.iter().flat_map(|(_, p)| p.iter().cloned()).collect();
    }

    /// O texto de uma página na língua atual (a original, se ela não tem tradução).
    fn texto_de(&self, ui: &Ui, arquivo: &str) -> Option<String> {
        self.data.traducao.as_ref().and_then(|t| t.paginas.get(arquivo).cloned()).or_else(|| ler(ui, arquivo))
    }

    /// Mostra a página aberta: a original pelo `source` (as imagens relativas a ela) ou, traduzida
    /// ou com o componente ao vivo no lugar da imagem, pelo `text`.
    fn mostrar_pagina(&mut self, ui: &mut Ui, sem_imagem: bool) {
        let arquivo = self.data.atual.clone();
        let traduzida = self.data.traducao.as_ref().and_then(|t| t.paginas.get(&arquivo).cloned());
        if traduzida.is_none() && !sem_imagem {
            let _ = ui.set_prop(self.mdPagina.id, "text", String::new());
            let _ = ui.set_prop(self.mdPagina.id, "source", format!("{DOCS}{arquivo}"));
            return;
        }
        let texto = traduzida.or_else(|| ler(ui, &arquivo)).unwrap_or_default();
        let texto = if sem_imagem { texto.lines().filter(|l| !(l.starts_with("![") && l.contains("](img/"))).collect::<Vec<_>>().join("\n") } else { texto };
        let pasta = arquivo.rsplit_once('/').map_or("", |(p, _)| p);
        let _ = ui.set_prop(self.mdPagina.id, "source", String::new());
        let _ = ui.set_prop(self.mdPagina.id, "text", imagens_do_projeto(&texto, &format!("{DOCS}{pasta}")));
    }

    /// Abre a página `arquivo` (no título `titulo`, se houver) e acerta o resto da tela: a
    /// árvore (a seção aberta e a página marcada), a trilha, "Nesta página" e os botões.
    fn abrir(&mut self, ui: &mut Ui, arquivo: &str, titulo: &str) {
        if !self.data.navegando {
            let d = &mut self.data;
            // Uma página nova depois de voltar: o "avançar" que havia some, como num navegador.
            d.historico.truncate(if d.historico.is_empty() { 0 } else { d.posicao + 1 });
            if d.historico.last().map(|(a, t)| (a.as_str(), t.as_str())) != Some((arquivo, titulo)) {
                d.historico.push((arquivo.to_string(), titulo.to_string()));
            }
            d.posicao = d.historico.len() - 1;
        }
        self.data.atual = arquivo.to_string();
        // A página de um componente visual: o componente de verdade no lugar da imagem. Das
        // famílias leves, montado aqui mesmo (as classes vêm no wasm da página: veja o
        // `build.rs`); das outras, no navegador, o wasm da família num `<iframe>` (carregado
        // só agora; veja `demo_de`). Sem nenhum dos dois, a imagem.
        if let Some(id) = self.data.demo.take() {
            ui.free(id);
        }
        // O tipo da página vem do original (a linha `**Paleta:**` em português).
        let texto = ler(ui, arquivo);
        let classe = texto.as_deref().and_then(|t| classe_visual(arquivo, t));
        let na_pagina = classe.and_then(|c| aylis::samples::demo(ui, c, self.pnlDemo.id, self.form.id));
        let no_quadro = if na_pagina.is_none() && cfg!(target_arch = "wasm32") { texto.as_deref().and_then(|t| demo_de(arquivo, t)) } else { None };
        let _ = ui.set_prop(self.pnlDemo.id, "visible", na_pagina.is_some() || no_quadro.is_some());
        let _ = ui.set_prop(self.wbDemo.id, "visible", no_quadro.is_some());
        let _ = ui.set_prop(self.wbDemo.id, "url", no_quadro.clone().unwrap_or_default());
        if let Some((id, (_, altura))) = na_pagina {
            self.data.demo = Some(id);
            let _ = ui.set_prop(self.pnlDemo.id, "height", (altura + RODAPE_DEMO).min(ALTURA_DEMO_MAX));
        } else if no_quadro.is_some() {
            // A altura do quadro: a da imagem do componente (o tamanho dele) até a página da
            // demonstração mandar a dela (`demo_mensagem`).
            let classe = arquivo.trim_start_matches("componentes/").trim_end_matches(".md");
            if let Some((_, altura)) = ui.services().resources.as_ref().and_then(|r| r.read(&format!("{DOCS}componentes/img/{classe}.png"))).as_deref().and_then(tamanho_png) {
                let _ = ui.set_prop(self.pnlDemo.id, "height", (altura as f32 + RODAPE_DEMO).min(ALTURA_DEMO_MAX));
            }
        }
        // Com o componente ao vivo, a página sem a imagem dele.
        self.mostrar_pagina(ui, texto.is_some() && (na_pagina.is_some() || no_quadro.is_some()));
        // O `#título` de um link é o do original: na página traduzida, o da mesma posição.
        let traduzida = self.data.traducao.as_ref().and_then(|t| t.paginas.get(arquivo));
        let titulo = match (texto.as_deref(), traduzida) {
            (Some(original), Some(traduzido)) if !titulo.is_empty() => titulo_na_traducao(original, traduzido, titulo),
            _ => titulo.to_string(),
        };
        let _ = ui.set_prop(self.mdPagina.id, "anchor", titulo);
        // O achado da busca: o texto buscado destacado (a página rola até ele); aberta de outro
        // jeito, sem destaque.
        let _ = ui.set_prop(self.mdPagina.id, "highlight", std::mem::take(&mut self.data.destaque));
        let pagina =self.data.ordem.iter().position(|p| p.arquivo == arquivo);
        // A árvore: as seções fechadas, menos a da página aberta, com a página marcada.
        let atual = pagina.map(|i| self.data.ordem[i].clone()).unwrap_or_default();
        let mut marcada = None;
        let nos: Vec<TreeNode> = self
            .data
            .secoes
            .iter()
            .enumerate()
            .map(|(s, (nome, paginas))| {
                let aberta = *nome == atual.secao;
                let filhos = paginas
                    .iter()
                    .enumerate()
                    .map(|(p, pagina)| {
                        if aberta && pagina.arquivo == arquivo {
                            marcada = Some(vec![s, p]);
                        }
                        TreeNode { text: pagina.titulo.clone(), children: Vec::new(), expanded: false, data: pagina.arquivo.clone(), ..Default::default() }
                    })
                    .collect();
                TreeNode { text: nome.clone(), children: filhos, expanded: aberta, ..Default::default() }
            })
            .collect();
        if let Some(tree) = ui.get_mut::<TreeView>(self.tvIndice.id) {
            tree.set_nodes(nos);
            tree.set_selected_path(marcada);
        }
        ui.damage(self.tvIndice.id);
        // A trilha: a seção e a página.
        let trilha = if atual.titulo.is_empty() { ui.tr("Documentação") } else { format!("{}  ›  {}", atual.secao, atual.titulo) };
        let _ = ui.set_prop(self.lblTrilha.id, "text", trilha);
        // "Nesta página": os títulos de segundo e terceiro nível (os de terceiro, recuados).
        let texto = self.texto_de(ui, arquivo).unwrap_or_default();
        let titulos = titulos_de(&texto);
        let rotulos: Vec<String> = titulos.iter().map(|(nivel, t)| format!("{}{}", if *nivel >= 3 { "    " } else { "" }, t.replace(';', ","))).collect();
        let _ = ui.set_prop(self.lbTitulos.id, "items", rotulos.join(";"));
        self.data.titulos = titulos.into_iter().map(|(_, t)| t).collect();
        // "Anterior" e "Próxima", com o título de cada uma.
        let vizinha = |i: Option<usize>| i.and_then(|i| self.data.ordem.get(i)).map(|p| p.titulo.clone());
        let anterior = vizinha(pagina.and_then(|i| i.checked_sub(1)));
        let proxima = vizinha(pagina.map(|i| i + 1));
        for (botao, alvo, rotulo) in [
            (self.btnAnterior.id, anterior.clone(), anterior.map(|t| aylis::tr_with("‹  Anterior: {0}", &[&t]))),
            (self.btnProxima.id, proxima.clone(), proxima.map(|t| aylis::tr_with("Próxima: {0}  ›", &[&t]))),
        ] {
            let _ = ui.set_prop(botao, "visible", alvo.is_some());
            if let Some(rotulo) = rotulo {
                let _ = ui.set_prop(botao, "text", rotulo);
            }
        }
    }

    /// A página da demonstração disse o tamanho natural: o quadro fica na altura dela. Tamanho
    /// zero: a classe não tem demonstração ao vivo (a câmera, um relatório...), e a página
    /// volta a mostrar a imagem.
    pub fn demo_mensagem(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) {
        let Some((_, altura)) = args.text().and_then(tamanho_demo) else { return };
        if altura > 0.0 {
            let _ = ui.set_prop(self.pnlDemo.id, "height", (altura + RODAPE_DEMO).min(ALTURA_DEMO_MAX));
        } else {
            let _ = ui.set_prop(self.pnlDemo.id, "visible", false);
            let _ = ui.set_prop(self.wbDemo.id, "url", String::new());
            self.mostrar_pagina(ui, false);
        }
    }

    /// O botão do menu, só no celular (a vista `phone`): o índice (ou os achados da busca)
    /// ocupa a tela no lugar da página, e de novo volta à página.
    pub fn alternar_menu(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let aberto = ui.get_prop(self.pnlLateral.id, "visible").is_ok_and(|v| v == PropValue::Bool(true));
        self.mostrar_menu(ui, !aberto);
    }

    /// Abre ou fecha o menu do celular. Fora da vista `phone` não faz nada: o índice fica
    /// sempre à esquerda (e a vista, ao sair, devolve o base do que mudou).
    fn mostrar_menu(&mut self, ui: &mut Ui, aberto: bool) {
        if ui.active_view(self.form.id) != Some("phone") {
            return;
        }
        let _ = ui.set_prop(self.pnlLateral.id, "visible", aberto);
        let _ = ui.set_prop(self.layConteudo.id, "visible", !aberto);
    }

    pub fn voltar(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        ui.close(self.form.id);
    }

    /// Os botões extras do mouse, Alt+← e Alt+→: a página anterior ou a seguinte do
    /// histórico. Voltar da primeira é voltar ao site.
    pub fn navegar(&mut self, ui: &mut Ui, sender: ComponentId, args: &EventArgs) {
        let posicao = match args.text() {
            Some("forward") if self.data.posicao + 1 < self.data.historico.len() => self.data.posicao + 1,
            Some("back") if self.data.posicao > 0 => self.data.posicao - 1,
            Some("back") => return self.voltar(ui, sender, args),
            _ => return,
        };
        self.data.posicao = posicao;
        let (arquivo, titulo) = self.data.historico[posicao].clone();
        self.data.navegando = true;
        self.abrir(ui, &arquivo, &titulo);
        self.data.navegando = false;
    }

    /// A busca: no título e no texto das páginas; com algo escrito, os achados ficam no lugar
    /// da árvore.
    pub fn buscar(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) {
        let busca = args.text().unwrap_or_default().trim().to_lowercase();
        self.data.busca = busca.clone();
        let _ = ui.set_prop(self.tvIndice.id, "visible", busca.is_empty());
        let _ = ui.set_prop(self.lbBusca.id, "visible", !busca.is_empty());
        if busca.is_empty() {
            return;
        }
        // No celular os achados ficam no menu: ele abre.
        self.mostrar_menu(ui, true);
        if self.data.textos.len() != self.data.ordem.len() {
            self.data.textos = self.data.ordem.iter().map(|p| self.texto_de(ui, &p.arquivo).unwrap_or_default().to_lowercase()).collect();
        }
        // Primeiro os que batem no título, depois os que batem só no texto.
        let (mut no_titulo, mut no_texto) = (Vec::new(), Vec::new());
        for (pagina, texto) in self.data.ordem.iter().zip(&self.data.textos) {
            if pagina.titulo.to_lowercase().contains(&busca) {
                no_titulo.push(pagina.clone());
            } else if texto.contains(&busca) {
                no_texto.push(pagina.clone());
            }
        }
        no_titulo.extend(no_texto);
        let rotulos: Vec<String> = no_titulo.iter().map(|p| format!("{} — {}", p.titulo, p.secao).replace(';', ",")).collect();
        let _ = ui.set_prop(self.lbBusca.id, "items", rotulos.join(";"));
        self.data.achados = no_titulo;
    }

    /// Um nó da árvore: uma página abre; uma seção, a primeira página dela.
    pub fn abrir_no(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let arquivo = ui.get::<TreeView>(self.tvIndice.id).and_then(|tree| {
            let no = tree.selected()?;
            Some(if no.data.is_empty() { no.children.first().map(|c| c.data.clone()).unwrap_or_default() } else { no.data.clone() })
        });
        let pagina = ui.get::<TreeView>(self.tvIndice.id).and_then(|tree| tree.selected()).is_some_and(|no| !no.data.is_empty());
        if let Some(arquivo) = arquivo.filter(|a| !a.is_empty() && *a != self.data.atual) {
            self.abrir(ui, &arquivo, "");
        }
        // No celular, escolher uma página fecha o menu; uma seção só abre na árvore.
        if pagina {
            self.mostrar_menu(ui, false);
        }
    }

    /// Um achado da busca.
    pub fn abrir_achado(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let indice = match ui.get_prop(self.lbBusca.id, "item_index") {
            Ok(PropValue::Int(i)) if i >= 0 => i as usize,
            _ => return,
        };
        if let Some(pagina) = self.data.achados.get(indice).cloned() {
            self.data.destaque = self.data.busca.clone();
            self.abrir(ui, &pagina.arquivo, "");
            self.mostrar_menu(ui, false);
        }
    }

    /// "Nesta página": rola até o título.
    pub fn ir_para_titulo(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        let indice = match ui.get_prop(self.lbTitulos.id, "item_index") {
            Ok(PropValue::Int(i)) if i >= 0 => i as usize,
            _ => return,
        };
        if let Some(titulo) = self.data.titulos.get(indice).cloned() {
            let _ = ui.set_prop(self.mdPagina.id, "anchor", titulo);
        }
    }

    pub fn anterior(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        self.andar(ui, -1);
    }

    pub fn proxima(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        self.andar(ui, 1);
    }

    fn andar(&mut self, ui: &mut Ui, passo: isize) {
        let Some(i) = self.data.ordem.iter().position(|p| p.arquivo == self.data.atual) else { return };
        if let Some(pagina) = i.checked_add_signed(passo).and_then(|j| self.data.ordem.get(j)).cloned() {
            self.abrir(ui, &pagina.arquivo, "");
        }
    }

    /// Um link da página: um título desta página (`#secao`), outra página da documentação
    /// (relativa à atual, com ou sem `#secao`) ou um site.
    pub fn seguir_link(&mut self, ui: &mut Ui, _sender: ComponentId, args: &EventArgs) {
        let url = args.text().unwrap_or_default().to_string();
        let (alvo, titulo) = url.split_once('#').unwrap_or((url.as_str(), ""));
        if alvo.is_empty() {
            let _ = ui.set_prop(self.mdPagina.id, "anchor", titulo.to_string());
            return;
        }
        if url.contains("://") || !alvo.ends_with(".md") {
            let _ = aylis::controls::AppLink::open_url(ui, &url);
            return;
        }
        let mut partes: Vec<&str> = self.data.atual.rsplit_once('/').map_or(Vec::new(), |(pasta, _)| pasta.split('/').collect());
        for parte in alvo.split('/') {
            match parte {
                ".." => {
                    partes.pop();
                }
                "." | "" => {}
                p => partes.push(p),
            }
        }
        let caminho = partes.join("/");
        self.abrir(ui, &caminho, titulo);
    }
}

/// O que o quadro "Ao vivo" tem além da demonstração (o rótulo em cima e a borda).
const RODAPE_DEMO: f32 = 34.0;
/// A altura máxima do quadro (um componente muito alto rola dentro dele).
const ALTURA_DEMO_MAX: f32 = 620.0;

/// A largura e a altura de um PNG (o cabeçalho `IHDR`).
fn tamanho_png(bytes: &[u8]) -> Option<(u32, u32)> {
    let w = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    bytes.starts_with(b"\x89PNG").then_some((w, h))
}

/// O tamanho que a página da demonstração mandou (`{"aylis_demo_size":[640,240]}`).
fn tamanho_demo(mensagem: &str) -> Option<(f32, f32)> {
    let valor: Value = serde_json::from_str(mensagem).ok()?;
    let par = valor["aylis_demo_size"].as_array()?;
    Some((par.first()?.as_f64()? as f32, par.get(1)?.as_f64()? as f32))
}

/// O endereço da demonstração de uma página de componente (`componentes/Button.md`), se o
/// componente é visual: `demos/<família>/index.html?class=Button&theme=dark`. A família é a
/// categoria da paleta, que a página diz na linha `**Paleta:** Standard · **controle visual**`,
/// com `-` no lugar dos espaços (a mesma pasta que o `aylis-tool demos` grava).
fn demo_de(arquivo: &str, texto: &str) -> Option<String> {
    let classe = classe_visual(arquivo, texto)?;
    let linha = texto.lines().find(|l| l.starts_with("**Paleta:**"))?;
    let categoria = linha.trim_start_matches("**Paleta:**").split('·').next()?.trim();
    Some(format!("demos/{}/index.html?class={classe}&theme=dark", categoria.to_lowercase().replace(' ', "-")))
}

/// A classe de uma página de componente (`componentes/Button.md` → `Button`), se ele é visual
/// (a linha `**Paleta:** Standard · **controle visual**`).
fn classe_visual<'a>(arquivo: &'a str, texto: &str) -> Option<&'a str> {
    let classe = arquivo.strip_prefix("componentes/")?.strip_suffix(".md")?;
    texto.lines().find(|l| l.starts_with("**Paleta:**"))?.contains("**controle visual**").then_some(classe)
}

/// Um título do índice sem as marcas do Markdown (`` `ClientDataSet` ``, `**negrito**`): a
/// árvore, a trilha, a busca e os botões "Anterior" / "Próxima" mostram texto puro.
fn sem_marcas(titulo: &str) -> String {
    titulo.replace('`', "").replace("**", "").trim().to_string()
}

/// O Markdown de uma página mostrado pelo `text` (sem `source`): as imagens relativas
/// (`img/Button.png`, `../componentes/img/x.png`) passam a ser caminhos do projeto, a partir da
/// pasta da página (`assets/docs/componentes`). Endereços (`https://`) ficam como estão.
fn imagens_do_projeto(md: &str, pasta: &str) -> String {
    let mut saida = String::with_capacity(md.len() + 64);
    let mut resto = md;
    while let Some(i) = resto.find("![") {
        let (antes, depois) = resto.split_at(i);
        saida.push_str(antes);
        let Some(meio) = depois.find("](") else {
            saida.push_str(depois);
            return saida;
        };
        let alvo_inicio = meio + 2;
        let Some(fim) = depois[alvo_inicio..].find(')') else {
            saida.push_str(depois);
            return saida;
        };
        let alvo = &depois[alvo_inicio..alvo_inicio + fim];
        saida.push_str(&depois[..alvo_inicio]);
        if alvo.contains("://") || alvo.starts_with('/') || alvo.starts_with("data:") {
            saida.push_str(alvo);
        } else {
            let mut partes: Vec<&str> = pasta.split('/').filter(|p| !p.is_empty()).collect();
            for parte in alvo.split('/') {
                match parte {
                    ".." => {
                        partes.pop();
                    }
                    "." | "" => {}
                    p => partes.push(p),
                }
            }
            saida.push_str(&partes.join("/"));
        }
        saida.push(')');
        resto = &depois[alvo_inicio + fim + 1..];
    }
    saida.push_str(resto);
    saida
}

/// O texto de um arquivo da documentação.
fn ler(ui: &Ui, arquivo: &str) -> Option<String> {
    let bytes = ui.services().resources.as_ref()?.read(&format!("{DOCS}{arquivo}"))?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Os títulos de segundo e terceiro nível de um Markdown (fora dos blocos de código), sem as
/// marcas de código e de negrito: (nível, texto).
fn titulos_de(texto: &str) -> Vec<(u8, String)> {
    let mut dentro_de_codigo = false;
    let mut titulos = Vec::new();
    for linha in texto.lines() {
        let linha = linha.trim_end();
        if linha.trim_start().starts_with("```") {
            dentro_de_codigo = !dentro_de_codigo;
            continue;
        }
        if dentro_de_codigo {
            continue;
        }
        let (nivel, resto) = if let Some(r) = linha.strip_prefix("### ") {
            (3, r)
        } else if let Some(r) = linha.strip_prefix("## ") {
            (2, r)
        } else {
            continue;
        };
        titulos.push((nivel, resto.replace('`', "").replace("**", "").trim().to_string()));
    }
    titulos
}

/// Todos os títulos de um Markdown (de `#` a `######`, fora dos blocos de código), sem as
/// marcas de código e de negrito.
fn todos_os_titulos(texto: &str) -> Vec<String> {
    let mut dentro_de_codigo = false;
    let mut titulos = Vec::new();
    for linha in texto.lines() {
        let linha = linha.trim_end();
        if linha.trim_start().starts_with("```") {
            dentro_de_codigo = !dentro_de_codigo;
            continue;
        }
        let marcas = linha.chars().take_while(|c| *c == '#').count();
        if dentro_de_codigo || !(1..=6).contains(&marcas) || !linha[marcas..].starts_with(' ') {
            continue;
        }
        titulos.push(linha[marcas..].replace('`', "").replace("**", "").trim().to_string());
    }
    titulos
}

/// O identificador de um título, como o do Markdown (`## Gravar no banco` → `gravar-no-banco`).
fn identificador(titulo: &str) -> String {
    titulo.trim().chars().flat_map(char::to_lowercase).filter_map(|c| match c {
        c if c.is_alphanumeric() || c == '_' || c == '-' => Some(c),
        c if c.is_whitespace() => Some('-'),
        _ => None,
    }).collect()
}

/// O `#título` de um link vem do original em português (`tempo-de-execucao.md#dados`); na
/// página traduzida o título é outro ("Data"). Como a tradução mantém os títulos na mesma
/// ordem, vale o da mesma posição. Sem achar, fica o pedido.
fn titulo_na_traducao(original: &str, traduzido: &str, titulo: &str) -> String {
    let alvo = titulo.trim_start_matches('#');
    let posicao = todos_os_titulos(original).iter().position(|t| t == alvo || identificador(t) == alvo || identificador(t) == identificador(alvo));
    posicao.and_then(|i| todos_os_titulos(traduzido).get(i).cloned()).unwrap_or_else(|| titulo.to_string())
}

#[cfg(test)]
mod tests {
    use super::{demo_de, imagens_do_projeto, sem_marcas, titulo_na_traducao};

    /// O `#dados` do link acha "Data" na página em inglês, pela posição do título.
    #[test]
    fn a_link_to_a_heading_finds_it_in_the_translated_page() {
        let original = "# Em tempo de execução\n\n## Componentes\n\n```text\n## não é título\n```\n\n## Dados\n\ntexto";
        let traduzido = "# At run time\n\n## Components\n\n```text\n## não é título\n```\n\n## Data\n\ntext";
        assert_eq!(titulo_na_traducao(original, traduzido, "dados"), "Data");
        assert_eq!(titulo_na_traducao(original, traduzido, "Componentes"), "Components");
        assert_eq!(titulo_na_traducao(original, traduzido, "sumiu"), "sumiu");
    }

    /// A página traduzida é mostrada pelo `text`: as imagens relativas viram caminhos do
    /// projeto, e os endereços ficam como estão.
    #[test]
    fn translated_pages_keep_their_images() {
        let md = "![Button](img/Button.png)\n\nVeja ![x](../guias/img/a.png) e ![w](https://x.dev/a.png).";
        assert_eq!(
            imagens_do_projeto(md, "assets/docs/componentes"),
            "![Button](assets/docs/componentes/img/Button.png)\n\nVeja ![x](assets/docs/guias/img/a.png) e ![w](https://x.dev/a.png)."
        );
    }

    /// Os títulos do índice vêm do Markdown dos guias: a crase e o negrito saem.
    #[test]
    fn index_titles_lose_the_markdown_marks() {
        assert_eq!(sem_marcas("O `ClientDataSet` e o **delta**"), "O ClientDataSet e o delta");
        assert_eq!(sem_marcas("Temas"), "Temas");
    }

    /// A página de um componente visual leva ao wasm da família dele (a pasta que o
    /// `aylis-tool demos` grava: a categoria com `-`); um componente sem tela, a nenhum.
    #[test]
    fn a_visual_component_page_points_to_its_family_demo() {
        let botao = "# Button\n\n![Button](img/Button.png)\n\n**Paleta:** Standard · **controle visual** · também tem as propriedades";
        assert_eq!(demo_de("componentes/Button.md", botao).as_deref(), Some("demos/standard/index.html?class=Button&theme=dark"));
        let grade = "**Paleta:** Data Controls · **controle visual**";
        assert_eq!(demo_de("componentes/DataGrid.md", grade).as_deref(), Some("demos/data-controls/index.html?class=DataGrid&theme=dark"));
        assert_eq!(demo_de("componentes/Timer.md", "**Paleta:** System · componente não visual"), None);
        assert_eq!(demo_de("guias/README.md", botao), None);
    }
}
