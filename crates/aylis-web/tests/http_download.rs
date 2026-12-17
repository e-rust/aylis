//! O `download` do `HttpClient` no navegador: o arquivo sai pelo download dele (um link com o nome),
//! e o `max_response_size` vale. Rodar: como o `web_canvas.rs`.
#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::rc::Rc;

use aylis_core::Ui;
use aylis_core::providers::HttpRequest;
use aylis_providers::net::HttpClient;
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn a_download_leaves_through_the_browser() {
    let window = web_sys::window().unwrap();
    let document = window.document().unwrap();
    let origin = window.location().origin().unwrap();
    // O nome e o endereço do link clicado; o navegador não baixa nada no teste.
    let seen = Rc::new(RefCell::new(None));
    let saw = seen.clone();
    let on_click = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        e.prevent_default();
        let link: web_sys::Element = e.target().unwrap().unchecked_into();
        *saw.borrow_mut() = Some((link.get_attribute("download").unwrap(), link.get_attribute("href").unwrap()));
    });
    document.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref()).unwrap();

    let mut ui = Ui::new();
    let http = ui.add_root(HttpClient::default());
    let page = HttpClient::fetch(&ui, http, HttpRequest::get(&origin)).await.unwrap();
    assert!(!page.body.is_empty());
    let reply = HttpClient::fetch(&ui, http, HttpRequest::get(&origin).save_to("C:\\fotos\\ação.html")).await.unwrap();
    assert!(reply.body.is_empty());
    assert_eq!(reply.file.as_deref(), Some("ação.html".as_ref()));
    let (name, url) = seen.borrow_mut().take().unwrap();
    assert_eq!(name, "ação.html");
    let saved = HttpClient::fetch(&ui, http, HttpRequest::get(&origin)).await.unwrap();
    assert_eq!(saved.body, page.body);
    assert!(url.starts_with("blob:"), "{url}");

    // Maior que o limite, nada sai.
    ui.set_prop(http, "max_response_size", 10).unwrap();
    assert!(HttpClient::fetch(&ui, http, HttpRequest::get(&origin).save_to("x")).await.is_err());
    assert!(seen.borrow().is_none());
    document.remove_event_listener_with_callback("click", on_click.as_ref().unchecked_ref()).unwrap();
}
