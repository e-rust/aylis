### Travar e destravar

Como o botão de verdade, o clique (ou Espaço/Enter) só trava: o `pressed` vira `true` e o
`on_change` chega uma vez, com `true`. Cliques a mais com o botão travado não mudam nada.
Destravar é decisão do app, depois de conferir que a causa da parada foi resolvida: grave
`pressed = false` pelo código (`self.EmergencyStop1.set_pressed(ui, false)`).
