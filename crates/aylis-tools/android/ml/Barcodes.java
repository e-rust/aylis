// Gerado pelo Aylis: a leitura de códigos de barras (o BarcodeScanner).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.barcode.BarcodeScanner;
import com.google.mlkit.vision.barcode.BarcodeScannerOptions;
import com.google.mlkit.vision.barcode.BarcodeScanning;
import com.google.mlkit.vision.barcode.common.Barcode;
import com.google.mlkit.vision.common.InputImage;
import org.json.JSONArray;
import org.json.JSONObject;

public final class Barcodes implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        final int[] formats = Codes.formats(call.request.optJSONArray("formats"));
        BarcodeScanner scanner = Clients.get(call, "Barcodes", new Clients.Maker<BarcodeScanner>() {
            @Override
            public BarcodeScanner make() {
                return BarcodeScanning.getClient(new BarcodeScannerOptions.Builder().setBarcodeFormats(formats[0], java.util.Arrays.copyOfRange(formats, 1, formats.length)).build());
            }
        });
        if (Config.PLAY) {
            Modules.ensure(call, "Barcodes", scanner);
        }
        JSONArray list = new JSONArray();
        for (Barcode b : Tasks.await(scanner.process(InputImage.fromBitmap(call.images.get(0), 0)))) {
            list.put(Codes.json(b));
        }
        return new JSONObject().put("items", list);
    }
}
