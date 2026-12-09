//! O que a IDE do Aylis refaz a cada "Gerar código" (não edite): o acesso tipado aos
//! componentes, a struct de cada form e o registro. O código dos forms é seu, em
//! `src/forms/`.

use aylis::prelude::Ui;

pub mod components;
pub use components::*;

#[path = "../src/forms/principal.rs"]
pub mod principal;

#[path = "../src/forms/button_confirm.rs"]
pub mod button_confirm;

#[path = "../src/forms/calendar_delivery.rs"]
pub mod calendar_delivery;

#[path = "../src/forms/chart_code.rs"]
pub mod chart_code;

#[path = "../src/forms/check_box_terms.rs"]
pub mod check_box_terms;

#[path = "../src/forms/chip_group_filter.rs"]
pub mod chip_group_filter;

#[path = "../src/forms/client_data_set_before_post.rs"]
pub mod client_data_set_before_post;

#[path = "../src/forms/clipboard_copy.rs"]
pub mod clipboard_copy;

#[path = "../src/forms/color_picker_tag.rs"]
pub mod color_picker_tag;

#[path = "../src/forms/combo_box_dataset.rs"]
pub mod combo_box_dataset;

#[path = "../src/forms/combo_box_free_text.rs"]
pub mod combo_box_free_text;

#[path = "../src/forms/data_grid_open.rs"]
pub mod data_grid_open;

#[path = "../src/forms/data_module_data.rs"]
pub mod data_module_data;

#[path = "../src/forms/data_module_summary.rs"]
pub mod data_module_summary;

#[path = "../src/forms/data_navigator_guard.rs"]
pub mod data_navigator_guard;

#[path = "../src/forms/data_source_status.rs"]
pub mod data_source_status;

#[path = "../src/forms/date_edit_range.rs"]
pub mod date_edit_range;

#[path = "../src/forms/db_chart_sales.rs"]
pub mod db_chart_sales;

#[path = "../src/forms/edit_email.rs"]
pub mod edit_email;

#[path = "../src/forms/edit_search.rs"]
pub mod edit_search;

#[path = "../src/forms/expander_filters.rs"]
pub mod expander_filters;

#[path = "../src/forms/field_validate.rs"]
pub mod field_validate;

#[path = "../src/forms/form_close_query.rs"]
pub mod form_close_query;

#[path = "../src/forms/list_box_tasks.rs"]
pub mod list_box_tasks;

#[path = "../src/forms/list_view_contacts.rs"]
pub mod list_view_contacts;

#[path = "../src/forms/local_storage_remember.rs"]
pub mod local_storage_remember;

#[path = "../src/forms/main_menu_editor.rs"]
pub mod main_menu_editor;

#[path = "../src/forms/markdown_preview.rs"]
pub mod markdown_preview;

#[path = "../src/forms/memo_counter.rs"]
pub mod memo_counter;

#[path = "../src/forms/message_dialog_delete.rs"]
pub mod message_dialog_delete;

#[path = "../src/forms/number_box_total.rs"]
pub mod number_box_total;

#[path = "../src/forms/open_dialog_image.rs"]
pub mod open_dialog_image;

#[path = "../src/forms/otp_input_verify.rs"]
pub mod otp_input_verify;

#[path = "../src/forms/page_control_wizard.rs"]
pub mod page_control_wizard;

#[path = "../src/forms/pagination_pages.rs"]
pub mod pagination_pages;

#[path = "../src/forms/popup_menu_list.rs"]
pub mod popup_menu_list;

#[path = "../src/forms/radio_button_payment.rs"]
pub mod radio_button_payment;

#[path = "../src/forms/radio_group_shipping.rs"]
pub mod radio_group_shipping;

#[path = "../src/forms/range_slider_price.rs"]
pub mod range_slider_price;

#[path = "../src/forms/rating_feedback.rs"]
pub mod rating_feedback;

#[path = "../src/forms/save_dialog_export.rs"]
pub mod save_dialog_export;

#[path = "../src/forms/segmented_control_period.rs"]
pub mod segmented_control_period;

#[path = "../src/forms/snackbar_undo.rs"]
pub mod snackbar_undo;

