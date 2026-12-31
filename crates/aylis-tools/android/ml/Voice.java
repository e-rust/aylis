// Gerado pelo Aylis: um texto falado pela voz do sistema.
package dev.aylis.ml;

import android.content.Context;
import android.speech.tts.TextToSpeech;
import java.util.Locale;
import java.util.concurrent.LinkedBlockingQueue;

/** O SpeechTranslate fala as frases traduzidas: o áudio que o ML Kit devolve vem sem dizer o formato. */
final class Voice {
    private final TextToSpeech speech;

    Voice(Context context, Locale locale) throws Exception {
        final LinkedBlockingQueue<Integer> ready = new LinkedBlockingQueue<Integer>();
        speech = new TextToSpeech(context, new TextToSpeech.OnInitListener() {
            @Override
            public void onInit(int status) {
                ready.add(status);
            }
        });
        if (ready.take() != TextToSpeech.SUCCESS || speech.setLanguage(locale) < 0) {
            speech.shutdown();
            throw new UnsupportedOperationException("o aparelho não tem voz para {0}\u0001" + locale.toLanguageTag());
        }
    }

    void say(String text) {
        speech.speak(text, TextToSpeech.QUEUE_ADD, null, "aylis");
    }

    void close(boolean now) throws InterruptedException {
        while (!now && speech.isSpeaking()) {
            Thread.sleep(50);
        }
        speech.shutdown();
    }
}
