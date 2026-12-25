# Mudanças

## KJH Clean 0.5.0

### Novo

- Pastas na barra: solte um aplicativo sobre outro. Dá para renomear, tirar aplicativos arrastando e desfazer a pasta.
- Ilhas novas: bandeja do sistema, próximo compromisso, tarefas, foco, relógio mundial, volume e bateria.
- Sombras, espaçamento e alinhamento da barra podem ser escolhidos nas configurações.
- Letras de música sincronizadas, aviso de aparelho Bluetooth conectado e widgets em JSON (PR 11 do Smooth).
- Tudo em português do Brasil: textos, números, datas e o que você digita na pesquisa e na agenda.

### Segurança

- O atualizador automático foi removido.
- Tarefas, compromissos, textos copiados e tempo de tela são criptografados com a proteção de dados do Windows.
- Códigos de login nunca vão para o disco, e o que foi copiado expira.
- A desinstalação e a integração com o Claude Code não abrem mais terminais escondidos.
- Ler os limites do Codex e do T3 Code agora vem desligado.

### Corrigido

- A sombra de uma ilha não escurece mais a vizinha, e os espaços internos são iguais dos dois lados.
- A barra volta sempre que o mouse encosta na borda, também com programas que desenham a própria barra de título (PR 48 do Smooth).
- Sobreposições transparentes não contam mais como tela cheia (PR 49).
- Trocar de aba não faz o painel piscar (PR 41), e o destaque dos ícones ampliados sumiu (PR 53).
- O Iniciar percebe na hora o que foi instalado ou removido (PR 54).
- Aparelhos Bluetooth já conectados não são anunciados ao abrir o programa.
- Dois widgets com o mesmo nome mostram cada um o seu valor.

# Histórico do Smooth

O que segue é o histórico do projeto original.

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!
## Unreleased

### New

- Optional synced lyrics in the pill and player, from LRCLIB. Off by default.
- A Bluetooth device that has just connected shows in the pill with its battery.
- Custom JSON metric widgets: up to twelve readings from files or HTTPS addresses, on their own island and panel.
- Search understands `focus 25` and unit conversions such as `10 km to miles`.

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.

