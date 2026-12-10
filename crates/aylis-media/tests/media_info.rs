//! O `MediaInfo` trocando de provedor de tags: o mesmo arquivo é lido de novo pelo provedor
//! novo (trocar de biblioteca sem mexer em quem usa).

use std::time::{Duration, Instant};

use aylis_controls::Form;
use aylis_core::providers::{MediaInput, MediaTags, MediaTagsProvider, Provided, TagReader};
use aylis_core::*;

/// Um provedor que dá a todo arquivo o título com o próprio nome.
struct Named(&'static str);

impl Component for Named {
    fn class_name(&self) -> &'static str {
        "TestNamedTags"
    }
    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::MediaTags(self))
    }
}

impl MediaTagsProvider for Named {
    fn tag_reader(&self) -> TagReader {
        let name = self.0;
        std::sync::Arc::new(move |_: &MediaInput| Ok(MediaTags { title: name.into(), ..Default::default() }))
    }
}

fn wait_title(ui: &mut Ui, info: ComponentId, title: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        ui.process_posted();
        if ui.get_prop(info, "title").unwrap() == PropValue::from(title) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn switching_the_tags_provider_reads_the_file_again() {
    let mut ui = Ui::new();
    aylis_controls::register(&mut ui);
    aylis_media::register(&mut ui);
    let form = ui.add_root(Form::new("frm", 400.0, 300.0));
    let one = ui.add(Named("um"), form);
    let two = ui.add(Named("dois"), form);
    let info = ui.create("MediaInfo", Some(form)).unwrap();
    ui.set_prop(info, "provider", PropValue::Component(Some(one))).unwrap();
    ui.set_prop(info, "file", "musica.mp3").unwrap();
    assert!(wait_title(&mut ui, info, "um"));
    ui.set_prop(info, "provider", PropValue::Component(Some(two))).unwrap();
    assert!(wait_title(&mut ui, info, "dois"), "as tags ficaram as do provedor antigo: {:?}", ui.get_prop(info, "title"));
}
