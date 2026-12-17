//! Onde a vista nativa (o WebView do sistema, o `<iframe>` no navegador) fica dentro de uma
//! caixa rolada: acompanha a rolagem uma vez só e leva o recorte da caixa (fora dela, não
//! aparece por cima do resto).

use aylis_controls::{Form, ScrollBox};
use aylis_core::{Align, PointF, Ui};
use aylis_webview::WebView;

#[test]
fn a_view_in_a_scrolled_box_moves_with_it_and_is_clipped_by_it() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    let scroll = ui.add(ScrollBox::default(), form);
    ui.control_mut(scroll).unwrap().set_align(Align::None).set_rect(0.0, 60.0, 400.0, 240.0);
    let web = ui.add(WebView::new("https://aylis.dev"), scroll);
    ui.control_mut(web).unwrap().set_align(Align::None).set_rect(10.0, 20.0, 200.0, 400.0);
    ui.layout();
    let slot = |ui: &Ui| ui.native_views(form).into_iter().find(|s| s.id == web).unwrap();
    assert_eq!((slot(&ui).rect.y, slot(&ui).clip.map(|c| c.y)), (80.0, Some(60.0)), "dentro da caixa, recortada pela borda de baixo");

    // Rola 50: a vista sobe 50 (não 100) e o recorte continua a caixa.
    ui.control_mut(scroll).unwrap().set_scroll_offset(PointF::new(0.0, 50.0));
    ui.invalidate();
    ui.layout();
    let s = slot(&ui);
    assert_eq!(s.rect.y, 30.0);
    assert_eq!(s.clip.map(|c| (c.y, c.bottom())), Some((60.0, 300.0)));
    assert!(s.visible);
}

/// A lista aberta de um ComboBox por cima da vista: a vista leva o buraco dela (a vista do
/// sistema fica acima do canvas e cobria a lista, como o seletor de idioma da Landing debaixo
/// do `<iframe>` do lingote). Fechada a lista, a vista volta inteira.
#[test]
fn an_open_combo_list_cuts_a_hole_in_the_view() {
    use aylis_controls::ComboBox;
    use aylis_core::PointerEvent;
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    let web = ui.add(WebView::new("https://aylis.dev"), form);
    ui.control_mut(web).unwrap().set_align(Align::None).set_rect(0.0, 40.0, 400.0, 260.0);
    let combo = ui.add(ComboBox::new(&["um", "dois", "três"]), form);
    ui.control_mut(combo).unwrap().set_align(Align::None).set_rect(10.0, 5.0, 150.0, 30.0);
    ui.layout();
    let slot = |ui: &Ui| ui.native_views(form).into_iter().find(|s| s.id == web).unwrap();
    assert!(slot(&ui).holes.is_empty());
    assert_eq!(slot(&ui).visible_parts(), None, "inteira");

    let at = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };
    ui.pointer_move(form, at(30.0, 15.0));
    ui.pointer_down(form, at(30.0, 15.0));
    ui.pointer_up(form, at(30.0, 15.0));
    ui.layout();
    assert!(ui.get::<ComboBox>(combo).unwrap().is_open());
    let s = slot(&ui);
    assert_eq!(s.holes.len(), 1, "a lista aberta");
    let hole = s.holes[0];
    assert!(hole.y < 40.0 + 260.0 && hole.bottom() > 40.0, "a lista desce sobre a vista: {hole:?}");
    let parts = s.visible_parts().unwrap();
    // As partes cobrem a vista menos a lista, sem sobreposição.
    let area: f32 = parts.iter().map(|p| p.width * p.height).sum();
    let cut = hole.intersect(s.rect).unwrap();
    assert!((area - (s.rect.width * s.rect.height - cut.width * cut.height)).abs() < 0.5, "área {area}");
    for (i, a) in parts.iter().enumerate() {
        assert!(s.rect.contains_rect(*a));
        assert!(a.intersect(hole).is_none(), "nada da lista fica coberto");
        for b in &parts[i + 1..] {
            assert!(a.intersect(*b).is_none());
        }
    }


    // Fechada (o clique fora), a vista volta inteira.
    ui.pointer_down(form, at(390.0, 20.0));
    ui.pointer_up(form, at(390.0, 20.0));
    ui.layout();
    assert!(!ui.get::<ComboBox>(combo).unwrap().is_open());
    assert!(slot(&ui).holes.is_empty());
}

