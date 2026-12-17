#include "../aylis.hpp"
#include "forms.hpp"

namespace frm_principal {

void tmrAviso_timer(aylis::Aylis& app, aylis_components::Timer sender) {
    (void)sender;
    app.api_send("avisos", "tique");
}

}  // namespace frm_principal
