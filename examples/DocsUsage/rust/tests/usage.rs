//! Os exemplos de uso da documentação dos componentes rodam sem janela: cada teste abre o form
//! do exemplo, faz o que o usuário faria (dispara os eventos) e confere o resultado pelo acesso
//! tipado. Um exemplo que deixar de compilar ou de fazer o que a página diz quebra aqui, antes
//! de chegar ao site (o `aylis-tool docs` copia o form e o código para a página do componente).

#![allow(non_snake_case)]

use std::cell::RefCell;
use std::rc::Rc;

use aylis::core::{Answer, Asked, ComponentId, EventArgs, ModalResult, PropValue, Ui};
use aylis::prelude::{data_set, view};
use docs_usage::generated::*;

/// O app dos exemplos (só o `frmPrincipal` e o `dmDados` nascem com ele).
fn app() -> aylis::Application {
    docs_usage::app().expect("o app dos exemplos abre")
}

/// Cria e mostra o form (o `on_show` roda) e devolve os componentes dele.
fn open<T>(ui: &mut Ui, create: fn(&mut Ui) -> Result<ComponentId, aylis::prelude::Error>, components: fn(&Ui) -> Option<T>) -> T {
    let form = create(ui).expect("o form do exemplo abre");
    ui.show(form).expect("o form aparece");
    components(ui).expect("os componentes do form")
}

fn fire(ui: &mut Ui, id: ComponentId, event: &str, args: EventArgs) {
    assert!(ui.fire(id, event, &args), "{event} tem handler");
}

fn text(value: &str) -> EventArgs {
    EventArgs::Text(value.into())
}

fn value(value: impl Into<PropValue>) -> EventArgs {
    EventArgs::Value(value.into())
}

/// O form que apareceu depois de `before` (a caixa de mensagem), se algum.
fn new_root(ui: &Ui, before: &[ComponentId]) -> Option<ComponentId> {
    ui.roots().iter().copied().rfind(|r| !before.contains(r))
}

/// As mensagens de erro de handler (a caixa de erro), guardadas para o teste conferir.
fn errors(ui: &mut Ui) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    ui.on_exception(move |_, e| {
        s.borrow_mut().push(e.message.clone());
        true
    });
    seen
}

#[test]
fn button_asks_before_cancelling_the_order() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmButtonConfirm::create, FrmButtonConfirm::components);
    // "Voltar": nada muda.
    let before = ui.roots().to_vec();
    fire(ui, f.btnCancelarPedido.id, "on_click", EventArgs::None);
    let dialog = new_root(ui, &before).expect("a confirmação aparece");
    ui.set_modal_result(dialog, ModalResult::Cancel);
    assert_eq!(f.lblSituacao.text(ui), "Pedido em aberto");
    // "Cancelar o pedido": cancela e desliga o botão.
    let before = ui.roots().to_vec();
    fire(ui, f.btnCancelarPedido.id, "on_click", EventArgs::None);
    let dialog = new_root(ui, &before).expect("a confirmação aparece");
    ui.set_modal_result(dialog, ModalResult::Ok);
    assert_eq!(f.lblSituacao.text(ui), "Pedido cancelado");
    assert!(!f.btnCancelarPedido.enabled(ui));
}

#[test]
fn number_box_recalculates_the_total() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmNumberBoxTotal::create, FrmNumberBoxTotal::components);
    fire(ui, f.nbQuantidade.id, "on_change", value(3.0));
    assert_eq!(f.lblTotal.text(ui), "Total: R$ 59,70");
}

