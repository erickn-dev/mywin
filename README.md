# MyWin

Personaliza o Windows 11 com pixel art: wallpaper animado, barra de tarefas, widgets e uma notch no topo da tela que abre no que você precisa.

![Área de trabalho do MyWin no tema Sertão](docs/capa.png)

**[Baixar o MyWin.exe](https://github.com/erickn-dev/mywin/releases/latest/download/MyWin.exe)** · [Site](https://mywin.souerick.com)

## O que tem

- **9 temas em pixel art**, com wallpaper animado ou parado e cores que você pode mudar.
- **Barra de tarefas própria:** flutuante ou inteira, três alturas, cinco estilos de ícone.
- **Notch:** música, notificações, volume por app e saída de som, arquivos, textos e imagens copiados e lembretes. Ela aprende qual aba você costuma querer, e isso fica só no seu PC.
- **Widgets:** relógio, clima com chance de chuva e as próximas 12 horas, uso do PC, notícias, finanças, tarefas, jogos recentes, agenda, foco, notas e baterias.
- **Lançador rápido:** `Alt + Espaço` acha apps, jogos e arquivos, e faz contas.
- **Modo jogo:** com um jogo na frente, pausa o wallpaper e as buscas na internet e segura os avisos.
- **Gravação de tela** em MP4, com o som do PC: `Ctrl + Alt + R`. O microfone não é gravado.
- **Arranjos de janelas:** salve os programas abertos e o lugar de cada um, e refaça tudo com um clique.
- **Bichinho em pixel art** que passeia em cima da barra. Vem desligado; ligue em **Extras**.
- **Margem e borda** nas janelas maximizadas.

## Como usar

1. Baixe o `MyWin.exe` e abra. Não precisa instalar.
2. Para mudar o visual, clique com o botão direito na barra e escolha **Personalizar...**
3. Para sair, abra **Geral** e clique em **Fechar o MyWin**. A barra e o wallpaper do Windows voltam.

O programa ainda não tem assinatura digital, então o Windows pode avisar que não reconhece o editor. O código está todo aqui, e cada versão traz o SHA-256 do arquivo para você conferir.

## Antes de baixar

- O MyWin é novo e foi testado em um único PC, com Windows 11 e um monitor. A gravação de tela, a troca de saída de som e os arranjos de janelas ainda foram pouco testados.
- Clima, notícias e cotações usam a internet (Open-Meteo, G1, BBC, Google Notícias e AwesomeAPI). Algumas vezes por dia, o app também consulta o GitHub para avisar de versão nova; nada é baixado sozinho, e dá para desligar em **Geral**. O resto funciona sem conexão.
- As configurações ficam em `%APPDATA%\MyWin`, junto com suas notas e os textos copiados que você fixar. O restante dos copiados fica só na memória.

## Compilar

Precisa do Rust no toolchain `stable-x86_64-pc-windows-gnu`. Não usa Visual Studio.

```sh
cargo build --release
python recursos/icone.py target/release/mywin.exe 0.2.1   # opcional: ícone e versão (precisa do Pillow)
```

`cargo build --release --features dev` liga o registro de foco e as mensagens usadas nos testes.

## Licença

[MIT](LICENSE)
