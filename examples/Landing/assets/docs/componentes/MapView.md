# MapView

![MapView](img/MapView.png)

Mapa interativo de blocos (como os mapas da web): arrastar, aproximar com a roda e marcadores nas coordenadas.

**Paleta:** Additional · **controle visual** · também tem as [propriedades e eventos comuns a todo controle](controles.md)

## Propriedades

### Aparência

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `dark_filter` | Filtro escuro | lógico | No tema escuro, os blocos invertidos com as cores de volta (desligado: como o servidor manda). |
| `offline_notice` | Aviso de sem conexão | lógico | Avisa por cima do mapa quando os blocos não chegam (sem internet, o servidor fora do ar); some quando um deles chega. |

### Comportamento

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `interactive` | Reage ao mouse | lógico | Desligado, o mapa é só imagem: não arrasta nem dá zoom, e a roda e o clique passam para quem está por baixo. |

### Dados

| Propriedade | No Object Inspector | Tipo | O que faz |
|---|---|---|---|
| `latitude` | Latitude | número | A latitude do centro do mapa, em graus (negativa ao sul). |
| `longitude` | Longitude | número | A longitude do centro do mapa, em graus (negativa a oeste). |
| `zoom` | Zoom | número | 1 (o mundo) a 19 (a rua); pode ser fracionário. |
| `markers` | Marcadores | lista de `MapMarker` | Os marcadores, em JSON: `[{"latitude": -23.56, "longitude": -46.65, "label": "MASP"}]` (`MapMarker`). |
| `lines` | Linhas | lista de `MapLine` | As linhas, em JSON (`MapLine`): `[{"points": [{"latitude": ..., "longitude": ...}], "color": "primary", "width": 4, "dashed": true}]`. |
| `layers` | Camadas | lista de `MapLayer` | As camadas por cima do mapa, em JSON (`MapLayer`): `[{"url": "https://tiles.exemplo.com/{z}/{x}/{y}.png", "max_zoom": 12, "attribution": "Exemplo"}]`. |
| `provider` | Provedor | componente | Quem fornece os blocos (um provedor de mapa, item 25): o endereço e o crédito são os dele; sem ele, os do OpenStreetMap (`TileServer`). |

## Eventos

| Evento | Quando | No Object Inspector | Pergunta |
|---|---|---|---|
| `on_move` | — | Ao mover |  |
| `on_map_click` | — | — |  |
| `on_marker_drag` | — | — |  |
| `on_marker_move` | — | — |  |

## Em código

No form, o `MapView1` com o evento ligado (no Object Inspector, na aba Eventos):

```json
{ "class": "MapView", "name": "MapView1", "on_move": "map_view1_move" }
```

E o handler, um método do form (`self.MapView1` já é um `MapView`):

```rust
impl FrmPrincipal {
    pub fn map_view1_move(&mut self, _ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) {
        println!("MapView1: on_move");
    }
}
```

## Mais sobre o MapView

### Teclado e clique

Com o foco no mapa, as setas andam (64 pontos; com Ctrl, um quarto do mapa) e + e - aproximam e
afastam, cada passo com um `on_move`. O duplo clique aproxima (com Shift, afasta) e não dispara
o `on_map_click`.

### Sem rede

Um bloco que falhou é pedido de novo quando o mapa se move ou quando outro bloco chega (a rede
voltou). Enquanto isso, o fundo é a cor `surface_2` do tema.
