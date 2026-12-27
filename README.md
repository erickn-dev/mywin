# MyWin

Personaliza o Windows 11 com pixel art: wallpaper animado, barra de tarefas, widgets e uma notch no topo da tela que abre no que você precisa.

![Área de trabalho do MyWin no tema Sertão](docs/capa.png)

**[Baixar o MyWin.exe](https://github.com/erickn-dev/mywin/releases/latest/download/MyWin.exe)** · [Site](https://mywin.souerick.com)

## O que tem

- **9 temas em pixel art**, com wallpaper animado ou parado e cores que você pode mudar.
- **Barra de tarefas própria:** flutuante ou inteira, três alturas, cinco estilos de ícone.
- **Notch:** música, notificações, volume por app, arquivos, textos e prints copiados e lembretes. Ela aprende qual aba você costuma querer, e isso fica só no seu PC.
- **Widgets:** relógio, clima, uso do PC, notícias, finanças e tarefas.
- **Margem e borda** nas janelas maximizadas.

## Como usar

1. Baixe o `MyWin.exe` e abra. Não precisa instalar.
2. Para mudar o visual, clique com o botão direito na barra e escolha **Personalizar...**
3. Para sair, abra **Geral** e clique em **Fechar o MyWin**. A barra e o wallpaper do Windows voltam.

O programa ainda não tem assinatura digital, então o Windows pode avisar que não reconhece o editor. O código está todo aqui, e cada versão traz o SHA-256 do arquivo para você conferir.

## Antes de baixar

- Esta é a primeira versão pública. Foi testada em um único PC, com Windows 11 e um monitor.
- Clima, notícias e cotações usam a internet (Open-Meteo, G1, BBC, Google Notícias e AwesomeAPI). O resto funciona sem conexão.
- As configurações ficam em `%APPDATA%\MyWin`.

## Compilar

Precisa do Rust no toolchain `stable-x86_64-pc-windows-gnu`. Não usa Visual Studio.

```sh
cargo build --release
python recursos/icone.py target/release/mywin.exe 0.1.0   # opcional: ícone e versão (precisa do Pillow)
```

`cargo build --release --features dev` liga o registro de foco e as mensagens usadas nos testes.

## Licença

[MIT](LICENSE)
