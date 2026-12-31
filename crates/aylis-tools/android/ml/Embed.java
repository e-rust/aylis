// Gerado pelo Aylis: o vetor de um texto ou de uma imagem (o TextEmbedder).
package dev.aylis.ml;

import android.graphics.Bitmap;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.GenAiException;
import com.google.mlkit.genai.embedding.Content;
import com.google.mlkit.genai.embedding.EmbeddingGeneration;
import com.google.mlkit.genai.embedding.EmbeddingModel;
import com.google.mlkit.genai.embedding.EmbeddingOptions;
import com.google.mlkit.genai.embedding.EmbeddingRequest;
import com.google.mlkit.genai.embedding.EmbeddingResult;
import com.google.mlkit.genai.embedding.ImagePart;
import com.google.mlkit.genai.embedding.Part;
import com.google.mlkit.genai.embedding.TaskConfig;
import com.google.mlkit.genai.embedding.TextPart;
import java.util.ArrayList;
import java.util.List;
import kotlin.coroutines.Continuation;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Embed implements Call.Item {
    private static TaskConfig task(String name, String title) {
        switch (name) {
            case "retrieval_query": return new TaskConfig.RetrievalQuery();
            case "retrieval_document": return title.isEmpty() ? new TaskConfig.RetrievalDocument() : new TaskConfig.RetrievalDocument(title);
            case "classification": return new TaskConfig.Classification();
            case "clustering": return new TaskConfig.Clustering();
            case "question_answering": return new TaskConfig.QuestionAnswering();
            case "fact_verification": return new TaskConfig.FactVerification();
            case "code_retrieval": return new TaskConfig.CodeRetrieval();
            default: return new TaskConfig.SemanticSimilarity();
        }
    }

    private static String signature(final EmbeddingModel model) throws Exception {
        return Flows.wait(new Flows.Suspend<String>() {
            @Override
            public Object call(Continuation<? super String> next) {
                return model.getModelSignature(next);
            }
        });
    }

    /** O modelo mais novo do aparelho (o v2 também aceita imagem); os outros são fechados. */
    private static EmbeddingModel newest(List<? extends EmbeddingModel> models) throws Exception {
        EmbeddingModel best = null;
        String name = "";
        for (EmbeddingModel m : models) {
            String signature = signature(m);
            if (best == null || signature.compareTo(name) > 0) {
                if (best != null) {
                    best.close();
                }
                best = m;
                name = signature;
            } else {
                m.close();
            }
        }
        return best;
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        boolean asking = call.request.optString("model_action").equals("status");
        List<? extends EmbeddingModel> models;
        try {
            models = Flows.wait(new Flows.Suspend<List<? extends EmbeddingModel>>() {
                @Override
                public Object call(Continuation<? super List<? extends EmbeddingModel>> next) {
                    return EmbeddingGeneration.INSTANCE.getEmbeddingModels(new EmbeddingOptions(), next);
                }
            });
        } catch (GenAiException e) {
            // Sem o AICore no aparelho.
            if (!asking) {
                throw e;
            }
            models = new ArrayList<EmbeddingModel>();
        }
        if (models.isEmpty()) {
            if (asking) {
                return new JSONObject().put("name", call.request.optString("name")).put("state", "unavailable");
            }
            throw new UnsupportedOperationException("este aparelho não tem o modelo");
        }
        final EmbeddingModel model = newest(models);
        try {
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return Flows.wait(new Flows.Suspend<Integer>() {
                        @Override
                        public Object call(Continuation<? super Integer> next) {
                            return model.checkStatus(next);
                        }
                    });
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    Flows.download(model.download(), progress);
                }
            });
            if (answer != null) {
                return answer;
            }
            List<Part> parts = new ArrayList<Part>();
            for (Bitmap image : call.images) {
                parts.add(new ImagePart(image));
            }
            if (!call.request.optString("text").isEmpty()) {
                parts.add(new TextPart(call.request.getString("text")));
            }
            EmbeddingRequest.Builder b = new EmbeddingRequest.Builder(new Content(parts)).setTaskConfig(task(call.request.optString("task"), call.request.optString("title")));
            if (call.request.optInt("dimensions") > 0) {
                b.setOutputDimension(call.request.getInt("dimensions"));
            }
            final EmbeddingRequest request = b.build();
            EmbeddingResult result = Flows.wait(new Flows.Suspend<EmbeddingResult>() {
                @Override
                public Object call(Continuation<? super EmbeddingResult> next) {
                    return model.generateEmbedding(request, next);
                }
            });
            JSONArray values = new JSONArray();
            for (float v : result.getEmbedding().getVector()) {
                values.put(v);
            }
            return new JSONObject().put("values", values).put("model", result.getModelSignature());
        } finally {
            model.close();
        }
    }
}