#[test]
fn edit_checks_the_email_on_exit_and_refuses_to_send() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmEditEmail::create, FrmEditEmail::components);
    f.edtEmail.set_text(ui, "ana.empresa.com");
    fire(ui, f.edtEmail.id, "on_exit", EventArgs::None);
    assert!(f.edtEmail.error(ui).contains("não parece válido"), "{}", f.edtEmail.error(ui));
    // Enviar com erro: a caixa de aviso, e o texto fica.
    let before = ui.roots().to_vec();
    fire(ui, f.btnEnviar.id, "on_click", EventArgs::None);
    assert!(new_root(ui, &before).is_some(), "a mensagem pelo MessageDialog");
    assert_eq!(f.edtEmail.text(ui), "ana.empresa.com");
    // Digitar apaga o aviso; com o e-mail certo, envia.
    f.edtEmail.set_text(ui, "ana@empresa.com");
    fire(ui, f.edtEmail.id, "on_change", text("ana@empresa.com"));
    assert_eq!(f.edtEmail.error(ui), "");
    fire(ui, f.btnEnviar.id, "on_click", EventArgs::None);
    assert_eq!(f.edtEmail.text(ui), "", "enviado: o campo limpa");
}

#[test]
fn edit_filters_the_list_while_typing() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmEditSearch::create, FrmEditSearch::components);
    fire(ui, f.edtBusca.id, "on_change", text("CANETA"));
    assert_eq!(f.lstProdutos.items(ui), ["Caneta azul", "Caneta preta"]);
    fire(ui, f.edtBusca.id, "on_change", text(""));
    assert_eq!(f.lstProdutos.items(ui).len(), 6, "vazio: todos de volta");
}

#[test]
fn memo_counts_and_appends_a_line() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmMemoCounter::create, FrmMemoCounter::components);
    f.mmoObservacoes.set_text(ui, "Entregar\nà tarde");
    fire(ui, f.mmoObservacoes.id, "on_change", text("Entregar\nà tarde"));
    assert_eq!(f.lblContagem.text(ui), "16/200 caracteres · 2 linha(s)");
    fire(ui, f.btnConferido.id, "on_click", EventArgs::None);
    assert!(f.mmoObservacoes.text(ui).ends_with("Conferido."), "{:?}", f.mmoObservacoes.text(ui));
}

#[test]
fn check_box_enables_the_button() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmCheckBoxTerms::create, FrmCheckBoxTerms::components);
    assert!(!f.btnContinuar.enabled(ui));
    fire(ui, f.chkAceito.id, "on_change", value(true));
    assert!(f.btnContinuar.enabled(ui));
}

#[test]
fn combo_box_is_filled_from_a_dataset_and_reacts_to_the_choice() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmComboBoxDataset::create, FrmComboBoxDataset::components);
    assert_eq!(f.cmbCidade.items(ui), ["São Paulo", "Rio de Janeiro", "Belo Horizonte"]);
    f.cmbCidade.set_item_index(ui, 2);
    fire(ui, f.cmbCidade.id, "on_change", text("Belo Horizonte"));
    assert_eq!(f.lblEscolha.text(ui), "Belo Horizonte — MG");
}

#[test]
fn combo_box_tells_a_new_value_from_an_option() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmComboBoxFreeText::create, FrmComboBoxFreeText::components);
    fire(ui, f.cmbCategoria.id, "on_change", text("bebidas"));
    assert_eq!(f.lblCategoria.text(ui), "Categoria: bebidas");
    fire(ui, f.cmbCategoria.id, "on_change", text("Pet"));
    assert!(f.lblCategoria.text(ui).starts_with("Categoria nova: Pet"));
}

#[test]
fn list_box_adds_and_removes_items() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmListBoxTasks::create, FrmListBoxTasks::components);
    for tarefa in ["Ligar para o cliente", "Enviar a proposta"] {
        f.edtTarefa.set_text(ui, tarefa);
        fire(ui, f.btnAdicionar.id, "on_click", EventArgs::None);
    }
    assert_eq!(f.lstTarefas.items(ui), ["Ligar para o cliente", "Enviar a proposta"]);
    f.lstTarefas.set_item_index(ui, 0);
    fire(ui, f.lstTarefas.id, "on_change", text("Ligar para o cliente"));
    assert!(f.btnRemover.enabled(ui));
    fire(ui, f.btnRemover.id, "on_click", EventArgs::None);
    assert_eq!(f.lstTarefas.items(ui), ["Enviar a proposta"]);
    assert!(!f.btnRemover.enabled(ui));
}

