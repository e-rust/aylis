// Gerado pelo Aylis: a escrita à mão (o InkRecognizer).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.digitalink.common.RecognitionCandidate;
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognition;
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognitionModel;
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognitionModelIdentifier;
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognizer;
import com.google.mlkit.vision.digitalink.recognition.DigitalInkRecognizerOptions;
import com.google.mlkit.vision.digitalink.recognition.RecognitionContext;
import com.google.mlkit.vision.digitalink.recognition.WritingArea;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Ink implements Call.Item {
    private static final Remote<DigitalInkRecognitionModel> MODELS = new Remote<DigitalInkRecognitionModel>(DigitalInkRecognitionModel.class) {
        @Override
        DigitalInkRecognitionModel model(String language) throws Exception {
            DigitalInkRecognitionModelIdentifier id = DigitalInkRecognitionModelIdentifier.fromLanguageTag(language);
            if (id == null) {
                throw unknown(language);
            }
            return DigitalInkRecognitionModel.builder(id).build();
        }

        @Override
        String language(DigitalInkRecognitionModel model) {
            return model.getModelIdentifier().getLanguageTag();
        }
    };

    @Override
    public JSONObject run(Call call) throws Exception {
        final JSONObject r = call.request;
        if (r.has("model_action")) {
            return MODELS.run(call);
        }
        final DigitalInkRecognitionModel model = MODELS.model(r.getString("language"));
        MODELS.ensure(r.getString("language"));
        com.google.mlkit.vision.digitalink.recognition.Ink.Builder ink = com.google.mlkit.vision.digitalink.recognition.Ink.builder();
        JSONArray strokes = r.getJSONArray("strokes");
        for (int i = 0; i < strokes.length(); i++) {
            com.google.mlkit.vision.digitalink.recognition.Ink.Stroke.Builder stroke = com.google.mlkit.vision.digitalink.recognition.Ink.Stroke.builder();
            JSONArray points = strokes.getJSONObject(i).getJSONArray("points");
            boolean timed = points.length() > 0 && points.getJSONObject(points.length() - 1).optDouble("t") > 0;
            for (int j = 0; j < points.length(); j++) {
                JSONObject p = points.getJSONObject(j);
                float x = (float) p.getDouble("x");
                float y = (float) p.getDouble("y");
                stroke.addPoint(timed ? com.google.mlkit.vision.digitalink.recognition.Ink.Point.create(x, y, (long) p.optDouble("t"))
                        : com.google.mlkit.vision.digitalink.recognition.Ink.Point.create(x, y));
            }
            ink.addStroke(stroke.build());
        }
        // O texto de antes muda a cada pedido: o reconhecedor é criado e fechado aqui.
        DigitalInkRecognizer recognizer = DigitalInkRecognition.getClient(DigitalInkRecognizerOptions.builder(model).setMaxResultCount(r.optInt("max_results", 5)).build());
        try {
            RecognitionContext.Builder context = RecognitionContext.builder().setPreContext(r.optString("before"));
            if (r.optDouble("width") > 0 && r.optDouble("height") > 0) {
                context.setWritingArea(new WritingArea((float) r.getDouble("width"), (float) r.getDouble("height")));
            }
            JSONArray list = new JSONArray();
            for (RecognitionCandidate c : Tasks.await(recognizer.recognize(ink.build(), context.build())).getCandidates()) {
                list.put(new JSONObject().put("text", c.getText()).put("score", c.getScore() == null ? 0 : c.getScore()));
            }
            return new JSONObject().put("items", list);
        } finally {
            recognizer.close();
        }
    }
}
