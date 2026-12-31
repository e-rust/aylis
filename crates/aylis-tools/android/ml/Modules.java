// Gerado pelo Aylis: o download dos módulos do Google Play Services.
package dev.aylis.ml;

import com.google.android.gms.common.api.OptionalModuleApi;
import com.google.android.gms.common.moduleinstall.InstallStatusListener;
import com.google.android.gms.common.moduleinstall.ModuleInstall;
import com.google.android.gms.common.moduleinstall.ModuleInstallClient;
import com.google.android.gms.common.moduleinstall.ModuleInstallRequest;
import com.google.android.gms.common.moduleinstall.ModuleInstallResponse;
import com.google.android.gms.common.moduleinstall.ModuleInstallStatusUpdate;
import com.google.android.gms.tasks.Tasks;
import java.util.HashSet;
import java.util.Set;
import java.util.concurrent.LinkedBlockingQueue;

final class Modules {
    private static final Set<String> READY = new HashSet<String>();

    private Modules() {}

    /** Baixa o módulo de `api` se ele falta, com o progresso, e espera. */
    static void ensure(final Call call, String item, Object api) throws Exception {
        synchronized (READY) {
            if (READY.contains(item) || !(api instanceof OptionalModuleApi)) {
                return;
            }
        }
        final OptionalModuleApi module = (OptionalModuleApi) api;
        final ModuleInstallClient client = ModuleInstall.getClient(call.activity);
        if (!Tasks.await(client.areModulesAvailable(module)).areModulesAvailable()) {
            final LinkedBlockingQueue<Integer> ended = new LinkedBlockingQueue<Integer>();
            InstallStatusListener listener = new InstallStatusListener() {
                @Override
                public void onInstallStatusUpdated(ModuleInstallStatusUpdate update) {
                    ModuleInstallStatusUpdate.ProgressInfo p = update.getProgressInfo();
                    if (p != null) {
                        call.progress(p.getBytesDownloaded(), p.getTotalBytesToDownload());
                    }
                    int state = update.getInstallState();
                    if (state == ModuleInstallStatusUpdate.InstallState.STATE_COMPLETED || state == ModuleInstallStatusUpdate.InstallState.STATE_FAILED
                            || state == ModuleInstallStatusUpdate.InstallState.STATE_CANCELED) {
                        ended.add(state == ModuleInstallStatusUpdate.InstallState.STATE_COMPLETED ? -1 : update.getErrorCode());
                    }
                }
            };
            ModuleInstallResponse answer = Tasks.await(client.installModules(ModuleInstallRequest.newBuilder().addApi(module).setListener(listener, new java.util.concurrent.Executor() {
                @Override
                public void execute(Runnable r) {
                    r.run();
                }
            }).build()));
            try {
                int error = answer.areModulesAlreadyInstalled() ? -1 : ended.take();
                if (error != -1) {
                    throw new IllegalStateException("o Google Play Services não conseguiu baixar o modelo (código {0})\u0001" + error);
                }
            } finally {
                client.unregisterListener(listener);
            }
        }
        synchronized (READY) {
            READY.add(item);
        }
    }
}
