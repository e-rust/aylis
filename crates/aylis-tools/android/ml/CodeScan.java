// Gerado pelo Aylis: a tela do Google para ler um código (o CodeScanner).
package dev.aylis.ml;

import com.google.android.gms.common.api.ApiException;
import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.common.MlKitException;
import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.codescanner.GmsBarcodeScanner;
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions;
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning;
import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import org.json.JSONArray;
import org.json.JSONObject;

public final class CodeScan implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        GmsBarcodeScannerOptions.Builder o = new GmsBarcodeScannerOptions.Builder();
        int[] formats = Codes.formats(call.request.optJSONArray("formats"));
        o.setBarcodeFormats(formats[0], java.util.Arrays.copyOfRange(formats, 1, formats.length));
        if (call.request.optBoolean("auto_zoom")) {
            o.enableAutoZoom();
        }
        if (call.request.optBoolean("manual_input")) {
            o.allowManualInput();
        }
        GmsBarcodeScanner scanner = GmsBarcodeScanning.getClient(call.activity, o.build());
        Modules.ensure(call, "CodeScan", scanner);
        JSONArray list = new JSONArray();
        try {
            Barcode code = Tasks.await(scanner.startScan());
            if (code != null) {
                list.put(Codes.json(code));
            }
        } catch (CancellationException e) {
            // O usuário voltou sem ler.
        } catch (ExecutionException e) {
            boolean gaveUp = e.getCause() instanceof MlKitException && ((MlKitException) e.getCause()).getErrorCode() == MlKitException.CODE_SCANNER_CANCELLED;
            if (!gaveUp) {
                throw e;
            }
        }
        return new JSONObject().put("items", list);
    }
}
