// Gerado pelo Aylis: a descrição de uma imagem (o ImageDescriber).
package dev.aylis.ml;

import com.google.mlkit.genai.common.DownloadCallback;
import com.google.mlkit.genai.imagedescription.ImageDescriber;
import com.google.mlkit.genai.imagedescription.ImageDescriberOptions;
import com.google.mlkit.genai.imagedescription.ImageDescription;
import com.google.mlkit.genai.imagedescription.ImageDescriptionRequest;
import org.json.JSONObject;

public final class Describe implements Call.Item {
    @Override
    public JSONObject run(Call call) throws Exception {
        final ImageDescriber client = ImageDescription.getClient(ImageDescriberOptions.builder(call.activity).build());
        try {
            JSONObject answer = GenAi.model(call, new GenAi.Feature() {
                @Override
                public int status() throws Exception {
                    return GenAi.wait(client.checkFeatureStatus());
                }

                @Override
                public void download(DownloadCallback progress) throws Exception {
                    GenAi.wait(client.downloadFeature(progress));
                }
            });
            if (answer != null) {
                return answer;
            }
            ImageDescriptionRequest request = ImageDescriptionRequest.builder(call.images.get(0)).build();
            return new JSONObject().put("text", GenAi.wait(client.runInference(request, GenAi.partial(call))).getDescription());
        } finally {
            client.close();
        }
    }
}
