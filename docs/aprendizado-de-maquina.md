# Aprendizado de máquina no aparelho

Os componentes da categoria Machine Learning leem códigos, acham rostos e objetos, traduzem, transcrevem e geram texto. Quem faz o trabalho é um provedor. Sem nenhum ligado, vale o ML Kit do Google, no Android e no iPhone: ele é grátis e roda no aparelho, sem mandar a imagem nem o texto para um servidor.

## Os componentes

| Componente | O que faz | ML Kit |
|---|---|---|
| `BarcodeScanner` | lê códigos de barras e QR Code numa imagem | Android e iPhone; nos outros sistemas, em Rust |
| `TextRecognizer` | lê o texto de uma imagem | Android e iPhone (`MlKitOcr`) |
| `FaceDetector` | acha rostos, com olhos, boca, contorno e sorriso | Android e iPhone |
| `ImageLabeler` | diz o que aparece na imagem | Android e iPhone |
| `ObjectDetector` | acha objetos e os segue de um quadro para o outro | Android e iPhone |
| `PoseDetector` | acha os 33 pontos do corpo | Android e iPhone |
| `SelfieSegmenter` | separa a pessoa do fundo | Android e iPhone |
| `InkRecognizer` | lê o que foi escrito à mão, pelos traços | Android e iPhone |
| `LanguageIdentifier` | descobre a língua de um texto | Android e iPhone |
| `Translator` | traduz um texto | Android e iPhone |
| `SmartReply` | sugere respostas para uma conversa (em inglês) | Android e iPhone |
| `EntityExtractor` | acha endereços, datas, telefones e valores num texto | Android e iPhone |
| `FaceMeshDetector` | acha os 468 pontos da malha do rosto | só Android |
| `SubjectSegmenter` | separa cada assunto da imagem (pessoas, animais, objetos) | só Android |
| `DocumentScanner` | abre a tela do Google que digitaliza documentos | só Android |
| `CodeScanner` | abre a tela do Google que lê um código, sem pedir a câmera | só Android |
| `LanguageModel` | responde a um texto ou a uma imagem | só Android, IA generativa |
| `LanguageAgent` | responde usando funções do app | só Android, IA generativa |
| `DecisionModel` | responde a perguntas de sim ou não, de escolha ou de nota | só Android, IA generativa |
| `ImageDescriber` | descreve uma imagem | só Android, IA generativa |
| `TextSummarizer` | resume um texto | só Android, IA generativa |
| `TextProofreader` | corrige um texto | só Android, IA generativa |
| `TextRewriter` | reescreve um texto em outro estilo | só Android, IA generativa |
| `SpeechRecognizer` | transcreve a fala do microfone ou de um arquivo | só Android, IA generativa |
| `SpeechTranslator` | transcreve a fala já traduzida | só Android, IA generativa |
| `SpeechSynthesizer` | lê um texto em voz alta | só Android, IA generativa |
| `TextEmbedder` | transforma um texto ou uma imagem em números, para comparar significados | só Android, IA generativa |

Onde o ML Kit não tem o item, o componente existe e o pedido volta no `on_error`, com o motivo. Um provedor do app resolve esses casos em qualquer plataforma.

## Como usar

O método devolve o número do pedido na hora, e a tela não trava. O resultado chega num evento com o mesmo número, ou no `on_error`.

```rust
use aylis::prelude::*;

pub fn btn_traduzir_click(&mut self, ui: &mut Ui, _sender: ComponentId, _args: &EventArgs) -> Result<()> {
    Translator::translate(ui, self.trdFrase.id, "Bom dia".into());
    Ok(())
}

pub fn trd_frase_translated(&mut self, _ui: &mut Ui, _sender: ComponentId, args: &EventArgs) -> Result<()> {
    if let Some(result) = TranslationResult::from_args(args) {
        self.lblFrase.text = result.text;
    }
    Ok(())
}
```

- `cancel` desiste de um pedido: nenhum evento dele chega mais.
- As posições vêm em pixels da imagem lida.
- O `Translator`, o `InkRecognizer` e o `EntityExtractor` baixam um modelo por língua no primeiro uso. `check_model`, `download_model`, `delete_model` e `models` cuidam deles, e o `on_progress` diz quanto já baixou.

## Códigos de barras em qualquer sistema

No Windows, no Linux, no macOS e no navegador, o `BarcodeScanner` lê com uma biblioteca em Rust, dentro do
app. Não há nada a configurar. Para usar a mesma leitura no Android e no iPhone, sem o ML Kit, ponha um
`RxingProvider` no form e ligue-o em `provider`. Vale para o app que não pode mandar medidas de uso ao
Google.