#[test]
fn radio_group_changes_the_total() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmRadioGroupShipping::create, FrmRadioGroupShipping::components);
    f.rgFrete.set_item_index(ui, 2);
    fire(ui, f.rgFrete.id, "on_change", text("Expresso"));
    assert_eq!(f.lblTotal.text(ui), "Total: R$ 132,50");
}

#[test]
fn radio_button_shows_the_card_panel() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmRadioButtonPayment::create, FrmRadioButtonPayment::components);
    // O clique marca e desmarca o outro do mesmo grupo (o `on_change` dos dois).
    ui.click(f.rbCartao.id);
    assert!(f.pnlCartao.visible(ui));
    ui.click(f.rbPix.id);
    assert!(!f.pnlCartao.visible(ui), "o Pix desmarca o cartão (mesmo grupo)");
}

#[test]
fn switch_disables_the_group() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmSwitchNotifications::create, FrmSwitchNotifications::components);
    fire(ui, f.swNotificar.id, "on_change", value(false));
    assert!(!f.gbCanais.enabled(ui));
}

#[test]
fn track_bar_shows_the_volume() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTrackBarVolume::create, FrmTrackBarVolume::components);
    fire(ui, f.tbVolume.id, "on_change", value(35.0));
    assert_eq!(f.lblVolume.text(ui), "Volume: 35%");
    fire(ui, f.tbVolume.id, "on_change", value(0.0));
    assert_eq!(f.lblVolume.text(ui), "Sem som");
}

#[test]
fn timer_moves_the_progress_bar_and_stops() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTimerProgress::create, FrmTimerProgress::components);
    fire(ui, f.btnCopiar.id, "on_click", EventArgs::None);
    assert!(f.tmrCopia.enabled(ui) && !f.btnCopiar.enabled(ui));
    for _ in 0..10 {
        fire(ui, f.tmrCopia.id, "on_timer", EventArgs::None);
    }
    assert_eq!(f.pbCopia.value(ui), 100.0);
    assert!(!f.tmrCopia.enabled(ui), "no fim, o timer para");
    assert_eq!(f.lblCopia.text(ui), "Cópia concluída");
}

#[test]
fn timer_saves_the_draft_after_typing_stops() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTimerAutosave::create, FrmTimerAutosave::components);
    f.mmoTexto.set_text(ui, "Olá");
    fire(ui, f.mmoTexto.id, "on_change", text("Olá"));
    assert!(f.tmrSalvar.enabled(ui));
    assert_eq!(f.lblRascunho.text(ui), "Editando…");
    fire(ui, f.tmrSalvar.id, "on_timer", EventArgs::None);
    assert_eq!(f.lblRascunho.text(ui), "Rascunho salvo (3 caracteres)");
}

#[test]
fn segmented_control_changes_the_period() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmSegmentedControlPeriod::create, FrmSegmentedControlPeriod::components);
    fire(ui, f.sgPeriodo.id, "on_change", value(2i64));
    assert_eq!(f.lblResumo.text(ui), "87 pedidos neste mês");
}

#[test]
fn chip_group_filters_by_every_tag() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmChipGroupFilter::create, FrmChipGroupFilter::components);
    assert_eq!(f.lstPratos.items(ui).len(), 4, "sem etiqueta: todos");
    f.chpFiltros.set_selected(ui, &["Vegano", "Doce"]);
    fire(ui, f.chpFiltros.id, "on_change", text("Doce"));
    assert_eq!(f.lstPratos.items(ui), ["Mousse de cacau"]);
}

#[test]
fn rating_asks_why_on_a_low_grade() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmRatingFeedback::create, FrmRatingFeedback::components);
    fire(ui, f.rtNota.id, "on_change", value(2.0));
    assert!(f.edtMotivo.visible(ui));
    fire(ui, f.rtNota.id, "on_change", value(5.0));
    assert!(!f.edtMotivo.visible(ui));
    assert_eq!(f.lblNota.text(ui), "Excelente!");
}

