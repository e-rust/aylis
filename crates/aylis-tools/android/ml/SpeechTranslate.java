// Gerado pelo Aylis: a fala traduzida (o SpeechTranslator).
package dev.aylis.ml;

import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.speechtranslation.SpeechTranslation;
import com.google.mlkit.genai.speechtranslation.SpeechTranslator;
import com.google.mlkit.genai.speechtranslation.SpeechTranslatorOptions;
import com.google.mlkit.genai.speechtranslation.SpeechTranslatorRequest;
import com.google.mlkit.genai.speechtranslation.SpeechTranslatorResponse;
import com.google.mlkit.genai.speechtranslation.TranslationAudio;
import java.util.Arrays;
import java.util.Iterator;
import java.util.Locale;
import java.util.NoSuchElementException;
import kotlin.coroutines.Continuation;
import kotlinx.coroutines.Dispatchers;
import kotlinx.coroutines.flow.Flow;
import kotlinx.coroutines.flow.FlowKt;
import org.json.JSONArray;
import org.json.JSONObject;

public final class SpeechTranslate implements Call.Item {
    /** O que o ML Kit recebe: 16 kHz, mono, 16 bits. */
    private static final int RATE = 16000;

    /** O microfone em pedaços de 100 ms, até `stop`. */
    private static final class Microphone implements Iterator<TranslationAudio> {
        private final AudioRecord record;
        private final Locale locale;
        private final Call call;
        private volatile boolean stopped;

        Microphone(Call call, Locale locale) {
            this.call = call;
            this.locale = locale;
            int size = Math.max(AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), RATE);
            record = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size);
            if (record.getState() != AudioRecord.STATE_INITIALIZED) {
                record.release();
                throw new IllegalStateException("o microfone não abriu");
            }
            record.startRecording();
        }

        void stop() {
            stopped = true;
        }

        void close() {
            stopped = true;
            record.release();
        }

        @Override
        public boolean hasNext() {
            return !stopped;
        }

        @Override
        public TranslationAudio next() {
            byte[] bytes = new byte[RATE / 5];
            int n = record.read(bytes, 0, bytes.length);
            if (n <= 0) {
                stopped = true;
                throw new NoSuchElementException("o microfone parou");
            }
            int peak = 0;
            for (int i = 0; i + 1 < n; i += 2) {
                peak = Math.max(peak, Math.abs((bytes[i] & 255) | bytes[i + 1] << 8));
            }
            call.level(peak / 32768.0);
            return new TranslationAudio(locale, n == bytes.length ? bytes : Arrays.copyOf(bytes, n));
        }
    }

    /** O ML Kit manda o texto da frase crescendo e não diz quando ela acaba: um texto que não continua o anterior começa outra. */
    private static final class Sentences {
        private final Call call;
        private final Voice voice;
        private final StringBuilder all = new StringBuilder();
        private String now = "";

        Sentences(Call call, Voice voice) {
            this.call = call;
            this.voice = voice;
        }

        void add(String text) {
            String start = now.substring(0, Math.min(now.length(), 6));
            if (!text.startsWith(start)) {
                end();
            }
            now = text;
            call.partial(text);
        }

        void end() {
            if (now.trim().isEmpty()) {
                return;
            }
            call.sentence(now);
            all.append(all.length() == 0 ? "" : " ").append(now.trim());
            if (voice != null) {
                voice.say(now);
            }
            now = "";
        }
    }

    @Override
    public JSONObject run(final Call call) throws Exception {
        JSONObject r = call.request;
        Locale source = r.optString("source").isEmpty() ? Locale.getDefault() : Locale.forLanguageTag(r.getString("source"));
        Locale target = Locale.forLanguageTag(r.optString("target"));
        final SpeechTranslator client = SpeechTranslation.getClient(SpeechTranslatorOptions.builder(source, target).build());
        Microphone microphone = null;
        Voice voice = null;
        boolean ended = false;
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
            Mic.allow(call);
            voice = r.optBoolean("speak") ? new Voice(call.activity, target) : null;
            microphone = new Microphone(call, source);
            final Microphone listening = microphone;
            call.onFinish = new Runnable() {
                @Override
                public void run() {
                    listening.stop();
                }
            };
            final Sentences sentences = new Sentences(call, voice);
            Flow<TranslationAudio> audio = FlowKt.flowOn(FlowKt.asFlow((Iterator<TranslationAudio>) microphone), Dispatchers.getIO());
            Flows.each(client.startTranslation(SpeechTranslatorRequest.builder(audio).build()), new Flows.Each<SpeechTranslatorResponse>() {
                @Override
                public boolean on(SpeechTranslatorResponse s) throws Exception {
                    if (s instanceof SpeechTranslatorResponse.Text) {
                        sentences.add(((SpeechTranslatorResponse.Text) s).getTranslatedText());
                    } else if (s instanceof SpeechTranslatorResponse.ErrorResponse) {
                        throw ((SpeechTranslatorResponse.ErrorResponse) s).getE();
                    }
                    return !(s instanceof SpeechTranslatorResponse.CompletedResponse);
                }
            });
            sentences.end();
            ended = true;
            return new JSONObject().put("text", sentences.all.toString()).put("words", new JSONArray());
        } finally {
            call.onFinish = null;
            if (microphone != null) {
                microphone.close();
            }
            client.close();
            if (voice != null) {
                voice.close(!ended);
            }
        }
    }
}
