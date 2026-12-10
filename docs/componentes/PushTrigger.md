### A ação com o app fechado

No Android, a regra com um `WakeAppAction` ou um `NotifyAction` vale com o app fechado: o
próprio sistema executa a ação. Uma ação do app (outro componente com `execute(dados)`) roda só
com o app aberto, em todas as plataformas.
