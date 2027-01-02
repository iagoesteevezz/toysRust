<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.it.md">Italiano</a> ·
  <b>Português (Brasil)</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<img alt="ToysRust: Os utilitários do PowerToys, reescritos em Rust para usar uma fração da memória." src="cover.webp" width="100%">

<p align="center">
  <b>Os utilitários do PowerToys, reescritos em Rust para usar uma fração da memória.</b><br>
  44 utilitários, os mesmos arquivos de configuração e os mesmos atalhos, em um único processo pequeno.<br>
  Feche o PowerToys, abra o ToysRust e continue de onde parou.
</p>

<table align="center">
  <tr>
    <td align="center" width="25%"><h3>3,6 MB</h3>de memória com 15 utilitários ativos<br><sub>PowerToys: 254 MB</sub></td>
    <td align="center" width="25%"><h3>1</h3>processo em segundo plano<br><sub>PowerToys: 4 na medição</sub></td>
    <td align="center" width="25%"><h3>9 MB</h3>em disco<br><sub>PowerToys: 1.062 MB</sub></td>
    <td align="center" width="25%"><h3>44</h3>utilitários<br><sub>em 17 idiomas</sub></td>
  </tr>
</table>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/iagoesteevezz/toysRust?label=version&labelColor=232326&color=f2742e"></a>
  <a href="https://github.com/iagoesteevezz/toysRust/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/iagoesteevezz/toysRust/total?labelColor=232326&color=3d3d44"></a>
  <img alt="Windows 11 x64 and ARM64" src="https://img.shields.io/badge/Windows_11-x64_|_ARM64-3d3d44?labelColor=232326">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written_in-Rust-3d3d44?labelColor=232326&logo=rust">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Every release is scanned on VirusTotal: the reports are at the end of its notes" src="https://img.shields.io/badge/VirusTotal-every_release_scanned-3d3d44?labelColor=232326"></a>
  <a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/license-MIT-3d3d44?labelColor=232326"></a>
  <a href="https://rustyard.store/apps/toysrust/"><img alt="Listed on Rustyard" src="https://rustyard.store/badge.svg"></a>
</p>

<p align="center">
  <a href="https://github.com/iagoesteevezz/toysRust/releases/latest"><img alt="Baixar para Windows" src="https://img.shields.io/badge/Baixar_para_Windows-F2742E?style=for-the-badge&logoColor=white"></a>
  <br>
  <a href="https://toysrust.iagoestevez.com/?lang=pt-BR"><img alt="Website" src="https://img.shields.io/badge/Website-F2742E?style=flat-square"></a>
  <a href="https://github.com/sponsors/iagoesteevezz"><img alt="Sponsor on GitHub" src="https://img.shields.io/badge/Sponsor-EA4AAA?style=flat-square&logo=githubsponsors&logoColor=white"></a>
  <a href="https://buymeacoffee.com/iagoestevez"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy_me_a_coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black"></a>
  <br>
  <sub>O ToysRust é gratuito. Se ele for útil para você, apoie o desenvolvimento.</sub>
</p>

<table align="center">
  <tr>
    <td align="center" width="33%"><a href="tour.webp"><img alt="Um passeio pelas configurações" src="tour.webp" width="100%"></a><br><sub>Um passeio pelas configurações</sub></td>
    <td align="center" width="33%"><a href="launcher.webp"><img alt="Command Palette enquanto você digita" src="launcher.webp" width="100%"></a><br><sub>Command Palette enquanto você digita</sub></td>
    <td align="center" width="33%"><a href="welcome.webp"><img alt="O guia de boas-vindas" src="welcome.webp" width="100%"></a><br><sub>O guia de boas-vindas</sub></td>
  </tr>
</table>

> [!WARNING]
> **O Windows pode avisar ao abrir.** Com programas novos, o SmartScreen pode mostrar “O Windows protegeu o seu PC”. Escolha **Mais informações › Executar assim mesmo** se você o baixou desta página.

