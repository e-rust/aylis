package dev.aylis;

import android.app.NativeActivity;
import android.content.Context;
import android.os.Bundle;
import android.text.Editable;
import android.text.InputType;
import android.text.Selection;
import android.view.KeyEvent;
import android.view.KeyCharacterMap;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.os.Build;
import android.graphics.PixelFormat;
import android.view.Gravity;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.util.HashMap;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * Gerado pelo aylis. A NativeActivity com o teclado virtual completo: sugestões, correção
 * e emoji chegam como edições de texto (apagar N antes do cursor, M depois, inserir) e o
 * aylis aplica no controle com foco. O resto do app continua em Rust (android_main).
 */
public class AylisActivity extends NativeActivity {
    // Registrados pelo aylis (RegisterNatives) quando o android_main começa.
    static native void nativeEdit(int before, int after, String text);
    /** A tecla e os modificadores (`getMetaState()`): o Shift das setas e o Ctrl dos atalhos. */
    static native void nativeKey(int keyCode, int metaState);
    /** O teclado mudou a seleção (no texto que o syncInput mandou). */
    static native void nativeSelect(int start, int end);
    /** Eventos do WebView: kind 0 = carregou, 1 = vai navegar, 2 = mensagem da página. */
    static native void nativeWebEvent(long id, int kind, String text);
    static native void nativeNotification(long component, String action, int id, String tag, String path);
    /** Resposta do seletor de documentos: os caminhos (ou URIs, ao salvar) separados por \n; vazio = cancelou. */
    static native void nativeFilesPicked(long request, String paths);
    /** Resposta da biometria: 0 confirmou, 1 cancelou, 2 falhou (com o motivo). */
    static native void nativeBiometricResult(long request, int code, String message);
    /** O que chegou de fora (o AppLink): kind 0 = link, 1 = compartilhado (texto ou caminhos separados por ;). */
    static native void nativeIncoming(int kind, String text);
    /** Resposta de um pedido a outro app: ok 1 = RESULT_OK, com o que ele devolveu. */
    static native void nativeLinkResult(long request, int ok, String text);
    /** Um comando dos controles de mídia do sistema: 0 tocar, 1 pausar, 2 alternar, 3 parar, 4 próxima, 5 anterior, 6 ir para (ms). */
    /** O Voltar do Android 13 em diante (antes, a tecla chega pelo winit). */
    static native void nativeBack();
    /** A imagem que o teclado mandou, já no cache do app. */
    static native void nativeKeyboardImage(String path);
    /** O gerenciador de senhas preencheu o campo (o número é o de autofillFields). */
    static native void nativeAutofill(int number, String text);
    static native void nativeMediaCommand(int code, long positionMs);
    /** A vez do som: 0 voltou, 1 perdida, 2 perdida por um tempo, 3 o fone saiu. */
    static native void nativeAudioFocus(int code);
    /** A activity entrou (true) ou saiu (false) da janela pequena (Picture-in-Picture). */
    static native void nativePictureInPicture(boolean active);
    static native void nativeWindowSize(int width, int height);
    /** O aparelho trocou entre o claro e o escuro (true) com o app aberto. */
    static native void nativeAppearance(boolean dark);

    // ----- Corretor ortográfico (o TextAssist do Aylis): o TextServicesManager -----
    // O Aylis chama o spellQuery na thread do android_main, que não é a principal; a sessão do
    // corretor responde por callback na principal. Por isso o spellQuery espera a resposta num
    // CountDownLatch com prazo curto (e não espera se for chamado da principal, para não
    // travá-la). As respostas ficam guardadas por idioma e palavra; a que chega depois do prazo
    // fica guardada e o nativeSpellReady avisa o Aylis, que confere os campos de novo.

    /** Chegaram respostas do corretor depois do prazo: o Aylis confere os campos de novo. */
    static native void nativeSpellReady();

    private static final String SPELL = "aylis.spell";
    private final Object spellLock = new Object();
    /** Uma sessão por idioma ("" = o do corretor do sistema); null = sem corretor. Só na thread principal. */
    private final HashMap<String, android.view.textservice.SpellCheckerSession> spellSessions = new HashMap<>();
    /** As respostas por idioma e palavra ("atributos\tsugestão..."); as menos usadas saem. */
    private final java.util.LinkedHashMap<String, String> spellCache = new java.util.LinkedHashMap<String, String>(256, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(java.util.Map.Entry<String, String> eldest) {
            return size() > 5000;
        }
    };
    /** As palavras perguntadas e ainda sem resposta, pela sequência do TextInfo. */
    private final HashMap<Integer, SpellAsk> spellAsked = new HashMap<>();
    private final java.util.HashSet<String> spellAskedKeys = new java.util.HashSet<>();
    private int spellSequence;
    private java.util.HashSet<String> spellLearned;

    private static final class SpellRequest {
        final java.util.concurrent.CountDownLatch done;
        /** Ninguém espera mais (passou o prazo): a resposta que chegar avisa o Aylis. */
        boolean late;

        SpellRequest(int words) {
            done = new java.util.concurrent.CountDownLatch(words);
        }
    }

    private static final class SpellAsk {
        final String key;
        final SpellRequest request;
        final long time = android.os.SystemClock.uptimeMillis();

        SpellAsk(String key, SpellRequest request) {
            this.key = key;
            this.request = request;
        }
    }

    private static String spellKey(String lang, String word) {
        return lang + "\n" + word;
    }

    /** As palavras que o usuário acrescentou ao dicionário do app (nas preferências). */
    private java.util.HashSet<String> spellLearned() {
        if (spellLearned == null) {
            spellLearned = new java.util.HashSet<>(getSharedPreferences(SPELL, MODE_PRIVATE).getStringSet("words", new java.util.HashSet<String>()));
        }
        return spellLearned;
    }

