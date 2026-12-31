// Gerado pelo Aylis: o que é igual nos itens do Gemini Nano.
package dev.aylis.ml;

import com.google.common.util.concurrent.ListenableFuture;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.FeatureStatus;
import com.google.mlkit.genai.common.GenAiException;
import com.google.mlkit.genai.common.StreamingCallback;
import java.util.Locale;
import org.json.JSONObject;

final class GenAi {
    /** A situação e o download do modelo de um item. */
    interface Feature {
        int status() throws Exception;

        void download(DownloadCallback progress) throws Exception;
    }

    private GenAi() {}

    static String state(int status) {
        return status == FeatureStatus.AVAILABLE ? "available" : status == FeatureStatus.DOWNLOADING ? "downloading" : status == FeatureStatus.DOWNLOADABLE ? "downloadable" : "unavailable";
    }

    static DownloadCallback progress(final Call call) {
        return new DownloadCallback() {
            private long total;

            @Override
            public void onDownloadStarted(long bytes) {
                total = bytes;
                call.progress(0, bytes);
            }

            @Override
            public void onDownloadProgress(long done) {
                call.progress(done, total);
            }

            @Override
            public void onDownloadCompleted() {}

            @Override
            public void onDownloadFailed(GenAiException e) {}
        };
    }

    /** O pedido de modelo (check_model, download_model), ou null se é um pedido comum: aí o modelo é baixado se falta. */
    static JSONObject model(Call call, Feature feature) throws Exception {
        String action = call.request.optString("model_action");
        if (action.equals("delete") || action.equals("list")) {
            throw new UnsupportedOperationException("o modelo é do sistema: o app não lista nem apaga");
        }
        int status = feature.status();
        if (!action.equals("status") && status != FeatureStatus.AVAILABLE) {
            if (status == FeatureStatus.UNAVAILABLE && action.isEmpty()) {
                throw new UnsupportedOperationException("este aparelho não tem o modelo");
            }
            if (status != FeatureStatus.UNAVAILABLE) {
                feature.download(progress(call));
                status = feature.status();
            }
        }
        return action.isEmpty() ? null : new JSONObject().put("name", call.request.optString("name")).put("state", state(status));
    }

    static <T> T wait(ListenableFuture<T> future) throws Exception {
        try {
            return future.get();
        } catch (InterruptedException e) {
            future.cancel(true);
            throw e;
        }
    }

    /** O texto pedaço a pedaço: o que chega é só o trecho novo. */
    static StreamingCallback partial(final Call call) {
        return new StreamingCallback() {
            @Override
            public void onNewText(String text) {
                call.partial(text);
            }
        };
    }

    /** A constante da língua num item que só aceita algumas (`names` na ordem de `values`). */
    static int language(String tag, String[] names, int[] values) {
        String language = tag.isEmpty() ? "en" : Locale.forLanguageTag(tag).getLanguage();
        for (int i = 0; i < names.length; i++) {
            if (names[i].equals(language)) {
                return values[i];
            }
        }
        throw new IllegalArgumentException("o ML Kit não tem a língua {0} neste recurso\u0001" + tag);
    }
}
