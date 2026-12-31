// Gerado pelo Aylis: a malha do rosto (o FaceMeshDetector).
package dev.aylis.ml;

import com.google.android.gms.tasks.Tasks;
import com.google.mlkit.vision.common.InputImage;
import com.google.mlkit.vision.common.Triangle;
import com.google.mlkit.vision.facemesh.FaceMeshDetection;
import com.google.mlkit.vision.facemesh.FaceMeshDetector;
import com.google.mlkit.vision.facemesh.FaceMeshPoint;
import org.json.JSONArray;
import org.json.JSONObject;

public final class FaceMesh implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        FaceMeshDetector detector = Clients.get(call, "FaceMesh", new Clients.Maker<FaceMeshDetector>() {
            @Override
            public FaceMeshDetector make() {
                return FaceMeshDetection.getClient();
            }
        });
        JSONArray list = new JSONArray();
        for (com.google.mlkit.vision.facemesh.FaceMesh mesh : Tasks.await(detector.process(InputImage.fromBitmap(call.images.get(0), 0)))) {
            JSONArray points = new JSONArray();
            for (FaceMeshPoint p : mesh.getAllPoints()) {
                points.put(Call.point(p.getPosition().getX(), p.getPosition().getY()).put("z", p.getPosition().getZ()));
            }
            JSONArray triangles = new JSONArray();
            for (Triangle<FaceMeshPoint> t : mesh.getAllTriangles()) {
                for (FaceMeshPoint p : t.getAllPoints()) {
                    triangles.put(p.getIndex());
                }
            }
            list.put(Call.rect(new JSONObject().put("points", points).put("triangles", triangles), mesh.getBoundingBox()));
        }
        return new JSONObject().put("items", list);
    }
}