O ML Kit lê melhor o código torto, borrado ou com pouca luz. A leitura em Rust pede o código mais de frente
e com foco.

Diga em `formats` só os formatos que o app espera. Num quadro de 1280×720, procurar todos leva de 0,2 a
0,4 segundo num computador; procurar só o QR Code ou só o EAN-13, cerca de 0,1 segundo. O leitor acrescenta
1,4 MB ao app.

## Ao vivo, pela câmera

Ligue o `source` a uma `CameraView`, a um `VideoPlayer` ou a um `Image` e ponha `live = true`. O componente lê o quadro mais novo a cada `live_interval`, um pedido por vez: se uma leitura demora, os quadros do meio são pulados. Um erro desliga o `live`, para não repetir a cada quadro.

## Outro provedor

Todo componente tem a propriedade `provider`. Um componente do app que implementa o `MlProvider` toma o lugar do ML Kit, em qualquer plataforma: um serviço na nuvem, uma biblioteca nativa ou um modelo próprio.

```rust
use aylis::prelude::*;
use aylis::core::providers::Provided;
use aylis::ml::{MlAnswer, MlProvider, MlRequest, MlRunner};

#[derive(Default)]
struct MyTranslator;

impl Component for MyTranslator {
    fn class_name(&self) -> &'static str {
        "MyTranslator"
    }
    fn provided(&self) -> Option<Provided<'_>> {
        Some(Provided::Ml(self))
    }
}

impl MlProvider for MyTranslator {
    fn runner(&self) -> MlRunner {
        std::sync::Arc::new(|request, job| match request {
            MlRequest::Translate { text, source, target } => {
                let text = call_my_server(&text, &target, || job.cancelled())?;
                Ok(MlAnswer::Translation { text, source })
            }
            other => Err(other.unsupported()),
        })
    }
}
```

A função roda fora da thread da tela e pode demorar. O `job` manda os pedaços do resultado (`partial`), diz se o pedido foi cancelado e, no `LanguageAgent`, chama as funções do app. Um provedor pode atender só alguns itens e recusar o resto com `unsupported`.

O `TextRecognizer` usa o trait próprio dele, o `OcrProvider`.

## No Android

Publicar e executar baixam as bibliotecas do ML Kit que os forms usam e as põem no app. Só entra o que é usado.

Por padrão os modelos vão dentro do app, que funciona na hora e sem internet. Para um app menor, ponha um `MlKitProvider` num form com `models = play_services`: o Google Play Services baixa os modelos de códigos, rostos, texto, categorias, língua e respostas. O primeiro uso pode esperar esse download, e o aparelho precisa ter os serviços do Google. Os outros itens não têm essa escolha: o `PoseDetector`, por exemplo, leva cerca de 12 MB só de modelos.

O `SubjectSegmenter`, o `DocumentScanner` e o `CodeScanner` sempre dependem dos serviços do Google.

A IA generativa roda no Gemini Nano, que só existe em celulares recentes e escolhidos pelo Google. Antes de oferecer o recurso, chame `check_model`: `unavailable` quer dizer que o aparelho não tem. Essas bibliotecas ainda estão em versão de teste, e o Google pode mudá-las.

## No iPhone

- O ML Kit pede o iOS 15.5. O app que usa um destes componentes passa a exigir essa versão; os outros continuam no iOS 14.
- A publicação é num Mac, como a de qualquer app para iPhone. As bibliotecas são baixadas na primeira vez.
- O simulador dos Macs com Apple Silicon não tem o ML Kit. O app abre nele, a publicação avisa, e os componentes respondem com erro. Para testar, use um iPhone.

## Privacidade e termos

A imagem, o texto e a fala ficam no aparelho. O ML Kit manda ao Google medidas de uso, como o modelo do aparelho, o tempo de cada leitura e um identificador da instalação. Declare isso na seção de segurança dos dados da Play Store e na de privacidade da App Store:

- [o que o ML Kit coleta no Android](https://developers.google.com/ml-kit/android-data-disclosure);
- [o que o ML Kit coleta no iPhone](https://developers.google.com/ml-kit/ios-data-disclosure);
- [os termos do ML Kit](https://developers.google.com/ml-kit/terms), com regras a mais para a IA generativa.

Um provedor do app segue as regras dele: se manda a imagem para um servidor, a política de privacidade do app tem de dizer.
