// Gerado pelo Aylis: os endereços, datas, telefones... de um texto (o EntityExtractor).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.nl.entityextraction.DateTimeEntity;
import com.google.mlkit.nl.entityextraction.Entity;
import com.google.mlkit.nl.entityextraction.EntityAnnotation;
import com.google.mlkit.nl.entityextraction.EntityExtraction;
import com.google.mlkit.nl.entityextraction.EntityExtractionParams;
import com.google.mlkit.nl.entityextraction.EntityExtractionRemoteModel;
import com.google.mlkit.nl.entityextraction.EntityExtractor;
import com.google.mlkit.nl.entityextraction.EntityExtractorOptions;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Entities implements Call.Item {
    /** Na ordem do Entity.TYPE_* (de 1 a 11). */
    private static final String[] KINDS = {"address", "date_time", "email", "flight_number", "iban", "isbn", "payment_card", "phone", "tracking_number", "url", "money"};

    private static String identifier(String language) {
        String id = EntityExtractorOptions.fromLanguageTag(language.split("[-_]")[0].toLowerCase(Locale.ROOT));
        if (id == null) {
            throw Remote.unknown(language);
        }
        return id;
    }

    private static final Remote<EntityExtractionRemoteModel> MODELS = new Remote<EntityExtractionRemoteModel>(EntityExtractionRemoteModel.class) {
        @Override
        EntityExtractionRemoteModel model(String language) {
            return new EntityExtractionRemoteModel.Builder(identifier(language)).build();
        }

        @Override
        String language(EntityExtractionRemoteModel model) {
            return EntityExtractorOptions.toLanguageTag(model.getModelIdentifier());
        }
    };

    private static String value(Entity e, String text) {
        switch (e.getType()) {
            case Entity.TYPE_DATE_TIME:
                DateTimeEntity d = e.asDateTimeEntity();
                boolean day = d.getDateTimeGranularity() <= DateTimeEntity.GRANULARITY_DAY;
                return new SimpleDateFormat(day ? "yyyy-MM-dd" : "yyyy-MM-dd'T'HH:mm", Locale.ROOT).format(new Date(d.getTimestampMillis()));
            case Entity.TYPE_FLIGHT_NUMBER: return e.asFlightNumberEntity().getAirlineCode() + e.asFlightNumberEntity().getFlightNumber();
            case Entity.TYPE_IBAN: return e.asIbanEntity().getIban();
            case Entity.TYPE_ISBN: return e.asIsbnEntity().getIsbn();
            case Entity.TYPE_PAYMENT_CARD: return e.asPaymentCardEntity().getPaymentCardNumber();
            case Entity.TYPE_TRACKING_NUMBER: return e.asTrackingNumberEntity().getParcelTrackingNumber();
            case Entity.TYPE_MONEY:
                return String.format(Locale.ROOT, "%d.%02d %s", e.asMoneyEntity().getIntegerPart(), e.asMoneyEntity().getFractionalPart(), e.asMoneyEntity().getUnnormalizedCurrency());
            default: return text;
        }
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        JSONObject r = call.request;
        if (r.has("model_action")) {
            return MODELS.run(call);
        }
        String text = r.getString("text");
        EntityExtractionParams.Builder params = new EntityExtractionParams.Builder(text);
        JSONArray kinds = r.optJSONArray("kinds");
        if (kinds != null && kinds.length() > 0) {
            Set<Integer> wanted = new HashSet<Integer>();
            for (int i = 0; i < kinds.length(); i++) {
                for (int k = 0; k < KINDS.length; k++) {
                    if (KINDS[k].equals(kinds.getString(i))) {
                        wanted.add(k + 1);
                    }
                }
            }
            params.setEntityTypesFilter(wanted);
        }
        EntityExtractor extractor = EntityExtraction.getClient(new EntityExtractorOptions.Builder(identifier(r.getString("language"))).build());
        try {
            Tasks.await(extractor.downloadModelIfNeeded());
            JSONArray list = new JSONArray();
            for (EntityAnnotation a : Tasks.await(extractor.annotate(params.build()))) {
                for (Entity e : a.getEntities()) {
                    JSONObject o = new JSONObject().put("text", a.getAnnotatedText()).put("kind", KINDS[e.getType() - 1]).put("value", value(e, a.getAnnotatedText()));
                    // Em caracteres: o Java conta o emoji como dois.
                    list.put(o.put("start", text.codePointCount(0, a.getStart())).put("end", text.codePointCount(0, a.getEnd())));
                }
            }
            return new JSONObject().put("items", list);
        } finally {
            extractor.close();
        }
    }
}
