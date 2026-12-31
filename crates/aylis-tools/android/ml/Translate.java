// Gerado pelo Aylis: a tradução (o Translator).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.nl.translate.TranslateLanguage;
import com.google.mlkit.nl.translate.TranslateRemoteModel;
import com.google.mlkit.nl.translate.Translation;
import com.google.mlkit.nl.translate.Translator;
import com.google.mlkit.nl.translate.TranslatorOptions;
import org.json.JSONObject;

public final class Translate implements Call.Item {
    /** O ML Kit traduz pela língua, sem o país: pt-BR e pt-PT são a mesma. */
    private static String base(String language) {
        String tag = language.split("[-_]")[0].toLowerCase(java.util.Locale.ROOT);
        String code = TranslateLanguage.fromLanguageTag(tag);
        if (code == null) {
            throw Remote.unknown(language);
        }
        return code;
    }

    private static final Remote<TranslateRemoteModel> MODELS = new Remote<TranslateRemoteModel>(TranslateRemoteModel.class) {
        @Override
        TranslateRemoteModel model(String language) {
            return new TranslateRemoteModel.Builder(base(language)).build();
        }

        @Override
        String language(TranslateRemoteModel model) {
            return model.getLanguage();
        }
    };

    @Override
    public JSONObject run(Call call) throws Exception {
        if (call.request.has("model_action")) {
            return MODELS.run(call);
        }
        String text = call.request.getString("text");
        String source = call.request.optString("source");
        if (source.isEmpty()) {
            source = Language.of(call, text);
            if (source.equals("und")) {
                throw new IllegalArgumentException("não foi possível descobrir a língua do texto");
            }
        }
        final String from = base(source);
        final String to = base(call.request.getString("target"));
        if (from.equals(to)) {
            return new JSONObject().put("text", text).put("source", from);
        }
        Translator translator = Translation.getClient(new TranslatorOptions.Builder().setSourceLanguage(from).setTargetLanguage(to).build());
        try {
            Tasks.await(translator.downloadModelIfNeeded());
            return new JSONObject().put("text", Tasks.await(translator.translate(text))).put("source", from);
        } finally {
            translator.close();
        }
    }
}
