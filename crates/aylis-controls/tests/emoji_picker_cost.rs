//! O custo de pintar o `EmojiPicker` com o Direct2D numa janela de verdade (o cache dos desenhos
//! vive entre os quadros, como no app): o emoji colorido custa perto de 0,7 ms por desenho, e a
//! grade com ~40 à vista passava de 30 ms por quadro. O seletor guarda cada emoji desenhado e
//! desenha os novos até 8 ms por quadro (item 162). Cada medida sai antes e depois: o "antes" é
//! o mesmo canvas respondendo ao `caches_glyphs` como o teste manda ([`Glyphs`]), sem mexer no
//! seletor. Medido em release:
//! `cargo test --release -p aylis-controls --test emoji_picker_cost -- --ignored --nocapture`.
#![cfg(windows)]

use aylis_controls::*;
use aylis_core::*;

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: isize, menu: isize, inst: isize, param: isize) -> isize;
    fn DestroyWindow(hwnd: isize) -> i32;
}

/// O canvas de verdade, com o `caches_glyphs` respondido pelo teste: `true` faz o seletor
/// desenhar cada emoji direto em todo quadro (sem o cache nem o limite por quadro, o "antes" no
/// Direct2D); `false` o faz guardar a imagem de cada um (o caminho do Direct2D, no Skia).
struct Glyphs<'a> {
    inner: &'a mut dyn Canvas,
    caches_glyphs: bool,
}

impl Canvas for Glyphs<'_> {
    fn save(&mut self) {
        self.inner.save()
    }
    fn restore(&mut self) {
        self.inner.restore()
    }
    fn translate(&mut self, dx: f32, dy: f32) {
        self.inner.translate(dx, dy)
    }
    fn scale(&mut self, sx: f32, sy: f32) {
        self.inner.scale(sx, sy)
    }
    fn rotate(&mut self, degrees: f32) {
        self.inner.rotate(degrees)
    }
    fn clip_rect(&mut self, rect: RectF) {
        self.inner.clip_rect(rect)
    }
    fn save_layer(&mut self, opacity: f32) {
        self.inner.save_layer(opacity)
    }
    fn save_layer_blend(&mut self, opacity: f32, mode: aylis_core::BlendMode, bounds: RectF) {
        self.inner.save_layer_blend(opacity, mode, bounds)
    }
    fn fill_rect(&mut self, rect: RectF, radius: f32, brush: &Brush) {
        self.inner.fill_rect(rect, radius, brush)
    }
    fn stroke_rect(&mut self, rect: RectF, radius: f32, stroke: &Stroke) {
        self.inner.stroke_rect(rect, radius, stroke)
    }
    fn fill_ellipse(&mut self, rect: RectF, brush: &Brush) {
        self.inner.fill_ellipse(rect, brush)
    }
    fn stroke_ellipse(&mut self, rect: RectF, stroke: &Stroke) {
        self.inner.stroke_ellipse(rect, stroke)
    }
    fn draw_line(&mut self, from: PointF, to: PointF, stroke: &Stroke) {
        self.inner.draw_line(from, to, stroke)
    }
    fn draw_text(&mut self, text: &str, rect: RectF, style: &TextStyle) {
        self.inner.draw_text(text, rect, style)
    }
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> SizeF {
        self.inner.measure_text(text, style)
    }
    fn measure_text_wrapped(&mut self, text: &str, style: &TextStyle, max_width: f32) -> SizeF {
        self.inner.measure_text_wrapped(text, style, max_width)
    }
    fn draw_image(&mut self, image: &aylis_core::Image, src: RectF, dest: RectF, opacity: f32) {
        self.inner.draw_image(image, src, dest, opacity)
    }
    fn image_size(&mut self, image: &aylis_core::Image) -> Option<SizeF> {
        self.inner.image_size(image)
    }
    fn clip_round_rect(&mut self, rect: RectF, radius: f32) {
        self.inner.clip_round_rect(rect, radius)
    }
    fn fill_path(&mut self, path: &aylis_core::Path, brush: &Brush) {
        self.inner.fill_path(path, brush)
    }
    fn clip_path(&mut self, path: &aylis_core::Path, inverse: bool) {
        self.inner.clip_path(path, inverse)
    }
    fn backdrop_blur(&mut self, rect: RectF, radius: f32, blur: f32) -> bool {
        self.inner.backdrop_blur(rect, radius, blur)
    }
    fn begin_masked(&mut self, inverse: bool) -> bool {
        self.inner.begin_masked(inverse)
    }
    fn begin_mask(&mut self) {
        self.inner.begin_mask()
    }
    fn begin_luminance_mask(&mut self) {
        self.inner.begin_luminance_mask()
    }
    fn end_mask(&mut self) {
        self.inner.end_mask()
    }
    fn begin_cached(&mut self, key: u64, rect: RectF) -> bool {
        self.inner.begin_cached(key, rect)
    }
    fn end_cached(&mut self) {
        self.inner.end_cached()
    }
    fn caches_glyphs(&self) -> bool {
        self.caches_glyphs
    }
    fn forget_cached(&mut self, key: u64) {
        self.inner.forget_cached(key)
    }
    fn stroke_path(&mut self, path: &aylis_core::Path, stroke: &Stroke) {
        self.inner.stroke_path(path, stroke)
    }
    fn draw_shadow(&mut self, rect: RectF, radius: f32, shadow: &aylis_core::Shadow) {
        self.inner.draw_shadow(rect, radius, shadow)
    }
    fn device_scale(&self) -> f32 {
        self.inner.device_scale()
    }
    fn gpu_device(&self) -> Option<aylis_core::GpuDevice> {
        self.inner.gpu_device()
    }
    fn hdr_headroom(&self) -> f32 {
        self.inner.hdr_headroom()
    }
    fn draw_gpu_surface(&mut self, dest: RectF, surface: &aylis_core::GpuSurface) -> bool {
        self.inner.draw_gpu_surface(dest, surface)
    }
    fn gpu_state_changed(&mut self) {
        self.inner.gpu_state_changed()
    }
}

