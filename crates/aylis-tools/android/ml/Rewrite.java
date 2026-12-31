// Gerado pelo Aylis: o texto reescrito noutro estilo (o TextRewriter).
package dev.aylis.ml;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.rewriting.Rewriter;
import com.google.mlkit.genai.rewriting.RewriterOptions;
import com.google.mlkit.genai.rewriting.Rewriting;
import com.google.mlkit.genai.rewriting.RewritingRequest;
import com.google.mlkit.genai.rewriting.RewritingSuggestion;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Rewrite implements Call.Item {
    private static int style(String name) {
        switch (name) {
            case "elaborate": return RewriterOptions.OutputType.ELABORATE;
            case "emojify": return RewriterOptions.OutputType.EMOJIFY;
            case "shorten": return RewriterOptions.OutputType.SHORTEN;
            case "friendly": return RewriterOptions.OutputType.FRIENDLY;
            case "professional": return RewriterOptions.OutputType.PROFESSIONAL;
            default: return RewriterOptions.OutputType.REPHRASE;
        }
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        RewriterOptions options = RewriterOptions.builder(call.activity).setOutputType(style(call.request.optString("style")))
                .setLanguage(GenAi.language(call.request.optString("language"), new String[] {"en", "ja", "de", "fr", "it", "es", "ko"}, new int[] {RewriterOptions.Language.ENGLISH, RewriterOptions.Language.JAPANESE, RewriterOptions.Language.GERMAN, RewriterOptions.Language.FRENCH, RewriterOptions.Language.ITALIAN, RewriterOptions.Language.SPANISH, RewriterOptions.Language.KOREAN})).build();
        final Rewriter client = Rewriting.getClient(options);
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
            for (RewritingSuggestion s : GenAi.wait(client.runInference(RewritingRequest.builder(call.request.getString("text")).build(), GenAi.partial(call))).getResults()) {
                list.put(s.getText());
            }
            return new JSONObject().put("text", list.optString(0)).put("suggestions", list);
        } finally {
            client.close();
        }
    }
}
