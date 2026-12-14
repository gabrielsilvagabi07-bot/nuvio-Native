# Nuvio Native 0.3.9 para LG webOS

O pacote usa a identidade estável `com.nuvionative.app` e pode atualizar a instalação 0.3.8. A reprodução no aparelho ainda precisa de validação. Recursos do TMDB que exigem chave própria ficam sujeitos à configuração.

## Código-fonte

A base é [Rofocale11/nuvio-native em 1b00e806a](https://github.com/Rofocale11/nuvio-native/tree/1b00e806a77d60ca13e2f87659e9a013f95ed1e5). Aplique `nuvio-native-0.3.9-source.patch` sobre essa revisão. Os scripts `ci/build-ffmpeg.sh` e `ci/dependencies.json` identificam a configuração e a origem de `ffmpeg-9.1.tar.xz`. O motor de torrents usa a biblioteca do [pacote v0.1.4 do Rofocale11](https://github.com/Rofocale11/nuvio-native/releases/tag/v0.1.4).

O pacote foi gerado com `make RELEASE=1 FLAVOR=stable ipk`. O compilador GCC 12 para ARM usou o sysroot do SDK, ABI softfp e NEON, e o executável principal foi vinculado com `-no-pie`.
