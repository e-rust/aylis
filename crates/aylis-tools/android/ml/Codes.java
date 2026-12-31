// Gerado pelo Aylis: um código de barras em JSON (o BarcodeScanner e o CodeScanner).
package dev.aylis.ml;

import com.google.mlkit.vision.barcode.common.Barcode;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class Codes {
    private Codes() {}

    private static final String[] FORMATS = {"code128", "code39", "code93", "codabar", "data_matrix", "ean13", "ean8", "itf", "qr", "upc_a", "upc_e", "pdf417", "aztec"};

    private static int code(String format) {
        for (int i = 0; i < FORMATS.length; i++) {
            if (FORMATS[i].equals(format)) {
                return 1 << i;
            }
        }
        return Barcode.FORMAT_ALL_FORMATS;
    }

    private static String name(int format) {
        for (int i = 0; i < FORMATS.length; i++) {
            if (format == 1 << i) {
                return FORMATS[i];
            }
        }
        return "";
    }

    private static String kind(int type) {
        switch (type) {
            case Barcode.TYPE_CONTACT_INFO: return "contact";
            case Barcode.TYPE_EMAIL: return "email";
            case Barcode.TYPE_ISBN: return "isbn";
            case Barcode.TYPE_PHONE: return "phone";
            case Barcode.TYPE_PRODUCT: return "product";
            case Barcode.TYPE_SMS: return "sms";
            case Barcode.TYPE_URL: return "url";
            case Barcode.TYPE_WIFI: return "wifi";
            case Barcode.TYPE_GEO: return "geo";
            case Barcode.TYPE_CALENDAR_EVENT: return "calendar_event";
            case Barcode.TYPE_DRIVER_LICENSE: return "driver_license";
            default: return "text";
        }
    }

    static JSONObject json(Barcode b) throws Exception {
        JSONObject o = new JSONObject();
        o.put("format", name(b.getFormat())).put("kind", kind(b.getValueType()));
        o.put("text", b.getRawValue() == null ? "" : b.getRawValue());
        o.put("display_text", b.getDisplayValue() == null ? "" : b.getDisplayValue());
        o.put("corners", Call.points(b.getCornerPoints()));
        return Call.rect(o, b.getBoundingBox());
    }

    /** Os formatos pedidos (nenhum: todos), o primeiro à parte. */
    static int[] formats(JSONArray wanted) throws JSONException {
        if (wanted == null || wanted.length() == 0) {
            return new int[] {Barcode.FORMAT_ALL_FORMATS};
        }
        int[] out = new int[wanted.length()];
        for (int i = 0; i < out.length; i++) {
            out[i] = code(wanted.getString(i));
        }
        return out;
    }
}