/// Pinta `form` em `canvas`, com o `caches_glyphs` trocado quando `glyphs` diz.
fn paint_with(ui: &mut Ui, form: ComponentId, canvas: &mut dyn Canvas, glyphs: Option<bool>) {
    match glyphs {
        Some(caches_glyphs) => ui.paint(form, &mut Glyphs { inner: canvas, caches_glyphs }),
        None => ui.paint(form, canvas),
    }
}

#[test]
#[ignore]
fn painting_the_picker_with_direct2d() {
    // O primeiro desenho do processo carrega a fonte de emoji (uma vez só, pago na primeira
    // abertura do app, com ou sem o cache): fica num aquecimento, senão cai na conta de quem
    // medir primeiro.
    picker_on_direct2d("aquecimento: a fonte de emoji carregada", None);
    picker_on_direct2d("antes, sem o cache", Some(true));
    picker_on_direct2d("depois, com o cache", None);
}

/// A medida no Direct2D numa janela: `glyphs` como em [`paint_with`].
fn picker_on_direct2d(label: &str, glyphs: Option<bool>) {
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: janela de teste sem pai, destruída no fim.
    let hwnd = unsafe { CreateWindowExW(0, class.as_ptr(), [0u16].as_ptr(), 0x8000_0000, 0, 0, 360, 420, 0, 0, 0, 0) };
    assert_ne!(hwnd, 0, "janela");
    let renderer = aylis_d2d::D2dRenderer::new().expect("Direct2D");
    let mut target = renderer.hwnd_target(hwnd, 360, 420, false).expect("alvo da janela");
    let mut ui = Ui::new();
    // Como na janela: os emojis novos dividem o limite do quadro.
    ui.set_live_paint(true);
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("e", 360.0, 420.0));
    ui.show(form).unwrap();
    let picker = ui.add(EmojiPicker::default(), form);
    ui.control_mut(picker).unwrap().set_align(Align::Client);
    ui.update_layout();
    // O quadro de um form vazio na mesma janela: o que sobra é do seletor.
    let empty = ui.add_root(Form::new("vazio", 360.0, 420.0));
    ui.show(empty).unwrap();
    ui.update_layout();
    let mut base = f64::MAX;
    for _ in 0..8 {
        let t = std::time::Instant::now();
        target.draw(&renderer, 360, 420, 1.0, Color::WHITE, None, |c, _| ui.paint(empty, c)).expect("quadro");
        base = base.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mut times = Vec::new();
    let mut inner = Vec::new();
    for _ in 0..60 {
        let t = std::time::Instant::now();
        target.draw(&renderer, 360, 420, 1.0, Color::WHITE, None, |c, _| {
            let p = std::time::Instant::now();
            paint_with(&mut ui, form, c, glyphs);
            inner.push(p.elapsed().as_secs_f64() * 1000.0);
        }).expect("quadro");
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        ui.invalidate_form(form);
    }
    let rest = times[50..].iter().cloned().fold(f64::MAX, f64::min);
    println!("EmojiPicker no Direct2D ({label}): primeiro quadro {:.1} ms, segundo {:.1} ms, depois de guardados todos {rest:.2} ms (o form vazio: {base:.1} ms; só a pintura no fim: {:.2} ms)", times[0], times[1], inner[50..].iter().cloned().fold(f64::MAX, f64::min));
    // SAFETY: a janela criada acima.
    unsafe { DestroyWindow(hwnd) };
}