/// O que vem depois da vista na ordem é desenhado por cima dela: um cartão, o véu de um modal, um
/// aviso. O contêiner que só arruma não cobre nada, e o aviso fechado também não.
#[test]
fn what_comes_after_the_view_cuts_a_hole_in_it() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    let page = ui.create("Layout", Some(form)).unwrap();
    ui.control_mut(page).unwrap().set_align(Align::Client);
    let before = ui.create("Panel", Some(page)).unwrap();
    ui.control_mut(before).unwrap().set_align(Align::None).set_rect(0.0, 0.0, 400.0, 300.0);
    let web = ui.add(WebView::new("https://aylis.dev"), page);
    ui.control_mut(web).unwrap().set_align(Align::None).set_rect(0.0, 40.0, 400.0, 260.0);
    ui.layout();
    let holes = |ui: &mut Ui| {
        ui.layout();
        ui.native_views(form).into_iter().find(|s| s.id == web).unwrap().holes
    };
    assert!(holes(&mut ui).is_empty(), "o que vem antes fica debaixo");

    // Um Layout por cima de tudo, vazio, e um vizinho encostado: nada.
    let over = ui.create("Layout", Some(form)).unwrap();
    ui.control_mut(over).unwrap().set_align(Align::None).set_rect(0.0, 0.0, 400.0, 300.0);
    let bar = ui.create("Panel", Some(page)).unwrap();
    ui.control_mut(bar).unwrap().set_align(Align::None).set_rect(0.0, 0.0, 400.0, 40.0);
    let toasts = ui.create("ToastStack", Some(form)).unwrap();
    ui.control_mut(toasts).unwrap().set_align(Align::None).set_rect(0.0, 0.0, 400.0, 300.0);
    let snack = ui.create("Snackbar", Some(form)).unwrap();
    ui.control_mut(snack).unwrap().set_align(Align::None).set_rect(20.0, 240.0, 360.0, 48.0);
    assert!(holes(&mut ui).is_empty(), "{:?}", holes(&mut ui));

    // O cartão dentro do Layout: só ele.
    let card = ui.create("Panel", Some(over)).unwrap();
    ui.control_mut(card).unwrap().set_align(Align::None).set_rect(100.0, 100.0, 80.0, 50.0);
    assert_eq!(holes(&mut ui).iter().map(|r| (r.x, r.y, r.width, r.height)).collect::<Vec<_>>(), [(100.0, 100.0, 80.0, 50.0)]);
    ui.set_prop(card, "visible", false).unwrap();
    assert!(holes(&mut ui).is_empty());
    ui.set_prop(snack, "active", true).unwrap();
    assert_eq!(holes(&mut ui).len(), 1, "o aviso aberto");
    ui.set_prop(snack, "active", false).unwrap();

    // O modal de dentro: o véu cobre a vista inteira.
    let question = ui.add_root(Form::new("q", 200.0, 100.0));
    ui.show_modal_in(question, form, |_, _| {}).unwrap();
    ui.layout();
    let slot = ui.native_views(form).into_iter().find(|s| s.id == web).unwrap();
    assert_eq!(slot.visible_parts(), Some(Vec::new()), "nada da página por cima do véu");
}

/// A dica aberta sobre a vista também é recortada nela, e volta ao fechar.
#[test]
fn an_open_hint_cuts_a_hole_in_the_view() {
    use aylis_core::PointerEvent;
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("f", 400.0, 300.0));
    let web = ui.add(WebView::new("https://aylis.dev"), form);
    ui.control_mut(web).unwrap().set_align(Align::None).set_rect(0.0, 40.0, 400.0, 260.0);
    let button = ui.create("Button", Some(form)).unwrap();
    ui.control_mut(button).unwrap().set_align(Align::None).set_rect(10.0, 5.0, 60.0, 30.0);
    ui.set_prop(button, "hint", "Recarrega a página").unwrap();
    ui.layout();
    let holes = |ui: &Ui| ui.native_views(form).into_iter().find(|s| s.id == web).unwrap().holes;
    let at = |x: f32, y: f32| PointerEvent { position: PointF::new(x, y), ..Default::default() };
    ui.pointer_move(form, at(20.0, 25.0));
    assert!(holes(&ui).is_empty());
    ui.set_time(2.0);
    ui.run_timers();
    assert!(ui.visible_hint(form).is_some());
    let hole = holes(&ui)[0];
    assert!(hole.x >= 20.0 && hole.y >= 40.0 && hole.width > 40.0 && hole.height > 10.0, "{hole:?}");
    ui.pointer_down(form, at(20.0, 25.0));
    assert!(holes(&ui).is_empty());
}