#[path = "../src/forms/stepper_order.rs"]
pub mod stepper_order;

#[path = "../src/forms/switch_notifications.rs"]
pub mod switch_notifications;

#[path = "../src/forms/tab_control_lazy.rs"]
pub mod tab_control_lazy;

#[path = "../src/forms/tab_strip_documents.rs"]
pub mod tab_strip_documents;

#[path = "../src/forms/time_edit_hours.rs"]
pub mod time_edit_hours;

#[path = "../src/forms/timer_autosave.rs"]
pub mod timer_autosave;

#[path = "../src/forms/timer_progress.rs"]
pub mod timer_progress;

#[path = "../src/forms/toast_stack_saved.rs"]
pub mod toast_stack_saved;

#[path = "../src/forms/tool_bar_status.rs"]
pub mod tool_bar_status;

#[path = "../src/forms/track_bar_volume.rs"]
pub mod track_bar_volume;

#[path = "../src/forms/tree_view_categories.rs"]
pub mod tree_view_categories;

#[path = "../src/forms/virtual_list_log.rs"]
pub mod virtual_list_log;

/// Registra as classes dos forms (cada form aberto ganha a instância dele), os handlers e
/// as classes dos pacotes de código.
pub fn register(ui: &mut Ui) {
    ui.register_form_class("frmPrincipal", FrmPrincipal::bind);
    ui.register_form_class("frmButtonConfirm", FrmButtonConfirm::bind);
    ui.register_handler("frmButtonConfirm.btn_cancelar_pedido_click", aylis::prelude::instances::form_handler(FrmButtonConfirm::btn_cancelar_pedido_click));
    ui.register_form_class("frmCalendarDelivery", FrmCalendarDelivery::bind);
    ui.register_handler("frmCalendarDelivery.cal_entrega_change", aylis::prelude::instances::form_handler(FrmCalendarDelivery::cal_entrega_change));
    ui.register_form_class("frmChartCode", FrmChartCode::bind);
    ui.register_handler("frmChartCode.form_show", aylis::prelude::instances::form_handler(FrmChartCode::form_show));
    ui.register_handler("frmChartCode.ch_acessos_click", aylis::prelude::instances::form_handler(FrmChartCode::ch_acessos_click));
    ui.register_form_class("frmCheckBoxTerms", FrmCheckBoxTerms::bind);
    ui.register_handler("frmCheckBoxTerms.chk_aceito_change", aylis::prelude::instances::form_handler(FrmCheckBoxTerms::chk_aceito_change));
    ui.register_form_class("frmChipGroupFilter", FrmChipGroupFilter::bind);
    ui.register_handler("frmChipGroupFilter.form_show", aylis::prelude::instances::form_handler(FrmChipGroupFilter::form_show));
    ui.register_handler("frmChipGroupFilter.chp_filtros_change", aylis::prelude::instances::form_handler(FrmChipGroupFilter::chp_filtros_change));
    ui.register_form_class("frmClientDataSetBeforePost", FrmClientDataSetBeforePost::bind);
    ui.register_handler("frmClientDataSetBeforePost.cds_clientes_before_post", aylis::prelude::instances::form_handler(FrmClientDataSetBeforePost::cds_clientes_before_post));
    ui.register_form_class("frmClipboardCopy", FrmClipboardCopy::bind);
    ui.register_handler("frmClipboardCopy.btn_copiar_click", aylis::prelude::instances::form_handler(FrmClipboardCopy::btn_copiar_click));
    ui.register_form_class("frmColorPickerTag", FrmColorPickerTag::bind);
    ui.register_handler("frmColorPickerTag.cp_cor_change", aylis::prelude::instances::form_handler(FrmColorPickerTag::cp_cor_change));
    ui.register_form_class("frmComboBoxDataset", FrmComboBoxDataset::bind);
    ui.register_handler("frmComboBoxDataset.form_show", aylis::prelude::instances::form_handler(FrmComboBoxDataset::form_show));
    ui.register_handler("frmComboBoxDataset.cmb_cidade_change", aylis::prelude::instances::form_handler(FrmComboBoxDataset::cmb_cidade_change));
    ui.register_form_class("frmComboBoxFreeText", FrmComboBoxFreeText::bind);
    ui.register_handler("frmComboBoxFreeText.cmb_categoria_change", aylis::prelude::instances::form_handler(FrmComboBoxFreeText::cmb_categoria_change));
    ui.register_form_class("frmDataGridOpen", FrmDataGridOpen::bind);
    ui.register_handler("frmDataGridOpen.form_show", aylis::prelude::instances::form_handler(FrmDataGridOpen::form_show));
    ui.register_handler("frmDataGridOpen.grd_pedidos_dbl_click", aylis::prelude::instances::form_handler(FrmDataGridOpen::grd_pedidos_dbl_click));
    ui.register_form_class("dmDados", DmDados::bind);
    ui.register_handler("dmDados.dm_dados_create", aylis::prelude::instances::form_handler(DmDados::dm_dados_create));
    ui.register_form_class("frmDataModuleSummary", FrmDataModuleSummary::bind);
    ui.register_handler("frmDataModuleSummary.form_show", aylis::prelude::instances::form_handler(FrmDataModuleSummary::form_show));
    ui.register_form_class("frmDataNavigatorGuard", FrmDataNavigatorGuard::bind);
    ui.register_handler("frmDataNavigatorGuard.form_show", aylis::prelude::instances::form_handler(FrmDataNavigatorGuard::form_show));
    ui.register_handler("frmDataNavigatorGuard.nav_notas_before_action", aylis::prelude::instances::form_handler(FrmDataNavigatorGuard::nav_notas_before_action));
    ui.register_handler("frmDataNavigatorGuard.nav_notas_error", aylis::prelude::instances::form_handler(FrmDataNavigatorGuard::nav_notas_error));
    ui.register_form_class("frmDataSourceStatus", FrmDataSourceStatus::bind);
    ui.register_handler("frmDataSourceStatus.form_show", aylis::prelude::instances::form_handler(FrmDataSourceStatus::form_show));
    ui.register_handler("frmDataSourceStatus.ds_produtos_data_change", aylis::prelude::instances::form_handler(FrmDataSourceStatus::ds_produtos_data_change));
    ui.register_handler("frmDataSourceStatus.ds_produtos_state_change", aylis::prelude::instances::form_handler(FrmDataSourceStatus::ds_produtos_state_change));
    ui.register_form_class("frmDateEditRange", FrmDateEditRange::bind);
    ui.register_handler("frmDateEditRange.periodo_change", aylis::prelude::instances::form_handler(FrmDateEditRange::periodo_change));
    ui.register_form_class("frmDBChartSales", FrmDBChartSales::bind);
    ui.register_handler("frmDBChartSales.form_show", aylis::prelude::instances::form_handler(FrmDBChartSales::form_show));
    ui.register_handler("frmDBChartSales.ch_vendas_hover", aylis::prelude::instances::form_handler(FrmDBChartSales::ch_vendas_hover));
    ui.register_form_class("frmEditEmail", FrmEditEmail::bind);
    ui.register_handler("frmEditEmail.edt_email_change", aylis::prelude::instances::form_handler(FrmEditEmail::edt_email_change));
    ui.register_handler("frmEditEmail.edt_email_exit", aylis::prelude::instances::form_handler(FrmEditEmail::edt_email_exit));
    ui.register_handler("frmEditEmail.btn_enviar_click", aylis::prelude::instances::form_handler(FrmEditEmail::btn_enviar_click));
    ui.register_form_class("frmEditSearch", FrmEditSearch::bind);
    ui.register_handler("frmEditSearch.edt_busca_change", aylis::prelude::instances::form_handler(FrmEditSearch::edt_busca_change));
    ui.register_form_class("frmExpanderFilters", FrmExpanderFilters::bind);
    ui.register_handler("frmExpanderFilters.exp_filtros_change", aylis::prelude::instances::form_handler(FrmExpanderFilters::exp_filtros_change));
    ui.register_form_class("frmFieldValidate", FrmFieldValidate::bind);
    ui.register_handler("frmFieldValidate.cds_produtos_ean_validate", aylis::prelude::instances::form_handler(FrmFieldValidate::cds_produtos_ean_validate));
    ui.register_form_class("frmFormCloseQuery", FrmFormCloseQuery::bind);
    ui.register_handler("frmFormCloseQuery.form_close_query", aylis::prelude::instances::form_handler(FrmFormCloseQuery::form_close_query));
    ui.register_handler("frmFormCloseQuery.edt_nome_change", aylis::prelude::instances::form_handler(FrmFormCloseQuery::edt_nome_change));
    ui.register_handler("frmFormCloseQuery.btn_salvar_click", aylis::prelude::instances::form_handler(FrmFormCloseQuery::btn_salvar_click));
    ui.register_form_class("frmListBoxTasks", FrmListBoxTasks::bind);
    ui.register_handler("frmListBoxTasks.btn_adicionar_click", aylis::prelude::instances::form_handler(FrmListBoxTasks::btn_adicionar_click));
    ui.register_handler("frmListBoxTasks.btn_remover_click", aylis::prelude::instances::form_handler(FrmListBoxTasks::btn_remover_click));
    ui.register_handler("frmListBoxTasks.lst_tarefas_change", aylis::prelude::instances::form_handler(FrmListBoxTasks::lst_tarefas_change));
    ui.register_form_class("frmListViewContacts", FrmListViewContacts::bind);
    ui.register_handler("frmListViewContacts.form_show", aylis::prelude::instances::form_handler(FrmListViewContacts::form_show));
    ui.register_handler("frmListViewContacts.lv_contatos_item_click", aylis::prelude::instances::form_handler(FrmListViewContacts::lv_contatos_item_click));
    ui.register_form_class("frmLocalStorageRemember", FrmLocalStorageRemember::bind);
    ui.register_handler("frmLocalStorageRemember.form_show", aylis::prelude::instances::form_handler(FrmLocalStorageRemember::form_show));
    ui.register_handler("frmLocalStorageRemember.btn_entrar_click", aylis::prelude::instances::form_handler(FrmLocalStorageRemember::btn_entrar_click));
    ui.register_form_class("frmMainMenuEditor", FrmMainMenuEditor::bind);
    ui.register_handler("frmMainMenuEditor.mnu_novo_click", aylis::prelude::instances::form_handler(FrmMainMenuEditor::mnu_novo_click));
    ui.register_handler("frmMainMenuEditor.mnu_quebrar_click", aylis::prelude::instances::form_handler(FrmMainMenuEditor::mnu_quebrar_click));
    ui.register_form_class("frmMarkdownPreview", FrmMarkdownPreview::bind);
    ui.register_handler("frmMarkdownPreview.mmo_fonte_change", aylis::prelude::instances::form_handler(FrmMarkdownPreview::mmo_fonte_change));
    ui.register_form_class("frmMemoCounter", FrmMemoCounter::bind);
    ui.register_handler("frmMemoCounter.btn_conferido_click", aylis::prelude::instances::form_handler(FrmMemoCounter::btn_conferido_click));
    ui.register_handler("frmMemoCounter.mmo_observacoes_change", aylis::prelude::instances::form_handler(FrmMemoCounter::mmo_observacoes_change));
    ui.register_form_class("frmMessageDialogDelete", FrmMessageDialogDelete::bind);
    ui.register_handler("frmMessageDialogDelete.dlg_excluir_close", aylis::prelude::instances::form_handler(FrmMessageDialogDelete::dlg_excluir_close));
    ui.register_handler("frmMessageDialogDelete.btn_excluir_click", aylis::prelude::instances::form_handler(FrmMessageDialogDelete::btn_excluir_click));
    ui.register_form_class("frmNumberBoxTotal", FrmNumberBoxTotal::bind);
    ui.register_handler("frmNumberBoxTotal.nb_quantidade_change", aylis::prelude::instances::form_handler(FrmNumberBoxTotal::nb_quantidade_change));
    ui.register_form_class("frmOpenDialogImage", FrmOpenDialogImage::bind);
    ui.register_handler("frmOpenDialogImage.dlg_foto_select", aylis::prelude::instances::form_handler(FrmOpenDialogImage::dlg_foto_select));
    ui.register_handler("frmOpenDialogImage.btn_escolher_click", aylis::prelude::instances::form_handler(FrmOpenDialogImage::btn_escolher_click));
    ui.register_form_class("frmOtpInputVerify", FrmOtpInputVerify::bind);
    ui.register_handler("frmOtpInputVerify.otp_codigo_complete", aylis::prelude::instances::form_handler(FrmOtpInputVerify::otp_codigo_complete));
    ui.register_form_class("frmPageControlWizard", FrmPageControlWizard::bind);
    ui.register_handler("frmPageControlWizard.btn_proximo_click", aylis::prelude::instances::form_handler(FrmPageControlWizard::btn_proximo_click));
    ui.register_handler("frmPageControlWizard.btn_voltar_click", aylis::prelude::instances::form_handler(FrmPageControlWizard::btn_voltar_click));
    ui.register_form_class("frmPaginationPages", FrmPaginationPages::bind);
    ui.register_handler("frmPaginationPages.form_show", aylis::prelude::instances::form_handler(FrmPaginationPages::form_show));
    ui.register_handler("frmPaginationPages.pag_clientes_change", aylis::prelude::instances::form_handler(FrmPaginationPages::pag_clientes_change));
    ui.register_form_class("frmPopupMenuList", FrmPopupMenuList::bind);
    ui.register_handler("frmPopupMenuList.mnu_remover_click", aylis::prelude::instances::form_handler(FrmPopupMenuList::mnu_remover_click));
    ui.register_form_class("frmRadioButtonPayment", FrmRadioButtonPayment::bind);
    ui.register_handler("frmRadioButtonPayment.forma_change", aylis::prelude::instances::form_handler(FrmRadioButtonPayment::forma_change));
    ui.register_form_class("frmRadioGroupShipping", FrmRadioGroupShipping::bind);
    ui.register_handler("frmRadioGroupShipping.rg_frete_change", aylis::prelude::instances::form_handler(FrmRadioGroupShipping::rg_frete_change));
    ui.register_form_class("frmRangeSliderPrice", FrmRangeSliderPrice::bind);
    ui.register_handler("frmRangeSliderPrice.rs_preco_change", aylis::prelude::instances::form_handler(FrmRangeSliderPrice::rs_preco_change));
    ui.register_form_class("frmRatingFeedback", FrmRatingFeedback::bind);
    ui.register_handler("frmRatingFeedback.rt_nota_change", aylis::prelude::instances::form_handler(FrmRatingFeedback::rt_nota_change));
    ui.register_form_class("frmSaveDialogExport", FrmSaveDialogExport::bind);
    ui.register_handler("frmSaveDialogExport.dlg_exportar_select", aylis::prelude::instances::form_handler(FrmSaveDialogExport::dlg_exportar_select));
    ui.register_handler("frmSaveDialogExport.btn_exportar_click", aylis::prelude::instances::form_handler(FrmSaveDialogExport::btn_exportar_click));
    ui.register_form_class("frmSegmentedControlPeriod", FrmSegmentedControlPeriod::bind);
    ui.register_handler("frmSegmentedControlPeriod.sg_periodo_change", aylis::prelude::instances::form_handler(FrmSegmentedControlPeriod::sg_periodo_change));
    ui.register_form_class("frmSnackbarUndo", FrmSnackbarUndo::bind);
    ui.register_handler("frmSnackbarUndo.sb_desfazer_action", aylis::prelude::instances::form_handler(FrmSnackbarUndo::sb_desfazer_action));
    ui.register_handler("frmSnackbarUndo.btn_arquivar_click", aylis::prelude::instances::form_handler(FrmSnackbarUndo::btn_arquivar_click));
    ui.register_form_class("frmStepperOrder", FrmStepperOrder::bind);
    ui.register_handler("frmStepperOrder.btn_avancar_click", aylis::prelude::instances::form_handler(FrmStepperOrder::btn_avancar_click));
    ui.register_form_class("frmSwitchNotifications", FrmSwitchNotifications::bind);
    ui.register_handler("frmSwitchNotifications.sw_notificar_change", aylis::prelude::instances::form_handler(FrmSwitchNotifications::sw_notificar_change));
    ui.register_form_class("frmTabControlLazy", FrmTabControlLazy::bind);
    ui.register_handler("frmTabControlLazy.tc_cliente_change", aylis::prelude::instances::form_handler(FrmTabControlLazy::tc_cliente_change));
    ui.register_handler("frmTabControlLazy.tab_historico_show", aylis::prelude::instances::form_handler(FrmTabControlLazy::tab_historico_show));
    ui.register_form_class("frmTabStripDocuments", FrmTabStripDocuments::bind);
    ui.register_handler("frmTabStripDocuments.ts_documentos_change", aylis::prelude::instances::form_handler(FrmTabStripDocuments::ts_documentos_change));
    ui.register_handler("frmTabStripDocuments.ts_documentos_close", aylis::prelude::instances::form_handler(FrmTabStripDocuments::ts_documentos_close));
    ui.register_handler("frmTabStripDocuments.ts_documentos_add", aylis::prelude::instances::form_handler(FrmTabStripDocuments::ts_documentos_add));
    ui.register_form_class("frmTimeEditHours", FrmTimeEditHours::bind);
    ui.register_handler("frmTimeEditHours.tm_horario_change", aylis::prelude::instances::form_handler(FrmTimeEditHours::tm_horario_change));
    ui.register_form_class("frmTimerAutosave", FrmTimerAutosave::bind);
    ui.register_handler("frmTimerAutosave.tmr_salvar_timer", aylis::prelude::instances::form_handler(FrmTimerAutosave::tmr_salvar_timer));
    ui.register_handler("frmTimerAutosave.mmo_texto_change", aylis::prelude::instances::form_handler(FrmTimerAutosave::mmo_texto_change));
    ui.register_form_class("frmTimerProgress", FrmTimerProgress::bind);
    ui.register_handler("frmTimerProgress.tmr_copia_timer", aylis::prelude::instances::form_handler(FrmTimerProgress::tmr_copia_timer));
    ui.register_handler("frmTimerProgress.btn_copiar_click", aylis::prelude::instances::form_handler(FrmTimerProgress::btn_copiar_click));
    ui.register_form_class("frmToastStackSaved", FrmToastStackSaved::bind);
    ui.register_handler("frmToastStackSaved.btn_salvar_click", aylis::prelude::instances::form_handler(FrmToastStackSaved::btn_salvar_click));
    ui.register_form_class("frmToolBarStatus", FrmToolBarStatus::bind);
    ui.register_handler("frmToolBarStatus.btn_novo_click", aylis::prelude::instances::form_handler(FrmToolBarStatus::btn_novo_click));
    ui.register_handler("frmToolBarStatus.btn_maiusculas_click", aylis::prelude::instances::form_handler(FrmToolBarStatus::btn_maiusculas_click));
    ui.register_handler("frmToolBarStatus.mmo_editor_change", aylis::prelude::instances::form_handler(FrmToolBarStatus::mmo_editor_change));
    ui.register_form_class("frmTrackBarVolume", FrmTrackBarVolume::bind);
    ui.register_handler("frmTrackBarVolume.tb_volume_change", aylis::prelude::instances::form_handler(FrmTrackBarVolume::tb_volume_change));
    ui.register_form_class("frmTreeViewCategories", FrmTreeViewCategories::bind);
    ui.register_handler("frmTreeViewCategories.form_show", aylis::prelude::instances::form_handler(FrmTreeViewCategories::form_show));
    ui.register_handler("frmTreeViewCategories.tv_categorias_change", aylis::prelude::instances::form_handler(FrmTreeViewCategories::tv_categorias_change));
    ui.register_form_class("frmVirtualListLog", FrmVirtualListLog::bind);
    ui.register_handler("frmVirtualListLog.form_show", aylis::prelude::instances::form_handler(FrmVirtualListLog::form_show));
    ui.register_handler("frmVirtualListLog.vl_registro_bind", aylis::prelude::instances::form_handler(FrmVirtualListLog::vl_registro_bind));
    ui.register_handler("frmVirtualListLog.vl_registro_item_click", aylis::prelude::instances::form_handler(FrmVirtualListLog::vl_registro_item_click));
}