/// A pintura sem renderizador (um `Canvas` que não desenha): a conta do próprio seletor.
#[test]
#[ignore]
fn the_picker_logic_without_drawing() {
    struct Nothing;
    impl Canvas for Nothing {
        fn save(&mut self) {}
        fn restore(&mut self) {}
        fn translate(&mut self, _: f32, _: f32) {}
        fn scale(&mut self, _: f32, _: f32) {}
        fn rotate(&mut self, _: f32) {}
        fn clip_rect(&mut self, _: RectF) {}
        fn save_layer(&mut self, _: f32) {}
        fn fill_rect(&mut self, _: RectF, _: f32, _: &Brush) {}
        fn stroke_rect(&mut self, _: RectF, _: f32, _: &Stroke) {}
        fn fill_ellipse(&mut self, _: RectF, _: &Brush) {}
        fn stroke_ellipse(&mut self, _: RectF, _: &Stroke) {}
        fn draw_line(&mut self, _: PointF, _: PointF, _: &Stroke) {}
        fn draw_text(&mut self, _: &str, _: RectF, _: &TextStyle) {}
        fn measure_text(&mut self, _: &str, _: &TextStyle) -> SizeF {
            SizeF::new(10.0, 10.0)
        }
    }
    let mut ui = Ui::new();
    // Como na janela: os emojis novos dividem o limite do quadro.
    ui.set_live_paint(true);
    aylis_controls::register(&mut ui);
    let form = ui.add_root(Form::new("e", 360.0, 420.0));
    ui.show(form).unwrap();
    let picker = ui.add(EmojiPicker::default(), form);
    ui.control_mut(picker).unwrap().set_align(Align::Client);
    ui.update_layout();
    let mut best = f64::MAX;
    for _ in 0..10 {
        let t = std::time::Instant::now();
        ui.paint(form, &mut Nothing);
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        ui.invalidate_form(form);
    }
    println!("EmojiPicker sem desenho: {best:.2} ms");
}

/// O mesmo no Skia (na CPU). O Skia guarda os glifos (`caches_glyphs`): o seletor não guarda a
/// imagem de cada emoji nem limita os novos por quadro, e todo quadro desenha os emojis à vista
/// direto pelo `draw_text` (guardar a imagem só encareceria o primeiro desenho). O "com o cache
/// de imagem" força o caminho do Direct2D, para conferir essa escolha.
#[test]
#[ignore]
fn painting_the_picker_with_skia() {
    // O aquecimento, como no Direct2D: a carga da fonte de emoji fica fora das duas contas.
    picker_on_skia("aquecimento: a fonte de emoji carregada", None);
    picker_on_skia("sem o cache de imagem, como no app", None);
    picker_on_skia("com o cache de imagem", Some(false));
}

/// A medida no Skia: `glyphs` como em [`paint_with`].
fn picker_on_skia(label: &str, glyphs: Option<bool>) {
    let renderer = aylis_skia::SkiaRenderer::new();
    let mut ui = Ui::new();
    // Como na janela: os emojis novos dividem o limite do quadro.
    ui.set_live_paint(true);
    aylis_controls::register(&mut ui);
    ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let form = ui.add_root(Form::new("e", 360.0, 420.0));
    ui.show(form).unwrap();
    let picker = ui.add(EmojiPicker::default(), form);
    ui.control_mut(picker).unwrap().set_align(Align::Client);
    ui.update_layout();
    // O quadro de um form vazio: o que sobra é do seletor.
    let empty = ui.add_root(Form::new("vazio", 360.0, 420.0));
    ui.show(empty).unwrap();
    ui.update_layout();
    let mut base = f64::MAX;
    for _ in 0..8 {
        let t = std::time::Instant::now();
        renderer.render_rgba(360, 420, 1.0, Color::WHITE, |c| ui.paint(empty, c)).expect("pixels");
        base = base.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mut times = Vec::new();
    let mut inner = Vec::new();
    for _ in 0..60 {
        let t = std::time::Instant::now();
        renderer
            .render_rgba(360, 420, 1.0, Color::WHITE, |c| {
                let p = std::time::Instant::now();
                paint_with(&mut ui, form, c, glyphs);
                inner.push(p.elapsed().as_secs_f64() * 1000.0);
            })
            .expect("pixels");
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        ui.invalidate_form(form);
    }
    let rest = times[50..].iter().cloned().fold(f64::MAX, f64::min);
    println!(
        "EmojiPicker no Skia ({label}): primeiro quadro {:.1} ms, segundo {:.1} ms, depois de guardados todos {rest:.2} ms (o form vazio: {base:.1} ms; só a pintura no fim: {:.2} ms)",
        times[0],
        times[1],
        inner[50..].iter().cloned().fold(f64::MAX, f64::min)
    );
}
