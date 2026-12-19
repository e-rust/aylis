//! O indicador (ponto ou número) desenhado sobre um ícone RGBA: o da bandeja e o do botão na
//! barra de tarefas. O desenho (suavizado, no canto pedido) é o do núcleo
//! ([`aylis_core::tray::draw_badge`]), que os testes conferem sem janela.

/// Desenha o indicador no canto de cima à direita (`size` = a fração do ícone que ele ocupa;
/// 1 = o ícone inteiro), como sempre no botão da barra de tarefas.
pub(crate) fn draw(px: &mut [u8], w: u32, h: u32, badge: &str, color: aylis_core::Color, size: f32) {
    aylis_core::tray::draw_badge(px, w, h, badge, color, size, aylis_core::tray::BadgePosition::TopRight);
}
