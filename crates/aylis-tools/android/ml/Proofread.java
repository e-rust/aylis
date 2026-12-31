// Gerado pelo Aylis: a correção de um texto (o TextProofreader).
package dev.aylis.ml;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.proofreading.Proofreader;
import com.google.mlkit.genai.proofreading.ProofreaderOptions;
import com.google.mlkit.genai.proofreading.Proofreading;
import com.google.mlkit.genai.proofreading.ProofreadingRequest;
import com.google.mlkit.genai.proofreading.ProofreadingSuggestion;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Proofread implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        ProofreaderOptions options = ProofreaderOptions.builder(call.activity)
                .setInputType(call.request.optString("input").equals("voice") ? ProofreaderOptions.InputType.VOICE : ProofreaderOptions.InputType.KEYBOARD)
                .setLanguage(GenAi.language(call.request.optString("language"), new String[] {"en", "ja", "de", "fr", "it", "es", "ko"}, new int[] {ProofreaderOptions.Language.ENGLISH, ProofreaderOptions.Language.JAPANESE, ProofreaderOptions.Language.GERMAN, ProofreaderOptions.Language.FRENCH, ProofreaderOptions.Language.ITALIAN, ProofreaderOptions.Language.SPANISH, ProofreaderOptions.Language.KOREAN})).build();
        final Proofreader client = Proofreading.getClient(options);
        try {
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return GenAi.wait(client.checkFeatureStatus());
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    GenAi.wait(client.downloadFeature(progress));
                }
            });
            if (answer != null) {
                return answer;
            }
            JSONArray list = new JSONArray();
            for (ProofreadingSuggestion s : GenAi.wait(client.runInference(ProofreadingRequest.builder(call.request.getString("text")).build(), GenAi.partial(call))).getResults()) {
                list.put(s.getText());
            }
            return new JSONObject().put("text", list.optString(0)).put("suggestions", list);
        } finally {
            client.close();
        }
    }
}