    /**
     * Pergunta ao corretor do sistema. Para cada palavra: "atributos\tsugestão\t..." (os
     * RESULT_ATTR_* do SuggestionsInfo) ou null sem resposta ainda. Fora da thread principal,
     * espera até timeoutMs pelas palavras que não estavam guardadas.
     */
    public String[] spellQuery(String[] words, String lang, int timeoutMs) {
        final String language = lang == null ? "" : lang;
        String[] out = new String[words.length];
        final java.util.ArrayList<android.view.textservice.TextInfo> ask = new java.util.ArrayList<>();
        final SpellRequest request;
        synchronized (spellLock) {
            // A pergunta sem resposta há muito tempo (o corretor caiu ou ignorou): esquecida.
            long now = android.os.SystemClock.uptimeMillis();
            java.util.Iterator<java.util.Map.Entry<Integer, SpellAsk>> it = spellAsked.entrySet().iterator();
            while (it.hasNext()) {
                SpellAsk a = it.next().getValue();
                if (now - a.time > 10000) {
                    spellAskedKeys.remove(a.key);
                    it.remove();
                }
            }
            java.util.HashSet<String> learned = spellLearned();
            java.util.ArrayList<String> missing = new java.util.ArrayList<>();
            for (int i = 0; i < words.length; i++) {
                String w = words[i];
                if (w == null || w.isEmpty()) continue;
                if (learned.contains(w) || learned.contains(w.toLowerCase())) {
                    out[i] = "1";
                    continue;
                }
                String key = spellKey(language, w);
                String cached = spellCache.get(key);
                if (cached != null) {
                    out[i] = cached;
                } else if (spellAskedKeys.add(key)) {
                    missing.add(w);
                }
            }
            if (missing.isEmpty()) return out;
            request = new SpellRequest(missing.size());
            for (String w : missing) {
                int seq = ++spellSequence;
                spellAsked.put(seq, new SpellAsk(spellKey(language, w), request));
                ask.add(new android.view.textservice.TextInfo(w, seq, seq));
            }
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.view.textservice.SpellCheckerSession session = spellSession(language);
                if (session == null) {
                    spellForget(request);
                    return;
                }
                // Cada palavra é uma "frase" (a API por palavra, getSuggestions, está obsoleta desde o
                // Android 12 e o corretor do Gboard responde a ela com tudo certo). As respostas
                // voltam na ordem dos pedidos: a fila do ouvinte diz de que palavras são.
                int[] sequences = new int[ask.size()];
                for (int i = 0; i < sequences.length; i++) sequences[i] = ask.get(i).getSequence();
                spellListeners.get(language).batches.add(sequences);
                session.getSentenceSuggestions(ask.toArray(new android.view.textservice.TextInfo[0]), 8);
            }
        });
        boolean finished = false;
        if (android.os.Looper.myLooper() != android.os.Looper.getMainLooper()) {
            try {
                finished = request.done.await(timeoutMs, java.util.concurrent.TimeUnit.MILLISECONDS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            }
        }
        synchronized (spellLock) {
            request.late = !finished;
            for (int i = 0; i < words.length; i++) {
                if (out[i] == null && words[i] != null) out[i] = spellCache.get(spellKey(language, words[i]));
            }
        }
        return out;
    }

    /** A sessão do corretor para o idioma (na thread principal, onde as respostas chegam). */
    private android.view.textservice.SpellCheckerSession spellSession(String language) {
        if (spellSessions.containsKey(language)) return spellSessions.get(language);
        android.view.textservice.SpellCheckerSession session = null;
        try {
            android.view.textservice.TextServicesManager tsm =
                    (android.view.textservice.TextServicesManager) getSystemService(Context.TEXT_SERVICES_MANAGER_SERVICE);
            java.util.Locale locale = language.isEmpty() ? null : java.util.Locale.forLanguageTag(language);
            // Sem idioma: o das configurações do corretor. Null: sem corretor ou sem o idioma.
            SpellListener listener = new SpellListener();
            if (tsm != null) session = tsm.newSpellCheckerSession(null, locale, listener, locale == null);
            spellListeners.put(language, listener);
        } catch (Throwable e) {
            session = null;
        }
        spellSessions.put(language, session);
        return session;
    }

    /** Sem corretor: as palavras do pedido ficam sem resposta e quem espera é solto. */
    private void spellForget(SpellRequest request) {
        synchronized (spellLock) {
            java.util.Iterator<java.util.Map.Entry<Integer, SpellAsk>> it = spellAsked.entrySet().iterator();
            while (it.hasNext()) {
                SpellAsk a = it.next().getValue();
                if (a.request == request) {
                    spellAskedKeys.remove(a.key);
                    it.remove();
                    request.done.countDown();
                }
            }
        }
    }

    /** O ouvinte de cada sessão (na thread principal): os pedidos ainda sem resposta, em ordem. */
    private final HashMap<String, SpellListener> spellListeners = new HashMap<>();

    private final class SpellListener implements android.view.textservice.SpellCheckerSession.SpellCheckerSessionListener {
        final java.util.ArrayDeque<int[]> batches = new java.util.ArrayDeque<>();

        @Override
        public void onGetSuggestions(android.view.textservice.SuggestionsInfo[] results) {
        }

        @Override
        public void onGetSentenceSuggestions(android.view.textservice.SentenceSuggestionsInfo[] results) {
            spellResults(batches.poll(), results);
        }
    }

    /** As respostas do corretor (thread principal): guardadas, e quem espera é solto. */
    private void spellResults(int[] sequences, android.view.textservice.SentenceSuggestionsInfo[] results) {
        if (results == null) return;
        boolean late = false;
        synchronized (spellLock) {
            for (int r = 0; r < results.length; r++) {
                android.view.textservice.SentenceSuggestionsInfo sentence = results[r];
                int words = sentence == null ? 0 : sentence.getSuggestionsCount();
                // A palavra do pedido pela posição; sem a fila, pela sequência que o corretor devolveu.
                int seq = sequences != null && r < sequences.length ? sequences[r]
                        : words > 0 && sentence.getSuggestionsInfoAt(0) != null ? sentence.getSuggestionsInfoAt(0).getSequence() : -1;
                SpellAsk a = spellAsked.remove(seq);
                if (a == null) continue;
                spellAskedKeys.remove(a.key);
                // Sem nenhum trecho marcado, a palavra está certa.
                int attrs = 0;
                StringBuilder suggestions = new StringBuilder();
                for (int j = 0; j < words; j++) {
                    android.view.textservice.SuggestionsInfo info = sentence.getSuggestionsInfoAt(j);
                    if (info == null) continue;
                    attrs |= info.getSuggestionsAttributes();
                    for (int i = 0; i < info.getSuggestionsCount(); i++) {
                        String s = info.getSuggestionAt(i);
                        if (s != null && !s.isEmpty()) suggestions.append('\t').append(s.replace('\t', ' '));
                    }
                }
                if (attrs == 0) attrs = android.view.textservice.SuggestionsInfo.RESULT_ATTR_IN_THE_DICTIONARY;
                String answer = attrs + suggestions.toString();
                spellCache.put(a.key, answer);
                late |= a.request.late;
                a.request.done.countDown();
            }
        }
        if (late) {
            try {
                nativeSpellReady();
            } catch (Throwable e) {
                // Os nativos ainda não registrados: a próxima conferência acha o guardado.
            }
        }
    }

    /**
     * "Adicionar ao dicionário": a palavra passa a valer no app (guardada nas preferências) e
     * vai ao dicionário do usuário, se o sistema deixar (desde o Android 6, só o teclado e o
     * corretor gravam lá).
     */
    public void spellAddWord(String word, String lang) {
        if (word == null || word.isEmpty()) return;
        synchronized (spellLock) {
            java.util.HashSet<String> learned = spellLearned();
            learned.add(word);
            getSharedPreferences(SPELL, MODE_PRIVATE).edit().putStringSet("words", new java.util.HashSet<>(learned)).apply();
            java.util.Iterator<String> it = spellCache.keySet().iterator();
            while (it.hasNext()) {
                if (it.next().endsWith("\n" + word)) it.remove();
            }
        }
        try {
            java.util.Locale locale = lang == null || lang.isEmpty() ? null : java.util.Locale.forLanguageTag(lang);
            android.provider.UserDictionary.Words.addWord(this, word, 250, null, locale);
        } catch (Throwable e) {
            // Recusado pelo sistema: vale só no app.
        }
    }

    private InputView input;
    private final HashMap<Long, WebView> webviews = new HashMap<>();
    /** O painel de cada WebView (a janela-filha), que recorta a vista nas partes que aparecem. */
    private final HashMap<Long, ClipFrame> webframes = new HashMap<>();

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        current = this;
        input = new InputView(this);
        addContentView(input, new ViewGroup.LayoutParams(1, 1));
        fitSystemBars();
        // O link ou o compartilhar que abriu o app: entregue quando o aylis registrar os
        // nativos (deliverPending), que ainda não existem aqui.
        pendingIntent = getIntent();
        // O toque numa notificação push que abriu o app.
        pushOpened(pendingIntent);
        // Aberto por uma ação (WakeAppAction, NotifyAction): por cima do bloqueio e o evento.
        actionOpened(pendingIntent);
        // Aberto por uma chamada do SystemCall (a tela cheia, o atender): por cima do bloqueio.
        callOpened(pendingIntent);
    }

    // ----- AppLink: abrir endereços e apps, compartilhar, pedir, receber -----
    private android.content.Intent pendingIntent;
    private static final int LINK_REQUEST = 7103;
    private long linkRequest;

    /** O aylis chama depois de registrar os nativos: entrega o que abriu o app. */
    public void deliverPending() {
        android.content.Intent intent = pendingIntent;
        pendingIntent = null;
        if (intent != null) {
            deliver(intent);
        }
    }

    /** Um link (ACTION_VIEW) ou o que outro app compartilhou (ACTION_SEND...) vai para o aylis. */
    private void deliver(final android.content.Intent intent) {
        String action = intent.getAction();
        if (android.content.Intent.ACTION_VIEW.equals(action) && intent.getDataString() != null) {
            nativeIncoming(0, intent.getDataString());
            return;
        }
        if (!android.content.Intent.ACTION_SEND.equals(action) && !android.content.Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            return;
        }
        final java.util.ArrayList<android.net.Uri> uris = new java.util.ArrayList<android.net.Uri>();
        if (android.content.Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            java.util.ArrayList<android.os.Parcelable> list = intent.getParcelableArrayListExtra(android.content.Intent.EXTRA_STREAM);
            if (list != null) {
                for (android.os.Parcelable p : list) {
                    uris.add((android.net.Uri) p);
                }
            }
        } else {
            android.os.Parcelable p = intent.getParcelableExtra(android.content.Intent.EXTRA_STREAM);
            if (p != null) {
                uris.add((android.net.Uri) p);
            }
        }
        if (uris.isEmpty()) {
            CharSequence text = intent.getCharSequenceExtra(android.content.Intent.EXTRA_TEXT);
            nativeIncoming(1, text == null ? "" : text.toString());
            return;
        }
        // Os arquivos viram cópias no cache (o URI de outro app não dura): fora da tela.
        new Thread(new Runnable() {
            @Override
            public void run() {
                StringBuilder paths = new StringBuilder();
                java.io.File dir = new java.io.File(getCacheDir(), "received/" + System.currentTimeMillis());
                dir.mkdirs();
                for (android.net.Uri uri : uris) {
                    java.io.File out = new java.io.File(dir, displayName(uri));
                    try (java.io.InputStream in = getContentResolver().openInputStream(uri);
                         java.io.OutputStream os = new java.io.FileOutputStream(out)) {
                        byte[] buf = new byte[1 << 16];
                        int n;
                        while ((n = in.read(buf)) > 0) {
                            os.write(buf, 0, n);
                        }
                        if (paths.length() > 0) {
                            paths.append(';');
                        }
                        paths.append(out.getAbsolutePath());
                    } catch (Exception e) {
                        // O que não deu para copiar fica de fora.
                    }
                }
                nativeIncoming(1, paths.toString());
            }
        }).start();
    }

    public boolean openUrl(String url) {
        try {
            android.content.Intent intent = new android.content.Intent(android.content.Intent.ACTION_VIEW, android.net.Uri.parse(url));
            startActivity(intent);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Abre o app do pacote (no Android 11+, o manifesto precisa listá-lo em <queries>). */
    public boolean openApp(String pkg) {
        android.content.Intent intent = getPackageManager().getLaunchIntentForPackage(pkg);
        if (intent == null) {
            return false;
        }
        try {
            startActivity(intent);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** A folha de compartilhar do sistema: o texto e cópias dos arquivos, lidas pelo Files. */
    public boolean share(String text, String[] paths) {
        try {
            java.util.ArrayList<android.net.Uri> uris = new java.util.ArrayList<android.net.Uri>();
            java.io.File dir = new java.io.File(getCacheDir(), "shared");
            dir.mkdirs();
            for (String path : paths) {
                java.io.File from = new java.io.File(path);
                java.io.File to = new java.io.File(dir, from.getName());
                try (java.io.InputStream in = new java.io.FileInputStream(from);
                     java.io.OutputStream os = new java.io.FileOutputStream(to)) {
                    byte[] buf = new byte[1 << 16];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        os.write(buf, 0, n);
                    }
                }
                uris.add(android.net.Uri.parse("content://" + getPackageName() + ".aylis.files/" + android.net.Uri.encode(to.getName())));
            }
            android.content.Intent intent;
            if (uris.size() > 1) {
                intent = new android.content.Intent(android.content.Intent.ACTION_SEND_MULTIPLE);
                intent.putParcelableArrayListExtra(android.content.Intent.EXTRA_STREAM, uris);
                intent.setType("*/*");
            } else if (uris.size() == 1) {
                intent = new android.content.Intent(android.content.Intent.ACTION_SEND);
                intent.putExtra(android.content.Intent.EXTRA_STREAM, uris.get(0));
                intent.setType(Files.mime(uris.get(0).getLastPathSegment()));
            } else {
                intent = new android.content.Intent(android.content.Intent.ACTION_SEND);
                intent.setType("text/plain");
            }
            if (text != null && !text.isEmpty()) {
                intent.putExtra(android.content.Intent.EXTRA_TEXT, text);
            }
            if (!uris.isEmpty()) {
                android.content.ClipData clip = android.content.ClipData.newRawUri("", uris.get(0));
                for (int i = 1; i < uris.size(); i++) {
                    clip.addItem(new android.content.ClipData.Item(uris.get(i)));
                }
                intent.setClipData(clip);
                intent.addFlags(android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION);
            }
            startActivity(android.content.Intent.createChooser(intent, null));
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    // ----- Loopback: o som que os outros apps tocam (AudioPlaybackCapture) -----
    private static final int LOOPBACK_REQUEST = 7401;
    /** 0 parado, 1 pedindo, 2 gravando, 3 negado. */
    private volatile int loopbackState;
    static volatile android.media.AudioRecord loopback;
    static volatile android.content.Intent projectionData;
    static volatile int projectionResult;

    /** Começa (pede a autorização na primeira vez); devolve o estado. */
    public int loopbackStart() {
        if (loopback != null) {
            return 2;
        }
        if (loopbackState == 1 || loopbackState == 3) {
            return loopbackState;
        }
        if (!hasPermission("android.permission.RECORD_AUDIO")) {
            ensurePermission("android.permission.RECORD_AUDIO");
            return 1;
        }
        loopbackState = 1;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.media.projection.MediaProjectionManager m = (android.media.projection.MediaProjectionManager) getSystemService(Context.MEDIA_PROJECTION_SERVICE);
                startActivityForResult(m.createScreenCaptureIntent(), LOOPBACK_REQUEST);
            }
        });
        return 1;
    }

    /** As amostras que chegaram (estéreo intercalado); 0 nenhuma. */
    public int loopbackRead(short[] buffer) {
        android.media.AudioRecord r = loopback;
        if (r == null) {
            return 0;
        }
        int n = r.read(buffer, 0, buffer.length, android.media.AudioRecord.READ_NON_BLOCKING);
        return Math.max(n, 0);
    }

    public void loopbackStop() {
        android.media.AudioRecord r = loopback;
        loopback = null;
        if (r != null) {
            r.stop();
            r.release();
        }
        loopbackState = 0;
        stopService(new android.content.Intent(this, Projection.class));
    }

    /**
     * O serviço da captura: desde o Android 10 a gravação do som dos outros apps precisa de um
     * serviço em primeiro plano do tipo mediaProjection rodando enquanto dura.
     */
    public static class Projection extends android.app.Service {
        @Override
        public android.os.IBinder onBind(android.content.Intent intent) {
            return null;
        }

        @Override
        public int onStartCommand(android.content.Intent intent, int flags, int startId) {
            android.app.NotificationManager nm = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new android.app.NotificationChannel("aylis.loopback", "Captura do som", android.app.NotificationManager.IMPORTANCE_LOW));
            int icon = getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.ic_btn_speak_now;
            android.app.Notification n = new android.app.Notification.Builder(this, "aylis.loopback")
                .setContentTitle("Gravando o som dos apps").setSmallIcon(icon).setOngoing(true).build();
            AylisActivity a = current;
            try {
                startForeground(7402, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
                android.media.projection.MediaProjectionManager m = (android.media.projection.MediaProjectionManager) getSystemService(Context.MEDIA_PROJECTION_SERVICE);
                android.media.projection.MediaProjection p = m.getMediaProjection(projectionResult, projectionData);
                android.media.AudioPlaybackCaptureConfiguration config = new android.media.AudioPlaybackCaptureConfiguration.Builder(p)
                    .addMatchingUsage(android.media.AudioAttributes.USAGE_MEDIA)
                    .addMatchingUsage(android.media.AudioAttributes.USAGE_GAME)
                    .addMatchingUsage(android.media.AudioAttributes.USAGE_UNKNOWN)
                    .build();
                android.media.AudioFormat format = new android.media.AudioFormat.Builder()
                    .setEncoding(android.media.AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(48000)
                    .setChannelMask(android.media.AudioFormat.CHANNEL_IN_STEREO)
                    .build();
                android.media.AudioRecord r = new android.media.AudioRecord.Builder()
                    .setAudioFormat(format)
                    .setBufferSizeInBytes(48000 * 4)
                    .setAudioPlaybackCaptureConfig(config)
                    .build();
                r.startRecording();
                loopback = r;
                if (a != null) {
                    a.loopbackState = 2;
                }
            } catch (Exception e) {
                if (a != null) {
                    a.loopbackState = 3;
                }
                stopSelf();
            }
            return START_NOT_STICKY;
        }
    }

    // ----- Nfc: ler e gravar tags NDEF (o modo leitor, só com o app na frente) -----
    // Os eventos vão para uma fila que o aylis lê (nfcPoll), um por linha, campos com tab:
    // "tag id tecnologia gravável ndef-hex", "written" e "error mensagem".
    private final java.util.concurrent.ConcurrentLinkedQueue<String> nfcEvents = new java.util.concurrent.ConcurrentLinkedQueue<String>();
    private volatile boolean nfcReading;
    private volatile byte[] nfcPendingWrite;
    private boolean resumed;

    private static String hex(byte[] bytes) {
        if (bytes == null) {
            return "";
        }
        StringBuilder sb = new StringBuilder();
        for (byte b : bytes) {
            sb.append(String.format("%02X", b & 0xFF));
        }
        return sb.toString();
    }

    private static byte[] unhex(String text) {
        int n = text.length() / 2;
        byte[] out = new byte[n];
        for (int i = 0; i < n; i++) {
            out[i] = (byte) Integer.parseInt(text.substring(i * 2, i * 2 + 2), 16);
        }
        return out;
    }

    /** Uma linha só, sem tab (os campos dos eventos). */
    private static String field(String text) {
        return text == null ? "" : text.replace('\t', ' ').replace('\n', ' ').replace('\r', ' ');
    }

    private static String message(Exception e) {
        String m = e.getMessage();
        return field(m == null || m.isEmpty() ? e.getClass().getSimpleName() : m);
    }

    public boolean nfcAvailable() {
        return android.nfc.NfcAdapter.getDefaultAdapter(this) != null;
    }

    public boolean nfcEnabled() {
        android.nfc.NfcAdapter a = android.nfc.NfcAdapter.getDefaultAdapter(this);
        return a != null && a.isEnabled();
    }

    public void nfcRead(boolean on) {
        nfcReading = on;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                applyNfc();
            }
        });
    }

    /** Grava na próxima tag que encostar (a mensagem NDEF montada pelo aylis, em hex). */
    public void nfcWrite(String ndefHex) {
        nfcPendingWrite = ndefHex.isEmpty() ? null : unhex(ndefHex);
    }

    public String nfcPoll() {
        StringBuilder sb = new StringBuilder();
        String e;
        while ((e = nfcEvents.poll()) != null) {
            sb.append(e).append('\n');
        }
        return sb.toString();
    }

    private void applyNfc() {
        android.nfc.NfcAdapter a = android.nfc.NfcAdapter.getDefaultAdapter(this);
        if (a == null) {
            return;
        }
        try {
            if (nfcReading && resumed) {
                int flags = android.nfc.NfcAdapter.FLAG_READER_NFC_A | android.nfc.NfcAdapter.FLAG_READER_NFC_B | android.nfc.NfcAdapter.FLAG_READER_NFC_F
                    | android.nfc.NfcAdapter.FLAG_READER_NFC_V | android.nfc.NfcAdapter.FLAG_READER_NFC_BARCODE;
                a.enableReaderMode(this, new android.nfc.NfcAdapter.ReaderCallback() {
                    @Override
                    public void onTagDiscovered(android.nfc.Tag tag) {
                        onNfcTag(tag);
                    }
                }, flags, null);
            } else {
                a.disableReaderMode(this);
            }
        } catch (Exception e) {
            nfcEvents.add("error\t" + message(e));
        }
    }

    /** A tecnologia principal da tag, pelo nome curto (NfcA, MifareUltralight, IsoDep...). */
    private static String techName(android.nfc.Tag tag) {
        String best = "";
        for (String t : tag.getTechList()) {
            String name = t.substring(t.lastIndexOf('.') + 1);
            if (best.isEmpty() || name.startsWith("Mifare") || name.equals("IsoDep")) {
                best = name;
            }
        }
        return best;
    }

    private void onNfcTag(android.nfc.Tag tag) {
        android.nfc.tech.Ndef ndef = android.nfc.tech.Ndef.get(tag);
        byte[] pending = nfcPendingWrite;
        if (pending != null) {
            nfcPendingWrite = null;
            try {
                android.nfc.NdefMessage m = new android.nfc.NdefMessage(pending);
                if (ndef != null) {
                    ndef.connect();
                    try {
                        if (!ndef.isWritable()) {
                            throw new java.io.IOException("a tag é só de leitura");
                        }
                        if (ndef.getMaxSize() < pending.length) {
                            throw new java.io.IOException("a mensagem não cabe na tag (" + pending.length + " de " + ndef.getMaxSize() + " bytes)");
                        }
                        ndef.writeNdefMessage(m);
                    } finally {
                        ndef.close();
                    }
                } else {
                    android.nfc.tech.NdefFormatable f = android.nfc.tech.NdefFormatable.get(tag);
                    if (f == null) {
                        throw new java.io.IOException("a tag não aceita NDEF");
                    }
                    f.connect();
                    try {
                        f.format(m);
                    } finally {
                        f.close();
                    }
                    ndef = android.nfc.tech.Ndef.get(tag);
                }
                nfcEvents.add("written");
            } catch (Exception e) {
                nfcEvents.add("error\t" + message(e));
            }
        }
        byte[] message = null;
        boolean writable = false;
        if (ndef != null) {
            try {
                ndef.connect();
                try {
                    android.nfc.NdefMessage m = ndef.getNdefMessage();
                    if (m != null) {
                        message = m.toByteArray();
                    }
                    writable = ndef.isWritable();
                } finally {
                    ndef.close();
                }
            } catch (Exception e) {
                // Tirada antes de terminar: fica com o que tinha (o id, ao menos).
                android.nfc.NdefMessage m = ndef.getCachedNdefMessage();
                if (m != null) {
                    message = m.toByteArray();
                }
            }
        } else {
            writable = android.nfc.tech.NdefFormatable.get(tag) != null;
        }
        nfcEvents.add("tag\t" + hex(tag.getId()) + "\t" + techName(tag) + "\t" + (writable ? "1" : "0") + "\t" + hex(message));
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        if (nfcReading) {
            applyNfc();
        }
    }

    @Override
    protected void onPause() {
        resumed = false;
        if (nfcReading) {
            applyNfc();
        }
        super.onPause();
    }

    // ----- Bluetooth: BLE (procurar, conectar, ler, gravar, notify) e o clássico (RFCOMM) -----
    // Os eventos vão para uma fila que o aylis lê (btPoll), um por linha, campos com tab:
    // "found id nome rssi", "scanstop", "connected id serviço/característica props;...",
    // "disconnected id", "value id característica hex", "written id característica",
    // "received id hex" e "error mensagem".
    private final java.util.concurrent.ConcurrentLinkedQueue<String> btEvents = new java.util.concurrent.ConcurrentLinkedQueue<String>();
    private final HashMap<String, android.bluetooth.BluetoothGatt> gatts = new HashMap<String, android.bluetooth.BluetoothGatt>();
    private final HashMap<String, android.bluetooth.BluetoothSocket> sockets = new HashMap<String, android.bluetooth.BluetoothSocket>();
    private android.bluetooth.le.ScanCallback btScanCallback;
    /** O Android faz uma operação GATT por vez: as outras esperam aqui. */
    private final java.util.ArrayDeque<Runnable> btOps = new java.util.ArrayDeque<Runnable>();
    private boolean btBusy;
    private static final java.util.UUID CCCD = java.util.UUID.fromString("00002902-0000-1000-8000-00805f9b34fb");
    private static final java.util.UUID SPP = java.util.UUID.fromString("00001101-0000-1000-8000-00805f9b34fb");

    private android.bluetooth.BluetoothAdapter btAdapter() {
        android.bluetooth.BluetoothManager m = (android.bluetooth.BluetoothManager) getSystemService(Context.BLUETOOTH_SERVICE);
        return m == null ? null : m.getAdapter();
    }

    public boolean btAvailable() {
        return btAdapter() != null;
    }

    public boolean btEnabled() {
        android.bluetooth.BluetoothAdapter a = btAdapter();
        return a != null && a.isEnabled();
    }

    /** As permissões de procurar e conectar (Android 12+) ou a localização (antes): pede as que faltam. */
    private boolean btPermissions() {
        String[] needed = Build.VERSION.SDK_INT >= 31
            ? new String[] { "android.permission.BLUETOOTH_SCAN", "android.permission.BLUETOOTH_CONNECT" }
            : new String[] { "android.permission.ACCESS_FINE_LOCATION" };
        boolean ok = true;
        for (String p : needed) {
            if (!ensurePermission(p)) {
                ok = false;
            }
        }
        if (!ok) {
            btEvents.add("error\tsem a permissão do Bluetooth (pedida agora; tente de novo)");
        }
        return ok;
    }

    private android.bluetooth.BluetoothAdapter btReady() {
        android.bluetooth.BluetoothAdapter a = btAdapter();
        if (a == null) {
            btEvents.add("error\teste aparelho não tem Bluetooth");
            return null;
        }
        if (!btPermissions()) {
            return null;
        }
        if (!a.isEnabled()) {
            btEvents.add("error\to Bluetooth está desligado");
            return null;
        }
        return a;
    }

    public String btPoll() {
        StringBuilder sb = new StringBuilder();
        String e;
        while ((e = btEvents.poll()) != null) {
            sb.append(e).append('\n');
        }
        return sb.toString();
    }

    public void btScan(final boolean on, final String services, final String name) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.bluetooth.BluetoothAdapter a = on ? btReady() : btAdapter();
                android.bluetooth.le.BluetoothLeScanner s = a == null ? null : a.getBluetoothLeScanner();
                try {
                    if (s != null && btScanCallback != null) {
                        s.stopScan(btScanCallback);
                    }
                    btScanCallback = null;
                    if (!on || s == null) {
                        btEvents.add("scanstop");
                        return;
                    }
                    java.util.ArrayList<android.bluetooth.le.ScanFilter> filters = new java.util.ArrayList<android.bluetooth.le.ScanFilter>();
                    for (String u : services.split(";")) {
                        if (!u.trim().isEmpty()) {
                            filters.add(new android.bluetooth.le.ScanFilter.Builder().setServiceUuid(new android.os.ParcelUuid(java.util.UUID.fromString(u.trim()))).build());
                        }
                    }
                    final String wanted = name.toLowerCase();
                    btScanCallback = new android.bluetooth.le.ScanCallback() {
                        @Override
                        public void onScanResult(int type, android.bluetooth.le.ScanResult r) {
                            String n = null;
                            try {
                                n = r.getDevice().getName();
                            } catch (SecurityException e) {
                                // Sem BLUETOOTH_CONNECT o nome do aparelho não vem; o do anúncio, sim.
                            }
                            if (n == null && r.getScanRecord() != null) {
                                n = r.getScanRecord().getDeviceName();
                            }
                            if (n == null) {
                                n = "";
                            }
                            if (!wanted.isEmpty() && !n.toLowerCase().contains(wanted)) {
                                return;
                            }
                            btEvents.add("found\t" + r.getDevice().getAddress() + "\t" + field(n) + "\t" + r.getRssi());
                        }

                        @Override
                        public void onScanFailed(int code) {
                            btEvents.add("error\tfalha ao procurar aparelhos (" + code + ")");
                            btEvents.add("scanstop");
                        }
                    };
                    android.bluetooth.le.ScanSettings settings = new android.bluetooth.le.ScanSettings.Builder().setScanMode(android.bluetooth.le.ScanSettings.SCAN_MODE_LOW_LATENCY).build();
                    s.startScan(filters, settings, btScanCallback);
                } catch (Exception e) {
                    btEvents.add("error\t" + message(e));
                    btEvents.add("scanstop");
                }
            }
        });
    }

    private static String btProps(int p) {
        StringBuilder sb = new StringBuilder();
        if ((p & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_READ) != 0) sb.append("read,");
        if ((p & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_WRITE) != 0) sb.append("write,");
        if ((p & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE) != 0) sb.append("write_without_response,");
        if ((p & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_NOTIFY) != 0) sb.append("notify,");
        if ((p & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_INDICATE) != 0) sb.append("indicate,");
        return sb.length() > 0 ? sb.substring(0, sb.length() - 1) : "";
    }

    /** Põe a operação na fila (ou roda já, se nenhuma estiver em andamento). */
    private void btQueue(Runnable op) {
        synchronized (btOps) {
            btOps.add(op);
            if (btBusy) {
                return;
            }
            btBusy = true;
        }
        btNext();
    }

    /** Roda a próxima operação; cada uma chama btDone quando o Android responde. */
    private void btNext() {
        Runnable op;
        synchronized (btOps) {
            op = btOps.poll();
            if (op == null) {
                btBusy = false;
                return;
            }
        }
        try {
            op.run();
        } catch (Exception e) {
            btEvents.add("error\t" + message(e));
            btNext();
        }
    }

    private void btDone() {
        btNext();
    }

    public void btConnect(final String id) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.bluetooth.BluetoothAdapter a = btReady();
                if (a == null) {
                    return;
                }
                try {
                    android.bluetooth.BluetoothDevice d = a.getRemoteDevice(id);
                    android.bluetooth.BluetoothGatt g = d.connectGatt(AylisActivity.this, false, new android.bluetooth.BluetoothGattCallback() {
                        @Override
                        public void onConnectionStateChange(android.bluetooth.BluetoothGatt gatt, int status, int state) {
                            if (state == android.bluetooth.BluetoothProfile.STATE_CONNECTED) {
                                gatt.discoverServices();
                            } else if (state == android.bluetooth.BluetoothProfile.STATE_DISCONNECTED) {
                                synchronized (gatts) {
                                    gatts.remove(id);
                                }
                                gatt.close();
                                if (status != android.bluetooth.BluetoothGatt.GATT_SUCCESS) {
                                    btEvents.add("error\tconexão com " + id + " perdida (" + status + ")");
                                }
                                btEvents.add("disconnected\t" + id);
                            }
                        }

                        @Override
                        public void onServicesDiscovered(android.bluetooth.BluetoothGatt gatt, int status) {
                            StringBuilder sb = new StringBuilder();
                            for (android.bluetooth.BluetoothGattService svc : gatt.getServices()) {
                                for (android.bluetooth.BluetoothGattCharacteristic c : svc.getCharacteristics()) {
                                    sb.append(svc.getUuid()).append('/').append(c.getUuid()).append(' ').append(btProps(c.getProperties())).append(';');
                                }
                            }
                            btEvents.add("connected\t" + id + "\t" + sb);
                        }

                        @Override
                        @SuppressWarnings("deprecation")
                        public void onCharacteristicRead(android.bluetooth.BluetoothGatt gatt, android.bluetooth.BluetoothGattCharacteristic c, int status) {
                            if (status == android.bluetooth.BluetoothGatt.GATT_SUCCESS) {
                                btEvents.add("value\t" + id + "\t" + c.getUuid() + "\t" + hex(c.getValue()));
                            } else {
                                btEvents.add("error\tfalha ao ler " + c.getUuid() + " (" + status + ")");
                            }
                            btDone();
                        }

                        @Override
                        @SuppressWarnings("deprecation")
                        public void onCharacteristicChanged(android.bluetooth.BluetoothGatt gatt, android.bluetooth.BluetoothGattCharacteristic c) {
                            btEvents.add("value\t" + id + "\t" + c.getUuid() + "\t" + hex(c.getValue()));
                        }

                        @Override
                        public void onCharacteristicWrite(android.bluetooth.BluetoothGatt gatt, android.bluetooth.BluetoothGattCharacteristic c, int status) {
                            if (status == android.bluetooth.BluetoothGatt.GATT_SUCCESS) {
                                btEvents.add("written\t" + id + "\t" + c.getUuid());
                            } else {
                                btEvents.add("error\tfalha ao gravar " + c.getUuid() + " (" + status + ")");
                            }
                            btDone();
                        }

                        @Override
                        public void onDescriptorWrite(android.bluetooth.BluetoothGatt gatt, android.bluetooth.BluetoothGattDescriptor d, int status) {
                            if (status != android.bluetooth.BluetoothGatt.GATT_SUCCESS) {
                                btEvents.add("error\tfalha ao ligar o aviso de " + d.getCharacteristic().getUuid() + " (" + status + ")");
                            }
                            btDone();
                        }
                    }, android.bluetooth.BluetoothDevice.TRANSPORT_LE);
                    synchronized (gatts) {
                        gatts.put(id, g);
                    }
                } catch (Exception e) {
                    btEvents.add("error\t" + message(e));
                }
            }
        });
    }

    public void btDisconnect(String id) {
        android.bluetooth.BluetoothGatt g;
        synchronized (gatts) {
            g = gatts.get(id);
        }
        if (g != null) {
            try {
                g.disconnect();
            } catch (Exception e) {
                btEvents.add("error\t" + message(e));
            }
        }
    }

    private android.bluetooth.BluetoothGattCharacteristic btCharacteristic(android.bluetooth.BluetoothGatt g, String service, String characteristic) {
        android.bluetooth.BluetoothGattService s = g.getService(java.util.UUID.fromString(service));
        android.bluetooth.BluetoothGattCharacteristic c = s == null ? null : s.getCharacteristic(java.util.UUID.fromString(characteristic));
        if (c == null) {
            btEvents.add("error\tcaracterística " + characteristic + " não encontrada");
        }
        return c;
    }

    private android.bluetooth.BluetoothGatt btGatt(String id) {
        android.bluetooth.BluetoothGatt g;
        synchronized (gatts) {
            g = gatts.get(id);
        }
        if (g == null) {
            btEvents.add("error\t" + id + " não está conectado");
        }
        return g;
    }

    public void btRead(final String id, final String service, final String characteristic) {
        btQueue(new Runnable() {
            @Override
            public void run() {
                android.bluetooth.BluetoothGatt g = btGatt(id);
                android.bluetooth.BluetoothGattCharacteristic c = g == null ? null : btCharacteristic(g, service, characteristic);
                if (c == null || !g.readCharacteristic(c)) {
                    if (c != null) {
                        btEvents.add("error\tfalha ao ler " + characteristic);
                    }
                    btDone();
                }
            }
        });
    }

    @SuppressWarnings("deprecation")
    public void btWrite(final String id, final String service, final String characteristic, final String dataHex, final boolean withResponse) {
        btQueue(new Runnable() {
            @Override
            public void run() {
                android.bluetooth.BluetoothGatt g = btGatt(id);
                android.bluetooth.BluetoothGattCharacteristic c = g == null ? null : btCharacteristic(g, service, characteristic);
                if (c == null) {
                    btDone();
                    return;
                }
                c.setWriteType(withResponse ? android.bluetooth.BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT : android.bluetooth.BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE);
                c.setValue(unhex(dataHex));
                if (!g.writeCharacteristic(c)) {
                    btEvents.add("error\tfalha ao gravar " + characteristic);
                    btDone();
                }
            }
        });
    }

    @SuppressWarnings("deprecation")
    public void btSubscribe(final String id, final String service, final String characteristic, final boolean on) {
        btQueue(new Runnable() {
            @Override
            public void run() {
                android.bluetooth.BluetoothGatt g = btGatt(id);
                android.bluetooth.BluetoothGattCharacteristic c = g == null ? null : btCharacteristic(g, service, characteristic);
                if (c == null) {
                    btDone();
                    return;
                }
                g.setCharacteristicNotification(c, on);
                android.bluetooth.BluetoothGattDescriptor d = c.getDescriptor(CCCD);
                if (d == null) {
                    btDone();
                    return;
                }
                boolean indicate = (c.getProperties() & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_INDICATE) != 0
                    && (c.getProperties() & android.bluetooth.BluetoothGattCharacteristic.PROPERTY_NOTIFY) == 0;
                d.setValue(!on ? android.bluetooth.BluetoothGattDescriptor.DISABLE_NOTIFICATION_VALUE
                    : indicate ? android.bluetooth.BluetoothGattDescriptor.ENABLE_INDICATION_VALUE : android.bluetooth.BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE);
                if (!g.writeDescriptor(d)) {
                    btEvents.add("error\tfalha ao ligar o aviso de " + characteristic);
                    btDone();
                }
            }
        });
    }

    /** Os pareados: "id;nome" por linha. */
    public String btPaired() {
        android.bluetooth.BluetoothAdapter a = btAdapter();
        if (a == null || !btPermissions()) {
            return "";
        }
        StringBuilder sb = new StringBuilder();
        try {
            for (android.bluetooth.BluetoothDevice d : a.getBondedDevices()) {
                sb.append(d.getAddress()).append(';').append(field(d.getName())).append('\n');
            }
        } catch (SecurityException e) {
            btEvents.add("error\t" + message(e));
        }
        return sb.toString();
    }

    /** Abre o canal serial (SPP/RFCOMM) com um pareado, numa thread; o que chega vira "received". */
    public void btOpen(final String id) {
        final android.bluetooth.BluetoothAdapter a = btReady();
        if (a == null) {
            return;
        }
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    android.bluetooth.BluetoothDevice d = a.getRemoteDevice(id);
                    a.cancelDiscovery();
                    android.bluetooth.BluetoothSocket s = d.createRfcommSocketToServiceRecord(SPP);
                    s.connect();
                    synchronized (sockets) {
                        sockets.put(id, s);
                    }
                    btEvents.add("connected\t" + id + "\t");
                    java.io.InputStream in = s.getInputStream();
                    byte[] buffer = new byte[1024];
                    int n;
                    while ((n = in.read(buffer)) > 0) {
                        byte[] got = new byte[n];
                        System.arraycopy(buffer, 0, got, 0, n);
                        btEvents.add("received\t" + id + "\t" + hex(got));
                    }
                } catch (Exception e) {
                    btEvents.add("error\t" + message(e));
                }
                synchronized (sockets) {
                    sockets.remove(id);
                }
                btEvents.add("disconnected\t" + id);
            }
        }, "aylis-bt-" + id).start();
    }

    public boolean btSend(final String id, final String dataHex) {
        final android.bluetooth.BluetoothSocket s;
        synchronized (sockets) {
            s = sockets.get(id);
        }
        if (s == null) {
            return false;
        }
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    s.getOutputStream().write(unhex(dataHex));
                } catch (Exception e) {
                    btEvents.add("error\t" + message(e));
                }
            }
        }, "aylis-bt-send").start();
        return true;
    }

    public void btClose(String id) {
        android.bluetooth.BluetoothSocket s;
        synchronized (sockets) {
            s = sockets.remove(id);
        }
        if (s != null) {
            try {
                s.close();
            } catch (Exception e) {
                btEvents.add("error\t" + message(e));
            }
        }
    }

    // ----- Phone e LockScreen: discar, ligar, o estado das chamadas, o app de telefone -----
    private volatile String callState = "idle";
    private volatile String callNumber = "";
    private Object callWatcher;

    public boolean dial(String number) {
        try {
            startActivity(new android.content.Intent(android.content.Intent.ACTION_DIAL, android.net.Uri.parse("tel:" + android.net.Uri.encode(number))));
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Liga direto; sem a permissão, pede e devolve false (o app tenta de novo). */
    public boolean call(String number) {
        if (!hasPermission("android.permission.CALL_PHONE")) {
            ensurePermission("android.permission.CALL_PHONE");
            return false;
        }
        try {
            startActivity(new android.content.Intent(android.content.Intent.ACTION_CALL, android.net.Uri.parse("tel:" + android.net.Uri.encode(number))));
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    private static String telephonyState(int state) {
        return state == android.telephony.TelephonyManager.CALL_STATE_RINGING ? "ringing"
            : state == android.telephony.TelephonyManager.CALL_STATE_OFFHOOK ? "active" : "idle";
    }

    /** O Android 12+ avisa o estado pelo TelephonyCallback. */
    private static class CallCallback extends android.telephony.TelephonyCallback implements android.telephony.TelephonyCallback.CallStateListener {
        @Override
        public void onCallStateChanged(int state) {
            AylisActivity a = current;
            if (a != null) {
                a.callState = telephonyState(state);
            }
        }
    }

    public void watchCalls(final boolean on) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.telephony.TelephonyManager tm = (android.telephony.TelephonyManager) getSystemService(Context.TELEPHONY_SERVICE);
                if (tm == null || !on || callWatcher != null) {
                    return;
                }
                if (!hasPermission("android.permission.READ_PHONE_STATE")) {
                    ensurePermission("android.permission.READ_PHONE_STATE");
                    return;
                }
                if (Build.VERSION.SDK_INT >= 31) {
                    CallCallback cb = new CallCallback();
                    tm.registerTelephonyCallback(getMainExecutor(), cb);
                    callWatcher = cb;
                } else {
                    android.telephony.PhoneStateListener l = new android.telephony.PhoneStateListener() {
                        @Override
                        public void onCallStateChanged(int state, String number) {
                            callState = telephonyState(state);
                            if (number != null && !number.isEmpty()) {
                                callNumber = number;
                            }
                        }
                    };
                    tm.listen(l, android.telephony.PhoneStateListener.LISTEN_CALL_STATE);
                    callWatcher = l;
                }
            }
        });
    }

    /** "estado;número": o do app de telefone (se for o discador) ou o do sistema. */
    public String callInfo() {
        if (callWatcher == null && hasPermission("android.permission.READ_PHONE_STATE")) {
            watchCalls(true);
        }
        android.telecom.Call c = Calls.current;
        if (c != null) {
            return Calls.stateName(c.getState()) + ";" + Calls.number;
        }
        return callState + ";" + callNumber;
    }

    public void requestDialer() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.app.role.RoleManager rm = (android.app.role.RoleManager) getSystemService(Context.ROLE_SERVICE);
                if (rm != null && rm.isRoleAvailable(android.app.role.RoleManager.ROLE_DIALER) && !rm.isRoleHeld(android.app.role.RoleManager.ROLE_DIALER)) {
                    startActivityForResult(rm.createRequestRoleIntent(android.app.role.RoleManager.ROLE_DIALER), 7301);
                }
            }
        });
    }

    public boolean answer() {
        android.telecom.Call c = Calls.current;
        if (c == null) {
            return false;
        }
        c.answer(android.telecom.VideoProfile.STATE_AUDIO_ONLY);
        return true;
    }

    public boolean reject() {
        android.telecom.Call c = Calls.current;
        if (c == null) {
            return false;
        }
        c.reject(false, null);
        return true;
    }

    public boolean hangUp() {
        android.telecom.Call c = Calls.current;
        if (c == null) {
            return false;
        }
        c.disconnect();
        return true;
    }

    /** As últimas chamadas: "número|tipo|quando (ms)|segundos" por linha; null sem a permissão. */
    public String callHistory(int max) {
        if (!hasPermission("android.permission.READ_CALL_LOG")) {
            ensurePermission("android.permission.READ_CALL_LOG");
            return null;
        }
        StringBuilder out = new StringBuilder();
        try (android.database.Cursor c = getContentResolver().query(android.provider.CallLog.Calls.CONTENT_URI,
                new String[] { android.provider.CallLog.Calls.NUMBER, android.provider.CallLog.Calls.TYPE, android.provider.CallLog.Calls.DATE, android.provider.CallLog.Calls.DURATION },
                null, null, android.provider.CallLog.Calls.DATE + " DESC")) {
            int n = 0;
            while (c != null && c.moveToNext() && n++ < max) {
                int type = c.getInt(1);
                String kind = type == android.provider.CallLog.Calls.INCOMING_TYPE ? "recebida" : type == android.provider.CallLog.Calls.OUTGOING_TYPE ? "feita" : type == android.provider.CallLog.Calls.MISSED_TYPE ? "perdida" : "outra";
                out.append(c.getString(0)).append('|').append(kind).append('|').append(c.getLong(2)).append('|').append(c.getLong(3)).append('\n');
            }
        } catch (Exception e) {
            return null;
        }
        return out.toString();
    }

    /** O form por cima da tela de bloqueio e acender a tela ao abrir. */
    public void setLockScreen(final boolean show, final boolean turnOn) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                setShowWhenLocked(show);
                setTurnScreenOn(turnOn);
            }
        });
    }

    // ----- Picture-in-Picture (o PictureInPicture do Aylis) -----
    // O app numa janela pequena por cima dos outros (Android 8+). A activity precisa do
    // supportsPictureInPicture no manifesto (a publicação põe quando um form usa o componente).
    // A entrada sozinha ao sair do app é do sistema no 12+ (setAutoEnterEnabled) e, antes, do
    // onUserLeaveHint.

    private volatile boolean pipEnabled, pipAuto;
    private volatile int pipWidth, pipHeight;

    /** O aparelho tem a janela pequena (nos de pouca memória, o sistema não oferece). */
    public boolean pipSupported() {
        return Build.VERSION.SDK_INT >= 26 && getPackageManager().hasSystemFeature(android.content.pm.PackageManager.FEATURE_PICTURE_IN_PICTURE);
    }

    private android.app.PictureInPictureParams pipParams() {
        android.app.PictureInPictureParams.Builder p = new android.app.PictureInPictureParams.Builder();
        if (pipWidth > 0 && pipHeight > 0) {
            p.setAspectRatio(new android.util.Rational(pipWidth, pipHeight));
        }
        if (Build.VERSION.SDK_INT >= 31) {
            p.setAutoEnterEnabled(pipEnabled && pipAuto);
        }
        return p.build();
    }

    /** Liga ou desliga, a proporção (0: a da janela; o Aylis já põe no limite aceito) e a entrada sozinha. */
    public void pipConfigure(final boolean enabled, final int width, final int height, final boolean auto) {
        pipEnabled = enabled;
        pipAuto = auto;
        pipWidth = width;
        pipHeight = height;
        if (!pipSupported()) {
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    setPictureInPictureParams(pipParams());
                } catch (Exception e) {
                    // Sem o supportsPictureInPicture no manifesto: não liga.
                }
                watchWindowSize();
            }
        });
    }

    private boolean watchingSize;

    /** O tamanho de verdade da janela, a cada troca: o da superfície nativa fica no que o
     *  desenho pediu (setBuffersGeometry), e entrar e sair da janela pequena acontece com a
     *  activity pausada, sem o aviso de tamanho do winit. */
    private void watchWindowSize() {
        if (watchingSize) {
            return;
        }
        watchingSize = true;
        final android.view.View decor = getWindow().getDecorView();
        decor.addOnLayoutChangeListener(new android.view.View.OnLayoutChangeListener() {
            @Override
            public void onLayoutChange(android.view.View v, int l, int t, int r, int b, int ol, int ot, int or, int ob) {
                if (r - l != or - ol || b - t != ob - ot) {
                    reportWindowSize(r - l, b - t);
                }
            }
        });
        reportWindowSize(decor.getWidth(), decor.getHeight());
    }

    private static void reportWindowSize(int width, int height) {
        if (width <= 0 || height <= 0) {
            return;
        }
        try {
            nativeWindowSize(width, height);
        } catch (UnsatisfiedLinkError e) {
            // O Aylis ainda não registrou os nativos.
        }
    }

    /** Entra agora na janela pequena; false: o aparelho não tem. */
    public boolean pipEnter() {
        if (!pipSupported()) {
            return false;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    enterPictureInPictureMode(pipParams());
                } catch (Exception e) {
                    // Sem o supportsPictureInPicture no manifesto, ou o usuário desligou nas configurações.
                }
            }
        });
        return true;
    }

    public boolean pipActive() {
        return Build.VERSION.SDK_INT >= 26 && isInPictureInPictureMode();
    }

    /** Antes do Android 12, a entrada sozinha ao sair do app (o botão de início, o gesto). */
    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        if (pipEnabled && pipAuto && Build.VERSION.SDK_INT < 31 && pipSupported()) {
            try {
                enterPictureInPictureMode(pipParams());
            } catch (Exception e) {
                // Sem o supportsPictureInPicture no manifesto: o app vai para trás como sempre.
            }
        }
    }

    @Override
    public void onPictureInPictureModeChanged(boolean active, android.content.res.Configuration config) {
        super.onPictureInPictureModeChanged(active, config);
        try {
            nativePictureInPicture(active);
        } catch (UnsatisfiedLinkError e) {
            // O Aylis ainda não registrou os nativos.
        }
    }

    /** O modo escuro do aparelho, pela configuração da activity (a do processo não muda com o app aberto). */
    public boolean darkMode() {
        return isDark(getResources().getConfiguration());
    }

    private static boolean isDark(android.content.res.Configuration config) {
        return (config.uiMode & android.content.res.Configuration.UI_MODE_NIGHT_MASK) == android.content.res.Configuration.UI_MODE_NIGHT_YES;
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        try {
            nativeAppearance(isDark(config));
        } catch (UnsatisfiedLinkError e) {
            // O Aylis ainda não registrou os nativos: ele lê o darkMode ao abrir.
        }
    }

    public void dismissKeyguard() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.app.KeyguardManager km = (android.app.KeyguardManager) getSystemService(Context.KEYGUARD_SERVICE);
                if (km != null) {
                    km.requestDismissKeyguard(AylisActivity.this, null);
                }
            }
        });
    }

    /**
     * O modo "app de telefone": com o app como discador padrão, o sistema entrega as chamadas
     * aqui (atender, recusar e desligar ficam com o Phone) e abre o app a cada uma.
     */
    public static class Calls extends android.telecom.InCallService {
        static volatile android.telecom.Call current;
        static volatile String number = "";

        static String stateName(int state) {
            switch (state) {
                case android.telecom.Call.STATE_RINGING: return "ringing";
                case android.telecom.Call.STATE_DIALING:
                case android.telecom.Call.STATE_CONNECTING: return "dialing";
                case android.telecom.Call.STATE_ACTIVE: return "active";
                case android.telecom.Call.STATE_HOLDING: return "holding";
                default: return "idle";
            }
        }

        @Override
        public void onCallAdded(android.telecom.Call call) {
            current = call;
            android.net.Uri handle = call.getDetails().getHandle();
            number = handle == null ? "" : handle.getSchemeSpecificPart();
            android.content.Intent open = new android.content.Intent(this, AylisActivity.class);
            open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK);
            startActivity(open);
        }

        @Override
        public void onCallRemoved(android.telecom.Call call) {
            if (current == call) {
                current = null;
            }
        }
    }

    // ----- SystemCall: a chamada do app no Telecom (o ConnectionService autogerenciado) -----
    // A conta (PhoneAccount) com CAPABILITY_SELF_MANAGED e cada chamada uma CallConnection com
    // PROPERTY_SELF_MANAGED: o sistema põe a chamada em espera numa ligação de celular, e o fone
    // Bluetooth, o carro e o relógio atendem e desligam. O que o sistema faz com ela fica
    // guardado nas preferências, também com o app fechado, até o Aylis ler (callPoll): uma linha
    // por evento, "tipo componente id detalhe extra" separados por tab. Não confundir com o
    // Calls acima (o InCallService do modo discador).
    static final String CALLS = "aylis.calls";
    static final String CALL_TAG = "aylis.call";
    static final String CALL_RING_CHANNEL = "aylis.calls.ring";
    static final String CALL_ONGOING_CHANNEL = "aylis.calls.ongoing";
    /** As chamadas vivas, pelo id que o app deu. */
    static final java.util.Map<String, CallConnection> callConnections = new java.util.concurrent.ConcurrentHashMap<String, CallConnection>();
    /** A activity foi posta por cima do bloqueio por uma chamada (sai ao acabar a última). */
    static volatile boolean callOverLock;

    static void callEvent(Context c, String kind, String owner, String id, String detail, String extra) {
        synchronized (CALLS) {
            android.content.SharedPreferences p = c.getSharedPreferences(CALLS, Context.MODE_PRIVATE);
            String line = kind + "\t" + field(owner) + "\t" + field(id) + "\t" + field(detail) + "\t" + field(extra) + "\n";
            p.edit().putString("pending", p.getString("pending", "") + line).commit();
        }
    }

    public String callPoll() {
        synchronized (CALLS) {
            android.content.SharedPreferences p = getSharedPreferences(CALLS, MODE_PRIVATE);
            String pending = p.getString("pending", "");
            if (!pending.isEmpty()) {
                p.edit().remove("pending").commit();
            }
            return pending;
        }
    }

    /** O Telecom existe aqui: o FEATURE_TELECOM do Android 13+, o FEATURE_CONNECTION_SERVICE de antes (ou a telefonia). */
    public boolean callSupported() {
        android.content.pm.PackageManager pm = getPackageManager();
        boolean telecom = pm.hasSystemFeature("android.software.telecom") || pm.hasSystemFeature("android.software.connectionservice")
            || pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_TELEPHONY);
        return telecom && getSystemService(Context.TELECOM_SERVICE) != null;
    }

    static android.telecom.PhoneAccountHandle callAccount(Context c) {
        return new android.telecom.PhoneAccountHandle(new android.content.ComponentName(c, CallService.class), "aylis");
    }

    /** Registra a conta e guarda os textos da notificação (para valer com o app fechado). Devolve o erro. */
    public String callConfigure(String label, boolean video, String timeout, String channel, String answer, String decline, String ongoing, String hangUp) {
        getSharedPreferences(CALLS, MODE_PRIVATE).edit()
            .putString("channel", channel).putString("answer", answer).putString("decline", decline)
            .putString("ongoing", ongoing).putString("hangup", hangUp).putString("timeout", timeout).commit();
        if (Build.VERSION.SDK_INT >= 33) {
            ensurePermission("android.permission.POST_NOTIFICATIONS");
        }
        return callRegister(this, label, video);
    }

    static String callRegister(Context c, String label, boolean video) {
        try {
            android.telecom.TelecomManager tm = (android.telecom.TelecomManager) c.getSystemService(Context.TELECOM_SERVICE);
            int caps = android.telecom.PhoneAccount.CAPABILITY_SELF_MANAGED;
            if (video) {
                caps |= android.telecom.PhoneAccount.CAPABILITY_VIDEO_CALLING | android.telecom.PhoneAccount.CAPABILITY_SUPPORTS_VIDEO_CALLING;
            }
            String name = label == null || label.trim().isEmpty() ? "Aylis" : label.trim();
            int icon = c.getApplicationInfo().icon != 0 ? c.getApplicationInfo().icon : android.R.drawable.sym_action_call;
            android.telecom.PhoneAccount account = android.telecom.PhoneAccount.builder(callAccount(c), name)
                .setCapabilities(caps)
                .setShortDescription(name)
                .setIcon(android.graphics.drawable.Icon.createWithResource(c, icon))
                .addSupportedUriScheme(android.telecom.PhoneAccount.SCHEME_SIP)
                .addSupportedUriScheme(android.telecom.PhoneAccount.SCHEME_TEL)
                .build();
            tm.registerPhoneAccount(account);
            c.getSharedPreferences(CALLS, Context.MODE_PRIVATE).edit().putString("label", name).putBoolean("video", video).commit();
            return "";
        } catch (Exception e) {
            return message(e);
        }
    }

    /** O endereço no formato do Telecom: um número vira tel:, o resto sip:. */
    static android.net.Uri callAddress(String address) {
        String a = address == null ? "" : address.trim();
        return android.net.Uri.fromParts(a.matches("[+0-9 ()-]+") ? android.telecom.PhoneAccount.SCHEME_TEL : android.telecom.PhoneAccount.SCHEME_SIP, a, null);
    }

    static android.os.Bundle callExtras(String owner, String id, String name, boolean video) {
        android.os.Bundle b = new android.os.Bundle();
        b.putString("aylis.call.owner", owner);
        b.putString("aylis.call.id", id);
        b.putString("aylis.call.name", name == null ? "" : name);
        b.putBoolean("aylis.call.video", video);
        return b;
    }

    public String callIncoming(String owner, String id, String name, String address, boolean video) {
        return callIncomingFrom(this, owner, id, name, address, video);
    }

    /** A chamada recebida (o app aberto, ou a regra do push com ele fechado). Devolve o erro. */
    static String callIncomingFrom(Context c, String owner, String id, String name, String address, boolean video) {
        try {
            android.telecom.TelecomManager tm = (android.telecom.TelecomManager) c.getSystemService(Context.TELECOM_SERVICE);
            android.os.Bundle mine = callExtras(owner, id, name, video);
            android.os.Bundle extras = new android.os.Bundle(mine);
            extras.putParcelable(android.telecom.TelecomManager.EXTRA_INCOMING_CALL_ADDRESS, callAddress(address));
            extras.putBundle(android.telecom.TelecomManager.EXTRA_INCOMING_CALL_EXTRAS, mine);
            extras.putInt(android.telecom.TelecomManager.EXTRA_INCOMING_VIDEO_STATE,
                video ? android.telecom.VideoProfile.STATE_BIDIRECTIONAL : android.telecom.VideoProfile.STATE_AUDIO_ONLY);
            tm.addNewIncomingCall(callAccount(c), extras);
            return "";
        } catch (Exception e) {
            return message(e);
        }
    }

    public String callOutgoing(String owner, String id, String address, boolean video) {
        try {
            android.telecom.TelecomManager tm = (android.telecom.TelecomManager) getSystemService(Context.TELECOM_SERVICE);
            android.os.Bundle mine = callExtras(owner, id, "", video);
            android.os.Bundle extras = new android.os.Bundle();
            extras.putParcelable(android.telecom.TelecomManager.EXTRA_PHONE_ACCOUNT_HANDLE, callAccount(this));
            extras.putBundle(android.telecom.TelecomManager.EXTRA_OUTGOING_CALL_EXTRAS, mine);
            extras.putInt(android.telecom.TelecomManager.EXTRA_START_CALL_WITH_VIDEO_STATE,
                video ? android.telecom.VideoProfile.STATE_BIDIRECTIONAL : android.telecom.VideoProfile.STATE_AUDIO_ONLY);
            tm.placeCall(callAddress(address), extras);
            return "";
        } catch (Exception e) {
            return message(e);
        }
    }

    public String callSetActive(String id) {
        CallConnection conn = callConnections.get(id);
        if (conn == null) {
            return "no_call";
        }
        conn.cancelRinging();
        conn.setActive();
        return "";
    }

    public String callSetHeld(String id, boolean held) {
        CallConnection conn = callConnections.get(id);
        if (conn == null) {
            return "no_call";
        }
        if (held) {
            conn.setOnHold();
        } else {
            conn.setActive();
        }
        return "";
    }

    /** Encerra pelo app (sem evento: quem pediu já sabe). */
    public String callEnd(String id, String reason) {
        CallConnection conn = callConnections.get(id);
        if (conn == null) {
            return "no_call";
        }
        conn.finish(callCause(reason), null);
        return "";
    }

    static int callCause(String reason) {
        switch (reason == null ? "" : reason) {
            case "remote": return android.telecom.DisconnectCause.REMOTE;
            case "local": return android.telecom.DisconnectCause.LOCAL;
            case "rejected": return android.telecom.DisconnectCause.REJECTED;
            case "missed": return android.telecom.DisconnectCause.MISSED;
            case "busy": return android.telecom.DisconnectCause.BUSY;
            case "answered_elsewhere": return android.telecom.DisconnectCause.ANSWERED_ELSEWHERE;
            default: return android.telecom.DisconnectCause.ERROR;
        }
    }

    /** Troca a saída do som (a mesma para todas as chamadas): pelo CallEndpoint no 14+, pelo setAudioRoute antes. */
    public String callSetRoute(String route) {
        CallConnection conn = null;
        for (CallConnection c : callConnections.values()) {
            if (conn == null || c.getState() == android.telecom.Connection.STATE_ACTIVE) {
                conn = c;
            }
        }
        if (conn == null) {
            return "no_call";
        }
        return conn.route(route);
    }

    static String routeName(int audioStateRoute) {
        switch (audioStateRoute) {
            case android.telecom.CallAudioState.ROUTE_SPEAKER: return "speaker";
            case android.telecom.CallAudioState.ROUTE_BLUETOOTH: return "bluetooth";
            case android.telecom.CallAudioState.ROUTE_WIRED_HEADSET: return "wired_headset";
            default: return "earpiece";
        }
    }

    static int routeCode(String route) {
        switch (route) {
            case "speaker": return android.telecom.CallAudioState.ROUTE_SPEAKER;
            case "bluetooth": return android.telecom.CallAudioState.ROUTE_BLUETOOTH;
            case "wired_headset": return android.telecom.CallAudioState.ROUTE_WIRED_HEADSET;
            default: return android.telecom.CallAudioState.ROUTE_EARPIECE;
        }
    }

    /** O tipo de um CallEndpoint (Android 14+) no nome da rota; outro tipo (streaming): null. */
    static String endpointName(int type) {
        switch (type) {
            case 1: return "earpiece";
            case 2: return "bluetooth";
            case 3: return "wired_headset";
            case 4: return "speaker";
            default: return null;
        }
    }

    /** Cria a chamada que o Telecom pediu (a recebida ou a feita). */
    static android.telecom.Connection newCallConnection(Context c, android.telecom.ConnectionRequest request, boolean incoming) {
        android.os.Bundle e = request.getExtras();
        android.os.Bundle nested = e == null ? null : e.getBundle(incoming ? android.telecom.TelecomManager.EXTRA_INCOMING_CALL_EXTRAS : android.telecom.TelecomManager.EXTRA_OUTGOING_CALL_EXTRAS);
        android.os.Bundle mine = nested != null && nested.containsKey("aylis.call.id") ? nested : e == null ? new android.os.Bundle() : e;
        String id = mine.getString("aylis.call.id", "");
        if (id.isEmpty()) {
            id = "call" + System.currentTimeMillis();
        }
        boolean video = mine.getBoolean("aylis.call.video", request.getVideoState() != android.telecom.VideoProfile.STATE_AUDIO_ONLY);
        CallConnection conn = new CallConnection(c.getApplicationContext(), mine.getString("aylis.call.owner", ""), id, mine.getString("aylis.call.name", ""), incoming);
        conn.setConnectionProperties(android.telecom.Connection.PROPERTY_SELF_MANAGED);
        int caps = android.telecom.Connection.CAPABILITY_HOLD | android.telecom.Connection.CAPABILITY_SUPPORT_HOLD | android.telecom.Connection.CAPABILITY_MUTE;
        if (video) {
            caps |= android.telecom.Connection.CAPABILITY_SUPPORTS_VT_LOCAL_BIDIRECTIONAL | android.telecom.Connection.CAPABILITY_SUPPORTS_VT_REMOTE_BIDIRECTIONAL;
        }
        conn.setConnectionCapabilities(caps);
        conn.setAudioModeIsVoip(true);
        if (request.getAddress() != null) {
            conn.setAddress(request.getAddress(), android.telecom.TelecomManager.PRESENTATION_ALLOWED);
        }
        if (!conn.name.isEmpty()) {
            conn.setCallerDisplayName(conn.name, android.telecom.TelecomManager.PRESENTATION_ALLOWED);
        }
        conn.setVideoState(video ? android.telecom.VideoProfile.STATE_BIDIRECTIONAL : android.telecom.VideoProfile.STATE_AUDIO_ONLY);
        CallConnection old = callConnections.put(id, conn);
        if (old != null && old != conn) {
            old.finish(android.telecom.DisconnectCause.OTHER, null);
            callConnections.put(id, conn);
        }
        if (incoming) {
            conn.setRinging();
            // Sem resposta no tempo: a chamada vira perdida (também com o app fechado).
            int timeout = 0;
            try {
                timeout = Integer.parseInt(c.getSharedPreferences(CALLS, Context.MODE_PRIVATE).getString("timeout", "45").trim());
            } catch (Exception ex) {
                timeout = 45;
            }
            if (timeout > 0) {
                final CallConnection ringing = conn;
                new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(new Runnable() {
                    @Override
                    public void run() {
                        if (ringing.getState() == android.telecom.Connection.STATE_RINGING) {
                            ringing.finish(android.telecom.DisconnectCause.MISSED, "missed");
                        }
                    }
                }, timeout * 1000L);
            }
        } else {
            conn.setDialing();
        }
        return conn;
    }

    /** O Telecom recusou a chamada (outra em curso, o limite de chamadas): o app fica sabendo. */
    static void callFailed(Context c, android.telecom.ConnectionRequest request, boolean incoming) {
        android.os.Bundle e = request.getExtras();
        android.os.Bundle nested = e == null ? null : e.getBundle(incoming ? android.telecom.TelecomManager.EXTRA_INCOMING_CALL_EXTRAS : android.telecom.TelecomManager.EXTRA_OUTGOING_CALL_EXTRAS);
        android.os.Bundle mine = nested != null && nested.containsKey("aylis.call.id") ? nested : e == null ? new android.os.Bundle() : e;
        callEvent(c, "error", mine.getString("aylis.call.owner", ""), mine.getString("aylis.call.id", ""), "refused", "");
    }

    /** Uma intenção que abre o app pela chamada: "show" (por cima do bloqueio) ou "answer" (atende e abre). */
    static android.app.PendingIntent callOpenIntent(Context c, String op, String id, int request) {
        android.content.Intent open = new android.content.Intent(c, AylisActivity.class);
        open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP);
        open.setAction("aylis.call." + op + "." + request);
        open.putExtra("aylis.call.op", op);
        open.putExtra("aylis.call.id", id);
        return android.app.PendingIntent.getActivity(c, request, open, android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
    }

    /** Um botão que responde sem abrir o app (recusar, desligar): o receiver CallActions. */
    static android.app.PendingIntent callActionIntent(Context c, String op, String id, int request) {
        android.content.Intent i = new android.content.Intent(c, CallActions.class);
        i.setAction("aylis.call." + op + "." + request);
        i.putExtra("op", op);
        i.putExtra("id", id);
        return android.app.PendingIntent.getBroadcast(c, request, i, android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
    }

    static int callNotificationId(String id) {
        return id.hashCode() & 0x7fffffff;
    }

    /** O app aberto pela chamada: por cima do bloqueio e, pelo botão de atender, a chamada atendida. */
    private boolean callOpened(android.content.Intent intent) {
        if (intent == null || intent.getStringExtra("aylis.call.op") == null) {
            return false;
        }
        String op = intent.getStringExtra("aylis.call.op");
        String id = intent.getStringExtra("aylis.call.id");
        callOverLock = true;
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true);
            setTurnScreenOn(true);
        } else {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON);
        }
        CallConnection conn = id == null ? null : callConnections.get(id);
        if (conn != null) {
            ((android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE)).cancel(CALL_TAG, callNotificationId("ongoing:" + id));
            if ("answer".equals(op)) {
                conn.answered(false);
            }
        }
        intent.removeExtra("aylis.call.op");
        return true;
    }

    /** O Telecom chama o serviço para criar as chamadas da conta do app. */
    public static class CallService extends android.telecom.ConnectionService {
        @Override
        public android.telecom.Connection onCreateIncomingConnection(android.telecom.PhoneAccountHandle account, android.telecom.ConnectionRequest request) {
            return newCallConnection(this, request, true);
        }

        @Override
        public android.telecom.Connection onCreateOutgoingConnection(android.telecom.PhoneAccountHandle account, android.telecom.ConnectionRequest request) {
            return newCallConnection(this, request, false);
        }

        @Override
        public void onCreateIncomingConnectionFailed(android.telecom.PhoneAccountHandle account, android.telecom.ConnectionRequest request) {
            callFailed(this, request, true);
        }

        @Override
        public void onCreateOutgoingConnectionFailed(android.telecom.PhoneAccountHandle account, android.telecom.ConnectionRequest request) {
            callFailed(this, request, false);
        }
    }

    /** Os botões da notificação da chamada que respondem sem abrir o app (recusar, desligar). */
    public static class CallActions extends android.content.BroadcastReceiver {
        @Override
        public void onReceive(Context context, android.content.Intent intent) {
            String id = intent.getStringExtra("id");
            CallConnection conn = id == null ? null : callConnections.get(id);
            if (conn == null) {
                return;
            }
            if ("reject".equals(intent.getStringExtra("op"))) {
                conn.onReject();
            } else {
                conn.onDisconnect();
            }
        }
    }

    /** Uma chamada do app no Telecom: o que o sistema pede (atender, recusar, espera, desligar, a rota) vira evento. */
    static final class CallConnection extends android.telecom.Connection {
        final Context context;
        final String owner;
        final String id;
        final String name;
        final boolean incoming;
        /** As saídas de som que o Android 14+ informa (CallEndpoint). */
        volatile java.util.List<android.telecom.CallEndpoint> endpoints = new java.util.ArrayList<android.telecom.CallEndpoint>();
        volatile String currentRoute = "";
        /** A última rota avisada (o Telecom repete a mesma várias vezes). */
        String lastRoute = "";

        CallConnection(Context context, String owner, String id, String name, boolean incoming) {
            this.context = context;
            this.owner = owner;
            this.id = id;
            this.name = name == null ? "" : name;
            this.incoming = incoming;
        }

        android.app.NotificationManager notifications() {
            return (android.app.NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        }

        void cancelRinging() {
            notifications().cancel(CALL_TAG, callNotificationId(id));
        }

        /** A notificação da chamada recebida: toca, em tela cheia por cima do bloqueio, com atender e recusar. */
        @Override
        public void onShowIncomingCallUi() {
            try {
                android.content.SharedPreferences p = context.getSharedPreferences(CALLS, Context.MODE_PRIVATE);
                android.app.NotificationManager nm = notifications();
                android.app.NotificationChannel ch = new android.app.NotificationChannel(CALL_RING_CHANNEL, p.getString("channel", "Chamadas"), android.app.NotificationManager.IMPORTANCE_HIGH);
                android.media.AudioAttributes attrs = new android.media.AudioAttributes.Builder()
                    .setUsage(android.media.AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
                    .setContentType(android.media.AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
                ch.setSound(android.media.RingtoneManager.getDefaultUri(android.media.RingtoneManager.TYPE_RINGTONE), attrs);
                ch.enableVibration(true);
                ch.setVibrationPattern(new long[] { 0, 1000, 1000 });
                ch.setLockscreenVisibility(android.app.Notification.VISIBILITY_PUBLIC);
                nm.createNotificationChannel(ch);
                int request = (callNotificationId(id) % 100000) * 8;
                android.app.PendingIntent show = callOpenIntent(context, "show", id, request);
                android.app.PendingIntent answer = callOpenIntent(context, "answer", id, request + 1);
                android.app.PendingIntent decline = callActionIntent(context, "reject", id, request + 2);
                int icon = context.getApplicationInfo().icon != 0 ? context.getApplicationInfo().icon : android.R.drawable.sym_call_incoming;
                String caller = !name.isEmpty() ? name : getAddress() != null ? getAddress().getSchemeSpecificPart() : p.getString("label", "");
                android.app.Notification.Builder b = new android.app.Notification.Builder(context, CALL_RING_CHANNEL)
                    .setSmallIcon(icon)
                    .setContentTitle(caller)
                    .setContentText(p.getString("label", ""))
                    .setCategory(android.app.Notification.CATEGORY_CALL)
                    .setOngoing(true)
                    .setAutoCancel(false)
                    .setContentIntent(show)
                    .setFullScreenIntent(show, true)
                    .setVisibility(android.app.Notification.VISIBILITY_PUBLIC);
                if (Build.VERSION.SDK_INT >= 31) {
                    android.app.Person person = new android.app.Person.Builder().setName(caller.isEmpty() ? " " : caller).setImportant(true).build();
                    b.setStyle(android.app.Notification.CallStyle.forIncomingCall(person, decline, answer));
                } else {
                    b.addAction(new android.app.Notification.Action.Builder(
                        android.graphics.drawable.Icon.createWithResource(context, android.R.drawable.ic_menu_close_clear_cancel), p.getString("decline", "Recusar"), decline).build());
                    b.addAction(new android.app.Notification.Action.Builder(
                        android.graphics.drawable.Icon.createWithResource(context, android.R.drawable.sym_action_call), p.getString("answer", "Atender"), answer).build());
                }
                android.app.Notification n = b.build();
                n.flags |= android.app.Notification.FLAG_INSISTENT;
                nm.notify(CALL_TAG, callNotificationId(id), n);
            } catch (Exception e) {
                callEvent(context, "error", owner, id, message(e), "");
            }
        }

        /**
         * Atendida (o botão da notificação, o fone, o carro, o relógio): a chamada fica em curso
         * e o app abre. Pelo sistema, com o app sem tela, tenta abrir a activity e deixa uma
         * notificação da chamada em curso que abre o app.
         */
        void answered(boolean bySystem) {
            if (getState() != STATE_RINGING) {
                return;
            }
            cancelRinging();
            setActive();
            callEvent(context, "answer", owner, id, "", "");
            AylisActivity a = current;
            if (bySystem && (a == null || !a.resumed)) {
                try {
                    android.content.Intent open = new android.content.Intent(context, AylisActivity.class);
                    open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP);
                    open.putExtra("aylis.call.op", "show");
                    open.putExtra("aylis.call.id", id);
                    context.startActivity(open);
                } catch (Exception e) {
                    // O Android pode não deixar abrir de fundo: fica a notificação.
                }
                showOngoing();
            }
        }

        /** A chamada em curso com o app sem tela: tocar abre o app; o botão desliga. */
        void showOngoing() {
            try {
                android.content.SharedPreferences p = context.getSharedPreferences(CALLS, Context.MODE_PRIVATE);
                android.app.NotificationManager nm = notifications();
                nm.createNotificationChannel(new android.app.NotificationChannel(CALL_ONGOING_CHANNEL, p.getString("channel", "Chamadas"), android.app.NotificationManager.IMPORTANCE_DEFAULT));
                int request = (callNotificationId(id) % 100000) * 8;
                int icon = context.getApplicationInfo().icon != 0 ? context.getApplicationInfo().icon : android.R.drawable.sym_action_call;
                android.app.Notification.Builder b = new android.app.Notification.Builder(context, CALL_ONGOING_CHANNEL)
                    .setSmallIcon(icon)
                    .setContentTitle(!name.isEmpty() ? name : p.getString("label", ""))
                    .setContentText(p.getString("ongoing", "Chamada em curso"))
                    .setCategory(android.app.Notification.CATEGORY_CALL)
                    .setOngoing(true)
                    .setUsesChronometer(true)
                    .setContentIntent(callOpenIntent(context, "show", id, request + 3))
                    .addAction(new android.app.Notification.Action.Builder(
                        android.graphics.drawable.Icon.createWithResource(context, android.R.drawable.ic_menu_close_clear_cancel), p.getString("hangup", "Desligar"),
                        callActionIntent(context, "hangup", id, request + 4)).build());
                nm.notify(CALL_TAG, callNotificationId("ongoing:" + id), b.build());
            } catch (Exception e) {
                // Sem a notificação: a chamada segue.
            }
        }

        /** Encerra no Telecom e tira as notificações; com `event`, avisa o app ("rejected", "local"...). */
        void finish(int cause, String event) {
            cancelRinging();
            notifications().cancel(CALL_TAG, callNotificationId("ongoing:" + id));
            setDisconnected(new android.telecom.DisconnectCause(cause));
            destroy();
            callConnections.remove(id, this);
            if (event != null) {
                callEvent(context, "rejected".equals(event) ? "reject" : "end", owner, id, event, "");
            }
            if (callConnections.isEmpty() && callOverLock) {
                callOverLock = false;
                final AylisActivity a = current;
                if (a != null) {
                    a.runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            if (Build.VERSION.SDK_INT >= 27) {
                                a.setShowWhenLocked(false);
                                a.setTurnScreenOn(false);
                            } else {
                                a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON);
                            }
                        }
                    });
                }
            }
        }

        @Override
        public void onAnswer(int videoState) {
            answered(true);
        }

        @Override
        public void onAnswer() {
            answered(true);
        }

        @Override
        public void onReject() {
            finish(android.telecom.DisconnectCause.REJECTED, "rejected");
        }

        @Override
        public void onDisconnect() {
            finish(android.telecom.DisconnectCause.LOCAL, "local");
        }

        @Override
        public void onAbort() {
            finish(android.telecom.DisconnectCause.LOCAL, "local");
        }

        @Override
        public void onHold() {
            setOnHold();
            callEvent(context, "hold", owner, id, "1", "");
        }

        @Override
        public void onUnhold() {
            setActive();
            callEvent(context, "hold", owner, id, "0", "");
        }

        @Override
        public void onPlayDtmfTone(char c) {
            callEvent(context, "dtmf", owner, id, String.valueOf(c), "");
        }

        /** Antes do Android 14: a rota e as disponíveis pelo CallAudioState. */
        @Override
        @SuppressWarnings("deprecation")
        public void onCallAudioStateChanged(android.telecom.CallAudioState state) {
            if (Build.VERSION.SDK_INT >= 34 || state == null) {
                return;
            }
            StringBuilder available = new StringBuilder();
            int[] routes = { android.telecom.CallAudioState.ROUTE_EARPIECE, android.telecom.CallAudioState.ROUTE_SPEAKER,
                android.telecom.CallAudioState.ROUTE_BLUETOOTH, android.telecom.CallAudioState.ROUTE_WIRED_HEADSET };
            for (int r : routes) {
                if ((state.getSupportedRouteMask() & r) != 0) {
                    available.append(available.length() > 0 ? ";" : "").append(routeName(r));
                }
            }
            currentRoute = routeName(state.getRoute());
            routeEvent(available.toString());
        }

        /** Do Android 14 em diante: a saída atual (CallEndpoint). */
        @Override
        public void onCallEndpointChanged(android.telecom.CallEndpoint endpoint) {
            String name = endpoint == null ? null : endpointName(endpoint.getEndpointType());
            if (name != null) {
                currentRoute = name;
                routeEvent(endpointNames());
            }
        }

        /** Do Android 14 em diante: as saídas que há (um fone Bluetooth que conectou). */
        @Override
        public void onAvailableCallEndpointsChanged(java.util.List<android.telecom.CallEndpoint> available) {
            endpoints = available == null ? new java.util.ArrayList<android.telecom.CallEndpoint>() : new java.util.ArrayList<android.telecom.CallEndpoint>(available);
            if (!currentRoute.isEmpty()) {
                routeEvent(endpointNames());
            }
        }

        /** Avisa a rota atual e as disponíveis, só quando mudam. */
        synchronized void routeEvent(String available) {
            String line = currentRoute + "\t" + available;
            if (!line.equals(lastRoute)) {
                lastRoute = line;
                callEvent(context, "route", owner, id, currentRoute, available);
            }
        }

        String endpointNames() {
            StringBuilder out = new StringBuilder();
            for (android.telecom.CallEndpoint e : endpoints) {
                String n = endpointName(e.getEndpointType());
                if (n != null && out.indexOf(n) < 0) {
                    out.append(out.length() > 0 ? ";" : "").append(n);
                }
            }
            return out.toString();
        }

        /** Troca a saída do som: o CallEndpoint do tipo pedido (14+) ou o setAudioRoute (antes). */
        @SuppressWarnings("deprecation")
        String route(String route) {
            if (Build.VERSION.SDK_INT >= 34) {
                for (android.telecom.CallEndpoint e : endpoints) {
                    if (route.equals(endpointName(e.getEndpointType()))) {
                        requestCallEndpointChange(e, context.getMainExecutor(), new android.os.OutcomeReceiver<Void, android.telecom.CallEndpointException>() {
                            @Override
                            public void onResult(Void result) {
                            }

                            @Override
                            public void onError(android.telecom.CallEndpointException error) {
                                callEvent(context, "error", owner, id, "route", "");
                            }
                        });
                        return "";
                    }
                }
                return "no_route";
            }
            setAudioRoute(routeCode(route));
            return "";
        }
    }

    // ----- BackgroundService: o serviço em primeiro plano com a lógica sem tela do app -----
    // O que acontece com o serviço (a recusa ao subir, o fim do tempo do tipo) fica guardado nas
    // preferências, para valer também com a tela fechada, até o aylis ler (backgroundPoll): uma
    // linha por evento, "error motivo" ou "timeout tipo" separados por tab.
    static final String BACKGROUND = "aylis.background";

    /** Liga o serviço (a notificação fixa) ou, rodando, troca o texto e os tipos dele; com keepAlive, pede para sair da otimização de bateria. */
    public void startBackground(String title, String text, String kind, boolean keepAlive) {
        startBackgroundFrom(this, title, text, kind, keepAlive);
        android.os.PowerManager pm = (android.os.PowerManager) getSystemService(Context.POWER_SERVICE);
        if (keepAlive && pm != null && !pm.isIgnoringBatteryOptimizations(getPackageName())) {
            try {
                android.content.Intent ask = new android.content.Intent(android.provider.Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS);
                ask.setData(android.net.Uri.parse("package:" + getPackageName()));
                startActivity(ask);
            } catch (Exception e) {
                // Sem a tela do sistema: fica com a otimização.
            }
        }
    }

    /** Liga o serviço de qualquer contexto: a tela, ou a regra de um push com o app fechado. A recusa do sistema vira um evento. */
    static void startBackgroundFrom(Context c, String title, String text, String kind, boolean keepAlive) {
        // O que já se sabe que não sobe não chega a pedir o serviço: um serviço pedido que para
        // sem o startForeground derruba o app.
        String problem = Background.cannotStart(c, kind);
        if (problem != null) {
            c.getSharedPreferences(BACKGROUND, Context.MODE_PRIVATE).edit().putBoolean("on", false).commit();
            c.stopService(new android.content.Intent(c, Background.class));
            backgroundEvent(c, "error", problem);
            return;
        }
        c.getSharedPreferences(BACKGROUND, Context.MODE_PRIVATE).edit()
            .putString("title", title).putString("text", text).putString("kind", kind)
            .putBoolean("keep", keepAlive).putBoolean("on", true).commit();
        try {
            c.startForegroundService(new android.content.Intent(c, Background.class));
        } catch (Exception e) {
            // Android 12+: o sistema não deixa ligar um serviço em primeiro plano daqui (o app em
            // segundo plano, sem uma exceção como o push de prioridade alta).
            c.getSharedPreferences(BACKGROUND, Context.MODE_PRIVATE).edit().putBoolean("on", false).commit();
            backgroundEvent(c, "error", message(e));
        }
    }

    static void backgroundEvent(Context c, String kind, String detail) {
        synchronized (BACKGROUND) {
            android.content.SharedPreferences p = c.getSharedPreferences(BACKGROUND, Context.MODE_PRIVATE);
            p.edit().putString("pending", p.getString("pending", "") + kind + "\t" + field(detail) + "\n").commit();
        }
    }

    public String backgroundPoll() {
        synchronized (BACKGROUND) {
            android.content.SharedPreferences p = getSharedPreferences(BACKGROUND, MODE_PRIVATE);
            String pending = p.getString("pending", "");
            if (!pending.isEmpty()) {
                p.edit().remove("pending").commit();
            }
            return pending;
        }
    }

    public void stopBackground() {
        getSharedPreferences(BACKGROUND, MODE_PRIVATE).edit().putBoolean("on", false).apply();
        stopService(new android.content.Intent(this, Background.class));
    }

    /**
     * O serviço em primeiro plano: mostra a notificação fixa e roda a lógica sem tela do app
     * (nativeStart, que a geração do aylis exporta do lib.rs). Sobe também sozinho, sem a tela
     * (no boot, quando o sistema o reinicia ou pela regra de um push).
     */
    public static class Background extends android.app.Service {
        static native void nativeStart();

        /** Já avisou o fim do tempo desta subida (o Android 15 pode chamar os dois onTimeout). */
        private boolean timedOut;

        @Override
        public android.os.IBinder onBind(android.content.Intent intent) {
            return null;
        }

        /** Os nomes do Android (foregroundServiceType) e os valores de ServiceInfo.FOREGROUND_SERVICE_TYPE_* (em número: compila com qualquer android.jar). */
        private static final String[] TYPE_NAMES = { "dataSync", "mediaPlayback", "phoneCall", "location", "connectedDevice", "camera", "microphone",
            "health", "remoteMessaging", "shortService", "mediaProcessing", "specialUse" };
        private static final int[] TYPE_FLAGS = { 1, 2, 4, 8, 16, 64, 128, 256, 512, 2048, 8192, 1073741824 };

        /** Os tipos separados por | (phoneCall|microphone|camera); um nome desconhecido não conta. */
        static int types(String kind) {
            int t = 0;
            for (String name : (kind == null ? "" : kind).split("\\|")) {
                for (int i = 0; i < TYPE_NAMES.length; i++) {
                    if (TYPE_NAMES[i].equals(name.trim())) {
                        t |= TYPE_FLAGS[i];
                    }
                }
            }
            return t;
        }

        static String typeNames(int flags) {
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < TYPE_NAMES.length; i++) {
                if ((flags & TYPE_FLAGS[i]) != 0) {
                    sb.append(sb.length() == 0 ? "" : "|").append(TYPE_NAMES[i]);
                }
            }
            return sb.toString();
        }

        /** Os tipos que o manifesto declara para o serviço (0: não deu para saber). */
        static int declared(Context c) {
            try {
                if (android.os.Build.VERSION.SDK_INT >= 29) {
                    return c.getPackageManager().getServiceInfo(new android.content.ComponentName(c, Background.class), 0).getForegroundServiceType();
                }
            } catch (Exception e) {
                // Sem a informação: vale o pedido.
            }
            return 0;
        }

        /** Os tipos pedidos (sem pedido, os do manifesto: o push ligou antes de a tela abrir alguma vez; sem os dois, o dataSync). */
        static int requested(Context c, String kind) {
            int declared = declared(c);
            int type = kind == null || kind.isEmpty() ? declared : types(kind);
            return type != 0 ? type : declared != 0 ? declared : 1;
        }

        private static boolean granted(Context c, String permission) {
            return c.checkSelfPermission(permission) == android.content.pm.PackageManager.PERMISSION_GRANTED;
        }

        /** O que impede de subir com os tipos pedidos (null: nada): um tipo fora do manifesto, ou a permissão do tipo que o usuário não deu (Android 14+). */
        static String cannotStart(Context c, String kind) {
            int declared = declared(c);
            int type = requested(c, kind);
            if (declared != 0 && (type & ~declared) != 0) {
                return "os tipos " + typeNames(type & ~declared) + " não estão no manifesto: ponha no kind do BackgroundService no form (o manifesto leva os tipos de lá)";
            }
            if (android.os.Build.VERSION.SDK_INT >= 34) {
                if ((type & 64) != 0 && !granted(c, "android.permission.CAMERA")) {
                    return "o tipo camera precisa da permissão da câmera já concedida (Permissions)";
                }
                if ((type & 128) != 0 && !granted(c, "android.permission.RECORD_AUDIO")) {
                    return "o tipo microphone precisa da permissão do microfone já concedida (Permissions)";
                }
                if ((type & 8) != 0 && !granted(c, "android.permission.ACCESS_FINE_LOCATION") && !granted(c, "android.permission.ACCESS_COARSE_LOCATION")) {
                    return "o tipo location precisa da permissão de localização já concedida (Permissions)";
                }
            }
            return null;
        }

        /** Os tipos que não pedem permissão em tempo de execução: o serviço sobe com um deles só para poder parar. */
        private static final int[] SAFE_TYPES = { 1073741824, 1, 2, 512, 8192, 2048 };

        /**
         * Não subiu: avisa o app (on_error) e para. Um serviço pedido pelo startForegroundService
         * que para sem o startForeground derruba o app: antes, sobe com um tipo do manifesto que
         * não pede permissão, se houver.
         */
        private void fail(android.content.SharedPreferences p, android.app.Notification n, String why) {
            p.edit().putBoolean("on", false).commit();
            backgroundEvent(this, "error", why);
            int declared = declared(this);
            for (int safe : SAFE_TYPES) {
                if ((declared & safe) == 0) {
                    continue;
                }
                try {
                    startForeground(7201, n, safe);
                    break;
                } catch (Exception e) {
                    // O próximo.
                }
            }
            stopForeground(1);
            stopSelf();
        }

        @Override
        public int onStartCommand(android.content.Intent intent, int flags, int startId) {
            timedOut = false;
            android.content.SharedPreferences p = getSharedPreferences(BACKGROUND, MODE_PRIVATE);
            android.app.NotificationManager nm = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new android.app.NotificationChannel(BACKGROUND, "Segundo plano", android.app.NotificationManager.IMPORTANCE_LOW));
            android.content.Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
            android.app.PendingIntent tap = open == null ? null : android.app.PendingIntent.getActivity(this, 7201, open, android.app.PendingIntent.FLAG_IMMUTABLE);
            int icon = getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.stat_notify_sync;
            android.app.Notification n = new android.app.Notification.Builder(this, BACKGROUND)
                .setContentTitle(p.getString("title", ""))
                .setContentText(p.getString("text", ""))
                .setSmallIcon(icon)
                .setOngoing(true)
                .setContentIntent(tap)
                .build();
            String kind = p.getString("kind", "");
            String problem = cannotStart(this, kind);
            if (problem != null) {
                fail(p, n, problem);
                return START_NOT_STICKY;
            }
            try {
                if (android.os.Build.VERSION.SDK_INT >= 29) {
                    startForeground(7201, n, requested(this, kind));
                } else {
                    startForeground(7201, n);
                }
            } catch (Exception e) {
                // O sistema não deixa subir daqui ou falta uma permissão do tipo: o app fica
                // sabendo (on_error).
                fail(p, n, message(e));
                return START_NOT_STICKY;
            }
            try {
                android.content.pm.ActivityInfo info = getPackageManager().getActivityInfo(
                    new android.content.ComponentName(this, AylisActivity.class), android.content.pm.PackageManager.GET_META_DATA);
                System.loadLibrary(info.metaData.getString("android.app.lib_name"));
                nativeStart();
            } catch (Throwable e) {
                // O app não tem a lógica sem tela (src/background.rs).
            }
            return p.getBoolean("keep", false) ? START_STICKY : START_NOT_STICKY;
        }

        /** Android 14: o fim do tempo do shortService. */
        public void onTimeout(int startId) {
            timeout(2048);
        }

        /** Android 15: o fim do tempo do tipo (dataSync e mediaProcessing, 6 h por dia; shortService). */
        public void onTimeout(int startId, int fgsType) {
            timeout(fgsType);
        }

        /** O sistema pede para parar em segundos: para, não volta no boot, e o app fica sabendo (on_timeout). */
        private void timeout(int type) {
            if (timedOut) {
                return;
            }
            timedOut = true;
            getSharedPreferences(BACKGROUND, MODE_PRIVATE).edit().putBoolean("on", false).commit();
            backgroundEvent(this, "timeout", typeNames(type));
            stopForeground(1);
            stopSelf();
        }
    }

    /** O boot: com keep_alive, o serviço volta sem a tela (no Android 15, o dataSync, a câmera, o microfone e o phoneCall não sobem no boot: on_error). */
    public static class Boot extends android.content.BroadcastReceiver {
        @Override
        public void onReceive(Context context, android.content.Intent intent) {
            android.content.SharedPreferences p = context.getSharedPreferences(BACKGROUND, Context.MODE_PRIVATE);
            if (p.getBoolean("on", false) && p.getBoolean("keep", false)) {
                try {
                    context.startForegroundService(new android.content.Intent(context, Background.class));
                } catch (Exception e) {
                    p.edit().putBoolean("on", false).commit();
                    backgroundEvent(context, "error", message(e));
                }
            }
        }
    }

    // ----- Sensores: 0 localização, 1 bateria, 2 rede, 3 movimento, 4 bússola, 5 proximidade, 6 luz -----
    private final double[][] readings = new double[7][];
    private final android.hardware.SensorEventListener[] listeners = new android.hardware.SensorEventListener[7];
    private android.location.LocationListener locationListener;

    private int sensorType(int kind) {
        switch (kind) {
            case 3: return android.hardware.Sensor.TYPE_ACCELEROMETER;
            case 4: return android.hardware.Sensor.TYPE_ROTATION_VECTOR;
            case 5: return android.hardware.Sensor.TYPE_PROXIMITY;
            case 6: return android.hardware.Sensor.TYPE_LIGHT;
            default: return -1;
        }
    }

    public boolean sensorAvailable(int kind) {
        if (kind == 0) {
            return getSystemService(Context.LOCATION_SERVICE) != null;
        }
        if (kind == 1 || kind == 2) {
            return true;
        }
        android.hardware.SensorManager sm = (android.hardware.SensorManager) getSystemService(Context.SENSOR_SERVICE);
        return sm != null && sm.getDefaultSensor(sensorType(kind)) != null;
    }

    /** Liga ou desliga a medição (a localização pede a permissão na primeira vez). */
    public void sensorActive(final int kind, final boolean on) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (kind == 0) {
                    locationActive(on);
                    return;
                }
                final android.hardware.SensorManager sm = (android.hardware.SensorManager) getSystemService(Context.SENSOR_SERVICE);
                if (sm == null || kind < 3) {
                    return;
                }
                if (listeners[kind] != null) {
                    sm.unregisterListener(listeners[kind]);
                    listeners[kind] = null;
                }
                if (!on) {
                    return;
                }
                final android.hardware.Sensor sensor = sm.getDefaultSensor(sensorType(kind));
                if (sensor == null) {
                    return;
                }
                listeners[kind] = new android.hardware.SensorEventListener() {
                    @Override
                    public void onSensorChanged(android.hardware.SensorEvent e) {
                        if (kind == 4) {
                            float[] m = new float[9];
                            float[] o = new float[3];
                            android.hardware.SensorManager.getRotationMatrixFromVector(m, e.values);
                            android.hardware.SensorManager.getOrientation(m, o);
                            readings[kind] = new double[] { (Math.toDegrees(o[0]) + 360.0) % 360.0 };
                        } else if (kind == 5) {
                            readings[kind] = new double[] { e.values[0], e.values[0] < sensor.getMaximumRange() ? 1 : 0 };
                        } else if (kind == 3) {
                            readings[kind] = new double[] { e.values[0], e.values[1], e.values[2] };
                        } else {
                            readings[kind] = new double[] { e.values[0] };
                        }
                    }

                    @Override
                    public void onAccuracyChanged(android.hardware.Sensor s, int accuracy) {
                    }
                };
                sm.registerListener(listeners[kind], sensor, android.hardware.SensorManager.SENSOR_DELAY_UI);
            }
        });
    }

    private void locationActive(boolean on) {
        android.location.LocationManager lm = (android.location.LocationManager) getSystemService(Context.LOCATION_SERVICE);
        if (lm == null) {
            return;
        }
        if (locationListener != null) {
            lm.removeUpdates(locationListener);
            locationListener = null;
        }
        if (!on) {
            return;
        }
        if (!hasPermission("android.permission.ACCESS_FINE_LOCATION") && !hasPermission("android.permission.ACCESS_COARSE_LOCATION")) {
            // Pede e tenta de novo quando o aylis chamar outra vez (o componente religa).
            ensurePermission("android.permission.ACCESS_FINE_LOCATION");
            return;
        }
        locationListener = new android.location.LocationListener() {
            @Override
            public void onLocationChanged(android.location.Location l) {
                readings[0] = new double[] { l.getLatitude(), l.getLongitude(), l.getAccuracy(), l.getAltitude(), l.getSpeed() };
            }

            @Override
            public void onProviderEnabled(String provider) {
            }

            @Override
            public void onProviderDisabled(String provider) {
            }

            @Override
            public void onStatusChanged(String provider, int status, Bundle extras) {
            }
        };
        try {
            for (String provider : lm.getProviders(true)) {
                android.location.Location last = lm.getLastKnownLocation(provider);
                if (last != null && readings[0] == null) {
                    locationListener.onLocationChanged(last);
                }
                lm.requestLocationUpdates(provider, 1000, 0, locationListener, getMainLooper());
            }
        } catch (SecurityException e) {
            // Sem a permissão: fica sem posição.
        }
    }

    /** A última medida (bateria e rede: agora); null = ainda não mediu. */
    public double[] sensorRead(int kind) {
        if (kind == 0 && readings[0] == null && locationListener == null
            && (hasPermission("android.permission.ACCESS_FINE_LOCATION") || hasPermission("android.permission.ACCESS_COARSE_LOCATION"))) {
            // A permissão chegou depois de ligar: liga de novo.
            sensorActive(0, true);
        }
        if (kind == 1) {
            android.content.Intent b = registerReceiver(null, new android.content.IntentFilter(android.content.Intent.ACTION_BATTERY_CHANGED));
            if (b == null) {
                return null;
            }
            int level = b.getIntExtra(android.os.BatteryManager.EXTRA_LEVEL, -1);
            int scale = b.getIntExtra(android.os.BatteryManager.EXTRA_SCALE, 100);
            int status = b.getIntExtra(android.os.BatteryManager.EXTRA_STATUS, -1);
            boolean charging = status == android.os.BatteryManager.BATTERY_STATUS_CHARGING || status == android.os.BatteryManager.BATTERY_STATUS_FULL;
            return new double[] { level < 0 ? 0 : (double) level / scale, charging ? 1 : 0 };
        }
        if (kind == 2) {
            android.net.ConnectivityManager cm = (android.net.ConnectivityManager) getSystemService(Context.CONNECTIVITY_SERVICE);
            android.net.NetworkCapabilities caps = cm == null ? null : cm.getNetworkCapabilities(cm.getActiveNetwork());
            if (caps == null || !caps.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET)) {
                return new double[] { 0, 0 };
            }
            int type = caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) ? 1
                : caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_CELLULAR) ? 2
                : caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_ETHERNET) ? 3 : 4;
            return new double[] { 1, type };
        }
        return kind >= 0 && kind < readings.length ? readings[kind] : null;
    }

    public boolean vibrate(int ms) {
        android.os.Vibrator v = (android.os.Vibrator) getSystemService(Context.VIBRATOR_SERVICE);
        if (v == null || !v.hasVibrator()) {
            return false;
        }
        v.vibrate(android.os.VibrationEffect.createOneShot(ms, android.os.VibrationEffect.DEFAULT_AMPLITUDE));
        return true;
    }

    /** Os controles de jogo conectados, um por linha: "id\tnome" (o Gamepad do aylis). */
    public String gamepads() {
        StringBuilder out = new StringBuilder();
        for (int id : android.view.InputDevice.getDeviceIds()) {
            android.view.InputDevice d = android.view.InputDevice.getDevice(id);
            if (d == null || d.isVirtual()) {
                continue;
            }
            int s = d.getSources();
            boolean pad = (s & android.view.InputDevice.SOURCE_GAMEPAD) == android.view.InputDevice.SOURCE_GAMEPAD
                    || (s & android.view.InputDevice.SOURCE_JOYSTICK) == android.view.InputDevice.SOURCE_JOYSTICK;
            if (pad) {
                out.append(id).append('\t').append(d.getName().replace('\n', ' ').replace('\t', ' ')).append('\n');
            }
        }
        return out.toString();
    }

    /** Vibra o controle de jogo (amplitude de 1 a 255). */
    public boolean gamepadRumble(int id, int amplitude, int ms) {
        android.view.InputDevice d = android.view.InputDevice.getDevice(id);
        if (d == null) {
            return false;
        }
        android.os.Vibrator v = d.getVibrator();
        if (v == null || !v.hasVibrator()) {
            return false;
        }
        v.vibrate(android.os.VibrationEffect.createOneShot(Math.max(1, ms), Math.max(1, Math.min(255, amplitude))));
        return true;
    }

    /** Pede a ação a outro app; a resposta volta em nativeLinkResult. */
    public void request(final long request, final String action, final String data) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.content.Intent intent = new android.content.Intent(action);
                if (data != null && !data.isEmpty()) {
                    intent.setData(android.net.Uri.parse(data));
                }
                linkRequest = request;
                try {
                    startActivityForResult(intent, LINK_REQUEST);
                } catch (Exception e) {
                    nativeLinkResult(request, 0, "nenhum app faz " + action);
                }
            }
        });
    }

    /**
     * Os arquivos que o app compartilha (cache/shared), lidos por outro app pelo content://
     * (o FileProvider é do androidx, que o aylis não usa), e a imagem copiada. Declarado no
     * manifesto de todo app: qualquer código pode copiar uma imagem.
     */
    public static class Files extends android.content.ContentProvider {
        static String mime(String name) {
            int dot = name == null ? -1 : name.lastIndexOf('.');
            String type = dot < 0 ? null : android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substring(dot + 1).toLowerCase());
            return type == null ? "application/octet-stream" : type;
        }

        private java.io.File file(android.net.Uri uri) {
            return new java.io.File(new java.io.File(getContext().getCacheDir(), "shared"), new java.io.File(uri.getLastPathSegment()).getName());
        }

        @Override
        public boolean onCreate() {
            return true;
        }

        @Override
        public android.os.ParcelFileDescriptor openFile(android.net.Uri uri, String mode) throws java.io.FileNotFoundException {
            return android.os.ParcelFileDescriptor.open(file(uri), android.os.ParcelFileDescriptor.MODE_READ_ONLY);
        }

        @Override
        public android.database.Cursor query(android.net.Uri uri, String[] projection, String selection, String[] args, String sort) {
            java.io.File f = file(uri);
            android.database.MatrixCursor c = new android.database.MatrixCursor(new String[] { android.provider.OpenableColumns.DISPLAY_NAME, android.provider.OpenableColumns.SIZE });
            c.addRow(new Object[] { f.getName(), f.length() });
            return c;
        }

        @Override
        public String getType(android.net.Uri uri) {
            return mime(uri.getLastPathSegment());
        }

        @Override
        public android.net.Uri insert(android.net.Uri uri, android.content.ContentValues values) {
            return null;
        }

        @Override
        public int delete(android.net.Uri uri, String selection, String[] args) {
            return 0;
        }

        @Override
        public int update(android.net.Uri uri, android.content.ContentValues values, String selection, String[] args) {
            return 0;
        }
    }

    @Override
    protected void onDestroy() {
        mediaRelease();
        audioFocusRelease();
        for (ClipFrame f : webframes.values()) {
            getWindowManager().removeViewImmediate(f);
        }
        for (WebView w : webviews.values()) {
            w.destroy();
        }
        webviews.clear();
        webframes.clear();
        super.onDestroy();
    }

    // ----- WebView (o componente WebView do aylis) -----
    // A superfície da janela é do código nativo (as views da Activity não aparecem): cada
    // WebView fica numa janela-filha (painel) sobre a da Activity, com superfície e toques
    // próprios. Todos chamados pelo aylis de qualquer thread; o trabalho vai para a thread
    // da tela. Posições em pixels da janela.

    private WindowManager.LayoutParams panel(int x, int y, int width, int height, boolean touchable) {
        int flags = WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN;
        if (!touchable) {
            flags |= WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE;
        }
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(
                Math.max(1, width), Math.max(1, height), x, y,
                WindowManager.LayoutParams.TYPE_APPLICATION_PANEL,
                flags,
                PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.LEFT;
        p.token = getWindow().getDecorView().getWindowToken();
        p.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
        return p;
    }

    public void webCreate(final long id, final boolean scripts) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (webviews.containsKey(id)) {
                    return;
                }
                WebView w = new WebView(AylisActivity.this);
                WebSettings s = w.getSettings();
                // O `scripts` do WebView: desligado, a página de outra pessoa sem JavaScript.
                s.setJavaScriptEnabled(scripts);
                s.setDomStorageEnabled(true);
                w.setWebViewClient(new WebViewClient() {
                    @Override
                    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                        nativeWebEvent(id, 1, request.getUrl().toString());
                        return false;
                    }

                    @Override
                    public void onPageFinished(WebView view, String url) {
                        nativeWebEvent(id, 0, url);
                    }
                });
                // window.ipc.postMessage("..."), como no desktop.
                w.addJavascriptInterface(new Object() {
                    @JavascriptInterface
                    public void postMessage(String text) {
                        nativeWebEvent(id, 2, text);
                    }
                }, "ipc");
                ClipFrame f = new ClipFrame(AylisActivity.this);
                f.addView(w, new android.widget.FrameLayout.LayoutParams(1, 1));
                f.setVisibility(View.GONE);
                getWindowManager().addView(f, panel(0, 0, 1, 1, true));
                webviews.put(id, w);
                webframes.put(id, f);
            }
        });
    }

    public void webLoad(final long id, final String url, final String html) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView w = webviews.get(id);
                if (w == null) {
                    return;
                }
                if (url.length() > 0) {
                    w.loadUrl(url);
                } else {
                    w.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null);
                }
            }
        });
    }

    /**
     * Posição e tamanho da vista, e as partes que aparecem (parts: x, y, largura, altura em
     * sequência, em pixels da janela; null: inteira; vazio: nada aparece). As partes vêm do
     * recorte dos pais (a caixa rolada) menos os popups do Aylis abertos por cima, que são
     * pintados na superfície da Activity, debaixo do painel. O painel encolhe ao retângulo
     * que contém as partes (o que passa dele não pinta nem recebe toques), e a vista fica no
     * lugar dela dentro dele. Com buracos (um popup no meio), o painel recorta a pintura
     * nas partes. Com um popup aberto (touchable desligado), deixa de receber toques: eles vão
     * ao Aylis, para o popup (o Android não recorta a entrada de uma janela por região). Com um
     * controle fixo por cima, o toque continua na página, também em cima dele.
     */
    public void webBounds(final long id, final int x, final int y, final int width, final int height, final boolean visible, final int[] parts, final boolean touchable) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView w = webviews.get(id);
                ClipFrame f = webframes.get(id);
                if (w == null || f == null) {
                    return;
                }
                int bx = x, by = y, bw = width, bh = height;
                boolean shown = visible;
                android.graphics.Path clip = null;
                if (parts != null) {
                    int n = parts.length / 4;
                    if (n == 0) {
                        shown = false;
                    } else {
                        int x0 = Integer.MAX_VALUE, y0 = Integer.MAX_VALUE, x1 = Integer.MIN_VALUE, y1 = Integer.MIN_VALUE;
                        long area = 0;
                        for (int i = 0; i < n; i++) {
                            int px = parts[i * 4], py = parts[i * 4 + 1], pw = parts[i * 4 + 2], ph = parts[i * 4 + 3];
                            x0 = Math.min(x0, px);
                            y0 = Math.min(y0, py);
                            x1 = Math.max(x1, px + pw);
                            y1 = Math.max(y1, py + ph);
                            area += (long) pw * ph;
                        }
                        bx = x0;
                        by = y0;
                        bw = x1 - x0;
                        bh = y1 - y0;
                        // As partes não se sobrepõem: somam menos que o retângulo só com buraco.
                        if (area < (long) bw * bh) {
                            clip = new android.graphics.Path();
                            for (int i = 0; i < n; i++) {
                                int px = parts[i * 4] - bx, py = parts[i * 4 + 1] - by;
                                clip.addRect(px, py, px + parts[i * 4 + 2], py + parts[i * 4 + 3], android.graphics.Path.Direction.CW);
                            }
                        }
                    }
                }
                android.widget.FrameLayout.LayoutParams lp = new android.widget.FrameLayout.LayoutParams(Math.max(1, width), Math.max(1, height));
                lp.leftMargin = x - bx;
                lp.topMargin = y - by;
                w.setLayoutParams(lp);
                f.setClip(clip, w);
                getWindowManager().updateViewLayout(f, panel(bx, by, bw, bh, touchable));
                f.setVisibility(shown ? View.VISIBLE : View.GONE);
            }
        });
    }

    /**
     * O painel de um WebView: recorta a pintura dos filhos num caminho (as partes da vista que
     * aparecem). Com recorte, a vista pinta numa camada (LAYER_TYPE_HARDWARE), para o recorte
     * que não é retângulo valer também para o que o WebView desenha por conta própria.
     */
    static class ClipFrame extends android.widget.FrameLayout {
        private android.graphics.Path clip;

        ClipFrame(Context context) {
            super(context);
        }

        void setClip(android.graphics.Path path, View child) {
            if (clip == null && path == null) {
                return;
            }
            clip = path;
            child.setLayerType(path == null ? View.LAYER_TYPE_NONE : View.LAYER_TYPE_HARDWARE, null);
            invalidate();
        }

        @Override
        protected void dispatchDraw(android.graphics.Canvas canvas) {
            if (clip == null) {
                super.dispatchDraw(canvas);
                return;
            }
            int saved = canvas.save();
            canvas.clipPath(clip);
            super.dispatchDraw(canvas);
            canvas.restoreToCount(saved);
        }
    }

    /** cmd: 0 = rodar JavaScript (text), 1 = voltar, 2 = avançar, 3 = recarregar, 4 = fechar. */
    public void webCommand(final long id, final int cmd, final String text) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                WebView w = webviews.get(id);
                if (w == null) {
                    return;
                }
                switch (cmd) {
                    case 0:
                        w.evaluateJavascript(text, null);
                        break;
                    case 1:
                        if (w.canGoBack()) w.goBack();
                        break;
                    case 2:
                        if (w.canGoForward()) w.goForward();
                        break;
                    case 3:
                        w.reload();
                        break;
                    default:
                        ClipFrame f = webframes.remove(id);
                        if (f != null) {
                            getWindowManager().removeViewImmediate(f);
                        }
                        w.destroy();
                        webviews.remove(id);
                }
            }
        });
    }

    /**
     * A activity em uso, para o código nativo que só tem o contexto do aplicativo (câmera,
     * microfone: o aylis-media pede as permissões por ela).
     */
    public static volatile AylisActivity current;

    /** A permissão (android.permission.CAMERA...) já foi concedida? */
    public boolean hasPermission(String name) {
        return checkSelfPermission(name) == android.content.pm.PackageManager.PERMISSION_GRANTED;
    }

    /** Pedidos de permissão na fila: o Android descarta um pedido feito com outro aberto. */
    private final java.util.ArrayDeque<String> permissionQueue = new java.util.ArrayDeque<String>();
    private String askingPermission;
    private final java.util.HashSet<String> answeredPermissions = new java.util.HashSet<String>();

    /**
     * Concedida: true. Senão põe o pedido na fila (a janela do sistema, um de cada vez) e
     * devolve false; o aylis consulta permissionState até a resposta.
     */
    public boolean ensurePermission(final String name) {
        if (hasPermission(name)) {
            return true;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (!name.equals(askingPermission) && !permissionQueue.contains(name)) {
                    answeredPermissions.remove(name);
                    permissionQueue.add(name);
                }
                askNextPermission();
            }
        });
        return false;
    }

    /** 1: concedida; 0: esperando o usuário; -1: negada. */
    public int permissionState(String name) {
        if (hasPermission(name)) {
            return 1;
        }
        synchronized (answeredPermissions) {
            return answeredPermissions.contains(name) ? -1 : 0;
        }
    }

    private void askNextPermission() {
        if (askingPermission != null || permissionQueue.isEmpty()) {
            return;
        }
        askingPermission = permissionQueue.poll();
        requestPermissions(new String[] { askingPermission }, 1);
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        synchronized (answeredPermissions) {
            if (askingPermission != null) {
                answeredPermissions.add(askingPermission);
            }
        }
        askingPermission = null;
        // Notificações que esperavam a permissão (Android 13+).
        if (hasPermission("android.permission.POST_NOTIFICATIONS") || Build.VERSION.SDK_INT < 33) {
            for (Runnable r : waitingNotifications) {
                r.run();
            }
        }
        if (permissionState("android.permission.POST_NOTIFICATIONS") != 0) {
            waitingNotifications.clear();
        }
        askNextPermission();
    }

    // ----- arquivos (OpenDialog, SaveDialog, FileInput) -----
    // O seletor de documentos do sistema. Ao abrir, cada documento escolhido é copiado para
    // o cache do app (o aylis lê como arquivo comum); ao salvar, volta o URI content:// e o
    // aylis grava nele por writeUri.

    private static final int PICK_OPEN = 7101;
    private static final int PICK_SAVE = 7102;
    private long pickRequest;

    /**
     * O seletor de fotos do sistema existe (o MediaStore.ACTION_PICK_IMAGES): no Android 13+ e,
     * pela atualização do sistema, no 11 e no 12 com a extensão 2 do SDK.
     */
    static boolean hasPhotoPicker() {
        if (Build.VERSION.SDK_INT >= 33) {
            return true;
        }
        return Build.VERSION.SDK_INT >= 30 && android.os.ext.SdkExtensions.getExtensionVersion(Build.VERSION_CODES.R) >= 2;
    }

    /**
     * Abre o seletor de fotos (a galeria, sem a permissão de ler os arquivos) com photos = o tipo
     * (image/png, image/*, video/*, ou * / * para imagens e vídeos). false: não há o seletor.
     */
    private boolean pickPhotos(long request, boolean multiple, String photos) {
        if (photos == null || photos.isEmpty() || !hasPhotoPicker()) {
            return false;
        }
        android.content.Intent intent = new android.content.Intent("android.provider.action.PICK_IMAGES");
        if (!"*/*".equals(photos)) {
            intent.setType(photos);
        }
        if (multiple) {
            int max = android.provider.MediaStore.getPickImagesMaxLimit();
            if (max > 1) {
                intent.putExtra("android.provider.extra.PICK_IMAGES_MAX", max);
            }
        }
        pickRequest = request;
        try {
            startActivityForResult(intent, PICK_OPEN);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /**
     * Abre o seletor. mimeTypes vazio = qualquer arquivo; photos (não vazio quando o filtro é só
     * de imagens e vídeos) = o tipo para o seletor de fotos, que vale onde houver; sem ele, o de
     * documentos. Os escolhidos voltam pelo mesmo onActivityResult.
     */
    public void openDocument(final long request, final boolean multiple, final String[] mimeTypes, final String photos) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (pickPhotos(request, multiple, photos)) {
                    return;
                }
                android.content.Intent intent = new android.content.Intent(android.content.Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(android.content.Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                if (mimeTypes != null && mimeTypes.length > 0) {
                    intent.putExtra(android.content.Intent.EXTRA_MIME_TYPES, mimeTypes);
                }
                intent.putExtra(android.content.Intent.EXTRA_ALLOW_MULTIPLE, multiple);
                pickRequest = request;
                try {
                    startActivityForResult(intent, PICK_OPEN);
                } catch (Exception e) {
                    nativeFilesPicked(request, "");
                }
            }
        });
    }

    /** Pergunta onde salvar (o nome sugerido): volta o URI do documento criado. */
    public void createDocument(final long request, final String name, final String mimeType) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.content.Intent intent = new android.content.Intent(android.content.Intent.ACTION_CREATE_DOCUMENT);
                intent.addCategory(android.content.Intent.CATEGORY_OPENABLE);
                intent.setType(mimeType == null || mimeType.isEmpty() ? "application/octet-stream" : mimeType);
                intent.putExtra(android.content.Intent.EXTRA_TITLE, name);
                pickRequest = request;
                try {
                    startActivityForResult(intent, PICK_SAVE);
                } catch (Exception e) {
                    nativeFilesPicked(request, "");
                }
            }
        });
    }

    /** Quem espera a volta de uma tela aberta por startForResult. */
    public interface ResultListener {
        void onResult(int result, android.content.Intent data);
    }

    private static final int LISTENER_REQUEST = 7400;
    private final android.util.SparseArray<ResultListener> resultListeners = new android.util.SparseArray<ResultListener>();
    private int nextListener;

    /** Abre a tela de `sender` e avisa o `listener` na volta (com RESULT_CANCELED se ela não abrir). */
    public void startForResult(final android.content.IntentSender sender, final ResultListener listener) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                int code = LISTENER_REQUEST + nextListener++ % 100;
                resultListeners.put(code, listener);
                try {
                    startIntentSenderForResult(sender, code, null, 0, 0, 0);
                } catch (android.content.IntentSender.SendIntentException e) {
                    resultListeners.remove(code);
                    listener.onResult(RESULT_CANCELED, null);
                }
            }
        });
    }

    @Override
    protected void onActivityResult(int code, int result, android.content.Intent data) {
        super.onActivityResult(code, result, data);
        ResultListener listener = resultListeners.get(code);
        if (listener != null) {
            resultListeners.remove(code);
            listener.onResult(result, data);
            return;
        }
        if (code == LOOPBACK_REQUEST) {
            if (result != RESULT_OK || data == null) {
                loopbackState = 3;
                return;
            }
            projectionResult = result;
            projectionData = data;
            startForegroundService(new android.content.Intent(this, Projection.class));
            return;
        }
        if (code == LINK_REQUEST) {
            String text = data == null ? "" : data.getDataString() != null ? data.getDataString() : data.getExtras() != null ? data.getExtras().toString() : "";
            nativeLinkResult(linkRequest, result == RESULT_OK ? 1 : 0, text);
            return;
        }
        if (code != PICK_OPEN && code != PICK_SAVE) {
            return;
        }
        final long request = pickRequest;
        if (result != RESULT_OK || data == null) {
            nativeFilesPicked(request, "");
            return;
        }
        final java.util.ArrayList<android.net.Uri> uris = new java.util.ArrayList<android.net.Uri>();
        if (data.getClipData() != null) {
            for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                uris.add(data.getClipData().getItemAt(i).getUri());
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        if (code == PICK_SAVE) {
            nativeFilesPicked(request, uris.isEmpty() ? "" : uris.get(0).toString());
            return;
        }
        // Copiar pode demorar (arquivos grandes, na nuvem): fora da thread da tela.
        new Thread(new Runnable() {
            @Override
            public void run() {
                StringBuilder paths = new StringBuilder();
                java.io.File dir = new java.io.File(getCacheDir(), "picked/" + System.currentTimeMillis());
                dir.mkdirs();
                for (android.net.Uri uri : uris) {
                    String name = displayName(uri);
                    java.io.File out = new java.io.File(dir, name);
                    try (java.io.InputStream in = getContentResolver().openInputStream(uri);
                         java.io.OutputStream os = new java.io.FileOutputStream(out)) {
                        byte[] buf = new byte[1 << 16];
                        int n;
                        while ((n = in.read(buf)) > 0) {
                            os.write(buf, 0, n);
                        }
                        if (paths.length() > 0) {
                            paths.append('\n');
                        }
                        paths.append(out.getAbsolutePath());
                    } catch (Exception e) {
                        // O que não deu para copiar fica de fora.
                    }
                }
                nativeFilesPicked(request, paths.toString());
            }
        }).start();
    }

    /** O nome do documento (o que o usuário vê no seletor). */
    private String displayName(android.net.Uri uri) {
        String name = null;
        try (android.database.Cursor c = getContentResolver().query(uri, new String[] { android.provider.OpenableColumns.DISPLAY_NAME }, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                name = c.getString(0);
            }
        } catch (Exception e) {
            // sem nome: usa o fim do URI
        }
        if (name == null || name.isEmpty()) {
            name = uri.getLastPathSegment();
        }
        return name == null ? "arquivo" : name.replace('/', '_');
    }

    /** Grava num documento content:// (o que o SaveDialog devolveu). */
    public boolean writeUri(String uri, byte[] data) {
        try (java.io.OutputStream os = getContentResolver().openOutputStream(android.net.Uri.parse(uri), "wt")) {
            os.write(data);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Lê um documento content://. */
    public byte[] readUri(String uri) {
        try (java.io.InputStream in = getContentResolver().openInputStream(android.net.Uri.parse(uri));
             java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream()) {
            byte[] buf = new byte[1 << 16];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            return out.toByteArray();
        } catch (Exception e) {
            return null;
        }
    }

    // ----- biometria (o componente Biometrics) -----

    /**
     * 0 nenhuma; 1 digital; 2 rosto; 3 íris; 4 tem, sem saber qual. Pelo BiometricManager
     * (Android 10+) ou, antes, pelos recursos do aparelho.
     */
    public int biometricKind() {
        if (Build.VERSION.SDK_INT < 28) {
            return 0;
        }
        if (Build.VERSION.SDK_INT >= 29) {
            android.hardware.biometrics.BiometricManager m = getSystemService(android.hardware.biometrics.BiometricManager.class);
            int ok = Build.VERSION.SDK_INT >= 30
                ? m.canAuthenticate(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK)
                : m.canAuthenticate();
            if (ok != android.hardware.biometrics.BiometricManager.BIOMETRIC_SUCCESS) {
                return 0;
            }
        }
        android.content.pm.PackageManager pm = getPackageManager();
        int kinds = 0;
        int kind = 4;
        if (pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FINGERPRINT)) { kinds++; kind = 1; }
        if (Build.VERSION.SDK_INT >= 29 && pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_FACE)) { kinds++; kind = 2; }
        if (Build.VERSION.SDK_INT >= 29 && pm.hasSystemFeature(android.content.pm.PackageManager.FEATURE_IRIS)) { kinds++; kind = 3; }
        return kinds == 1 ? kind : 4;
    }

    /** Mostra a verificação do sistema; a resposta volta por nativeBiometricResult. */
    public void authenticate(final long request, final String title, final boolean allowDeviceCredential) {
        if (Build.VERSION.SDK_INT < 28) {
            nativeBiometricResult(request, 2, "biometria exige Android 9 ou mais novo");
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.hardware.biometrics.BiometricPrompt.Builder b = new android.hardware.biometrics.BiometricPrompt.Builder(AylisActivity.this).setTitle(title);
                final android.os.CancellationSignal cancel = new android.os.CancellationSignal();
                if (allowDeviceCredential && Build.VERSION.SDK_INT >= 30) {
                    b.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_WEAK
                        | android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL);
                } else if (allowDeviceCredential && Build.VERSION.SDK_INT >= 29) {
                    b.setDeviceCredentialAllowed(true);
                } else {
                    b.setNegativeButton(getString(android.R.string.cancel), getMainExecutor(), new android.content.DialogInterface.OnClickListener() {
                        @Override
                        public void onClick(android.content.DialogInterface d, int which) {
                            nativeBiometricResult(request, 1, "");
                        }
                    });
                }
                try {
                    b.build().authenticate(cancel, getMainExecutor(), new android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() {
                        @Override
                        public void onAuthenticationSucceeded(android.hardware.biometrics.BiometricPrompt.AuthenticationResult r) {
                            nativeBiometricResult(request, 0, "");
                        }

                        @Override
                        public void onAuthenticationError(int code, CharSequence message) {
                            boolean cancelled = code == android.hardware.biometrics.BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED
                                || code == android.hardware.biometrics.BiometricPrompt.BIOMETRIC_ERROR_CANCELED;
                            nativeBiometricResult(request, cancelled ? 1 : 2, message == null ? "" : message.toString());
                        }
                    });
                } catch (Exception e) {
                    nativeBiometricResult(request, 2, String.valueOf(e.getMessage()));
                }
            }
        });
    }

    // ----- PushNotifications: o FCM pelo Google Play Services, sem o SDK do Firebase -----
    // O registro faz o que o SDK faz: a instalação no Firebase Installations (HTTP) e o
    // pedido do token ao Play Services (o mesmo canal Messenger do SDK). As mensagens chegam
    // pelo broadcast c2dm.intent.RECEIVE (o receiver Push). Os eventos vão para uma fila que
    // o aylis lê (pushPoll), um por linha: "token t", "message id título texto dados",
    // "opened ..." e "error mensagem" (campos com tab).
    static final String PUSH = "aylis.push";
    static final java.util.concurrent.ConcurrentLinkedQueue<String> pushEvents = new java.util.concurrent.ConcurrentLinkedQueue<String>();
    private static final String GMS = "com.google.android.gms";
    private static final String FIS = "https://firebaseinstallations.googleapis.com/v1/projects/";
    private static final java.util.concurrent.atomic.AtomicInteger pushRequest = new java.util.concurrent.atomic.AtomicInteger(1);

    public boolean pushAvailable() {
        try {
            getPackageManager().getPackageInfo(GMS, 0);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    public String pushPoll() {
        StringBuilder sb = new StringBuilder();
        String e;
        while ((e = pushEvents.poll()) != null) {
            sb.append(e).append('\n');
        }
        // O token que o Play Services trocou sem a tela (talvez noutro processo, antes de o app
        // abrir): fica gravado até a tela ler.
        android.content.SharedPreferences p = getSharedPreferences(PUSH, MODE_PRIVATE);
        if (p.getBoolean("token_changed", false)) {
            p.edit().putBoolean("token_changed", false).commit();
            sb.append("token\t").append(field(p.getString("token", ""))).append('\n');
        }
        return sb.toString();
    }

    /** O token novo, que chegou sem o app pedir: gravado, e a tela fica sabendo (on_token) quando ler. */
    static void pushTokenChanged(Context c, String token) {
        android.content.SharedPreferences p = c.getSharedPreferences(PUSH, Context.MODE_PRIVATE);
        if (token == null || token.isEmpty() || token.equals(p.getString("token", ""))) {
            return;
        }
        p.edit().putString("token", token).putBoolean("token_changed", true).commit();
    }

    /** Pede o token de novo com a configuração do último register (o Play Services avisou que o anterior deixou de valer). */
    static void pushRefresh(Context c) {
        android.content.SharedPreferences p = c.getSharedPreferences(PUSH, Context.MODE_PRIVATE);
        String sender = p.getString("sender", ""), project = p.getString("project", ""), appId = p.getString("config", ""), apiKey = p.getString("api_key", "");
        if (sender.isEmpty() || project.isEmpty() || appId.isEmpty() || apiKey.isEmpty()) {
            return;
        }
        try {
            String[] installation = fisInstallation(c, project, appId, apiKey);
            pushTokenChanged(c, gmsRpc(c, gmsRequest(c, sender, appId, installation[0], installation[1])).getString("registration_id"));
        } catch (Exception e) {
            // Sem rede: o register da próxima abertura pede de novo.
        }
    }

    /** O toque na notificação push (a linha da mensagem vai no extra "aylis.push"). */
    private boolean pushOpened(android.content.Intent intent) {
        String line = intent == null ? null : intent.getStringExtra(PUSH);
        if (line == null) {
            return false;
        }
        intent.removeExtra(PUSH);
        pushEvents.add("opened\t" + line);
        return true;
    }

    public void pushRegister(final String sender, final String project, final String appId, final String apiKey, final boolean foreground) {
        getSharedPreferences(PUSH, MODE_PRIVATE).edit().putBoolean("foreground", foreground).apply();
        if (sender.isEmpty() || project.isEmpty() || appId.isEmpty() || apiKey.isEmpty()) {
            pushEvents.add("error\tFCM: preencha sender_id, project_id, app_id e api_key (do google-services.json)");
            return;
        }
        if (Build.VERSION.SDK_INT >= 33) {
            ensurePermission("android.permission.POST_NOTIFICATIONS");
        }
        // A configuração fica gravada para pedir o token de novo sem a tela (o Play Services
        // avisa que o anterior deixou de valer).
        getSharedPreferences(PUSH, MODE_PRIVATE).edit().putString("project", project).putString("api_key", apiKey).apply();
        final Context c = this;
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    String[] installation = fisInstallation(c, project, appId, apiKey);
                    android.os.Bundle reply = gmsRpc(c, gmsRequest(c, sender, appId, installation[0], installation[1]));
                    String token = reply.getString("registration_id");
                    if (token == null) {
                        String error = reply.getString("error");
                        throw new java.io.IOException("FCM: " + (error == null ? "o Play Services não deu o token" : error));
                    }
                    getSharedPreferences(PUSH, MODE_PRIVATE).edit().putString("token", token).putBoolean("token_changed", false).apply();
                    pushEvents.add("token\t" + field(token));
                } catch (Exception e) {
                    pushEvents.add("error\t" + message(e));
                }
            }
        }).start();
    }

    public void pushUnregister() {
        final android.content.SharedPreferences p = getSharedPreferences(PUSH, MODE_PRIVATE);
        new Thread(new Runnable() {
            @Override
            public void run() {
                try {
                    String fid = p.getString("fid", null);
                    if (fid != null) {
                        android.os.Bundle data = gmsRequest(AylisActivity.this, p.getString("sender", ""), p.getString("config", ""), fid, p.getString("auth", ""));
                        data.putString("delete", "1");
                        gmsRpc(AylisActivity.this, data);
                    }
                } catch (Exception e) {
                    // Sem rede: o token some no servidor quando o envio falhar.
                }
                p.edit().remove("token").apply();
            }
        }).start();
    }

    /** O id da instalação e o token de autorização (cria a instalação na primeira vez). */
    static String[] fisInstallation(Context c, String project, String appId, String apiKey) throws Exception {
        android.content.SharedPreferences p = c.getSharedPreferences(PUSH, Context.MODE_PRIVATE);
        if (!appId.equals(p.getString("config", ""))) {
            p.edit().remove("fid").remove("refresh").remove("token").apply();
        }
        String fid = p.getString("fid", null);
        String refresh = p.getString("refresh", null);
        if (fid != null && refresh != null) {
            try {
                org.json.JSONObject r = fisPost(c, FIS + project + "/installations/" + fid + "/authTokens:generate", apiKey, "FIS_v2 " + refresh,
                    "{\"installation\":{\"sdkVersion\":\"a:18.0.0\"}}");
                String auth = r.getString("token");
                p.edit().putString("auth", auth).apply();
                return new String[] { fid, auth };
            } catch (Exception e) {
                // A instalação foi apagada no servidor: cria outra.
            }
        }
        if (fid == null) {
            byte[] b = new byte[17];
            new java.security.SecureRandom().nextBytes(b);
            b[16] = b[0];
            b[0] = (byte) (0x70 | (b[0] & 0x0F));
            fid = android.util.Base64.encodeToString(b, android.util.Base64.URL_SAFE | android.util.Base64.NO_WRAP | android.util.Base64.NO_PADDING).substring(0, 22);
        }
        org.json.JSONObject body = new org.json.JSONObject();
        body.put("fid", fid).put("appId", appId).put("authVersion", "FIS_v2").put("sdkVersion", "a:18.0.0");
        org.json.JSONObject r = fisPost(c, FIS + project + "/installations", apiKey, null, body.toString());
        fid = r.optString("fid", fid);
        String auth = r.getJSONObject("authToken").getString("token");
        p.edit().putString("fid", fid).putString("refresh", r.getString("refreshToken")).putString("auth", auth).putString("config", appId).apply();
        return new String[] { fid, auth };
    }

    static org.json.JSONObject fisPost(Context ctx, String url, String apiKey, String authorization, String body) throws Exception {
        java.net.HttpURLConnection c = (java.net.HttpURLConnection) new java.net.URL(url).openConnection();
        c.setRequestMethod("POST");
        c.setDoOutput(true);
        c.setConnectTimeout(15000);
        c.setReadTimeout(15000);
        c.setRequestProperty("Content-Type", "application/json");
        c.setRequestProperty("Accept", "application/json");
        c.setRequestProperty("x-goog-api-key", apiKey);
        c.setRequestProperty("X-Android-Package", ctx.getPackageName());
        c.setRequestProperty("X-Android-Cert", signatureSha1(ctx));
        if (authorization != null) {
            c.setRequestProperty("Authorization", authorization);
        }
        try (java.io.OutputStream os = c.getOutputStream()) {
            os.write(body.getBytes("UTF-8"));
        }
        int code = c.getResponseCode();
        java.io.InputStream in = code < 300 ? c.getInputStream() : c.getErrorStream();
        StringBuilder sb = new StringBuilder();
        if (in != null) {
            try (java.io.BufferedReader r = new java.io.BufferedReader(new java.io.InputStreamReader(in, "UTF-8"))) {
                String line;
                while ((line = r.readLine()) != null) {
                    sb.append(line);
                }
            }
        }
        if (code >= 300) {
            String detail = sb.toString();
            try {
                detail = new org.json.JSONObject(detail).getJSONObject("error").getString("message");
            } catch (Exception e) {
                // O corpo como veio.
            }
            throw new java.io.IOException("Firebase Installations " + code + ": " + detail);
        }
        return new org.json.JSONObject(sb.toString());
    }

    /** O SHA-1 do certificado que assinou o app (o Firebase confere com a chave da API). */
    static String signatureSha1(Context c) {
        try {
            byte[] cert;
            if (Build.VERSION.SDK_INT >= 28) {
                android.content.pm.PackageInfo info = c.getPackageManager().getPackageInfo(c.getPackageName(), android.content.pm.PackageManager.GET_SIGNING_CERTIFICATES);
                cert = info.signingInfo.getApkContentsSigners()[0].toByteArray();
            } else {
                android.content.pm.PackageInfo info = c.getPackageManager().getPackageInfo(c.getPackageName(), android.content.pm.PackageManager.GET_SIGNATURES);
                cert = info.signatures[0].toByteArray();
            }
            return hex(java.security.MessageDigest.getInstance("SHA1").digest(cert));
        } catch (Exception e) {
            return "";
        }
    }

    /** O pedido do token, com os campos que o SDK do Firebase manda. */
    static android.os.Bundle gmsRequest(Context c, String sender, String appId, String fid, String auth) throws Exception {
        c.getSharedPreferences(PUSH, Context.MODE_PRIVATE).edit().putString("sender", sender).apply();
        android.content.pm.PackageInfo self = c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
        android.os.Bundle data = new android.os.Bundle();
        data.putString("scope", "*");
        data.putString("sender", sender);
        data.putString("subtype", sender);
        data.putString("gmp_app_id", appId);
        data.putString("gmsv", String.valueOf(c.getPackageManager().getPackageInfo(GMS, 0).versionCode));
        data.putString("osv", String.valueOf(Build.VERSION.SDK_INT));
        data.putString("app_ver", String.valueOf(self.versionCode));
        data.putString("app_ver_name", self.versionName == null ? "" : self.versionName);
        byte[] hash = java.security.MessageDigest.getInstance("SHA-1").digest("[DEFAULT]".getBytes("UTF-8"));
        data.putString("firebase-app-name-hash", android.util.Base64.encodeToString(hash, android.util.Base64.URL_SAFE | android.util.Base64.NO_WRAP | android.util.Base64.NO_PADDING));
        data.putString("appid", fid);
        data.putString("Goog-Firebase-Installations-Auth", auth);
        data.putString("cliv", "fcm-24.0.0");
        return data;
    }

    /** Manda o pedido ao Play Services (o serviço Messenger do c2dm) e espera a resposta. */
    static android.os.Bundle gmsRpc(final Context c, final android.os.Bundle data) throws Exception {
        final java.util.concurrent.ArrayBlockingQueue<android.os.Bundle> reply = new java.util.concurrent.ArrayBlockingQueue<android.os.Bundle>(1);
        final android.os.HandlerThread thread = new android.os.HandlerThread(PUSH);
        thread.start();
        final int id = pushRequest.getAndIncrement();
        final android.os.Messenger messenger = new android.os.Messenger(new android.os.Handler(thread.getLooper()) {
            @Override
            public void handleMessage(android.os.Message m) {
                android.os.Bundle b = m.getData();
                if (b.getBoolean("unsupported", false)) {
                    android.os.Bundle e = new android.os.Bundle();
                    e.putString("error", "o Play Services não aceita este pedido (atualize o Google Play Services)");
                    reply.offer(e);
                } else {
                    android.os.Bundle d = b.getBundle("data");
                    reply.offer(d == null ? new android.os.Bundle() : d);
                }
            }
        });
        android.content.ServiceConnection connection = new android.content.ServiceConnection() {
            @Override
            public void onServiceConnected(android.content.ComponentName name, android.os.IBinder binder) {
                try {
                    android.os.Message m = android.os.Message.obtain();
                    m.what = 1;
                    m.arg1 = id;
                    m.replyTo = messenger;
                    android.os.Bundle b = new android.os.Bundle();
                    b.putBoolean("oneWay", false);
                    b.putString("pkg", c.getPackageName());
                    b.putBundle("data", data);
                    m.setData(b);
                    new android.os.Messenger(binder).send(m);
                } catch (Exception e) {
                    android.os.Bundle err = new android.os.Bundle();
                    err.putString("error", message(e));
                    reply.offer(err);
                }
            }

            @Override
            public void onServiceDisconnected(android.content.ComponentName name) {
            }
        };
        android.content.Intent intent = new android.content.Intent("com.google.android.c2dm.intent.REGISTER").setPackage(GMS);
        try {
            if (!c.bindService(intent, connection, Context.BIND_AUTO_CREATE)) {
                throw new java.io.IOException("o Google Play Services não está disponível");
            }
            android.os.Bundle r = reply.poll(30, java.util.concurrent.TimeUnit.SECONDS);
            if (r == null) {
                throw new java.io.IOException("o Google Play Services não respondeu");
            }
            return r;
        } finally {
            try {
                c.unbindService(connection);
            } catch (Exception e) {
                // Não chegou a ligar.
            }
            thread.quitSafely();
        }
    }

    /** As mensagens do FCM (o Play Services entrega por broadcast, mesmo com o app fechado). */
    public static class Push extends android.content.BroadcastReceiver {
        @Override
        public void onReceive(Context context, android.content.Intent intent) {
            if (intent.getExtras() == null) {
                return;
            }
            android.os.Bundle x = intent.getExtras();
            // A troca do token que o Play Services faz sozinho: o token novo no REGISTRATION, ou
            // o aviso de que o anterior deixou de valer (o CMD RST/RST_FULL/SYNC), quando o
            // token é pedido de novo. Com o app fechado também: fica gravado até a tela ler.
            String action = intent.getAction();
            String cmd = x.getString("CMD");
            boolean registration = "com.google.android.c2dm.intent.REGISTRATION".equals(action);
            if (registration || "RST".equals(cmd) || "RST_FULL".equals(cmd) || "SYNC".equals(cmd)) {
                final Context app = context.getApplicationContext();
                final String token = registration ? x.getString("registration_id") : null;
                final PendingResult pending = goAsync();
                new Thread(new Runnable() {
                    @Override
                    public void run() {
                        try {
                            if (token != null) {
                                pushTokenChanged(app, token);
                            } else {
                                pushRefresh(app);
                            }
                        } finally {
                            pending.finish();
                        }
                    }
                }).start();
                return;
            }
            if (!"com.google.android.c2dm.intent.RECEIVE".equals(action)) {
                return;
            }
            String type = x.getString("message_type");
            if (type != null && !"gcm".equals(type)) {
                return;
            }
            String id = x.getString("google.message_id", x.getString("message_id", ""));
            String title = notificationField(x, "title");
            String body = notificationField(x, "body");
            org.json.JSONObject data = new org.json.JSONObject();
            for (String key : x.keySet()) {
                if (key.startsWith("google.") || key.startsWith("gcm.") || key.equals("from") || key.equals("collapse_key") || key.equals("message_type")
                        || key.equals("message_id")) {
                    continue;
                }
                Object value = x.get(key);
                try {
                    data.put(key, value == null ? "" : value.toString());
                } catch (Exception e) {
                    // Chave inválida: fica de fora.
                }
            }
            final String line = field(id) + "\t" + field(title) + "\t" + field(body) + "\t" + data.toString();
            pushEvents.add("message\t" + line);
            // Os dados com o título, o texto e o id, para os filtros e os modelos das regras
            // (uma chave dos dados com o mesmo nome vale mais).
            try {
                if (!data.has("title")) data.put("title", title);
                if (!data.has("body")) data.put("body", body);
                if (!data.has("message_id")) data.put("message_id", id);
            } catch (Exception e) {
                // Fica sem eles.
            }
            final Context app = context.getApplicationContext();
            final String ruleData = data.toString();
            final String fId = id, fTitle = title, fBody = body;
            // As regras do PushTrigger podem baixar uma imagem: fora da thread principal.
            final PendingResult pending = goAsync();
            new Thread(new Runnable() {
                @Override
                public void run() {
                    try {
                        boolean replaced = runPushRules(app, ruleData);
                        AylisActivity a = current;
                        boolean foreground = a != null && a.resumed;
                        boolean show = !foreground || app.getSharedPreferences(PUSH, Context.MODE_PRIVATE).getBoolean("foreground", true);
                        if (!replaced && show && (!fTitle.isEmpty() || !fBody.isEmpty())) {
                            showPush(app, fId, fTitle, fBody, line);
                        }
                    } finally {
                        pending.finish();
                    }
                }
            }).start();
        }

        private static String notificationField(android.os.Bundle x, String name) {
            String v = x.getString("gcm.notification." + name);
            if (v == null) {
                v = x.getString("gcm.n." + name);
            }
            return v == null ? "" : v;
        }

        private static void showPush(Context context, String id, String title, String body, String line) {
            android.app.NotificationManager nm = (android.app.NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
            nm.createNotificationChannel(new android.app.NotificationChannel(PUSH, "Notificações", android.app.NotificationManager.IMPORTANCE_HIGH));
            int n = (id.isEmpty() ? String.valueOf(System.currentTimeMillis()) : id).hashCode() & 0x7fffffff;
            android.content.Intent open = new android.content.Intent(context, AylisActivity.class);
            open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP);
            open.setAction("aylis.push." + n);
            open.putExtra(PUSH, line);
            android.app.PendingIntent pi = android.app.PendingIntent.getActivity(context, n, open,
                android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
            int icon = context.getApplicationInfo().icon != 0 ? context.getApplicationInfo().icon : android.R.drawable.ic_dialog_info;
            android.app.Notification.Builder b = new android.app.Notification.Builder(context, PUSH)
                .setSmallIcon(icon)
                .setContentTitle(title)
                .setContentText(body)
                .setAutoCancel(true)
                .setContentIntent(pi);
            if (body.length() > 40) {
                b.setStyle(new android.app.Notification.BigTextStyle().bigText(body));
            }
            nm.notify(PUSH, n, b.build());
        }
    }

    // ----- Ações do aparelho (WakeAppAction, NotifyAction) e as regras do PushTrigger -----
    // A ação chega como JSON (o spec que o aylis monta). O que acontece com ela (o app abriu,
    // um botão, o tempo acabou, uma regra disparou) fica guardado nas preferências, para
    // valer também com o app fechado, até o aylis ler (actionsPoll): uma linha por evento,
    // "tipo componente detalhe dados" separados por tab.
    static final String ACTIONS = "aylis.actions";

    /** Uma linha só (os dados JSON podem vir com quebras: são espaços no JSON). */
    private static String oneLine(String text) {
        return text == null ? "" : text.replace('\n', ' ').replace('\r', ' ').replace('\t', ' ');
    }

    static void actionEvent(Context c, String kind, String component, String detail, String data) {
        actionEvent(c, kind, component, detail, data, "");
    }

    /** Com o texto escrito na resposta (a quinta coluna, com \\, tab e quebras escapados). */
    static void actionEvent(Context c, String kind, String component, String detail, String data, String text) {
        synchronized (ACTIONS) {
            android.content.SharedPreferences p = c.getSharedPreferences(ACTIONS, Context.MODE_PRIVATE);
            String line = kind + "\t" + field(component) + "\t" + field(detail) + "\t" + oneLine(data) + "\t" + escapeText(text) + "\n";
            p.edit().putString("pending", p.getString("pending", "") + line).commit();
        }
    }

    /** O texto numa coluna: \ vira \\, e o tab e as quebras viram \t, \n e \r. */
    static String escapeText(String text) {
        if (text == null) {
            return "";
        }
        StringBuilder out = new StringBuilder(text.length());
        for (int i = 0; i < text.length(); i++) {
            char ch = text.charAt(i);
            switch (ch) {
                case '\\': out.append("\\\\"); break;
                case '\t': out.append("\\t"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                default: out.append(ch);
            }
        }
        return out.toString();
    }

    public String actionsPoll() {
        synchronized (ACTIONS) {
            android.content.SharedPreferences p = getSharedPreferences(ACTIONS, MODE_PRIVATE);
            String pending = p.getString("pending", "");
            if (!pending.isEmpty()) {
                p.edit().remove("pending").commit();
            }
            return pending;
        }
    }

    /** As regras dos PushTrigger (uma lista JSON), gravadas para valer com o app fechado. */
    public void actionsRules(String rules) {
        getSharedPreferences(ACTIONS, MODE_PRIVATE).edit().putString("rules", rules).apply();
    }

    /** Executa a ação; devolve o erro (vazio: deu certo). */
    public String actionExecute(final String spec, final String data) {
        try {
            final org.json.JSONObject s = new org.json.JSONObject(spec);
            final String d = data == null || data.trim().isEmpty() ? "{}" : data;
            if ("notify".equals(s.optString("type")) && s.optString("image").contains("http")) {
                // A imagem pela rede: fora da thread do aylis.
                new Thread(new Runnable() {
                    @Override
                    public void run() {
                        try {
                            runAction(AylisActivity.this, s, d);
                        } catch (Exception e) {
                            // Sem a notificação.
                        }
                    }
                }).start();
            } else {
                runAction(this, s, d);
            }
            if (Build.VERSION.SDK_INT >= 33) {
                ensurePermission("android.permission.POST_NOTIFICATIONS");
            }
            return "";
        } catch (Exception e) {
            return message(e);
        }
    }

    /** Para a ação: tira a notificação (e o toque) e deixa de mostrar o app por cima do bloqueio. */
    public void actionStop(String component) {
        android.app.NotificationManager nm = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        nm.cancel(ACTIONS, actionId(component));
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (Build.VERSION.SDK_INT >= 27) {
                    setShowWhenLocked(false);
                    setTurnScreenOn(false);
                }
            }
        });
    }

    static int actionId(String component) {
        return component.hashCode() & 0x7fffffff;
    }

    /** O texto de modelo com os dados: {chave} vira o valor; {{ e }} são as chaves. */
    static String render(String template, org.json.JSONObject data) {
        StringBuilder out = new StringBuilder();
        int i = 0;
        while (i < template.length()) {
            char c = template.charAt(i);
            if ((c == '{' || c == '}') && i + 1 < template.length() && template.charAt(i + 1) == c) {
                out.append(c);
                i += 2;
            } else if (c == '{' && template.indexOf('}', i) > i) {
                int end = template.indexOf('}', i);
                Object v = data.opt(template.substring(i + 1, end).trim());
                out.append(v == null || v == org.json.JSONObject.NULL ? "" : v.toString());
                i = end + 1;
            } else {
                out.append(c);
                i++;
            }
        }
        return out.toString();
    }

    /** O filtro do PushTrigger: chave=valor, chave!=valor ou chave (existe), separados por ;. */
    static boolean matches(String filter, org.json.JSONObject data) {
        for (String raw : filter.split(";")) {
            String c = raw.trim();
            if (c.isEmpty()) {
                continue;
            }
            int ne = c.indexOf("!="), eq = c.indexOf('=');
            if (ne > 0) {
                if (data.optString(c.substring(0, ne).trim(), "").equals(c.substring(ne + 2).trim())) return false;
            } else if (eq > 0) {
                if (!data.optString(c.substring(0, eq).trim(), "").equals(c.substring(eq + 1).trim())) return false;
            } else if (data.optString(c, "").isEmpty()) {
                return false;
            }
        }
        return true;
    }

    /** As regras gravadas que casam com a mensagem: executa a ação e avisa o PushTrigger. Devolve se alguma pediu para não mostrar a notificação comum. */
    static boolean runPushRules(Context c, String data) {
        boolean replaced = false;
        try {
            org.json.JSONArray rules = new org.json.JSONArray(c.getSharedPreferences(ACTIONS, Context.MODE_PRIVATE).getString("rules", "[]"));
            org.json.JSONObject d = new org.json.JSONObject(data);
            for (int i = 0; i < rules.length(); i++) {
                org.json.JSONObject rule = rules.getJSONObject(i);
                if (!matches(rule.optString("filter"), d)) {
                    continue;
                }
                try {
                    runAction(c, rule.getJSONObject("action"), data);
                } catch (Exception e) {
                    // A regra seguinte ainda vale.
                }
                actionEvent(c, "trigger", rule.optString("trigger"), "", data);
                replaced |= rule.optBoolean("replace", true);
            }
        } catch (Exception e) {
            // Sem regras.
        }
        return replaced;
    }

    /** Uma intenção que abre o app pela ação (com o botão, se houver). */
    private static android.app.PendingIntent openIntent(Context c, String extra, String component, String button, String data, boolean wake, boolean screenOn, int request) {
        android.content.Intent open = new android.content.Intent(c, AylisActivity.class);
        open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP);
        open.setAction("aylis.action." + request);
        open.putExtra(extra, component);
        open.putExtra("aylis.action.data", data);
        open.putExtra("aylis.action.wake", wake);
        open.putExtra("aylis.action.screen", screenOn);
        if (button != null) {
            open.putExtra("aylis.action.button", button);
        }
        return android.app.PendingIntent.getActivity(c, request, open, android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
    }

    /** Um botão que responde sem abrir o app (o receiver Actions), ou o fim do tempo. */
    private static android.app.PendingIntent backgroundIntent(Context c, String kind, String component, String button, String data, int request) {
        android.content.Intent i = new android.content.Intent(c, Actions.class);
        i.setAction("aylis.action." + kind + "." + request);
        i.putExtra("kind", kind);
        i.putExtra("component", component);
        i.putExtra("button", button == null ? "" : button);
        i.putExtra("data", data);
        return android.app.PendingIntent.getBroadcast(c, request, i, android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
    }

    private static boolean opens(org.json.JSONArray open, String id) {
        for (int i = 0; i < open.length(); i++) {
            String o = open.optString(i);
            if ("*".equals(o) || id.equals(o)) {
                return true;
            }
        }
        return false;
    }

    /** O botão no estilo de chamada (answer, ou reject/decline). */
    private static android.app.PendingIntent findButton(java.util.List<String> ids, java.util.List<android.app.PendingIntent> intents, String... names) {
        for (String name : names) {
            int i = ids.indexOf(name);
            if (i >= 0) {
                return intents.get(i);
            }
        }
        return null;
    }

    static void runAction(Context c, org.json.JSONObject spec, String dataText) throws Exception {
        // O BackgroundService: liga o serviço (e a lógica sem tela), com o app fechado também.
        if ("service".equals(spec.optString("type"))) {
            startBackgroundFrom(c, spec.optString("title"), spec.optString("text"), spec.optString("kind"), spec.optBoolean("keep_alive", false));
            return;
        }
        // O SystemCall: a chamada recebida pelo sistema (tocando, por cima do bloqueio), com o
        // app fechado também; os dados preenchem o id, o nome, o endereço e o vídeo.
        if ("call".equals(spec.optString("type"))) {
            org.json.JSONObject d = new org.json.JSONObject(dataText);
            String error = callRegister(c, spec.optString("label"), spec.optBoolean("supports_video", true));
            if (error.isEmpty()) {
                String video = render(spec.optString("video"), d).trim().toLowerCase(java.util.Locale.ROOT);
                error = callIncomingFrom(c, spec.optString("component"), render(spec.optString("call_id"), d).trim(), render(spec.optString("caller_name"), d),
                    render(spec.optString("caller_address"), d), video.equals("true") || video.equals("1") || video.equals("yes") || video.equals("video"));
            }
            if (!error.isEmpty()) {
                throw new Exception(error);
            }
            return;
        }
        org.json.JSONObject data = new org.json.JSONObject(dataText);
        String component = spec.optString("component");
        boolean wake = "wake".equals(spec.optString("type"));
        int id = actionId(component);
        int base = (id % 100000) * 16;
        String title = render(spec.optString("title"), data);
        String text = render(spec.optString("text"), data);
        android.app.NotificationManager nm = (android.app.NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
        int icon = c.getApplicationInfo().icon != 0 ? c.getApplicationInfo().icon : android.R.drawable.ic_dialog_info;
        String channel;
        if (wake) {
            String ringtone = spec.optString("ringtone", "default");
            boolean vibrate = spec.optBoolean("vibrate", true);
            channel = ACTIONS + ".wake." + ringtone + (vibrate ? ".v" : "");
            android.app.NotificationChannel ch = new android.app.NotificationChannel(channel, "Chamadas", android.app.NotificationManager.IMPORTANCE_HIGH);
            int type = "alarm".equals(ringtone) ? android.media.RingtoneManager.TYPE_ALARM
                : "notification".equals(ringtone) ? android.media.RingtoneManager.TYPE_NOTIFICATION : android.media.RingtoneManager.TYPE_RINGTONE;
            if ("none".equals(ringtone)) {
                ch.setSound(null, null);
            } else {
                android.media.AudioAttributes attrs = new android.media.AudioAttributes.Builder()
                    .setUsage("alarm".equals(ringtone) ? android.media.AudioAttributes.USAGE_ALARM : android.media.AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
                    .setContentType(android.media.AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
                ch.setSound(android.media.RingtoneManager.getDefaultUri(type), attrs);
            }
            ch.enableVibration(vibrate);
            if (vibrate) {
                ch.setVibrationPattern(new long[] { 0, 1000, 1000 });
            }
            ch.setLockscreenVisibility(android.app.Notification.VISIBILITY_PUBLIC);
            nm.createNotificationChannel(ch);
        } else {
            channel = spec.optString("channel", "geral");
            int priority = spec.optInt("priority", 3);
            nm.createNotificationChannel(new android.app.NotificationChannel(channel, spec.optString("channel_name", "Geral"), priority));
        }
        boolean screenOn = spec.optBoolean("screen_on", true);
        String extra = wake ? "aylis.wake" : "aylis.action.click";
        android.app.PendingIntent body = openIntent(c, extra, component, null, dataText, wake, screenOn, base);
        android.app.Notification.Builder b = new android.app.Notification.Builder(c, channel)
            .setSmallIcon(icon)
            .setContentTitle(title)
            .setContentText(text)
            .setContentIntent(body)
            .setVisibility(android.app.Notification.VISIBILITY_PUBLIC);
        // Os botões: os de "open" abrem o app; os outros respondem pelo receiver.
        org.json.JSONArray buttons = spec.optJSONArray("buttons");
        org.json.JSONArray open = spec.optJSONArray("open");
        if (open == null) {
            open = new org.json.JSONArray();
        }
        java.util.List<String> ids = new java.util.ArrayList<String>();
        java.util.List<String> labels = new java.util.ArrayList<String>();
        java.util.List<android.app.PendingIntent> intents = new java.util.ArrayList<android.app.PendingIntent>();
        // O campo de resposta de cada botão (null: um botão comum); só no NotifyAction.
        java.util.List<android.app.RemoteInput> replies = new java.util.ArrayList<android.app.RemoteInput>();
        for (int i = 0; buttons != null && i < buttons.length() && i < 6; i++) {
            org.json.JSONArray button = buttons.getJSONArray(i);
            String bid = button.optString(0);
            String label = render(button.optString(1, bid), data);
            ids.add(bid);
            labels.add(label);
            if (!wake && button.optBoolean(2, false)) {
                String hint = render(button.optString(3, ""), data);
                replies.add(new android.app.RemoteInput.Builder(REPLY_KEY).setLabel(hint.isEmpty() ? label : hint).build());
                intents.add(replyIntent(c, spec, component, bid, dataText, base + 1 + i));
            } else {
                replies.add(null);
                intents.add(opens(open, bid) ? openIntent(c, extra, component, bid, dataText, wake, screenOn, base + 1 + i)
                    : backgroundIntent(c, "button", component, bid, dataText, base + 1 + i));
            }
        }
        boolean styled = false;
        if (wake) {
            b.setCategory(android.app.Notification.CATEGORY_CALL).setOngoing(true).setAutoCancel(false).setFullScreenIntent(body, true);
            double timeout = spec.optDouble("timeout", 0);
            if (timeout > 0) {
                // Sem resposta no tempo: o sistema tira a notificação e o delete avisa.
                b.setTimeoutAfter((long) (timeout * 1000));
                b.setDeleteIntent(backgroundIntent(c, "timeout", component, null, dataText, base + 15));
            }
            android.app.PendingIntent answer = findButton(ids, intents, "answer", "accept");
            android.app.PendingIntent decline = findButton(ids, intents, "reject", "decline", "hangup");
            if (spec.optBoolean("call_style") && Build.VERSION.SDK_INT >= 31 && answer != null && decline != null) {
                android.app.Person caller = new android.app.Person.Builder().setName(title.isEmpty() ? spec.optString("app_name", " ") : title).setImportant(true).build();
                b.setStyle(android.app.Notification.CallStyle.forIncomingCall(caller, decline, answer));
                styled = true;
            }
        } else {
            b.setAutoCancel(true);
            android.graphics.Bitmap image = null;
            String png = spec.optString("image_png");
            String url = render(spec.optString("image"), data);
            if (!png.isEmpty()) {
                byte[] bytes = android.util.Base64.decode(png, android.util.Base64.DEFAULT);
                image = android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.length);
            } else if (url.startsWith("http://") || url.startsWith("https://")) {
                try (java.io.InputStream in = new java.net.URL(url).openStream()) {
                    image = android.graphics.BitmapFactory.decodeStream(in);
                } catch (Exception e) {
                    // Sem a imagem.
                }
            }
            org.json.JSONArray messages = spec.optJSONArray("messages");
            if (messages != null && messages.length() > 0) {
                // A conversa: o estilo de mensagens (a imagem fica só como ícone grande).
                String person = conversationStyle(b, spec, messages, data);
                if (image != null) {
                    b.setLargeIcon(image);
                }
                String shortcut = render(spec.optString("shortcut_id"), data).trim();
                if (!shortcut.isEmpty()) {
                    String group = render(spec.optString("conversation_title"), data);
                    String label = !group.isEmpty() ? group : !person.isEmpty() ? person : title;
                    conversationShortcut(c, b, shortcut, label, group.isEmpty() ? person : "", component, dataText, icon);
                }
            } else if (image != null) {
                b.setLargeIcon(image).setStyle(new android.app.Notification.BigPictureStyle().bigPicture(image));
            } else if (text.length() > 40) {
                b.setStyle(new android.app.Notification.BigTextStyle().bigText(text));
            }
            if (spec.optBoolean("silent", false)) {
                // A notificação atualizada pela resposta: sem tocar de novo.
                b.setOnlyAlertOnce(true);
            }
        }
        for (int i = 0; i < ids.size(); i++) {
            String bid = ids.get(i);
            boolean inStyle = styled && ("answer".equals(bid) || "accept".equals(bid) || "reject".equals(bid) || "decline".equals(bid) || "hangup".equals(bid));
            if (!inStyle) {
                android.app.Notification.Action.Builder ab = new android.app.Notification.Action.Builder(
                    android.graphics.drawable.Icon.createWithResource(c, android.R.drawable.ic_menu_send), labels.get(i), intents.get(i));
                android.app.RemoteInput reply = replies.get(i);
                if (reply != null) {
                    ab.addRemoteInput(reply).setAllowGeneratedReplies(true);
                    if (Build.VERSION.SDK_INT >= 28) {
                        ab.setSemanticAction(android.app.Notification.Action.SEMANTIC_ACTION_REPLY);
                    }
                }
                b.addAction(ab.build());
            }
        }
        android.app.Notification n = b.build();
        if (wake && !"none".equals(spec.optString("ringtone", "default"))) {
            // O toque repete até a resposta (ou o fim do tempo).
            n.flags |= android.app.Notification.FLAG_INSISTENT;
        }
        nm.notify(ACTIONS, id, n);
    }

    /** A chave do texto escrito no campo de resposta (o RemoteInput). */
    static final String REPLY_KEY = "aylis.reply";

    /**
     * O botão de resposta: vai ao receiver Actions sem abrir o app (mutável: o sistema põe o
     * texto escrito nele). Leva a ação (sem a imagem, que pesa) para a notificação mostrar a
     * resposta.
     */
    private static android.app.PendingIntent replyIntent(Context c, org.json.JSONObject spec, String component, String button, String data, int request) {
        android.content.Intent i = new android.content.Intent(c, Actions.class);
        i.setAction("aylis.action.reply." + request);
        i.putExtra("kind", "reply");
        i.putExtra("component", component);
        i.putExtra("button", button == null ? "" : button);
        i.putExtra("data", data);
        try {
            org.json.JSONObject copy = new org.json.JSONObject(spec.toString());
            copy.remove("image_png");
            i.putExtra("spec", copy.toString());
        } catch (Exception e) {
            // Sem a ação: respondida, a notificação sai da lista.
        }
        int flags = android.app.PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? android.app.PendingIntent.FLAG_MUTABLE : 0);
        return android.app.PendingIntent.getBroadcast(c, request, i, flags);
    }

    /**
     * O estilo de conversa: o usuário (user_name), as mensagens (quem mandou, vazio = o usuário;
     * o texto; a hora, 0 = agora) e o título da conversa em grupo. Devolve quem mandou a última
     * mensagem que não é do usuário (a pessoa do atalho), ou vazio.
     */
    private static String conversationStyle(android.app.Notification.Builder b, org.json.JSONObject spec, org.json.JSONArray messages, org.json.JSONObject data) {
        String user = spec.optString("user_name", "");
        if (user.isEmpty()) {
            user = " ";
        }
        android.app.Notification.MessagingStyle style;
        if (Build.VERSION.SDK_INT >= 28) {
            style = new android.app.Notification.MessagingStyle(new android.app.Person.Builder().setName(user).setKey("aylis.user").build());
        } else {
            style = new android.app.Notification.MessagingStyle(user);
        }
        String person = "";
        for (int i = 0; i < messages.length(); i++) {
            org.json.JSONObject m = messages.optJSONObject(i);
            if (m == null) {
                continue;
            }
            String text = render(m.optString("text"), data);
            if (text.trim().isEmpty()) {
                continue;
            }
            String sender = render(m.optString("sender"), data).trim();
            long time = m.optLong("time", 0);
            if (time <= 0) {
                time = System.currentTimeMillis();
            }
            if (Build.VERSION.SDK_INT >= 28) {
                android.app.Person from = sender.isEmpty() ? null : new android.app.Person.Builder().setName(sender).setKey(sender).build();
                style.addMessage(new android.app.Notification.MessagingStyle.Message(text, time, from));
            } else {
                style.addMessage(text, time, sender.isEmpty() ? null : sender);
            }
            if (!sender.isEmpty()) {
                person = sender;
            }
        }
        String group = render(spec.optString("conversation_title"), data);
        if (!group.isEmpty()) {
            style.setConversationTitle(group);
            if (Build.VERSION.SDK_INT >= 28) {
                style.setGroupConversation(true);
            }
        }
        b.setStyle(style).setCategory(android.app.Notification.CATEGORY_MESSAGE);
        return person;
    }

    /**
     * O atalho da conversa (Android 10+): de longa duração, com a pessoa (na conversa com uma só)
     * e ligado à notificação, que assim entra na seção de conversas (Android 11+). O toque nele
     * abre o app com o on_click e os dados.
     */
    private static void conversationShortcut(Context c, android.app.Notification.Builder b, String shortcut, String label, String person,
            String component, String dataText, int icon) {
        if (Build.VERSION.SDK_INT < 29) {
            return;
        }
        try {
            android.content.Intent open = new android.content.Intent(c, AylisActivity.class);
            open.setAction("dev.aylis.CONVERSATION");
            open.setFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK | android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP);
            open.putExtra("aylis.action.click", component);
            open.putExtra("aylis.action.data", dataText);
            java.util.Set<String> categories = new java.util.HashSet<String>();
            categories.add(android.content.pm.ShortcutInfo.SHORTCUT_CATEGORY_CONVERSATION);
            android.content.pm.ShortcutInfo.Builder sb = new android.content.pm.ShortcutInfo.Builder(c, shortcut)
                .setShortLabel(label == null || label.trim().isEmpty() ? " " : label)
                .setLongLived(true)
                .setCategories(categories)
                .setIntent(open)
                .setIcon(android.graphics.drawable.Icon.createWithResource(c, icon));
            if (person != null && !person.isEmpty()) {
                sb.setPerson(new android.app.Person.Builder().setName(person).setKey(person).build());
            }
            android.content.pm.ShortcutManager sm = c.getSystemService(android.content.pm.ShortcutManager.class);
            if (Build.VERSION.SDK_INT >= 30) {
                sm.pushDynamicShortcut(sb.build());
            } else {
                sm.addDynamicShortcuts(java.util.Collections.singletonList(sb.build()));
            }
            b.setShortcutId(shortcut);
        } catch (Exception e) {
            // Sem o atalho (o limite do sistema, o lançador sem atalhos): a notificação comum.
        }
    }

    /** Tira o atalho da conversa (o remove_shortcut do NotifyAction). */
    public void actionRemoveShortcut(String shortcut) {
        if (Build.VERSION.SDK_INT < 25 || shortcut == null || shortcut.isEmpty()) {
            return;
        }
        try {
            android.content.pm.ShortcutManager sm = getSystemService(android.content.pm.ShortcutManager.class);
            java.util.List<String> ids = java.util.Collections.singletonList(shortcut);
            if (Build.VERSION.SDK_INT >= 30) {
                sm.removeLongLivedShortcuts(ids);
            }
            sm.removeDynamicShortcuts(ids);
        } catch (Exception e) {
            // Já não existia.
        }
    }

    /**
     * A resposta escrita na notificação: no estilo de conversa, a notificação volta com a
     * resposta como mensagem do usuário (sem tocar de novo); sem ele, sai da lista.
     */
    static void showReplied(Context c, String specText, String data, String text, String component) {
        try {
            if (specText != null && !specText.isEmpty()) {
                org.json.JSONObject spec = new org.json.JSONObject(specText);
                org.json.JSONArray messages = spec.optJSONArray("messages");
                if (messages != null && messages.length() > 0) {
                    org.json.JSONObject mine = new org.json.JSONObject();
                    mine.put("sender", "");
                    // O texto não é modelo: as chaves ficam como foram escritas.
                    mine.put("text", text.replace("{", "{{").replace("}", "}}"));
                    mine.put("time", System.currentTimeMillis());
                    messages.put(mine);
                    spec.put("silent", true);
                    runAction(c, spec, data == null || data.trim().isEmpty() ? "{}" : data);
                    return;
                }
            }
        } catch (Exception e) {
            // Sem refazer: tira da lista.
        }
        ((android.app.NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE)).cancel(ACTIONS, actionId(component));
    }

    /** O app aberto por uma ação: por cima do bloqueio (WakeAppAction) e os eventos. */
    private boolean actionOpened(android.content.Intent intent) {
        if (intent == null) {
            return false;
        }
        String wake = intent.getStringExtra("aylis.wake");
        String click = intent.getStringExtra("aylis.action.click");
        if (wake == null && click == null) {
            return false;
        }
        String data = intent.getStringExtra("aylis.action.data");
        String button = intent.getStringExtra("aylis.action.button");
        if (wake != null) {
            final boolean screenOn = intent.getBooleanExtra("aylis.action.screen", true);
            if (Build.VERSION.SDK_INT >= 27) {
                setShowWhenLocked(true);
                if (screenOn) {
                    setTurnScreenOn(true);
                }
            } else {
                getWindow().addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED | (screenOn ? WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON : 0));
            }
            actionEvent(this, "open", wake, "", data);
            if (button != null) {
                // Um botão que abre o app (atender): o toque para.
                ((android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE)).cancel(ACTIONS, actionId(wake));
                actionEvent(this, "button", wake, button, data);
            }
        } else {
            actionEvent(this, button != null ? "button" : "click", click, button == null ? "" : button, data);
        }
        intent.removeExtra("aylis.wake");
        intent.removeExtra("aylis.action.click");
        intent.removeExtra("aylis.action.button");
        return true;
    }

    /** Os botões que respondem sem abrir o app e o fim do tempo do WakeAppAction. */
    public static class Actions extends android.content.BroadcastReceiver {
        @Override
        public void onReceive(Context context, android.content.Intent intent) {
            String kind = intent.getStringExtra("kind");
            String component = intent.getStringExtra("component");
            if (kind == null || component == null) {
                return;
            }
            if ("reply".equals(kind)) {
                // O texto escrito no campo de resposta (o RemoteInput).
                android.os.Bundle results = android.app.RemoteInput.getResultsFromIntent(intent);
                CharSequence typed = results == null ? null : results.getCharSequence(REPLY_KEY);
                String text = typed == null ? "" : typed.toString();
                String data = intent.getStringExtra("data");
                actionEvent(context, kind, component, intent.getStringExtra("button"), data, text);
                showReplied(context, intent.getStringExtra("spec"), data, text, component);
                return;
            }
            if ("button".equals(kind)) {
                ((android.app.NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE)).cancel(ACTIONS, actionId(component));
            }
            actionEvent(context, kind, component, intent.getStringExtra("button"), intent.getStringExtra("data"));
        }
    }

    // ----- A tela de abertura fica até o primeiro desenho -----
    // O sistema a tira quando a janela diz que desenhou. A NativeActivity responde logo, com a
    // superfície ainda preta: aqui a resposta espera o primeiro quadro do aylis.

    /** O app já desenhou uma vez neste processo. */
    private static boolean drawn;
    private Runnable drawingFinished;

    @Override
    public void surfaceRedrawNeededAsync(android.view.SurfaceHolder holder, Runnable finished) {
        surfaceRedrawNeeded(holder);
        if (drawn) {
            finished.run();
            return;
        }
        finishDrawing();
        drawingFinished = finished;
        // Um app que não desenha (um erro ao abrir) não fica preso na tela de abertura.
        new android.os.Handler(android.os.Looper.getMainLooper()).postDelayed(new Runnable() {
            @Override
            public void run() {
                finishDrawing();
            }
        }, 5000);
    }

    private void finishDrawing() {
        Runnable finished = drawingFinished;
        drawingFinished = null;
        if (finished != null) {
            finished.run();
        }
    }

    /** O aylis apresentou o primeiro quadro. */
    public void firstFrame() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                drawn = true;
                finishDrawing();
            }
        });
    }

    // ----- O Voltar do Android 13 em diante (o gesto com a prévia de para onde ele vai) -----

    /** Numa classe à parte: antes do Android 13 os tipos do sistema não existem. */
    private static final class Back implements android.window.OnBackInvokedCallback {
        @Override
        public void onBackInvoked() {
            nativeBack();
        }
    }

    private Object back;

    /**
     * Pega o Voltar para o app só enquanto há para onde voltar dentro dele. Solto, o gesto é do
     * sistema, que mostra a prévia da tela inicial e põe o app em segundo plano.
     */
    public void catchBack(final boolean inside) {
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (inside == (back != null)) {
                    return;
                }
                if (inside) {
                    back = new Back();
                    getOnBackInvokedDispatcher().registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, (Back) back);
                } else {
                    getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback((Back) back);
                    back = null;
                }
            }
        });
    }

    // ----- A imagem na área de transferência (o texto é do Rust, pelo ClipboardManager) -----

    private android.content.ClipDescription clipDescription() {
        return ((android.content.ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE)).getPrimaryClipDescription();
    }

    /** Há uma imagem copiada (de qualquer app)? Só pela descrição, sem ler. */
    public boolean clipHasImage() {
        android.content.ClipDescription d = clipDescription();
        return d != null && d.hasMimeType("image/*");
    }

    /** A hora da última cópia (0: o Android não diz, com o app sem o foco). */
    public long clipStamp() {
        android.content.ClipDescription d = clipDescription();
        return d == null ? 0 : d.getTimestamp();
    }

    /** Os bytes da imagem copiada (null: nenhuma, ou o outro app não a entregou). */
    public byte[] clipReadImage() {
        android.content.ClipData clip = ((android.content.ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE)).getPrimaryClip();
        for (int i = 0; clip != null && i < clip.getItemCount(); i++) {
            android.net.Uri uri = clip.getItemAt(i).getUri();
            if (uri != null && "content".equals(uri.getScheme())) {
                String type = getContentResolver().getType(uri);
                if (type == null || type.startsWith("image/")) {
                    return readUri(uri.toString());
                }
            }
        }
        return null;
    }

    /**
     * Copia uma imagem para os outros apps: data é o arquivo (width 0) ou os pixels RGBA. Fica em
     * cache/shared, lida pelo provedor Files; o sistema dá a leitura a quem cola.
     */
    public boolean clipImage(byte[] data, int width, int height, String extension, String text, String html) {
        try {
            java.io.File dir = new java.io.File(getCacheDir(), "shared");
            dir.mkdirs();
            java.io.File[] old = dir.listFiles();
            for (int i = 0; old != null && i < old.length; i++) {
                if (old[i].getName().startsWith("aylis-clip-")) {
                    old[i].delete();
                }
            }
            java.io.File to = new java.io.File(dir, "aylis-clip-" + System.currentTimeMillis() + "." + extension);
            try (java.io.OutputStream out = new java.io.FileOutputStream(to)) {
                if (width > 0) {
                    android.graphics.Bitmap b = android.graphics.Bitmap.createBitmap(width, height, android.graphics.Bitmap.Config.ARGB_8888);
                    b.setPremultiplied(false);
                    b.copyPixelsFromBuffer(java.nio.ByteBuffer.wrap(data));
                    b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, out);
                    b.recycle();
                } else {
                    out.write(data);
                }
            }
            android.net.Uri uri = android.net.Uri.parse("content://" + getPackageName() + ".aylis.files/" + to.getName());
            java.util.ArrayList<String> types = new java.util.ArrayList<String>();
            types.add(Files.mime(to.getName()));
            if (html != null) {
                types.add("text/html");
            }
            if (text != null) {
                types.add("text/plain");
            }
            android.content.ClipData.Item item = html != null ? new android.content.ClipData.Item(text == null ? "" : text, html, null, uri)
                : new android.content.ClipData.Item(text, null, uri);
            ((android.content.ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE))
                .setPrimaryClip(new android.content.ClipData("aylis", types.toArray(new String[0]), item));
            return true;
        } catch (Exception e) {
            android.util.Log.w("aylis", "a imagem não foi copiada", e);
            return false;
        }
    }

    // ----- A vez do som (o foco de áudio): o MediaPlayer e o VideoPlayer pedem ao tocar -----
    // O aviso de um pedido já trocado ou devolvido não vale (o próprio app, ao pedir de novo,
    // perderia a vez para ele mesmo).

    private android.media.AudioFocusRequest focusRequest;
    private android.content.BroadcastReceiver focusNoisy;

    /** Pede a vez: 0 música, 1 filme, 2 fala, 3 mensagem curta. false: o sistema não deu. */
    public synchronized boolean audioFocus(int content) {
        audioFocusRelease();
        final android.media.AudioManager audio = (android.media.AudioManager) getSystemService(Context.AUDIO_SERVICE);
        android.media.AudioAttributes attributes = new android.media.AudioAttributes.Builder()
            .setUsage(android.media.AudioAttributes.USAGE_MEDIA)
            .setContentType(content == 0 ? android.media.AudioAttributes.CONTENT_TYPE_MUSIC
                : content == 1 ? android.media.AudioAttributes.CONTENT_TYPE_MOVIE : android.media.AudioAttributes.CONTENT_TYPE_SPEECH)
            .build();
        final android.media.AudioFocusRequest[] mine = new android.media.AudioFocusRequest[1];
        mine[0] = new android.media.AudioFocusRequest.Builder(content == 3 ? android.media.AudioManager.AUDIOFOCUS_GAIN_TRANSIENT : android.media.AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attributes)
            // Na fala, abaixar o som perde palavras: o sistema avisa, e o player pausa.
            .setWillPauseWhenDucked(content >= 2)
            .setOnAudioFocusChangeListener(new android.media.AudioManager.OnAudioFocusChangeListener() {
                @Override
                public void onAudioFocusChange(int change) {
                    if (focusRequest != mine[0]) {
                        return;
                    }
                    if (change > 0) {
                        nativeAudioFocus(0);
                    } else {
                        nativeAudioFocus(change == android.media.AudioManager.AUDIOFOCUS_LOSS ? 1 : 2);
                    }
                }
            }, new android.os.Handler(android.os.Looper.getMainLooper()))
            .build();
        if (audio.requestAudioFocus(mine[0]) != android.media.AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            return false;
        }
        focusRequest = mine[0];
        focusNoisy = new android.content.BroadcastReceiver() {
            @Override
            public void onReceive(Context context, android.content.Intent intent) {
                nativeAudioFocus(3);
            }
        };
        // Só o sistema manda este aviso.
        registerReceiver(focusNoisy, new android.content.IntentFilter(android.media.AudioManager.ACTION_AUDIO_BECOMING_NOISY));
        return true;
    }

    /** Devolve a vez do som. */
    public synchronized void audioFocusRelease() {
        android.media.AudioFocusRequest old = focusRequest;
        focusRequest = null;
        if (focusNoisy != null) {
            unregisterReceiver(focusNoisy);
            focusNoisy = null;
        }
        if (old != null) {
            ((android.media.AudioManager) getSystemService(Context.AUDIO_SERVICE)).abandonAudioFocusRequest(old);
        }
    }

    // ----- MediaSession (os controles de mídia do sistema) -----
    // A sessão (android.media.session) recebe os botões do fone, do Bluetooth e do sistema; a
    // notificação de mídia (MediaStyle) põe o player na tela bloqueada e nas configurações
    // rápidas. Do Android 13 em diante os botões vêm do PlaybackState; antes, das ações da
    // notificação, que voltam por um receiver registrado em execução (sem entrada no manifesto)
    // e conferido por um segredo da sessão. A notificação de mídia não precisa da permissão
    // POST_NOTIFICATIONS. Chamados pelo aylis de qualquer thread; o trabalho vai para a da tela.

    private static final String MEDIA_TAG = "aylis.media";
    private static final String MEDIA_CHANNEL = "aylis.media";
    private android.media.session.MediaSession media;
    private android.content.BroadcastReceiver mediaReceiver;
    private String mediaSecret = "";
    private String mediaTitle = "", mediaArtist = "", mediaAlbum = "";
    private android.graphics.Bitmap mediaCover;
    private boolean mediaPlaying, mediaNext, mediaPrevious;

    public void mediaStart() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (media != null) {
                    return;
                }
                media = new android.media.session.MediaSession(AylisActivity.this, "aylis");
                media.setCallback(new android.media.session.MediaSession.Callback() {
                    @Override
                    public void onPlay() {
                        nativeMediaCommand(0, 0);
                    }

                    @Override
                    public void onPause() {
                        nativeMediaCommand(1, 0);
                    }

                    @Override
                    public void onStop() {
                        nativeMediaCommand(3, 0);
                    }

                    @Override
                    public void onSkipToNext() {
                        nativeMediaCommand(4, 0);
                    }

                    @Override
                    public void onSkipToPrevious() {
                        nativeMediaCommand(5, 0);
                    }

                    @Override
                    public void onSeekTo(long position) {
                        nativeMediaCommand(6, position);
                    }
                });
                // Tocar a notificação abre o app como estava.
                android.content.Intent open = new android.content.Intent(AylisActivity.this, AylisActivity.class);
                open.setFlags(android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
                media.setSessionActivity(android.app.PendingIntent.getActivity(AylisActivity.this, 0x6d656469, open,
                    android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE));
                media.setActive(true);
                // Os botões da notificação antes do Android 13 (o segredo: só as intenções deste app).
                mediaSecret = java.util.UUID.randomUUID().toString();
                mediaReceiver = new android.content.BroadcastReceiver() {
                    @Override
                    public void onReceive(Context context, android.content.Intent intent) {
                        if (!mediaSecret.equals(intent.getStringExtra("secret"))) {
                            return;
                        }
                        nativeMediaCommand(intent.getIntExtra("code", -1), 0);
                    }
                };
                android.content.IntentFilter filter = new android.content.IntentFilter("dev.aylis.MEDIA");
                if (Build.VERSION.SDK_INT >= 33) {
                    registerReceiver(mediaReceiver, filter, Context.RECEIVER_NOT_EXPORTED);
                } else {
                    registerReceiver(mediaReceiver, filter);
                }
                mediaTitle = mediaArtist = mediaAlbum = "";
                mediaCover = null;
                mediaPlaying = mediaNext = mediaPrevious = false;
            }
        });
    }

    /** O que toca: título, artista, álbum, duração (ms; 0 não se sabe) e a capa (null: a mesma de antes, se !coverChanged). */
    public void mediaMetadata(final String title, final String artist, final String album, final long durationMs, final byte[] cover, final boolean coverChanged) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (media == null) {
                    return;
                }
                mediaTitle = title;
                mediaArtist = artist;
                mediaAlbum = album;
                if (coverChanged) {
                    mediaCover = cover != null && cover.length > 0 ? android.graphics.BitmapFactory.decodeByteArray(cover, 0, cover.length) : null;
                }
                android.media.MediaMetadata.Builder m = new android.media.MediaMetadata.Builder()
                    .putString(android.media.MediaMetadata.METADATA_KEY_TITLE, title)
                    .putString(android.media.MediaMetadata.METADATA_KEY_ARTIST, artist)
                    .putString(android.media.MediaMetadata.METADATA_KEY_ALBUM, album);
                if (durationMs > 0) {
                    m.putLong(android.media.MediaMetadata.METADATA_KEY_DURATION, durationMs);
                }
                if (mediaCover != null) {
                    m.putBitmap(android.media.MediaMetadata.METADATA_KEY_ALBUM_ART, mediaCover);
                }
                media.setMetadata(m.build());
                mediaNotify();
            }
        });
    }

    /** Tocando ou pausado, a posição (ms) e se há próxima e anterior. */
    public void mediaState(final boolean playing, final long positionMs, final boolean canNext, final boolean canPrevious) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (media == null) {
                    return;
                }
                long actions = android.media.session.PlaybackState.ACTION_PLAY | android.media.session.PlaybackState.ACTION_PAUSE
                    | android.media.session.PlaybackState.ACTION_PLAY_PAUSE | android.media.session.PlaybackState.ACTION_STOP
                    | android.media.session.PlaybackState.ACTION_SEEK_TO;
                if (canNext) {
                    actions |= android.media.session.PlaybackState.ACTION_SKIP_TO_NEXT;
                }
                if (canPrevious) {
                    actions |= android.media.session.PlaybackState.ACTION_SKIP_TO_PREVIOUS;
                }
                media.setPlaybackState(new android.media.session.PlaybackState.Builder()
                    .setActions(actions)
                    .setState(playing ? android.media.session.PlaybackState.STATE_PLAYING : android.media.session.PlaybackState.STATE_PAUSED,
                        positionMs, playing ? 1f : 0f)
                    .build());
                // A notificação só muda com os botões (a posição o sistema acompanha pelo estado).
                if (playing != mediaPlaying || canNext != mediaNext || canPrevious != mediaPrevious) {
                    mediaPlaying = playing;
                    mediaNext = canNext;
                    mediaPrevious = canPrevious;
                    mediaNotify();
                }
            }
        });
    }

    /** Sai dos controles do sistema (a sessão e a notificação). */
    public void mediaStop() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                mediaRelease();
            }
        });
    }

    private void mediaRelease() {
        if (media == null) {
            return;
        }
        try {
            unregisterReceiver(mediaReceiver);
        } catch (Exception e) {
            // Já tirado.
        }
        mediaReceiver = null;
        media.setActive(false);
        media.release();
        media = null;
        ((android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE)).cancel(MEDIA_TAG, 1);
    }

    private android.app.Notification.Action mediaAction(int icon, String title, int code) {
        android.content.Intent i = new android.content.Intent("dev.aylis.MEDIA");
        i.setPackage(getPackageName());
        i.putExtra("code", code);
        i.putExtra("secret", mediaSecret);
        android.app.PendingIntent pi = android.app.PendingIntent.getBroadcast(this, 0x6d650000 + code, i,
            android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
        return new android.app.Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource(this, icon), title, pi).build();
    }

    /** A notificação de mídia (o player da tela bloqueada e das configurações rápidas). */
    private void mediaNotify() {
        if (media == null) {
            return;
        }
        android.app.NotificationManager manager = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        android.app.NotificationChannel channel = new android.app.NotificationChannel(MEDIA_CHANNEL,
            getApplicationInfo().loadLabel(getPackageManager()), android.app.NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        manager.createNotificationChannel(channel);
        int icon = getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.ic_media_play;
        android.app.Notification.Builder b = new android.app.Notification.Builder(this, MEDIA_CHANNEL)
            .setSmallIcon(icon)
            .setContentTitle(mediaTitle)
            .setContentText(mediaArtist)
            .setSubText(mediaAlbum)
            .setLargeIcon(mediaCover)
            .setVisibility(android.app.Notification.VISIBILITY_PUBLIC)
            .setShowWhen(false)
            .setOngoing(mediaPlaying)
            .setContentIntent(media.getController().getSessionActivity());
        // Os títulos dos botões são símbolos (o Java do Aylis não tem as traduções); o ícone é o que aparece.
        int[] compact;
        if (mediaPrevious) {
            b.addAction(mediaAction(android.R.drawable.ic_media_previous, "\u23EE", 5));
        }
        b.addAction(mediaPlaying ? mediaAction(android.R.drawable.ic_media_pause, "\u23F8", 1) : mediaAction(android.R.drawable.ic_media_play, "\u25B6", 0));
        if (mediaNext) {
            b.addAction(mediaAction(android.R.drawable.ic_media_next, "\u23ED", 4));
        }
        int count = (mediaPrevious ? 1 : 0) + 1 + (mediaNext ? 1 : 0);
        compact = new int[count];
        for (int i = 0; i < count; i++) {
            compact[i] = i;
        }
        b.setStyle(new android.app.Notification.MediaStyle().setMediaSession(media.getSessionToken()).setShowActionsInCompactView(compact));
        manager.notify(MEDIA_TAG, 1, b.build());
    }

    // ----- notificações -----

    private final java.util.ArrayList<Runnable> waitingNotifications = new java.util.ArrayList<Runnable>();

    /** Um toque na notificação (ou num botão dela) chega aqui com o app aberto. */
    @Override
    protected void onNewIntent(android.content.Intent intent) {
        super.onNewIntent(intent);
        if (pushOpened(intent) || actionOpened(intent) || callOpened(intent)) {
            return;
        }
        if (intent != null && intent.hasExtra("aylis.component")) {
            String action = intent.getStringExtra("aylis.action");
            String tag = intent.getStringExtra("aylis.tag");
            String path = intent.getStringExtra("aylis.path");
            nativeNotification(intent.getLongExtra("aylis.component", 0), action == null ? "" : action,
                intent.getIntExtra("aylis.id", 0), tag == null ? "" : tag, path == null ? "" : path);
        } else if (intent != null) {
            deliver(intent);
        }
    }

    private android.app.PendingIntent notificationIntent(int request, long component, String action, int id, String tag, String path) {
        android.content.Intent intent = new android.content.Intent(this, AylisActivity.class);
        intent.setFlags(android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP | android.content.Intent.FLAG_ACTIVITY_CLEAR_TOP);
        intent.putExtra("aylis.component", component);
        intent.putExtra("aylis.action", action);
        intent.putExtra("aylis.id", id);
        intent.putExtra("aylis.tag", tag == null ? "" : tag);
        intent.putExtra("aylis.path", path == null ? "" : path);
        intent.setAction("aylis.notification." + request);
        return android.app.PendingIntent.getActivity(this, request, intent,
            android.app.PendingIntent.FLAG_UPDATE_CURRENT | android.app.PendingIntent.FLAG_IMMUTABLE);
    }

    /**
     * Mostra (ou atualiza, pelo id) uma notificação. importance: 2 baixa, 3 padrão, 4 alta;
     * progress: -1 sem barra, 0 a 1000; png: imagem (vazia: nenhuma); big: imagem grande.
     */
    public void showNotification(final int id, final String channel, final String channelName, final int importance,
            final String title, final String text, final byte[] png, final boolean big,
            final String[] actionIds, final String[] actionTitles, final boolean ongoing, final int progress, final long component,
            final boolean fullScreen, final String tag, final String path) {
        Runnable post = new Runnable() {
            @Override
            public void run() {
                android.app.NotificationManager manager = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
                manager.createNotificationChannel(new android.app.NotificationChannel(channel, channelName, importance));
                int icon = getApplicationInfo().icon != 0 ? getApplicationInfo().icon : android.R.drawable.ic_dialog_info;
                android.app.Notification.Builder b = new android.app.Notification.Builder(AylisActivity.this, channel)
                    .setSmallIcon(icon)
                    .setContentTitle(title)
                    .setContentText(text)
                    .setOngoing(ongoing)
                    .setAutoCancel(!ongoing)
                    .setContentIntent(notificationIntent(id * 16, component, "", id, tag, path));
                if (png != null && png.length > 0) {
                    android.graphics.Bitmap bmp = android.graphics.BitmapFactory.decodeByteArray(png, 0, png.length);
                    if (bmp != null) {
                        if (big) {
                            b.setStyle(new android.app.Notification.BigPictureStyle().bigPicture(bmp));
                        } else {
                            b.setLargeIcon(bmp);
                        }
                    }
                } else if (text != null && text.length() > 40) {
                    b.setStyle(new android.app.Notification.BigTextStyle().bigText(text));
                }
                if (progress >= 0) {
                    b.setProgress(1000, progress, false);
                }
                if (fullScreen) {
                    // Por cima de tudo (a tela de bloqueio também): uma ligação, um alarme.
                    android.app.PendingIntent full = notificationIntent(id * 16 + 15, component, "", id, tag, path);
                    b.setFullScreenIntent(full, true).setCategory(android.app.Notification.CATEGORY_CALL);
                }
                for (int i = 0; i < actionIds.length && i < 3; i++) {
                    b.addAction(new android.app.Notification.Action.Builder(
                        android.graphics.drawable.Icon.createWithResource(AylisActivity.this, android.R.drawable.ic_menu_send),
                        actionTitles[i], notificationIntent(id * 16 + 1 + i, component, actionIds[i], id, tag, path)).build());
                }
                manager.notify(id, b.build());
            }
        };
        if (Build.VERSION.SDK_INT >= 33 && !hasPermission("android.permission.POST_NOTIFICATIONS")) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    waitingNotifications.add(post);
                }
            });
            ensurePermission("android.permission.POST_NOTIFICATIONS");
        } else {
            runOnUiThread(post);
        }
    }

    public void cancelNotification(int id) {
        android.app.NotificationManager manager = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        manager.cancel(id);
    }

    /** Tira todas as notificações do app (o cancel_all da Notification). */
    public void cancelAllNotifications() {
        android.app.NotificationManager manager = (android.app.NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        manager.cancelAll();
    }

    /**
     * Mostra ou esconde o teclado (o aylis chama de qualquer thread). kind: 0 texto,
     * 1 senha, 2 número, 3 e-mail.
     */
    public void showKeyboard(final boolean show, final int kind, final String[] images) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (imm == null) {
                    return;
                }
                if (show) {
                    input.kind = kind;
                    input.images = images;
                    input.requestFocus();
                    imm.restartInput(input);
                    imm.showSoftInput(input, 0);
                } else {
                    imm.hideSoftInputFromWindow(input.getWindowToken(), 0);
                    // Sem foco, o Android não reabre o teclado quando o app volta.
                    input.clearFocus();
                }
            }
        });
    }

    /**
     * O texto em volta do cursor e a seleção do campo com foco, mudados sem ser pelo teclado do
     * sistema (Shift+setas, Ctrl+A, o toque, outro campo). "taken": quantas edições do teclado o
     * aylis já tinha aplicado; se ele escreveu mais desde então, a seleção é velha e o aylis
     * manda outra.
     */
    public void syncInput(final int taken, final String text, final int start, final int end) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (taken != Connection.edits) {
                    nativeKey(-1, 0);
                    return;
                }
                input.text = text;
                input.selStart = start;
                input.selEnd = end;
                if (input.connection != null) {
                    input.connection.sync();
                }
            }
        });
    }

    /**
     * Os campos que o gerenciador de senhas vê (o content_type do Edit). `data`: sete números por
     * campo (o número, o tipo, se é senha, e o retângulo em pixels da área do form); `focused`: o
     * número do que tem o foco, ou -1.
     */
    public void autofillFields(final int[] data, final String[] values, final int focused) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                input.setFields(data, values, focused);
            }
        });
    }

    /** O login terminou: o sistema pergunta se guarda (save), ou esquece o que foi digitado. */
    public void finishAutofill(final boolean save) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                android.view.autofill.AutofillManager m = getSystemService(android.view.autofill.AutofillManager.class);
                if (m != null) {
                    if (save) {
                        m.commit();
                    } else {
                        m.cancel();
                    }
                }
                input.clearFields();
            }
        });
    }

    /** O app atrás das barras (o Android 15+ com o targetSdk 35 ou mais). */
    private boolean edgeToEdge;
    /** A barra de navegação em cada borda, em pixels (esquerda, cima, direita, baixo), no 15+. */
    private volatile int[] navigationInsets = new int[4];

    /**
     * Do Android 15 em diante (com o targetSdk 35+) a janela vai atrás das barras, do recorte
     * da câmera e do teclado. O conteúdo volta para a área livre (o recuo do content), como
     * antes: o aylis recebe a mesma área do form. As faixas das barras são sempre do aylis (a
     * NativeActivity toma a superfície da janela, e a DecorView não desenha o fundo delas):
     * navigationBarInsets diz onde fica a de navegação. Sem o véu que o sistema põe sobre os
     * três botões: a cor é a pedida.
     */
    private void fitSystemBars() {
        edgeToEdge = Build.VERSION.SDK_INT >= 35 && getApplicationInfo().targetSdkVersion >= 35;
        if (!edgeToEdge) {
            return;
        }
        getWindow().setNavigationBarContrastEnforced(false);
        getWindow().setStatusBarContrastEnforced(false);
        View content = findViewById(android.R.id.content);
        content.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                android.graphics.Insets all = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                android.graphics.Insets nav = insets.getInsets(WindowInsets.Type.navigationBars());
                navigationInsets = new int[] { nav.left, nav.top, nav.right, nav.bottom };
                v.setPadding(all.left, all.top, all.right, all.bottom);
                return insets;
            }
        });
    }

    /**
     * A espessura da barra de navegação em cada borda (zero com ela escondida): no 15+ a que o
     * recuo guardou; antes, a dos insets da janela (do 11 em diante pelo tipo; antes, os
     * estáveis dos lados e de baixo).
     */
    public int[] navigationBarInsets() {
        if (edgeToEdge) {
            return navigationInsets;
        }
        WindowInsets w = getWindow().getDecorView().getRootWindowInsets();
        if (w == null) {
            return new int[4];
        }
        if (Build.VERSION.SDK_INT >= 30) {
            android.graphics.Insets n = w.getInsets(WindowInsets.Type.navigationBars());
            return new int[] { n.left, n.top, n.right, n.bottom };
        }
        return new int[] { w.getStableInsetLeft(), 0, w.getStableInsetRight(), w.getStableInsetBottom() };
    }

    /** O conteúdo fora das capturas, das gravações e da lista de recentes (`capture_excluded`). */
    public void setSecure(final boolean on) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (on) {
                    getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
                } else {
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
                }
            }
        });
    }

    /**
     * As barras do sistema (o SystemBars do Aylis): a de status com statusColor e a de
     * navegação com navColor; light* = fundo claro (ícones escuros); show* = aparece (escondida,
     * volta deslizando da borda, por um tempo). A cor vale só para quem desenha a DecorView (o
     * aylis pinta as faixas: fitSystemBars); os ícones e o esconder, sim.
     */
    public void setSystemBars(final int statusColor, final int navColor, final boolean lightStatus, final boolean lightNav,
            final boolean showStatus, final boolean showNav) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                Window w = getWindow();
                w.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
                w.setStatusBarColor(statusColor);
                w.setNavigationBarColor(navColor);
                if (Build.VERSION.SDK_INT >= 30) {
                    WindowInsetsController c = w.getInsetsController();
                    if (c != null) {
                        int appearance = (lightStatus ? WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS : 0)
                                | (lightNav ? WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS : 0);
                        c.setSystemBarsAppearance(appearance,
                                WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS);
                        c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                        if (showStatus) c.show(WindowInsets.Type.statusBars()); else c.hide(WindowInsets.Type.statusBars());
                        if (showNav) c.show(WindowInsets.Type.navigationBars()); else c.hide(WindowInsets.Type.navigationBars());
                    }
                } else {
                    View d = w.getDecorView();
                    int v = d.getSystemUiVisibility();
                    v = lightStatus ? (v | View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR) : (v & ~View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR);
                    v = lightNav ? (v | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR) : (v & ~View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
                    int hide = (showStatus ? 0 : View.SYSTEM_UI_FLAG_FULLSCREEN) | (showNav ? 0 : View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
                    v = (v & ~(View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY)) | hide
                            | (hide != 0 ? View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY : 0);
                    d.setSystemUiVisibility(v);
                }
            }
        });
    }

    /** Um campo do form para o gerenciador de senhas. */
    static class FillField {
        int number;
        /** 1 usuário, 2 senha, 3 senha nova, 4 código por mensagem. */
        int content;
        boolean secret;
        android.graphics.Rect rect;
        String value;
    }

    static class InputView extends View {
        /** Os campos com content_type, que o sistema vê como filhos desta vista. */
        private FillField[] fields = new FillField[0];
        private int focusedField = -1;
        int kind;
        /** Os tipos de imagem que o campo aceita do teclado (vazio: nenhum). */
        String[] images = new String[0];
        /** O texto em volta do cursor e a seleção, na última vez que o aylis mandou. */
        String text = "";
        int selStart;
        int selEnd;
        /** A conexão de agora com o teclado. */
        Connection connection;

        InputView(Context context) {
            super(context);
            setFocusable(true);
            setFocusableInTouchMode(true);
            // Sem um campo com content_type, nada é oferecido.
            setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
        }

        private static FillField find(FillField[] list, int number) {
            for (FillField f : list) {
                if (f.number == number) {
                    return f;
                }
            }
            return null;
        }

        void setFields(int[] data, String[] values, int focused) {
            FillField[] old = fields;
            int before = focusedField;
            fields = new FillField[values.length];
            for (int i = 0; i < values.length; i++) {
                FillField f = new FillField();
                int at = i * 7;
                f.number = data[at];
                f.content = data[at + 1];
                f.secret = data[at + 2] != 0;
                f.rect = new android.graphics.Rect(data[at + 3], data[at + 4], data[at + 3] + data[at + 5], data[at + 4] + data[at + 6]);
                f.value = values[i];
                fields[i] = f;
            }
            focusedField = focused;
            setImportantForAutofill(fields.length == 0 ? IMPORTANT_FOR_AUTOFILL_NO : IMPORTANT_FOR_AUTOFILL_YES);
            android.view.autofill.AutofillManager m = getContext().getSystemService(android.view.autofill.AutofillManager.class);
            if (m == null) {
                return;
            }
            for (FillField f : old) {
                if (find(fields, f.number) == null && Build.VERSION.SDK_INT >= 27) {
                    m.notifyViewVisibilityChanged(this, f.number, false);
                }
            }
            for (FillField f : fields) {
                FillField was = find(old, f.number);
                if (was != null && !was.value.equals(f.value)) {
                    m.notifyValueChanged(this, f.number, android.view.autofill.AutofillValue.forText(f.value));
                }
            }
            if (before != focused) {
                if (before >= 0) {
                    m.notifyViewExited(this, before);
                }
                FillField f = find(fields, focused);
                if (f != null) {
                    // O retângulo é contado do canto da janela, e esta view começa abaixo da barra de status.
                    int[] at = new int[2];
                    getRootView().getLocationOnScreen(at);
                    android.graphics.Rect r = new android.graphics.Rect(f.rect);
                    r.offset(at[0], at[1]);
                    m.notifyViewEntered(this, focused, r);
                }
            }
        }

        void clearFields() {
            fields = new FillField[0];
            focusedField = -1;
            setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
        }

        @Override
        public void onProvideAutofillVirtualStructure(android.view.ViewStructure structure, int flags) {
            structure.setClassName("android.view.View");
            structure.setChildCount(fields.length);
            int[] at = new int[2];
            getLocationInWindow(at);
            String[] hints = { "", View.AUTOFILL_HINT_USERNAME, View.AUTOFILL_HINT_PASSWORD, "newPassword", "smsOTPCode" };
            for (int i = 0; i < fields.length; i++) {
                FillField f = fields[i];
                android.view.ViewStructure child = structure.newChild(i);
                child.setAutofillId(structure.getAutofillId(), f.number);
                child.setClassName("android.widget.EditText");
                child.setAutofillType(AUTOFILL_TYPE_TEXT);
                child.setAutofillHints(new String[] { hints[f.content] });
                child.setAutofillValue(android.view.autofill.AutofillValue.forText(f.value));
                child.setInputType(InputType.TYPE_CLASS_TEXT | (f.secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : 0));
                child.setDataIsSensitive(f.secret);
                child.setDimens(f.rect.left - at[0], f.rect.top - at[1], 0, 0, f.rect.width(), f.rect.height());
                child.setVisibility(VISIBLE);
                child.setEnabled(true);
                child.setFocusable(true);
                child.setFocused(f.number == focusedField);
            }
        }

        @Override
        public void autofill(android.util.SparseArray<android.view.autofill.AutofillValue> values) {
            for (int i = 0; i < values.size(); i++) {
                android.view.autofill.AutofillValue v = values.valueAt(i);
                if (v.isText()) {
                    nativeAutofill(values.keyAt(i), v.getTextValue().toString());
                }
            }
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo info) {
            switch (kind) {
                case 1:
                    info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
                    break;
                case 2:
                    info.inputType = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL | InputType.TYPE_NUMBER_FLAG_SIGNED;
                    break;
                case 3:
                    info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS;
                    break;
                case 4:
                    // Sem sugestões: vários teclados ignoram só o NO_SUGGESTIONS; com a
                    // variação de senha visível todos desligam a faixa e a correção.
                    info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD;
                    break;
                default:
                    info.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
            }
            info.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_DONE;
            info.initialSelStart = 0;
            info.initialSelEnd = 0;
            info.contentMimeTypes = images;
            // Começa vazia: o texto do campo chega em seguida, pelo syncInput. Pedido aqui porque o
            // sistema também cria outra sem o foco mudar (a volta de outro app).
            connection = new Connection(this);
            nativeKey(-1, 0);
            return connection;
        }
    }

    /**
     * Guarda uma cópia do que foi digitado (o teclado consulta para sugerir e corrigir) e
     * manda cada mudança ao aylis como "apaga antes, apaga depois, insere".
     */
    static class Connection extends BaseInputConnection {
        /** Os modificadores apertados que chegaram como tecla própria (o Shift antes da letra). */
        private int held;
        private final InputView view;
        /** Quantas edições e teclas já foram ao aylis (de todas as conexões). */
        static int edits;
        /** A cópia é a do campo, com a mesma seleção; falso num controle sem seleção de texto. */
        private boolean mirrored;
        /** Dentro de um lote do teclado: a seleção vai a ele no fim. */
        private int batch;

        private static void edit(int before, int after, String text) {
            edits++;
            nativeEdit(before, after, text);
        }

        private static void key(int code, int meta) {
            edits++;
            nativeKey(code, meta);
        }

        private static void select(int start, int end) {
            edits++;
            nativeSelect(start, end);
        }

        /** A cópia passa a ser o campo, com a seleção dele, e a composição em andamento acaba. */
        void sync() {
            Editable e = getEditable();
            removeComposingSpans(e);
            if (!android.text.TextUtils.equals(e, view.text)) {
                e.replace(0, e.length(), view.text);
            }
            Selection.setSelection(e, Math.min(view.selStart, e.length()), Math.min(view.selEnd, e.length()));
            mirrored = true;
            report();
        }

        /** Diz ao teclado onde o cursor e a composição estão agora. */
        private void report() {
            InputMethodManager imm = (InputMethodManager) view.getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
            if (batch == 0 && imm != null && view.connection == this) {
                Editable e = getEditable();
                imm.updateSelection(view, Selection.getSelectionStart(e), Selection.getSelectionEnd(e), getComposingSpanStart(e), getComposingSpanEnd(e));
            }
        }

        @Override
        public boolean beginBatchEdit() {
            batch++;
            return true;
        }

        @Override
        public boolean endBatchEdit() {
            if (batch > 0) {
                batch--;
            }
            report();
            return batch > 0;
        }

        /** O teclado move o cursor (o deslizar na barra de espaço) ou seleciona: o campo também. */
        @Override
        public boolean setSelection(int start, int end) {
            Editable e = getEditable();
            int a = Selection.getSelectionStart(e);
            int b = Selection.getSelectionEnd(e);
            boolean done = super.setSelection(start, end);
            if (mirrored && (Selection.getSelectionStart(e) != a || Selection.getSelectionEnd(e) != b)) {
                select(Selection.getSelectionStart(e), Selection.getSelectionEnd(e));
            }
            report();
            return done;
        }

        @Override
        public boolean setComposingRegion(int start, int end) {
            boolean done = super.setComposingRegion(start, end);
            report();
            return done;
        }

        @Override
        public boolean finishComposingText() {
            boolean done = super.finishComposingText();
            report();
            return done;
        }

        Connection(InputView view) {
            super(view, true);
            this.view = view;
        }

        /**
         * A figurinha, o GIF ou a imagem do teclado: copiada para o cache do app (o content://
         * dele só vale agora) numa thread, e o campo recebe o caminho.
         */
        @Override
        public boolean commitContent(final android.view.inputmethod.InputContentInfo content, int flags, android.os.Bundle opts) {
            final android.content.ClipDescription description = content.getDescription();
            final Context context = view.getContext();
            String accepted = null;
            for (String type : view.images) {
                if (description.hasMimeType(type)) {
                    // O tipo de verdade: o campo pode aceitar image/* de uma vez.
                    accepted = description.filterMimeTypes(type)[0];
                    break;
                }
            }
            if (accepted == null) {
                return false;
            }
            final boolean granted = (flags & INPUT_CONTENT_GRANT_READ_URI_PERMISSION) != 0;
            if (granted) {
                try {
                    content.requestPermission();
                } catch (Exception e) {
                    return false;
                }
            }
            final String extension = android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(accepted);
            new Thread(new Runnable() {
                @Override
                public void run() {
                    java.io.File dir = new java.io.File(context.getCacheDir(), "keyboard");
                    dir.mkdirs();
                    // As de ontem já foram usadas (o app copia a que quiser guardar).
                    java.io.File[] old = dir.listFiles();
                    long limit = System.currentTimeMillis() - 24L * 3600 * 1000;
                    for (int i = 0; old != null && i < old.length; i++) {
                        if (old[i].lastModified() < limit) {
                            old[i].delete();
                        }
                    }
                    java.io.File to = new java.io.File(dir, java.util.UUID.randomUUID() + "." + (extension == null ? "img" : extension));
                    try (java.io.InputStream in = context.getContentResolver().openInputStream(content.getContentUri());
                         java.io.OutputStream out = new java.io.FileOutputStream(to)) {
                        byte[] buf = new byte[1 << 16];
                        int n;
                        while ((n = in.read(buf)) > 0) {
                            out.write(buf, 0, n);
                        }
                        out.close();
                        nativeKeyboardImage(to.getPath());
                    } catch (Exception e) {
                        android.util.Log.w("aylis", "a imagem do teclado não abriu", e);
                        to.delete();
                    } finally {
                        if (granted) {
                            content.releasePermission();
                        }
                    }
                }
            }, "aylis-keyboard-image").start();
            return true;
        }

        /** O lado do Shift, do Ctrl, do Alt ou da tecla Meta; 0: não é modificador. */
        private static int modifier(int keyCode) {
            switch (keyCode) {
                case KeyEvent.KEYCODE_SHIFT_LEFT:
                    return KeyEvent.META_SHIFT_LEFT_ON;
                case KeyEvent.KEYCODE_SHIFT_RIGHT:
                    return KeyEvent.META_SHIFT_RIGHT_ON;
                case KeyEvent.KEYCODE_CTRL_LEFT:
                    return KeyEvent.META_CTRL_LEFT_ON;
                case KeyEvent.KEYCODE_CTRL_RIGHT:
                    return KeyEvent.META_CTRL_RIGHT_ON;
                case KeyEvent.KEYCODE_ALT_LEFT:
                    return KeyEvent.META_ALT_LEFT_ON;
                case KeyEvent.KEYCODE_ALT_RIGHT:
                    return KeyEvent.META_ALT_RIGHT_ON;
                case KeyEvent.KEYCODE_META_LEFT:
                    return KeyEvent.META_META_LEFT_ON;
                case KeyEvent.KEYCODE_META_RIGHT:
                    return KeyEvent.META_META_RIGHT_ON;
                default:
                    return 0;
            }
        }

        /** O trecho que a próxima edição troca: o texto em composição, ou a seleção. */
        private void replace(CharSequence text) {
            Editable e = getEditable();
            int a = getComposingSpanStart(e);
            int b = getComposingSpanEnd(e);
            if (a < 0 || b < 0) {
                a = Selection.getSelectionStart(e);
                b = Selection.getSelectionEnd(e);
                if (mirrored && a != b) {
                    // O campo tem a mesma seleção: o texto a troca, e apagar é um Backspace só.
                    edit(text.length() == 0 ? 1 : 0, 0, text.toString());
                    return;
                }
            } else if (mirrored && Selection.getSelectionStart(e) != Selection.getSelectionEnd(e)) {
                // As teclas de apagar contam do cursor, sem seleção no caminho.
                select(Selection.getSelectionEnd(e), Selection.getSelectionEnd(e));
            }
            int start = Math.min(a, b);
            int end = Math.max(a, b);
            int cursor = Selection.getSelectionEnd(e);
            if (cursor < 0) {
                cursor = end;
            }
            edit(Math.max(0, cursor - start), Math.max(0, end - cursor), text.toString());
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            replace(text);
            boolean done = super.setComposingText(text, newCursorPosition);
            report();
            return done;
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            replace(text);
            boolean done = super.commitText(text, newCursorPosition);
            report();
            return done;
        }

        /**
         * A sugestão escolhida com o cursor no meio da palavra (Android 14): a classe base troca só
         * a cópia, sem passar pelo commitText. Sem o Override, para compilar com um SDK anterior.
         */
        public boolean replaceText(int start, int end, CharSequence text, int newCursorPosition, android.view.inputmethod.TextAttribute attribute) {
            Editable e = getEditable();
            int a = Math.max(0, Math.min(Math.min(start, end), e.length()));
            int b = Math.max(0, Math.min(Math.max(start, end), e.length()));
            beginBatchEdit();
            finishComposingText();
            if (mirrored) {
                setSelection(a, b);
                commitText(text, newCursorPosition);
            } else {
                // Sem seleção no campo: apaga em volta do cursor.
                int cursor = Math.max(0, Selection.getSelectionEnd(e));
                edit(Math.max(0, cursor - a), Math.max(0, b - cursor), text.toString());
                e.replace(a, b, text);
                Selection.setSelection(e, a + text.length());
            }
            endBatchEdit();
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            Editable e = getEditable();
            int a = Math.min(Selection.getSelectionStart(e), Selection.getSelectionEnd(e));
            int b = Math.max(Selection.getSelectionStart(e), Selection.getSelectionEnd(e));
            if (mirrored && a != b) {
                // Em volta da seleção, que fica: cada lado por vez.
                if (after > 0 && b < e.length()) {
                    select(b, Math.min(e.length(), b + after));
                    edit(1, 0, "");
                }
                int from = Math.max(0, a - before);
                if (from < a) {
                    select(from, a);
                    edit(1, 0, "");
                }
                select(from, from + b - a);
            } else {
                edit(before, after, "");
            }
            boolean done = super.deleteSurroundingText(before, after);
            report();
            return done;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent event) {
            int modifier = modifier(event.getKeyCode());
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                held |= modifier;
            } else if (event.getAction() == KeyEvent.ACTION_UP) {
                held &= ~modifier;
            }
            if (event.getAction() == KeyEvent.ACTION_DOWN) {
                int code = event.getKeyCode();
                // Nem todo teclado repete o Shift no `metaState` da letra: vale também o apertado.
                int meta = KeyEvent.normalizeMetaState(event.getMetaState() | held);
                // O caractere com os modificadores (o Shift, o Caps Lock, o AltGr): sem o
                // `metaState`, Shift+a chegava `a` e Shift+2 chegava `2` (o teclado físico nos
                // campos de senha e sem sugestões, em que o teclado do sistema repassa a tecla crua).
                int ch = event.getUnicodeChar(meta);
                // Com Ctrl ou a tecla Meta é atalho (Ctrl+A, Ctrl+C, Ctrl+V), não texto.
                boolean shortcut = (meta & (KeyEvent.META_CTRL_ON | KeyEvent.META_META_ON)) != 0;
                if (code == KeyEvent.KEYCODE_DEL || code == KeyEvent.KEYCODE_FORWARD_DEL || code == KeyEvent.KEYCODE_ENTER
                        || code == KeyEvent.KEYCODE_TAB || (code >= KeyEvent.KEYCODE_DPAD_UP && code <= KeyEvent.KEYCODE_DPAD_RIGHT)
                        || code == KeyEvent.KEYCODE_MOVE_HOME || code == KeyEvent.KEYCODE_MOVE_END || ch == 0 || shortcut
                        || (ch & KeyCharacterMap.COMBINING_ACCENT) != 0) {
                    key(code, meta);
                } else {
                    String typed = new String(Character.toChars(ch));
                    edit(0, 0, typed);
                    // A cópia acompanha.
                    removeComposingSpans(getEditable());
                    super.commitText(typed, 1);
                    report();
                }
            }
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            key(KeyEvent.KEYCODE_ENTER, 0);
            return true;
        }
    }
}
