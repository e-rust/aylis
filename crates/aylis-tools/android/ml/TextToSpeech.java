// Gerado pelo Aylis: o texto falado (o SpeechSynthesizer).
package dev.aylis.ml;

import android.media.AudioAttributes;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.FeatureStatusResult;
import com.google.mlkit.genai.texttospeech.SpeechSynthesis;
import com.google.mlkit.genai.texttospeech.SpeechSynthesizer;
import com.google.mlkit.genai.texttospeech.SpeechSynthesizerOptions;
import com.google.mlkit.genai.texttospeech.SpeechSynthesizerRequest;
import com.google.mlkit.genai.texttospeech.SpeechSynthesizerResponse;
import com.google.mlkit.genai.texttospeech.VoiceInfo;
import java.util.List;
import java.util.Locale;
import kotlin.coroutines.Continuation;
import org.json.JSONArray;
import org.json.JSONObject;

public final class TextToSpeech implements Call.Item {
    private static VoiceInfo choose(List<VoiceInfo> voices, String name) {
        for (VoiceInfo v : voices) {
            if (v.getName().equals(name)) {
                return v;
            }
        }
        if (voices.isEmpty() || !name.isEmpty()) {
            throw new UnsupportedOperationException(name.isEmpty() ? "este aparelho não tem voz para a língua" : "o aparelho não tem a voz {0}\u0001" + name);
        }
        return voices.get(0);
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        JSONObject r = call.request;
        final Locale locale = r.optString("language").isEmpty() ? Locale.getDefault() : Locale.forLanguageTag(r.getString("language"));
        final SpeechSynthesizer client = SpeechSynthesis.getClient(SpeechSynthesizerOptions.builder(locale).build());
        try {
            List<VoiceInfo> voices = Flows.wait(new Flows.Suspend<List<VoiceInfo>>() {
                @Override
                public Object call(Continuation<? super List<VoiceInfo>> next) {
                    return client.getSupportedVoices(locale, next);
                }
            });
            if (r.optBoolean("voices")) {
                JSONArray list = new JSONArray();
                for (VoiceInfo v : voices) {
                    String gender = v.getGender() == VoiceInfo.Gender.FEMALE ? "female" : v.getGender() == VoiceInfo.Gender.MALE ? "male" : "";
                    list.put(new JSONObject().put("name", v.getName()).put("language", v.getLocale().toLanguageTag()).put("gender", gender));
                }
                return new JSONObject().put("items", list);
            }
            if (voices.isEmpty() && r.optString("model_action").equals("status")) {
                return new JSONObject().put("name", r.optString("name")).put("state", "unavailable");
            }
            final VoiceInfo voice = choose(voices, r.has("model_action") ? r.optString("name") : r.optString("voice"));
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return Flows.wait(new Flows.Suspend<FeatureStatusResult>() {
                        @Override
                        public Object call(Continuation<? super FeatureStatusResult> next) {
                            return client.checkStatus(voice, next);
                        }
                    }).getStatus();
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    Flows.download(client.download(voice), progress);
                }
            });
            if (answer != null) {
                return answer;
            }
            call.onFinish = new Runnable() {
                @Override
                public void run() {
                    client.stop();
                }
            };
            AudioAttributes media = new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build();
            SpeechSynthesizerRequest request = new SpeechSynthesizerRequest(new SpeechSynthesizerRequest.Input.Text(r.getString("text"), voice), media, SpeechSynthesizerRequest.QueueMode.QUEUE_ADD);
            Flows.each(client.synthesize(request), new Flows.Each<SpeechSynthesizerResponse>() {
                @Override
                public boolean on(SpeechSynthesizerResponse s) {
                    if (s instanceof SpeechSynthesizerResponse.Error) {
                        throw new IllegalStateException("a voz falhou (código {0})\u0001" + ((SpeechSynthesizerResponse.Error) s).getErrorCode());
                    }
                    return !(s instanceof SpeechSynthesizerResponse.StatusUpdate) || ((SpeechSynthesizerResponse.StatusUpdate) s).getStatus() == SpeechSynthesizerResponse.Status.START;
                }
            });
            return new JSONObject();
        } finally {
            call.onFinish = null;
            client.stop();
            client.close();
        }
    }
}
