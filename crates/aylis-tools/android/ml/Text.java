// Gerado pelo Aylis: o texto de uma imagem (o MlKitOcr).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.text.TextRecognition;
import com.google.mlkit.vision.text.TextRecognizer;
import com.google.mlkit.vision.text.TextRecognizerOptionsInterface;
import com.google.mlkit.vision.text.latin.TextRecognizerOptions;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Text implements Call.Item {
    /** As outras escritas só estão no app se algum MlKitOcr dos forms as usa: por reflexão. */
    private static TextRecognizerOptionsInterface options(String script) throws Exception {
        if (script.isEmpty() || script.equals("latin")) {
            return TextRecognizerOptions.DEFAULT_OPTIONS;
        }
        String name = Character.toUpperCase(script.charAt(0)) + script.substring(1);
        try {
            Class<?> builder = Class.forName("com.google.mlkit.vision.text." + script + "." + name + "TextRecognizerOptions$Builder");
            return (TextRecognizerOptionsInterface) builder.getMethod("build").invoke(builder.getConstructor().newInstance());
        } catch (ClassNotFoundException e) {
            throw new IllegalStateException("a escrita {0} não está neste app: ponha um MlKitOcr com ela num form do projeto\u0001" + script);
        }
    }

    @Override
    public JSONObject run(final Call call) throws Exception {
        final String script = call.request.optString("script");
        TextRecognizer recognizer = Clients.get(call, "Text", new Clients.Maker<TextRecognizer>() {
            @Override
            public TextRecognizer make() throws Exception {
                return TextRecognition.getClient(options(script));
            }
        });
        if (Config.PLAY) {
            Modules.ensure(call, "Text" + script, recognizer);
        }
        JSONArray lines = new JSONArray();
        for (com.google.mlkit.vision.text.Text.TextBlock b : Tasks.await(recognizer.process(InputImage.fromBitmap(call.images.get(0), 0))).getTextBlocks()) {
            for (com.google.mlkit.vision.text.Text.Line l : b.getLines()) {
                JSONArray words = new JSONArray();
                for (com.google.mlkit.vision.text.Text.Element e : l.getElements()) {
                    words.put(Call.rect(new JSONObject().put("text", e.getText()), e.getBoundingBox()));
                }
                lines.put(Call.rect(new JSONObject().put("text", l.getText()).put("words", words), l.getBoundingBox()));
            }
        }
        return new JSONObject().put("lines", lines);
    }
}
