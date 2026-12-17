package forms;

import dev.aylis.Aylis;

public final class DmPrincipal {
    public static void tmrAviso_timer(Aylis aylis, Components.Timer sender) {
        aylis.apiSend("avisos", "tique");
    }
}
