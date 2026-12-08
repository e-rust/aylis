// Eventos do form frmPaint: o código é seu (as declarações e o registro dos handlers
// ficam no forms.hpp gerado). Dentro de um handler, o form é a janela do evento.

#include "../aylis.hpp"
#include "forms.hpp"

namespace frm_paint {

// O desenho em si é do componente PaintCanvas (pcDesenho); aqui ficam o menu, as
// ferramentas, as cores, o zoom, o arquivo e a barra de status.

// O que o form guarda: o arquivo aberto, se mudou, qual cor a paleta troca e o zoom (%).
static std::string arquivo;
static bool modificado = false;
static int cor_ativa = 1;
static int zoom = 100;

// Um botão de ferramenta e a ferramenta dele.
struct Ferramenta {
    aylis_components::Button botao;
    aylis_components::PaintTool nome;
};

// Os botões de ferramenta (os do form do evento) e a ferramenta de cada um.
static std::vector<Ferramenta> ferramentas() {
    return {
        {frmPaint.btnSelecionar, aylis_components::PaintTool::Select}, {frmPaint.btnLapis, aylis_components::PaintTool::Pencil}, {frmPaint.btnPincel, aylis_components::PaintTool::Brush}, {frmPaint.btnBorracha, aylis_components::PaintTool::Eraser},
        {frmPaint.btnBalde, aylis_components::PaintTool::Fill}, {frmPaint.btnContaGotas, aylis_components::PaintTool::Picker}, {frmPaint.btnLinha, aylis_components::PaintTool::Line}, {frmPaint.btnRetangulo, aylis_components::PaintTool::Rectangle},
        {frmPaint.btnElipse, aylis_components::PaintTool::Ellipse},
    };
}

// O primeiro caminho da lista do diálogo (um arquivo só).
static std::string primeiro(const std::vector<std::string>& caminhos) {
    return caminhos.empty() ? std::string() : caminhos.front();
}

// O nome do arquivo sem a pasta.
static std::string nome_do_arquivo(const std::string& caminho) {
    size_t p = caminho.find_last_of("\\/");
    return p == std::string::npos ? caminho : caminho.substr(p + 1);
}

// O título como o do Paint do Windows: "*Sem título - Paint".
static void titulo(aylis::Aylis& app) {
    std::string nome = arquivo.empty() ? "Sem título" : nome_do_arquivo(arquivo);
    frmPaint.set_caption(std::string(modificado ? "*" : "") + nome + " - Paint");
}

// Desfazer, refazer e o tamanho da imagem acompanham o desenho.
static void atualizar_edicao(aylis::Aylis& app) {
    bool desfazer = frmPaint.pcDesenho.can_undo();
    bool refazer = frmPaint.pcDesenho.can_redo();
    frmPaint.mnuDesfazer.set_enabled(desfazer);
    frmPaint.btnDesfazer.set_enabled(desfazer);
    frmPaint.mnuRefazer.set_enabled(refazer);
    frmPaint.btnRefazer.set_enabled(refazer);
    auto tamanho = frmPaint.pcDesenho.size();
    frmPaint.lblTamanho.set_text(tamanho ? std::to_string(tamanho->width) + " × " + std::to_string(tamanho->height) + "px" : std::string());
}

static void marcar_modificado(aylis::Aylis& app) {
    modificado = true;
    titulo(app);
    atualizar_edicao(app);
}

static void aplicar_zoom(aylis::Aylis& app, int z) {
    zoom = z;
    frmPaint.pcDesenho.set_zoom(z / 100.0);
    frmPaint.lblZoom.set_text(std::to_string(z) + "%");
}

// Só o botão da ferramenta escolhida fica marcado.
static void marcar_ferramenta(aylis::Aylis& app, const aylis_components::Button& escolhido) {
    for (const auto& f : ferramentas()) f.botao.set_checked(f.botao.id() == escolhido.id());
}

// A cor que a paleta troca fica com o anel azul, como no Paint.
static void marcar_cor(aylis::Aylis& app, int cor) {
    cor_ativa = cor;
    frmPaint.btnCor1.set_stroke(cor == 1 ? aylis::Color::rgb(0x00, 0x67, 0xC0) : aylis::Color::rgb(0x9A, 0x9A, 0x9A));
    frmPaint.btnCor1.set_stroke_width(cor == 1 ? 3.0 : 1.0);
    frmPaint.btnCor2.set_stroke(cor == 2 ? aylis::Color::rgb(0x00, 0x67, 0xC0) : aylis::Color::rgb(0x9A, 0x9A, 0x9A));
    frmPaint.btnCor2.set_stroke_width(cor == 2 ? 3.0 : 1.0);
}

static void erro(aylis::Aylis& app, const std::string& texto) {
    app.send("message_dlg", {{"text", texto}, {"kind", "error"}, {"buttons", aylis::Json::array({aylis::Json("ok")})}});
}

static void salvar_em(aylis::Aylis& app, const std::string& caminho) {
    try {
        frmPaint.pcDesenho.save(caminho);
    } catch (const aylis::Error& e) {
        erro(app, std::string("Não foi possível salvar a imagem.\n") + e.what());
        return;
    }
    arquivo = caminho;
    modificado = false;
    titulo(app);
}

void novo_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.new_(640, 400);
    arquivo.clear();
    modificado = false;
    titulo(app);
    atualizar_edicao(app);
}

