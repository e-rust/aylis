//! O SVG aninhado (visuais B1 e a decisão D12 da auditoria): o texto com milhares de níveis é
//! recusado sem estourar a pilha, e o desenho segue até 100 níveis (eram 32), na pilha de 1 MB
//! da thread principal do Windows.

use aylis_vector::SvgImage;

fn nested(levels: usize) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'>{}<rect width='5' height='5'/>{}</svg>", "<g>".repeat(levels), "</g>".repeat(levels))
}

fn on_small_stack<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new().stack_size(1 << 20).spawn(f).unwrap().join().unwrap()
}

#[test]
fn deep_nesting_is_refused_without_overflowing_the_stack() {
    let refused = on_small_stack(|| SvgImage::parse(&nested(5000)).err());
    assert!(refused.is_some_and(|e| e.contains("aninhado")));
}

#[test]
fn the_drawing_follows_100_levels() {
    let shapes = on_small_stack(|| SvgImage::parse(&nested(95)).map(|i| i.shape_count()));
    assert_eq!(shapes, Ok(1), "o retângulo do nível 95 aparece");
    let deeper = on_small_stack(|| SvgImage::parse(&nested(400)).map(|i| i.shape_count()));
    assert_eq!(deeper, Ok(0), "abaixo de 100 níveis o desenho para, sem erro");
}
