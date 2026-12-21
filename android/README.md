# Nuvio Native Android 0.3.9-android.1

APK de teste para Android 7.0 ou superior. O launcher de celular e o de Android TV abrem a mesma atividade. A interface Android é própria. O classificador, os modelos e a leitura tolerante das respostas de fontes vêm de rust-modules/stremio. Os ícones de navegação brancos vêm de assets/icons.

## Teste no aparelho

1. Instale o APK e abra o Nuvio Native. A busca e as fileiras padrão usam o Cinemeta pela internet.
2. Em **…**, escolha **Instalar complemento** e cole a URL do manifesto de um complemento Stremio de confiança. O catálogo padrão fornece metadados. Para assistir, é preciso uma fonte que entregue links HTTP ou HTTPS reproduzíveis pelo aparelho.
3. Abra um filme ou episódio, toque em **Assistir** e escolha uma fonte. Voltar permite trocar de fonte. Em vídeo, toque na imagem para mostrar os controles. No controle remoto, use o direcional e OK. A seta para cima mostra as opções de áudio e legendas internas.
4. Também é possível testar com **… → Abrir arquivo do aparelho** ou **Abrir link de vídeo**. As configurações e os perfis são locais. Endereços de complementos podem conter dados de acesso e ficam nas preferências privadas do aplicativo. Prefira HTTPS.

## Compilação em Linux x86_64

Use JDK 21, zip, Android SDK 35, Build Tools 35.0.0, NDK r27d e rustup. Defina ANDROID_HOME e ANDROID_NDK_HOME. BUILD_TOOLS e ANDROID_JAR permitem substituir os caminhos padrão do SDK.

```sh
cd android/native
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
cargo test --locked
cd ..
./build.sh
```

O script gera build/Nuvio-Native.apk com chave de teste em ~/.android/nuvio-debug.keystore. Para atualizar uma instalação existente, preserve essa chave local. Não use a chave de teste para publicação.

## Cobertura

Os testes do port usaram emuladores Android 7.1 e 11, um complemento HTTP local com 200 fontes simuladas e vídeo H.264/AAC de teste. Os dados simulados não são distribuídos no APK. A rede de desenvolvimento bloqueou o Cinemeta. Teste o acesso no dispositivo.

A versão ainda não inclui login e sincronização Nuvio, reprodução de torrents, todos os ajustes e gestos da TV, nem o renderizador de vidro original. O efeito atual amostra o fundo e aplica transparência e desfoque. A reprodução usa o player do sistema. HDR, Dolby Vision, Atmos, legendas e codecs dependem do dispositivo. O suporte em hardware real ainda precisa de validação.

Na validação em Android 7.1 x86, o decodificador H.264 do processo media.codec falhou com SIGILL. Um segundo MP4 em MPEG-4 Part 2 com AAC reproduziu na mesma instalação. O teste de H.264 no Android 11 ocorreu antes de integrar o classificador Rust. A compilação com Rust foi instalada e testada no Android 7.1.