#[test]
fn range_slider_shows_the_range() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmRangeSliderPrice::create, FrmRangeSliderPrice::components);
    f.rsPreco.set_low(ui, 100.0);
    f.rsPreco.set_high(ui, 500.0);
    fire(ui, f.rsPreco.id, "on_change", EventArgs::None);
    assert_eq!(f.lblFaixa.text(ui), "A partir de R$ 100");
}

#[test]
fn form_refuses_to_close_with_unsaved_changes() {
    let mut app = app();
    let ui = &mut app.ui;
    let seen = errors(ui);
    let f = open(ui, FrmFormCloseQuery::create, FrmFormCloseQuery::components);
    fire(ui, f.edtNome.id, "on_change", text("Ana"));
    assert!(!ui.close(f.form.id), "com alteração, não fecha");
    assert!(ui.contains(f.form.id));
    assert!(seen.borrow().iter().any(|m| m.contains("sem salvar")), "a mensagem vai para a tela: {:?}", seen.borrow());
    fire(ui, f.btnSalvar.id, "on_click", EventArgs::None);
    assert!(ui.close(f.form.id), "salvo, fecha");
}

#[test]
fn client_data_set_refuses_an_invalid_record() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmClientDataSetBeforePost::create, FrmClientDataSetBeforePost::components);
    let mut clientes = data_set(ui, f.cdsClientes.id);
    clientes.open().unwrap();
    clientes.append().unwrap();
    clientes.set_value("codigo", 1).unwrap();
    clientes.set_value("nome", "Ana").unwrap();
    clientes.set_value("email", "ana.empresa.com").unwrap();
    let erro = clientes.post().expect_err("sem @, recusa");
    assert!(erro.message.contains("não tem @"), "{}", erro.message);
    clientes.set_value("email", "ana@empresa.com").unwrap();
    clientes.post().expect("com @, grava");
    assert_eq!(view(ui, f.cdsClientes.id).record_count(), 1);
}

#[test]
fn field_refuses_a_wrong_barcode() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmFieldValidate::create, FrmFieldValidate::components);
    let mut produtos = data_set(ui, f.cdsProdutos.id);
    produtos.open().unwrap();
    produtos.append().unwrap();
    let erro = produtos.set_value("ean", "123").expect_err("curto demais");
    assert!(erro.message.contains("13 dígitos"), "{}", erro.message);
    produtos.set_value("ean", "7891234567895").expect("13 dígitos: entra");
    assert_eq!(produtos.text("ean").unwrap(), "7891234567895");
}

#[test]
fn data_source_follows_the_current_record_and_the_state() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmDataSourceStatus::create, FrmDataSourceStatus::components);
    data_set(ui, f.cdsProdutos.id).move_to(1).unwrap();
    assert_eq!(f.lblPosicao.text(ui), "Produto 2 de 3: Mouse");
    data_set(ui, f.cdsProdutos.id).edit().unwrap();
    assert_eq!(f.lblEstado.text(ui), "Editando");
    data_set(ui, f.cdsProdutos.id).cancel().unwrap();
    assert_eq!(f.lblEstado.text(ui), "");
}

#[test]
fn data_grid_opens_the_double_clicked_row() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmDataGridOpen::create, FrmDataGridOpen::components);
    data_set(ui, f.cdsPedidos.id).move_to(1).unwrap();
    fire(ui, f.grdPedidos.id, "on_dbl_click", EventArgs::Pointer(Default::default()));
    assert!(f.lblAberto.text(ui).starts_with("Pedido 1042 de Bruno Lima"), "{}", f.lblAberto.text(ui));
}

