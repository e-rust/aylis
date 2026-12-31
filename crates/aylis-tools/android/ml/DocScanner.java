// Gerado pelo Aylis: a tela de digitalizar documentos (o DocumentScanner).
package dev.aylis.ml;

import android.app.Activity;
import android.content.Intent;
import android.content.IntentSender;
import android.net.Uri;
import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.documentscanner.GmsDocumentScanner;
import com.google.mlkit.vision.documentscanner.GmsDocumentScannerOptions;
import com.google.mlkit.vision.documentscanner.GmsDocumentScanning;
import com.google.mlkit.vision.documentscanner.GmsDocumentScanningResult;
import dev.aylis.AylisActivity;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.LinkedBlockingQueue;
import org.json.JSONArray;
import org.json.JSONObject;

public final class DocScanner implements Call.Item {
    /** A cópia no cache do app: o endereço que a tela devolve só vale por um tempo. */
    private static String copy(Call call, Uri uri, String name) throws Exception {
        File dir = new File(call.activity.getCacheDir(), "documents");
        dir.mkdirs();
        File file = new File(dir, name);
        try (InputStream in = call.activity.getContentResolver().openInputStream(uri); OutputStream out = new FileOutputStream(file)) {
            byte[] buffer = new byte[65536];
            for (int n = in.read(buffer); n > 0; n = in.read(buffer)) {
                out.write(buffer, 0, n);
            }
        }
        return file.getAbsolutePath();
    }

    @Override
    public JSONObject run(Call call) throws Exception {
        JSONObject r = call.request;
        String mode = r.optString("mode");
        GmsDocumentScannerOptions.Builder o = new GmsDocumentScannerOptions.Builder().setGalleryImportAllowed(r.optBoolean("gallery"));
        o.setScannerMode(mode.equals("base") ? GmsDocumentScannerOptions.SCANNER_MODE_BASE : mode.equals("filter") ? GmsDocumentScannerOptions.SCANNER_MODE_BASE_WITH_FILTER : GmsDocumentScannerOptions.SCANNER_MODE_FULL);
        if (r.optInt("max_pages") > 0) {
            o.setPageLimit(r.optInt("max_pages"));
        }
        if (r.optBoolean("pdf")) {
            o.setResultFormats(GmsDocumentScannerOptions.RESULT_FORMAT_JPEG, GmsDocumentScannerOptions.RESULT_FORMAT_PDF);
        } else {
            o.setResultFormats(GmsDocumentScannerOptions.RESULT_FORMAT_JPEG);
        }
        GmsDocumentScanner scanner = GmsDocumentScanning.getClient(o.build());
        Modules.ensure(call, "DocScanner", scanner);
        IntentSender sender = Tasks.await(scanner.getStartScanIntent(call.activity));
        final LinkedBlockingQueue<Object> answer = new LinkedBlockingQueue<Object>();
        ((AylisActivity) call.activity).startForResult(sender, new AylisActivity.ResultListener() {
            @Override
            public void onResult(int result, Intent data) {
                GmsDocumentScanningResult d = result == Activity.RESULT_OK ? GmsDocumentScanningResult.fromActivityResultIntent(data) : null;
                answer.add(d == null ? Boolean.FALSE : d);
            }
        });
        Object got = answer.take();
        JSONArray pages = new JSONArray();
        String pdf = "";
        if (got instanceof GmsDocumentScanningResult) {
            GmsDocumentScanningResult d = (GmsDocumentScanningResult) got;
            String stamp = Long.toString(System.currentTimeMillis());
            if (d.getPages() != null) {
                for (GmsDocumentScanningResult.Page p : d.getPages()) {
                    pages.put(copy(call, p.getImageUri(), stamp + "-" + (pages.length() + 1) + ".jpg"));
                }
            }
            if (d.getPdf() != null) {
                pdf = copy(call, d.getPdf().getUri(), stamp + ".pdf");
            }
        }
        return new JSONObject().put("pages", pages).put("pdf", pdf);
    }
}
