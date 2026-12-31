// Gerado pelo Aylis: o resumo de um texto (o TextSummarizer).
package dev.aylis.ml;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.summarization.Summarization;
import com.google.mlkit.genai.summarization.SummarizationRequest;
import com.google.mlkit.genai.summarization.Summarizer;
import com.google.mlkit.genai.summarization.SummarizerOptions;
import org.json.JSONObject;

public final class Summarize implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        String length = call.request.optString("length");
        SummarizerOptions options = SummarizerOptions.builder(call.activity)
                .setInputType(call.request.optString("input").equals("conversation") ? SummarizerOptions.InputType.CONVERSATION : SummarizerOptions.InputType.ARTICLE)
                .setOutputType(length.equals("three_bullets") ? SummarizerOptions.OutputType.THREE_BULLETS : length.equals("two_bullets") ? SummarizerOptions.OutputType.TWO_BULLETS : SummarizerOptions.OutputType.ONE_BULLET)
                .setLanguage(GenAi.language(call.request.optString("language"), new String[] {"en", "ja", "ko"}, new int[] {SummarizerOptions.Language.ENGLISH, SummarizerOptions.Language.JAPANESE, SummarizerOptions.Language.KOREAN}))
                .setLongInputAutoTruncationEnabled(true).build();
        final Summarizer client = Summarization.getClient(options);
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
            SummarizationRequest request = SummarizationRequest.builder(call.request.getString("text")).build();
            return new JSONObject().put("text", GenAi.wait(client.runInference(request, GenAi.partial(call))).getSummary());
        } finally {
            client.close();
        }
    }
}
