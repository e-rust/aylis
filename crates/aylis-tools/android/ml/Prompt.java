// Gerado pelo Aylis: o modelo de linguagem do aparelho (o LanguageModel).
package dev.aylis.ml;

import android.graphics.Bitmap;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.prompt.Candidate;
import com.google.mlkit.genai.prompt.Content;
import com.google.mlkit.genai.prompt.GenerateContentRequest;
import com.google.mlkit.genai.prompt.GenerateContentResponse;
import com.google.mlkit.genai.prompt.Generation;
import com.google.mlkit.genai.prompt.GenerationConfig;
import com.google.mlkit.genai.prompt.GenerativeModel;
import com.google.mlkit.genai.prompt.ModelConfig;
import com.google.mlkit.genai.prompt.ModelPreference;
import com.google.mlkit.genai.prompt.SystemInstruction;
import com.google.mlkit.genai.prompt.java.GenerativeModelFutures;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Prompt implements Call.Item {
    static GenerativeModel model(boolean fast) {
        ModelConfig.Builder config = new ModelConfig.Builder();
        config.setPreference(fast ? ModelPreference.FAST : ModelPreference.FULL);
        GenerationConfig.Builder options = new GenerationConfig.Builder();
        options.setModelConfig(config.build());
        return Generation.INSTANCE.getClient(options.build());
    }

    static GenAi.Feature feature(GenerativeModel model) {
        final GenerativeModelFutures client = GenerativeModelFutures.from(model);
        return new GenAi.Feature() {
            @Override
            public int status() throws Exception {
                return GenAi.wait(client.checkStatus());
            }

            @Override
            public void download(DownloadCallback progress) throws Exception {
                GenAi.wait(client.download(progress));
            }
        };
    }

    /** As imagens do pedido e o texto. */
    static Content content(Call call) {
        Content.Builder content = new Content.Builder();
        for (Bitmap image : call.images) {
            content.image(image);
        }
        return content.text(call.request.optString("prompt")).build();
    }

    static String reason(Integer code) {
        return code == null || code == Candidate.FinishReason.STOP ? "stop" : code == Candidate.FinishReason.MAX_TOKENS ? "max_tokens" : "other";
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        JSONObject r = call.request;
        GenerativeModel model = model(r.optBoolean("fast"));
        try {
            JSONObject answer = GenAi.model(call, feature(model));
            if (answer != null) {
                return answer;
            }
            GenerateContentRequest.Builder b = new GenerateContentRequest.Builder(content(call));
            if (!r.optString("instructions").isEmpty()) {
                b.setSystemInstruction(new SystemInstruction(r.getString("instructions")));
            }
            if (!r.optString("session").isEmpty()) {
                b.setSessionId(r.getString("session"));
                b.setEnableSessionCacheWrite(true);
            }
            if (r.optDouble("temperature", -1) >= 0) {
                b.setTemperature((float) r.getDouble("temperature"));
            }
            if (r.optInt("top_k") > 0) {
                b.setTopK(r.getInt("top_k"));
            }
            if (r.optInt("max_tokens") > 0) {
                b.setMaxOutputTokens(r.getInt("max_tokens"));
            }
            if (r.optInt("candidates") > 1) {
                b.setCandidateCount(r.getInt("candidates"));
            }
            GenerateContentResponse response = GenAi.wait(GenerativeModelFutures.from(model).generateContent(b.build(), GenAi.partial(call)));
            JSONArray candidates = new JSONArray();
            JSONObject out = new JSONObject().put("text", "").put("reason", "other");
            for (Candidate c : response.getCandidates()) {
                if (candidates.length() == 0) {
                    out.put("text", c.getText()).put("reason", reason(c.getFinishReason()));
                }
                candidates.put(c.getText());
            }
            return out.put("candidates", candidates).put("tokens", response.getUsageMetadata() == null ? 0 : response.getUsageMetadata().getTotalTokenCount());
        } finally {
            model.close();
        }
    }
}
