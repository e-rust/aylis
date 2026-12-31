// Gerado pelo Aylis: a fala em texto (o SpeechRecognizer).
package dev.aylis.ml;

import android.os.Build;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.common.audio.AudioSource;
import com.google.mlkit.genai.speechrecognition.RecognitionOptions;
import com.google.mlkit.genai.speechrecognition.SpeechRecognition;
import com.google.mlkit.genai.speechrecognition.SpeechRecognizer;
import com.google.mlkit.genai.speechrecognition.SpeechRecognizerOptions;
import com.google.mlkit.genai.speechrecognition.SpeechRecognizerRequest;
import com.google.mlkit.genai.speechrecognition.SpeechRecognizerResponse;
import java.io.File;
import java.util.Locale;
import kotlin.Unit;
import kotlin.coroutines.Continuation;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class SpeechToText implements Call.Item {
    @Override
    public JSONObject run(final Call call) throws Exception {
        JSONObject r = call.request;
        if (Build.VERSION.SDK_INT < 31) {
            throw new UnsupportedOperationException("o reconhecimento de fala do ML Kit pede o Android 12");
        }
        SpeechRecognizerOptions.Builder options = new SpeechRecognizerOptions.Builder();
        options.setLocale(r.optString("language").isEmpty() ? Locale.getDefault() : Locale.forLanguageTag(r.getString("language")));
        options.setPreferredMode(r.optBoolean("advanced") ? SpeechRecognizerOptions.Mode.MODE_ADVANCED : SpeechRecognizerOptions.Mode.MODE_BASIC);
        final SpeechRecognizer client = SpeechRecognition.INSTANCE.getClient(options.build());
        AudioSource audio = null;
        try {
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return Flows.wait(new Flows.Suspend<Integer>() {
                        @Override
                        public Object call(Continuation<? super Integer> next) {
                            return client.checkStatus(next);
                        }
                    });
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    Flows.download(client.download(), progress);
                }
            });
            if (answer != null) {
                return answer;
            }
            if (r.optString("file").isEmpty()) {
                Mic.allow(call);
                audio = AudioSource.fromMic();
            } else {
                audio = AudioSource.fromFile(new File(r.getString("file")));
            }
            RecognitionOptions.Builder recognition = new RecognitionOptions.Builder();
            recognition.setEnableWordTiming(r.optBoolean("word_times"));
            SpeechRecognizerRequest.Builder request = new SpeechRecognizerRequest.Builder();
            request.setAudioSource(audio);
            request.setRecognitionOptions(recognition.build());
            call.onFinish = new Runnable() {
                @Override
                public void run() {
                    try {
                        Flows.wait(new Flows.Suspend<Unit>() {
                            @Override
                            public Object call(Continuation<? super Unit> next) {
                                return client.stopRecognition(next);
                            }
                        });
                    } catch (Exception e) {
                        call.cancel();
                    }
                }
            };
            final StringBuilder text = new StringBuilder();
            final JSONArray words = new JSONArray();
            Flows.each(client.startRecognition(request.build()), new Flows.Each<SpeechRecognizerResponse>() {
                // O ML Kit não diz a escala: o volume sai em fração do mais alto até aqui.
                private int loudest = 1;

                @Override
                public boolean on(SpeechRecognizerResponse s) throws Exception {
                    if (s instanceof SpeechRecognizerResponse.PartialTextResponse) {
                        call.partial(((SpeechRecognizerResponse.PartialTextResponse) s).getText());
                    } else if (s instanceof SpeechRecognizerResponse.FinalTextResponse) {
                        sentence((SpeechRecognizerResponse.FinalTextResponse) s);
                    } else if (s instanceof SpeechRecognizerResponse.AudioLevelResponse) {
                        int level = ((SpeechRecognizerResponse.AudioLevelResponse) s).getAudioLevel();
                        loudest = Math.max(loudest, level);
                        call.level((double) level / loudest);
                    } else if (s instanceof SpeechRecognizerResponse.ErrorResponse) {
                        throw ((SpeechRecognizerResponse.ErrorResponse) s).getE();
                    }
                    return !(s instanceof SpeechRecognizerResponse.CompletedResponse);
                }

                private void sentence(SpeechRecognizerResponse.FinalTextResponse s) throws JSONException {
                    call.sentence(s.getText());
                    text.append(text.length() == 0 ? "" : " ").append(s.getText().trim());
                    if (s.getWordTimings() != null) {
                        for (SpeechRecognizerResponse.WordTiming w : s.getWordTimings()) {
                            words.put(new JSONObject().put("text", w.getText()).put("time", w.getTimestampMs()));
                        }
                    }
                }
            });
            return new JSONObject().put("text", text.toString()).put("words", words);
        } finally {
            call.onFinish = null;
            if (audio != null) {
                audio.close();
            }
            client.close();
        }
    }
}