#[test]
fn data_navigator_refuses_to_delete_an_issued_note() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmDataNavigatorGuard::create, FrmDataNavigatorGuard::components);
    data_set(ui, f.cdsNotas.id).move_to(1).unwrap();
    match ui.ask(f.navNotas.id, "before_action", &text("delete")) {
        Asked::Answered(Answer::Refused(m)) => assert!(m.contains("já foi emitida"), "{m}"),
        other => panic!("a nota emitida não sai: {other:?}"),
    }
    data_set(ui, f.cdsNotas.id).move_to(0).unwrap();
    assert!(matches!(ui.ask(f.navNotas.id, "before_action", &text("delete")), Asked::Answered(Answer::Accepted(_))), "o rascunho sai");
    // A recusa chega ao `on_error`, que mostra a mensagem.
    let before = ui.roots().to_vec();
    fire(ui, f.navNotas.id, "on_error", text("A nota 502 já foi emitida."));
    assert!(new_root(ui, &before).is_some());
}

#[test]
fn db_chart_shows_the_hovered_month() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmDBChartSales::create, FrmDBChartSales::components);
    fire(ui, f.chVendas.id, "on_hover", value(2i64));
    assert_eq!(f.lblDestaque.text(ui), "Mar: R$ 15100,00");
    fire(ui, f.chVendas.id, "on_hover", value(-1i64));
    assert_eq!(f.lblDestaque.text(ui), "");
}

#[test]
fn chart_is_built_in_code_and_answers_the_click() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmChartCode::create, FrmChartCode::components);
    assert_eq!(f.chAcessos.series(ui).len(), 2);
    assert_eq!(f.chAcessos.labels(ui).len(), 5);
    let ponto = r#"{"series":1,"index":2,"series_name":"Aplicativo","label":"Qua","value":130}"#;
    fire(ui, f.chAcessos.id, "on_click", text(ponto));
    assert_eq!(f.lblDia.text(ui), "Aplicativo na Qua: 130 acessos");
}

#[test]
fn date_edit_checks_the_period() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmDateEditRange::create, FrmDateEditRange::components);
    f.dtInicio.set_date(ui, aylis::core::Date::new(2026, 12, 10));
    f.dtFim.set_date(ui, aylis::core::Date::new(2026, 12, 1));
    fire(ui, f.dtFim.id, "on_change", text("2026-12-01"));
    assert!(f.dtFim.error(ui).contains("antes do início"));
    f.dtFim.set_date(ui, aylis::core::Date::new(2026, 12, 20));
    fire(ui, f.dtFim.id, "on_change", text("2026-12-20"));
    assert_eq!(f.dtFim.error(ui), "");
}

#[test]
fn time_edit_accepts_only_office_hours() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTimeEditHours::create, FrmTimeEditHours::components);
    fire(ui, f.tmHorario.id, "on_change", text("19:30:00"));
    assert_eq!(f.tmHorario.error(ui), "Atendemos das 8h às 18h.");
    fire(ui, f.tmHorario.id, "on_change", text("09:15:00"));
    assert_eq!(f.tmHorario.error(ui), "");
}

#[test]
fn tree_view_is_built_in_code_and_shows_the_path() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTreeViewCategories::create, FrmTreeViewCategories::components);
    let arvore = f.tvCategorias.items(ui);
    assert_eq!(arvore.len(), 2);
    assert_eq!(arvore[0].children[1].text, "Notebooks");
    fire(ui, f.tvCategorias.id, "on_change", text("Eletrônicos/Celulares"));
    assert_eq!(f.lblCaminho.text(ui), "Eletrônicos › Celulares");
}

#[test]
fn list_view_opens_the_tapped_contact() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmListViewContacts::create, FrmListViewContacts::components);
    assert_eq!(f.lvContatos.items(ui).len(), 3);
    fire(ui, f.lvContatos.id, "on_item_click", value(1i64));
    assert_eq!(f.lblContato.text(ui), "Bruno Lima (Financeiro): ramal 305");
}

#[test]
fn calendar_refuses_weekends() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmCalendarDelivery::create, FrmCalendarDelivery::components);
    // 12/12/2026 é um sábado; 11/12/2026, uma sexta.
    fire(ui, f.calEntrega.id, "on_change", text("2026-12-12;"));
    assert_eq!(f.lblEntrega.text(ui), "Não entregamos aos sábados e domingos.");
    fire(ui, f.calEntrega.id, "on_change", text("2026-12-11;"));
    assert_eq!(f.lblEntrega.text(ui), "Entrega na sexta-feira, 11/12");
}