void abrir_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.dlgAbrir.execute();
}

void salvar_click(aylis::Aylis& app, aylis::Component sender) {
    (void)sender;
    if (!arquivo.empty()) salvar_em(app, arquivo);
    // Sem arquivo ainda: o mesmo do "Salvar como".
    else frmPaint.dlgSalvar.execute();
}

void salvar_como_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.dlgSalvar.execute();
}

void sair_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.close();
}

void desfazer_click(aylis::Aylis& app, aylis::Component sender) {
    (void)sender;
    frmPaint.pcDesenho.undo();
    marcar_modificado(app);
}

void refazer_click(aylis::Aylis& app, aylis::Component sender) {
    (void)sender;
    frmPaint.pcDesenho.redo();
    marcar_modificado(app);
}

void recortar_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.cut();
}

void copiar_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.copy();
}

void colar_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    // O que foi colado entra como seleção solta: a ferramenta passa a ser a seleção.
    if (frmPaint.pcDesenho.paste()) marcar_ferramenta(app, frmPaint.btnSelecionar);
}

void excluir_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.delete_();
}

void selecionar_tudo_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.select_all();
    marcar_ferramenta(app, frmPaint.btnSelecionar);
}

void limpar_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    frmPaint.pcDesenho.clear();
    marcar_modificado(app);
}

void ampliar_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    aplicar_zoom(app, std::min(zoom * 2, 800));
}

void reduzir_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    aplicar_zoom(app, std::max(zoom / 2, 25));
}

void tamanho_real_click(aylis::Aylis& app, aylis_components::MenuItem sender) {
    (void)sender;
    aplicar_zoom(app, 100);
}

void ferramenta_click(aylis::Aylis& app, aylis_components::Button sender) {
    for (const auto& f : ferramentas()) {
        if (f.botao.id() == sender.id()) {
            frmPaint.pcDesenho.set_tool(f.nome);
            marcar_ferramenta(app, f.botao);
            return;
        }
    }
}

void preencher_change(aylis::Aylis& app, aylis_components::CheckBox sender, bool value) {
    (void)sender;
    frmPaint.pcDesenho.set_filled(value);
}

void espessura_change(aylis::Aylis& app, aylis_components::ComboBox sender, std::string value) {
    // "5 px" → 5
    (void)sender;
    if (!value.empty() && value[0] >= '0' && value[0] <= '9') frmPaint.pcDesenho.set_brush_size(std::atoi(value.c_str()));
}

void cor1_click(aylis::Aylis& app, aylis_components::Circle sender) {
    (void)sender;
    marcar_cor(app, 1);
}

void cor2_click(aylis::Aylis& app, aylis_components::Circle sender) {
    (void)sender;
    marcar_cor(app, 2);
}

void paleta_click(aylis::Aylis& app, aylis_components::Circle sender) {
    aylis::Color cor = sender.fill();
    if (cor_ativa == 1) {
        frmPaint.pcDesenho.set_color(cor);
        frmPaint.btnCor1.set_fill(cor);
    } else {
        frmPaint.pcDesenho.set_back_color(cor);
        frmPaint.btnCor2.set_fill(cor);
    }
}

void desenho_change(aylis::Aylis& app, aylis_components::PaintCanvas sender) {
    (void)sender;
    marcar_modificado(app);
}

void desenho_pick(aylis::Aylis& app, aylis_components::PaintCanvas sender, aylis_components::ColorPick value) {
    // O botão direito pega a cor 2; o esquerdo, a cor 1.
    (void)sender;
    if (value.secondary) frmPaint.btnCor2.set_fill(value.color);
    else frmPaint.btnCor1.set_fill(value.color);
}

void desenho_cursor(aylis::Aylis& app, aylis_components::PaintCanvas sender, aylis_components::PaintCursor value) {
    (void)sender;
    std::string texto;
    if (value.inside && value.resizing) texto = std::to_string(value.width) + " × " + std::to_string(value.height) + "px";
    else if (value.inside) texto = std::to_string(value.x) + ", " + std::to_string(value.y) + "px";
    frmPaint.lblPosicao.set_text(texto);
}

void abrir_select(aylis::Aylis& app, aylis_components::OpenDialog sender, std::vector<std::string> value) {
    (void)sender;
    std::string caminho = primeiro(value);
    try {
        frmPaint.pcDesenho.open(caminho);
    } catch (const aylis::Error& e) {
        erro(app, std::string("Não foi possível abrir a imagem.\n") + e.what());
        return;
    }
    arquivo = caminho;
    modificado = false;
    titulo(app);
    atualizar_edicao(app);
}

void salvar_select(aylis::Aylis& app, aylis_components::SaveDialog sender, std::vector<std::string> value) {
    (void)sender;
    salvar_em(app, primeiro(value));
}

}  // namespace frm_paint
