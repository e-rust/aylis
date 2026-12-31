// Gerado pelo Aylis: a permissão do microfone.
package dev.aylis.ml;

import dev.aylis.AylisActivity;

final class Mic {
    private Mic() {}

    /** Pede o microfone e espera a resposta do usuário. */
    static void allow(Call call) throws Exception {
        AylisActivity activity = (AylisActivity) call.activity;
        String name = "android.permission.RECORD_AUDIO";
        if (activity.ensurePermission(name)) {
            return;
        }
        int state = 0;
        while (state == 0) {
            Thread.sleep(100);
            state = activity.permissionState(name);
        }
        if (state < 0) {
            throw new SecurityException("sem permissão para usar o microfone");
        }
    }
}
