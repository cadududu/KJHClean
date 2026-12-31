<h1 align="center">KJH Clean</h1>
<p align="center"><b>Uma barra de tarefas nova para o Windows 11, do seu jeito: pastas de aplicativos, temas, letras de música, widgets e oito idiomas.</b></p>

<p align="center">
  <a href="https://github.com/cadududu/KJHClean/actions/workflows/verificacao.yml"><img src="https://github.com/cadududu/KJHClean/actions/workflows/verificacao.yml/badge.svg" alt="Situação dos testes"></a>
  <img src="https://img.shields.io/badge/Windows-11-4c8dff" alt="Windows 11">
  <img src="https://img.shields.io/badge/idiomas-8-3fbf7f" alt="Oito idiomas: português, inglês, espanhol, francês, japonês, chinês simplificado, chinês tradicional e russo">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licença-GPL_3.0-b0688c" alt="Licença GPL 3.0"></a>
</p>

<p align="center"><img src="docs/images/capa.png" width="100%" alt="KJH Clean: configurações rápidas, Iniciar, uma pasta de aplicativos e o clima acima da barra"></p>

<p align="center">
  <a href="https://github.com/cadududu/KJHClean/releases/latest/download/KJH-Clean-Instalar.exe"><img src="https://img.shields.io/badge/Baixar_para_Windows_11-4c8dff?style=for-the-badge" alt="Baixar para Windows 11"></a>
</p>

<p align="center">
  <a href="#instalar">Instalar</a> ·
  <a href="#o-que-é-novo-no-kjh-clean">Novidades</a> ·
  <a href="#telas">Telas</a> ·
  <a href="#como-usar">Como usar</a> ·
  <a href="#privacidade-e-segurança">Segurança</a> ·
  <a href="#compilar">Compilar</a> ·
  <a href="docs/COMO-FUNCIONA.md">Como funciona</a>
</p>

O KJH Clean substitui a barra de tarefas, o menu Iniciar, o Alt+Tab e as configurações rápidas do Windows. É um único programa nativo,
escrito em Rust: sem navegador embutido, sem serviço em segundo plano e sem conta.

