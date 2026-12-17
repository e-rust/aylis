package forms

import "aylis.dev/cliente/aylis"

type DmPrincipal struct{}

func (DmPrincipal) tmrAviso_timer(app *aylis.Aylis, sender aylisTimer) {
	app.ApiSend("avisos", "tique")
}
