using AylisClient;

namespace App.Forms;

public static class DmPrincipal
{
    public static void tmrAviso_timer(Aylis aylis, AylisUi.Timer sender) => aylis.ApiSend("avisos", "tique");
}
