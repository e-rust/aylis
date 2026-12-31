// Gerado pelo Aylis: a língua de um texto (o LanguageIdentifier).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.nl.languageid.IdentifiedLanguage;
import com.google.mlkit.nl.languageid.LanguageIdentification;
import com.google.mlkit.nl.languageid.LanguageIdentificationOptions;
import com.google.mlkit.nl.languageid.LanguageIdentifier;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Language implements Call.Item {
    /** A língua mais provável de `text` (`und`: não se sabe). */
    static String of(Call call, String text) throws Exception {
        LanguageIdentifier client = LanguageIdentification.getClient();
        try {
            if (Config.PLAY) {
                Modules.ensure(call, "Language", client);
            }
            return Tasks.await(client.identifyLanguage(text));
        } finally {
            client.close();
        }
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        float confidence = (float) call.request.optDouble("min_confidence", 0.5);
        LanguageIdentifier client = LanguageIdentification.getClient(new LanguageIdentificationOptions.Builder().setConfidenceThreshold(confidence).build());
        try {
            if (Config.PLAY) {
                Modules.ensure(call, "Language", client);
            }
            JSONArray list = new JSONArray();
            for (IdentifiedLanguage l : Tasks.await(client.identifyPossibleLanguages(call.request.getString("text")))) {
                list.put(new JSONObject().put("language", l.getLanguageTag()).put("confidence", l.getConfidence()));
            }
            return new JSONObject().put("items", list);
        } finally {
            client.close();
        }
    }
}