#[test]
fn page_control_checks_the_page_before_moving_on() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmPageControlWizard::create, FrmPageControlWizard::components);
    let before = ui.roots().to_vec();
    fire(ui, f.btnProximo.id, "on_click", EventArgs::None);
    assert!(new_root(ui, &before).is_some(), "sem nome: o aviso");
    assert_eq!(f.pgPassos.index(ui), 0);
    f.edtNome.set_text(ui, "Ana");
    fire(ui, f.btnProximo.id, "on_click", EventArgs::None);
    assert_eq!(f.pgPassos.index(ui), 1);
    assert_eq!(f.lblConfirmacao.text(ui), "Tudo certo, Ana!");
    assert!(f.btnVoltar.enabled(ui));
    assert_eq!(f.btnProximo.text(ui), "Concluir");
    fire(ui, f.btnVoltar.id, "on_click", EventArgs::None);
    assert_eq!(f.pgPassos.index(ui), 0);
}

#[test]
fn pagination_shows_one_page_at_a_time() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmPaginationPages::create, FrmPaginationPages::components);
    assert_eq!(f.pagClientes.length(ui), 10);
    assert_eq!(f.lstClientes.items(ui).first().map(String::as_str), Some("Cliente 001"));
    fire(ui, f.pagClientes.id, "on_change", value(10i64));
    assert_eq!(f.lstClientes.items(ui), ["Cliente 091", "Cliente 092", "Cliente 093", "Cliente 094", "Cliente 095"]);
}

#[test]
fn markdown_previews_the_memo() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmMarkdownPreview::create, FrmMarkdownPreview::components);
    fire(ui, f.mmoFonte.id, "on_change", text("# Compras\n- pão"));
    assert_eq!(f.mdPrevia.text(ui), "# Compras\n- pão");
}

#[test]
fn color_picker_paints_the_tag() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmColorPickerTag::create, FrmColorPickerTag::components);
    fire(ui, f.cpCor.id, "on_change", text("#E53935"));
    assert_eq!(f.pnlEtiqueta.fill(ui).to_hex().to_uppercase(), "#E53935");
    assert!(f.lblEtiqueta.text(ui).to_uppercase().contains("#E53935"));
}

#[test]
fn otp_input_checks_the_code() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmOtpInputVerify::create, FrmOtpInputVerify::components);
    fire(ui, f.otpCodigo.id, "on_complete", text("111111"));
    assert_eq!(f.lblResultado.text(ui), "Código errado, tente de novo");
    fire(ui, f.otpCodigo.id, "on_complete", text("246810"));
    assert_eq!(f.lblResultado.text(ui), "Telefone confirmado");
}

#[test]
fn stepper_moves_to_the_last_step() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmStepperOrder::create, FrmStepperOrder::components);
    for _ in 0..5 {
        fire(ui, f.btnAvancar.id, "on_click", EventArgs::None);
    }
    assert_eq!(f.stpPedido.step(ui), 3);
    assert!(!f.btnAvancar.enabled(ui));
}

#[test]
fn tab_control_loads_the_tab_once() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTabControlLazy::create, FrmTabControlLazy::components);
    fire(ui, f.tcCliente.id, "on_change", value(1i64));
    assert_eq!(f.lblAba.text(ui), "Aba 2 de 2");
    fire(ui, f.tabHistorico.id, "on_show", EventArgs::None);
    assert_eq!(f.lstHistorico.items(ui).len(), 2);
    f.lstHistorico.set_items(ui, &["mexido"]);
    fire(ui, f.tabHistorico.id, "on_show", EventArgs::None);
    assert_eq!(f.lstHistorico.items(ui), ["mexido"], "a segunda vez não lê de novo");
}