> [!IMPORTANT]
> **Baixe o ToysRust somente nas [Releases](https://github.com/iagoesteevezz/toysRust/releases) deste repositório.** O GitHub mostra o SHA-256 ao lado de cada arquivo. Cada versão passa pelo VirusTotal: os relatórios ficam no fim das notas. A cópia instalada também se atualiza por lá.

<table>
  <tr>
    <td width="33%" valign="top"><b>Leve</b><br>Um utilitário desativado não existe: sem memória, sem hooks, sem janelas. Cada janela devolve tudo o que usava quando você a fecha.</td>
    <td width="33%" valign="top"><b>Substituto direto</b><br>Lê e grava as mesmas configurações do PowerToys. Suas zonas, atalhos e teclas remapeadas estão lá desde o primeiro minuto, e continuam se você voltar.</td>
    <td width="33%" valign="top"><b>Gratuito e privado</b><br>Sem conta, sem anúncios, sem telemetria. A cópia instalada pergunta ao GitHub uma vez por dia e ao abrir as configurações se há versão nova. Licença MIT.</td>
  </tr>
</table>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="home-dark.webp">
  <img alt="A janela de configurações. Ela segue o tema claro ou escuro do Windows." src="home-light.webp" width="100%">
</picture>

<sub>A janela de configurações. Ela segue o tema claro ou escuro do Windows.</sub>

## O quanto é leve

<img alt="Memória em repouso com os mesmos três utilitários: ToysRust 2,6 MB; PowerToys programa principal 5,1 MB, Awake 15,7 MB, Always On Top 18,6 MB, Color Picker 100,9 MB, Quick Access 113,2 MB" src="compare-memory.webp" width="100%">

Com os mesmos três utilitários ativos, o ToysRust usa **2,6 MB de memória privada** e o PowerToys 253,5 MB, em cinco processos. Com 15 utilitários ativos, o ToysRust usa 3,6 MB. No processador não há diferença real: em repouso, os dois ficam praticamente em zero.

<img alt="Tamanho em disco: ToysRust 9 MB, PowerToys 1.062 MB" src="compare-disk.webp" width="100%">

<details>
<summary><b>Todas as medições e como foram feitas</b></summary>

PC: AMD Ryzen 5 7600X, 32 GB de memória, Windows 11 Pro. Janeiro de 2027.

| Processo | Memória privada | Threads |
|---|---:|---:|
| **ToysRust 0.8.2**, esses três utilitários | **2,6 MB** | **1** |
| PowerToys 0.103, programa principal | 5,1 MB | 11 |
| PowerToys.AlwaysOnTop | 18,6 MB | 6 |
| PowerToys.Awake | 15,7 MB | 17 |
| PowerToys.ColorPickerUI | 100,9 MB | 50 |
| PowerToys.QuickAccess | 113,2 MB | 53 |
| ToysRust 0.3.1, 15 utilitários ativos | 3,6 MB | 5 |

- Os dois só com Always On Top, Awake e Color Picker ativos, um depois do outro no mesmo PC, um minuto após iniciar. Os cinco processos do PowerToys ocupam 253,5 MB no total.
- Um minuto depois de abrir e fechar o Color Picker: 2,8 MB no ToysRust e 281,6 MB no PowerToys.
- ToysRust 0.3.1: a cópia instalada, em uso diário, 60 s em repouso: 0 ms de processador. Seu conjunto de trabalho, que conta memória compartilhada com outros programas, era de 28,9 MB. Com as configurações abertas, essa janela ocupava mais 56,3 MB até ser fechada.
- Disco: a pasta do PowerToys nesse PC tinha 2.929 arquivos.

</details>

## ToysRust e PowerToys lado a lado

|  | ToysRust | PowerToys |
|---|---|---|
| Memória em repouso | **2,6 MB** | 254 MB |
| Processos em segundo plano | **1** | Vários, conforme o que está ativo |
| Tamanho em disco | **9 MB** | 1.062 MB |
| Arquivos de configuração | Os mesmos | Os mesmos |
| Janelas de vidro e acrílico | **Sim, ajustáveis** | Não |
| Telemetria | **Nenhuma** | Opcional |
| Utilitários novos próprios | **7** | — |

## O que faz

Cada utilitário tem sua seção no [guia](../utilities.md) (em inglês): atalho, opções e diferenças em relação ao PowerToys.

**Só no ToysRust** — sete utilitários que o PowerToys não tem: ações nos cantos da tela, um atalho que silencia todos os microfones, outro que troca os alto-falantes, uma borda na janela que você está usando, seus atalhos em letras grandes, um atalho que traz de volta a janela que você fechou e uma prateleira para o que você está arrastando.

<sub><a href="../utilities.md#hot-corners">Hot Corners</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#reopen-window">Reopen Window</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Janelas** — encaixe-as em zonas, mantenha uma sempre visível, recorte-as ou abra uma mesa de trabalho inteira de uma vez.

<sub><a href="../utilities.md#always-on-top">Always On Top</a> · <a href="../utilities.md#active-window">Active Window</a> · <a href="../utilities.md#fancyzones">FancyZones</a> · <a href="../utilities.md#workspaces">Workspaces</a> · <a href="../utilities.md#window-hopper">Window Hopper</a> · <a href="../utilities.md#grab-and-move">Grab And Move</a> · <a href="../utilities.md#crop-and-lock">Crop And Lock</a> · <a href="../utilities.md#reopen-window">Reopen Window</a></sub>

**Ferramentas** — encontre e abra qualquer coisa, capture uma cor, copie texto da tela, meça, amplie e grave.

<sub><a href="../utilities.md#command-palette">Command Palette</a> · <a href="../utilities.md#powertoys-run">PowerToys Run</a> · <a href="../utilities.md#color-picker">Color Picker</a> · <a href="../utilities.md#text-extractor">Text Extractor</a> · <a href="../utilities.md#screen-ruler">Screen Ruler</a> · <a href="../utilities.md#zoomit">ZoomIt</a> · <a href="../utilities.md#shortcut-guide">Shortcut Guide</a> · <a href="../utilities.md#awake">Awake</a> · <a href="../utilities.md#light-switch">Light Switch</a> · <a href="../utilities.md#power-display">Power Display</a> · <a href="../utilities.md#mute-microphone">Mute Microphone</a> · <a href="../utilities.md#audio-switch">Audio Switch</a></sub>

**Teclado e mouse** — remapeie teclas, digite acentos, encontre o ponteiro ou controle vários PCs com um só mouse.

<sub><a href="../utilities.md#keyboard-manager">Keyboard Manager</a> · <a href="../utilities.md#quick-accent">Quick Accent</a> · <a href="../utilities.md#keys-on-screen">Keys On Screen</a> · <a href="../utilities.md#advanced-paste">Advanced Paste</a> · <a href="../utilities.md#mouse-without-borders">Mouse Without Borders</a> · <a href="../utilities.md#find-my-mouse">Find My Mouse</a> · <a href="../utilities.md#mouse-highlighter">Mouse Highlighter</a> · <a href="../utilities.md#mouse-pointer-crosshairs">Mouse Pointer Crosshairs</a> · <a href="../utilities.md#cursor-wrap">Cursor Wrap</a> · <a href="../utilities.md#mouse-button-lock">Mouse Button Lock</a> · <a href="../utilities.md#auto-hide-cursor">Auto Hide Cursor</a> · <a href="../utilities.md#mouse-jump">Mouse Jump</a> · <a href="../utilities.md#hot-corners">Hot Corners</a></sub>

**Arquivos** — visualize com uma tecla, renomeie ou redimensione em lote e veja quem está com um arquivo aberto.

<sub><a href="../utilities.md#peek">Peek</a> · <a href="../utilities.md#powerrename">PowerRename</a> · <a href="../utilities.md#image-resizer">Image Resizer</a> · <a href="../utilities.md#file-locksmith">File Locksmith</a> · <a href="../utilities.md#new">New+</a> · <a href="../utilities.md#file-explorer-add-ons">File Explorer add-ons</a> · <a href="../utilities.md#drop-shelf">Drop Shelf</a></sub>

**Sistema** — editores para o que o Windows esconde.

<sub><a href="../utilities.md#hosts-file-editor">Hosts File Editor</a> · <a href="../utilities.md#environment-variables">Environment Variables</a> · <a href="../utilities.md#registry-preview">Registry Preview</a> · <a href="../utilities.md#command-not-found">Command Not Found</a></sub>

<table>
  <tr>
    <td width="50%" valign="top"><img alt="FancyZones: os layouts e o editor de zonas" src="zones.webp" width="100%"><br><sub>FancyZones: os layouts e o editor de zonas</sub></td>
    <td width="50%" valign="top"><img alt="Color Picker: histórico, ajustes e formatos" src="colors.webp" width="100%"><br><sub>Color Picker: histórico, ajustes e formatos</sub></td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img alt="PowerRename e Peek" src="files.webp" width="100%"><br><sub>PowerRename e Peek</sub></td>
    <td width="50%" valign="top"><img alt="Workspaces e Power Display" src="displays.webp" width="100%"><br><sub>Workspaces e Power Display</sub></td>
  </tr>
</table>

## Instalar

1. Baixe `toysrust-…-x64.exe` (`-arm64` para um PC com processador ARM) da [versão mais recente](https://github.com/iagoesteevezz/toysRust/releases/latest).
2. Feche o PowerToys pelo ícone na área de notificação, se você o tiver. Os dois não funcionam juntos.
3. Abra o arquivo. Para mantê-lo, escolha **Install on this computer** em Settings › Updates (a interface começa em inglês).

<details>
<summary><b>Se você vem do PowerToys</b></summary>

- Suas configurações estão lá desde o início: o ToysRust usa a mesma pasta, `%LOCALAPPDATA%\Microsoft\PowerToys`. Ele só muda o que você muda e mantém o que não conhece.
- Você pode desinstalar o PowerToys: essa pasta fica. Só as configurações do Command Palette vão embora. Para mantê-las, copie antes o conteúdo de `%LOCALAPPDATA%\Packages\Microsoft.CommandPalette_8wekyb3d8bbwe\LocalState` para `%LOCALAPPDATA%\Microsoft.CmdPal`.
- Você também pode voltar ao PowerToys quando quiser, com suas configurações como estiverem.

</details>

<details>
<summary><b>Atualizações, instalação silenciosa e desinstalação</b></summary>

- Instala só para o seu usuário, sem direitos de administrador, em `%LOCALAPPDATA%\Programs\ToysRust`, com atalho no menu Iniciar.
- A cópia instalada procura uma versão nova uma vez por dia e ao abrir as configurações e pergunta antes de instalar.
- Para levá-lo em um pen drive, não instale: ative o **modo portátil** em Settings › Backup and restore, e as configurações ficam em uma pasta ao lado do programa.
- Pelo terminal: `toysrust.exe --install`, ou `toysrust.exe --install --quiet` sem perguntas.
- Para remover: “Aplicativos instalados” do Windows ou `toysrust.exe --uninstall`. Suas configurações são mantidas.
- Requer Windows 11 de 64 bits. Não foi testado no Windows 10.

</details>

## Primeiros passos

O ToysRust fica na área de notificação. Um clique no ícone abre o acesso rápido, com seus utilitários e os interruptores; as configurações ficam a mais um clique. O guia de boas-vindas explica cada utilitário. Na primeira vez, Bricky, o bloquinho do logo, mostra tudo a você.

O idioma, inglês no início, é trocado em Settings, assim como o material das janelas (Mica, acrílico ou vidro), a cor de destaque e as animações.

## Situação

Os 44 utilitários estão aí, com mais de 400 testes automáticos, alguns contra respostas gravadas do próprio PowerToys. Como cada um funciona, em detalhe, está no [guia](../utilities.md).

Achou um problema ou sente falta de algo? [Conte para nós](https://github.com/iagoesteevezz/toysRust/issues/new/choose). Para compilar, veja o [README em inglês](../../README.md#build-from-source).

## Agradecimentos

À equipe e à comunidade do [PowerToys](https://github.com/microsoft/PowerToys), de cujo trabalho isto é um port, e ao [rustyfiles](https://github.com/gelenmedya/rustyfiles), que inspirou nossas configurações e este README.

## Falar sobre o ToysRust

Artigos, vídeos e publicações são bem-vindos, sem precisar pedir. Você pode usar o nome, o logotipo e as imagens desta página. Por favor:

- cite **Iago Estévez** como desenvolvedor,
- inclua um link para o [site oficial](https://toysrust.iagoestevez.com/) ou para [este repositório](https://github.com/iagoesteevezz/toysRust),
- direcione as pessoas para os [downloads oficiais](https://github.com/iagoesteevezz/toysRust/releases/latest), não para cópias em outros sites.

## Licença

[MIT](../../LICENSE). Partes foram portadas do PowerToys, © Microsoft Corporation, também MIT: veja [THIRD-PARTY-NOTICES.md](../../THIRD-PARTY-NOTICES.md). O ToysRust é um projeto independente, sem vínculo com a Microsoft.
