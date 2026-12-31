// Gerado pelo Aylis: as perguntas de sim ou não, de escolha e de nota (o DecisionModel).
package dev.aylis.ml;

import android.graphics.Bitmap;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.decision.BooleanQuestion;
import com.google.mlkit.genai.decision.BooleanResult;
import com.google.mlkit.genai.decision.ChoiceQuestion;
import com.google.mlkit.genai.decision.ChoiceResult;
import com.google.mlkit.genai.decision.Content;
import com.google.mlkit.genai.decision.DecisionMaker;
import com.google.mlkit.genai.decision.DecisionMaking;
import com.google.mlkit.genai.decision.DecisionRequest;
import com.google.mlkit.genai.decision.DecisionResult;
import com.google.mlkit.genai.decision.ImagePart;
import com.google.mlkit.genai.decision.Part;
import com.google.mlkit.genai.decision.Question;
import com.google.mlkit.genai.decision.ScoreQuestion;
import com.google.mlkit.genai.decision.ScoreResult;
import com.google.mlkit.genai.decision.TextPart;
import com.google.mlkit.genai.decision.java.DecisionMakerFutures;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class Decide implements Call.Item {
    private static Question question(JSONObject q) throws JSONException {
        String name = q.getString("name");
        String text = q.getString("question");
        JSONArray options = q.getJSONArray("options");
        if (q.optString("kind").equals("choice")) {
            List<ChoiceQuestion.Option> list = new ArrayList<ChoiceQuestion.Option>();
            for (int i = 0; i < options.length(); i++) {
                JSONObject o = options.getJSONObject(i);
                list.add(o.optString("description").isEmpty() ? new ChoiceQuestion.Option(o.getString("label")) : new ChoiceQuestion.Option(o.getString("label"), o.getString("description")));
            }
            return new ChoiceQuestion(name, text, list);
        }
        if (q.optString("kind").equals("score")) {
            List<ScoreQuestion.Level> list = new ArrayList<ScoreQuestion.Level>();
            for (int i = 0; i < options.length(); i++) {
                JSONObject o = options.getJSONObject(i);
                list.add(new ScoreQuestion.Level(o.optString("description").isEmpty() ? o.getString("label") : o.getString("description")));
            }
            return new ScoreQuestion(name, text, list);
        }
        return new BooleanQuestion(name, text);
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        DecisionMaker maker = DecisionMaking.getClient();
        try {
            final DecisionMakerFutures client = DecisionMakerFutures.from(maker);
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return GenAi.wait(client.checkStatus());
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    GenAi.wait(client.download(progress));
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
            DecisionRequest.Builder request = new DecisionRequest.Builder(new Content(parts));
            JSONArray questions = call.request.getJSONArray("questions");
            for (int i = 0; i < questions.length(); i++) {
                request.addQuestion(question(questions.getJSONObject(i)));
            }
            JSONArray list = new JSONArray();
            for (DecisionResult d : GenAi.wait(client.decide(request.build())).getResults()) {
                JSONObject o = new JSONObject().put("name", d.getQuestionId()).put("confidence", d.getConfidence());
                JSONArray chances = new JSONArray();
                if (d instanceof BooleanResult) {
                    o.put("value", String.valueOf(((BooleanResult) d).getValue()));
                    chances.put(((BooleanResult) d).getProbabilityTrue());
                } else if (d instanceof ChoiceResult) {
                    o.put("value", ((ChoiceResult) d).getSelectedLabel());
                    // Na ordem das opções da pergunta.
                    Map<String, Float> by = ((ChoiceResult) d).getProbabilities();
                    for (int i = 0; i < questions.length(); i++) {
                        JSONObject q = questions.getJSONObject(i);
                        for (int k = 0; q.getString("name").equals(d.getQuestionId()) && k < q.getJSONArray("options").length(); k++) {
                            Float p = by.get(q.getJSONArray("options").getJSONObject(k).getString("label"));
                            chances.put(p == null ? 0 : p);
                        }
                    }
                } else if (d instanceof ScoreResult) {
                    o.put("value", String.valueOf(((ScoreResult) d).getScore()));
                    for (Float p : ((ScoreResult) d).getProbabilities()) {
                        chances.put(p);
                    }
                }
                list.put(o.put("probabilities", chances));
            }
            return new JSONObject().put("items", list);
        } finally {
            maker.close();
        }
    }
}