#[test]
fn tab_strip_adds_and_closes_tabs() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmTabStripDocuments::create, FrmTabStripDocuments::components);
    fire(ui, f.tsDocumentos.id, "on_add", EventArgs::None);
    fire(ui, f.tsDocumentos.id, "on_add", EventArgs::None);
    assert_eq!(f.tsDocumentos.tabs(ui).len(), 2);
    assert_eq!(f.lblAberto.text(ui), "Editando: Sem título 2");
    fire(ui, f.tsDocumentos.id, "on_close", value(1i64));
    assert_eq!(f.lblAberto.text(ui), "Editando: Sem título 1");
    fire(ui, f.tsDocumentos.id, "on_close", value(0i64));
    assert_eq!(f.lblAberto.text(ui), "Nenhum documento aberto");
}

#[test]
fn tool_bar_buttons_and_status_bar() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmToolBarStatus::create, FrmToolBarStatus::components);
    f.mmoEditor.set_text(ui, "um\ndois");
    fire(ui, f.btnMaiusculas.id, "on_click", EventArgs::None);
    assert_eq!(f.mmoEditor.text(ui), "UM\nDOIS");
    fire(ui, f.mmoEditor.id, "on_change", text("UM\nDOIS"));
    assert_eq!(f.lblLinhas.text(ui), "2 linha(s)");
    fire(ui, f.btnNovo.id, "on_click", EventArgs::None);
    assert_eq!(f.mmoEditor.text(ui), "");
}

#[test]
fn expander_counts_the_filters_when_closed() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmExpanderFilters::create, FrmExpanderFilters::components);
    f.chkPromocao.set_checked(ui, true);
    fire(ui, f.expFiltros.id, "on_change", value(false));
    assert_eq!(f.expFiltros.caption(ui), "Filtros (1)");
    fire(ui, f.expFiltros.id, "on_change", value(true));
    assert_eq!(f.expFiltros.caption(ui), "Filtros");
}

#[test]
fn main_menu_commands() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmMainMenuEditor::create, FrmMainMenuEditor::components);
    f.mnuQuebrar.set_checked(ui, true);
    fire(ui, f.mnuQuebrar.id, "on_click", EventArgs::None);
    assert!(f.mmoTexto.wrap(ui));
    f.mmoTexto.set_text(ui, "rascunho");
    fire(ui, f.mnuNovo.id, "on_click", EventArgs::None);
    assert_eq!(f.mmoTexto.text(ui), "");
}

#[test]
fn popup_menu_removes_the_chosen_item() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmPopupMenuList::create, FrmPopupMenuList::components);
    f.lstRecentes.set_item_index(ui, 1);
    fire(ui, f.mnuRemover.id, "on_click", EventArgs::None);
    assert_eq!(f.lstRecentes.items(ui), ["relatorio.pdf", "foto.png"]);
}

#[test]
fn message_dialog_confirms_the_deletion() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmMessageDialogDelete::create, FrmMessageDialogDelete::components);
    // "Não": fica.
    let before = ui.roots().to_vec();
    fire(ui, f.btnExcluir.id, "on_click", EventArgs::None);
    assert_eq!(f.dlgExcluir.text(ui), "Excluir Ana Souza? Não dá para desfazer.");
    let dialog = new_root(ui, &before).expect("a caixa abre");
    ui.set_modal_result(dialog, ModalResult::No);
    assert_eq!(f.lstClientes.items(ui).len(), 3);
    // "Sim": sai.
    let before = ui.roots().to_vec();
    fire(ui, f.btnExcluir.id, "on_click", EventArgs::None);
    let dialog = new_root(ui, &before).expect("a caixa abre");
    ui.set_modal_result(dialog, ModalResult::Yes);
    assert_eq!(f.lstClientes.items(ui), ["Bruno Lima", "Carla Dias"]);
}

#[test]
fn open_dialog_shows_the_chosen_picture() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmOpenDialogImage::create, FrmOpenDialogImage::components);
    let foto = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Landing/icon.png");
    fire(ui, f.dlgFoto.id, "on_select", EventArgs::List(vec![foto.display().to_string()]));
    assert_eq!(f.lblArquivo.text(ui), "icon.png");
}