É um projeto independente, baseado no [Smooth](https://github.com/fursonek/smooth). Veja os [créditos](#créditos).

## O que é novo no KJH Clean

Tudo nesta lista foi feito aqui e não existia na versão do Smooth de onde partimos (a 0.4.1, com os ajustes que vieram logo depois dela).

**A barra**

- **Pastas**: arraste um aplicativo sobre outro e segure um instante, como no celular. Clique para abrir, digite para renomear e arraste
  para fora para tirar. O botão direito deixa escolher o que entra nela, e uma opção abre a pasta dentro da própria barra.
- **Em qualquer lado da tela**: além de embaixo e em cima, também na esquerda e na direita.
- **Seis formatos**: ilhas soltas, faixa única, sem fundo, clássica, de ponta a ponta, ou uma linha brilhante que se enche com o timer.
  Os cantos, a espessura, as sombras, o espaçamento e o alinhamento também são seus.
- **Ilhas do seu tamanho**: puxe a borda de uma ilha na própria barra, ou organize todas no editor visual.
- **Juntar e separar ilhas**: solte uma ilha no meio de outra e as duas ficam no mesmo vidro. Puxe para separar, ou use o botão direito.
- **Widgets onde você quiser**: arraste um para fora da barra, solte em qualquer lugar da tela e puxe a lateral para mudar o tamanho.
  Vem desligado; ligue em *Configurações → Barra*.
- **Ilhas em qualquer ponto da barra**: arraste cada uma para onde quiser, longe das outras, e puxe a lateral de um widget para mudar o tamanho. Vem desligado, no mesmo lugar.
- **Dock sempre no centro**: as outras ilhas não empurram os aplicativos. Também vem desligado, no mesmo lugar.
- **Bandeja do sistema na barra**: os ícones dos programas em segundo plano. O botão direito abre, encerra, mostra a pasta ou esconde da lista sem fechar.
- **Idioma do teclado**: para quem usa mais de um, um clique troca.
- **Mais ilhas**: próximo compromisso, tarefas, timer, relógio mundial, volume, bateria, processador, placa de vídeo, memória e disco em anéis, temperatura do PC e de cada disco, bateria do notebook, dos aparelhos Bluetooth, dos controles de Xbox e dos controles de PlayStation e de receptores USB da Logitech, HyperX, MCHOSE, Razer, SteelSeries, Corsair, Glorious, VAXEE e das muitas marcas que usam os chips CompX e SONiX, e números de um endereço ou arquivo seu.
- **Downloads em um anel**: o que está chegando pelo navegador ou pela Steam, com nome, tamanho e velocidade. A ilha vem fora da barra;
  coloque-a em *Configurações → Ilhas*.

**A aparência**

- **Dezesseis temas prontos**, e os seus podem ser salvos em arquivo e passados a outra pessoa.
- **Vidro líquido, cristal e fosco liso**, cor própria para o vidro e um brilho que acompanha o mouse (vem desligado).
- **Reflexo dos ícones**: cada ícone espelhado embaixo dele. Vem desligado; ligue em *Configurações → Barra*.
- **Desfazer e refazer** em tudo o que você muda na aparência.

**Música e som**

- **Letra da música na barra**, no instante em que é cantada e com a cor da capa. Se quiser, só a letra: o verso de agora e o próximo, no lugar do nome da música.
- **Botões da música na barra**: pare o mouse nela para voltar, pausar ou pular.
- **Cartão da música**: clique na música da barra para ver a capa grande, a posição, os botões e o volume, que muda só o som do
  player. No Spotify, é o mesmo volume de dentro dele. Em *Configurações → Pílula e painel* dá para usar a capa como fundo do cartão inteiro, parada ou em movimento.
- **Só música na pílula**: vídeos do navegador, como Netflix e YouTube, ficam de fora. Em *Configurações → Pílula e painel*, escolha *Música*, *Spotify* ou
  *Tudo*.
- **Volume de um aplicativo só**: gire a roda do mouse sobre ele na barra. Vem desligado; ligue em *Configurações → Barra*.
- **Chamada na barra**: no Discord, TeamSpeak, Mumble ou Zoom, uma ilha mostra o tempo e desliga o microfone ou o som. Vem desligada;
  coloque a ilha *Chamada* na barra em *Configurações → Ilhas*. Ali também dá para ligar o mudo dentro do próprio TeamSpeak.

**O dia a dia**

- **Dois menus separados**: o sino junto das horas abre notificações, itens copiados, tarefas e calendário. A rede e o volume abrem o painel rápido, com Wi-Fi, som e brilho.
- **Quatro estilos de painel rápido**, com miniatura para escolher: *Linhas*, *Blocos*, *Formas* e o *Antigo*.
- **Sete idiomas novos**, além do inglês: português do Brasil, espanhol, francês, japonês, chinês simplificado, chinês tradicional e russo.
  No automático, segue o Windows. As traduções foram feitas com ajuda de IA: se algo soar estranho, avise.
- **Seu e-mail na barra**: quantas mensagens faltam ler e a lista das mais novas do Gmail, a um clique. Dá para ler e responder ali mesmo e, se você quiser, receber um aviso quando chegar uma nova. Vem desligado; conecte a conta em
  *Configurações → Contas e serviços → E-mail*.
- **Códigos de login do seu e-mail**: conecte o Gmail e o código aparece na barra, pronto para copiar. Vem desligado; ligue em
  *Configurações → Contas e serviços → E-mail*.
- **Cofre de senhas**: guarde suas senhas criptografadas neste PC, com uma senha mestra que só você sabe. Nada vai para a internet, e o cofre tranca sozinho. Ele também sugere senhas fortes, tem pesquisa e salva uma cópia de segurança criptografada. Vem desligado;
  coloque a ilha *Senhas* na barra em *Configurações → Ilhas*. Se você esquecer a senha mestra, não há como recuperar.
- **Iniciar do seu jeito**: abre em cima dos aplicativos da barra, com os fixados que você já tinha no Windows. Arraste um sobre o outro para criar uma pasta, ou para o lado para mudar a ordem. O resto fica a um clique, sem as
  ferramentas do sistema no meio.
- **Iniciar em blocos**, se você ligar: fixados, calendário, música, tarefas, arquivos recentes, volume, notificações e pastas do Windows lado a lado. Escolha um modelo pronto ou arrume do seu jeito: arraste, mude o tamanho, tire e adicione blocos.
- **Entende português na pesquisa**: `15% de 80`, `10 km em milhas`, `dentista amanhã às 15h`.
- **Notificações perto do relógio, ou onde você quiser**: um cartão com os botões do aplicativo, o tempo que falta e quantas há.
- **Modo apresentação**: um clique esconde notificações, itens copiados e prévias enquanto você mostra a tela.
- **Atalhos configuráveis** e **experimentar sem salvar nada**.
- **Clima redesenhado**: ícones próprios, cores conforme a temperatura e chance de chuva em cada dia.

**Segurança**

- **Dados locais criptografados** para o seu usuário do Windows.
- **Recuperação de travamento**: se a barra congelar, o programa percebe e abre de novo.

A lista completa, versão por versão, está em [CHANGELOG.md](CHANGELOG.md).

## Instalar

1. Baixe o **[KJH-Clean-Instalar.exe](https://github.com/cadududu/KJHClean/releases/latest/download/KJH-Clean-Instalar.exe)**.
2. Abra o arquivo. Ele se instala e a barra nova já aparece. Não precisa de administrador.

O programa ainda não tem assinatura digital, então o Windows pode avisar na primeira vez: clique em **Mais informações → Executar assim mesmo**.

- **Atualizar**: acontece sozinho, quando você está longe do PC. Em *Configurações → Sobre* dá para só avisar ou desligar. Se preferir, baixe
  a versão nova e abra. Suas configurações continuam.
- **Remover**: *Configurações do Windows → Aplicativos → Aplicativos instalados → KJH Clean → Desinstalar*. A barra do Windows volta.

> **Ainda é uma versão inicial.** Use `kjh-clean --try` para experimentar ao lado da barra normal do Windows: nada é salvo e, ao
> fechar, tudo é esquecido. Também dá para começar por *Experimentar sem salvar*, na tela de boas-vindas ou em *Configurações → Sobre*.

## Telas

| Painel principal | Pasta de aplicativos | Relógio mundial |
|:-:|:-:|:-:|
| <img src="docs/images/inicio.png" width="270" alt="Painel principal com música, foco, itens copiados e agenda"> | <img src="docs/images/pasta.png" width="270" alt="Uma pasta de aplicativos aberta"> | <img src="docs/images/relogio.png" width="270" alt="Cidades do relógio mundial"> |

| Estilos da barra |
|:-:|
| <img src="docs/images/estilos.png" alt="A barra em ilhas, em faixa, sem fundo, clássica, mais grossa e em linha"> |

| Galeria de temas |
|:-:|
| <img src="docs/images/temas.png" width="640" alt="Galeria de temas, cada um com uma prévia da barra"> |

| Editor de ilhas |
|:-:|
| <img src="docs/images/ilhas.png" width="640" alt="Editor de ilhas, com um bloco para cada ilha"> |

| Tema escuro | Tema claro |
|:-:|:-:|
| <img src="docs/images/ajustes-escuro.png" alt="Configurações de aparência no tema escuro"> | <img src="docs/images/ajustes-claro.png" alt="Configurações da barra no tema claro"> |

<sub>Imagens geradas pelo próprio programa, com dados inventados.</sub>

## Como usar

Nada disto é necessário no dia a dia. É para quem prefere o terminal, com o `kjh-clean.exe` compilado ou o que foi instalado em
`%LOCALAPPDATA%\Programs\KJH Clean`:

```
kjh-clean.exe --try        abre ao lado da barra do Windows, sem pegar atalhos nem salvar nada
kjh-clean.exe              substitui a barra do Windows
kjh-clean.exe --install    copia para os seus programas e cria um atalho
kjh-clean.exe --quit       fecha
kjh-clean.exe --restore    devolve a barra do Windows, se algo der errado
kjh-clean.exe --uninstall  remove
```

| Teclas | |
|---|---|
| <kbd>Win</kbd> | Iniciar e pesquisa |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | o aplicativo ou a pasta naquela posição |
| <kbd>Win</kbd>+<kbd>A</kbd> | configurações rápidas |
| <kbd>Win</kbd>+<kbd>B</kbd> | ícones da bandeja |
| <kbd>Win</kbd>+<kbd>V</kbd> | o que você copiou |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | janelas abertas |

As combinações com <kbd>A</kbd>, <kbd>B</kbd>, <kbd>S</kbd> e <kbd>V</kbd> podem ser trocadas em *Configurações → Atalhos*, onde também dá para criar outras.

Nas configurações, o campo de pesquisa acha qualquer opção pelo nome, e o que pouca gente muda fica em *Mais opções*, no fim de cada página. A janela fica aberta até você minimizar ou fechar.

Em *Configurações → Aparência* ficam os temas, as cores, o formato da barra e as animações, com desfazer (<kbd>Ctrl</kbd>+<kbd>Z</kbd>) e refazer (<kbd>Ctrl</kbd>+<kbd>Y</kbd>). São dezesseis temas prontos. A sua aparência pode ser salva como arquivo `.kjhtheme` e passada a outra pessoa.

Em *Configurações → Ilhas* um editor mostra cada ilha como um bloco: arraste para a barra, para fora dela ou para outra posição. Também dá para arrastar na própria barra.

## A barra do Windows sempre volta

O estado da barra é gravado **antes** de ela ser escondida. Um segundo processo, bem pequeno, espera o principal: se ele fechar, der
erro ou for encerrado, esse processo devolve a barra do Windows. Se a barra congelar sem fechar, ele percebe
em cerca de meio minuto, encerra a parte travada e abre o programa de novo. Nenhum arquivo do sistema é alterado, nada é injetado em outros programas
e não é preciso ser administrador.

## Privacidade e segurança

Não há telemetria nem conta. O programa só usa a internet para isto:

| | |
|---|---|
| Atualizações | pergunta ao GitHub, a cada seis horas, qual é a versão mais nova (dá para desligar) |
| Clima | a cidade que você digitou e as coordenadas dela, para o [Open-Meteo](https://open-meteo.com); e a região aproximada, um quadrado de uns 90 km, para o [aviationweather.gov](https://aviationweather.gov), que devolve o que os aeroportos dali estão vendo no céu |
| Letras de música | título, artista e duração, para o [LRCLIB](https://lrclib.net) |
| E-mail | só se você conectar uma conta: o endereço e a senha de app, direto para o Gmail (`imap.gmail.com` e, para enviar uma resposta sua, `smtp.gmail.com`), para procurar códigos nas mensagens novas e, com a ilha *E-mail* na barra, listar as 50 mais recentes e abrir a que você escolher |
| GitHub | a página pública de contribuições do usuário que você informar |
| Calendários, limites de IA e widgets próprios | os endereços `https://` que você adicionar |

Tarefas, compromissos, textos copiados e tempo de tela ficam em `%LOCALAPPDATA%\KJH Clean`, criptografados para o seu usuário do
Windows. Códigos de login nunca são gravados, e o que você copiou é esquecido depois de 7 dias (dá para mudar).

A senha de app do e-mail fica no Gerenciador de Credenciais do Windows, só neste PC. As mensagens são lidas na memória e esquecidas.
O programa não apaga e-mails e só envia as respostas que você escrever. Só marca como lida a mensagem que você abre no painel, e nunca carrega as imagens dela.

O que essa proteção **não** cobre:

- um vírus que já esteja rodando com o seu usuário consegue ler o que você consegue ler, inclusive a senha de app do e-mail;
- as **imagens** copiadas e as configurações ficam em arquivos comuns, sem criptografia;
- o executável não tem assinatura digital, então o Windows pode avisar na primeira vez.

Encontrou uma falha? Veja [SECURITY.md](SECURITY.md).

## Compilar

São necessários o [Rust](https://rustup.rs) e as ferramentas C++ do Visual Studio.

```
cargo build --release -p smooth-shell
```

O programa fica em `target\release\kjh-clean.exe`. O funcionamento interno está em [docs/COMO-FUNCIONA.md](docs/COMO-FUNCIONA.md), e as regras para contribuir em [CONTRIBUTING.md](CONTRIBUTING.md).

## Créditos

- **Baseado no [Smooth](https://github.com/fursonek/smooth)**, de fursonek e [colaboradores](https://github.com/fursonek/smooth/graphs/contributors).
  Dele vieram a barra em ilhas com a pílula no meio, o Iniciar, o Alt+Tab, as configurações rápidas e o código que serve de base a este projeto.
- **KJH Clean:** as novidades listadas [acima](#o-que-é-novo-no-kjh-clean), a tradução e as correções são de
  [cadududu](https://github.com/cadududu), desde dezembro de 2026. O que mudou em cada versão está no [CHANGELOG.md](CHANGELOG.md).
- **Uso de IA:** o KJH Clean é feito com a ajuda do Claude, da Anthropic. Os commits feitos assim trazem essa informação.
- **Problemas no KJH Clean** devem ser relatados [aqui](https://github.com/cadududu/KJHClean/issues), não no Smooth.

## Licença

Software livre sob a [GNU GPL, versão 3](LICENSE), como o Smooth. Baseado no [Smooth](https://github.com/fursonek/smooth),
© seus colaboradores, modificado desde dezembro de 2026. As partes `motion`, `shapes` e `compose` também podem ser usadas sob MIT ou Apache 2.0.
Dados de clima do [Open-Meteo](https://open-meteo.com), CC BY 4.0, e observações dos aeroportos do [aviationweather.gov](https://aviationweather.gov).

Projeto independente, sem ligação com a Microsoft. Windows é uma marca da Microsoft.
