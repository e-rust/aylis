// Gerado pelo Aylis: um pedido ao ML Kit, feito pelo aylis-providers (src/ml/android.rs).
package dev.aylis.ml;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.graphics.Point;
import android.graphics.Rect;
import android.media.ExifInterface;
import java.io.ByteArrayInputStream;
import java.nio.ByteBuffer;
import java.nio.FloatBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.LinkedBlockingQueue;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Cada item do ML Kit é uma classe deste pacote com o Item: recebe o pedido em JSON (e as
 * imagens) e devolve o resultado em JSON. O Rust chama open, image e start, e lê com next as
 * respostas: as parciais ("partial"), o progresso ("progress") e, no fim, "result" ou "error".
 */
public final class Call implements Runnable {
    public interface Item {
        JSONObject run(Call call) throws Exception;
    }

    public final Activity activity;
    public final JSONObject request;
    public final List<Bitmap> images = new ArrayList<Bitmap>();
    /** O que não cabe em JSON (a máscara de uma segmentação), lido pelo Rust depois do fim. */
    public volatile byte[] blob;
    /** Parar de ouvir (o microfone): cada item de fala põe aqui o que fazer. */
    public volatile Runnable onFinish;
    private final LinkedBlockingQueue<String> replies = new LinkedBlockingQueue<String>();
    private final Item item;
    private final LinkedBlockingQueue<String> answers = new LinkedBlockingQueue<String>();
    private volatile Thread worker;
    private volatile boolean cancelled;

    private Call(Activity activity, Item item, JSONObject request) {
        this.activity = activity;
        this.item = item;
        this.request = request;
    }

    public static Call open(Activity activity, String item, String request) throws Exception {
        Class<?> type = Class.forName("dev.aylis.ml." + item, true, Call.class.getClassLoader());
        return new Call(activity, (Item) type.getDeclaredConstructor().newInstance(), new JSONObject(request));
    }

    /** Uma imagem: os pixels RGBA (width x height) ou, com width 0, o arquivo (PNG, JPEG...). */
    public void image(byte[] data, int width, int height) throws Exception {
        Bitmap bitmap;
        if (width == 0) {
            bitmap = BitmapFactory.decodeByteArray(data, 0, data.length);
            if (bitmap == null) {
                throw new IllegalArgumentException("formato de imagem não reconhecido");
            }
            bitmap = upright(bitmap, data);
        } else {
            bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
            bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(data));
        }
        images.add(bitmap);
    }

    /** A foto como ela aparece: o celular grava deitada e anota o giro no EXIF. */
    private static Bitmap upright(Bitmap bitmap, byte[] data) {
        int turn = 0;
        try {
            int o = new ExifInterface(new ByteArrayInputStream(data)).getAttributeInt(ExifInterface.TAG_ORIENTATION, 1);
            turn = o == ExifInterface.ORIENTATION_ROTATE_90 ? 90 : o == ExifInterface.ORIENTATION_ROTATE_180 ? 180 : o == ExifInterface.ORIENTATION_ROTATE_270 ? 270 : 0;
        } catch (java.io.IOException e) {
            return bitmap;
        }
        if (turn == 0) {
            return bitmap;
        }
        Matrix m = new Matrix();
        m.postRotate(turn);
        return Bitmap.createBitmap(bitmap, 0, 0, bitmap.getWidth(), bitmap.getHeight(), m, true);
    }

    public void start() {
        worker = new Thread(this, "aylis-ml");
        worker.start();
    }

    @Override
    public void run() {
        String answer;
        try {
            JSONObject result = item.run(this);
            answer = new JSONObject().put("result", result == null ? new JSONObject() : result).toString();
        } catch (Throwable e) {
            answer = error(e);
        }
        answers.add(answer);
    }

    private String error(Throwable e) {
        while (e instanceof ExecutionException && e.getCause() != null) {
            e = e.getCause();
        }
        String message = cancelled || e instanceof InterruptedException ? "cancelado" : e.getMessage();
        if (message == null || message.isEmpty()) {
            message = e.getClass().getName();
        }
        return "{\"error\":" + JSONObject.quote(message) + "}";
    }

    /** A próxima resposta; espera por ela. */
    public String next() throws InterruptedException {
        return answers.take();
    }

    public void cancel() {
        cancelled = true;
        Thread t = worker;
        if (t != null) {
            t.interrupt();
        }
    }

    /** O usuário mandou parar: o que já foi reconhecido vira o resultado. */
    public void finish() {
        Runnable r = onFinish;
        if (r != null) {
            r.run();
        }
    }

    public byte[] takeBlob() {
        byte[] b = blob;
        blob = null;
        return b;
    }

    /** Uma função do app (o agente): espera o resultado ({"result":...} ou {"error":...}). */
    public JSONObject ask(String name, JSONObject arguments) throws Exception {
        answers.add(new JSONObject().put("call", name).put("arguments", arguments.toString()).toString());
        return new JSONObject(replies.take());
    }

    public void answer(String text) {
        replies.add(text);
    }

    public boolean cancelled() {
        return cancelled;
    }

    /** Um pedaço do resultado, antes do fim. */
    public void partial(String text) {
        answers.add("{\"partial\":" + JSONObject.quote(text) + "}");
    }

    /** Uma frase da fala que não muda mais. */
    public void sentence(String text) {
        answers.add("{\"sentence\":" + JSONObject.quote(text) + "}");
    }

    /** O volume do microfone, de 0 a 1. */
    public void level(double level) {
        answers.add("{\"level\":" + Math.max(0, Math.min(1, level)) + "}");
    }

    /** Quanto do modelo já foi baixado (total 0: não se sabe). */
    public void progress(long done, long total) {
        answers.add("{\"progress\":[" + done + "," + total + "]}");
    }

    /** O recorte: o RGBA de `image` seguido da máscara (a confiança de 0 a 1 de cada pixel). */
    public JSONObject cutout(Bitmap image, FloatBuffer mask) throws JSONException {
        int w = image.getWidth();
        int h = image.getHeight();
        if (image.getConfig() != Bitmap.Config.ARGB_8888) {
            image = image.copy(Bitmap.Config.ARGB_8888, false);
        }
        byte[] out = new byte[w * h * 5];
        image.copyPixelsToBuffer(ByteBuffer.wrap(out, 0, w * h * 4));
        for (int i = w * h * 4; i < out.length; i++) {
            out[i] = (byte) Math.round(mask.get() * 255);
        }
        blob = out;
        return new JSONObject().put("width", w).put("height", h);
    }

    public static JSONObject point(float x, float y) throws JSONException {
        return new JSONObject().put("x", x).put("y", y);
    }

    public static JSONArray points(Point[] points) throws JSONException {
        JSONArray list = new JSONArray();
        if (points != null) {
            for (Point p : points) {
                list.put(point(p.x, p.y));
            }
        }
        return list;
    }

    /** O retângulo de uma detecção no próprio objeto (x, y, width, height). */
    public static JSONObject rect(JSONObject target, Rect r) throws JSONException {
        if (r != null) {
            target.put("x", r.left).put("y", r.top).put("width", r.width()).put("height", r.height());
        }
        return target;
    }
}