#[test]
fn save_dialog_writes_the_file() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmSaveDialogExport::create, FrmSaveDialogExport::components);
    f.mmoAnotacoes.set_text(ui, "Comprar papel");
    let arquivo = std::env::temp_dir().join(format!("aylis_docs_usage_{}.txt", std::process::id()));
    fire(ui, f.dlgExportar.id, "on_select", EventArgs::List(vec![arquivo.display().to_string()]));
    assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), "Comprar papel");
    let _ = std::fs::remove_file(&arquivo);
    assert!(f.lblExportado.text(ui).starts_with("Exportado para"));
}

#[test]
fn clipboard_copies_the_coupon() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmClipboardCopy::create, FrmClipboardCopy::components);
    fire(ui, f.btnCopiar.id, "on_click", EventArgs::None);
    // Sem área de transferência (o teste não tem janela), o rótulo diz que não deu.
    assert!(!f.lblCopiado.text(ui).is_empty());
}

#[test]
fn local_storage_remembers_the_user() {
    let mut app = app();
    let ui = &mut app.ui;
    let seen = errors(ui);
    let f = open(ui, FrmLocalStorageRemember::create, FrmLocalStorageRemember::components);
    f.edtUsuario.set_text(ui, "ana");
    f.chkLembrar.set_checked(ui, true);
    fire(ui, f.btnEntrar.id, "on_click", EventArgs::None);
    assert_eq!(f.lsPreferencias.read(ui, "usuario", "").unwrap(), "ana");
    // Aberto de novo: o usuário volta.
    f.edtUsuario.set_text(ui, "");
    fire(ui, f.form.id, "on_show", EventArgs::None);
    assert_eq!(f.edtUsuario.text(ui), "ana");
    f.chkLembrar.set_checked(ui, false);
    fire(ui, f.btnEntrar.id, "on_click", EventArgs::None);
    assert!(!f.lsPreferencias.contains(ui, "usuario").unwrap());
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}

#[test]
fn virtual_list_binds_only_what_shows() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmVirtualListLog::create, FrmVirtualListLog::components);
    assert_eq!(f.vlRegistro.item_count(ui), 100_000);
    fire(ui, f.vlRegistro.id, "on_item_click", value(49_999i64));
    assert_eq!(f.lblLinha.text(ui), "Escolhida: 050000 · evento normal");
}

#[test]
fn toast_stack_warns_and_confirms() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmToastStackSaved::create, FrmToastStackSaved::components);
    fire(ui, f.btnSalvar.id, "on_click", EventArgs::None);
    f.edtEmpresa.set_text(ui, "Padaria Central");
    fire(ui, f.btnSalvar.id, "on_click", EventArgs::None);
    assert_eq!(f.tsAvisos.count(ui).unwrap(), 2);
}

#[test]
fn snackbar_undoes_the_archive() {
    let mut app = app();
    let ui = &mut app.ui;
    let f = open(ui, FrmSnackbarUndo::create, FrmSnackbarUndo::components);
    fire(ui, f.btnArquivar.id, "on_click", EventArgs::None);
    assert_eq!(f.lstMensagens.items(ui), ["Fatura de dezembro", "Boas-vindas"]);
    assert!(f.sbDesfazer.active(ui));
    fire(ui, f.sbDesfazer.id, "on_action", EventArgs::None);
    assert_eq!(f.lstMensagens.items(ui), ["Reunião às 10h", "Fatura de dezembro", "Boas-vindas"]);
}

#[test]
fn data_module_is_read_from_a_form() {
    let mut app = app();
    let ui = &mut app.ui;
    // O `on_create` do DataModule do início chega no `Application::run` (aqui não há `run`).
    let dm = DmDados::components(ui).expect("o dmDados nasce com o app");
    fire(ui, dm.form.id, "on_create", EventArgs::None);
    let f = open(ui, FrmDataModuleSummary::create, FrmDataModuleSummary::components);
    assert_eq!(f.lblResumo.text(ui), "3 produtos, 1 sem estoque");
}
